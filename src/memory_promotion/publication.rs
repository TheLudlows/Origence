//! An explicit review and publish decision for one draft revision.
use super::*;
use crate::types::KnowledgeInput;

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PromotionAction {
    Submit,
    Cancel,
    Publish,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PromotionActionInput {
    pub expected_revision: u32,
    pub action: PromotionAction,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PromotionReviewDecision {
    pub expected_revision: u32,
    pub approve: bool,
}

impl Service {
    /// Submit, cancel or explicitly publish a reviewed draft owned by this member.
    pub async fn memory_promotion_action(
        &self,
        auth: &AuthContext,
        key: &str,
        id: Uuid,
        input: PromotionActionInput,
    ) -> Result<Value> {
        let (mut tx, cached) = self
            .command(
                auth,
                Permission::Write,
                &format!("memory_promotion/{id}/review"),
                key,
                &json!(input),
            )
            .await?;
        if let Some(receipt) = cached {
            return Ok(receipt);
        }
        tx.require_private_memory_promotion(id).await?;
        let draft = tx.memory_promotion_draft(id).await?;
        let revision = input.expected_revision;
        if draft.revision != revision {
            return Err(AppError::Conflict(
                "promotion draft revision changed".into(),
            ));
        }
        let review = tx
            .promotion_review(id)
            .await?
            .filter(|review| review.revision == revision);
        let (state, response) = match input.action {
            PromotionAction::Submit => {
                tx.recheck_memory_promotion(draft.knowledge_base_id, &draft.sources)
                    .await?;
                tx.submit_promotion_review(id, revision, &draft.content.review_digest())
                    .await?;
                (
                    "submitted",
                    json!({"draft_id":id,"revision":revision,"state":"submitted"}),
                )
            }
            PromotionAction::Cancel => {
                let review = review.ok_or_else(review_changed)?;
                if !matches!(review.state.as_str(), "submitted" | "approved") {
                    return Err(review_changed());
                }
                tx.set_promotion_review_state(id, revision, &review.state, "cancelled")
                    .await?;
                (
                    "cancelled",
                    json!({"draft_id":id,"revision":revision,"state":"cancelled"}),
                )
            }
            PromotionAction::Publish => {
                let review = review
                    .filter(|review| {
                        review.state == "approved" && review.digest == draft.content.review_digest()
                    })
                    .ok_or_else(review_changed)?;
                if let (Some(job), Some(asset)) = (review.job_id, review.asset_id) {
                    return Self::finish(
                        tx,
                        publication_receipt(id, revision, job, asset, draft.knowledge_base_id),
                    )
                    .await;
                }
                let knowledge_base_id = draft.knowledge_base_id;
                tx.recheck_memory_promotion(knowledge_base_id, &draft.sources)
                    .await?;
                let asset = tx
                    .insert_knowledge_asset(&draft.content.title, Some(knowledge_base_id))
                    .await?;
                let (_, job) = self
                    .enqueue_knowledge_ingest(
                        &mut tx,
                        asset,
                        KnowledgeInput {
                            knowledge_base_id: Some(knowledge_base_id),
                            asset_id: None,
                            expected_version: None,
                            title: draft.content.title,
                            format: "markdown".into(),
                            content: Some(draft.content.markdown),
                            file_id: None,
                        },
                    )
                    .await?;
                tx.bind_promotion_publication(id, revision, job, asset)
                    .await?;
                (
                    "publication_requested",
                    publication_receipt(id, revision, job, asset, knowledge_base_id),
                )
            }
        };
        tx.audit(
            &format!("memory_promotion.{state}"),
            id,
            json!({"revision":revision}),
        )
        .await?;
        Self::finish(tx, response).await
    }

    /// Review a submitted revision as deployment administrator in the selected workspace.
    pub async fn decide_memory_promotion(
        &self,
        token: &str,
        workspace: Uuid,
        id: Uuid,
        input: PromotionReviewDecision,
    ) -> Result<Value> {
        let admin = self
            .authorize_deployment_workspace(token, workspace)
            .await?;
        let mut tx = self.write(&admin, Permission::Write).await?;
        let draft = tx.memory_promotion_draft(id).await?;
        let revision = input.expected_revision;
        let review = tx.promotion_review(id).await?.ok_or_else(review_changed)?;
        if draft.revision != revision
            || review.revision != revision
            || review.digest != draft.content.review_digest()
        {
            return Err(review_changed());
        }
        let state = if input.approve {
            "approved"
        } else {
            "rejected"
        };
        if review.state != state {
            tx.set_promotion_review_state(id, revision, "submitted", state)
                .await?;
            tx.audit(
                &format!("memory_promotion.{state}"),
                id,
                json!({"revision":revision}),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(json!({"draft_id":id,"revision":revision,"state":state}))
    }
}

fn review_changed() -> AppError {
    AppError::Conflict("promotion review state changed".into())
}

fn publication_receipt(id: Uuid, revision: u32, job: Uuid, asset: Uuid, library: Uuid) -> Value {
    json!({"draft_id":id,"revision":revision,"job_id":job,"asset_id":asset,"knowledge_base_id":library})
}
