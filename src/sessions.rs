//! Private archives use AnySeek for committed turns and SQLite for live authority.
use crate::{
    consolidation::preferences::ArchivePlan,
    context_retrieval::{ContextQuery, ContextSessionTurn},
    error::{AppError, Result},
    jobs::JobPayload,
    service::{ReadAccess, Service},
    session::{
        ArchiveDomain, ArchivedTurnBody, FeedbackInput, PrivateReference, SessionTurnInput,
        UsedEvidence,
    },
    storage::{
        DomainTx, Permission, StorageError, StorageResult,
        anyseek::private_archive::{ArchiveQuery, NativeArchiveTurn},
        hash,
        sqlite::{SqliteTx, now_ms},
    },
    types::AuthContext,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeSet, HashMap},
    time::Instant,
};
use uuid::Uuid;

pub(crate) struct ArchiveCandidate {
    archive: NativeArchiveTurn,
    score: f64,
    routes: Vec<String>,
}

impl ArchiveCandidate {
    pub(crate) async fn deliver(self, tx: &mut SqliteTx) -> StorageResult<ContextSessionTurn> {
        let record = self.archive;
        require_native_record(tx, &record).await?;
        let turn = ContextSessionTurn {
            session_id: record.session,
            turn_id: record.turn,
            source_event_id: record.source,
            question: record.body.question,
            answer: record.body.answer,
            evidence: record.evidence,
            evidence_use: record.body.evidence_use,
            created_at: record.created_at,
            score: self.score,
            retrieval_routes: self.routes,
        };
        Ok(turn)
    }
}

fn session_id(id: Uuid) -> Result<()> {
    if id.is_nil() {
        return Err(AppError::Invalid("session_id must be non-nil".into()));
    }
    Ok(())
}

struct ArchiveProjection {
    terms: String,
    embedding: Option<Vec<f32>>,
    terms_ms: f64,
    embedding_ms: Option<f64>,
}

