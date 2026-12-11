//! Library-scoped derived manifests. Every method runs in its caller's checked transaction.
use super::*;
use crate::derived::{
    BuildInput, DerivedKind, DerivedLookup, DerivedPolicy, DerivedUnit, SourceProof,
};
use crate::types::{ApplicabilityLabels, SearchHit};
use std::collections::BTreeSet;

macro_rules! scoped {
    ($tx:expr,$query:expr) => {
        $query
            .bind($tx.scope.tenant_id)
            .bind($tx.scope.workspace_id)
    };
}
impl SqliteTx {
    pub(crate) async fn derived_policy(
        &mut self,
        library: Uuid,
        kind: DerivedKind,
    ) -> StorageResult<DerivedPolicy> {
        self.require_knowledge_base(Some(library)).await?;
        Ok(self
            .stored_derived_policy(library, kind)
            .await?
            .unwrap_or_else(|| kind.default_policy()))
    }

    async fn stored_derived_policy(
        &mut self,
        library: Uuid,
        kind: DerivedKind,
    ) -> StorageResult<Option<DerivedPolicy>> {
        let row: Option<(bool,i64,String)> = scoped!(self, sqlite_db::query_as(
            "SELECT enabled,revision,recipe FROM oc_derived_policies WHERE tenant_id=? AND workspace_id=? AND library=? AND kind=?"))
            .bind(library)
            .bind(kind.token())
            .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
        Ok(row.map(|(enabled, revision, recipe)| DerivedPolicy {
            enabled,
            revision,
            recipe,
        }))
    }

