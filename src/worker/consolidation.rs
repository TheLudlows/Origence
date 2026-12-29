//! Extracts from the immutable source and settles its separate long-term projection.
use super::{
    AppError, ClaimedJob, DomainTx, JobPayload, Result, Service, SqliteTx, auth, decode, guard,
};
use crate::{
    consolidation::{GroundedFact, preferences::ArchivePlan},
    memory_timeline::ArchiveCitation,
    storage::{Permission, anyseek::private_archive::NativeArchiveTurn},
};
use serde_json::json;

pub(super) async fn process(
    service: &Service,
    claim: &ClaimedJob,
    payload: &JobPayload,
    mut read: SqliteTx,
) -> Result<()> {
    let JobPayload::ConsolidateMemory { extraction_profile } = payload else {
        return Err(AppError::Invalid(
            "invalid memory consolidation operation".into(),
        ));
    };
    let source = claim.source.ok_or(AppError::NotFound)?;
    if claim.asset.is_some() {
        return Err(AppError::Invalid(
            "invalid memory consolidation target".into(),
        ));
    }
    let auth = auth(claim);
    let facts: Vec<GroundedFact> = if let Some(saved) = claim.payload.get("consolidation_plan") {
        read.commit().await?;
        decode(saved.clone())?
    } else {
        if service.models.consolidation_extraction_profile().as_deref()
            != Some(extraction_profile.as_str())
        {
            return Err(AppError::Unavailable(
                "worker extraction profile differs from accepted job".into(),
            ));
        }
        let content = read
            .event_content(source, true)
            .await?
            .ok_or(AppError::NotFound)?;
        let properties = read.consolidation_properties().await?;
        read.commit().await?;
        let mut facts = if properties.is_empty() {
            Vec::new()
        } else {
            service
                .models
                .extract_consolidation_facts(&content, &properties)
                .await?
        };
        // Keep only facts from the catalog snapshot presented to the model.
        // The write path also checks each accepted fact against the live catalog.
        facts.retain(|fact| {
            properties
                .iter()
                .any(|property| property.check_identity(&fact.identity).is_ok())
        });
        let mut write = service.write(&auth, Permission::Write).await?;
        guard(&mut write, claim, payload).await?;
        write
            .save_consolidation_plan(claim.job_id, &json!(facts))
            .await?;
        write.commit().await?;
        facts
    };

    let facts = tokio::task::spawn_blocking(move || {
        facts
            .into_iter()
            .map(|fact| {
                let terms = crate::parsing::lexical(&fact.statement.quote);
                (fact, terms)
            })
            .collect::<Vec<_>>()
    })
    .await
    .map_err(|error| AppError::Internal(error.into()))?;
    let mut write = service.write(&auth, Permission::Write).await?;
    guard(&mut write, claim, payload).await?;
    let memories = write.consolidate_memory_facts(source, &facts, None).await?;
    write
        .settle_completed(
            claim.job_id,
            "consolidated",
            &json!({"source_event_id":source,"fact_count":facts.len(),"memories":memories}),
        )
        .await?;
    write.commit().await?;
    Ok(())
}

pub(super) async fn process_preference(
    service: &Service,
    claim: &ClaimedJob,
    payload: &JobPayload,
    record: &NativeArchiveTurn,
    mut plan: ArchivePlan,
) -> Result<()> {
    let auth = auth(claim);
    let terms = crate::long_term_memory::memory_terms(record.body.question.clone()).await?;
    let mut tx = service.write(&auth, Permission::Write).await?;
    guard(&mut tx, claim, payload).await?;
    tx.require_member_owner(record.created_by).await?;
    let policy = tx.private_preferences().await?;
    if plan.owner != tx.private_key_id().await?
        || plan.request_hash != record.request_hash
        || plan.policy_version != policy.version
        || service.models.semantic_extraction_profile().as_ref() != Some(&plan.extraction_profile)
    {
        return Err(AppError::Conflict(
            "private archive admission changed".into(),
        ));
    }
    let question = &record.body.question;
    let (target, preference) = policy
        .matching(question)
        .filter(|(target, _)| *target == plan.target)
        .ok_or_else(|| AppError::Conflict("private preference target changed".into()))?;
    let Some(expected) = plan.expected_version else {
        tx.settle_completed(
            claim.job_id,
            "skipped",
            &json!({"reason":"protected_identity"}),
        )
        .await?;
        tx.commit().await?;
        return Ok(());
    };
    if plan.accepted_value.is_none() {
        tx.commit().await?;
        let extraction = service
            .models
            .extract_preference(preference, question)
            .await?;
        tx = service.write(&auth, Permission::Write).await?;
        guard(&mut tx, claim, payload).await?;
        tx.require_member_owner(record.created_by).await?;
        if tx.private_preferences().await?.version != policy.version {
            return Err(AppError::Conflict(
                "private preference approval changed".into(),
            ));
        }
        plan.accepted_value = preference.decision(question, &extraction);
        if plan.accepted_value.is_none() {
            tx.settle_completed(
                claim.job_id,
                "needs_confirmation",
                &json!({"reason":"unverified_statement"}),
            )
            .await?;
            tx.commit().await?;
            return Ok(());
        }
        tx.save_consolidation_plan(claim.job_id, &json!(plan))
            .await?;
        tx.commit().await?;
        tx = service.write(&auth, Permission::Write).await?;
        guard(&mut tx, claim, payload).await?;
        tx.require_member_owner(record.created_by).await?;
    }
    if tx.private_preferences().await?.version != policy.version
        || tx.memory_property(&preference.identity.predicate).await? != Some(preference.property())
    {
        return Err(AppError::Conflict(
            "private preference approval changed".into(),
        ));
    }
    let preference = plan
        .accepted_value
        .and_then(|value| preference.claim(question, value))
        .ok_or_else(|| AppError::Conflict("private preference evidence changed".into()))?;
    tx.attach_native_archive_proof(record).await?;
    let archive = ArchiveCitation {
        session_id: record.session,
        turn_id: record.turn,
        source_event_id: record.source,
        sequence: record.sequence,
        request_hash: record.request_hash.clone(),
        field: "question".into(),
        policy: format!("private-preferences:v1:{}:{target}", policy.version),
        corrects_version: preference.previous.as_ref().map(|_| expected),
    };
    if let Some((source, revision)) = tx
        .consolidate_preference(preference, terms, expected, &archive)
        .await?
    {
        tx.audit(
            "memory.archive_consolidated",
            source,
            json!({"job_id":claim.job_id,"archive":archive,"memory":revision}),
        )
        .await?;
        tx.settle_completed(claim.job_id, "consolidated",
            &json!({"source_event_id":source, "archive":archive, "fact_count":1,"memories":[revision]})).await?;
    } else {
        tx.settle_completed(
            claim.job_id,
            "needs_confirmation",
            &json!({"reason":"precondition_changed"}),
        )
        .await?;
    }
    tx.commit().await?;
    Ok(())
}
