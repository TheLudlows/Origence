//! Session and evidence authority, including exact archival provenance.
use super::read_model::{self, AssociationKey};
use super::*;
#[cfg(feature = "host")]
use crate::session::FactLocator;
#[cfg(test)]
use crate::session::SessionTurnInput;
use crate::session::{ArchivedAsset, AssetReference, EvidenceKind, FeedbackInput, FeedbackTarget};
use crate::session::{
    ArchivedEvidence, ArchivedPrivate, PrivateLocator, PrivateReference, UsedEvidence,
};
use std::collections::HashSet;

pub(super) const SCHEMA: &str = include_str!("../session-schema.sql");

fn decode<T: serde::de::DeserializeOwned>(s: &str) -> StorageResult<T> {
    serde_json::from_str(s).map_err(|_| StorageError::Unavailable("invalid session record".into()))
}
fn encode<T: serde::Serialize>(value: &T) -> StorageResult<String> {
    serde_json::to_string(value)
        .map_err(|_| StorageError::Unavailable("invalid session record".into()))
}

// Complete fixed templates share the native eight-request binder. Each reads
// one scoped relation; the largest statement has 50 bind parameters.
const ARCHIVE_ASSETS: &str = "SELECT id,(id=?) AS m0,(id=?) AS m1,(id=?) AS m2,(id=?) AS m3,(id=?) AS m4,(id=?) AS m5,(id=?) AS m6,(id=?) AS m7 FROM oc_assets WHERE tenant_id=? AND workspace_id=? AND (NOT deleted) AND ((id=?) OR (id=?) OR (id=?) OR (id=?) OR (id=?) OR (id=?) OR (id=?) OR (id=?))";

const ARCHIVE_VERSIONS: &str = "SELECT source_event_id,(asset_id=? AND version=?) AS m0,(asset_id=? AND version=?) AS m1,(asset_id=? AND version=?) AS m2,(asset_id=? AND version=?) AS m3,(asset_id=? AND version=?) AS m4,(asset_id=? AND version=?) AS m5,(asset_id=? AND version=?) AS m6,(asset_id=? AND version=?) AS m7 FROM oc_versions WHERE tenant_id=? AND workspace_id=? AND (1) AND ((asset_id=? AND version=?) OR (asset_id=? AND version=?) OR (asset_id=? AND version=?) OR (asset_id=? AND version=?) OR (asset_id=? AND version=?) OR (asset_id=? AND version=?) OR (asset_id=? AND version=?) OR (asset_id=? AND version=?))";

const ARCHIVE_ROOTS: &str = "SELECT id,(id=?) AS m0,(id=?) AS m1,(id=?) AS m2,(id=?) AS m3,(id=?) AS m4,(id=?) AS m5,(id=?) AS m6,(id=?) AS m7 FROM oc_events WHERE tenant_id=? AND workspace_id=? AND (state='active') AND ((id=?) OR (id=?) OR (id=?) OR (id=?) OR (id=?) OR (id=?) OR (id=?) OR (id=?))";

const ARCHIVE_CHUNKS: &str = "SELECT locator,(id=? AND asset_id=? AND version=?) AS m0,(id=? AND asset_id=? AND version=?) AS m1,(id=? AND asset_id=? AND version=?) AS m2,(id=? AND asset_id=? AND version=?) AS m3,(id=? AND asset_id=? AND version=?) AS m4,(id=? AND asset_id=? AND version=?) AS m5,(id=? AND asset_id=? AND version=?) AS m6,(id=? AND asset_id=? AND version=?) AS m7 FROM oc_chunks WHERE tenant_id=? AND workspace_id=? AND (1) AND ((id=? AND asset_id=? AND version=?) OR (id=? AND asset_id=? AND version=?) OR (id=? AND asset_id=? AND version=?) OR (id=? AND asset_id=? AND version=?) OR (id=? AND asset_id=? AND version=?) OR (id=? AND asset_id=? AND version=?) OR (id=? AND asset_id=? AND version=?) OR (id=? AND asset_id=? AND version=?))";

const ARCHIVE_CHUNK_OWNERS: &str = "SELECT artifact_id,(source_id=? AND version=? AND artifact_id=?) AS m0,(source_id=? AND version=? AND artifact_id=?) AS m1,(source_id=? AND version=? AND artifact_id=?) AS m2,(source_id=? AND version=? AND artifact_id=?) AS m3,(source_id=? AND version=? AND artifact_id=?) AS m4,(source_id=? AND version=? AND artifact_id=?) AS m5,(source_id=? AND version=? AND artifact_id=?) AS m6,(source_id=? AND version=? AND artifact_id=?) AS m7 FROM oc_artifact_owners WHERE tenant_id=? AND workspace_id=? AND (artifact_type='chunk' AND artifact_id=chunk_id) AND ((source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?))";

