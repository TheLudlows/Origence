//! Durable queue registration, claims, fencing, retries and settlement.
use super::*;

/// A job left in `processing` longer than this is treated as abandoned by a
/// crashed worker and requeued by the next claim (A2.5).
const PROCESSING_TIMEOUT_MS: i64 = 5 * 60 * 1000;

impl JobQueue for SqliteStore {
    async fn claim_next(&self) -> StorageResult<Option<ClaimedJob>> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(sqlite_err)?;
        let now = now_ms();
        // Requeue processing jobs abandoned by a crashed worker (A2.5).
        sqlite_db::query(
            "UPDATE oc_jobs SET state = 'pending', updated_at = ? \
             WHERE state = 'processing' AND NOT cancel_requested AND updated_at < ?",
        )
        .bind(now)
        .bind(now - PROCESSING_TIMEOUT_MS)
        .execute(&mut *tx)
        .await
        .map_err(sqlite_err)?;
        // Each class resumes after its own last committed claim. Keep large
        // payloads out of sorting and use the priority index when present.
        let mut cursors = self.claim_cursors.lock().await;
        let query = if self.has_derived_schema {
            sqlite_db::query_as(
                "SELECT tenant_id, workspace_id, id, operation IN ('build_derived','replan_derived') AS derived \
                 FROM oc_jobs INDEXED BY oc_jobs_derived_priority \
                 WHERE state IN ('pending', 'retry_wait') AND NOT cancel_requested \
                   AND (next_retry_at IS NULL OR next_retry_at <= ?) \
                 ORDER BY derived, CASE WHEN derived THEN (tenant_id, workspace_id) <= (?, ?) \
                                        ELSE (tenant_id, workspace_id) <= (?, ?) END, \
                          tenant_id, workspace_id, created_at, rowid LIMIT 1",
            )
            .bind(now)
            .bind(cursors.derived.0)
            .bind(cursors.derived.1)
        } else {
            sqlite_db::query_as(
                "SELECT tenant_id, workspace_id, id, 0 FROM oc_jobs \
                 WHERE state IN ('pending', 'retry_wait') AND NOT cancel_requested \
                   AND (next_retry_at IS NULL OR next_retry_at <= ?) \
                 ORDER BY (tenant_id, workspace_id) <= (?, ?), tenant_id, workspace_id, created_at, rowid LIMIT 1",
            )
            .bind(now)
        };
        let row: Option<(Uuid, Uuid, Uuid, bool)> = query
            .bind(cursors.ordinary.0)
            .bind(cursors.ordinary.1)
            .fetch_optional(&mut *tx)
            .await
            .map_err(sqlite_err)?;
        let Some((tenant_id, workspace_id, job_id, derived)) = row else {
            tx.commit().await.map_err(sqlite_err)?;
            return Ok(None);
        };
        let claimed: Option<(String, String, i64, i64, Uuid, Option<Uuid>, Option<Uuid>)> = sqlite_db::query_as(
            "UPDATE oc_jobs SET state = 'processing', run_token = run_token + 1, \
             attempt = attempt + 1, updated_at = ? \
             WHERE tenant_id = ? AND workspace_id = ? AND id = ? AND state IN ('pending', 'retry_wait') \
             RETURNING operation, payload, generation, run_token, created_by, asset_id, source_event_id",
        )
        .bind(now)
        .bind(tenant_id)
        .bind(workspace_id)
        .bind(job_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(sqlite_err)?;
        tx.commit().await.map_err(sqlite_err)?;
        let Some((kind, payload, generation, run_token, created_by, asset, source)) = claimed
        else {
            return Ok(None);
        };
        if derived {
            cursors.derived = (tenant_id, workspace_id);
        } else {
            cursors.ordinary = (tenant_id, workspace_id);
        }
        drop(cursors);
        // Recovery payloads may include a complete publication plan. Decode
        // outside both the storage transaction and the async executor thread;
        // malformed JSON still reaches the Worker's ordinary failure path.
        let payload = tokio::task::spawn_blocking(move || {
            serde_json::from_str(&payload).unwrap_or(Value::Null)
        })
        .await
        .map_err(|_| StorageError::Unavailable("job payload decoding task failed".into()))?;
        Ok(Some(ClaimedJob {
            scope: Scope {
                tenant_id,
                workspace_id,
            },
            job_id,
            kind,
            payload,
            generation,
            run_token,
            created_by,
            asset,
            source,
        }))
    }

