//! Legacy fact slots and asset-level structured identity bindings.
use super::*;
use crate::memory_identity::MemoryIdentity;

/// Decode only at the caller's existing visibility/route boundary. The schema
/// enforces the pair and memory kind; recheck them for corrupt/custom fixtures.
pub(super) fn identity_body(
    row: &sqlite_db::Row,
) -> StorageResult<Option<(String, MemoryIdentity)>> {
    let key: Option<String> = row.try_get("identity_key").map_err(sqlite_err)?;
    let body: Option<String> = row.try_get("identity_json").map_err(sqlite_err)?;
    match (key, body) {
        (None, None) => Ok(None),
        (Some(key), Some(body)) => {
            if row.try_get::<String>("kind").map_err(sqlite_err)? != "memory" {
                return Err(StorageError::Unavailable(
                    "memory identity binding mismatch".into(),
                ));
            }
            let identity = serde_json::from_str(&body)
                .map_err(|_| StorageError::Unavailable("invalid stored memory identity".into()))?;
            Ok(Some((key, identity)))
        }
        _ => Err(StorageError::Unavailable(
            "memory identity binding mismatch".into(),
        )),
    }
}

pub(super) fn checked_identity(
    scope: Scope,
    row: &sqlite_db::Row,
) -> StorageResult<Option<MemoryIdentity>> {
    identity_body(row)?
        .map(|(key, identity)| {
            let expected = identity
                .key(scope)
                .map_err(|_| StorageError::Unavailable("invalid stored memory identity".into()))?;
            if key != expected {
                return Err(StorageError::Unavailable(
                    "memory identity binding mismatch".into(),
                ));
            }
            Ok(identity)
        })
        .transpose()
}

impl SqliteTx {
    #[cfg(feature = "host")]
    pub(crate) async fn identity_for_asset(
        &mut self,
        asset: Uuid,
    ) -> StorageResult<Option<MemoryIdentity>> {
        let row = sqlite_db::query(
            "SELECT kind,identity_key,identity_json FROM oc_assets WHERE tenant_id=? AND workspace_id=? AND id=?",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(asset)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        row.map(|row| checked_identity(self.scope, &row))
            .transpose()
            .map(Option::flatten)
    }

    pub(super) async fn identity_view_inner(
        &mut self,
        identity: &MemoryIdentity,
    ) -> StorageResult<Value> {
        let owner = if super::deployment::is_admin_actor(self.principal_id) {
            None
        } else {
            Some(self.private_key_id().await?)
        };
        let key = identity
            .key(self.scope)
            .map_err(|_| StorageError::Conflict("invalid memory identity".into()))?;
        let row = sqlite_db::query(
            "SELECT id,kind,identity_key,identity_json FROM oc_assets \
             WHERE tenant_id=? AND workspace_id=? AND identity_key=? AND (? IS NULL OR created_by=?) ORDER BY id LIMIT 2",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(key)
        .bind(owner)
        .bind(owner)
        .fetch_all(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        if row.len() > 1 {
            return Err(StorageError::Conflict(
                "select an exact memory ID for this identity".into(),
            ));
        }
        let row = row.into_iter().next().ok_or(StorageError::NotFound)?;
        let asset = row.try_get("id").map_err(sqlite_err)?;
        if checked_identity(self.scope, &row)?.as_ref() != Some(identity) {
            return Err(StorageError::Unavailable(
                "memory identity binding mismatch".into(),
            ));
        }
        self.asset_view(asset, None).await
    }

    pub(super) async fn identity_slot_inner(
        &mut self,
        identity: &MemoryIdentity,
    ) -> StorageResult<(Uuid, Option<i32>)> {
        let owner = self.private_key_id().await?;
        let key = identity
            .key(self.scope)
            .map_err(|_| StorageError::Conflict("invalid memory identity".into()))?;
        // Exact schema admission guarantees this scoped identity index.
        // State the partial-index predicate explicitly; canonical keys are non-null.
        let existing = sqlite_db::query(
            "SELECT id,current_version,deleted,kind,identity_key,identity_json FROM oc_assets \
             INDEXED BY oc_memory_identity_slot WHERE tenant_id=? AND workspace_id=? \
             AND identity_key=? AND created_by=? AND kind='memory' AND identity_key IS NOT NULL",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(&key)
        .bind(owner)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        if let Some(row) = existing {
            let asset = row.try_get("id").map_err(sqlite_err)?;
            let version = row.try_get("current_version").map_err(sqlite_err)?;
            let deleted: bool = row.try_get("deleted").map_err(sqlite_err)?;
            // The requested identity is validated and selected by its canonical
            // key. Comparing the body establishes key/body agreement while
            // preserving Conflict before the tombstone check.
            if identity_body(&row)?.as_ref().map(|(_, body)| body) != Some(identity) {
                return Err(StorageError::Conflict(
                    "memory identity binding mismatch".into(),
                ));
            }
            if deleted {
                return Err(StorageError::Conflict(
                    "memory identity asset was deleted".into(),
                ));
            }
            return Ok((asset, version));
        }
        let collision: bool = sqlite_db::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM oc_assets WHERE tenant_id=? AND workspace_id=? AND kind='memory' AND fact_key=? AND created_by=?)",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(&key)
        .bind(owner)
        .fetch_one(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        if collision {
            return Err(StorageError::Conflict(
                "memory identity conflicts with a legacy fact slot".into(),
            ));
        }
        let asset = Uuid::new_v4();
        let encoded = serde_json::to_string(identity)
            .map_err(|_| StorageError::Unavailable("memory identity encoding failed".into()))?;
        sqlite_db::query(
            "INSERT INTO oc_assets(tenant_id,workspace_id,id,kind,title,fact_key,created_at,identity_key,identity_json,created_by) VALUES (?,?,?,'memory',?,?,?,?,?,?)",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(asset)
        .bind(&identity.predicate)
        .bind(&key)
        .bind(now_ms())
        .bind(&key)
        .bind(encoded)
        .bind(owner)
        .execute(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        #[cfg(feature = "host")]
        if identity.predicate.starts_with("preference.") {
            self.reserve_preference(owner, &key).await?;
        }
        Ok((asset, None))
    }
}

#[cfg(feature = "host")]
impl SqliteTx {
    /// Raw asset identity columns, including unidentified assets. No current or
    /// semantic-status guard: consumers decode after their route filtering.
    pub(super) async fn identity_rows_for_assets(
        &mut self,
        assets: &[Uuid],
    ) -> StorageResult<HashMap<Uuid, sqlite_db::Row>> {
        if assets.is_empty() {
            return Ok(HashMap::new());
        }
        super::read_model::rows_by_ids(
            &mut self.tx,
            self.scope,
            "oc_assets",
            "id,kind,identity_key,identity_json",
            "id",
            assets,
        )
        .await?
        .into_iter()
        .map(|row| Ok((row.try_get("id").map_err(sqlite_err)?, row)))
        .collect()
    }
}