const ARCHIVE_ENTITY_OWNERS: &str = "SELECT artifact_id,(source_id=? AND version=? AND artifact_id=?) AS m0,(source_id=? AND version=? AND artifact_id=?) AS m1,(source_id=? AND version=? AND artifact_id=?) AS m2,(source_id=? AND version=? AND artifact_id=?) AS m3,(source_id=? AND version=? AND artifact_id=?) AS m4,(source_id=? AND version=? AND artifact_id=?) AS m5,(source_id=? AND version=? AND artifact_id=?) AS m6,(source_id=? AND version=? AND artifact_id=?) AS m7 FROM oc_artifact_owners WHERE tenant_id=? AND workspace_id=? AND (artifact_type='entity') AND ((source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?))";

const ARCHIVE_RELATION_OWNERS: &str = "SELECT artifact_id,(source_id=? AND version=? AND artifact_id=?) AS m0,(source_id=? AND version=? AND artifact_id=?) AS m1,(source_id=? AND version=? AND artifact_id=?) AS m2,(source_id=? AND version=? AND artifact_id=?) AS m3,(source_id=? AND version=? AND artifact_id=?) AS m4,(source_id=? AND version=? AND artifact_id=?) AS m5,(source_id=? AND version=? AND artifact_id=?) AS m6,(source_id=? AND version=? AND artifact_id=?) AS m7 FROM oc_artifact_owners WHERE tenant_id=? AND workspace_id=? AND (artifact_type='relation') AND ((source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?))";

const ARCHIVE_ENTITY_LEDGER: &str = "SELECT artifact_id,(source_id=? AND version=? AND artifact_id=?) AS m0,(source_id=? AND version=? AND artifact_id=?) AS m1,(source_id=? AND version=? AND artifact_id=?) AS m2,(source_id=? AND version=? AND artifact_id=?) AS m3,(source_id=? AND version=? AND artifact_id=?) AS m4,(source_id=? AND version=? AND artifact_id=?) AS m5,(source_id=? AND version=? AND artifact_id=?) AS m6,(source_id=? AND version=? AND artifact_id=?) AS m7 FROM oc_artifact_ledger WHERE tenant_id=? AND workspace_id=? AND (artifact_type='entity' AND surface='graph' AND state='committed') AND ((source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?))";

const ARCHIVE_RELATION_LEDGER: &str = "SELECT artifact_id,(source_id=? AND version=? AND artifact_id=?) AS m0,(source_id=? AND version=? AND artifact_id=?) AS m1,(source_id=? AND version=? AND artifact_id=?) AS m2,(source_id=? AND version=? AND artifact_id=?) AS m3,(source_id=? AND version=? AND artifact_id=?) AS m4,(source_id=? AND version=? AND artifact_id=?) AS m5,(source_id=? AND version=? AND artifact_id=?) AS m6,(source_id=? AND version=? AND artifact_id=?) AS m7 FROM oc_artifact_ledger WHERE tenant_id=? AND workspace_id=? AND (artifact_type='relation' AND surface='graph' AND state='committed') AND ((source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?) OR (source_id=? AND version=? AND artifact_id=?))";

fn association_key(value: impl sqlite_db::Encode) -> StorageResult<AssociationKey> {
    let value = sqlite_db::Encode::encode(value).map_err(sqlite_err)?;
    sqlite_db::Decode::decode(&value).map_err(sqlite_err)
}

#[derive(Default)]
struct ArchiveRow {
    root: Option<sqlite_db::Row>,
    chunk: Option<sqlite_db::Row>,
    chunk_owned: bool,
    graph_owned: bool,
}

/// One read-call snapshot; never retained across a write or another transaction.
struct ArchiveReadBatch {
    references: Vec<AssetReference>,
    rows: Vec<ArchiveRow>,
    roots_loaded: bool,
    chunks_loaded: bool,
    owners_loaded: bool,
    graph_loaded: bool,
    contents_loaded: bool,
    contents: HashMap<Uuid, sqlite_db::Row>,
    support: HashMap<(Uuid, i32), bool>,
}

impl SqliteTx {
    fn archive_metadata(references: &[AssetReference]) -> ArchiveReadBatch {
        ArchiveReadBatch {
            references: references.to_vec(),
            rows: references.iter().map(|_| ArchiveRow::default()).collect(),
            roots_loaded: false,
            chunks_loaded: false,
            owners_loaded: false,
            graph_loaded: false,
            contents_loaded: false,
            contents: HashMap::new(),
            support: HashMap::new(),
        }
    }

