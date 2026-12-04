use super::*;

impl Service {
    pub async fn create_knowledge_base(
        &self,
        auth: &AuthContext,
        key: &str,
        name: &str,
    ) -> Result<Value> {
        let name = name.trim();
        if name.is_empty() || name.len() > 256 || name.chars().any(char::is_control) {
            return Err(AppError::Invalid("knowledge base name invalid".into()));
        }
        let (mut tx, cached) = self
            .command(
                auth,
                Permission::Write,
                "create_knowledge_base",
                key,
                &json!({"name":name}),
            )
            .await?;
        if let Some(value) = cached {
            return Ok(value);
        }
        let id = tx.create_knowledge_base(name).await?;
        tx.audit("knowledge_base.created", id, json!({})).await?;
        Self::finish(tx, json!({"knowledge_base_id":id,"name":name})).await
    }

    pub async fn list_knowledge_bases(
        &self,
        auth: &AuthContext,
        after: Uuid,
        limit: usize,
    ) -> Result<Value> {
        let mut tx = self.read(auth, Permission::Read).await?;
        let page = tx.knowledge_base_page(after, limit).await?;
        tx.commit().await?;
        Ok(page)
    }

    pub async fn list_assets(
        &self,
        auth: &AuthContext,
        kind: &str,
        after: Uuid,
        limit: usize,
        knowledge_base_id: Option<Uuid>,
    ) -> Result<Value> {
        let mut tx = self.read(auth, Permission::Read).await?;
        let value = tx
            .asset_catalog(kind, after, limit, knowledge_base_id)
            .await?;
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