    async fn settle(&self, claim: ClaimedJob, finish: JobFinish) -> StorageResult<()> {
        let now = now_ms();
        let (state, outcome, attempt, next_retry_at) = match finish {
            JobFinish::Completed => ("completed", Some("ok"), None, None),
            JobFinish::Failed => ("failed", Some("failed"), None, None),
            JobFinish::Cancelled => ("cancelled", Some("cancelled"), None, None),
            JobFinish::Retryable { attempt } => (
                "retry_wait",
                None,
                Some(attempt),
                Some(now + retry_delay(attempt)),
            ),
        };
        let result = sqlite_db::query(
            "UPDATE oc_jobs SET state = ?, outcome = ?, attempt = COALESCE(?, attempt), \
             next_retry_at = ?, updated_at = ? \
             WHERE tenant_id = ? AND workspace_id = ? AND id = ? AND generation = ? AND run_token = ? AND state = 'processing'",
        )
        .bind(state)
        .bind(outcome)
        .bind(attempt)
        .bind(next_retry_at)
        .bind(now)
        .bind(claim.scope.tenant_id)
        .bind(claim.scope.workspace_id)
        .bind(claim.job_id)
        .bind(claim.generation)
        .bind(claim.run_token)
        .execute(&self.pool)
        .await
        .map_err(sqlite_err)?;
        if result.rows_affected() == 0 {
            return Err(StorageError::Conflict("stale job claim".to_string()));
        }
        Ok(())
    }
}

