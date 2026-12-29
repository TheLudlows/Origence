//! SQLite holds session coordination and used dependency proofs.
use super::*;
#[cfg(all(test, feature = "host"))]
use crate::fixture_keys::FixtureKeys;

pub(super) const SCHEMA: &str = include_str!("../native-archive-schema.sql");

impl SqliteTx {
    pub(super) async fn archive_body_metadata(
        &mut self,
        session: Uuid,
        turn: Uuid,
    ) -> StorageResult<(bool, usize)> {
        let (reported, bytes) = self
            .native_archive_proof_metadata(session, turn)
            .await?
            .ok_or(StorageError::NotFound)?;
        let bytes = usize::try_from(bytes)
            .map_err(|_| StorageError::Unavailable("invalid private archive body size".into()))?;
        Ok((reported, bytes))
    }

    async fn native_archive_proof_metadata(
        &mut self,
        session: Uuid,
        turn: Uuid,
    ) -> StorageResult<Option<(bool, i64)>> {
        sqlite_db::query_as("SELECT evidence_reported,body_bytes FROM oc_native_archive_proofs WHERE tenant_id=? AND workspace_id=? AND session_id=? AND turn_id=?")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(session).bind(turn)
            .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)
    }

    pub(super) async fn archive_source_active(&mut self, source: Uuid) -> StorageResult<bool> {
        sqlite_db::query_scalar(
            "SELECT state='active' FROM oc_events WHERE tenant_id=? AND workspace_id=? AND id=?",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(source)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)?
        .ok_or(StorageError::NotFound)
    }

    pub(crate) async fn native_archive_proof_digest(
        &mut self,
        session: Uuid,
        turn: Uuid,
    ) -> StorageResult<Option<(Uuid, String)>> {
        if self
            .native_archive_proof_metadata(session, turn)
            .await?
            .is_none()
        {
            return Ok(None);
        }
        let proof = sqlite_db::query_as("SELECT source_event_id,request_hash FROM oc_session_turns WHERE tenant_id=? AND workspace_id=? AND session_id=? AND turn_id=?")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(session).bind(turn)
            .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?
            .ok_or_else(|| StorageError::Unavailable("invalid private archive metadata".into()))?;
        Ok(Some(proof))
    }

    pub(crate) async fn native_archive_live_proof_digest(
        &mut self,
        session: Uuid,
        turn: Uuid,
    ) -> StorageResult<Option<(Uuid, String)>> {
        let Some((source, digest)) = self.native_archive_proof_digest(session, turn).await? else {
            return Ok(None);
        };
        Ok(self
            .archive_source_active(source)
            .await?
            .then_some((source, digest)))
    }

    #[cfg(feature = "host")]
    pub(crate) async fn native_archive_turn_for_source(
        &mut self,
        source: Uuid,
    ) -> StorageResult<Option<(Uuid, Uuid)>> {
        let turn = self.native_archive_turn_for_source_local(source).await?;
        if let Some((session, _)) = turn {
            self.require_private_session(session).await?;
        }
        Ok(turn)
    }

    /// Resolve stored provenance in this scope without reading the archive body.
    #[cfg(feature = "host")]
    pub(crate) async fn native_archive_turn_for_source_local(
        &mut self,
        source: Uuid,
    ) -> StorageResult<Option<(Uuid, Uuid)>> {
        let turn: Option<(Uuid, Uuid)> = sqlite_db::query_as("SELECT session_id,turn_id FROM oc_session_turns WHERE tenant_id=? AND workspace_id=? AND source_event_id=?")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(source)
            .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
        if let Some((session, turn)) = turn
            && self
                .native_archive_proof_metadata(session, turn)
                .await?
                .is_some()
        {
            return Ok(Some((session, turn)));
        }
        Ok(None)
    }

    /// Follow an explicitly retained source for deployment provenance inspection.
    #[cfg(feature = "host")]
    pub(crate) async fn retained_archive_turn(
        &mut self,
        source: Uuid,
    ) -> StorageResult<Option<(Uuid, Uuid, Uuid)>> {
        let extraction: Option<String> = sqlite_db::query_scalar(
            "SELECT json_extract(payload,'$.archive_extract_job') FROM oc_jobs \
             WHERE tenant_id=? AND workspace_id=? AND source_event_id=? AND operation='publish' \
             AND json_type(payload,'$.archive_extract_job')='text'",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(source)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        let Some(extraction) = extraction else {
            return Ok(None);
        };
        let extraction = extraction
            .parse::<Uuid>()
            .map_err(|_| StorageError::Unavailable("invalid retained archive provenance".into()))?;
        let archive_source: Uuid = sqlite_db::query_scalar(
            "SELECT source_event_id FROM oc_jobs WHERE tenant_id=? AND workspace_id=? AND id=? \
             AND operation='extract' AND state='completed'",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(extraction)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)?
        .ok_or(StorageError::NotFound)?;
        Ok(self
            .native_archive_turn_for_source_local(archive_source)
            .await?
            .map(|(session, turn)| (session, turn, archive_source)))
    }
}

