//! Workspace member credentials and their stable identities.
use super::*;

/// Resolve execution authority from a job's persisted creator or the worker's
/// current actor on retry. Never use request-supplied actor IDs here.
#[cfg(feature = "host")]
pub(super) async fn job_execution_key(
    conn: &mut Connection,
    scope: Scope,
    original: Uuid,
    archive_extraction: bool,
) -> StorageResult<Uuid> {
    if !archive_extraction && super::deployment::is_admin_actor(original) {
        // This UUID namespace is reserved for verified deployment admins at
        // admission. Keep the job's scope and recorded submitter across rotation.
        return super::deployment::current_admin_actor(conn)
            .await?
            .ok_or(StorageError::Forbidden);
    }
    let submitted: Option<(Uuid, bool)> = sqlite_db::query_as(
        "SELECT logical_key_id,revoked FROM oc_api_keys WHERE tenant_id=? AND workspace_id=? AND id=?",
    )
    .bind(scope.tenant_id)
    .bind(scope.workspace_id)
    .bind(original)
    .fetch_optional(&mut *conn)
    .await
    .map_err(sqlite_err)?;
    let Some((logical, revoked)) = submitted else {
        return Err(StorageError::Forbidden);
    };
    if !revoked {
        return Ok(original);
    }
    sqlite_db::query_scalar(
        "SELECT id FROM oc_api_keys WHERE tenant_id=? AND workspace_id=? AND logical_key_id=? AND NOT revoked",
    )
    .bind(scope.tenant_id)
    .bind(scope.workspace_id)
    .bind(logical)
    .fetch_optional(conn)
    .await
    .map_err(sqlite_err)?
    .ok_or(StorageError::Forbidden)
}

async fn insert_workspace_key(
    conn: &mut Connection,
    scope: Scope,
    logical_id: Uuid,
    key_id: Uuid,
) -> StorageResult<IssuedKey> {
    let token = format!("oc_{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    sqlite_db::query(
        "INSERT INTO oc_api_keys(id,logical_key_id,tenant_id,workspace_id,token_hash,created_at)
         VALUES(?,?,?,?,?,?)",
    )
    .bind(key_id)
    .bind(logical_id)
    .bind(scope.tenant_id)
    .bind(scope.workspace_id)
    .bind(hash(&token))
    .bind(now_ms())
    .execute(conn)
    .await
    .map_err(sqlite_err)?;
    Ok(IssuedKey { key_id, token })
}

impl SqliteStore {
    #[cfg(feature = "host")]
    pub(crate) async fn job_execution_key(
        &self,
        scope: Scope,
        creator: Uuid,
        archive_extraction: bool,
    ) -> StorageResult<Uuid> {
        let mut tx = self.pool.begin().await.map_err(sqlite_err)?;
        let current = job_execution_key(&mut tx, scope, creator, archive_extraction).await?;
        tx.commit().await.map_err(sqlite_err)?;
        Ok(current)
    }

    /// Atomically create an isolated workspace and its first credential.
    pub async fn create_key_workspace(&self, scope: Scope, name: &str) -> StorageResult<IssuedKey> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(sqlite_err)?;
        let key = create_workspace_with_key(&mut tx, scope, name).await?;
        tx.commit().await.map_err(sqlite_err)?;
        Ok(key)
    }

    /// Replace this exact active credential without changing its member identity.
    pub async fn rotate_workspace_key(
        &self,
        scope: Scope,
        key_id: Uuid,
    ) -> StorageResult<IssuedKey> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(sqlite_err)?;
        let logical_id: Uuid = sqlite_db::query_scalar(
            "UPDATE oc_api_keys SET revoked=1
             WHERE tenant_id=? AND workspace_id=? AND id=? AND NOT revoked
             RETURNING logical_key_id",
        )
        .bind(scope.tenant_id)
        .bind(scope.workspace_id)
        .bind(key_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(sqlite_err)?
        .ok_or(StorageError::Unauthorized)?;
        let key = insert_workspace_key(&mut tx, scope, logical_id, Uuid::new_v4()).await?;
        tx.commit().await.map_err(sqlite_err)?;
        Ok(key)
    }
}

/// Create the workspace and credential within the caller's write transaction.
pub(super) async fn create_workspace_with_key(
    conn: &mut Connection,
    scope: Scope,
    name: &str,
) -> StorageResult<IssuedKey> {
    let name = name.trim();
    if scope.workspace_id.is_nil()
        || scope.tenant_id.is_nil()
        || name.is_empty()
        || name.len() > 256
        || name.contains('\0')
    {
        return Err(StorageError::InvalidArgument(
            "invalid workspace identity or name",
        ));
    }
    sqlite_db::query("INSERT INTO oc_workspaces(tenant_id,id,name,created_at) VALUES(?,?,?,?)")
        .bind(scope.tenant_id)
        .bind(scope.workspace_id)
        .bind(name)
        .bind(now_ms())
        .execute(&mut *conn)
        .await
        .map_err(sqlite_err)?;
    issue_member_key(conn, scope).await
}

pub(super) async fn issue_member_key(
    conn: &mut Connection,
    scope: Scope,
) -> StorageResult<IssuedKey> {
    let id = Uuid::new_v4();
    insert_workspace_key(conn, scope, id, id).await
}

#[cfg(feature = "host")]
impl SqliteTx {
    pub(crate) async fn require_member_owner(&mut self, owner: Uuid) -> StorageResult<()> {
        self.check_permission(Permission::Write).await?;
        if super::deployment::is_admin_actor(self.principal_id) || owner == self.principal_id {
            return Ok(());
        }
        let member = self.private_key_id().await?;
        let owns: bool = sqlite_db::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM oc_api_keys
             WHERE tenant_id=? AND workspace_id=? AND id=? AND logical_key_id=?)",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(owner)
        .bind(member)
        .fetch_one(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        if !owns {
            return Err(StorageError::Forbidden);
        }
        Ok(())
    }

    pub(crate) async fn require_content_owner(
        &mut self,
        kind: &str,
        id: Uuid,
    ) -> StorageResult<()> {
        if super::deployment::is_admin_actor(self.principal_id) {
            return self.check_permission(Permission::Write).await;
        }
        let statement = match kind {
            "asset" => {
                "SELECT created_by FROM oc_assets WHERE tenant_id=? AND workspace_id=? AND id=?"
            }
            "event" => {
                "SELECT created_by FROM oc_events WHERE tenant_id=? AND workspace_id=? AND id=?"
            }
            "file" => {
                "SELECT created_by FROM oc_files WHERE tenant_id=? AND workspace_id=? AND id=?"
            }
            _ => return Err(StorageError::InvalidArgument("invalid content kind")),
        };
        let owner: Option<Uuid> = sqlite_db::query_scalar(statement)
            .bind(self.scope.tenant_id)
            .bind(self.scope.workspace_id)
            .bind(id)
            .fetch_optional(&mut *self.tx)
            .await
            .map_err(sqlite_err)?
            .ok_or(StorageError::NotFound)?;
        self.require_member_owner(owner.ok_or(StorageError::Forbidden)?)
            .await
    }
}
