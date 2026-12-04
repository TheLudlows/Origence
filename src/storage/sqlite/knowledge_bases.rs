use super::*;

impl SqliteTx {
    #[cfg(feature = "host")]
    pub(crate) async fn create_knowledge_base(&mut self, name: &str) -> StorageResult<Uuid> {
        let id = Uuid::new_v4();
        let inserted = sqlite_db::query(
            "INSERT INTO oc_knowledge_bases(tenant_id,workspace_id,id,name) VALUES(?,?,?,?) \
             ON CONFLICT(tenant_id,workspace_id,name) DO NOTHING",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(id)
        .bind(name)
        .execute(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        if inserted.rows_affected() == 0 {
            return Err(StorageError::Conflict(
                "knowledge base name already exists".into(),
            ));
        }
        Ok(id)
    }

    #[cfg(feature = "host")]
    pub(crate) async fn knowledge_base_page(
        &mut self,
        after: Uuid,
        limit: usize,
    ) -> StorageResult<Value> {
        if !(1..=100).contains(&limit) {
            return Err(StorageError::InvalidArgument("invalid knowledge base page"));
        }
        let mut rows: Vec<(Uuid, String)> = sqlite_db::query_as(
            "SELECT id,name FROM oc_knowledge_bases WHERE tenant_id=? AND workspace_id=? \
             AND id>? ORDER BY id LIMIT ?",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(after)
        .bind(limit + 1)
        .fetch_all(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        let more = rows.len() > limit;
        rows.truncate(limit);
        let next_after = rows.last().filter(|_| more).map(|(id, _)| *id);
        let items: Vec<_> = rows
            .into_iter()
            .map(|(id, name)| json!({"knowledge_base_id":id,"name":name}))
            .collect();
        Ok(json!({"items":items,"next_after":next_after}))
    }

    pub(crate) async fn require_knowledge_base(&mut self, id: Option<Uuid>) -> StorageResult<()> {
        if let Some(id) = id {
            let found: Option<Uuid> = sqlite_db::query_scalar(
                "SELECT id FROM oc_knowledge_bases WHERE tenant_id=? AND workspace_id=? AND id=?",
            )
            .bind(self.scope.tenant_id)
            .bind(self.scope.workspace_id)
            .bind(id)
            .fetch_optional(&mut *self.tx)
            .await
            .map_err(sqlite_err)?;
            found.ok_or(StorageError::NotFound)?;
        }
        Ok(())
    }

    #[cfg(feature = "host")]
    pub(crate) async fn verify_knowledge_base_assets(
        &mut self,
        id: Uuid,
        assets: impl IntoIterator<Item = Uuid>,
    ) -> StorageResult<()> {
        self.require_knowledge_base(Some(id)).await?;
        let assets = read_model::unique_ids(assets);
        let rows = read_model::rows_by_ids(
            &mut self.tx,
            self.scope,
            "oc_assets",
            "id,knowledge_base_id",
            "id",
            &assets,
        )
        .await?;
        if rows.len() != assets.len() {
            return Err(StorageError::Conflict(
                "knowledge base membership changed".into(),
            ));
        }
        for row in rows {
            if row
                .try_get::<Option<Uuid>>("knowledge_base_id")
                .map_err(sqlite_err)?
                != Some(id)
            {
                return Err(StorageError::Conflict(
                    "knowledge base membership changed".into(),
                ));
            }
        }
        Ok(())
    }
}