#[cfg(feature = "host")]
mod host {
    use super::*;
    use crate::{session::ArchiveDomain, storage::anyseek::private_archive::NativeArchiveTurn};

    type NativeTurnProofRow = (
        Uuid,
        String,
        Uuid,
        i64,
        Option<Uuid>,
        Option<i64>,
        Option<String>,
    );

    fn corrupt() -> StorageError {
        StorageError::Unavailable("invalid private archive metadata".into())
    }

    impl SqliteTx {
        pub(crate) async fn archive_threads(
            &mut self,
            session: Option<Uuid>,
            after: Uuid,
            limit: usize,
        ) -> StorageResult<Value> {
            let mut rows: Vec<(Uuid, Uuid, Option<String>, i64, i64)> = sqlite_db::query_as(
                "SELECT archive_thread_id, session_id, archive_client, COUNT(*), MAX(created_at)
                 FROM oc_session_turns
                 WHERE tenant_id=? AND workspace_id=? AND archive_thread_id>?
                    AND (? IS NULL OR session_id=?)
                 GROUP BY archive_thread_id, session_id, archive_client
                 ORDER BY archive_thread_id LIMIT ?",
            )
            .bind(self.scope.tenant_id)
            .bind(self.scope.workspace_id)
            .bind(after)
            .bind(session)
            .bind(session)
            .bind((limit + 1) as i64)
            .fetch_all(&mut *self.tx)
            .await
            .map_err(sqlite_err)?;
            let more = rows.len() > limit;
            rows.truncate(limit);
            let next = more.then(|| rows.last().expect("nonempty thread page").0);
            let items: Vec<_> = rows
                .into_iter()
                .map(|(thread, session, client, count, updated)| {
                    json!({"thread_id":thread,"session_id":session,"client":client,
                    "turn_count":count,"last_turn_at":updated})
                })
                .collect();
            Ok(json!({"items":items,"next_after":next}))
        }

        pub(crate) async fn archive_thread_turns(
            &mut self,
            session: Uuid,
            thread: Uuid,
            after: i64,
            limit: usize,
        ) -> StorageResult<Vec<(Uuid, i64)>> {
            sqlite_db::query_as(
                "SELECT turn_id, archive_sequence FROM oc_session_turns
                 WHERE tenant_id=? AND workspace_id=? AND session_id=? AND archive_thread_id=?
                    AND archive_sequence>?
                 ORDER BY archive_sequence LIMIT ?",
            )
            .bind(self.scope.tenant_id)
            .bind(self.scope.workspace_id)
            .bind(session)
            .bind(thread)
            .bind(after)
            .bind((limit + 1) as i64)
            .fetch_all(&mut *self.tx)
            .await
            .map_err(sqlite_err)
        }

        /// Admission runs in the archive's final write transaction. Completed
        /// and failed jobs are also bindings, so client replays never enqueue
        /// a second extraction after a memory has been deleted.
        pub(crate) async fn archive_extraction_job(
            &mut self,
            source: Uuid,
        ) -> StorageResult<Option<Uuid>> {
            sqlite_db::query_scalar(
                "SELECT id FROM oc_jobs
                 WHERE tenant_id=? AND workspace_id=? AND source_event_id=?
                 AND operation='extract' AND json_type(payload,'$.archive_turn')='text'",
            )
            .bind(self.scope.tenant_id)
            .bind(self.scope.workspace_id)
            .bind(source)
            .fetch_optional(&mut *self.tx)
            .await
            .map_err(sqlite_err)
        }

        pub(crate) async fn archive_domain(
            &mut self,
            session: Uuid,
        ) -> StorageResult<ArchiveDomain> {
            self.check_permission(Permission::Write).await?;
            let owner = self.require_private_session_owner(session).await?;
            Ok(ArchiveDomain {
                scope: self.scope,
                owner,
            })
        }

