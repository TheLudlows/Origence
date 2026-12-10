//! Review preparation and authorization in the existing durable Worker.
use super::{
    AppError, ClaimedJob, DomainTx, JobPayload, Permission, Publication, Result, Service, SqliteTx,
    auth, decode, guard, json, parsing,
};
use crate::{
    knowledge_review::{
        PreparedReview, Review, ReviewSource, Revision, evidence,
        service::{check_baseline, check_review_snapshot, evidence_is_live, review_source, seal},
    },
    storage::hash,
    types::Chunk,
};
use uuid::Uuid;

pub(super) async fn prepare(
    service: &Service,
    claim: &ClaimedJob,
    payload: &JobPayload,
    mut tx: SqliteTx,
) -> Result<()> {
    let JobPayload::PrepareKnowledgeReview { draft, revision } = payload else {
        return Err(changed());
    };
    let draft = tx.knowledge_review(*draft).await?;
    let entry = tx.review_revision(draft.id, *revision).await?;
    let baseline = require_preparing(&mut tx, &draft, &entry, *revision, claim.job_id).await?;
    let source = auth(claim);
    let attachment = if let Some(file) = entry.document.attachment_id {
        Some(tx.review_file(draft.author, file).await?)
    } else {
        None
    };
    let baseline_refs = match &baseline {
        Some(baseline) => {
            tx.chunk_refs_for_version(baseline.asset, baseline.version)
                .await?
        }
        None => Vec::new(),
    };
    let candidate_ids = tx
        .review_candidate_ids(
            draft.knowledge_base_id,
            draft.asset_id,
            evidence::CANDIDATES + 1,
        )
        .await?;
    let mut complete = candidate_ids.len() <= evidence::CANDIDATES;
    let mut candidates = Vec::new();
    for asset in candidate_ids.into_iter().take(evidence::CANDIDATES) {
        match review_source(&mut tx, asset, None).await {
            Ok(candidate) => {
                let refs = tx.chunk_refs_for_version(asset, candidate.version).await?;
                candidates.push((candidate, refs));
            }
            Err(AppError::NotFound) => complete = false,
            Err(error) => return Err(error),
        }
    }
    tx.commit().await?;
    let bytes = match attachment {
        Some(file) => service.review_blob(&source, &file).await?,
        None => entry
            .document
            .content
            .as_deref()
            .ok_or(AppError::NotFound)?
            .as_bytes()
            .to_vec(),
    };
    if hash(&bytes) != entry.input_digest {
        return Err(changed());
    }
    let chunks = parsing::parse_review_bytes(bytes, entry.document.format.clone()).await?;
    let old = if baseline.is_some() {
        service
            .read_chunk_content(claim.scope, &baseline_refs)
            .await?
    } else {
        Vec::new()
    };
    let mut candidate_text = Vec::new();
    for (candidate, refs) in candidates {
        candidate_text.push((
            candidate,
            service.read_chunk_content(claim.scope, &refs).await?,
        ));
    }
    let original_sha256 = entry.input_digest.clone();
    let source_list: Vec<_> = baseline
        .iter()
        .cloned()
        .chain(candidate_text.iter().map(|(source, _)| source.clone()))
        .collect();
    let parser = if entry.document.format == "pdf" {
        parsing::PDF_PARSER
    } else {
        "source-ranges-v1"
    };
    let plan = tokio::task::spawn_blocking(move || {
        let content: String = chunks.iter().map(|part| part.content.as_str()).collect();
        let diff = evidence::compare(
            &chunks,
            baseline.as_ref().map(|source| (source, old.as_slice())),
            &candidate_text,
            complete,
        );
        PreparedReview {
            parser: parser.into(),
            original_sha256,
            content_sha256: hash(content),
            chunks,
            evidence: diff,
            evidence_sources: source_list,
        }
    })
    .await
    .map_err(|error| AppError::Internal(error.into()))?;
    let digest = seal(&draft, &entry, &plan);
    let mut tx = service.write(&source, Permission::Write).await?;
    guard(&mut tx, claim, payload).await?;
    let active = tx.knowledge_review(draft.id).await?;
    let active_entry = tx.review_revision(draft.id, *revision).await?;
    require_preparing(&mut tx, &active, &active_entry, *revision, claim.job_id).await?;
    if active_entry.input_digest != entry.input_digest
        || !evidence_is_live(&mut tx, &plan.evidence_sources).await?
    {
        return Err(changed());
    }
    tx.store_review_preparation(&active, claim.job_id, &plan, &digest)
        .await?;
    tx.settle_completed(
        claim.job_id,
        "review_ready",
        &json!({"draft_id":draft.id,"revision":revision}),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

async fn require_preparing(
    tx: &mut SqliteTx,
    draft: &Review,
    entry: &Revision,
    revision: i64,
    job: Uuid,
) -> Result<Option<ReviewSource>> {
    tx.require_review_author(draft.author).await?;
    if draft.state != "preparing"
        || draft.revision != revision
        || entry.prepare_job != Some(job)
        || entry.policy_version
            != Some(
                tx.knowledge_review_policy(draft.knowledge_base_id)
                    .await?
                    .version,
            )
    {
        return Err(changed());
    }
    check_baseline(tx, draft, &entry.document).await
}

pub(crate) async fn guard_publication(
    tx: &mut SqliteTx,
    job: Uuid,
    asset: Uuid,
    source: Option<Uuid>,
    promotion: bool,
) -> Result<()> {
    let metadata = tx.asset_metadata(asset).await?;
    if let Some(draft) = tx.review_for_publication(job).await? {
        tx.require_live_review_author(draft.author).await?;
        let entry = tx.review_revision(draft.id, draft.revision).await?;
        if draft.state != "queued"
            || draft.publish_asset != Some(asset)
            || draft.publish_source != source
            || metadata["kind"] != "knowledge"
            || metadata["deleted"] == true
            || metadata["knowledge_base_id"] != json!(draft.knowledge_base_id)
            || entry.decision.as_deref() != Some("approved")
        {
            return Err(changed());
        }
        check_review_snapshot(tx, &draft, &entry).await?;
        return Ok(());
    }
    if metadata["kind"] == "knowledge" && !promotion {
        tx.require_ordinary_knowledge_write(
            decode(metadata["knowledge_base_id"].clone())?,
            Some(asset),
        )
        .await?;
    }
    Ok(())
}

pub(super) async fn approved_chunks(tx: &mut SqliteTx, job: Uuid) -> Result<Option<Vec<Chunk>>> {
    let Some(draft) = tx.review_for_publication(job).await? else {
        return Ok(None);
    };
    let entry = tx.review_revision(draft.id, draft.revision).await?;
    Ok(Some(entry.prepared.ok_or_else(changed)?.chunks))
}

pub(super) async fn verify_publication(
    claim: &ClaimedJob,
    tx: &mut SqliteTx,
    publication: &Publication,
    payload: &JobPayload,
) -> Result<Option<crate::knowledge_review::ReviewFile>> {
    let Some(draft) = tx.review_for_publication(claim.job_id).await? else {
        return Ok(None);
    };
    let entry = tx.review_revision(draft.id, draft.revision).await?;
    if !matches!(payload, JobPayload::Ingest { title, format, expected_version, .. }
        if *title == entry.document.title && *format == entry.document.format && *expected_version == draft.base_version)
    {
        return Err(changed());
    }
    let snapshot = entry.prepared.ok_or_else(changed)?;
    let [memory] = publication.memories.as_slice() else {
        return Err(changed());
    };
    if memory.expected_version != draft.base_version
        || memory.asset != draft.publish_asset.ok_or_else(changed)?
        || Some(memory.version) != draft.base_version.unwrap_or(0).checked_add(1)
        || memory.chunks.len() != snapshot.chunks.len()
        || !memory
            .chunks
            .iter()
            .zip(&snapshot.chunks)
            .all(|(left, right)| {
                left.chunk.content == right.content && left.chunk.locator == right.locator
            })
    {
        return Err(changed());
    }
    // The caller releases this transaction before verifying physical bytes.
    match entry.document.attachment_id {
        Some(id) => Ok(Some(tx.review_file(draft.author, id).await?)),
        None => Ok(None),
    }
}

pub(super) async fn complete(tx: &mut SqliteTx, job: Uuid, version: i32) -> Result<()> {
    if let Some(draft) = tx.review_for_publication(job).await? {
        let entry = tx.review_revision(draft.id, draft.revision).await?;
        tx.complete_review_publication(&draft, &entry, version)
            .await?;
    }
    Ok(())
}

fn changed() -> AppError {
    AppError::Conflict("knowledge review evidence or publication changed".into())
}
