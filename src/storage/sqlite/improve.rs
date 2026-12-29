//! Durable, scoped feedback snapshots, immutable plans and learning provenance.
use super::*;
use crate::learning::{
    FrozenFeedback, FrozenSnapshot, FrozenTurn, ImproveInput, ImproveRun, LearningCandidate,
    MAX_CANDIDATES, MAX_SNAPSHOT_BYTES, SkippedFeedback,
};
use crate::session::FeedbackInput;

pub(super) const SCHEMA: &str = include_str!("../learning-schema.sql");
pub(super) const CATALOG_SCHEMA: &str = include_str!("../learning-catalog-schema.sql");

pub(super) async fn available(conn: &mut Connection) -> StorageResult<bool> {
    // All three reads are intentional: an earlier true arm must not hide a
    // missing-table/backend error that the original statement had to prepare.
    let schema: bool = sqlite_db::query_scalar("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name IN ('oc_improve_cursors','oc_improve_runs','oc_learnings','oc_learning_support'))")
        .fetch_one(&mut *conn).await.map_err(sqlite_err)?;
    let events: bool =
        sqlite_db::query_scalar("SELECT EXISTS(SELECT 1 FROM oc_events WHERE kind='learning')")
            .fetch_one(&mut *conn)
            .await
            .map_err(sqlite_err)?;
    let jobs: bool =
        sqlite_db::query_scalar("SELECT EXISTS(SELECT 1 FROM oc_jobs WHERE operation='improve')")
            .fetch_one(&mut *conn)
            .await
            .map_err(sqlite_err)?;
    Ok(schema || events || jobs)
}

/// Metadata-only associations share the caller's existing transaction. Keep
/// each relation's original predicates in SQL and combine only their results.
pub(super) async fn learning_ingest_valid(
    conn: &mut Connection,
    scope: Scope,
    asset: Uuid,
    source: Uuid,
    job: Uuid,
) -> StorageResult<bool> {
    let asset_valid: bool = sqlite_db::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM oc_assets WHERE tenant_id=? AND workspace_id=? AND id=? AND kind='knowledge' AND deleted=0)",
    )
    .bind(scope.tenant_id)
    .bind(scope.workspace_id)
    .bind(asset)
    .fetch_one(&mut *conn)
    .await
    .map_err(sqlite_err)?;
    if !asset_valid {
        return Ok(false);
    }
    let source_valid: bool = sqlite_db::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM oc_events WHERE tenant_id=? AND workspace_id=? AND id=? AND kind='learning' AND state='active')",
    )
    .bind(scope.tenant_id)
    .bind(scope.workspace_id)
    .bind(source)
    .fetch_one(&mut *conn)
    .await
    .map_err(sqlite_err)?;
    if !source_valid {
        return Ok(false);
    }
    let job_valid: bool = sqlite_db::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM oc_jobs WHERE tenant_id=? AND workspace_id=? AND id=? AND asset_id=? AND source_event_id=? AND operation='ingest' AND cancel_requested=0 AND state IN ('pending','processing','retry_wait'))",
    )
    .bind(scope.tenant_id)
    .bind(scope.workspace_id)
    .bind(job)
    .bind(asset)
    .bind(source)
    .fetch_one(conn)
    .await
    .map_err(sqlite_err)?;
    Ok(job_valid)
}

pub(super) async fn learning_publication_ready(
    conn: &mut Connection,
    scope: Scope,
    learning: Uuid,
) -> StorageResult<bool> {
    use super::read_model::AssociationKey;

    let row = sqlite_db::query(
        "SELECT asset_id,source_event_id,ingest_job_id FROM oc_learnings WHERE tenant_id=? AND workspace_id=? AND id=?",
    )
    .bind(scope.tenant_id)
    .bind(scope.workspace_id)
    .bind(learning)
    .fetch_optional(&mut *conn)
    .await
    .map_err(sqlite_err)?;
    if row.is_none() {
        return Ok(false);
    }
    let key = |column| -> StorageResult<Option<AssociationKey>> {
        row.as_ref()
            .map(|row| row.try_get(column).map_err(sqlite_err))
            .transpose()
    };
    let asset = key("asset_id")?;
    let source = key("source_event_id")?;
    let job = key("ingest_job_id")?;
    let current: Option<AssociationKey> = sqlite_db::query_scalar(
        "SELECT current_version FROM oc_assets WHERE tenant_id=? AND workspace_id=? AND id=?",
    )
    .bind(scope.tenant_id)
    .bind(scope.workspace_id)
    .bind(asset.clone())
    .fetch_optional(&mut *conn)
    .await
    .map_err(sqlite_err)?;
    let version_ready: bool = sqlite_db::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM oc_versions WHERE tenant_id=? AND workspace_id=? AND asset_id=? AND version=? AND source_event_id=?)",
    )
    .bind(scope.tenant_id)
    .bind(scope.workspace_id)
    .bind(asset.clone())
    .bind(current.clone())
    .bind(source)
    .fetch_one(&mut *conn)
    .await
    .map_err(sqlite_err)?;
    let job_ready: bool = sqlite_db::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM oc_jobs WHERE tenant_id=? AND workspace_id=? AND id=? AND state='completed' AND outcome='published' AND cancel_requested=0)",
    )
    .bind(scope.tenant_id)
    .bind(scope.workspace_id)
    .bind(job)
    .fetch_one(&mut *conn)
    .await
    .map_err(sqlite_err)?;
    let chunk_ready: bool = sqlite_db::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM oc_chunks WHERE tenant_id=? AND workspace_id=? AND asset_id=? AND version=?)",
    )
    .bind(scope.tenant_id)
    .bind(scope.workspace_id)
    .bind(asset)
    .bind(current)
    .fetch_one(conn)
    .await
    .map_err(sqlite_err)?;
    Ok(version_ready && job_ready && chunk_ready)
}