        pub(crate) async fn native_archive_initialized(
            &mut self,
            session: Uuid,
        ) -> StorageResult<bool> {
            sqlite_db::query_scalar("SELECT EXISTS(SELECT 1 FROM oc_native_archive_sessions WHERE tenant_id=? AND workspace_id=? AND session_id=?)")
                .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(session)
                .fetch_one(&mut *self.tx).await.map_err(sqlite_err)
        }

        pub(crate) async fn archive_turn_sequence(
            &mut self,
            session: Uuid,
            turn: Uuid,
        ) -> StorageResult<Option<i64>> {
            Ok(self
                .archive_turn_binding(session, turn)
                .await?
                .map(|(sequence, ..)| sequence))
        }

        pub(crate) async fn archive_turn_binding(
            &mut self,
            session: Uuid,
            turn: Uuid,
        ) -> StorageResult<Option<(i64, Option<String>, String)>> {
            sqlite_db::query_as(
                "SELECT json_extract(response,'$.sequence'),json_extract(response,'$.preference'),request_hash
                 FROM oc_commands WHERE tenant_id=? AND workspace_id=? AND operation='session.turn.archive'
                 AND json_extract(response,'$.session_id')=? AND json_extract(response,'$.turn_id')=?
                 ORDER BY json_extract(response,'$.sequence'),created_at LIMIT 1"
            )
                .bind(self.scope.tenant_id).bind(self.scope.workspace_id)
                .bind(session.to_string()).bind(turn.to_string())
                .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)
        }

        pub(crate) async fn archive_last_sequence(&mut self, session: Uuid) -> StorageResult<i64> {
            let sequence = sqlite_db::query_scalar("SELECT last_sequence FROM oc_native_archive_sessions WHERE tenant_id=? AND workspace_id=? AND session_id=?")
                .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(session)
                .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
            Ok(sequence.unwrap_or(0))
        }

        /// Preserve the integer paging cursor without storing a row for each turn.
        pub(crate) async fn allocate_native_archive_sequence(
            &mut self,
            session: Uuid,
        ) -> StorageResult<i64> {
            self.archive_domain(session).await?;
            let sequence = self
                .archive_last_sequence(session)
                .await?
                .checked_add(1)
                .ok_or_else(corrupt)?;
            sqlite_db::query("INSERT INTO oc_native_archive_sessions(tenant_id,workspace_id,session_id,last_sequence) VALUES(?,?,?,?) ON CONFLICT DO UPDATE SET last_sequence=excluded.last_sequence")
                .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(session).bind(sequence)
                .execute(&mut *self.tx).await.map_err(sqlite_err)?;
            Ok(sequence)
        }

        /// A durable consumer may keep the exact support it used for transactional
        /// rechecks. Plain saves, reads, and searches never create such proof.
        pub(crate) async fn attach_native_archive_proof(
            &mut self,
            record: &NativeArchiveTurn,
        ) -> StorageResult<()> {
            let (session, turn) = (record.session, record.turn);
            self.archive_domain(session).await?;
            let metadata = (
                record.body.evidence_use.is_reported(),
                i64::try_from(record.body.model_json_bytes()).map_err(|_| corrupt())?,
            );
            let thread = record.thread_id();
            let client = record
                .body
                .client_thread
                .map(|thread| thread.client.storage_name());
            let existing: Option<NativeTurnProofRow> = sqlite_db::query_as("SELECT source_event_id,request_hash,created_by,created_at,archive_thread_id,archive_sequence,archive_client FROM oc_session_turns WHERE tenant_id=? AND workspace_id=? AND session_id=? AND turn_id=?")
                .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(session).bind(turn)
                .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
            if let Some((
                source,
                digest,
                creator,
                created_at,
                found_thread,
                sequence,
                found_client,
            )) = existing
            {
                if source != record.source
                    || digest != record.request_hash
                    || creator != record.created_by
                    || created_at != record.created_at
                    || found_thread != Some(thread)
                    || sequence != Some(record.sequence)
                    || found_client.as_deref() != client
                    || self.native_archive_proof_metadata(session, turn).await? != Some(metadata)
                    || self.turn_evidence(session, turn).await? != record.evidence
                {
                    return Err(corrupt());
                }
                return Ok(());
            }
            sqlite_db::query("INSERT INTO oc_events(tenant_id,workspace_id,id,content,kind,created_by,created_at) VALUES(?,?,?,'','session_turn',?,?)")
                .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(record.source)
                .bind(record.created_by).bind(record.created_at)
                .execute(&mut *self.tx).await.map_err(sqlite_err)?;
            sqlite_db::query("INSERT INTO oc_session_turns(tenant_id,workspace_id,session_id,turn_id,source_event_id,request_hash,created_by,created_at,archive_thread_id,archive_sequence,archive_client) VALUES(?,?,?,?,?,?,?,?,?,?,?)")
                .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(session).bind(turn)
                .bind(record.source).bind(&record.request_hash).bind(record.created_by).bind(record.created_at)
                .bind(thread).bind(record.sequence).bind(client)
                .execute(&mut *self.tx).await.map_err(sqlite_err)?;
            for (ordinal, evidence) in record.evidence.iter().enumerate() {
                let proof = serde_json::to_string(evidence).map_err(|_| corrupt())?;
                sqlite_db::query("INSERT INTO oc_session_turn_evidence(tenant_id,workspace_id,session_id,turn_id,evidence_ref_id,ordinal,evidence) VALUES(?,?,?,?,?,?,?)")
                    .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(session).bind(turn)
                    .bind(evidence.evidence_ref_id()).bind(ordinal as i64).bind(proof)
                    .execute(&mut *self.tx).await.map_err(sqlite_err)?;
            }
            sqlite_db::query("INSERT INTO oc_native_archive_proofs(tenant_id,workspace_id,session_id,turn_id,evidence_reported,body_bytes) VALUES(?,?,?,?,?,?)")
                .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(session).bind(turn)
                .bind(metadata.0).bind(metadata.1).execute(&mut *self.tx).await.map_err(sqlite_err)?;
            Ok(())
        }
    }
}

