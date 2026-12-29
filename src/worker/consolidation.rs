//! Extracts from the immutable source and settles its separate long-term projection.
use super::{
    AppError, ClaimedJob, DomainTx, JobPayload, Result, Service, SqliteTx, auth, decode, guard,
};
use crate::{
    consolidation::{
        GroundedFact,
        indent::{IndentClaim, IndentPlan, POLICY, property},
    },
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

pub(super) async fn process_indent(
    service: &Service,
    claim: &ClaimedJob,
    payload: &JobPayload,
    record: &NativeArchiveTurn,
    mut plan: IndentPlan,
) -> Result<()> {
    let auth = auth(claim);
    let mut tx = service.write(&auth, Permission::Write).await?;
    guard(&mut tx, claim, payload).await?;
    tx.require_member_owner(record.created_by).await?;
    if plan.owner != tx.private_key_id().await?
        || plan.request_hash != record.request_hash
        || plan.policy != POLICY
        || service.models.private_rust_indent_key != Some(plan.owner)
        || service.models.consolidation_extraction_profile().as_ref()
            != Some(&plan.extraction_profile)
    {
        return Err(AppError::Conflict(
            "private archive admission changed".into(),
        ));
    }
    let question = &record.body.question;
    let (Some(preference), Some(expected)) = (IndentClaim::parse(question), plan.expected_version)
    else {
        tx.settle_completed(claim.job_id, "skipped", &json!({"reason":"not_eligible"}))
            .await?;
        tx.commit().await?;
        return Ok(());
    };
    if !plan.approved {
        tx.commit().await?;
        let facts = service
            .models
            .extract_consolidation_facts(question, &[property()])
            .await?;
        tx = service.write(&auth, Permission::Write).await?;
        guard(&mut tx, claim, payload).await?;
        if !preference.confirmed_by(&facts) {
            tx.settle_completed(claim.job_id, "skipped", &json!({"reason":"unconfirmed"}))
                .await?;
            tx.commit().await?;
            return Ok(());
        }
        // A saved affirmative decision is bound to this immutable turn and
        // policy. Rebuild the exact statement on retry without another call.
        plan.approved = true;
        tx.save_consolidation_plan(claim.job_id, &json!(plan))
            .await?;
        tx.commit().await?;
        tx = service.write(&auth, Permission::Write).await?;
        guard(&mut tx, claim, payload).await?;
    }
    tx.require_member_owner(record.created_by).await?;
    tx.attach_native_archive_proof(record).await?;
    let archive = ArchiveCitation {
        session_id: record.session,
        turn_id: record.turn,
        source_event_id: record.source,
        sequence: record.sequence,
        request_hash: record.request_hash.clone(),
        field: "question".into(),
        policy: POLICY.into(),
        corrects_version: preference.previous.map(|_| expected),
    };
    if let Some((source, revision)) = tx
        .consolidate_indent(&preference, expected, &archive)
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