    async fn archive_roots(&mut self, batch: &mut ArchiveReadBatch) -> StorageResult<()> {
        if batch.roots_loaded || batch.references.is_empty() {
            return Ok(());
        }
        let keys = batch
            .references
            .iter()
            .map(|reference| Ok(vec![association_key(reference.asset_id)?]))
            .collect::<StorageResult<Vec<_>>>()?;
        let assets: HashSet<_> =
            read_model::associate_query(&mut self.tx, self.scope, ARCHIVE_ASSETS, 1, &keys)
                .await?
                .into_iter()
                .map(|(index, _)| index)
                .collect();
        let keys = batch
            .references
            .iter()
            .map(|reference| {
                Ok(vec![
                    association_key(reference.asset_id)?,
                    association_key(reference.asset_version)?,
                ])
            })
            .collect::<StorageResult<Vec<_>>>()?;
        let versions: Vec<_> =
            read_model::associate_query(&mut self.tx, self.scope, ARCHIVE_VERSIONS, 2, &keys)
                .await?
                .into_iter()
                .filter(|(index, _)| assets.contains(index))
                .collect();
        let keys = versions
            .iter()
            .map(|(_, row)| Ok(vec![row.try_get("source_event_id").map_err(sqlite_err)?]))
            .collect::<StorageResult<Vec<_>>>()?;
        // No current-version or source-kind predicate belongs to this layer.
        let active: HashSet<_> =
            read_model::associate_query(&mut self.tx, self.scope, ARCHIVE_ROOTS, 1, &keys)
                .await?
                .into_iter()
                .map(|(index, _)| index)
                .collect();
        for (index, (request, row)) in versions.into_iter().enumerate() {
            if active.contains(&index) && batch.rows[request].root.is_none() {
                batch.rows[request].root = Some(row);
            }
        }
        batch.roots_loaded = true;
        Ok(())
    }

    async fn archive_chunks(&mut self, batch: &mut ArchiveReadBatch) -> StorageResult<()> {
        if batch.chunks_loaded {
            return Ok(());
        }
        let selected: Vec<_> = batch
            .rows
            .iter()
            .enumerate()
            .filter_map(|(index, row)| row.root.is_some().then_some(index))
            .collect();
        if !selected.is_empty() {
            let keys = selected
                .iter()
                .map(|index| {
                    let reference = &batch.references[*index];
                    Ok(vec![
                        association_key(reference.chunk_id)?,
                        association_key(reference.asset_id)?,
                        association_key(reference.asset_version)?,
                    ])
                })
                .collect::<StorageResult<Vec<_>>>()?;
            for (index, row) in
                read_model::associate_query(&mut self.tx, self.scope, ARCHIVE_CHUNKS, 3, &keys)
                    .await?
            {
                batch.rows[selected[index]].chunk.get_or_insert(row);
            }
        }
        batch.chunks_loaded = true;
        Ok(())
    }

    async fn archive_owners(&mut self, batch: &mut ArchiveReadBatch) -> StorageResult<()> {
        if batch.owners_loaded {
            return Ok(());
        }
        let selected: Vec<_> = batch
            .rows
            .iter()
            .enumerate()
            .filter_map(|(index, row)| (row.root.is_some() && row.chunk.is_some()).then_some(index))
            .collect();
        if !selected.is_empty() {
            let keys = selected
                .iter()
                .map(|index| {
                    let reference = &batch.references[*index];
                    let root = batch.rows[*index]
                        .root
                        .as_ref()
                        .ok_or(StorageError::NotFound)?;
                    Ok(vec![
                        root.try_get("source_event_id").map_err(sqlite_err)?,
                        association_key(reference.asset_version)?,
                        association_key(reference.chunk_id)?,
                    ])
                })
                .collect::<StorageResult<Vec<_>>>()?;
            // artifact_id is already equal to the requested chunk UUID, so the
            // native artifact_id=chunk_id gate retains both original owner keys.
            for (index, _) in read_model::associate_query(
                &mut self.tx,
                self.scope,
                ARCHIVE_CHUNK_OWNERS,
                3,
                &keys,
            )
            .await?
            {
                batch.rows[selected[index]].chunk_owned = true;
            }
        }
        batch.owners_loaded = true;
        Ok(())
    }