pub(super) async fn unfinished_learning_jobs(
    conn: &mut Connection,
    scope: Scope,
    improve: Uuid,
) -> StorageResult<Vec<Uuid>> {
    use super::read_model::{self, AssociationKey};

    let rows = sqlite_db::query(
        "SELECT ingest_job_id FROM oc_learnings WHERE tenant_id=? AND workspace_id=? AND improve_id=? AND status!='published'",
    )
    .bind(scope.tenant_id)
    .bind(scope.workspace_id)
    .bind(improve)
    .fetch_all(&mut *conn)
    .await
    .map_err(sqlite_err)?;
    let keys = rows
        .iter()
        .map(|row| {
            Ok(vec![
                row.try_get::<AssociationKey>("ingest_job_id")
                    .map_err(sqlite_err)?,
            ])
        })
        .collect::<StorageResult<Vec<_>>>()?;
    read_model::associate_rows(
        conn,
        scope,
        "oc_jobs",
        "id",
        read_model::MATCH_EVENT_SELECT,
        read_model::MATCH_EVENT_WHERE,
        "state NOT IN ('completed','cancelled','superseded')",
        1,
        &keys,
    )
    .await?
    .into_iter()
    .map(|(_, row)| row.try_get("id").map_err(sqlite_err))
    .collect()
}

pub(super) async fn cancelled_improve_job(
    conn: &mut Connection,
    scope: Scope,
    job: Uuid,
) -> StorageResult<bool> {
    use super::read_model::AssociationKey;

    let parent: bool = sqlite_db::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM oc_improve_runs WHERE tenant_id=? AND workspace_id=? AND job_id=? AND status='cancelled')",
    )
    .bind(scope.tenant_id)
    .bind(scope.workspace_id)
    .bind(job)
    .fetch_one(&mut *conn)
    .await
    .map_err(sqlite_err)?;
    if parent {
        return Ok(true);
    }
    let runs: Vec<AssociationKey> = sqlite_db::query_scalar(
        "SELECT improve_id FROM oc_learnings WHERE tenant_id=? AND workspace_id=? AND ingest_job_id=?",
    )
    .bind(scope.tenant_id)
    .bind(scope.workspace_id)
    .bind(job)
    .fetch_all(&mut *conn)
    .await
    .map_err(sqlite_err)?;
    let mut child = false;
    // The catalog's ingest_job_id is unique. Retaining every returned raw key
    // also preserves EXISTS semantics for diagnostic fixtures without that key.
    for index in 0..runs.len() {
        let cancelled: bool = sqlite_db::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM oc_improve_runs WHERE tenant_id=? AND workspace_id=? AND improve_id=? AND status='cancelled')",
        )
        .bind(scope.tenant_id)
        .bind(scope.workspace_id)
        .bind(runs.get(index).cloned())
        .fetch_one(&mut *conn)
        .await
        .map_err(sqlite_err)?;
        child |= cancelled;
    }
    Ok(child)
}

fn decode<T: serde::de::DeserializeOwned>(body: &str) -> StorageResult<T> {
    serde_json::from_str(body)
        .map_err(|_| StorageError::Unavailable("invalid learning record".into()))
}

