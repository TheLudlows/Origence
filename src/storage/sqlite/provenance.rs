//! Source events/files, withdrawal and artifact ownership.
use super::*;

impl SqliteTx {
    #[cfg(feature = "host")]
    async fn published_source(&mut self, source: Uuid) -> StorageResult<bool> {
        let assets: Vec<Uuid> = sqlite_db::query_scalar(
            "SELECT asset_id FROM oc_versions WHERE tenant_id=? AND workspace_id=? AND source_event_id=?",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(source)
        .fetch_all(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        for asset in assets {
            if self
                .learning_route_membership(&[asset])
                .await?
                .is_learning
                .contains(&asset)
            {
                continue;
            }
            let shared: bool = sqlite_db::query_scalar("SELECT EXISTS(SELECT 1 FROM oc_assets WHERE tenant_id=? AND workspace_id=? AND id=? AND kind='knowledge' AND NOT deleted)")
                .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(asset).fetch_one(&mut *self.tx).await.map_err(sqlite_err)?;
            if shared {
                return Ok(true);
            }
        }
        Ok(false)
    }

    #[cfg(feature = "host")]
    pub(crate) async fn require_source_reader(&mut self, source: Uuid) -> StorageResult<()> {
        match self.require_content_owner("event", source).await {
            Err(StorageError::Forbidden) if self.published_source(source).await? => Ok(()),
            Err(StorageError::Forbidden) => Err(StorageError::NotFound),
            result => result,
        }
    }

    #[cfg(feature = "host")]
    pub(crate) async fn require_file_reader(&mut self, file: Uuid) -> StorageResult<()> {
        match self.require_content_owner("file", file).await {
            Ok(()) => return Ok(()),
            Err(StorageError::Forbidden) => {}
            Err(error) => return Err(error),
        }
        let mut after = Uuid::nil();
        loop {
            let sources: Vec<Uuid> = sqlite_db::query_scalar(
                "SELECT id FROM oc_events WHERE tenant_id=? AND workspace_id=? AND file_id=?
                 AND state='active' AND id>? ORDER BY id LIMIT 64",
            )
            .bind(self.scope.tenant_id)
            .bind(self.scope.workspace_id)
            .bind(file)
            .bind(after)
            .fetch_all(&mut *self.tx)
            .await
            .map_err(sqlite_err)?;
            for source in &sources {
                if self.published_source(*source).await? {
                    return Ok(());
                }
            }
            if sources.len() < 64 {
                return Err(StorageError::NotFound);
            }
            after = sources[63];
        }
    }

    pub(super) async fn create_event_inner(
        &mut self,
        kind: &str,
        content: &str,
        file: Option<Uuid>,
    ) -> StorageResult<Uuid> {
        let id = Uuid::new_v4();
        sqlite_db::query(
            "INSERT INTO oc_events(tenant_id, workspace_id, id, content, kind, file_id, state, created_by, created_at) \
             VALUES (?, ?, ?, ?, ?, ?, 'active', ?, ?)",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(id)
        .bind(content)
        .bind(kind)
        .bind(file)
        .bind(self.principal_id)
        .bind(now_ms())
        .execute(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        Ok(id)
    }

    pub(super) async fn insert_file_inner(
        &mut self,
        name: &str,
        media_type: &str,
        hash: &str,
        size: i64,
    ) -> StorageResult<Uuid> {
        let id = Uuid::new_v4();
        sqlite_db::query(
            "INSERT INTO oc_files(tenant_id, workspace_id, id, name, media_type, hash, size, deleted, created_by, created_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, 0, ?, ?)",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(id)
        .bind(name)
        .bind(media_type)
        .bind(hash)
        .bind(size)
        .bind(self.principal_id)
        .bind(now_ms())
        .execute(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        Ok(id)
    }

    pub(super) async fn file_exists_inner(&mut self, id: Uuid) -> StorageResult<bool> {
        sqlite_db::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM oc_files WHERE tenant_id = ? AND workspace_id = ? AND id = ? AND NOT deleted)",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(id)
        .fetch_one(&mut *self.tx)
        .await
        .map_err(sqlite_err)
    }

    pub(super) async fn file_hash_inner(&mut self, id: Uuid) -> StorageResult<Option<String>> {
        sqlite_db::query_scalar(
            "SELECT hash FROM oc_files WHERE tenant_id = ? AND workspace_id = ? AND id = ? AND NOT deleted",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(id)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)
    }

    pub(super) async fn file_visible_inner(&mut self, id: Uuid) -> StorageResult<bool> {
        self.file_exists(id).await
    }

    pub(super) async fn retract_event_inner(&mut self, id: Uuid) -> StorageResult<u64> {
        self.require_private_source(id).await?;
        let kind: Option<String> = sqlite_db::query_scalar(
            "SELECT kind FROM oc_events WHERE tenant_id=? AND workspace_id=? AND id=?",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(id)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        if kind.as_deref() == Some("session_turn") {
            return Err(StorageError::Forbidden);
        }
        sqlite_db::query(
            "UPDATE oc_events SET state = 'retracted' WHERE tenant_id = ? AND workspace_id = ? AND id = ?",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(id)
        .execute(&mut *self.tx)
        .await
        .map_err(sqlite_err)
        .map(|r| r.rows_affected())
    }

    pub(super) async fn delete_file_inner(&mut self, id: Uuid) -> StorageResult<u64> {
        let count = sqlite_db::query(
            "UPDATE oc_files SET deleted = 1 WHERE tenant_id = ? AND workspace_id = ? AND id = ?",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(id)
        .execute(&mut *self.tx)
        .await
        .map_err(sqlite_err)?
        .rows_affected();
        sqlite_db::query(
            "UPDATE oc_events SET state = 'retracted' WHERE tenant_id = ? AND workspace_id = ? AND file_id = ?",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(id)
        .execute(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        Ok(count)
    }

    pub(super) async fn valid_targets_inner(
        &mut self,
        asset: Option<Uuid>,
        source: Option<Uuid>,
    ) -> StorageResult<()> {
        if let Some(id) = asset {
            let valid: bool = sqlite_db::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM oc_assets WHERE tenant_id = ? AND workspace_id = ? AND id = ? AND NOT deleted)",
            )
            .bind(self.scope.tenant_id)
            .bind(self.scope.workspace_id)
            .bind(id)
            .fetch_one(&mut *self.tx)
            .await
            .map_err(sqlite_err)?;
            if !valid {
                return Err(StorageError::Conflict(
                    "asset is deleted or missing".to_string(),
                ));
            }
        }
        if let Some(id) = source {
            let valid: bool = sqlite_db::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM oc_events WHERE tenant_id = ? AND workspace_id = ? AND id = ? AND state = 'active')",
            )
            .bind(self.scope.tenant_id)
            .bind(self.scope.workspace_id)
            .bind(id)
            .fetch_one(&mut *self.tx)
            .await
            .map_err(sqlite_err)?;
            if !valid {
                return Err(StorageError::Conflict(
                    "source is retracted or missing".to_string(),
                ));
            }
        }
        Ok(())
    }

    pub(super) async fn event_view_inner(&mut self, id: Uuid) -> StorageResult<Value> {
        self.require_private_source(id).await?;
        self.scoped_event_view(id).await
    }

    pub(crate) async fn scoped_event_view(&mut self, id: Uuid) -> StorageResult<Value> {
        let row = sqlite_db::query(
            "SELECT id,kind,content,file_id,created_at FROM oc_events \
             WHERE tenant_id=? AND workspace_id=? AND id=? AND state='active' AND kind<>'knowledge_review_pending'",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(id)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        let Some(row) = row else {
            return Err(StorageError::NotFound);
        };
        let file: read_model::AssociationKey = row.try_get("file_id").map_err(sqlite_err)?;
        if !file.is_null() {
            let exists: bool = sqlite_db::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM oc_files WHERE tenant_id=? AND workspace_id=? AND id=? AND deleted=0)",
            )
            .bind(self.scope.tenant_id)
            .bind(self.scope.workspace_id)
            .bind(file)
            .fetch_one(&mut *self.tx)
            .await
            .map_err(sqlite_err)?;
            if !exists {
                return Err(StorageError::NotFound);
            }
        }
        // File visibility precedes all domain decoding, including malformed
        // content and UUIDs in a row that the original predicate hid.
        let event_id: Uuid = row.try_get("id").map_err(sqlite_err)?;
        let kind: String = row.try_get("kind").map_err(sqlite_err)?;
        let content: String = row.try_get("content").map_err(sqlite_err)?;
        let file_id: Option<Uuid> = row.try_get("file_id").map_err(sqlite_err)?;
        let created_at: i64 = row.try_get("created_at").map_err(sqlite_err)?;
        self.require_learning_source_visible(id).await?;
        if kind == "session_turn" {
            self.require_session_source_visible(id).await?;
        }
        let content = self.render_event_text(id, &kind, content).await?;
        Ok(
            json!({"event_id":event_id,"kind":kind,"content":content,"file_id":file_id,"created_at":created_at}),
        )
    }

    pub(super) async fn event_content_inner(
        &mut self,
        source: Uuid,
        require_active: bool,
    ) -> StorageResult<Option<String>> {
        self.require_private_source(source).await?;
        let sql = if require_active {
            "SELECT kind,content FROM oc_events WHERE tenant_id = ? AND workspace_id = ? AND id = ? AND state = 'active'"
        } else {
            "SELECT kind,content FROM oc_events WHERE tenant_id = ? AND workspace_id = ? AND id = ?"
        };
        let row: Option<(String, String)> = sqlite_db::query_as(sql)
            .bind(self.scope.tenant_id)
            .bind(self.scope.workspace_id)
            .bind(source)
            .fetch_optional(&mut *self.tx)
            .await
            .map_err(sqlite_err)?;
        match row {
            Some((kind, content)) => {
                Ok(Some(self.render_event_text(source, &kind, content).await?))
            }
            None => Ok(None),
        }
    }

    pub(super) async fn event_file_inner(&mut self, source: Uuid) -> StorageResult<Value> {
        self.require_private_source(source).await?;
        let row: Option<(String, String, Option<Uuid>)> = sqlite_db::query_as(
            "SELECT kind,content,file_id FROM oc_events WHERE id=? AND tenant_id=? AND workspace_id=?",
        )
        .bind(source)
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        let Some((kind, content, file_id)) = row else {
            return Err(StorageError::NotFound);
        };
        // Unlike event_view, historical file reads retain the event and its
        // original file_id when the file is absent/deleted; metadata is NULL.
        let file: Option<(Option<String>, Option<String>)> = if let Some(file) = file_id {
            sqlite_db::query_as(
                "SELECT hash,media_type FROM oc_files WHERE tenant_id=? AND workspace_id=? AND id=? AND NOT deleted",
            )
            .bind(self.scope.tenant_id)
            .bind(self.scope.workspace_id)
            .bind(file)
            .fetch_optional(&mut *self.tx)
            .await
            .map_err(sqlite_err)?
        } else {
            None
        };
        let (hash, media_type) = file.unwrap_or((None, None));
        let content = self.render_event_text(source, &kind, content).await?;
        Ok(json!({
            "content": content,
            "file_id": file_id,
            "hash": hash,
            "media_type": media_type,
        }))
    }

    async fn render_event_text(
        &mut self,
        source: Uuid,
        kind: &str,
        content: String,
    ) -> StorageResult<String> {
        if kind == "learning" && content.is_empty() {
            return self.learning_source_text(source).await;
        }
        Ok(content)
    }

    pub(super) async fn register_owner_inner(
        &mut self,
        source: SourceVersion,
        artifact_type: &str,
        artifact_id: Uuid,
        chunk_id: Option<Uuid>,
    ) -> StorageResult<()> {
        sqlite_db::query(
            "INSERT INTO oc_artifact_owners(tenant_id, workspace_id, source_id, version, \
             artifact_type, artifact_id, chunk_id, created_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT DO NOTHING",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(source.source_id)
        .bind(source.version)
        .bind(artifact_type)
        .bind(artifact_id)
        .bind(chunk_id)
        .bind(now_ms())
        .execute(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        Ok(())
    }
}
