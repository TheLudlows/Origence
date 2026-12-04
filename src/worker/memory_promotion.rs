use super::{
    AppError, ClaimedJob, DomainTx, JobPayload, Permission, Result, Service, SqliteTx, auth, guard,
    json,
};
use crate::memory_promotion::MAX_MODEL_INPUT_BYTES;

pub(super) async fn process(
    service: &Service,
    claim: &ClaimedJob,
    payload: &JobPayload,
    mut tx: SqliteTx,
) -> Result<()> {
    let JobPayload::MemoryPromotion { extraction_profile } = payload else {
        return Err(AppError::Invalid(
            "invalid memory promotion operation".into(),
        ));
    };
    if service.models.memory_promotion_profile().as_ref() != Some(extraction_profile) {
        return Err(AppError::Unavailable(
            "worker model differs from the accepted promotion model".into(),
        ));
    }
    tx.require_private_memory_promotion(claim.job_id).await?;
    let selection = tx.memory_promotion_selection(claim.job_id).await?;
    tx.recheck_memory_promotion(selection.knowledge_base_id, &selection.sources)
        .await?;
    tx.commit().await?;

    let member = auth(claim);
    let mut texts = Vec::with_capacity(selection.sources.len());
    let mut bytes = 0;
    for source in &selection.sources {
        let view = service
            .get(&member, source.memory.asset_id, Some(source.memory.version))
            .await?;
        let text = view["content"].as_str().ok_or(AppError::NotFound)?;
        bytes += text.len();
        if bytes > MAX_MODEL_INPUT_BYTES {
            return Err(AppError::Invalid(
                "selected memory text exceeds 32 KiB".into(),
            ));
        }
        texts.push(text.to_owned());
    }
    // Recheck all selected versions and the active attempt after document IO.
    let mut tx = service.read(&member, Permission::Write).await?;
    guard(&mut tx, claim, payload).await?;
    tx.recheck_memory_promotion(selection.knowledge_base_id, &selection.sources)
        .await?;
    tx.commit().await?;
    let draft = service.models.draft_memory_promotion(&texts).await?;

    let mut tx = service.write(&member, Permission::Write).await?;
    guard(&mut tx, claim, payload).await?;
    tx.recheck_memory_promotion(selection.knowledge_base_id, &selection.sources)
        .await?;
    tx.write_memory_promotion_draft(claim.job_id, 0, &draft)
        .await?;
    tx.settle_completed(
        claim.job_id,
        "draft_ready",
        &json!({"draft_id": claim.job_id}),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}