    async fn archive_graph(&mut self, batch: &mut ArchiveReadBatch) -> StorageResult<()> {
        if batch.graph_loaded {
            return Ok(());
        }
        for (kind, owner_sql, ledger_sql) in [
            (
                EvidenceKind::Entity,
                ARCHIVE_ENTITY_OWNERS,
                ARCHIVE_ENTITY_LEDGER,
            ),
            (
                EvidenceKind::Relation,
                ARCHIVE_RELATION_OWNERS,
                ARCHIVE_RELATION_LEDGER,
            ),
        ] {
            let selected: Vec<_> = batch
                .references
                .iter()
                .enumerate()
                .filter_map(|(index, reference)| {
                    (reference.kind == kind && batch.rows[index].chunk_owned).then_some(index)
                })
                .collect();
            if selected.is_empty() {
                continue;
            }
            let keys = selected
                .iter()
                .map(|index| {
                    let reference = &batch.references[*index];
                    let root = batch.rows[*index]
                        .root
                        .as_ref()
                        .ok_or(StorageError::NotFound)?;
                    Ok(vec![
                        root.try_get("source_event_id").map_err(sqlite_err)?,
                        association_key(reference.asset_version)?,
                        association_key(reference.id)?,
                    ])
                })
                .collect::<StorageResult<Vec<_>>>()?;
            let owned: HashSet<_> =
                read_model::associate_query(&mut self.tx, self.scope, owner_sql, 3, &keys)
                    .await?
                    .into_iter()
                    .map(|(index, _)| index)
                    .collect();
            // The old graph predicate constrained neither generation nor the
            // graph owner's chunk_id; intersect its complete native key only.
            for (index, _) in
                read_model::associate_query(&mut self.tx, self.scope, ledger_sql, 3, &keys).await?
            {
                batch.rows[selected[index]].graph_owned = owned.contains(&index);
            }
        }
        batch.graph_loaded = true;
        Ok(())
    }

    async fn archive_contents(&mut self, batch: &mut ArchiveReadBatch) -> StorageResult<()> {
        if batch.contents_loaded {
            return Ok(());
        }
        let mut sources = Vec::new();
        for row in &batch.rows {
            if let Some(root) = &row.root
                && let Ok(source) = root.try_get::<Uuid>("source_event_id")
            {
                sources.push(source);
            }
            // These are prefetch hints, never visibility decisions. Strict
            // locator/provenance decoding still occurs at the original boundary.
            if let Some(chunk) = &row.chunk
                && let Ok(text) = chunk.try_get::<String>("locator")
                && let Ok(locator) = decode::<Value>(&text)
                && locator["parser"] == crate::memory_semantics::PARSER
                && let Ok(source) =
                    serde_json::from_value::<Uuid>(locator["source_event_id"].clone())
            {
                sources.push(source);
            }
        }
        if !sources.is_empty() {
            for row in read_model::rows_by_ids(
                &mut self.tx,
                self.scope,
                "oc_events",
                "id,content,state='active' AS active",
                "id",
                &sources,
            )
            .await?
            {
                if row.try_get::<Option<bool>>("active").map_err(sqlite_err)? == Some(true) {
                    batch
                        .contents
                        .insert(row.try_get("id").map_err(sqlite_err)?, row);
                }
            }
        }
        batch.contents_loaded = true;
        Ok(())
    }

    async fn archive_from_batch(
        &mut self,
        batch: &mut ArchiveReadBatch,
        index: usize,
        reference: &AssetReference,
        evidence_ref_id: Uuid,
    ) -> StorageResult<ArchivedAsset> {
        reference
            .validate()
            .map_err(StorageError::InvalidArgument)?;
        self.archive_roots(batch).await?;
        let root: Uuid = batch.rows[index]
            .root
            .as_ref()
            .ok_or(StorageError::NotFound)?
            .try_get("source_event_id")
            .map_err(sqlite_err)?;
        let version = (reference.asset_id, reference.asset_version);
        let supported = if let Some(supported) = batch.support.get(&version) {
            *supported
        } else {
            let supported = self
                .semantic_version_visible_local(version.0, version.1)
                .await?;
            batch.support.insert(version, supported);
            supported
        };
        if !supported {
            return Err(StorageError::NotFound);
        }
        self.archive_chunks(batch).await?;
        let locator: String = batch.rows[index]
            .chunk
            .as_ref()
            .ok_or(StorageError::NotFound)?
            .try_get("locator")
            .map_err(sqlite_err)?;
        let locator: Value = decode(&locator)?;
        self.archive_owners(batch).await?;
        if !batch.rows[index].chunk_owned {
            return Err(StorageError::NotFound);
        }
        if reference.kind != EvidenceKind::Chunk {
            self.archive_graph(batch).await?;
            if !batch.rows[index].graph_owned {
                return Err(StorageError::NotFound);
            }
        }
        let (source_event_id, source_version) =
            if locator["parser"] == crate::memory_semantics::PARSER {
                let source: Uuid = serde_json::from_value(locator["source_event_id"].clone())
                    .map_err(|_| StorageError::Unavailable("invalid semantic provenance".into()))?;
                let version: i32 = serde_json::from_value(locator["source_version"].clone())
                    .map_err(|_| StorageError::Unavailable("invalid semantic provenance".into()))?;
                if version <= 0 {
                    return Err(StorageError::Unavailable(
                        "invalid semantic provenance".into(),
                    ));
                }
                (source, version)
            } else {
                (root, reference.asset_version)
            };
        self.archive_contents(batch).await?;
        for source in [source_event_id, root] {
            // event_content(..., true) decoded String even though only its
            // existence was used. Keep that error, in member-then-root order.
            batch
                .contents
                .get(&source)
                .ok_or(StorageError::NotFound)?
                .try_get::<String>("content")
                .map_err(sqlite_err)?;
        }
        Ok(ArchivedAsset {
            evidence_ref_id,
            reference: reference.clone(),
            source_event_id,
            source_version,
            version_source_event_id: root,
            locator,
        })
    }