impl SqliteTx {
    pub(super) async fn enqueue_inner(&mut self, work: WorkItem) -> StorageResult<()> {
        sqlite_db::query(
            "INSERT INTO oc_jobs(tenant_id, workspace_id, id, created_by, operation, payload, \
             state, run_token, generation, attempt, asset_id, source_event_id, cancel_requested, \
             created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, 'pending', 0, 1, 0, ?, ?, 0, ?, ?)",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(work.job_id)
        .bind(self.principal_id)
        .bind(work.kind)
        .bind(serde_json::to_string(&work.payload).unwrap_or_default())
        .bind(work.asset)
        .bind(work.source)
        .bind(now_ms())
        .bind(now_ms())
        .execute(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        Ok(())
    }

    pub(super) async fn cancel_affected_jobs_inner(&mut self) -> StorageResult<()> {
        use super::read_model::{self, AssociationKey};

        let now = now_ms();
        let jobs = sqlite_db::query(
            "SELECT id,asset_id,source_event_id FROM oc_jobs WHERE tenant_id=? AND workspace_id=? \
             AND operation<>'cleanup' AND state IN ('pending','processing','failed','retry_wait')",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .fetch_all(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        let mut asset_keys = Vec::with_capacity(jobs.len());
        let mut source_keys = Vec::with_capacity(jobs.len());
        for row in &jobs {
            asset_keys.push(vec![
                row.try_get::<AssociationKey>("asset_id")
                    .map_err(sqlite_err)?,
            ]);
            source_keys.push(vec![
                row.try_get::<AssociationKey>("source_event_id")
                    .map_err(sqlite_err)?,
            ]);
        }
        let assets = read_model::associate_rows(
            &mut self.tx,
            self.scope,
            "oc_assets",
            "id",
            read_model::MATCH_EVENT_SELECT,
            read_model::MATCH_EVENT_WHERE,
            "deleted",
            1,
            &asset_keys,
        )
        .await?;
        let sources = read_model::associate_rows(
            &mut self.tx,
            self.scope,
            "oc_events",
            "id",
            read_model::MATCH_EVENT_SELECT,
            read_model::MATCH_EVENT_WHERE,
            "state='retracted'",
            1,
            &source_keys,
        )
        .await?;
        let affected: std::collections::HashSet<_> = assets
            .into_iter()
            .chain(sources)
            .map(|(index, _)| index)
            .collect();
        let targets = jobs
            .iter()
            .enumerate()
            .filter(|(index, _)| affected.contains(index))
            .map(|(_, row)| row.try_get::<AssociationKey>("id").map_err(sqlite_err))
            .collect::<StorageResult<Vec<_>>>()?;
        // Prepare the mutation even with no targets. Raw keys retain native
        // equality; the original UPDATE never decoded a job UUID or target.
        for index in 0..targets.len().max(1) {
            sqlite_db::query(
                "UPDATE oc_jobs SET state='cancelled',cancel_requested=1,run_token=run_token+1,updated_at=? \
                 WHERE tenant_id=? AND workspace_id=? AND id=? AND operation<>'cleanup' \
                 AND state IN ('pending','processing','failed','retry_wait')",
            )
            .bind(now)
            .bind(self.scope.tenant_id)
            .bind(self.scope.workspace_id)
            .bind(targets.get(index).cloned())
            .execute(&mut *self.tx)
            .await
            .map_err(sqlite_err)?;
        }
        Ok(())
    }

    pub(super) async fn job_row_inner(&mut self, id: Uuid) -> StorageResult<Value> {
        self.require_private_job(id).await?;
        let row: Option<(Uuid, String, String, Option<Uuid>, Option<Uuid>)> = sqlite_db::query_as(
            "SELECT created_by, state, operation, asset_id, source_event_id FROM oc_jobs \
             WHERE tenant_id = ? AND workspace_id = ? AND id = ?",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(id)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        let Some((created_by, state, operation, asset, source)) = row else {
            return Err(StorageError::NotFound);
        };
        Ok(json!({
            "created_by": created_by,
            "state": state,
            "operation": operation,
            "asset_id": asset,
            "source_event_id": source,
        }))
    }

    pub(super) async fn set_job_action_inner(
        &mut self,
        id: Uuid,
        action: &str,
    ) -> StorageResult<i64> {
        sqlite_db::query_scalar(
            "UPDATE oc_jobs SET state = ?, generation = generation + 1, run_token = run_token + 1, \
                    cancel_requested = ?, error_code = NULL, next_retry_at = NULL, attempt = 0, updated_at = ? \
             WHERE tenant_id = ? AND workspace_id = ? AND id = ? RETURNING generation",
        )
        .bind(if action == "cancel" {
            "cancelled"
        } else {
            "pending"
        })
        .bind(action == "cancel")
        .bind(now_ms())
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(id)
        .fetch_one(&mut *self.tx)
        .await
        .map_err(sqlite_err)
    }

    pub(super) async fn job_view_inner(&mut self, id: Uuid) -> StorageResult<Value> {
        self.require_private_job(id).await?;
        self.scoped_job_view(id).await
    }

    pub(crate) async fn scoped_job_view(&mut self, id: Uuid) -> StorageResult<Value> {
        let row: Option<(Uuid, String, String, i64, Option<String>, Option<String>, Option<String>, bool, i64)> = sqlite_db::query_as(
            "SELECT id, operation, state, generation, outcome, result, error_code, cancel_requested, updated_at \
             FROM oc_jobs WHERE tenant_id = ? AND workspace_id = ? AND id = ?",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(id)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        let Some((
            job_id,
            operation,
            state,
            generation,
            outcome,
            result,
            error_code,
            cancel_requested,
            updated_at,
        )) = row
        else {
            return Err(StorageError::NotFound);
        };
        Ok(json!({
            "id": job_id,
            "operation": operation,
            "state": state,
            "generation": generation,
            "outcome": outcome,
            "result": result.and_then(|s| serde_json::from_str::<Value>(&s).ok()),
            "error_code": error_code,
            "cancel_requested": cancel_requested,
            "updated_at": updated_at,
        }))
    }

    pub(super) async fn active_job_inner(
        &mut self,
        job: Uuid,
        generation: i64,
        run_token: i64,
    ) -> StorageResult<bool> {
        sqlite_db::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM oc_jobs WHERE tenant_id = ? AND workspace_id = ? AND id = ? AND generation = ? AND run_token = ? AND state = 'processing' AND NOT cancel_requested)",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(job)
        .bind(generation)
        .bind(run_token)
        .fetch_one(&mut *self.tx)
        .await
        .map_err(sqlite_err)
    }

    pub(super) async fn settle_completed_inner(
        &mut self,
        job: Uuid,
        outcome: &str,
        result: &Value,
    ) -> StorageResult<()> {
        // Once committed, only message batches still need their original
        // receipt identity and chunk membership for live readiness checks.
        sqlite_db::query(
            "UPDATE oc_jobs SET state = 'completed', outcome = ?, result = ?, error_code = NULL, updated_at = ?, \
             payload = CASE WHEN operation = 'message_batch_ingest' THEN json_set(payload,'$.publication',json_object( \
                 'generation',json_extract(payload,'$.publication.generation'), \
                 'profile',json_extract(payload,'$.publication.profile'), \
                 'receipt_metadata',json_extract(payload,'$.publication.receipt_metadata'), \
                 'memories',json_array(json_object( \
                     'asset',json_extract(payload,'$.publication.memories[0].asset'), \
                     'version',json_extract(payload,'$.publication.memories[0].version'), \
                     'chunks',json((SELECT json_group_array(json_object('id',json_extract(value,'$.id')) ORDER BY key) \
                         FROM json_each(payload,'$.publication.memories[0].chunks'))))))) \
             ELSE json_remove(payload,'$.publication','$.lexical_publication','$.consolidation_plan','$.semantic_capture_plan','$.semantic_members') END \
             WHERE tenant_id = ? AND workspace_id = ? AND id = ?",
        )
        .bind(outcome)
        .bind(serde_json::to_string(result).unwrap_or_default())
        .bind(now_ms())
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(job)
        .execute(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        Ok(())
    }
}
