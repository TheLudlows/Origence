//! Approval and the binding to the ordinary knowledge ingest job.
use super::*;

pub(crate) struct PromotionReview {
    pub revision: u32,
    pub state: String,
    pub digest: String,
    pub job_id: Option<Uuid>,
    pub asset_id: Option<Uuid>,
}

impl SqliteTx {
    pub(crate) async fn is_promotion_asset(&mut self, asset: Uuid) -> StorageResult<bool> {
        sqlite_db::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM oc_memory_promotion_drafts
             WHERE tenant_id=? AND workspace_id=? AND publication_asset_id=?)",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(asset)
        .fetch_one(&mut *self.tx)
        .await
        .map_err(sqlite_err)
    }

    pub(crate) async fn promotion_review(
        &mut self,
        id: Uuid,
    ) -> StorageResult<Option<PromotionReview>> {
        let row: Option<(u32, String, String, Option<Uuid>, Option<Uuid>)> = sqlite_db::query_as(
            "SELECT review_revision,review_state,review_digest,publication_job_id,publication_asset_id
             FROM oc_memory_promotion_drafts WHERE tenant_id=? AND workspace_id=? AND id=?
             AND review_state IS NOT NULL",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(id)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        Ok(row.map(
            |(revision, state, digest, job_id, asset_id)| PromotionReview {
                revision,
                state,
                digest,
                job_id,
                asset_id,
            },
        ))
    }

    pub(crate) async fn submit_promotion_review(
        &mut self,
        id: Uuid,
        revision: u32,
        digest: &str,
    ) -> StorageResult<()> {
        let changed = sqlite_db::query(
            "UPDATE oc_memory_promotion_drafts
             SET review_revision=?,review_state='submitted',review_digest=?
             WHERE tenant_id=? AND workspace_id=? AND id=? AND revision=?
             AND publication_job_id IS NULL AND review_revision IS NOT ?",
        )
        .bind(i64::from(revision))
        .bind(digest)
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(id)
        .bind(i64::from(revision))
        .bind(i64::from(revision))
        .execute(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        require_one(changed.rows_affected())
    }

    pub(crate) async fn set_promotion_review_state(
        &mut self,
        id: Uuid,
        revision: u32,
        from: &str,
        to: &str,
    ) -> StorageResult<()> {
        let changed = sqlite_db::query(
            "UPDATE oc_memory_promotion_drafts SET review_state=? WHERE tenant_id=? AND workspace_id=?
             AND id=? AND revision=? AND review_revision=revision AND review_state=?
             AND publication_job_id IS NULL",
        )
        .bind(to)
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(id)
        .bind(i64::from(revision))
        .bind(from)
        .execute(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        require_one(changed.rows_affected())
    }

    pub(crate) async fn bind_promotion_publication(
        &mut self,
        id: Uuid,
        revision: u32,
        job: Uuid,
        asset: Uuid,
    ) -> StorageResult<()> {
        let changed = sqlite_db::query(
            "UPDATE oc_memory_promotion_drafts SET publication_job_id=?,publication_asset_id=?
             WHERE tenant_id=? AND workspace_id=? AND id=? AND revision=?
             AND review_revision=revision AND review_state='approved' AND publication_job_id IS NULL",
        )
        .bind(job)
        .bind(asset)
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(id)
        .bind(i64::from(revision))
        .execute(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        require_one(changed.rows_affected())
    }

    pub(crate) async fn guard_promotion_publication(&mut self, job: Uuid) -> StorageResult<bool> {
        let id: Option<Uuid> = sqlite_db::query_scalar(
            "SELECT id FROM oc_memory_promotion_drafts WHERE tenant_id=? AND workspace_id=?
             AND publication_job_id=?",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(job)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        let Some(id) = id else {
            return Ok(false);
        };
        self.require_private_memory_promotion(id).await?;
        let draft = self.memory_promotion_draft(id).await?;
        let review = self
            .promotion_review(id)
            .await?
            .ok_or(StorageError::NotFound)?;
        if review.state != "approved"
            || review.revision != draft.revision
            || review.digest != draft.content.review_digest()
        {
            return Err(StorageError::Conflict("promotion approval changed".into()));
        }
        let asset = self
            .asset_metadata(review.asset_id.ok_or(StorageError::NotFound)?)
            .await?;
        if asset["kind"] != "knowledge"
            || asset["knowledge_base_id"] != json!(draft.knowledge_base_id)
        {
            return Err(StorageError::Conflict("promotion target changed".into()));
        }
        self.recheck_memory_promotion(draft.knowledge_base_id, &draft.sources)
            .await?;
        Ok(true)
    }

    pub(crate) async fn cancel_promotion_publication(&mut self, job: Uuid) -> StorageResult<()> {
        sqlite_db::query(
            "UPDATE oc_memory_promotion_drafts SET review_state='cancelled'
             WHERE tenant_id=? AND workspace_id=? AND publication_job_id=?",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(job)
        .execute(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        Ok(())
    }

    // The caller has already checked that the first knowledge version is live.
    pub(crate) async fn visible_promotion_sources(
        &mut self,
        asset: Uuid,
        version_source: Uuid,
    ) -> StorageResult<Option<Vec<PromotionSource>>> {
        let selection: Option<(Uuid, String)> = sqlite_db::query_as(
            "SELECT publication_job_id,sources FROM oc_memory_promotion_drafts WHERE tenant_id=? AND workspace_id=?
             AND publication_asset_id=? AND review_state='approved'",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(asset)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        let Some((job, sources)) = selection else {
            return Ok(None);
        };
        let committed: bool = sqlite_db::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM oc_jobs WHERE tenant_id=? AND workspace_id=? AND id=?
             AND asset_id=? AND source_event_id=? AND state='completed' AND outcome='published')",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(job)
        .bind(asset)
        .bind(version_source)
        .fetch_one(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        if !committed {
            return Ok(None);
        }
        let sources: Vec<PromotionSource> =
            serde_json::from_str(&sources).map_err(|_| invalid_sources())?;
        let mut visible = Vec::with_capacity(sources.len());
        for source in sources {
            match self.promotable_memory_source(&source.memory).await {
                Ok(id) if id == source.source_event_id => {}
                Ok(_) | Err(StorageError::NotFound | StorageError::Forbidden) => continue,
                Err(error) => return Err(error),
            }
            match self.require_source_reader(source.source_event_id).await {
                Ok(()) => match self.require_private_source(source.source_event_id).await {
                    Ok(()) => visible.push(source),
                    Err(StorageError::NotFound | StorageError::Forbidden) => {}
                    Err(error) => return Err(error),
                },
                Err(StorageError::NotFound | StorageError::Forbidden) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(Some(visible))
    }
}

fn require_one(changed: u64) -> StorageResult<()> {
    if changed != 1 {
        return Err(StorageError::Conflict(
            "promotion review state changed".into(),
        ));
    }
    Ok(())
}