    #[cfg(test)]
    pub(super) async fn archive_evidence_local(
        &mut self,
        reference: &AssetReference,
        evidence_ref_id: Uuid,
    ) -> StorageResult<ArchivedAsset> {
        reference
            .validate()
            .map_err(StorageError::InvalidArgument)?;
        let mut batch = Self::archive_metadata(std::slice::from_ref(reference));
        self.archive_from_batch(&mut batch, 0, reference, evidence_ref_id)
            .await
    }

    pub(super) async fn turn_evidence(
        &mut self,
        session: Uuid,
        turn: Uuid,
    ) -> StorageResult<Vec<ArchivedEvidence>> {
        let rows: Vec<String> = sqlite_db::query_scalar("SELECT evidence FROM oc_session_turn_evidence WHERE tenant_id=? AND workspace_id=? AND session_id=? AND turn_id=? ORDER BY ordinal LIMIT 65")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(session).bind(turn)
            .fetch_all(&mut *self.tx).await.map_err(sqlite_err)?;
        if rows.len() > crate::session::MAX_USED_EVIDENCE {
            return Err(StorageError::NotFound);
        }
        rows.iter().map(|s| decode(s)).collect()
    }

    /// Validate exact immutable provenance without following Learning edges.
    /// Used by the Learning guard and by callers validating a trusted citation.
    pub(super) async fn require_turn_visible_local(
        &mut self,
        session: Uuid,
        turn: Uuid,
    ) -> StorageResult<(Uuid, Vec<ArchivedEvidence>)> {
        self.archive_body_metadata(session, turn).await?;
        let source: AssociationKey = sqlite_db::query_scalar("SELECT source_event_id FROM oc_session_turns WHERE tenant_id=? AND workspace_id=? AND session_id=? AND turn_id=?")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(session).bind(turn)
            .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?
            .ok_or(StorageError::NotFound)?;
        let source: Uuid = sqlite_db::query_scalar("SELECT id FROM oc_events WHERE tenant_id=? AND workspace_id=? AND id=? AND state='active' AND kind='session_turn' AND file_id IS NULL")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(source)
            .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?
            .ok_or(StorageError::NotFound)?;
        let archived = self.turn_evidence(session, turn).await?;
        self.check_archive_locators(&archived, Some(session))
            .await?;
        Ok((source, archived))
    }

    pub async fn require_turn_visible(&mut self, session: Uuid, turn: Uuid) -> StorageResult<Uuid> {
        Ok(self.visible_turn_support(session, turn).await?.0)
    }

    pub(super) async fn visible_turn_support(
        &mut self,
        session: Uuid,
        turn: Uuid,
    ) -> StorageResult<(Uuid, Vec<ArchivedEvidence>)> {
        self.require_private_session(session).await?;
        self.check_permission(Permission::Write).await?;
        self.validate_turn_support(session, turn).await
    }

    /// Recheck source and dependency proofs for an already scoped turn citation.
    pub(super) async fn validate_turn_support(
        &mut self,
        session: Uuid,
        turn: Uuid,
    ) -> StorageResult<(Uuid, Vec<ArchivedEvidence>)> {
        let (source, evidence) = self.require_turn_visible_local(session, turn).await?;
        self.require_archived_evidence_set_visible(&evidence)
            .await?;
        Ok((source, evidence))
    }

