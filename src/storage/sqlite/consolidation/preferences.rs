//! Private preference admission shares fact revisions and withdrawal with explicit Retain.
use super::*;
use crate::consolidation::{
    ConclusionState,
    preferences::{PreferenceClaim, PrivatePreferences},
};

impl SqliteTx {
    pub(crate) async fn private_preferences(&mut self) -> StorageResult<PrivatePreferences> {
        let owner = self.private_key_id().await?;
        let row: Option<(i32, String)> = sqlite_db::query_as(
            "SELECT version, preferences FROM oc_private_memory_preferences
             WHERE tenant_id=? AND workspace_id=? AND owner_logical_key_id=?",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(owner)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        let Some((version, preferences)) = row else {
            return Ok(PrivatePreferences::default());
        };
        Ok(PrivatePreferences {
            version,
            preferences: serde_json::from_str(&preferences)
                .map_err(|_| StorageError::Unavailable("invalid private preferences".into()))?,
        })
    }

    /// Compare-and-set is performed by the service in this IMMEDIATE transaction.
    pub(crate) async fn save_private_preferences(
        &mut self,
        policy: &PrivatePreferences,
    ) -> StorageResult<()> {
        let owner = self.private_key_id().await?;
        sqlite_db::query(
            "INSERT INTO oc_private_memory_preferences(tenant_id,workspace_id,owner_logical_key_id,version,preferences)
             VALUES(?,?,?,?,?) ON CONFLICT(tenant_id,workspace_id,owner_logical_key_id)
             DO UPDATE SET version=excluded.version,preferences=excluded.preferences"
        )
        .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(owner)
        .bind(policy.version).bind(encode(&policy.preferences)?)
        .execute(&mut *self.tx).await.map_err(sqlite_err)?;
        self.audit(
            "memory.private_preferences_changed",
            owner,
            json!({"version":policy.version,"count":policy.preferences.len()}),
        )
        .await
    }

    /// A user-authored slot (even withdrawn) or a registered semantic asset
    /// reserves this identity. Do not treat absence of a live value as consent.
    pub(super) async fn unreserved_preference(
        &mut self,
        identity: &MemoryIdentity,
    ) -> StorageResult<Option<(Uuid, String)>> {
        let owner = self.private_key_id().await?;
        let key = identity
            .key(self.scope)
            .map_err(|_| StorageError::InvalidArgument("invalid preference identity"))?;
        if self
            .long_term_slot(&format!("authored:{key}"), owner)
            .await?
            .is_some()
        {
            return Ok(None);
        }
        let reserved: bool = sqlite_db::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM oc_assets WHERE tenant_id=? AND workspace_id=?
             AND kind='memory' AND created_by=? AND identity_key=?)",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(owner)
        .bind(&key)
        .fetch_one(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        Ok((!reserved).then_some((owner, key)))
    }

    pub(crate) async fn preference_version(
        &mut self,
        identity: &MemoryIdentity,
    ) -> StorageResult<Option<i32>> {
        let Some((owner, key)) = self.unreserved_preference(identity).await? else {
            return Ok(None);
        };
        let Some(topic) = self.long_term_slot(&key, owner).await? else {
            return Ok(Some(0));
        };
        // Only a tip introduced by automation can be extended. A withdrawal
        // revision has no introduced fact; never repopulate it from the archive.
        let automatic: bool = sqlite_db::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM oc_long_term_memory_facts
             WHERE tenant_id=? AND workspace_id=? AND memory_id=? AND introduced_version=? AND archive IS NOT NULL)"
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(topic.id)
        .bind(topic.current_version)
        .fetch_one(&mut *self.tx).await.map_err(sqlite_err)?;
        Ok(automatic.then_some(topic.current_version))
    }

    /// Called inside the worker's guarded IMMEDIATE transaction. Corrections
    /// close the old evidence interval; a different assertion stays a conflict.
    pub(crate) async fn consolidate_preference(
        &mut self,
        claim: &PreferenceClaim,
        expected: i32,
        archive: &ArchiveCitation,
    ) -> StorageResult<Option<(Uuid, MemoryRevision)>> {
        let identity = &claim.fact.identity;
        if self.preference_version(identity).await? != Some(expected) {
            return Ok(None);
        }
        if expected == 0 {
            if claim.previous.is_some() {
                return Ok(None);
            }
        } else {
            let Some(current) = self.long_term_memory(identity, None, now_ms()).await? else {
                return Ok(None);
            };
            if current.evidence.iter().any(|e| {
                e.archive
                    .as_ref()
                    .is_none_or(|a| a.sequence >= archive.sequence)
            }) {
                return Ok(None);
            }
            if let Some(previous) = &claim.previous
                && !matches!(current.state, ConclusionState::Current {value} if &value == previous)
            {
                return Ok(None);
            }
        }
        let source = self
            .create_event(RETAIN_SOURCE_KIND, &claim.fact.statement.quote, None)
            .await?;
        let revision = self
            .consolidate_memory_facts(source, std::slice::from_ref(&claim.fact), Some(archive))
            .await?
            .pop()
            .ok_or(StorageError::NotFound)?;
        if claim.previous.is_some() {
            sqlite_db::query(
                "UPDATE oc_long_term_memory_facts SET withdrawn_version=?
                 WHERE tenant_id=? AND workspace_id=? AND memory_id=? AND introduced_version<=?
                 AND withdrawn_version IS NULL AND archive IS NOT NULL",
            )
            .bind(revision.version)
            .bind(self.scope.tenant_id)
            .bind(self.scope.workspace_id)
            .bind(revision.memory_id)
            .bind(expected)
            .execute(&mut *self.tx)
            .await
            .map_err(sqlite_err)?;
        }
        Ok(Some((source, revision)))
    }
}