    pub(crate) async fn set_derived_policy(
        &mut self,
        library: Uuid,
        kind: DerivedKind,
        p: &DerivedPolicy,
    ) -> StorageResult<()> {
        scoped!(self,sqlite_db::query("INSERT INTO oc_derived_policies(tenant_id,workspace_id,library,kind,enabled,revision,recipe)
          VALUES(?,?,?,?,?,?,?) ON CONFLICT(tenant_id,workspace_id,library,kind) DO UPDATE SET
          enabled=excluded.enabled,revision=excluded.revision,recipe=excluded.recipe"))
          .bind(library)
            .bind(kind.token())
            .bind(p.enabled)
            .bind(p.revision)
            .bind(&p.recipe)
          .execute(&mut *self.tx).await.map_err(sqlite_err)?;
        Ok(())
    }

    async fn derived_source(&mut self, asset: Uuid) -> StorageResult<Option<(Uuid, i32, Uuid)>> {
        let spec:Option<(Uuid,i32)> = scoped!(self,sqlite_db::query_as(
          "SELECT knowledge_base_id,current_version FROM oc_assets WHERE tenant_id=? AND workspace_id=? AND id=?
            AND kind='knowledge' AND NOT deleted AND knowledge_base_id IS NOT NULL AND current_version IS NOT NULL"))
          .bind(asset)
            .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
        let Some((library, version)) = spec else {
            return Ok(None);
        };
        let source = scoped!(
            self,
            sqlite_db::query_scalar(
                "SELECT source_event_id FROM oc_versions
          WHERE tenant_id=? AND workspace_id=? AND asset_id=? AND version=?"
            )
        )
        .bind(asset)
        .bind(version)
        .fetch_one(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        Ok(Some((library, version, source)))
    }

    pub(crate) async fn queue_derived_publication(
        &mut self,
        asset: Uuid,
        version: i32,
        source: Uuid,
        cause: Uuid,
    ) -> StorageResult<()> {
        // The caller has just recorded the original's version and source in this
        // transaction.
        let library: Option<Uuid> = scoped!(self,sqlite_db::query_scalar(
            "SELECT knowledge_base_id FROM oc_assets WHERE tenant_id=? AND workspace_id=? AND id=?"))
            .bind(asset)
            .fetch_one(&mut *self.tx).await.map_err(sqlite_err)?;
        let Some(library) = library else {
            return Ok(());
        };
        let mut enabled = false;
        for kind in [DerivedKind::Wiki, DerivedKind::Graph] {
            let policy = match self.stored_derived_policy(library, kind).await? {
                Some(policy) => policy,
                None => {
                    // Persist the default before inserting its dependent build.
                    let policy = kind.default_policy();
                    self.set_derived_policy(library, kind, &policy).await?;
                    policy
                }
            };
            if !policy.enabled {
                continue;
            }
            let task = BuildInput {
                library,
                kind,
                generation: Uuid::new_v4(),
                policy_revision: policy.revision,
                recipe: policy.recipe,
                asset,
                version,
                source_event_id: source,
            };
            self.queue_derived_shard(&task, cause).await?;
            enabled = true;
        }
        if enabled {
            self.queue_derived_impact("asset", asset, cause).await?;
        }
        Ok(())
    }

    pub(crate) async fn queue_derived_shard(
        &mut self,
        t: &BuildInput,
        cause: Uuid,
    ) -> StorageResult<()> {
        let queued: bool = scoped!(self,sqlite_db::query_scalar("SELECT EXISTS(SELECT 1 FROM oc_derived_builds
            WHERE tenant_id=? AND workspace_id=? AND library=? AND kind=? AND revision=? AND asset=? AND cause=?)"))
            .bind(t.library)
            .bind(t.kind.token())
            .bind(t.policy_revision)
            .bind(t.asset)
            .bind(cause)
            .fetch_one(&mut *self.tx).await.map_err(sqlite_err)?;
        if queued {
            return Ok(());
        }
        let (kind, payload) = crate::jobs::JobPayload::BuildDerived {
            generation: t.generation,
        }
        .encode()
        .map_err(|_| StorageError::InvalidArgument("invalid derived job"))?;
        self.enqueue(WorkItem {
            job_id: t.generation,
            kind: kind.as_str().to_owned(),
            payload,
            asset: Some(t.asset),
            source: Some(t.source_event_id),
        })
        .await?;
        scoped!(self,sqlite_db::query("INSERT INTO oc_derived_builds(tenant_id,workspace_id,generation,library,kind,revision,recipe,asset,version,source,cause) VALUES(?,?,?,?,?,?,?,?,?,?,?)"))
            .bind(t.generation)
            .bind(t.library)
            .bind(t.kind.token())
            .bind(t.policy_revision)
            .bind(&t.recipe)
            .bind(t.asset)
            .bind(t.version)
            .bind(t.source_event_id)
            .bind(cause)
            .execute(&mut *self.tx).await.map_err(sqlite_err)?;
        scoped!(self,sqlite_db::query("INSERT INTO oc_derived_slots(tenant_id,workspace_id,library,kind,asset,desired) VALUES(?,?,?,?,?,?)
            ON CONFLICT(tenant_id,workspace_id,library,kind,asset) DO UPDATE SET desired=excluded.desired"))
            .bind(t.library)
            .bind(t.kind.token())
            .bind(t.asset)
            .bind(t.generation)
            .execute(&mut *self.tx).await.map_err(sqlite_err)?;
        Ok(())
    }

    pub(crate) async fn derived_task(&mut self, id: Uuid) -> StorageResult<BuildInput> {
        let (library,k,policy_revision,recipe,asset,version,source_event_id):(Uuid,String,i64,String,Uuid,i32,Uuid)=
            scoped!(self,sqlite_db::query_as("SELECT library,kind,revision,recipe,asset,version,source FROM oc_derived_builds WHERE tenant_id=? AND workspace_id=? AND generation=?"))
            .bind(id)
            .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?.ok_or(StorageError::NotFound)?;
        let kind = match k.as_str() {
            "wiki" => DerivedKind::Wiki,
            "graph" => DerivedKind::Graph,
            _ => return Err(StorageError::NotFound),
        };
        let policy = self.derived_policy(library, kind).await?;
        let desired: Option<Uuid> = scoped!(self,sqlite_db::query_scalar("SELECT desired FROM oc_derived_slots WHERE tenant_id=? AND workspace_id=? AND library=? AND kind=? AND asset=?"))
            .bind(library)
            .bind(&k)
            .bind(asset)
            .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
        if !(policy.enabled
            && policy.revision == policy_revision
            && policy.recipe == recipe
            && desired == Some(id)
            && self.derived_source(asset).await? == Some((library, version, source_event_id)))
        {
            return Err(StorageError::Conflict("derived build superseded".into()));
        }
        if !self
            .semantic_version_support_visible(asset, version)
            .await?
        {
            return Err(StorageError::Conflict(
                "derived input visibility changed".into(),
            ));
        }
        self.valid_targets(Some(asset), Some(source_event_id))
            .await?;
        Ok(BuildInput {
            library,
            kind,
            policy_revision,
            recipe,
            asset,
            version,
            source_event_id,
            generation: id,
        })
    }

    pub(crate) async fn derived_proof_hits(
        &mut self,
        library: Uuid,
        proofs: &[&SourceProof],
        labels: &ApplicabilityLabels,
    ) -> StorageResult<HashMap<Uuid, SearchHit>> {
        self.require_knowledge_base(Some(library)).await?;
        let ids: Vec<_> = proofs
            .iter()
            .map(|p| p.chunk_id)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let mut hits = self.visible_hits(&ids).await?;
        let assets: Vec<_> = hits
            .values()
            .map(|h| h.asset_id)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let rows = read_model::rows_by_ids(
            &mut self.tx,
            self.scope,
            "oc_assets",
            "id,knowledge_base_id",
            "id",
            &assets,
        )
        .await?;
        let mut members = BTreeSet::new();
        for row in rows {
            if row
                .try_get::<Option<Uuid>>("knowledge_base_id")
                .map_err(sqlite_err)?
                == Some(library)
            {
                members.insert(row.try_get::<Uuid>("id").map_err(sqlite_err)?);
            }
        }
        hits.retain(|_, h| h.kind == "knowledge" && members.contains(&h.asset_id));
        let keys = hits
            .values()
            .map(|h| (h.asset_id, h.version, h.source_event_id));
        let published = self.published_labels(keys).await?;
        let mut valid = HashMap::new();
        for (id, mut hit) in hits {
            hit.applicability_labels = published
                .get(&(hit.asset_id, hit.version, hit.source_event_id))
                .cloned()
                .unwrap_or_default();
            if hit.applicability_labels.matches_filter(labels) {
                valid.insert(id, hit);
            }
        }
        Ok(valid)
    }

    pub(crate) async fn activate_derived(
        &mut self,
        t: &BuildInput,
        units: &[DerivedUnit],
        manifest: &str,
    ) -> StorageResult<()> {
        let previous: Option<Uuid> = scoped!(self,sqlite_db::query_scalar("SELECT active FROM oc_derived_slots WHERE tenant_id=? AND workspace_id=? AND library=? AND kind=? AND asset=?"))
            .bind(t.library)
            .bind(t.kind.token())
            .bind(t.asset)
            .fetch_one(&mut *self.tx).await.map_err(sqlite_err)?;
        if let Some(old) = previous {
            scoped!(self,sqlite_db::query("DELETE FROM oc_derived_lookup WHERE tenant_id=? AND workspace_id=? AND generation=?"))
            .bind(old)
            .execute(&mut *self.tx).await.map_err(sqlite_err)?;
        }
        scoped!(self,sqlite_db::query("DELETE FROM oc_derived_dependencies WHERE tenant_id=? AND workspace_id=? AND library=? AND kind=? AND owner=?"))
            .bind(t.library)
            .bind(t.kind.token())
            .bind(t.asset)
            .execute(&mut *self.tx).await.map_err(sqlite_err)?;
        for (i, u) in units.iter().enumerate() {
            for key in &u.lookup_keys {
                scoped!(self,sqlite_db::query("INSERT INTO oc_derived_lookup(tenant_id,workspace_id,library,kind,revision,term,generation,unit,asset) VALUES(?,?,?,?,?,?,?,?,?)"))
                   .bind(t.library)
            .bind(t.kind.token())
            .bind(t.policy_revision)
            .bind(key)
            .bind(t.generation)
            .bind(i as i64)
            .bind(t.asset)
                   .execute(&mut *self.tx).await.map_err(sqlite_err)?;
            }
        }
        let dependencies = manifest_dependencies(&mut self.tx, self.scope, units)
            .await?
            .ok_or(StorageError::NotFound)?;
        for (target, dependency) in dependencies {
            scoped!(self,sqlite_db::query("INSERT INTO oc_derived_dependencies(tenant_id,workspace_id,library,kind,target,dependency,owner,revision) VALUES(?,?,?,?,?,?,?,?)"))
                .bind(t.library)
            .bind(t.kind.token())
            .bind(target)
            .bind(dependency)
            .bind(t.asset)
            .bind(t.policy_revision)
                .execute(&mut *self.tx).await.map_err(sqlite_err)?;
        }
        let written=scoped!(self,sqlite_db::query("UPDATE oc_derived_builds SET manifest=?,digest=? WHERE tenant_id=? AND workspace_id=? AND generation=? AND manifest IS NULL")
            .bind(manifest)
            .bind(hash(manifest)))
            .bind(t.generation)
            .execute(&mut *self.tx).await.map_err(sqlite_err)?;
        if written.rows_affected() != 1 {
            return Err(StorageError::Conflict(
                "immutable generation already sealed".into(),
            ));
        }
        let switched=scoped!(self,sqlite_db::query("UPDATE oc_derived_slots SET active=? WHERE tenant_id=? AND workspace_id=? AND library=? AND kind=? AND asset=? AND desired=?")
            .bind(t.generation))
            .bind(t.library)
            .bind(t.kind.token())
            .bind(t.asset)
            .bind(t.generation)
            .execute(&mut *self.tx).await.map_err(sqlite_err)?;
        if switched.rows_affected() != 1 {
            return Err(StorageError::Conflict("derived pointer changed".into()));
        }
        Ok(())
    }

    pub(crate) async fn derived_candidates(
        &mut self,
        library: Uuid,
        kind: DerivedKind,
        lookup: DerivedLookup<'_>,
        limit: usize,
    ) -> StorageResult<Vec<(Uuid, DerivedUnit)>> {
        let policy = self.derived_policy(library, kind).await?;
        if !policy.enabled {
            return Ok(Vec::new());
        }
        let topics;
        let (keys, per_key) = match lookup {
            DerivedLookup::Exact(keys) => (keys, limit),
            DerivedLookup::WikiTopicPrefix(prefix) => {
                // The indexed term order keeps matching prefixes contiguous.
                // Check multiple shards per term without letting one topic take the window.
                let terms: Vec<String> = scoped!(self, sqlite_db::query_scalar(
                    "SELECT DISTINCT term FROM oc_derived_lookup WHERE tenant_id=? AND workspace_id=? AND library=? AND kind=? AND revision=? AND term>=? ORDER BY term LIMIT 16"))
                    .bind(library)
                    .bind(kind.token())
                    .bind(policy.revision)
                    .bind(prefix)
                    .fetch_all(&mut *self.tx).await.map_err(sqlite_err)?;
                topics = terms
                    .into_iter()
                    .take_while(|term| term.starts_with(prefix))
                    .collect::<Vec<_>>();
                (topics.as_slice(), limit.div_ceil(topics.len().max(1)))
            }
        };
        let mut selected = BTreeSet::new();
        for key in keys {
            let rows: Vec<(Uuid,i64,Uuid)> = scoped!(self,sqlite_db::query_as(
                "SELECT generation,unit,asset FROM oc_derived_lookup WHERE tenant_id=? AND workspace_id=? AND library=? AND kind=? AND revision=? AND term=? ORDER BY generation,unit LIMIT ?"))
                .bind(library)
            .bind(kind.token())
            .bind(policy.revision)
            .bind(key)
            .bind(per_key as i64)
            .fetch_all(&mut *self.tx).await.map_err(sqlite_err)?;
            selected.extend(rows);
        }
        let mut result = Vec::new();
        let mut cache = HashMap::new();
        for (generation, index, owner) in selected {
            if let std::collections::hash_map::Entry::Vacant(slot) = cache.entry(generation) {
                let active: Option<Uuid> = scoped!(self,sqlite_db::query_scalar("SELECT active FROM oc_derived_slots WHERE tenant_id=? AND workspace_id=? AND library=? AND kind=? AND asset=?"))
                    .bind(library)
            .bind(kind.token())
            .bind(owner)
            .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?.flatten();
                if active != Some(generation) {
                    continue;
                }
                let blob: Option<(String,String)> = scoped!(self,sqlite_db::query_as("SELECT manifest,digest FROM oc_derived_builds WHERE tenant_id=? AND workspace_id=? AND generation=? AND asset=? AND library=? AND kind=? AND revision=? AND recipe=? AND manifest IS NOT NULL AND length(CAST(manifest AS BLOB))<=131072"))
                    .bind(generation)
            .bind(owner)
            .bind(library)
            .bind(kind.token())
            .bind(policy.revision)
            .bind(&policy.recipe)
                    .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
                let Some((manifest, digest)) = blob else {
                    continue;
                };
                if manifest.len() > 131072 || hash(&manifest) != digest {
                    continue;
                }
                let Ok(units) = serde_json::from_str::<Vec<DerivedUnit>>(&manifest) else {
                    continue;
                };
                slot.insert(units);
            }
            if let Some(u) = cache[&generation].get(index as usize)
                && u.lookup_keys.iter().any(|key| keys.contains(key))
            {
                result.push((generation, u.clone()));
                if result.len() == limit {
                    break;
                }
            }
        }
        Ok(result)
    }
}

impl SqliteTx {
    pub(crate) async fn derived_chunk_refs(
        &mut self,
        asset: Uuid,
        version: i32,
    ) -> StorageResult<Vec<ChunkRef>> {
        // Limit before allocating or reading remote content.
        let count: i64 = scoped!(self,sqlite_db::query_scalar("SELECT COUNT(*) FROM oc_chunks WHERE tenant_id=? AND workspace_id=? AND asset_id=? AND version=?"))
            .bind(asset)
            .bind(version)
            .fetch_one(&mut *self.tx).await.map_err(sqlite_err)?;
        if count > 128 {
            return Err(StorageError::InvalidArgument(
                "derived source exceeds chunk budget",
            ));
        }
        self.chunk_refs_for_version_inner(asset, version).await
    }
}

impl SqliteTx {
    pub(crate) async fn queue_derived_impact(
        &mut self,
        target: &str,
        id: Uuid,
        cause: Uuid,
    ) -> StorageResult<()> {
        let found: bool = scoped!(self,sqlite_db::query_scalar("SELECT EXISTS(SELECT 1 FROM oc_derived_dependencies WHERE tenant_id=? AND workspace_id=? AND target=? AND dependency=? AND (target<>'asset' OR owner<>dependency))"))
            .bind(target)
            .bind(id)
            .fetch_one(&mut *self.tx).await.map_err(sqlite_err)?;
        if found {
            self.enqueue_derived_plan(target, id, cause, None).await?;
        }
        Ok(())
    }

    async fn enqueue_derived_plan(
        &mut self,
        target: &str,
        id: Uuid,
        cause: Uuid,
        after: Option<(Uuid, String, Uuid)>,
    ) -> StorageResult<()> {
        let (kind, payload) = crate::jobs::JobPayload::ReplanDerived {
            target: target.into(),
            id,
            cause,
            after,
        }
        .encode()
        .map_err(|_| StorageError::InvalidArgument("invalid derived planner"))?;
        self.enqueue(WorkItem {
            job_id: Uuid::new_v4(),
            kind: kind.as_str().into(),
            payload,
            asset: None,
            source: None,
        })
        .await
    }

    pub(crate) async fn replan_derived(
        &mut self,
        target: &str,
        id: Uuid,
        cause: Uuid,
        after: Option<&(Uuid, String, Uuid)>,
    ) -> StorageResult<()> {
        let start = (Uuid::nil(), String::new(), Uuid::nil());
        let (lib, name, owner) = after.unwrap_or(&start);
        let rows: Vec<(Uuid,String,Uuid,i64)> = scoped!(self,sqlite_db::query_as(
            "SELECT library,kind,owner,revision FROM oc_derived_dependencies WHERE tenant_id=? AND workspace_id=? AND target=? AND dependency=?
                AND (library,kind,owner)>(?,?,?) ORDER BY library,kind,owner LIMIT 17"))
            .bind(target)
            .bind(id)
            .bind(*lib)
            .bind(name)
            .bind(*owner)
            .fetch_all(&mut *self.tx).await.map_err(sqlite_err)?;
        for (library, name, asset, revision) in rows.iter().take(16) {
            if target == "asset" && *asset == id {
                continue;
            }
            let kind = match name.as_str() {
                "graph" => DerivedKind::Graph,
                "wiki" => DerivedKind::Wiki,
                _ => continue,
            };
            let policy = self.derived_policy(*library, kind).await?;
            if !policy.enabled || policy.revision != *revision {
                continue;
            }
            let Some((current, version, source)) = self.derived_source(*asset).await? else {
                continue;
            };
            if current != *library {
                continue;
            }
            match self.valid_targets(Some(*asset), Some(source)).await {
                Err(StorageError::Conflict(_) | StorageError::NotFound) => continue,
                result => result?,
            }
            self.queue_derived_shard(
                &BuildInput {
                    asset: *asset,
                    version,
                    source_event_id: source,
                    library: *library,
                    kind,
                    policy_revision: *revision,
                    recipe: policy.recipe,
                    generation: Uuid::new_v4(),
                },
                cause,
            )
            .await?;
        }
        if rows.len() > 16 {
            let (lib, kind, owner, _) = &rows[15];
            self.enqueue_derived_plan(target, id, cause, Some((*lib, kind.clone(), *owner)))
                .await?;
        }
        Ok(())
    }
}

impl SqliteStore {
    /// Same-version reopen runs before serving. Verify one bounded page of
    /// active manifests per transaction. Never scan the original documents or
    /// select an older output to replace an unavailable generation.
    pub(crate) async fn recover_derived_manifests(&self) -> StorageResult<()> {
        if !self.has_derived_schema() {
            return Ok(());
        }
        let mut cursor = 0_i64;
        loop {
            let mut tx = self
                .pool
                .begin_with("BEGIN IMMEDIATE")
                .await
                .map_err(sqlite_err)?;
            let rows: Vec<(i64,Uuid,Uuid,Uuid,Uuid,String,Uuid)> = sqlite_db::query_as(
                "SELECT rowid,tenant_id,workspace_id,active,library,kind,asset FROM oc_derived_slots WHERE rowid>? AND active IS NOT NULL ORDER BY rowid LIMIT 16")
                .bind(cursor)
            .fetch_all(&mut *tx).await.map_err(sqlite_err)?;
            let more = rows.len() == 16;
            for (row, t, w, g, library, kind, owner) in rows {
                cursor = row;
                let sealed: Option<(String,String,i64)> = sqlite_db::query_as("SELECT manifest,digest,revision FROM oc_derived_builds WHERE tenant_id=? AND workspace_id=? AND generation=? AND library=? AND kind=? AND asset=? AND manifest IS NOT NULL AND length(CAST(manifest AS BLOB))<=131072")
                    .bind(t)
            .bind(w)
            .bind(g)
            .bind(library)
            .bind(&kind)
            .bind(owner)
            .fetch_optional(&mut *tx).await.map_err(sqlite_err)?;
                let parsed = sealed.and_then(|(m, d, rev)| {
                    (hash(&m) == d)
                        .then(|| {
                            serde_json::from_str::<Vec<DerivedUnit>>(&m)
                                .ok()
                                .map(|u| (u, rev))
                        })
                        .flatten()
                });
                let valid = if let Some((units, rev)) = parsed {
                    let settled: bool = sqlite_db::query_scalar("SELECT EXISTS(SELECT 1 FROM oc_jobs WHERE tenant_id=? AND workspace_id=? AND id=? AND state='completed' AND outcome='derived_published')")
                        .bind(t)
            .bind(w)
            .bind(g)
            .fetch_one(&mut *tx).await.map_err(sqlite_err)?;
                    let indexed: Vec<(String,i64)> = sqlite_db::query_as("SELECT term,unit FROM oc_derived_lookup WHERE tenant_id=? AND workspace_id=? AND generation=? AND library=? AND kind=? AND revision=? AND asset=? ORDER BY term,unit LIMIT 257")
                        .bind(t)
            .bind(w)
            .bind(g)
            .bind(library)
            .bind(&kind)
            .bind(rev)
            .bind(owner)
            .fetch_all(&mut *tx).await.map_err(sqlite_err)?;
                    let mut expected: Vec<_> = units
                        .iter()
                        .enumerate()
                        .flat_map(|(i, u)| u.lookup_keys.iter().map(move |k| (k.clone(), i as i64)))
                        .collect();
                    expected.sort();
                    let deps = manifest_dependencies(
                        &mut tx,
                        Scope {
                            tenant_id: t,
                            workspace_id: w,
                        },
                        &units,
                    )
                    .await?;
                    let stored: Vec<(String,Uuid)> = sqlite_db::query_as("SELECT target,dependency FROM oc_derived_dependencies WHERE tenant_id=? AND workspace_id=? AND library=? AND kind=? AND owner=? AND revision=? ORDER BY target,dependency LIMIT 385")
                        .bind(t)
            .bind(w)
            .bind(library)
            .bind(&kind)
            .bind(owner)
            .bind(rev)
            .fetch_all(&mut *tx).await.map_err(sqlite_err)?;
                    settled
                        && expected == indexed
                        && deps.is_some_and(|d| {
                            d.into_iter()
                                .eq(stored.iter().map(|(k, id)| (k.as_str(), *id)))
                        })
                } else {
                    false
                };
                if !valid {
                    sqlite_db::query(
                        "UPDATE oc_derived_slots SET active=NULL WHERE rowid=? AND active=?",
                    )
                    .bind(row)
                    .bind(g)
                    .execute(&mut *tx)
                    .await
                    .map_err(sqlite_err)?;
                    sqlite_db::query("DELETE FROM oc_derived_lookup WHERE tenant_id=? AND workspace_id=? AND generation=?")
                        .bind(t)
            .bind(w)
            .bind(g)
            .execute(&mut *tx).await.map_err(sqlite_err)?;
                }
            }
            tx.commit().await.map_err(sqlite_err)?;
            if !more {
                return Ok(());
            }
        }
    }
}

impl SqliteTx {
    pub(crate) async fn derived_shard_status(
        &mut self,
        library: Uuid,
        kind: DerivedKind,
        asset: Uuid,
    ) -> StorageResult<Value> {
        let policy = self.derived_policy(library, kind).await?;
        let Some((current, version, source)) = self.derived_source(asset).await? else {
            return Err(StorageError::NotFound);
        };
        if current != library {
            return Err(StorageError::NotFound);
        }
        self.valid_targets(Some(asset), Some(source)).await?;
        if !self
            .semantic_version_support_visible(asset, version)
            .await?
        {
            return Err(StorageError::NotFound);
        }
        let mut status = json!({"policy":policy,"state":if policy.enabled{"idle"}else{"disabled"}});
        if !policy.enabled {
            return Ok(status);
        }
        let ptr: Option<(Uuid,Option<Uuid>)> = scoped!(self,sqlite_db::query_as("SELECT desired,active FROM oc_derived_slots WHERE tenant_id=? AND workspace_id=? AND library=? AND kind=? AND asset=?"))
            .bind(library)
            .bind(kind.token())
            .bind(asset)
            .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
        if let Some((desired, active)) = ptr {
            let revision: i64 = scoped!(self,sqlite_db::query_scalar("SELECT revision FROM oc_derived_builds WHERE tenant_id=? AND workspace_id=? AND generation=?"))
            .bind(desired)
            .fetch_one(&mut *self.tx).await.map_err(sqlite_err)?;
            if revision == policy.revision {
                let job = self.scoped_job_view(desired).await?;
                status["job_id"] = json!(desired);
                status["desired_generation"] = json!(desired);
                let active = if let Some(g) = active
                    && g != desired
                {
                    let in_epoch:bool=scoped!(self,sqlite_db::query_scalar("SELECT EXISTS(SELECT 1 FROM oc_derived_builds WHERE tenant_id=? AND workspace_id=? AND generation=? AND revision=?)"))
                        .bind(g).bind(policy.revision).fetch_one(&mut *self.tx).await.map_err(sqlite_err)?;
                    in_epoch.then_some(g)
                } else {
                    active
                };
                status["generation"] = json!(active);
                status["state"] = json!(match job["state"].as_str() {
                    Some("completed") if active == Some(desired) => "ready",
                    Some("completed") => "degraded",
                    Some("pending" | "retry_wait") => "pending",
                    Some("processing") => "building",
                    Some("failed") => "failed",
                    _ => "superseded",
                });
            }
        }
        Ok(status)
    }
}

impl SqliteTx {
    pub(crate) async fn require_epoch_source(
        &mut self,
        task: &BuildInput,
        asset: Uuid,
        version: i32,
        source: Uuid,
    ) -> StorageResult<()> {
        if self.derived_source(asset).await? != Some((task.library, version, source)) {
            return Err(StorageError::NotFound);
        }
        let observed: bool = scoped!(self,sqlite_db::query_scalar("SELECT EXISTS(SELECT 1 FROM oc_derived_builds
            WHERE tenant_id=? AND workspace_id=? AND library=? AND kind=? AND revision=? AND asset=? AND version=? AND source=?)"))
            .bind(task.library)
            .bind(task.kind.token())
            .bind(task.policy_revision)
            .bind(asset)
            .bind(version)
            .bind(source)
            .fetch_one(&mut *self.tx).await.map_err(sqlite_err)?;
        if !observed {
            return Err(StorageError::NotFound);
        }
        Ok(())
    }
}

/// The same reverse-membership calculation is used at switch and on restore.
async fn manifest_dependencies(
    conn: &mut Connection,
    scope: Scope,
    units: &[DerivedUnit],
) -> StorageResult<Option<BTreeSet<(&'static str, Uuid)>>> {
    let mut deps = BTreeSet::new();
    for p in units.iter().flat_map(|u| u.support_groups.iter().flatten()) {
        deps.insert(("asset", p.asset_id));
        if deps.insert(("event", p.source_event_id)) {
            let row: Option<Option<Uuid>> = sqlite_db::query_scalar(
                "SELECT file_id FROM oc_events WHERE tenant_id=? AND workspace_id=? AND id=?",
            )
            .bind(scope.tenant_id)
            .bind(scope.workspace_id)
            .bind(p.source_event_id)
            .fetch_optional(&mut *conn)
            .await
            .map_err(sqlite_err)?;
            let Some(file) = row else { return Ok(None) };
            if let Some(file) = file {
                deps.insert(("file", file));
            }
        }
    }
    Ok(Some(deps))
}