    /// Also gate the existing raw-source endpoint, so it cannot bypass withdrawal.
    pub(super) async fn require_session_source_visible(
        &mut self,
        source: Uuid,
    ) -> StorageResult<()> {
        let turn: Option<(Uuid, Uuid)> = sqlite_db::query_as("SELECT session_id,turn_id FROM oc_session_turns WHERE tenant_id=? AND workspace_id=? AND source_event_id=?")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(source)
            .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
        let (session, turn) = turn.ok_or(StorageError::NotFound)?;
        self.require_turn_visible(session, turn).await?;
        Ok(())
    }

    async fn private_locator(
        &mut self,
        reference: PrivateReference,
        owner: Uuid,
    ) -> StorageResult<PrivateLocator> {
        match reference {
            #[cfg(feature = "host")]
            PrivateReference::AuthoredMemory { memory_id, version } => {
                let memory = self
                    .member_memory(memory_id, Some(owner), Some(version))
                    .await?;
                Ok(PrivateLocator::AuthoredMemory {
                    byte_start: 0,
                    byte_end: memory.content.len(),
                    content_sha256: hash(memory.content),
                })
            }
            #[cfg(feature = "host")]
            PrivateReference::LongTermMemory {
                memory_id,
                version,
                as_of_ms,
            } => {
                let view = self
                    .long_term_memory_for_owner(owner, memory_id, Some(version), as_of_ms)
                    .await?
                    .ok_or(StorageError::NotFound)?;
                let mut citations = Vec::with_capacity(view.evidence.len());
                for fact in view.evidence {
                    let source = self
                        .event_content_inner(fact.source_event_id, true)
                        .await?
                        .ok_or(StorageError::NotFound)?;
                    let statement = fact.statement;
                    if source.get(statement.byte_start..statement.byte_end)
                        != Some(statement.quote.as_str())
                    {
                        return Err(StorageError::NotFound);
                    }
                    citations.push(FactLocator {
                        source_event_id: fact.source_event_id,
                        effective_at_ms: fact.effective_at_ms,
                        byte_start: statement.byte_start,
                        byte_end: statement.byte_end,
                        quote_sha256: hash(statement.quote),
                    });
                }
                Ok(PrivateLocator::LongTermMemory { citations })
            }
            #[cfg(not(feature = "host"))]
            PrivateReference::AuthoredMemory { .. } | PrivateReference::LongTermMemory { .. } => {
                Err(StorageError::NotFound)
            }
            PrivateReference::SessionTurn {
                session_id,
                turn_id,
            } => {
                if self.private_session_for(owner).await? != Some(session_id) {
                    return Err(StorageError::NotFound);
                }
                let (source_event_id, request_hash) = self
                    .native_archive_live_proof_digest(session_id, turn_id)
                    .await?
                    .ok_or(StorageError::NotFound)?;
                Ok(PrivateLocator::SessionTurn {
                    source_event_id,
                    request_hash,
                })
            }
        }
    }

    // Resolve in caller order. Only assets enter the existing batched ownership
    // queries. No private identifier can be interpreted as a chunk or graph ID.
    async fn resolve_references(
        &mut self,
        references: &[(UsedEvidence, Uuid)],
        stored_session: Option<Uuid>,
    ) -> StorageResult<Vec<ArchivedEvidence>> {
        let assets: Vec<_> = references
            .iter()
            .filter_map(|(item, _)| match item {
                UsedEvidence::Asset(asset) => Some(asset.clone()),
                UsedEvidence::Private(_) => None,
            })
            .collect();
        let mut batch = Self::archive_metadata(&assets);
        let mut index = 0;
        let mut private_owner = None;
        let mut evidence = Vec::with_capacity(references.len());
        for (reference, id) in references {
            evidence.push(match reference {
                UsedEvidence::Asset(asset) => {
                    let proof = self
                        .archive_from_batch(&mut batch, index, asset, *id)
                        .await?;
                    index += 1;
                    ArchivedEvidence::Asset(proof)
                }
                UsedEvidence::Private(private) => {
                    reference
                        .validate()
                        .map_err(StorageError::InvalidArgument)?;
                    // For new and pending writes only the caller's logical key
                    // is authoritative. Internal dependency checks (including
                    // cleanup without a caller) follow the stored turn's owner.
                    let owner = match private_owner {
                        Some(owner) => owner,
                        None => {
                            let owner = match stored_session {
                                #[cfg(feature = "host")]
                                Some(session) => {
                                    self.inspection_archive_domain(session).await?.owner
                                }
                                _ => self.private_key_id().await?,
                            };
                            private_owner = Some(owner);
                            owner
                        }
                    };
                    ArchivedEvidence::Private(ArchivedPrivate {
                        evidence_ref_id: *id,
                        reference: *private,
                        locator: self.private_locator(*private, owner).await?,
                    })
                }
            });
        }
        Ok(evidence)
    }

