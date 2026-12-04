//! Private, editable knowledge drafts composed from explicitly selected memory.
use crate::{
    error::{AppError, Result},
    jobs::JobPayload,
    service::{ReadAccess, Service},
    storage::{DomainTx, Permission},
    types::AuthContext,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;
use uuid::Uuid;
mod publication;
pub use publication::{PromotionAction, PromotionActionInput, PromotionReviewDecision};

const MAX_SOURCES: usize = 8;
pub(crate) const MAX_MODEL_INPUT_BYTES: usize = 32 * 1024;
const MAX_DRAFT_BYTES: usize = 64 * 1024;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MemoryPromotionInput {
    pub knowledge_base_id: Uuid,
    pub disclosure_confirmed: bool,
    pub sources: Vec<MemoryVersion>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MemoryVersion {
    pub asset_id: Uuid,
    pub version: i32,
    pub content_sha256: String,
}

impl MemoryPromotionInput {
    fn validate(&self) -> Result<()> {
        if self.knowledge_base_id.is_nil()
            || !self.disclosure_confirmed
            || !(1..=MAX_SOURCES).contains(&self.sources.len())
        {
            return Err(AppError::Invalid(
                "select 1..8 sources and a knowledge base and confirm disclosure for drafting"
                    .into(),
            ));
        }
        let mut selected = HashSet::new();
        for source in &self.sources {
            if source.asset_id.is_nil()
                || source.version < 1
                || source.content_sha256.len() != 64
                || !source
                    .content_sha256
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
                || !selected.insert((source.asset_id, source.version))
            {
                return Err(AppError::Invalid(
                    "each source requires a distinct exact memory version and SHA-256 digest"
                        .into(),
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PromotionSource {
    pub memory: MemoryVersion,
    pub source_event_id: Uuid,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DraftContent {
    pub title: String,
    pub markdown: String,
}

impl DraftContent {
    pub(crate) fn review_digest(&self) -> String {
        crate::storage::hash(json!([self.title, self.markdown]).to_string())
    }

    pub(crate) fn validate(&self) -> Result<()> {
        if self.title.trim().is_empty() || self.title.len() > 512 || self.title.contains('\0') {
            return Err(AppError::Invalid("invalid draft title".into()));
        }
        if self.markdown.len() > MAX_DRAFT_BYTES {
            return Err(AppError::Invalid("draft exceeds 64 KiB".into()));
        }
        crate::parsing::validate_text(&self.markdown)
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EditMemoryPromotionInput {
    pub expected_revision: u32,
    pub title: String,
    pub markdown: String,
}

impl Service {
    pub async fn start_memory_promotion(
        &self,
        auth: &AuthContext,
        key: &str,
        input: MemoryPromotionInput,
    ) -> Result<Value> {
        input.validate()?;
        let (mut tx, cached) = self
            .command(
                auth,
                Permission::Write,
                "memory_promotion",
                key,
                &json!(input),
            )
            .await?;
        if let Some(receipt) = cached {
            return Ok(receipt);
        }
        let owner = tx.private_key_id().await?;
        tx.require_knowledge_base(Some(input.knowledge_base_id))
            .await?;
        let mut sources = Vec::with_capacity(input.sources.len());
        for memory in input.sources {
            let source_event_id = tx.check_promotable_memory(&memory).await?;
            sources.push(PromotionSource {
                memory,
                source_event_id,
            });
        }
        let extraction_profile = self
            .models
            .memory_promotion_profile()
            .ok_or_else(|| AppError::Unavailable("extraction model is not configured".into()))?;
        let id = Self::enqueue(
            &mut tx,
            JobPayload::MemoryPromotion { extraction_profile },
            None,
            None,
        )
        .await?;
        tx.insert_memory_promotion(id, owner, input.knowledge_base_id, &sources)
            .await?;
        tx.audit(
            "memory_promotion.requested",
            id,
            json!({
                "knowledge_base_id": input.knowledge_base_id, "source_count": sources.len(),
            }),
        )
        .await?;
        Self::finish(tx, json!({"draft_id": id, "job_id": id})).await
    }

    pub async fn memory_promotion(&self, auth: &AuthContext, id: Uuid) -> Result<Value> {
        self.read_memory_promotion(ReadAccess::Workspace(auth), id)
            .await
    }

    pub(crate) async fn read_memory_promotion(
        &self,
        access: ReadAccess<'_>,
        id: Uuid,
    ) -> Result<Value> {
        let mut tx = self.read_with_access(access, Permission::Read).await?;
        if matches!(access, ReadAccess::Workspace(_)) {
            tx.require_private_memory_promotion(id).await?;
        }
        let draft = tx.memory_promotion_draft(id).await?;
        if matches!(access, ReadAccess::Workspace(_)) {
            tx.recheck_memory_promotion(draft.knowledge_base_id, &draft.sources)
                .await?;
        }
        let review = tx.promotion_review(id).await?;
        let review = review.filter(|review| review.revision == draft.revision).map(|review| {
            json!({"state":review.state,"revision":review.revision,"job_id":review.job_id,"asset_id":review.asset_id})
        });
        tx.commit().await?;
        Ok(json!({
            "draft_id": id, "knowledge_base_id": draft.knowledge_base_id,
            "sources": draft.sources, "revision": draft.revision, "title": draft.content.title,
            "markdown": draft.content.markdown, "review": review,
        }))
    }

    pub async fn edit_memory_promotion(
        &self,
        auth: &AuthContext,
        key: &str,
        id: Uuid,
        input: EditMemoryPromotionInput,
    ) -> Result<Value> {
        let expected_revision = input.expected_revision;
        if expected_revision == 0 || expected_revision == u32::MAX {
            return Err(AppError::Invalid("invalid expected draft revision".into()));
        }
        let (mut tx, cached) = self
            .command(
                auth,
                Permission::Write,
                &format!("memory_promotion/{id}/edit"),
                key,
                &json!(input),
            )
            .await?;
        if let Some(receipt) = cached {
            return Ok(receipt);
        }
        let content = DraftContent {
            title: input.title,
            markdown: input.markdown,
        };
        content.validate()?;
        tx.require_private_memory_promotion(id).await?;
        let draft = tx.memory_promotion_draft(id).await?;
        tx.recheck_memory_promotion(draft.knowledge_base_id, &draft.sources)
            .await?;
        let revision = tx
            .write_memory_promotion_draft(id, expected_revision, &content)
            .await?;
        tx.audit("memory_promotion.edited", id, json!({"revision": revision}))
            .await?;
        Self::finish(tx, json!({"draft_id": id, "revision": revision})).await
    }
}
