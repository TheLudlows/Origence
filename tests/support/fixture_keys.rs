//! Synthetic authority rows used by storage and protocol tests.
#![allow(dead_code)] // Each integration executable uses different fixture operations.
use origence::storage::{
    IssuedKey, Scope, SqliteStore, StorageError, StorageResult, hash, sqlite_db,
};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

pub fn fixture_identity(stable_id: impl Into<String>) -> origence::memory_identity::MemoryIdentity {
    use origence::memory_identity::{MemoryIdentity, MemorySubject, SubjectKind};
    MemoryIdentity {
        subject: MemorySubject {
            kind: SubjectKind::Service,
            stable_id: stable_id.into(),
        },
        predicate: "fixture.memory".into(),
        context: Default::default(),
    }
}

pub trait FixtureKeys {
    async fn create_workspace(
        &self,
        tenant_id: Uuid,
        workspace_id: Uuid,
        name: &str,
    ) -> StorageResult<()>;
    async fn seed_workspace_key(&self, scope: Scope) -> StorageResult<IssuedKey>;
    async fn revoke_key(&self, key_id: Uuid) -> StorageResult<()>;
    async fn seed_legacy_memory(&self, scope: Scope, fact_key: &str) -> StorageResult<Uuid>;
}

fn fixture_error(error: impl std::fmt::Display) -> StorageError {
    StorageError::Unavailable(error.to_string())
}

fn fixture_time() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

impl FixtureKeys for SqliteStore {
    async fn create_workspace(
        &self,
        tenant_id: Uuid,
        workspace_id: Uuid,
        name: &str,
    ) -> StorageResult<()> {
        sqlite_db::query(
            "INSERT INTO oc_workspaces(tenant_id, id, name, created_at) VALUES (?, ?, ?, ?)",
        )
        .bind(tenant_id)
        .bind(workspace_id)
        .bind(name)
        .bind(fixture_time())
        .execute(self.pool())
        .await
        .map_err(fixture_error)?;
        Ok(())
    }

    async fn seed_workspace_key(&self, scope: Scope) -> StorageResult<IssuedKey> {
        let key_id = Uuid::new_v4();
        let token = format!("oc_{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        sqlite_db::query(
            "INSERT INTO oc_api_keys(id, logical_key_id, tenant_id, workspace_id, token_hash, revoked, created_at) \
             VALUES (?, ?, ?, ?, ?, 0, ?)",
        )
        .bind(key_id)
        .bind(key_id)
        .bind(scope.tenant_id)
        .bind(scope.workspace_id)
        .bind(hash(&token))
        .bind(fixture_time())
        .execute(self.pool())
        .await
        .map_err(fixture_error)?;
        Ok(IssuedKey { key_id, token })
    }

    /// Seed an existing unidentified asset for read and collision tests.
    async fn seed_legacy_memory(&self, scope: Scope, fact_key: &str) -> StorageResult<Uuid> {
        let id = Uuid::new_v4();
        let owner: Option<Uuid> = sqlite_db::query_scalar("SELECT logical_key_id FROM oc_api_keys WHERE tenant_id=? AND workspace_id=? ORDER BY created_at,id LIMIT 1")
            .bind(scope.tenant_id).bind(scope.workspace_id).fetch_optional(self.pool()).await.map_err(fixture_error)?;
        sqlite_db::query(
            "INSERT INTO oc_assets(tenant_id,workspace_id,id,kind,title,fact_key,created_at,created_by) \
             VALUES(?,?,?,'memory',?,?,?,?)",
        )
        .bind(scope.tenant_id)
        .bind(scope.workspace_id)
        .bind(id)
        .bind(fact_key)
        .bind(fact_key)
        .bind(fixture_time())
        .bind(owner)
        .execute(self.pool())
        .await
        .map_err(fixture_error)?;
        Ok(id)
    }

    async fn revoke_key(&self, key_id: Uuid) -> StorageResult<()> {
        sqlite_db::query("UPDATE oc_api_keys SET revoked = 1 WHERE id = ?")
            .bind(key_id)
            .execute(self.pool())
            .await
            .map_err(fixture_error)?;
        Ok(())
    }
}
