use super::*;

impl Service {
    pub async fn list_assets(
        &self,
        auth: &AuthContext,
        kind: &str,
        after: Uuid,
        limit: usize,
    ) -> Result<Value> {
        let mut tx = self.read(auth, Permission::Read).await?;
        let value = tx.asset_catalog(kind, after, limit).await?;
        tx.commit().await?;
        Ok(value)
    }

    pub async fn list_memories(
        &self,
        auth: &AuthContext,
        filter: &crate::memory_identity::MemoryCatalogFilter,
        after: Uuid,
        limit: usize,
    ) -> Result<Value> {
        let mut tx = self.read(auth, Permission::Read).await?;
        let value = tx.memory_catalog(filter, after, limit).await?;
        tx.commit().await?;
        Ok(value)
    }
}