    async fn check_archive_locators(
        &mut self,
        evidence: &[ArchivedEvidence],
        stored_session: Option<Uuid>,
    ) -> StorageResult<()> {
        let references: Vec<_> = evidence
            .iter()
            .map(|e| (e.reference(), e.evidence_ref_id()))
            .collect();
        if self.resolve_references(&references, stored_session).await? != evidence {
            return Err(StorageError::NotFound);
        }
        Ok(())
    }

    #[cfg(any(feature = "host", test))]
    async fn authorize_archive_evidence(
        &mut self,
        evidence: &[ArchivedEvidence],
    ) -> StorageResult<()> {
        let assets: Vec<_> = evidence
            .iter()
            .filter_map(|e| match e {
                ArchivedEvidence::Asset(asset) => Some(asset.reference.asset_id),
                ArchivedEvidence::Private(_) => None,
            })
            .collect();
        if !assets.is_empty() {
            let readable = self.readable_assets(&assets).await?;
            if assets.iter().any(|id| !readable.contains(id)) {
                return Err(StorageError::NotFound);
            }
        }
        self.require_archived_evidence_set_visible(evidence).await
    }

    #[cfg(any(feature = "host", test))]
    pub(crate) async fn prepare_native_archive_evidence(
        &mut self,
        references: &[UsedEvidence],
    ) -> StorageResult<Vec<ArchivedEvidence>> {
        let references: Vec<_> = references
            .iter()
            .cloned()
            .map(|r| (r, Uuid::new_v4()))
            .collect();
        let evidence = self.resolve_references(&references, None).await?;
        self.authorize_archive_evidence(&evidence).await?;
        Ok(evidence)
    }

    /// Reauthorize pending native writes in the fresh proof transaction.
    /// Committed history retains its original immutable locators.
    #[cfg(feature = "host")]
    pub(crate) async fn recheck_pending_evidence(
        &mut self,
        evidence: &[ArchivedEvidence],
    ) -> StorageResult<()> {
        self.check_archive_locators(evidence, None).await?;
        self.authorize_archive_evidence(evidence).await
    }

    #[cfg(test)]
    pub(super) async fn register_turn(
        &mut self,
        session: Uuid,
        input: &SessionTurnInput,
        request_hash: &str,
    ) -> StorageResult<(Uuid, bool)> {
        self.check_permission(Permission::Write).await?;
        self.require_private_session(session).await?;
        input.validate().map_err(StorageError::InvalidArgument)?;
        let existing: Option<(Uuid, String)> = sqlite_db::query_as("SELECT source_event_id,request_hash FROM oc_session_turns WHERE tenant_id=? AND workspace_id=? AND session_id=? AND turn_id=?")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(session).bind(input.turn_id)
            .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
        if let Some((source, hash)) = existing {
            if hash != request_hash {
                return Err(StorageError::Conflict("turn is immutable".into()));
            }
            return Ok((source, false));
        }
        let evidence = self
            .prepare_native_archive_evidence(&input.used_evidence)
            .await?;
        let source = self.create_event("session_turn", "", None).await?;
        sqlite_db::query("INSERT INTO oc_session_turns(tenant_id,workspace_id,session_id,turn_id,source_event_id,request_hash,created_by,created_at) VALUES(?,?,?,?,?,?,?,?)")
                .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(session).bind(input.turn_id)
                .bind(source).bind(request_hash).bind(self.principal_id).bind(now_ms()).execute(&mut *self.tx).await.map_err(sqlite_err)?;
        for (ordinal, item) in evidence.iter().enumerate() {
            sqlite_db::query("INSERT INTO oc_session_turn_evidence(tenant_id,workspace_id,session_id,turn_id,evidence_ref_id,ordinal,evidence) VALUES(?,?,?,?,?,?,?)")
                    .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(session).bind(input.turn_id)
                    .bind(item.evidence_ref_id()).bind(ordinal as i32).bind(encode(item)?).execute(&mut *self.tx).await.map_err(sqlite_err)?;
        }
        let body_bytes = encode(&input.question)?.len() + encode(&input.answer)?.len() - 4;
        sqlite_db::query("INSERT INTO oc_native_archive_proofs(tenant_id,workspace_id,session_id,turn_id,evidence_reported,body_bytes) VALUES(?,?,?,?,?,?)")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(session).bind(input.turn_id)
            .bind(input.evidence_use.is_reported()).bind(body_bytes as i64)
            .execute(&mut *self.tx).await.map_err(sqlite_err)?;
        Ok((source, true))
    }

