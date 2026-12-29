//! Private archives are bound to logical keys, not caller-selected session IDs.
use super::*;

impl SqliteTx {
    /// Memory assets store their stable logical owner in created_by. Knowledge
    /// stays workspace-scoped. Resolve visibility inside the caller's snapshot.
    pub(super) async fn readable_assets(
        &mut self,
        ids: &[Uuid],
    ) -> StorageResult<std::collections::HashSet<Uuid>> {
        if super::deployment::is_admin_actor(self.principal_id) {
            return Ok(ids.iter().copied().collect());
        }
        let rows = super::read_model::rows_by_ids(
            &mut self.tx,
            self.scope,
            "oc_assets",
            "id,kind IS 'memory' AS private",
            "id",
            ids,
        )
        .await?;
        #[cfg(feature = "host")]
        let learning = self.learning_route_membership(ids).await?.is_learning;
        let mut private = Vec::new();
        let mut readable = std::collections::HashSet::new();
        for row in rows {
            let id: Uuid = row.try_get("id").map_err(sqlite_err)?;
            let is_private: bool = row.try_get("private").map_err(sqlite_err)?;
            #[cfg(feature = "host")]
            let is_private = is_private || learning.contains(&id);
            if is_private {
                private.push(id);
            } else {
                readable.insert(id);
            }
        }
        if !private.is_empty() {
            let owner = self.private_key_id().await?;
            for row in super::read_model::rows_by_ids(
                &mut self.tx,
                self.scope,
                "oc_assets",
                "id,created_by",
                "id",
                &private,
            )
            .await?
            {
                if row
                    .try_get::<Option<Uuid>>("created_by")
                    .map_err(sqlite_err)?
                    == Some(owner)
                {
                    readable.insert(row.try_get("id").map_err(sqlite_err)?);
                }
            }
        }
        Ok(readable)
    }

    pub(super) async fn require_memory_reader(&mut self, asset: Uuid) -> StorageResult<()> {
        if !self.readable_assets(&[asset]).await?.contains(&asset) {
            return Err(StorageError::NotFound);
        }
        Ok(())
    }

    /// Stable identity survives only an explicitly authorized credential rotation.
    pub async fn private_key_id(&mut self) -> StorageResult<Uuid> {
        self.check_permission(Permission::Read).await?;
        sqlite_db::query_scalar(
            "SELECT logical_key_id FROM oc_api_keys WHERE tenant_id=? AND id=? AND NOT revoked",
        )
        .bind(self.scope.tenant_id)
        .bind(self.principal_id)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)?
        .ok_or(StorageError::Forbidden)
    }
    /// Read the authenticated key's binding without creating a session.
    pub async fn bound_private_session(&mut self) -> StorageResult<Option<Uuid>> {
        let owner = self.private_key_id().await?;
        self.private_session_for(owner).await
    }
    pub(super) async fn private_session_for(&mut self, owner: Uuid) -> StorageResult<Option<Uuid>> {
        sqlite_db::query_scalar("SELECT session_id FROM oc_key_sessions WHERE tenant_id=? AND workspace_id=? AND logical_key_id=?")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(owner).fetch_optional(&mut *self.tx).await.map_err(sqlite_err)
    }
    /// Resolve or create the server-assigned session in a write transaction.
    pub async fn private_session_id(&mut self) -> StorageResult<Uuid> {
        let owner = self.private_key_id().await?;
        if let Some(id) = self.private_session_for(owner).await? {
            return Ok(id);
        }
        let id = Uuid::new_v4();
        sqlite_db::query("INSERT INTO oc_key_sessions(tenant_id,workspace_id,logical_key_id,session_id) VALUES(?,?,?,?)")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(owner).bind(id).execute(&mut *self.tx).await.map_err(sqlite_err)?;
        Ok(id)
    }
    /// Workspace membership never confers another key's private session access.
    pub async fn require_private_session(&mut self, session: Uuid) -> StorageResult<()> {
        self.require_private_session_owner(session)
            .await
            .map(|_| ())
    }
    pub(super) async fn require_private_session_owner(
        &mut self,
        session: Uuid,
    ) -> StorageResult<Uuid> {
        let owner = self.private_key_id().await?;
        self.require_session_for_owner(owner, session).await?;
        Ok(owner)
    }
    pub(super) async fn require_session_for_owner(
        &mut self,
        owner: Uuid,
        session: Uuid,
    ) -> StorageResult<()> {
        if self.private_session_for(owner).await? != Some(session) {
            return Err(StorageError::NotFound);
        }
        Ok(())
    }
}

