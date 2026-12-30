//! Scoped source facts and durable evidence revisions for derived memories.
use super::*;
mod member_memory;
mod preferences;
use crate::{
    consolidation::{Evidence, GroundedFact, MemoryRevision, MemoryView, RETAIN_SOURCE_KIND},
    long_term_memory::{FACT_SCAN_LIMIT, fact_query_terms},
    memory_identity::MemoryIdentity,
    memory_semantics::{Cardinality, MemoryProperty},
    memory_timeline::ArchiveCitation,
};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

const MAX_CONSOLIDATION_PROPERTIES: usize = 128;
const MAX_ACTIVE_FACTS_PER_MEMORY: i64 = 256;

struct TopicSlot {
    id: Uuid,
    current_version: i32,
    identity: MemoryIdentity,
}

type IndexedFact<'a> = (i64, &'a GroundedFact, &'a str);

impl SqliteTx {
    pub(crate) async fn consolidation_properties(&mut self) -> StorageResult<Vec<MemoryProperty>> {
        let definitions: Vec<String> = sqlite_db::query_scalar(
            "SELECT definition FROM oc_memory_properties
             WHERE tenant_id=? AND workspace_id=? AND json_extract(definition,'$.cardinality')='single'
             ORDER BY predicate LIMIT ?",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(MAX_CONSOLIDATION_PROPERTIES as i64 + 1)
        .fetch_all(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        if definitions.len() > MAX_CONSOLIDATION_PROPERTIES {
            return Err(StorageError::InvalidArgument(
                "too many single-value properties for memory retention",
            ));
        }
        definitions
            .into_iter()
            .map(|definition| {
                serde_json::from_str(&definition)
                    .map_err(|_| StorageError::Unavailable("invalid memory property".into()))
            })
            .collect()
    }

    /// Freeze admission in the enqueue transaction or the extraction decision
    /// under the worker's active job guard.
    pub(crate) async fn save_consolidation_plan(
        &mut self,
        job: Uuid,
        plan: &Value,
    ) -> StorageResult<()> {
        let changed = sqlite_db::query(
            "UPDATE oc_jobs
             SET payload=json_set(payload,'$.consolidation_plan',json(?)),updated_at=?
             WHERE tenant_id=? AND workspace_id=? AND id=?",
        )
        .bind(plan.to_string())
        .bind(now_ms())
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(job)
        .execute(&mut *self.tx)
        .await
        .map_err(sqlite_err)?
        .rows_affected();
        if changed != 1 {
            return Err(StorageError::NotFound);
        }
        Ok(())
    }

    /// Publish all extracted facts and their derived revisions within the active
    /// job transaction. The caller completes the job in this same transaction.
    pub(crate) async fn consolidate_memory_facts(
        &mut self,
        source: Uuid,
        facts: &[(GroundedFact, String)],
        archive: Option<&ArchiveCitation>,
    ) -> StorageResult<Vec<MemoryRevision>> {
        let owner = self.private_key_id().await?;
        let body: String = sqlite_db::query_scalar(
            "SELECT content FROM oc_events
             WHERE tenant_id=? AND workspace_id=? AND id=? AND kind=? AND state='active' AND file_id IS NULL",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(source)
        .bind(RETAIN_SOURCE_KIND)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)?
        .ok_or(StorageError::NotFound)?;

        let mut grouped: BTreeMap<String, Vec<IndexedFact<'_>>> = BTreeMap::new();
        let mut properties = BTreeMap::new();
        for (ordinal, (fact, terms)) in facts.iter().enumerate() {
            fact.validate_grounding(&body)
                .map_err(|_| StorageError::InvalidArgument("invalid consolidated source fact"))?;
            let predicate = fact.identity.predicate.as_str();
            let property = match properties.entry(predicate) {
                Entry::Occupied(entry) => entry.into_mut(),
                Entry::Vacant(entry) => entry.insert(
                    self.memory_property(predicate)
                        .await?
                        .filter(|property| property.cardinality == Cardinality::Single)
                        .ok_or(StorageError::InvalidArgument(
                            "long-term memory requires a registered single-value property",
                        ))?,
                ),
            };
            property.check_identity(&fact.identity).map_err(|_| {
                StorageError::InvalidArgument("invalid long-term memory property context")
            })?;
            let key = fact
                .identity
                .key(self.scope)
                .map_err(|_| StorageError::InvalidArgument("invalid long-term memory identity"))?;
            grouped
                .entry(key)
                .or_default()
                .push((ordinal as i64, fact, terms));
        }

        // Facts and the completed receipt commit together. Queue recovery
        // can replay the saved extraction plan only before that commit.
        let mut revisions = Vec::with_capacity(grouped.len());
        for (key, entries) in grouped {
            let topic = match self.long_term_slot(&key, owner).await? {
                Some(slot) => slot,
                None => {
                    self.create_long_term_slot(&key, &entries[0].1.identity, owner)
                        .await?
                }
            };
            let memory_id = topic.id;
            let version = self
                .append_long_term_revision(memory_id, topic.current_version, None)
                .await?;
            // Count the resulting active set. A correction can replace even
            // a full set, without exceeding the limit or losing prior versions.
            if archive.is_some_and(|citation| citation.corrects_version.is_some()) {
                self.close_automatic_support(memory_id, version).await?;
            }
            let active_count: i64 = sqlite_db::query_scalar(
                "SELECT count(*) FROM oc_long_term_memory_facts
                 WHERE tenant_id=? AND workspace_id=? AND memory_id=? AND withdrawn_version IS NULL",
            )
            .bind(self.scope.tenant_id)
            .bind(self.scope.workspace_id)
            .bind(memory_id)
            .fetch_one(&mut *self.tx)
            .await
            .map_err(sqlite_err)?;
            if active_count + entries.len() as i64 > MAX_ACTIVE_FACTS_PER_MEMORY {
                return Err(StorageError::Conflict(
                    "long-term memory evidence limit reached".into(),
                ));
            }

            for (ordinal, fact, terms) in entries {
                sqlite_db::query(
                    "INSERT INTO oc_long_term_memory_facts
                     (tenant_id,workspace_id,source_event_id,ordinal,memory_id,statement,effective_at_ms,introduced_version,archive)
                     VALUES (?,?,?,?,?,?,?,?,?)",
                )
                .bind(self.scope.tenant_id)
                .bind(self.scope.workspace_id)
                .bind(source)
                .bind(ordinal)
                .bind(memory_id)
                .bind(encode(&fact.statement)?)
                .bind(fact.effective_at_ms)
                .bind(version)
                .bind(archive.map(encode).transpose()?)
                .execute(&mut *self.tx)
                .await
                .map_err(sqlite_err)?;
                self.index_memory_terms(owner, memory_id, version, Some(source), ordinal, terms)
                    .await?;
            }
            revisions.push(MemoryRevision { memory_id, version });
        }
        Ok(revisions)
    }

    /// The first explicit reservation supersedes only automatic evidence.
    /// Close it in the same transaction so later Retain or withdrawal cannot
    /// bring these rows back into current search or a newer exact revision.
    pub(super) async fn reserve_preference(&mut self, owner: Uuid, key: &str) -> StorageResult<()> {
        let Some(topic) = self.long_term_slot(key, owner).await? else {
            return Ok(());
        };
        let active: bool = sqlite_db::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM oc_long_term_memory_facts
             WHERE tenant_id=? AND workspace_id=? AND memory_id=?
             AND withdrawn_version IS NULL AND archive IS NOT NULL)",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(topic.id)
        .fetch_one(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        if active {
            let version = self
                .append_long_term_revision(topic.id, topic.current_version, None)
                .await?;
            self.close_automatic_support(topic.id, version).await?;
        }
        Ok(())
    }

    async fn close_automatic_support(&mut self, memory: Uuid, version: i32) -> StorageResult<()> {
        sqlite_db::query(
            "UPDATE oc_long_term_memory_facts SET withdrawn_version=?
             WHERE tenant_id=? AND workspace_id=? AND memory_id=?
             AND withdrawn_version IS NULL AND archive IS NOT NULL",
        )
        .bind(version)
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(memory)
        .execute(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        Ok(())
    }

    /// Called after the original event is tombstoned, in that same transaction.
    pub(crate) async fn retract_consolidation_source(&mut self, source: Uuid) -> StorageResult<()> {
        let affected: Vec<Uuid> = sqlite_db::query_scalar(
            "SELECT DISTINCT memory_id FROM oc_long_term_memory_facts
             WHERE tenant_id=? AND workspace_id=? AND source_event_id=? AND withdrawn_version IS NULL
             ORDER BY memory_id",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(source)
        .fetch_all(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        for memory_id in affected {
            let current: i32 = sqlite_db::query_scalar(
                "SELECT current_version FROM oc_long_term_memories
                 WHERE tenant_id=? AND workspace_id=? AND id=?",
            )
            .bind(self.scope.tenant_id)
            .bind(self.scope.workspace_id)
            .bind(memory_id)
            .fetch_one(&mut *self.tx)
            .await
            .map_err(sqlite_err)?;
            let version = self
                .append_long_term_revision(memory_id, current, None)
                .await?;
            sqlite_db::query(
                "UPDATE oc_long_term_memory_facts SET withdrawn_version=?
                 WHERE tenant_id=? AND workspace_id=? AND source_event_id=? AND memory_id=? AND withdrawn_version IS NULL",
            )
            .bind(version)
            .bind(self.scope.tenant_id)
            .bind(self.scope.workspace_id)
            .bind(source)
            .bind(memory_id)
            .execute(&mut *self.tx)
            .await
            .map_err(sqlite_err)?;
        }
        Ok(())
    }

    pub(crate) async fn long_term_memory(
        &mut self,
        identity: &MemoryIdentity,
        version: Option<i32>,
        as_of_ms: i64,
    ) -> StorageResult<Option<MemoryView>> {
        let owner = self.private_key_id().await?;
        let key = identity
            .key(self.scope)
            .map_err(|_| StorageError::InvalidArgument("invalid long-term memory identity"))?;
        let Some(topic) = self.long_term_slot(&key, owner).await? else {
            return Ok(None);
        };
        let view = self
            .read_long_term_memory(owner, topic, version, as_of_ms)
            .await?;
        Ok(view.map(|view| view.select_support(version)))
    }

    pub(crate) async fn long_term_memory_by_id(
        &mut self,
        memory_id: Uuid,
        version: Option<i32>,
        as_of_ms: i64,
    ) -> StorageResult<Option<MemoryView>> {
        let owner = self.private_key_id().await?;
        self.long_term_memory_for_owner(owner, memory_id, version, as_of_ms)
            .await
    }

    /// Resolve a caller's key or the verified owner of a stored archive.
    pub(super) async fn long_term_memory_for_owner(
        &mut self,
        owner: Uuid,
        memory_id: Uuid,
        version: Option<i32>,
        as_of_ms: i64,
    ) -> StorageResult<Option<MemoryView>> {
        let row: Option<(String, i32, String)> = sqlite_db::query_as(
            "SELECT identity_key,current_version,identity_json FROM oc_long_term_memories
             WHERE tenant_id=? AND workspace_id=? AND id=? AND owner_logical_key_id=?",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(memory_id)
        .bind(owner)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        let Some((key, current, stored)) = row else {
            return Ok(None);
        };
        if key.starts_with("authored:") {
            return Ok(None);
        }
        let topic = self.decode_long_term_slot(&key, memory_id, current, &stored)?;
        self.read_long_term_memory(owner, topic, version, as_of_ms)
            .await
    }

    async fn index_memory_terms(
        &mut self,
        owner: Uuid,
        memory: Uuid,
        version: i32,
        source: Option<Uuid>,
        ordinal: i64,
        lexical: &str,
    ) -> StorageResult<()> {
        let terms = lexical.split_whitespace().collect::<BTreeSet<_>>();
        sqlite_db::query(
            "INSERT INTO oc_memory_terms
             (tenant_id,workspace_id,owner_logical_key_id,memory_id,version,source_event_id,ordinal,term)
             SELECT ?,?,?,?,?,?,?,value FROM json_each(?)",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(owner)
        .bind(memory)
        .bind(version)
        .bind(source)
        .bind(ordinal)
        .bind(encode(&terms)?)
        .execute(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        Ok(())
    }

    /// Score each supporting quote independently, before limiting the candidates.
    /// The caller still resolves live versions and ownership in the final snapshot.
    pub(crate) async fn memory_term_matches(
        &mut self,
        owner: Uuid,
        lexical: &str,
        authored: bool,
        identity: Option<&MemoryIdentity>,
    ) -> StorageResult<Vec<(Uuid, Option<Uuid>, i64)>> {
        let terms = fact_query_terms(lexical);
        if terms.is_empty() {
            return Ok(Vec::new());
        }
        let mut exact = None;
        if let Some(identity) = identity {
            let key = identity
                .key(self.scope)
                .map_err(|_| StorageError::InvalidArgument("invalid memory identity"))?;
            let Some(topic) = self
                .long_term_slot(&format!("authored:{key}"), owner)
                .await?
            else {
                return Ok(Vec::new());
            };
            exact = Some(topic.id);
        }
        // With multiple terms SQLite can otherwise choose a workspace-wide
        // primary-key scan to help GROUP BY, including other owners' postings.
        let placeholders = vec!["?"; terms.len()].join(",");
        let sql = format!(
            "SELECT memory_id,source_event_id,count(*) AS score
             FROM oc_memory_terms INDEXED BY oc_memory_term_lookup
             WHERE tenant_id=? AND workspace_id=? AND owner_logical_key_id=?
               AND (source_event_id IS NULL)=? AND (? IS NULL OR memory_id=?)
               AND term IN ({placeholders})
             GROUP BY memory_id,version,source_event_id,ordinal
             ORDER BY score DESC,memory_id,version,source_event_id,ordinal LIMIT ?"
        );
        let mut query = sqlite_db::query_as(&sql)
            .bind(self.scope.tenant_id)
            .bind(self.scope.workspace_id)
            .bind(owner)
            .bind(authored)
            .bind(exact)
            .bind(exact);
        for term in terms {
            query = query.bind(term);
        }
        query
            .bind((FACT_SCAN_LIMIT + 1) as i64)
            .fetch_all(&mut *self.tx)
            .await
            .map_err(sqlite_err)
    }

    async fn read_long_term_memory(
        &mut self,
        owner: Uuid,
        topic: TopicSlot,
        version: Option<i32>,
        as_of_ms: i64,
    ) -> StorageResult<Option<MemoryView>> {
        let memory_id = topic.id;
        let current = topic.current_version;
        let version = version.unwrap_or(current);
        if !(1..=current).contains(&version) {
            return Ok(None);
        }

        let rows = if version == current {
            sqlite_db::query_as(
                "SELECT source_event_id,statement,effective_at_ms,archive FROM oc_long_term_memory_facts
                 WHERE tenant_id=? AND workspace_id=? AND memory_id=? AND withdrawn_version IS NULL
                 ORDER BY introduced_version,source_event_id,ordinal LIMIT ?",
            )
            .bind(self.scope.tenant_id)
            .bind(self.scope.workspace_id)
            .bind(memory_id)
            .bind(MAX_ACTIVE_FACTS_PER_MEMORY + 1)
            .fetch_all(&mut *self.tx)
            .await
        } else {
            sqlite_db::query_as(
                "SELECT source_event_id,statement,effective_at_ms,archive FROM oc_long_term_memory_facts
                 WHERE tenant_id=? AND workspace_id=? AND memory_id=?
                   AND introduced_version<=? AND (withdrawn_version IS NULL OR withdrawn_version>?)
                 ORDER BY introduced_version,source_event_id,ordinal LIMIT ?",
            )
            .bind(self.scope.tenant_id)
            .bind(self.scope.workspace_id)
            .bind(memory_id)
            .bind(version)
            .bind(version)
            .bind(MAX_ACTIVE_FACTS_PER_MEMORY + 1)
            .fetch_all(&mut *self.tx)
            .await
        };
        let rows: Vec<(Uuid, String, Option<i64>, Option<String>)> = rows.map_err(sqlite_err)?;
        if rows.len() as i64 > MAX_ACTIVE_FACTS_PER_MEMORY {
            return Err(StorageError::Unavailable(
                "invalid long-term memory evidence count".into(),
            ));
        }
        let sources: BTreeSet<_> = rows.iter().map(|row| row.0).collect();
        if sources.is_empty() || !self.active_retain_sources(&sources).await? {
            return Ok(None);
        }
        let mut evidence = Vec::with_capacity(rows.len());
        let mut owner_session = None;
        for (source_event_id, statement, effective_at_ms, archive) in rows {
            let invalid = |_| StorageError::Unavailable("invalid long-term memory evidence".into());
            let archive: Option<ArchiveCitation> = archive
                .as_deref()
                .map(serde_json::from_str)
                .transpose()
                .map_err(invalid)?;
            if let Some(citation) = &archive {
                // The verified owner has one session in this snapshot, even
                // during maintenance without a caller. Check every citation.
                if owner_session.is_none() {
                    owner_session = self.private_session_for(owner).await?;
                }
                if owner_session != Some(citation.session_id) {
                    return Err(StorageError::NotFound);
                }
                if !self
                    .native_archive_live_proof_digest(citation.session_id, citation.turn_id)
                    .await?
                    .is_some_and(|(source, hash)| {
                        source == citation.source_event_id && hash == citation.request_hash
                    })
                {
                    return Ok(None);
                }
            }
            evidence.push(Evidence {
                source_event_id,
                statement: serde_json::from_str(&statement).map_err(invalid)?,
                effective_at_ms,
                archive,
            });
        }
        Ok(Some(MemoryView::from_evidence(
            MemoryRevision { memory_id, version },
            topic.identity,
            evidence,
            as_of_ms,
        )))
    }

    async fn active_retain_sources(&mut self, sources: &BTreeSet<Uuid>) -> StorageResult<bool> {
        let placeholders = vec!["?"; sources.len()].join(",");
        let sql = format!(
            "SELECT count(*) FROM oc_events
             WHERE tenant_id=? AND workspace_id=? AND kind=? AND state='active' AND file_id IS NULL
               AND id IN ({placeholders})"
        );
        let mut query = sqlite_db::query_scalar(&sql)
            .bind(self.scope.tenant_id)
            .bind(self.scope.workspace_id)
            .bind(RETAIN_SOURCE_KIND);
        for source in sources {
            query = query.bind(*source);
        }
        let visible: i64 = query.fetch_one(&mut *self.tx).await.map_err(sqlite_err)?;
        Ok(visible == sources.len() as i64)
    }

    async fn long_term_slot(&mut self, key: &str, owner: Uuid) -> StorageResult<Option<TopicSlot>> {
        let row: Option<(Uuid, i32, String)> = sqlite_db::query_as(
            "SELECT id,current_version,identity_json FROM oc_long_term_memories
             WHERE tenant_id=? AND workspace_id=? AND owner_logical_key_id=? AND identity_key=?",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(owner)
        .bind(key)
        .fetch_optional(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        row.map(|(id, current, stored)| {
            self.decode_long_term_slot(
                key.strip_prefix("authored:").unwrap_or(key),
                id,
                current,
                &stored,
            )
        })
        .transpose()
    }

    fn decode_long_term_slot(
        &self,
        key: &str,
        id: Uuid,
        current_version: i32,
        stored: &str,
    ) -> StorageResult<TopicSlot> {
        let invalid_identity =
            || StorageError::Unavailable("invalid stored long-term memory identity".into());
        let identity: MemoryIdentity =
            serde_json::from_str(stored).map_err(|_| invalid_identity())?;
        if identity.key(self.scope).map_err(|_| invalid_identity())? != key {
            return Err(invalid_identity());
        }
        Ok(TopicSlot {
            id,
            current_version,
            identity,
        })
    }

    async fn create_long_term_slot(
        &mut self,
        key: &str,
        identity: &MemoryIdentity,
        owner: Uuid,
    ) -> StorageResult<TopicSlot> {
        let memory_id = Uuid::new_v4();
        sqlite_db::query(
            "INSERT INTO oc_long_term_memories(tenant_id,workspace_id,id,identity_key,identity_json,owner_logical_key_id)
             VALUES (?,?,?,?,?,?)",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(memory_id)
        .bind(key)
        .bind(encode(identity)?)
        .bind(owner)
        .execute(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        Ok(TopicSlot {
            id: memory_id,
            current_version: 0,
            identity: identity.clone(),
        })
    }

    async fn append_long_term_revision(
        &mut self,
        memory_id: Uuid,
        previous: i32,
        member_content: Option<&str>,
    ) -> StorageResult<i32> {
        let version = previous.checked_add(1).ok_or_else(|| {
            StorageError::Conflict("long-term memory version limit reached".into())
        })?;
        sqlite_db::query(
            "INSERT INTO oc_long_term_memory_versions(tenant_id,workspace_id,memory_id,version,created_at,member_content)
             VALUES (?,?,?,?,?,?)",
        )
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(memory_id)
        .bind(version)
        .bind(now_ms())
        .bind(member_content)
        .execute(&mut *self.tx)
        .await
        .map_err(sqlite_err)?;
        let changed = sqlite_db::query(
            "UPDATE oc_long_term_memories SET current_version=?
             WHERE tenant_id=? AND workspace_id=? AND id=? AND current_version=?",
        )
        .bind(version)
        .bind(self.scope.tenant_id)
        .bind(self.scope.workspace_id)
        .bind(memory_id)
        .bind(previous)
        .execute(&mut *self.tx)
        .await
        .map_err(sqlite_err)?
        .rows_affected();
        if changed != 1 {
            return Err(StorageError::Conflict(
                "long-term memory version changed".into(),
            ));
        }
        Ok(version)
    }
}

fn encode(value: &impl serde::Serialize) -> StorageResult<String> {
    serde_json::to_string(value)
        .map_err(|_| StorageError::Unavailable("long-term memory encoding failed".into()))
}