impl Service {
    /// Resolve the authenticated logical key's server-assigned private archive.
    pub async fn private_session(&self, a: &AuthContext) -> Result<Value> {
        let mut tx = self.write(a, Permission::Read).await?;
        let session_id = tx.private_session_id().await?;
        let key_id = tx.private_key_id().await?;
        tx.commit().await?;
        Ok(json!({
            "session_id":session_id, "key_id":key_id,
            "tenant_id":a.tenant_id, "workspace_id":a.workspace_id
        }))
    }
    pub async fn archive_turn(
        &self,
        a: &AuthContext,
        key: &str,
        session: Uuid,
        input: SessionTurnInput,
    ) -> Result<Value> {
        let started = Instant::now();
        session_id(session)?;
        input.validate().map_err(|e| AppError::Invalid(e.into()))?;
        let request = json!({"session_id":session,"input":input});
        let digest = hash(request.to_string());
        let turn = input.turn_id;
        let admission_started = Instant::now();
        let admission = self.engine.relational().archive_dependencies.lock().await;
        let dependency_wait_ms = admission_started.elapsed().as_secs_f64() * 1000.0;
        let scope_started = Instant::now();
        let mut tx = self.read(a, Permission::Write).await?;
        let domain = tx.archive_domain(session).await?;
        let initialized = tx.native_archive_initialized(session).await?;
        tx.commit().await?;
        let scope_ms = scope_started.elapsed().as_secs_f64() * 1000.0;

        let collection_started = Instant::now();
        let backend = self.engine.vector().private_archive();
        let existing = if self.require_native_collection(domain, initialized).await? {
            backend
                .native_archive_for_admission(domain, session, turn)
                .await?
        } else {
            backend.native_archive_collection(domain, true).await?;
            None
        };
        // Native reads stay outside the transaction. Replays depend on the
        // original immutable record, even if its supporting evidence changed.
        let mut cited_turns = Vec::new();
        if existing.is_none() {
            for reference in &input.used_evidence {
                if let UsedEvidence::Private(PrivateReference::SessionTurn {
                    session_id,
                    turn_id,
                }) = reference
                {
                    if *session_id != session || *turn_id == turn {
                        return Err(AppError::NotFound);
                    }
                    let cited = backend
                        .native_archive_read(domain, session, *turn_id)
                        .await?
                        .ok_or(AppError::NotFound)?;
                    cited_turns.push((*turn_id, cited.source, cited.request_hash));
                }
            }
        }
        let collection_ms = collection_started.elapsed().as_secs_f64() * 1000.0;
        let binding_started = Instant::now();
        let (mut tx, cached) = self
            .command(a, Permission::Write, "session.turn.archive", key, &request)
            .await?;
        for (id, source, digest) in cited_turns {
            if tx.native_archive_live_proof_digest(session, id).await? != Some((source, digest)) {
                return Err(AppError::NotFound);
            }
        }
        verify_native_lookup(&mut tx, session, turn, existing.as_ref()).await?;
        // Freeze consent and the target version with the first sequence
        // reservation, before native IO. Replays cannot opt old turns in.
        let (sequence, preference) = match tx.archive_turn_binding(session, turn).await? {
            // Before native commit, every key is bound to the reserved input, even without
            // a preference plan. Once committed, the immutable native record governs replay.
            Some((_, _, reserved)) if existing.is_none() && reserved != digest => {
                return Err(AppError::Conflict("turn is immutable".into()));
            }
            Some((sequence, plan, _)) => (
                sequence,
                plan.map(|value| serde_json::from_str::<ArchivePlan>(&value))
                    .transpose()
                    .map_err(|_| AppError::Invalid("invalid archive admission".into()))?,
            ),
            None if let Some(record) = &existing => (record.sequence, None),
            None => {
                let sequence = tx.allocate_native_archive_sequence(session).await?;
                let plan = if let Some(extraction_profile) =
                    self.models.semantic_extraction_profile()
                    && let policy = tx.private_preferences().await?
                    && let Some((target, preference)) = policy.matching(&input.question)
                {
                    Some(ArchivePlan {
                        owner: domain.owner,
                        request_hash: digest.clone(),
                        policy_version: policy.version,
                        target,
                        expected_version: tx.preference_version(&preference.identity).await?,
                        extraction_profile,
                        accepted_value: None,
                    })
                } else {
                    None
                };
                (sequence, plan)
            }
        };
        let (record, needs_write) = match existing {
            Some(record) if record.request_hash == digest => (record, false),
            Some(_) => return Err(AppError::Conflict("turn is immutable".into())),
            None => (
                NativeArchiveTurn {
                    session,
                    turn,
                    source: Uuid::new_v4(),
                    created_by: a.id,
                    created_at: now_ms(),
                    evidence: tx
                        .prepare_native_archive_evidence(&input.used_evidence)
                        .await?,
                    sequence,
                    request_hash: digest,
                    body: ArchivedTurnBody::from_input(&input),
                },
                true,
            ),
        };
        // Native CAS decides the original turn and source identifiers.
        if cached.is_none() {
            let mut binding =
                json!({"session_id":session,"turn_id":turn,"sequence":record.sequence});
            if let Some(plan) = &preference {
                binding["preference"] = json!(plan);
            }
            tx.finish_command(binding).await?;
        }
        tx.commit().await?;
        drop(admission);
        let binding_ms = binding_started.elapsed().as_secs_f64() * 1000.0;
        let (record, terms_ms, embedding_ms, native_write_ms) = if needs_write {
            let projection = self.archive_projection(&record.body).await?;
            let write_started = Instant::now();
            let record = backend
                .native_archive_write(domain, &record, projection.terms, projection.embedding)
                .await?;
            (
                record,
                Some(projection.terms_ms),
                projection.embedding_ms,
                Some(write_started.elapsed().as_secs_f64() * 1000.0),
            )
        } else {
            (record, None, None, None)
        };
        let proof_started = Instant::now();
        let mut tx = self.write(a, Permission::Write).await?;
        require_native_record(&mut tx, &record).await?;
        let (job, job_reused) = match tx.archive_extraction_job(record.source).await? {
            Some(job) => (job, true),
            None => {
                // Record only metadata and immutable provenance. The worker
                // loads the existing native body outside this transaction.
                tx.attach_native_archive_proof(&record).await?;
                let job = Self::enqueue(
                    &mut tx,
                    JobPayload::ArchiveExtract {
                        archive_turn: turn,
                        session_id: session,
                    },
                    None,
                    Some(record.source),
                )
                .await?;
                if let Some(plan) = preference {
                    tx.save_consolidation_plan(job, &json!(plan)).await?;
                }
                (job, false)
            }
        };
        tx.commit().await?;
        // Opt-in diagnostics omit private identifiers, contents, and provider details.
        tracing::debug!(
            target: "origence::archive_timing",
            archive_initialized = initialized,
            job_reused,
            dependency_wait_ms,
            scope_ms,
            collection_ms,
            binding_ms,
            terms_ms,
            embedding_ms,
            native_write_ms,
            proof_job_commit_ms = proof_started.elapsed().as_secs_f64() * 1000.0,
            total_ms = started.elapsed().as_secs_f64() * 1000.0,
            "private archive completed"
        );
        Ok(
            json!({"session_id":session,"turn_id":turn,"source_event_id":record.source,
            "state":"archived","memory_job_id":job}),
        )
    }