impl SqliteTx {
    /// Guard indirect raw-source access before content or locators leave storage.
    pub(super) async fn require_private_source(&mut self, source: Uuid) -> StorageResult<()> {
        let session:Option<Uuid>=sqlite_db::query_scalar("SELECT session_id FROM oc_session_turns WHERE tenant_id=? AND workspace_id=? AND source_event_id=?")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(source).fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
        if let Some(session) = session {
            self.require_private_session(session).await?;
        }
        let learning_session: Option<Uuid> = sqlite_db::query_scalar("SELECT session_id FROM oc_learnings WHERE tenant_id=? AND workspace_id=? AND source_event_id=? AND session_id IS NOT NULL")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(source).fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
        if let Some(session) = learning_session {
            self.require_private_session(session).await?;
        }
        Ok(())
    }
    /// Private job details are visible only to the bound logical key.
    pub(super) async fn require_private_job(&mut self, job: Uuid) -> StorageResult<()> {
        let job_owner: Option<(Option<Uuid>, String, Uuid)> = sqlite_db::query_as(
            "SELECT asset_id,operation,created_by FROM oc_jobs WHERE tenant_id=? AND workspace_id=? AND id=?",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(job)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        if let Some((asset, operation, creator)) = job_owner {
            // These parent jobs have no asset yet, but their receipts contain
            // private memory results. Resolve the original credential so that
            // authorized rotation retains access without exposing peer jobs.
            if matches!(
                operation.as_str(),
                "consolidate_memory" | "semantic_extract"
            ) && !super::deployment::is_admin_actor(self.principal_id)
            {
                let owner: Option<Uuid> = sqlite_db::query_scalar(
                    "SELECT logical_key_id FROM oc_api_keys WHERE tenant_id=? AND workspace_id=? AND id=?",
                )
                .bind(self.scope.tenant_id)
                .bind(self.scope.workspace_id)
                .bind(creator)
                .fetch_optional(&mut *self.tx)
                .await
                .map_err(sqlite_err)?;
                if owner != Some(self.private_key_id().await?) {
                    return Err(StorageError::NotFound);
                }
            }
            if let Some(asset) = asset {
                self.require_memory_reader(asset).await?;
            }
        }
        if self.require_private_memory_promotion(job).await? {
            return Ok(());
        }
        if self.require_archive_job_scope(job).await? {
            return Ok(());
        }
        let session:Option<Uuid>=sqlite_db::query_scalar("SELECT session_id FROM oc_improve_runs WHERE tenant_id=? AND workspace_id=? AND job_id=?")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(job).fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
        if let Some(session) = session {
            self.require_private_session(session).await?;
        }
        let session:Option<Uuid>=sqlite_db::query_scalar("SELECT session_id FROM oc_learnings WHERE tenant_id=? AND workspace_id=? AND ingest_job_id=? AND session_id IS NOT NULL")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(job).fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
        if let Some(session) = session {
            self.require_private_session(session).await?;
        }
        Ok(())
    }

    pub(crate) async fn require_private_memory_promotion(
        &mut self,
        id: Uuid,
    ) -> StorageResult<bool> {
        let owner: Option<Uuid> = sqlite_db::query_scalar(
            "SELECT owner_key_id FROM oc_memory_promotion_drafts WHERE tenant_id=? AND workspace_id=?
             AND (id=? OR publication_job_id=?)",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(id)
        .bind(id)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        let Some(owner) = owner else {
            return Ok(false);
        };
        if self.private_key_id().await? != owner {
            return Err(StorageError::NotFound);
        }
        Ok(true)
    }

    pub(crate) async fn require_archive_job_scope(&mut self, job: Uuid) -> StorageResult<bool> {
        let row: Option<(Uuid, Option<String>, Option<String>)> = sqlite_db::query_as(
            "SELECT source_event_id,json_extract(payload,'$.session_id'),json_extract(payload,'$.archive_turn') \
             FROM oc_jobs WHERE tenant_id=? AND workspace_id=? AND id=? AND operation='extract' \
             AND json_type(payload,'$.archive_turn') IS NOT NULL",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(job)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        let Some((source, session, turn)) = row else {
            return Ok(false);
        };
        let parse = |value: Option<String>| {
            value
                .and_then(|value| value.parse::<Uuid>().ok())
                .filter(|id| !id.is_nil())
                .ok_or_else(|| StorageError::Unavailable("invalid private archive job".into()))
        };
        let (session, turn) = (parse(session)?, parse(turn)?);
        self.require_private_session(session).await?;
        if !self
            .native_archive_live_proof_digest(session, turn)
            .await?
            .is_some_and(|(actual, _)| actual == source)
        {
            return Err(StorageError::NotFound);
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::SessionTurnInput;
    use crate::storage::{DomainTx, RelationalStore};

    #[tokio::test]
    async fn private_archive_isolation_and_authorized_rotation() {
        let dir = tempfile::tempdir().unwrap();
        let store = SqliteStore::open(dir.path().join("private.db"))
            .await
            .unwrap();
        let scope = Scope {
            tenant_id: Uuid::new_v4(),
            workspace_id: Uuid::new_v4(),
        };
        let first = store.create_key_workspace(scope, "private").await.unwrap();
        let auth = store.authenticate(&first.token).await.unwrap();
        let mut tx = store.begin(auth.clone()).await.unwrap();
        let session = tx.private_session_id().await.unwrap();
        let logical = tx.private_key_id().await.unwrap();
        assert_eq!(session, tx.private_session_id().await.unwrap());
        let turn = SessionTurnInput {
            turn_id: Uuid::new_v4(),
            question: "private question".into(),
            answer: "private answer".into(),
            used_evidence: vec![],
            evidence_use: Default::default(),
            client_thread: None,
        };
        let (source, _) = tx.register_turn(session, &turn, "hash").await.unwrap();
        tx.commit().await.unwrap();
        let foreign_scope = Scope {
            tenant_id: scope.tenant_id,
            workspace_id: Uuid::new_v4(),
        };
        let foreign = store
            .create_key_workspace(foreign_scope, "other")
            .await
            .unwrap();
        let other_auth = store.authenticate(&foreign.token).await.unwrap();
        let mut forged = auth.clone();
        forged.scope = foreign_scope;
        assert!(matches!(
            store.begin(forged).await,
            Err(StorageError::Forbidden)
        ));
        let mut tx = store.begin(other_auth).await.unwrap();
        assert_ne!(session, tx.private_session_id().await.unwrap());
        assert!(matches!(
            tx.require_turn_visible(session, turn.turn_id).await,
            Err(StorageError::NotFound)
        ));
        assert!(matches!(
            tx.register_turn(session, &turn, "hash").await,
            Err(StorageError::NotFound)
        ));
        assert_eq!(tx.event_content_inner(source, true).await.unwrap(), None);
        assert!(matches!(
            tx.event_file_inner(source).await,
            Err(StorageError::NotFound)
        ));
        assert_eq!(tx.retract_event_inner(source).await.unwrap(), 0);
        tx.commit().await.unwrap();
        let admin = store.rotate_deployment_admin().await.unwrap();
        let admin_auth = store
            .authorize_deployment_workspace(&admin, scope.workspace_id)
            .await
            .unwrap();
        let mut tx = store.begin(admin_auth).await.unwrap();
        assert!(matches!(
            tx.require_private_session(session).await,
            Err(StorageError::Forbidden)
        ));
        tx.rollback().await.unwrap();
        let replacement = store
            .rotate_workspace_key(scope, first.key_id)
            .await
            .unwrap();
        assert!(store.authenticate(&first.token).await.is_err());
        assert!(matches!(
            store.begin(auth.clone()).await,
            Err(StorageError::Forbidden)
        ));
        let new_auth = store.authenticate(&replacement.token).await.unwrap();
        let mut tx = store.begin(new_auth).await.unwrap();
        assert_eq!(logical, tx.private_key_id().await.unwrap());
        assert_eq!(session, tx.private_session_id().await.unwrap());
        assert!(tx.require_turn_visible(session, turn.turn_id).await.is_ok());
        tx.commit().await.unwrap();
        assert_eq!(
            store.authenticate(&foreign.token).await.unwrap().scope,
            foreign_scope
        );
    }
}