#[cfg(all(test, feature = "host"))]
#[tokio::test]
async fn native_archive_authority_keeps_only_used_proof() {
    use crate::{
        session::{ArchivedTurnBody, EvidenceUse},
        storage::anyseek::private_archive::NativeArchiveTurn,
    };

    let directory = tempfile::tempdir().unwrap();
    let store = SqliteStore::open(directory.path().join("authority.db"))
        .await
        .unwrap();
    let scope = Scope {
        tenant_id: Uuid::new_v4(),
        workspace_id: Uuid::new_v4(),
    };
    store
        .create_workspace(scope.tenant_id, scope.workspace_id, "workspace")
        .await
        .unwrap();
    let key = store.seed_workspace_key(scope).await.unwrap();
    let auth = store.authenticate(&key.token).await.unwrap();
    let mut tx = store.begin(auth.clone()).await.unwrap();
    let session = tx.private_session_id().await.unwrap();
    let turn = Uuid::new_v4();
    assert!(!tx.native_archive_initialized(session).await.unwrap());
    let first = tx.allocate_native_archive_sequence(session).await.unwrap();
    assert_eq!(first, 1);
    assert!(tx.native_archive_initialized(session).await.unwrap());
    assert!(
        tx.native_archive_proof_metadata(session, turn)
            .await
            .unwrap()
            .is_none()
    );
    let digest = hash("private archive request");
    tx.begin_command("session.turn.archive", "fixture-turn", &digest)
        .await
        .unwrap();
    tx.finish_command(json!({"session_id":session,"turn_id":turn,"sequence":first}))
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let mut tx = store.begin(auth.clone()).await.unwrap();
    assert!(tx.archive_turn_sequence(session, turn).await.unwrap() == Some(first));
    assert_eq!(
        tx.allocate_native_archive_sequence(session).await.unwrap(),
        2
    );
    let record = NativeArchiveTurn {
        session,
        turn,
        source: Uuid::new_v4(),
        created_by: auth.principal_id,
        created_at: now_ms(),
        sequence: first,
        request_hash: digest,
        evidence: vec![],
        body: ArchivedTurnBody {
            question: "private source question".into(),
            answer: "private source answer".into(),
            evidence_use: EvidenceUse::Reported,
            client_thread: None,
        },
    };
    tx.attach_native_archive_proof(&record).await.unwrap();
    tx.attach_native_archive_proof(&record).await.unwrap();
    assert_eq!(
        tx.require_turn_visible(session, turn).await.unwrap(),
        record.source
    );
    assert_eq!(
        tx.event_content(record.source, true)
            .await
            .unwrap()
            .as_deref(),
        Some("")
    );
    assert!(matches!(
        tx.retract_event(record.source).await,
        Err(StorageError::Forbidden)
    ));
    tx.commit().await.unwrap();
}