    pub(crate) async fn feedback_rows(
        &mut self,
        session: Uuid,
        turn: Uuid,
    ) -> StorageResult<Vec<Value>> {
        let rows: Vec<(Uuid, String, i64, i64)> = sqlite_db::query_as("SELECT principal_id,feedback,created_at,feedback_sequence FROM oc_feedback WHERE tenant_id=? AND workspace_id=? AND session_id=? AND turn_id=? ORDER BY feedback_sequence")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(session).bind(turn)
            .fetch_all(&mut *self.tx).await.map_err(sqlite_err)?;
        rows.into_iter()
            .map(|(principal, body, created_at, sequence)| {
                let mut value: Value = decode(&body)?;
                value["created_by"] = json!(principal);
                value["created_at"] = json!(created_at);
                value["principal_id"] = json!(principal);
                value["feedback_sequence"] = json!(sequence);
                Ok(value)
            })
            .collect()
    }

    pub async fn session_feedback(&mut self, session: Uuid, turn: Uuid) -> StorageResult<Value> {
        self.require_turn_visible(session, turn).await?;
        self.session_feedback_view(session, turn).await
    }

    pub(crate) async fn session_feedback_view(
        &mut self,
        session: Uuid,
        turn: Uuid,
    ) -> StorageResult<Value> {
        Ok(
            json!({"session_id":session,"turn_id":turn,"feedback":self.feedback_rows(session, turn).await?}),
        )
    }

    pub async fn record_feedback(
        &mut self,
        session: Uuid,
        turn: Uuid,
        input: &FeedbackInput,
        request_hash: &str,
    ) -> StorageResult<Value> {
        input.validate().map_err(StorageError::InvalidArgument)?;
        if session.is_nil() || turn.is_nil() {
            return Err(StorageError::InvalidArgument(
                "session and turn identifiers must be non-nil",
            ));
        }
        self.require_turn_visible(session, turn).await?;
        let member = self.private_key_id().await?;
        if let FeedbackTarget::Evidence { evidence_ref_id } = &input.target {
            let found: bool = sqlite_db::query_scalar("SELECT EXISTS(SELECT 1 FROM oc_session_turn_evidence WHERE tenant_id=? AND workspace_id=? AND session_id=? AND turn_id=? AND evidence_ref_id=?)")
                .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(session).bind(turn).bind(evidence_ref_id)
                .fetch_one(&mut *self.tx).await.map_err(sqlite_err)?;
            if !found {
                return Err(StorageError::NotFound);
            }
        }
        let existing: Option<(String, Uuid, Uuid, i64)> = sqlite_db::query_as("SELECT request_hash,session_id,turn_id,feedback_sequence FROM oc_feedback WHERE tenant_id=? AND workspace_id=? AND principal_id=? AND feedback_id=?")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(member).bind(input.feedback_id)
            .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
        let sequence = if let Some((hash, stored_session, stored_turn, sequence)) = existing {
            if hash != request_hash || stored_session != session || stored_turn != turn {
                return Err(StorageError::Conflict("feedback is immutable".into()));
            }
            sequence
        } else {
            let count: i64 = sqlite_db::query_scalar("SELECT count(*) FROM oc_feedback WHERE tenant_id=? AND workspace_id=? AND session_id=? AND turn_id=?")
                .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(session).bind(turn)
                .fetch_one(&mut *self.tx).await.map_err(sqlite_err)?;
            if count >= 256 {
                return Err(StorageError::Conflict("turn feedback limit reached".into()));
            }
            let sequence: i64 = sqlite_db::query_scalar("SELECT COALESCE(MAX(feedback_sequence),0)+1 FROM oc_feedback WHERE tenant_id=? AND workspace_id=?")
                .bind(self.scope.tenant_id).bind(self.scope.workspace_id)
                .fetch_one(&mut *self.tx).await.map_err(sqlite_err)?;
            sqlite_db::query("INSERT INTO oc_feedback(tenant_id,workspace_id,principal_id,feedback_id,session_id,turn_id,request_hash,feedback,created_at,feedback_sequence) VALUES(?,?,?,?,?,?,?,?,?,?)")
                .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(member).bind(input.feedback_id)
                .bind(session).bind(turn).bind(request_hash).bind(encode(input)?).bind(now_ms()).bind(sequence).execute(&mut *self.tx).await.map_err(sqlite_err)?;
            self.audit(
                "session.feedback_recorded",
                input.feedback_id,
                json!({"session_id":session,"turn_id":turn,"feedback_sequence":sequence}),
            )
            .await?;
            sequence
        };
        Ok(
            json!({"session_id":session,"turn_id":turn,"feedback_id":input.feedback_id,"principal_id":member,"feedback_sequence":sequence,"state":"recorded"}),
        )
    }
}
