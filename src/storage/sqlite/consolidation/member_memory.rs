use super::super::*;
use super::TopicSlot;
use crate::{member_memory::MemberMemory, memory_identity::MemoryIdentity};

impl SqliteTx {
    pub(crate) async fn save_member_memory(
        &mut self,
        owner: Uuid,
        identity: &MemoryIdentity,
        expected_version: i32,
        content: &str,
        terms: &str,
    ) -> StorageResult<(Uuid, i32)> {
        let key = identity
            .key(self.scope)
            .map_err(|_| StorageError::InvalidArgument("invalid memory identity"))?;
        let authored = format!("authored:{key}");
        let topic = match self.long_term_slot(&authored, owner).await? {
            Some(topic) => {
                self.member_topic(topic.id, Some(owner)).await?;
                topic
            }
            None if expected_version == 0 => {
                if identity.predicate.starts_with("preference.") {
                    self.reserve_preference(owner, &key).await?;
                }
                self.create_long_term_slot(&authored, identity, owner)
                    .await?
            }
            None => return Err(StorageError::NotFound),
        };
        let version = self
            .update_member_memory(&topic, expected_version, Some(content), Some(terms))
            .await?;
        Ok((topic.id, version))
    }

    pub(crate) async fn withdraw_member_memory(
        &mut self,
        owner: Uuid,
        id: Uuid,
        expected_version: i32,
    ) -> StorageResult<i32> {
        let (topic, _) = self.member_topic(id, Some(owner)).await?;
        self.update_member_memory(&topic, expected_version, None, None)
            .await
    }

    async fn update_member_memory(
        &mut self,
        topic: &TopicSlot,
        expected_version: i32,
        content: Option<&str>,
        terms: Option<&str>,
    ) -> StorageResult<i32> {
        if topic.current_version != expected_version {
            return Err(StorageError::Conflict(
                "long-term memory version changed".into(),
            ));
        }
        let version = self
            .append_long_term_revision(topic.id, expected_version, content)
            .await?;
        sqlite_db::query(
            "UPDATE oc_long_term_memories SET member_terms=?
             WHERE tenant_id=? AND workspace_id=? AND id=?",
        )
        .bind(terms)
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(topic.id)
        .execute(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        Ok(version)
    }

    async fn member_topic(
        &mut self,
        id: Uuid,
        owner: Option<Uuid>,
    ) -> StorageResult<(TopicSlot, Uuid)> {
        let row: Option<(String, i32, String, Uuid)> = sqlite_db::query_as(
            "SELECT identity_key,current_version,identity_json,owner_logical_key_id
             FROM oc_long_term_memories
             WHERE tenant_id=? AND workspace_id=? AND id=?
               AND member_terms IS NOT NULL AND (? IS NULL OR owner_logical_key_id=?)",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(id)
        .bind(owner)
        .bind(owner)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        let (key, current, identity, stored_owner) = row.ok_or(StorageError::NotFound)?;
        Ok((
            self.decode_long_term_slot(
                key.strip_prefix("authored:")
                    .ok_or(StorageError::NotFound)?,
                id,
                current,
                &identity,
            )?,
            stored_owner,
        ))
    }

    pub(crate) async fn member_memory(
        &mut self,
        id: Uuid,
        owner: Option<Uuid>,
        version: Option<i32>,
    ) -> StorageResult<MemberMemory> {
        let (topic, owner_logical_key_id) = self.member_topic(id, owner).await?;
        let version = version.unwrap_or(topic.current_version);
        let content: String = sqlite_db::query_scalar(
            "SELECT member_content FROM oc_long_term_memory_versions
             WHERE tenant_id=? AND workspace_id=? AND memory_id=? AND version=?
               AND member_content IS NOT NULL",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(id)
        .bind(version)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)?
        .ok_or(StorageError::NotFound)?;
        Ok(MemberMemory {
            memory_id: id,
            owner_logical_key_id,
            identity: topic.identity,
            version,
            content,
        })
    }

    pub(crate) async fn member_memory_terms(
        &mut self,
        owner: Uuid,
        limit: usize,
        identity: Option<&MemoryIdentity>,
    ) -> StorageResult<Vec<(Uuid, String)>> {
        if let Some(identity) = identity {
            let key = identity
                .key(self.scope)
                .map_err(|_| StorageError::InvalidArgument("invalid memory identity"))?;
            return sqlite_db::query_as("SELECT id,member_terms FROM oc_long_term_memories WHERE tenant_id=? AND workspace_id=? AND owner_logical_key_id=? AND identity_key=? AND member_terms IS NOT NULL")
                .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(owner).bind(format!("authored:{key}")).fetch_all(&mut *self.tx).await.map_err(sqlite_err);
        }
        sqlite_db::query_as(
            "SELECT id,member_terms FROM oc_long_term_memories
             WHERE tenant_id=? AND workspace_id=? AND owner_logical_key_id=?
               AND member_terms IS NOT NULL ORDER BY id LIMIT ?",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(owner)
        .bind(limit as i64)
        .fetch_all(&mut *self.tx)
        .await
        .map_err(sqlite_err)
    }

    pub(crate) async fn member_memory_ids(
        &mut self,
        after: Uuid,
        limit: usize,
    ) -> StorageResult<Vec<Uuid>> {
        sqlite_db::query_scalar(
            "SELECT id FROM oc_long_term_memories
             WHERE tenant_id=? AND workspace_id=? AND id>? AND member_terms IS NOT NULL
             ORDER BY id LIMIT ?",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(after)
        .bind(limit as i64)
        .fetch_all(&mut *self.tx)
        .await
        .map_err(sqlite_err)
    }
}