    async fn archive_projection(&self, body: &ArchivedTurnBody) -> Result<ArchiveProjection> {
        let terms_started = Instant::now();
        let text = format!("{}\n{}", body.question, body.answer);
        let terms = tokio::task::spawn_blocking(move || archive_terms(&text))
            .await
            .map_err(|e| AppError::Internal(e.into()))?;
        let terms_ms = terms_started.elapsed().as_secs_f64() * 1000.0;
        let (embedding, embedding_ms) = if self.models.profile.is_some() {
            // Bound provider input independently of the authoritative record.
            // Include both fields even at the archive's original byte limit.
            let excerpt = format!("{}\n{}", prefix(&body.question), prefix(&body.answer));
            let embedding_started = Instant::now();
            let embedding = self.models.embed(&excerpt).await?;
            (
                Some(embedding),
                Some(embedding_started.elapsed().as_secs_f64() * 1000.0),
            )
        } else {
            (None, None)
        };
        Ok(ArchiveProjection {
            terms,
            embedding,
            terms_ms,
            embedding_ms,
        })
    }

    pub(crate) async fn archive_memory_status(
        &self,
        a: &AuthContext,
        source: Uuid,
    ) -> Result<Option<Value>> {
        let mut tx = self.read(a, Permission::Read).await?;
        let status = match tx.archive_extraction_job(source).await? {
            Some(job) => Some(tx.job_view(job).await?),
            None => None,
        };
        tx.commit().await?;
        Ok(status)
    }

    async fn require_native_collection(
        &self,
        domain: ArchiveDomain,
        initialized: bool,
    ) -> Result<bool> {
        if !initialized {
            return Ok(false);
        }
        if !self
            .engine
            .vector()
            .private_archive()
            .native_archive_collection(domain, false)
            .await?
        {
            return Err(AppError::Unavailable(
                "private archive collection missing".into(),
            ));
        }
        Ok(true)
    }

    pub(crate) async fn load_native_archive(
        &self,
        a: &AuthContext,
        session: Uuid,
        turn: Uuid,
    ) -> Result<Option<NativeArchiveTurn>> {
        session_id(session)?;
        let mut tx = self.read(a, Permission::Write).await?;
        let domain = tx.archive_domain(session).await?;
        let initialized = tx.native_archive_initialized(session).await?;
        tx.commit().await?;
        if !self.require_native_collection(domain, initialized).await? {
            return Ok(None);
        }
        let record = self
            .engine
            .vector()
            .private_archive()
            .native_archive_read(domain, session, turn)
            .await?;
        let mut tx = self.read(a, Permission::Write).await?;
        verify_native_lookup(&mut tx, session, turn, record.as_ref()).await?;
        tx.commit().await?;
        Ok(record)
    }

    pub async fn session_turn(&self, a: &AuthContext, session: Uuid, turn: Uuid) -> Result<Value> {
        let record = self
            .load_native_archive(a, session, turn)
            .await?
            .ok_or(AppError::NotFound)?;
        let mut tx = self.read(a, Permission::Write).await?;
        let value = native_archive_view(&mut tx, record).await?;
        tx.commit().await?;
        Ok(value)
    }

