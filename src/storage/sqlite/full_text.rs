//! Authority checks for the derived AnySeek full-text surface. Single-table
//! reads are associated inside one authority transaction before native ranking.
use super::read_model::{NativeHitKey, unique_ids};
use super::*;
use crate::storage::sqlite_db as db;
use crate::types::SearchHit;

mod startup;

pub(crate) struct CommittedSurfaces {
    pub(crate) scopes: Vec<Scope>,
    pub(crate) has_global_knowledge: bool,
    pub(crate) vector_profiles: Vec<(String, usize)>,
}

impl SqliteStore {
    pub(crate) async fn committed_surfaces(&self) -> StorageResult<CommittedSurfaces> {
        let mut tx = self.pool.begin().await.map_err(sqlite_err)?;
        let scopes = startup::full_text_scopes(&mut tx).await?;
        let has_global_knowledge =
            db::query_scalar("SELECT EXISTS(SELECT 1 FROM oc_global_knowledge)")
                .fetch_one(&mut *tx)
                .await
                .map_err(sqlite_err)?;
        let vector_profiles = startup::vector_profiles(&mut tx).await?;
        tx.rollback().await.map_err(sqlite_err)?;
        Ok(CommittedSurfaces {
            scopes,
            has_global_knowledge,
            vector_profiles,
        })
    }

    /// Root-active workspaces whose derived collections must already exist.
    pub async fn committed_full_text_scopes(&self) -> StorageResult<Vec<Scope>> {
        let mut tx = self.pool.begin().await.map_err(sqlite_err)?;
        let scopes = startup::full_text_scopes(&mut tx).await?;
        tx.rollback().await.map_err(sqlite_err)?;
        Ok(scopes)
    }

    /// Root-active current publication metadata, not a visibility decision.
    pub async fn has_committed_full_text(&self) -> StorageResult<bool> {
        let mut tx = self.pool.begin().await.map_err(sqlite_err)?;
        let required = startup::has_full_text(&mut tx).await?;
        tx.rollback().await.map_err(sqlite_err)?;
        Ok(required)
    }

    /// Required profile schemas in one snapshot. Withdrawn or superseded roots
    /// do not prevent startup cleanup; no support graph is loaded here.
    pub async fn committed_vector_profiles(&self) -> StorageResult<Vec<(String, usize)>> {
        let mut tx = self.pool.begin().await.map_err(sqlite_err)?;
        let profiles = startup::vector_profiles(&mut tx).await?;
        tx.rollback().await.map_err(sqlite_err)?;
        Ok(profiles)
    }
}

impl SqliteTx {
    /// Exact roots for already-eligible IDs in the same authority snapshot.
    pub async fn native_candidate_sources(
        &mut self,
        ids: &[Uuid],
    ) -> StorageResult<HashMap<Uuid, SourceVersion>> {
        let wanted = unique_ids(ids.iter().copied());
        let sources = self.supported_candidate_sources(&wanted).await?;
        if sources.len() != wanted.len() {
            return Err(StorageError::Unavailable(
                "inconsistent authoritative candidates".into(),
            ));
        }
        Ok(sources)
    }

    pub async fn full_text_generations(&mut self) -> StorageResult<Vec<i64>> {
        db::query_scalar("SELECT DISTINCT generation FROM oc_artifact_ledger WHERE tenant_id=? AND workspace_id=? AND surface='full_text' AND state='committed'")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id)
            .fetch_all(&mut *self.tx).await.map_err(sqlite_err)
    }

    pub async fn full_text_candidates(
        &mut self,
        generation: i64,
        asset_filter: Option<Uuid>,
        knowledge_base_id: Option<Uuid>,
    ) -> StorageResult<Vec<Uuid>> {
        let ids: Vec<read_model::AssociationKey> = db::query_scalar("SELECT artifact_id FROM oc_artifact_ledger WHERE tenant_id=? AND workspace_id=? AND generation=? AND surface='full_text' AND state='committed'")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(generation)
            .fetch_all(&mut *self.tx).await.map_err(sqlite_err)?;
        self.index_candidate_ids(
            &ids,
            asset_filter,
            knowledge_base_id,
            "full_text",
            generation,
        )
        .await
    }

    pub(crate) async fn full_text_hits(
        &mut self,
        keys: &[NativeHitKey],
    ) -> StorageResult<HashMap<NativeHitKey, SearchHit>> {
        self.indexed_hits(keys, "full_text").await
    }

    pub async fn full_text_hit(
        &mut self,
        id: Uuid,
        source: SourceVersion,
        generation: i64,
    ) -> StorageResult<Option<SearchHit>> {
        let key = (id, source, generation);
        Ok(self.full_text_hits(&[key]).await?.remove(&key))
    }

    #[cfg(feature = "host")]
    pub(crate) async fn context_full_text_candidates(
        &mut self,
        generation: i64,
        route: crate::context_retrieval::ContextRoute,
        identity: Option<&crate::memory_identity::MemoryIdentity>,
        knowledge_base_id: Option<Uuid>,
    ) -> StorageResult<Vec<Uuid>> {
        let route_ids = unique_ids(self.context_route_rows(route, identity).await?);
        let mut indexed = Vec::new();
        for batch_index in 0..route_ids.len().div_ceil(8) {
            let start = batch_index * 8;
            let batch = &route_ids[start..(start + 8).min(route_ids.len())];
            let mut query = db::query_scalar::<read_model::AssociationKey>(
                "SELECT artifact_id FROM oc_artifact_ledger WHERE tenant_id=? AND workspace_id=? AND generation=? AND surface='full_text' AND state='committed' AND artifact_id IN (?,?,?,?,?,?,?,?)",
            )
            .bind(self.scope.tenant_id)
            .bind(self.scope.workspace_id)
            .bind(generation);
            for slot in 0..8 {
                query = query.bind(batch.get(slot).copied());
            }
            indexed.extend(query.fetch_all(&mut *self.tx).await.map_err(sqlite_err)?);
        }
        self.index_candidate_ids(&indexed, None, knowledge_base_id, "full_text", generation)
            .await
    }
}