fn encode<T: serde::Serialize>(value: &T) -> StorageResult<String> {
    serde_json::to_string(value)
        .map_err(|_| StorageError::Unavailable("invalid learning record".into()))
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ProposalPlan {
    candidates: Vec<LearningCandidate>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct VerificationPlan {
    decisions: Vec<Decision>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Decision {
    candidate: usize,
    accepted: bool,
    reason: String,
}

fn fingerprint(candidate: &LearningCandidate) -> StorageResult<String> {
    let canonical = encode(&(&candidate.statement, &candidate.conditions))?;
    Ok(format!("{:x}", Sha256::digest(canonical.as_bytes())))
}

fn proposals(run: &ImproveRun, value: &Value) -> StorageResult<ProposalPlan> {
    let body = encode(value)?;
    if body.len() > MAX_SNAPSHOT_BYTES {
        return Err(StorageError::InvalidArgument(
            "learning proposal plan exceeds 131072 bytes",
        ));
    }
    let plan: ProposalPlan = decode(&body)?;
    if plan.candidates.len() > MAX_CANDIDATES {
        return Err(StorageError::InvalidArgument(
            "at most 8 learning candidates are allowed",
        ));
    }
    for (index, candidate) in plan.candidates.iter().enumerate() {
        candidate
            .validate_references(&run.snapshot, &run.conditions)
            .map_err(StorageError::InvalidArgument)?;
        if plan.candidates[..index].contains(candidate) {
            return Err(StorageError::InvalidArgument(
                "duplicate learning candidate",
            ));
        }
    }
    Ok(plan)
}

fn verification(
    run: &ImproveRun,
    value: &Value,
) -> StorageResult<(ProposalPlan, VerificationPlan)> {
    let proposal = run
        .proposal_plan
        .as_ref()
        .ok_or_else(|| StorageError::Conflict("proposal plan is not saved".into()))?;
    let proposal = proposals(run, proposal)?;
    let plan = verification_decisions(value, proposal.candidates.len())?;
    Ok((proposal, plan))
}

fn verification_decisions(
    value: &Value,
    candidate_count: usize,
) -> StorageResult<VerificationPlan> {
    if candidate_count > MAX_CANDIDATES {
        return Err(StorageError::InvalidArgument(
            "invalid learning candidate count",
        ));
    }
    let body = encode(value)?;
    if body.len() > MAX_SNAPSHOT_BYTES {
        return Err(StorageError::InvalidArgument(
            "learning verification plan exceeds 131072 bytes",
        ));
    }
    let plan: VerificationPlan = decode(&body)?;
    if plan.decisions.len() != candidate_count {
        return Err(StorageError::InvalidArgument(
            "verification must account for every candidate",
        ));
    }
    let mut seen = std::collections::HashSet::new();
    for decision in &plan.decisions {
        if decision.candidate >= candidate_count
            || !seen.insert(decision.candidate)
            || ![
                "supported",
                "unsupported",
                "conditions_mismatch",
                "conflicting",
                "unsafe",
                "duplicate",
            ]
            .contains(&decision.reason.as_str())
            || decision.accepted != (decision.reason == "supported")
        {
            return Err(StorageError::InvalidArgument(
                "invalid learning verification decision",
            ));
        }
    }
    Ok(plan)
}

impl SqliteTx {
    async fn require_improve(&mut self) -> StorageResult<()> {
        if !available(&mut self.tx).await? {
            return Err(StorageError::Unavailable(
                "feedback learning requires a new database".into(),
            ));
        }
        Ok(())
    }

    #[cfg(feature = "host")]
    pub(crate) async fn create_direct_learning(
        &mut self,
        asset: Uuid,
        source: Uuid,
        job: Uuid,
        candidate: &LearningCandidate,
        basis: &crate::learning::ExperienceBasis,
    ) -> StorageResult<Value> {
        if self
            .find_learning_duplicate(candidate, true)
            .await?
            .is_some()
        {
            return Err(StorageError::Conflict("learning already registered".into()));
        }
        if !learning_ingest_valid(&mut self.tx, self.scope, asset, source, job).await? {
            return Err(StorageError::Conflict(
                "learning requires its registered knowledge ingestion".into(),
            ));
        }
        let id = Uuid::new_v4();
        sqlite_db::query("INSERT INTO oc_learnings(tenant_id,workspace_id,id,basis,asset_id,source_event_id,ingest_job_id,candidate,fingerprint,created_by,created_at) VALUES(?,?,?,?,?,?,?,?,?,?,?)")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(id).bind(encode(basis)?)
            .bind(asset).bind(source).bind(job).bind(encode(candidate)?).bind(fingerprint(candidate)?)
            .bind(self.principal_id).bind(now_ms())
            .execute(&mut *self.tx).await.map_err(sqlite_err)?;
        self.audit(
            "learning.accepted",
            id,
            json!({"asset_id":asset,"source_event_id":source,"ingest_job_id":job}),
        )
        .await?;
        Ok(
            json!({"learning_id":id,"asset_id":asset,"source_event_id":source,"job_id":job,"status":"accepted"}),
        )
    }

    async fn frozen_turn(
        &mut self,
        session: Uuid,
        turn: Uuid,
    ) -> StorageResult<Option<(FrozenTurn, usize)>> {
        let (source, used_evidence) = self.visible_turn_support(session, turn).await?;
        let (reported, body_bytes) = self.archive_body_metadata(session, turn).await?;
        if !reported {
            return Ok(None);
        }
        Ok(Some((
            FrozenTurn {
                session_id: session,
                turn_id: turn,
                source_event_id: source,
                question: String::new(),
                answer: String::new(),
                used_evidence,
            },
            body_bytes + r#","question":"","answer":""#.len(),
        )))
    }

    /// Accept and freeze in the same transaction as registration of `job_id`.
    /// A deferred FK ensures neither the run nor its parent job can commit alone.
    pub async fn accept_improve(
        &mut self,
        session: Uuid,
        input: &ImproveInput,
        request_hash: &str,
        job_id: Uuid,
    ) -> StorageResult<ImproveRun> {
        self.check_permission(Permission::Write).await?;
        self.require_improve().await?;
        self.require_private_session(session).await?;
        input.validate().map_err(StorageError::InvalidArgument)?;
        if session.is_nil() || job_id.is_nil() {
            return Err(StorageError::InvalidArgument(
                "session and job identifiers must be non-nil",
            ));
        }
        let existing: Option<(Uuid, String, String)> = sqlite_db::query_as("SELECT session_id,request_hash,request FROM oc_improve_runs WHERE tenant_id=? AND workspace_id=? AND improve_id=?")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(input.improve_id)
            .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
        if let Some((stored_session, hash, request)) = existing {
            if stored_session != session
                || hash != request_hash
                || decode::<ImproveInput>(&request)? != *input
            {
                return Err(StorageError::Conflict(
                    "improve request is immutable".into(),
                ));
            }
            let run = self.improve_run(session, input.improve_id).await?;
            self.require_improve_snapshot_visible(&run).await?;
            return Ok(run);
        }
        let session_exists: bool = sqlite_db::query_scalar("SELECT EXISTS(SELECT 1 FROM oc_session_turns WHERE tenant_id=? AND workspace_id=? AND session_id=?)")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(session)
            .fetch_one(&mut *self.tx).await.map_err(sqlite_err)?;
        if !session_exists {
            return Err(StorageError::NotFound);
        }
        let unfinished: bool = sqlite_db::query_scalar("SELECT EXISTS(SELECT 1 FROM oc_improve_runs WHERE tenant_id=? AND workspace_id=? AND session_id=? AND status IN ('accepted','publishing'))")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(session)
            .fetch_one(&mut *self.tx).await.map_err(sqlite_err)?;
        if unfinished {
            return Err(StorageError::Conflict(
                "session already has an unfinished improve run".into(),
            ));
        }
        sqlite_db::query("INSERT INTO oc_improve_cursors(tenant_id,workspace_id,session_id,feedback_sequence) VALUES(?,?,?,0) ON CONFLICT DO NOTHING")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(session)
            .execute(&mut *self.tx).await.map_err(sqlite_err)?;
        let lower: i64 = sqlite_db::query_scalar("SELECT feedback_sequence FROM oc_improve_cursors WHERE tenant_id=? AND workspace_id=? AND session_id=?")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(session)
            .fetch_one(&mut *self.tx).await.map_err(sqlite_err)?;
        let rows: Vec<(i64, Uuid, Uuid, Uuid, String)> = sqlite_db::query_as("SELECT feedback_sequence,principal_id,feedback_id,turn_id,feedback FROM oc_feedback WHERE tenant_id=? AND workspace_id=? AND session_id=? AND feedback_sequence>? ORDER BY feedback_sequence LIMIT ?")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(session)
            .bind(lower).bind(input.max_feedback as i64)
            .fetch_all(&mut *self.tx).await.map_err(sqlite_err)?;
        let mut snapshot = FrozenSnapshot::default();
        let mut target = lower;
        let mut body_budget = 0;
        for (sequence, principal_id, feedback_id, turn_id, body) in rows {
            let skip_reason = match self.frozen_turn(session, turn_id).await {
                Ok(Some((turn, body_bytes))) => {
                    body_budget += body_bytes;
                    let feedback: FeedbackInput = decode(&body)?;
                    if feedback.feedback_id != feedback_id {
                        return Err(StorageError::Unavailable(
                            "invalid frozen feedback identity".into(),
                        ));
                    }
                    snapshot.items.push(FrozenFeedback {
                        sequence,
                        principal_id,
                        feedback,
                        turn,
                    });
                    if encode(&snapshot)?.len() + body_budget > MAX_SNAPSHOT_BYTES
                        || encode(
                            &json!({"conditions":input.conditions,"feedback":snapshot.items}),
                        )?
                        .len()
                            + body_budget
                            > MAX_SNAPSHOT_BYTES
                    {
                        snapshot.items.pop();
                        if snapshot.items.is_empty() {
                            return Err(StorageError::InvalidArgument(
                                "first feedback snapshot exceeds 131072 bytes",
                            ));
                        }
                        break;
                    }
                    None
                }
                Ok(None) => Some("evidence_use_unknown"),
                Err(StorageError::NotFound) => Some("source_not_visible"),
                Err(error) => return Err(error),
            };
            if let Some(reason) = skip_reason {
                snapshot.skipped.push(SkippedFeedback {
                    sequence,
                    principal_id,
                    feedback_id,
                    turn_id,
                    reason: reason.into(),
                });
                if encode(&snapshot)?.len() > MAX_SNAPSHOT_BYTES {
                    snapshot.skipped.pop();
                    break;
                }
            }
            target = sequence;
        }
        sqlite_db::query("INSERT INTO oc_improve_runs(tenant_id,workspace_id,improve_id,session_id,job_id,request_hash,request,snapshot,lower_sequence,target_sequence,created_by,created_at) VALUES(?,?,?,?,?,?,?,?,?,?,?,?)")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(input.improve_id).bind(session).bind(job_id)
            .bind(request_hash).bind(encode(input)?).bind(encode(&snapshot)?).bind(lower).bind(target)
            .bind(self.principal_id).bind(now_ms()).execute(&mut *self.tx).await.map_err(sqlite_err)?;
        self.audit("session.improve_accepted", input.improve_id,
            json!({"session_id":session,"job_id":job_id,"lower_sequence":lower,"target_sequence":target,"feedback_count":snapshot.items.len(),"skipped_count":snapshot.skipped.len()})).await?;
        self.improve_run(session, input.improve_id).await
    }

    pub async fn lookup_improve(&mut self, improve_id: Uuid) -> StorageResult<ImproveRun> {
        self.check_permission(Permission::Write).await?;
        self.require_improve().await?;
        let row: Option<(Uuid, Uuid, String, i64, i64, String, Option<String>, Option<String>, String)> = sqlite_db::query_as("SELECT session_id,job_id,request,lower_sequence,target_sequence,snapshot,proposal_plan,verification_plan,status FROM oc_improve_runs WHERE tenant_id=? AND workspace_id=? AND improve_id=?")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(improve_id)
            .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
        let (
            session_id,
            job_id,
            request,
            lower_sequence,
            target_sequence,
            snapshot,
            proposal,
            verification,
            status,
        ) = row.ok_or(StorageError::NotFound)?;
        self.require_private_session(session_id).await?;
        let input: ImproveInput = decode(&request)?;
        Ok(ImproveRun {
            improve_id,
            session_id,
            job_id,
            conditions: input.conditions,
            lower_sequence,
            target_sequence,
            snapshot: decode(&snapshot)?,
            proposal_plan: proposal.as_deref().map(decode).transpose()?,
            verification_plan: verification.as_deref().map(decode).transpose()?,
            status,
        })
    }

    pub async fn improve_run(&mut self, session: Uuid, improve: Uuid) -> StorageResult<ImproveRun> {
        let run = self.lookup_improve(improve).await?;
        if run.session_id != session {
            return Err(StorageError::NotFound);
        }
        Ok(run)
    }

    /// Recheck live support before every saved plan, staging and publication.
    pub async fn require_improve_snapshot_visible(
        &mut self,
        run: &ImproveRun,
    ) -> StorageResult<()> {
        self.check_permission(Permission::Write).await?;
        for item in &run.snapshot.items {
            if item.turn.session_id != run.session_id
                || self
                    .frozen_turn(run.session_id, item.turn.turn_id)
                    .await?
                    .map(|(turn, _)| turn)
                    .as_ref()
                    != Some(&item.turn)
            {
                return Err(StorageError::NotFound);
            }
            let stored: Option<(i64, String)> = sqlite_db::query_as("SELECT feedback_sequence,feedback FROM oc_feedback WHERE tenant_id=? AND workspace_id=? AND session_id=? AND turn_id=? AND principal_id=? AND feedback_id=?")
                .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(run.session_id)
                .bind(item.turn.turn_id).bind(item.principal_id).bind(item.feedback.feedback_id)
                .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
            let Some((sequence, body)) = stored else {
                return Err(StorageError::NotFound);
            };
            if sequence != item.sequence || decode::<FeedbackInput>(&body)? != item.feedback {
                return Err(StorageError::NotFound);
            }
        }
        Ok(())
    }

    pub async fn save_improve_proposal(
        &mut self,
        session: Uuid,
        improve: Uuid,
        plan: &Value,
    ) -> StorageResult<()> {
        let run = self.improve_run(session, improve).await?;
        self.require_improve_snapshot_visible(&run).await?;
        proposals(&run, plan)?;
        if let Some(existing) = run.proposal_plan {
            return if existing == *plan {
                Ok(())
            } else {
                Err(StorageError::Conflict("proposal plan is immutable".into()))
            };
        }
        if run.status != "accepted" {
            return Err(StorageError::Conflict(
                "improve run is no longer accepting a plan".into(),
            ));
        }
        sqlite_db::query("UPDATE oc_improve_runs SET proposal_plan=? WHERE tenant_id=? AND workspace_id=? AND improve_id=? AND proposal_plan IS NULL")
            .bind(encode(plan)?).bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(improve)
            .execute(&mut *self.tx).await.map_err(sqlite_err)?;
        Ok(())
    }

    pub async fn save_improve_verification(
        &mut self,
        session: Uuid,
        improve: Uuid,
        plan: &Value,
    ) -> StorageResult<()> {
        let run = self.improve_run(session, improve).await?;
        self.require_improve_snapshot_visible(&run).await?;
        verification(&run, plan)?;
        if let Some(existing) = run.verification_plan {
            return if existing == *plan {
                Ok(())
            } else {
                Err(StorageError::Conflict(
                    "verification plan is immutable".into(),
                ))
            };
        }
        if run.status != "accepted" {
            return Err(StorageError::Conflict(
                "improve run is no longer accepting verification".into(),
            ));
        }
        sqlite_db::query("UPDATE oc_improve_runs SET verification_plan=? WHERE tenant_id=? AND workspace_id=? AND improve_id=? AND verification_plan IS NULL")
            .bind(encode(plan)?).bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(improve)
            .execute(&mut *self.tx).await.map_err(sqlite_err)?;
        Ok(())
    }

    /// Register a verified candidate after the caller stages its ordinary knowledge
    /// source, asset and child ingest job in this same transaction.
    pub async fn create_learning(
        &mut self,
        session: Uuid,
        improve: Uuid,
        learning_id: Uuid,
        asset: Uuid,
        source: Uuid,
        ingest_job: Uuid,
        candidate: &LearningCandidate,
    ) -> StorageResult<Value> {
        let run = self.improve_run(session, improve).await?;
        self.require_improve_snapshot_visible(&run).await?;
        if [learning_id, asset, source, ingest_job]
            .iter()
            .any(Uuid::is_nil)
        {
            return Err(StorageError::InvalidArgument(
                "learning identifiers must be non-nil",
            ));
        }
        let verification_value = run
            .verification_plan
            .as_ref()
            .ok_or_else(|| StorageError::Conflict("verification plan is not saved".into()))?;
        let (proposal, verification) = verification(&run, verification_value)?;
        let candidate_index = proposal
            .candidates
            .iter()
            .position(|item| item == candidate)
            .ok_or_else(|| {
                StorageError::Conflict("learning is outside the saved proposal".into())
            })?;
        if !verification
            .decisions
            .iter()
            .any(|decision| decision.candidate == candidate_index && decision.accepted)
        {
            return Err(StorageError::Conflict(
                "learning was not accepted by verification".into(),
            ));
        }
        let existing: Option<(Uuid, Uuid, Uuid, Uuid, String)> = sqlite_db::query_as("SELECT id,asset_id,source_event_id,ingest_job_id,candidate FROM oc_learnings WHERE tenant_id=? AND workspace_id=? AND improve_id=? AND candidate_index=?")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(improve).bind(candidate_index as i64)
            .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
        if let Some((id, stored_asset, stored_source, stored_job, body)) = existing {
            if (id, stored_asset, stored_source, stored_job)
                != (learning_id, asset, source, ingest_job)
                || decode::<LearningCandidate>(&body)? != *candidate
            {
                return Err(StorageError::Conflict(
                    "learning publication identities are immutable".into(),
                ));
            }
            return Ok(
                json!({"learning_id":id,"asset_id":asset,"source_event_id":source,"ingest_job_id":ingest_job}),
            );
        }
        if !["accepted", "publishing"].contains(&run.status.as_str()) {
            return Err(StorageError::Conflict("improve run is terminal".into()));
        }
        // Verification can be saved before another session publishes or reserves
        // the same statement. Serialize the final novelty check with registration
        // in this existing write transaction; do not mutate the frozen decision.
        if self
            .find_learning_duplicate(candidate, true)
            .await?
            .is_some()
        {
            return Err(StorageError::Conflict(
                "learning already registered; cancel run and request again".into(),
            ));
        }
        let valid =
            learning_ingest_valid(&mut self.tx, self.scope, asset, source, ingest_job).await?;
        if !valid {
            return Err(StorageError::Conflict(
                "learning requires its registered knowledge ingestion".into(),
            ));
        }
        sqlite_db::query("INSERT INTO oc_learnings(tenant_id,workspace_id,id,improve_id,session_id,candidate_index,asset_id,source_event_id,ingest_job_id,candidate,fingerprint,created_by,created_at) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(learning_id).bind(improve).bind(session).bind(candidate_index as i64)
            .bind(asset).bind(source).bind(ingest_job).bind(encode(candidate)?).bind(fingerprint(candidate)?).bind(self.principal_id).bind(now_ms())
            .execute(&mut *self.tx).await.map_err(sqlite_err)?;
        for (ordinal, support) in candidate.supports.iter().enumerate() {
            sqlite_db::query("INSERT INTO oc_learning_support(tenant_id,workspace_id,learning_id,session_id,turn_id,support_ordinal,principal_id,feedback_id) VALUES(?,?,?,?,?,?,?,?)")
                .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(learning_id).bind(session).bind(support.turn_id)
                .bind(ordinal as i64).bind(support.principal_id).bind(support.feedback_id)
                .execute(&mut *self.tx).await.map_err(sqlite_err)?;
        }
        sqlite_db::query("UPDATE oc_improve_runs SET status='publishing' WHERE tenant_id=? AND workspace_id=? AND improve_id=? AND status='accepted'")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(improve)
            .execute(&mut *self.tx).await.map_err(sqlite_err)?;
        self.audit("learning.accepted", learning_id, json!({"improve_id":improve,"asset_id":asset,"source_event_id":source,"ingest_job_id":ingest_job})).await?;
        Ok(
            json!({"learning_id":learning_id,"asset_id":asset,"source_event_id":source,"ingest_job_id":ingest_job,"status":"accepted"}),
        )
    }

    /// Cursor consumption is atomic with the last successful child publication.
    /// Transient, cancelled or incomplete work never advances the cursor.
    pub async fn complete_improve(&mut self, session: Uuid, improve: Uuid) -> StorageResult<bool> {
        let run = self.improve_run(session, improve).await?;
        if run.status == "completed" {
            return Ok(true);
        }
        if run.status == "cancelled" {
            return Ok(false);
        }
        let Some(value) = run.verification_plan.as_ref() else {
            return Ok(false);
        };
        let (_, plan) = verification(&run, value)?;
        let accepted = plan
            .decisions
            .iter()
            .filter(|decision| decision.accepted)
            .count() as i64;
        let (count, published): (i64, i64) = sqlite_db::query_as("SELECT count(*),COALESCE(SUM(status='published'),0) FROM oc_learnings WHERE tenant_id=? AND workspace_id=? AND improve_id=?")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(improve)
            .fetch_one(&mut *self.tx).await.map_err(sqlite_err)?;
        if count != accepted || published != accepted {
            return Ok(false);
        }
        let parent_active: bool = sqlite_db::query_scalar("SELECT EXISTS(SELECT 1 FROM oc_jobs WHERE tenant_id=? AND workspace_id=? AND id=? AND cancel_requested=0 AND state IN ('processing','completed'))")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(run.job_id)
            .fetch_one(&mut *self.tx).await.map_err(sqlite_err)?;
        if !parent_active {
            return Ok(false);
        }
        self.require_improve_snapshot_visible(&run).await?;
        let affected = sqlite_db::query("UPDATE oc_improve_cursors SET feedback_sequence=? WHERE tenant_id=? AND workspace_id=? AND session_id=? AND feedback_sequence=?")
            .bind(run.target_sequence).bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(session).bind(run.lower_sequence)
            .execute(&mut *self.tx).await.map_err(sqlite_err)?.rows_affected();
        if affected != 1 {
            return Err(StorageError::Conflict("improve cursor changed".into()));
        }
        sqlite_db::query("UPDATE oc_improve_runs SET status='completed',completed_at=?,proposal_plan=? WHERE tenant_id=? AND workspace_id=? AND improve_id=?")
            .bind(now_ms()).bind(json!({"candidate_count":plan.decisions.len()}).to_string())
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(improve)
            .execute(&mut *self.tx).await.map_err(sqlite_err)?;
        self.audit("session.improve_completed", improve,
            json!({"session_id":session,"target_sequence":run.target_sequence,"published_count":published,"skipped_count":run.snapshot.skipped.len()})).await?;
        Ok(true)
    }

    /// The normal ingestion publisher calls this under its existing job guard.
    pub async fn mark_learning_published(&mut self, asset: Uuid) -> StorageResult<()> {
        if !available(&mut self.tx).await? {
            return Ok(());
        }
        let row: Option<(Uuid, Option<Uuid>, Option<Uuid>, Uuid)> = sqlite_db::query_as("SELECT id,session_id,improve_id,source_event_id FROM oc_learnings WHERE tenant_id=? AND workspace_id=? AND asset_id=?")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(asset)
            .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
        let Some((id, session, improve, source)) = row else {
            return Ok(());
        };
        self.guard_learning_publication(Some(asset), Some(source))
            .await?;
        let ready = learning_publication_ready(&mut self.tx, self.scope, id).await?;
        if !ready {
            return Err(StorageError::Conflict(
                "learning ingestion has not completed publication".into(),
            ));
        }
        let changed = sqlite_db::query("UPDATE oc_learnings SET status='published',published_at=COALESCE(published_at,?) WHERE tenant_id=? AND workspace_id=? AND id=? AND status='accepted'")
            .bind(now_ms()).bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(id)
            .execute(&mut *self.tx).await.map_err(sqlite_err)?.rows_affected();
        if changed == 1 {
            self.audit(
                "learning.published",
                id,
                json!({"improve_id":improve,"asset_id":asset,"source_event_id":source}),
            )
            .await?;
        }
        if let (Some(session), Some(improve)) = (session, improve) {
            self.complete_improve(session, improve).await?;
        }
        Ok(())
    }

    pub async fn require_not_learning_asset(&mut self, asset: Uuid) -> StorageResult<()> {
        if self.is_learning_asset(asset).await? {
            return Err(StorageError::Conflict(
                "learning assets cannot be updated or restored".into(),
            ));
        }
        Ok(())
    }

    pub async fn improve_view(&mut self, improve: Uuid) -> StorageResult<Value> {
        let run = self.lookup_improve(improve).await?;
        let rows: Vec<(Uuid, Uuid, Uuid, Uuid, String)> = sqlite_db::query_as("SELECT id,asset_id,source_event_id,ingest_job_id,status FROM oc_learnings WHERE tenant_id=? AND workspace_id=? AND improve_id=? ORDER BY candidate_index")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(improve)
            .fetch_all(&mut *self.tx).await.map_err(sqlite_err)?;
        let mut learnings = Vec::with_capacity(rows.len());
        for (id, asset, source, job, status) in rows {
            let job_view = self.job_view(job).await?;
            learnings.push(json!({"learning_id":id,"asset_id":asset,"source_event_id":source,
                "ingest_job_id":job,"status":status,"job_state":job_view["state"],"error_code":job_view["error_code"]}));
        }
        let parent_job = self.job_view(run.job_id).await?;
        let mut accepted_count = 0;
        let mut rejected_count = 0;
        let mut duplicate_count = 0;
        if let Some(value) = &run.verification_plan {
            let saved_count = run
                .proposal_plan
                .as_ref()
                .and_then(|proposal| proposal.get("candidate_count"));
            let plan = if let ("completed", Some(count)) = (run.status.as_str(), saved_count) {
                let count = count
                    .as_u64()
                    .and_then(|count| usize::try_from(count).ok())
                    .ok_or_else(|| {
                        StorageError::Unavailable("invalid learning candidate count".into())
                    })?;
                verification_decisions(value, count)?
            } else {
                verification(&run, value)?.1
            };
            for decision in plan.decisions {
                if decision.accepted {
                    accepted_count += 1;
                } else {
                    rejected_count += 1;
                }
                if decision.reason == "duplicate" {
                    duplicate_count += 1;
                }
            }
        }
        Ok(
            json!({"improve_id":improve,"session_id":run.session_id,"job_id":run.job_id,"status":run.status,
            "watermark_before":run.lower_sequence,"watermark_target":run.target_sequence,
            "feedback_count":run.snapshot.items.len(),"skipped_count":run.snapshot.skipped.len(),"learnings":learnings,
            "proposal_saved":run.proposal_plan.is_some(),"verification_saved":run.verification_plan.is_some(),
            "accepted_count":accepted_count,"rejected_count":rejected_count,"duplicate_count":duplicate_count,
            "job_state":parent_job["state"],"error_code":parent_job["error_code"]}),
        )
    }

    pub async fn learning_view(&mut self, learning: Uuid) -> StorageResult<Value> {
        self.check_permission(Permission::Read).await?;
        self.require_improve().await?;
        let row: Option<(Option<Uuid>, Option<Uuid>, Uuid, Uuid, Uuid, String, String)> = sqlite_db::query_as("SELECT improve_id,session_id,asset_id,source_event_id,ingest_job_id,status,candidate FROM oc_learnings WHERE tenant_id=? AND workspace_id=? AND id=?")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(learning)
            .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
        let (improve, session, asset, source, job, status, candidate) =
            row.ok_or(StorageError::NotFound)?;
        if let Some(session) = session {
            self.require_private_session(session).await?;
        }
        // Direct submissions have no session. Their Learning details still
        // belong to the same logical key as the private asset.
        self.require_memory_reader(asset).await?;
        self.require_learning_asset_visible(asset).await?;
        let candidate: LearningCandidate = decode(&candidate)?;
        let supports: Vec<Value> = candidate.supports.iter().map(|support| json!({
            "turn_id":support.turn_id,"field":support.field,"byte_start":support.byte_start,
            "byte_end":support.byte_end,"feedback_id":support.feedback_id,"principal_id":support.principal_id
        })).collect();
        let mut result = json!({
            "statement":candidate.statement,"why":candidate.why,
            "conditions":candidate.conditions,"supports":supports,
            "learning_id":learning,"asset_id":asset,"source_event_id":source,
            "ingest_job_id":job,"status":status
        });
        if let (Some(improve), Some(session)) = (improve, session) {
            result["improve_id"] = json!(improve);
            result["session_id"] = json!(session);
        } else {
            result["publication"] = json!(self.experience_provenance(learning).await?);
        }
        Ok(result)
    }
}

impl SqliteTx {
    pub(super) async fn learning_source_text(&mut self, source: Uuid) -> StorageResult<String> {
        let body: Option<String> = sqlite_db::query_scalar(
            "SELECT candidate FROM oc_learnings WHERE tenant_id=? AND workspace_id=? AND source_event_id=?",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(source)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        let body =
            body.ok_or_else(|| StorageError::Unavailable("learning source missing".into()))?;
        Ok(decode::<LearningCandidate>(&body)?.render_text())
    }

    /// Registration checks accepted reservations under the same write lock as
    /// insertion. An earlier novelty check only considers published lessons.
    async fn find_learning_duplicate(
        &mut self,
        candidate: &LearningCandidate,
        include_accepted: bool,
    ) -> StorageResult<Option<Uuid>> {
        let rows: Vec<(Uuid, Uuid, Uuid, String)> = sqlite_db::query_as("SELECT id,asset_id,source_event_id,candidate FROM oc_learnings WHERE tenant_id=? AND workspace_id=? AND fingerprint=? AND (status='published' OR (? AND status='accepted')) ORDER BY created_at,id")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(fingerprint(candidate)?)
            .bind(include_accepted)
            .fetch_all(&mut *self.tx).await.map_err(sqlite_err)?;
        let assets: Vec<_> = rows.iter().map(|(_, asset, _, _)| *asset).collect();
        let readable = self.readable_assets(&assets).await?;
        for (id, asset, source, body) in rows {
            if !readable.contains(&asset) {
                continue;
            }
            let stored: LearningCandidate = decode(&body)?;
            if stored.statement != candidate.statement || stored.conditions != candidate.conditions
            {
                continue;
            }
            let visible = if include_accepted {
                self.guard_learning_publication(Some(asset), Some(source))
                    .await
            } else {
                self.require_learning_asset_visible(asset).await
            };
            match visible {
                Ok(()) => return Ok(Some(id)),
                Err(StorageError::NotFound) => continue,
                Err(error) => return Err(error),
            }
        }
        Ok(None)
    }

    /// Exact novelty check only: semantic similarity never merges statements.
    pub async fn learning_duplicate(
        &mut self,
        candidate: &LearningCandidate,
    ) -> StorageResult<Option<Uuid>> {
        self.check_permission(Permission::Write).await?;
        self.require_improve().await?;
        self.find_learning_duplicate(candidate, false).await
    }

    /// Sanitized provenance attached to each ordinary knowledge chunk locator.
    pub async fn learning_publication_metadata(
        &mut self,
        asset: Uuid,
    ) -> StorageResult<Option<Value>> {
        if !available(&mut self.tx).await? {
            return Ok(None);
        }
        let row: Option<(Uuid, Uuid, String)> = sqlite_db::query_as("SELECT id,source_event_id,candidate FROM oc_learnings WHERE tenant_id=? AND workspace_id=? AND asset_id=?")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(asset)
            .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
        let Some((id, source, body)) = row else {
            return Ok(None);
        };
        self.guard_learning_publication(Some(asset), Some(source))
            .await?;
        let candidate: LearningCandidate = decode(&body)?;
        // Raw session and turn UUIDs belong only in owner-authorized detail,
        // never in a shared asset's immutable citation locator.
        Ok(Some(
            json!({"learning_id":id,"conditions":candidate.conditions}),
        ))
    }

    /// Explicit cancellation releases the per-session lock without consuming any
    /// feedback. Already-published knowledge keeps its independently valid source.
    pub async fn cancel_improve_job(&mut self, job: Uuid) -> StorageResult<bool> {
        self.check_permission(Permission::Write).await?;
        if !available(&mut self.tx).await? {
            return Ok(false);
        }
        let row: Option<(Uuid, Uuid, String)> = sqlite_db::query_as("SELECT improve_id,session_id,status FROM oc_improve_runs WHERE tenant_id=? AND workspace_id=? AND job_id=?")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(job)
            .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
        let Some((improve, session, status)) = row else {
            return Ok(false);
        };
        if !["accepted", "publishing"].contains(&status.as_str()) {
            return Ok(false);
        }
        let children = unfinished_learning_jobs(&mut self.tx, self.scope, improve).await?;
        for child in children {
            self.set_job_action(child, "cancel").await?;
        }
        sqlite_db::query("UPDATE oc_improve_runs SET status='cancelled',completed_at=? WHERE tenant_id=? AND workspace_id=? AND improve_id=?")
            .bind(now_ms()).bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(improve)
            .execute(&mut *self.tx).await.map_err(sqlite_err)?;
        self.audit(
            "session.improve_cancelled",
            improve,
            json!({"session_id":session,"job_id":job}),
        )
        .await?;
        Ok(true)
    }

    pub async fn require_improve_job_retry_allowed(&mut self, job: Uuid) -> StorageResult<()> {
        if !available(&mut self.tx).await? {
            return Ok(());
        }
        let cancelled = cancelled_improve_job(&mut self.tx, self.scope, job).await?;
        if cancelled {
            return Err(StorageError::Conflict(
                "cancelled improve runs require a new improve_id".into(),
            ));
        }
        Ok(())
    }
}