    pub(crate) async fn load_native_archive_source(
        &self,
        a: &AuthContext,
        source: Uuid,
    ) -> Result<Option<NativeArchiveTurn>> {
        let mut tx = self.read(a, Permission::Write).await?;
        let Some(session) = tx.bound_private_session().await? else {
            return Ok(None);
        };
        let domain = match tx.archive_domain(session).await {
            Ok(domain) => domain,
            Err(StorageError::NotFound) => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let initialized = tx.native_archive_initialized(session).await?;
        tx.commit().await?;
        if !self.require_native_collection(domain, initialized).await? {
            return Ok(None);
        }
        let Some(record) = self
            .engine
            .vector()
            .private_archive()
            .native_archive_source(domain, session, source)
            .await?
        else {
            return Ok(None);
        };
        let mut tx = self.read(a, Permission::Write).await?;
        require_native_record(&mut tx, &record).await?;
        tx.commit().await?;
        Ok(Some(record))
    }

    /// Page by immutable registration sequence. Withdrawn turns leave gaps.
    pub async fn session_turns(
        &self,
        a: &AuthContext,
        session: Uuid,
        after: i64,
        limit: usize,
    ) -> Result<Value> {
        self.archived_turn_page(ReadAccess::Workspace(a), session, after, limit)
            .await
    }

    pub async fn session_threads(
        &self,
        a: &AuthContext,
        after: Uuid,
        limit: usize,
    ) -> Result<Value> {
        self.archive_threads(ReadAccess::Workspace(a), after, limit)
            .await
    }

    pub async fn session_thread_turns(
        &self,
        a: &AuthContext,
        session: Uuid,
        thread: Uuid,
        after: i64,
        limit: usize,
    ) -> Result<Value> {
        self.archive_thread_page(ReadAccess::Workspace(a), session, thread, after, limit)
            .await
    }

    pub(crate) async fn archive_threads(
        &self,
        access: ReadAccess<'_>,
        after: Uuid,
        limit: usize,
    ) -> Result<Value> {
        if !(1..=100).contains(&limit) {
            return Err(AppError::Invalid("invalid archive thread page".into()));
        }
        let mut tx = self.read_with_access(access, Permission::Write).await?;
        let session = match access {
            ReadAccess::Workspace(_) => match tx.bound_private_session().await? {
                Some(session) => Some(session),
                None => return Ok(json!({"items":[],"next_after":null})),
            },
            ReadAccess::Deployment { .. } => None,
        };
        let page = tx.archive_threads(session, after, limit).await?;
        tx.commit().await?;
        Ok(page)
    }

    pub(crate) async fn archive_thread_page(
        &self,
        access: ReadAccess<'_>,
        session: Uuid,
        thread: Uuid,
        after: i64,
        limit: usize,
    ) -> Result<Value> {
        if thread.is_nil() || after < 0 || !(1..=32).contains(&limit) {
            return Err(AppError::Invalid("invalid archive thread turn page".into()));
        }
        let (mut tx, domain) = self.read_archive_domain(access, session).await?;
        let mut members = tx
            .archive_thread_turns(session, thread, after, limit)
            .await?;
        tx.commit().await?;
        let more = members.len() > limit;
        members.truncate(limit);
        let next = more.then(|| members.last().expect("nonempty thread page").1);
        let archive = self.engine.vector().private_archive();
        let mut records = Vec::with_capacity(members.len());
        for (turn, sequence) in members {
            let record = archive
                .native_archive_read_candidate(domain, session, turn)
                .await?;
            records.push((turn, sequence, record));
        }
        let (mut tx, verified) = self.read_archive_domain(access, session).await?;
        if verified != domain {
            return Err(AppError::Conflict("archive scope changed".into()));
        }
        let mut turns = Vec::with_capacity(records.len());
        for (turn, sequence, record) in records {
            if !verify_archive_proof(&mut tx, session, turn, record.as_ref()).await? {
                continue;
            }
            if let Some(record) = record {
                if record.thread_id() != thread || record.sequence != sequence {
                    return Err(AppError::Unavailable(
                        "archive thread membership mismatch".into(),
                    ));
                }
                turns.push(archive_page_fields(&mut tx, record).await?);
            }
        }
        tx.commit().await?;
        Ok(json!({"session_id":session,"thread_id":thread,"turns":turns,"next_after":next}))
    }

    async fn read_archive_domain(
        &self,
        access: ReadAccess<'_>,
        session: Uuid,
    ) -> Result<(SqliteTx, ArchiveDomain)> {
        let mut tx = self.read_with_access(access, Permission::Write).await?;
        let domain = match access {
            ReadAccess::Workspace(_) => tx.archive_domain(session).await?,
            ReadAccess::Deployment { .. } => tx.inspection_archive_domain(session).await?,
        };
        Ok((tx, domain))
    }

    pub(crate) async fn archived_turn_page(
        &self,
        access: ReadAccess<'_>,
        session: Uuid,
        after: i64,
        limit: usize,
    ) -> Result<Value> {
        if !(1..=32).contains(&limit) || after < 0 {
            return Err(AppError::Invalid("invalid private archive page".into()));
        }
        let (mut tx, domain) = self.read_archive_domain(access, session).await?;
        let initialized = tx.native_archive_initialized(session).await?;
        let through_sequence = tx.archive_last_sequence(session).await?;
        tx.commit().await?;
        let (next, native) = if self.require_native_collection(domain, initialized).await? {
            self.engine
                .vector()
                .private_archive()
                .native_archive_page(domain, session, after, limit)
                .await?
        } else {
            (None, Vec::new())
        };
        let (mut tx, verified_domain) = self.read_archive_domain(access, session).await?;
        if verified_domain != domain {
            return Err(AppError::Conflict("archive scope changed".into()));
        }
        let mut turns = Vec::new();
        for record in native {
            if record.session != session {
                return Err(AppError::Unavailable("invalid archive page scope".into()));
            }
            let view = async {
                verify_archive_proof(&mut tx, session, record.turn, Some(&record)).await?;
                archive_page_fields(&mut tx, record).await
            }
            .await;
            match view {
                Ok(view) => turns.push(view),
                Err(StorageError::NotFound) => {}
                Err(error) => return Err(error.into()),
            }
        }
        tx.commit().await?;
        Ok(
            json!({"session_id":session,"turns":turns,"next_after":next,"through_sequence":through_sequence.to_string()}),
        )
    }

    pub(crate) async fn context_session_candidates(
        &self,
        auth: &AuthContext,
        input: &crate::evidence::EvidenceInput,
        prepared: &ContextQuery,
        limit: usize,
    ) -> Result<(usize, usize, Vec<ArchiveCandidate>)> {
        let mut tx = self.read(auth, Permission::Write).await?;
        let bound = tx.bound_private_session().await?;
        if input.session_id.is_some() && input.session_id != bound {
            return Err(AppError::NotFound);
        }
        let Some(session) = bound.filter(|id| Some(*id) != input.exclude_session_id) else {
            return Ok((0, 0, Vec::new()));
        };
        let domain = tx.archive_domain(session).await?;
        let initialized = tx.native_archive_initialized(session).await?;
        tx.commit().await?;
        if !self.require_native_collection(domain, initialized).await? {
            return Ok((0, 0, Vec::new()));
        }
        let backend = self.engine.vector().private_archive();
        let (count, _) = backend
            .native_archive_search(domain, ArchiveQuery::Keyword(""), 1)
            .await?;
        let terms = archive_terms(&input.query);
        let mut queries = Vec::new();
        if prepared.effective_mode != "vector" {
            queries.push(("keyword", ArchiveQuery::Keyword(&terms)));
        }
        if let Some(vector) = &prepared.embedding {
            queries.push(("vector", ArchiveQuery::Vector(vector)));
        }
        let mut ranked = HashMap::<Uuid, (f64, Vec<String>)>::new();
        for (route, query) in &queries {
            let (_, mut hits) = backend.native_archive_search(domain, *query, limit).await?;
            hits.sort_by(|left, right| {
                right
                    .1
                    .total_cmp(&left.1)
                    .then_with(|| left.0.cmp(&right.0))
            });
            for (index, (group, score)) in hits.into_iter().enumerate() {
                let item = ranked.entry(group).or_default();
                if !item.1.iter().any(|previous| previous == route) {
                    item.0 += if queries.len() == 2 {
                        1.0 / (61 + index) as f64
                    } else {
                        score
                    };
                    item.1.push((*route).into());
                }
            }
        }
        let mut ranked: Vec<_> = ranked.into_iter().collect();
        ranked.sort_by(|a, b| b.1.0.total_cmp(&a.1.0).then_with(|| a.0.cmp(&b.0)));
        let candidate_count = ranked.len().min(limit);
        let mut found = Vec::new();
        for (turn, (score, routes)) in ranked.into_iter().take(limit) {
            if let Some(archive) = backend
                .native_archive_read_candidate(domain, session, turn)
                .await?
            {
                found.push(ArchiveCandidate {
                    archive,
                    score,
                    routes,
                });
            }
        }
        Ok((count, candidate_count - found.len(), found))
    }

    pub async fn record_feedback(
        &self,
        a: &AuthContext,
        key: &str,
        session: Uuid,
        turn: Uuid,
        input: FeedbackInput,
    ) -> Result<Value> {
        session_id(session)?;
        if turn.is_nil() {
            return Err(AppError::Invalid("turn_id must be non-nil".into()));
        }
        input.validate().map_err(|e| AppError::Invalid(e.into()))?;
        let _dependency_guard = self.engine.relational().archive_dependencies.lock().await;
        let archive = self
            .load_native_archive(a, session, turn)
            .await?
            .ok_or(AppError::NotFound)?;
        let request = json!({"session_id":session,"turn_id":turn,"input":input});
        let (mut tx, cached) = self
            .command(
                a,
                Permission::Write,
                "session.feedback.record",
                key,
                &request,
            )
            .await?;
        if let Some(receipt) = cached {
            tx.require_turn_visible(session, turn).await?;
            tx.commit().await?;
            return Ok(receipt);
        }
        tx.attach_native_archive_proof(&archive).await?;
        let receipt = tx
            .record_feedback(session, turn, &input, &hash(request.to_string()))
            .await?;
        Self::finish(tx, receipt).await
    }

    pub async fn session_feedback(
        &self,
        a: &AuthContext,
        session: Uuid,
        turn: Uuid,
    ) -> Result<Value> {
        session_id(session)?;
        let record = self
            .load_native_archive(a, session, turn)
            .await?
            .ok_or(AppError::NotFound)?;
        let mut tx = self.read(a, Permission::Write).await?;
        require_native_record(&mut tx, &record).await?;
        let value = tx.session_feedback_view(session, turn).await?;
        tx.commit().await?;
        Ok(value)
    }
}

async fn native_archive_view(tx: &mut SqliteTx, record: NativeArchiveTurn) -> StorageResult<Value> {
    require_native_record(tx, &record).await?;
    native_archive_fields(tx, record).await
}

async fn native_archive_fields(
    tx: &mut SqliteTx,
    record: NativeArchiveTurn,
) -> StorageResult<Value> {
    let feedback = tx.feedback_rows(record.session, record.turn).await?;
    let mut value = json!({
        "session_id":record.session,"turn_id":record.turn,"source_event_id":record.source,
        "question":record.body.question,"answer":record.body.answer,"used_evidence":record.evidence,
        "feedback":feedback,"created_by":record.created_by,"created_at":record.created_at,"sequence":record.sequence,
    });
    if !record.body.evidence_use.is_reported() {
        value["evidence_use"] = json!(record.body.evidence_use);
    }
    Ok(value)
}

async fn archive_page_fields(tx: &mut SqliteTx, record: NativeArchiveTurn) -> StorageResult<Value> {
    let source = record.source;
    let mut value = native_archive_fields(tx, record).await?;
    if let Some(job) = tx.archive_extraction_job(source).await? {
        value["memory_extraction"] = tx.scoped_job_view(job).await?;
    }
    Ok(value)
}

async fn require_native_record(tx: &mut SqliteTx, record: &NativeArchiveTurn) -> StorageResult<()> {
    verify_native_lookup(tx, record.session, record.turn, Some(record)).await
}

async fn verify_native_lookup(
    tx: &mut SqliteTx,
    session: Uuid,
    turn: Uuid,
    record: Option<&NativeArchiveTurn>,
) -> StorageResult<()> {
    tx.archive_domain(session).await?;
    verify_archive_proof(tx, session, turn, record)
        .await
        .map(|_| ())
}

async fn verify_archive_proof(
    tx: &mut SqliteTx,
    session: Uuid,
    turn: Uuid,
    record: Option<&NativeArchiveTurn>,
) -> StorageResult<bool> {
    if let Some((source, digest)) = tx.native_archive_live_proof_digest(session, turn).await? {
        match record {
            Some(record) if record.source == source && record.request_hash == digest => {}
            Some(_) => {
                return Err(StorageError::Unavailable(
                    "private archive proof mismatch".into(),
                ));
            }
            None => {
                return Err(StorageError::Unavailable(
                    "private archive record referenced by a proof is missing".into(),
                ));
            }
        }
        return Ok(true);
    }
    if let Some(record) = record
        && !record.evidence.is_empty()
    {
        // A native CAS may already have committed when a previous write lost
        // its receipt. No new proof or delivery may adopt withdrawn support.
        tx.recheck_pending_evidence(&record.evidence).await?;
    }
    Ok(false)
}

fn prefix(text: &str) -> &str {
    &text[..text.floor_char_boundary(text.len().min(4096))]
}

fn archive_terms(text: &str) -> String {
    let tokens = crate::parsing::lexical(text);
    tokens
        .split(|c: char| !c.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(|token| {
            if token.len() > 128 {
                format!("z{}", hash(token))
            } else {
                token.to_owned()
            }
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>()
        .join(" ")
}
