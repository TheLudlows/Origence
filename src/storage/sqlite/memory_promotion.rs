use super::*;
use crate::memory_promotion::{DraftContent, MemoryVersion, PromotionSource};
#[cfg(feature = "host")]
mod publication;

pub(crate) struct PromotionSelection {
    pub knowledge_base_id: Uuid,
    pub sources: Vec<PromotionSource>,
}

pub(crate) struct PromotionDraft {
    pub knowledge_base_id: Uuid,
    pub sources: Vec<PromotionSource>,
    pub revision: u32,
    pub content: DraftContent,
}

impl SqliteTx {
    pub(crate) async fn check_promotable_memory(
        &mut self,
        memory: &MemoryVersion,
    ) -> StorageResult<Uuid> {
        self.require_content_owner("asset", memory.asset_id).await?;
        let source = self.promotable_memory_source(memory).await?;
        self.require_content_owner("event", source).await?;
        Ok(source)
    }

    async fn promotable_memory_source(&mut self, memory: &MemoryVersion) -> StorageResult<Uuid> {
        let version = self
            .asset_view_inner(memory.asset_id, Some(memory.version))
            .await?;
        if version["kind"] != "memory"
            || version["content_hash"].as_str() != Some(&memory.content_sha256)
        {
            return Err(StorageError::NotFound);
        }
        serde_json::from_value(version["source_event_id"].clone())
            .map_err(|_| StorageError::Unavailable("invalid promotion source identity".into()))
    }

    pub(crate) async fn recheck_memory_promotion(
        &mut self,
        knowledge_base_id: Uuid,
        sources: &[PromotionSource],
    ) -> StorageResult<()> {
        self.require_knowledge_base(Some(knowledge_base_id)).await?;
        for source in sources {
            if self.check_promotable_memory(&source.memory).await? != source.source_event_id {
                return Err(StorageError::NotFound);
            }
        }
        Ok(())
    }

    pub(crate) async fn insert_memory_promotion(
        &mut self,
        id: Uuid,
        owner: Uuid,
        knowledge_base_id: Uuid,
        sources: &[PromotionSource],
    ) -> StorageResult<()> {
        sqlite_db::query(
            "INSERT INTO oc_memory_promotion_drafts(tenant_id,workspace_id,id,owner_key_id,knowledge_base_id,sources)
             VALUES(?,?,?,?,?,?)",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(id)
        .bind(owner)
        .bind(knowledge_base_id)
        .bind(serde_json::to_string(sources).map_err(|_| invalid_sources())?)
        .execute(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        Ok(())
    }

    pub(crate) async fn memory_promotion_selection(
        &mut self,
        id: Uuid,
    ) -> StorageResult<PromotionSelection> {
        let (knowledge_base_id, sources): (Uuid, String) = sqlite_db::query_as(
            "SELECT knowledge_base_id,sources FROM oc_memory_promotion_drafts
             WHERE tenant_id=? AND workspace_id=? AND id=?",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(id)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)?
        .ok_or(StorageError::NotFound)?;
        Ok(PromotionSelection {
            knowledge_base_id,
            sources: serde_json::from_str(&sources).map_err(|_| invalid_sources())?,
        })
    }

    pub(crate) async fn memory_promotion_draft(
        &mut self,
        id: Uuid,
    ) -> StorageResult<PromotionDraft> {
        let (knowledge_base_id, sources, revision, title, markdown): (Uuid, String, u32, String, String) =
            sqlite_db::query_as(
                "SELECT knowledge_base_id,sources,revision,title,markdown FROM oc_memory_promotion_drafts
                 WHERE tenant_id=? AND workspace_id=? AND id=? AND revision>0",
            )
            .bind(self.scope.tenant_id)
            .bind(self.scope.workspace_id)
            .bind(id)
            .fetch_optional(&mut *self.tx)
            .await
            .map_err(sqlite_err)?
            .ok_or(StorageError::NotFound)?;
        Ok(PromotionDraft {
            knowledge_base_id,
            sources: serde_json::from_str(&sources).map_err(|_| invalid_sources())?,
            revision,
            content: DraftContent { title, markdown },
        })
    }

    pub(crate) async fn write_memory_promotion_draft(
        &mut self,
        id: Uuid,
        expected_revision: u32,
        content: &DraftContent,
    ) -> StorageResult<u32> {
        sqlite_db::query_scalar(
            "UPDATE oc_memory_promotion_drafts SET revision=revision+1,title=?,markdown=?
             WHERE tenant_id=? AND workspace_id=? AND id=? AND revision=?
             AND publication_job_id IS NULL RETURNING revision",
        )
        .bind(&content.title)
        .bind(&content.markdown)
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(id)
        .bind(i64::from(expected_revision))
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)?
        .ok_or_else(|| StorageError::Conflict("memory promotion draft revision changed".into()))
    }
}

fn invalid_sources() -> StorageError {
    StorageError::Unavailable("invalid memory promotion sources".into())
}
