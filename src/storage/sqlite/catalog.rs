//! Bounded, scoped catalog reads. Each visible asset reuses the normal read contract.
use super::*;

impl SqliteTx {
    pub async fn asset_catalog(
        &mut self,
        kind: &str,
        after: Uuid,
        limit: usize,
        knowledge_base_id: Option<Uuid>,
    ) -> StorageResult<Value> {
        self.check_permission(Permission::Read).await?;
        self.asset_catalog_in_scope(kind, after, limit, knowledge_base_id)
            .await
    }

    pub(crate) async fn asset_catalog_in_scope(
        &mut self,
        kind: &str,
        after: Uuid,
        limit: usize,
        knowledge_base_id: Option<Uuid>,
    ) -> StorageResult<Value> {
        if !matches!(kind, "memory" | "knowledge") || !(1..=100).contains(&limit) {
            return Err(StorageError::InvalidArgument("invalid catalog page"));
        }
        if knowledge_base_id.is_some() && kind != "knowledge" {
            return Err(StorageError::InvalidArgument(
                "knowledge base filter requires knowledge",
            ));
        }
        self.require_knowledge_base(knowledge_base_id).await?;
        let owner = if kind == "memory" && !super::deployment::is_admin_actor(self.principal_id) {
            Some(self.private_key_id().await?)
        } else {
            None
        };
        let ids: Vec<Uuid> = sqlite_db::query_scalar(
            "SELECT id FROM oc_assets WHERE tenant_id=? AND workspace_id=? AND kind=? \
             AND (? IS NULL OR knowledge_base_id=?) \
             AND (? IS NULL OR created_by=?) AND NOT deleted AND current_version IS NOT NULL AND id>? ORDER BY id LIMIT ?",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(kind)
        .bind(knowledge_base_id)
        .bind(knowledge_base_id)
        .bind(owner)
        .bind(owner)
        .bind(after)
        .bind((limit + 1) as i64)
        .fetch_all(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        let more = ids.len() > limit;
        let mut items = Vec::new();
        let mut cursor = after;
        for id in ids.into_iter().take(limit) {
            cursor = id;
            match self.asset_view(id, None).await {
                Ok(mut value) => {
                    // Catalogs expose metadata, never entire document bodies or quotes.
                    let map = value
                        .as_object_mut()
                        .ok_or_else(|| StorageError::Unavailable("invalid asset record".into()))?;
                    map.remove("semantic_values");
                    items.push(value);
                }
                Err(StorageError::NotFound) => {} // Withdrawn/invalid sources are not visible.
                Err(error) => return Err(error),
            }
        }
        Ok(json!({"items":items,"next_after":more.then_some(cursor)}))
    }

    pub async fn memory_catalog(
        &mut self,
        filter: &crate::memory_identity::MemoryCatalogFilter,
        after: Uuid,
        limit: usize,
    ) -> StorageResult<Value> {
        self.check_permission(Permission::Read).await?;
        let owner = if super::deployment::is_admin_actor(self.principal_id) {
            None
        } else {
            Some(self.private_key_id().await?)
        };
        filter
            .validate()
            .map_err(|_| StorageError::InvalidArgument("invalid memory filter"))?;
        if !(1..=100).contains(&limit) {
            return Err(StorageError::InvalidArgument("invalid catalog page"));
        }
        // Seek the scoped primary key, with no unindexed predicate before LIMIT:
        // at most 100 candidates plus one lookahead, including hidden/non-memory rows.
        let rows: Vec<(Uuid, String, bool, Option<i32>, Option<String>)> = sqlite_db::query_as(
            "SELECT id,kind,deleted,current_version,identity_json FROM oc_assets \
             WHERE tenant_id=? AND workspace_id=? AND (? IS NULL OR created_by=?) AND id>? ORDER BY id LIMIT 101",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(owner)
        .bind(owner)
        .bind(after)
        .fetch_all(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        let count = rows.len();
        let mut scanned = 0;
        let mut cursor = after;
        let mut items = Vec::new();
        for (id, kind, deleted, version, identity) in rows.into_iter().take(100) {
            scanned += 1;
            cursor = id;
            if kind == "memory" && !deleted && version.is_some() {
                let identity: Option<crate::memory_identity::MemoryIdentity> = identity
                    .map(|value| serde_json::from_str(&value))
                    .transpose()
                    .map_err(|_| StorageError::Unavailable("invalid memory identity".into()))?;
                if filter.matches(identity.as_ref()) {
                    match self.asset_view(id, None).await {
                        Ok(mut value) => {
                            let map = value.as_object_mut().ok_or_else(|| {
                                StorageError::Unavailable("invalid asset record".into())
                            })?;
                            map.remove("semantic_values");
                            items.push(value);
                        }
                        Err(StorageError::NotFound) => {}
                        Err(error) => return Err(error),
                    }
                }
            }
            if items.len() == limit {
                break;
            }
        }
        Ok(json!({"items":items,"next_after":(scanned < count).then_some(cursor)}))
    }
}
