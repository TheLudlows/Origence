//! Long-term memory admission and scoped fact candidate selection.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    consolidation::{MemoryView, RETAIN_SOURCE_KIND},
    error::{AppError, Result},
    jobs::JobPayload,
    learning::{DirectExperienceInput, ImproveInput, LearningCandidate},
    parsing,
    service::{Service, decode},
    storage::{DomainTx, Permission, StorageError, WorkItem, sqlite::SqliteTx},
    types::{AuthContext, CaptureInput},
};

pub(crate) const FACT_SCAN_LIMIT: usize = 512;
const MAX_FACT_QUERY_TERMS: usize = 32;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(untagged, deny_unknown_fields)]
pub enum ExperienceSource {
    Feedback {
        #[schemars(with = "String")]
        session_id: Uuid,
        improve: ImproveInput,
    },
    Direct(DirectExperienceInput),
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArchiveCandidateSelection {
    #[schemars(with = "String")]
    pub job_id: Uuid,
    #[schemars(with = "String")]
    pub candidate_id: Uuid,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ArchiveMemoryCandidate {
    pub candidate_id: Uuid,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LongTermRetainInput {
    pub content: Option<String>,
    pub experience: Option<ExperienceSource>,
    pub archive_candidate: Option<ArchiveCandidateSelection>,
}

pub(crate) struct FactSearchRow {
    pub memory_id: Uuid,
    pub source_event_id: Uuid,
    pub quote: String,
}

#[derive(Default)]
pub(crate) struct FactMatch {
    pub(crate) score: usize,
    matched_sources: BTreeSet<Uuid>,
}

#[derive(Default)]
pub(crate) struct FactSearch {
    pub(crate) ranked: Vec<(Uuid, FactMatch)>,
    pub(crate) scanned: usize,
    pub(crate) exhausted: bool,
}

impl SqliteTx {
    /// Re-resolve the current revision and confirm that each ranking source is still visible.
    pub(crate) async fn refresh_long_term_fact(
        &mut self,
        id: Uuid,
        matched: &FactMatch,
        as_of_ms: i64,
    ) -> Result<Option<MemoryView>> {
        Ok(self
            .long_term_memory_by_id(id, None, as_of_ms)
            .await?
            .filter(|view| {
                matched.matched_sources.iter().all(|source| {
                    view.evidence
                        .iter()
                        .any(|evidence| evidence.source_event_id == *source)
                })
            })
            .map(|view| view.select_support(None)))
    }
}

pub(crate) fn fact_query_terms(terms: &str) -> BTreeSet<&str> {
    terms
        .split_whitespace()
        .take(MAX_FACT_QUERY_TERMS)
        .collect()
}

pub(crate) fn matched_fact_terms(query: &BTreeSet<&str>, lexical: &str) -> usize {
    let words: BTreeSet<_> = lexical.split_whitespace().collect();
    query.intersection(&words).count()
}

fn rank_facts(rows: Vec<FactSearchRow>, terms: &str) -> Vec<(Uuid, FactMatch)> {
    let query = fact_query_terms(terms);
    let mut matches = BTreeMap::<Uuid, FactMatch>::new();
    for row in rows {
        let lexical = parsing::lexical(&row.quote);
        let score = matched_fact_terms(&query, &lexical);
        if score > 0 {
            let matched = matches.entry(row.memory_id).or_default();
            matched.score = matched.score.max(score);
            matched.matched_sources.insert(row.source_event_id);
        }
    }
    let mut ranked: Vec<_> = matches.into_iter().collect();
    ranked.sort_by(|(left_id, left), (right_id, right)| {
        right.score.cmp(&left.score).then(left_id.cmp(right_id))
    });
    ranked
}

impl Service {
    pub(crate) async fn search_long_term_facts(
        &self,
        auth: &AuthContext,
        terms: &str,
    ) -> Result<FactSearch> {
        if terms.is_empty() {
            return Ok(FactSearch::default());
        }
        let mut tx = self.read(auth, Permission::Read).await?;
        let mut rows = tx.long_term_fact_search_rows(FACT_SCAN_LIMIT + 1).await?;
        tx.commit().await?;
        let exhausted = rows.len() > FACT_SCAN_LIMIT;
        rows.truncate(FACT_SCAN_LIMIT);
        let scanned = rows.len();
        let terms = terms.to_owned();
        let ranked = tokio::task::spawn_blocking(move || rank_facts(rows, &terms))
            .await
            .map_err(|error| AppError::Internal(error.into()))?;
        Ok(FactSearch {
            ranked,
            scanned,
            exhausted,
        })
    }

    /// Submit one source into the caller's own long-term memory workflow.
    pub async fn retain_long_term_memory(
        &self,
        auth: &AuthContext,
        key: &str,
        input: LongTermRetainInput,
    ) -> Result<Value> {
        match (input.content, input.experience, input.archive_candidate) {
            (Some(content), None, None) => {
                self.retain_memory(auth, key, CaptureInput { content })
                    .await
            }
            (
                None,
                Some(ExperienceSource::Feedback {
                    session_id,
                    improve,
                }),
                None,
            ) => self.admit_improve(auth, key, session_id, improve).await,
            (None, Some(ExperienceSource::Direct(input)), None) => {
                self.retain_experience(auth, key, input).await
            }
            (None, None, Some(selected)) => {
                self.retain_archive_candidate(auth, key, selected).await
            }
            _ => Err(AppError::Invalid(
                "submit exactly one of content, experience or archive_candidate".into(),
            )),
        }
    }

    async fn retain_archive_candidate(
        &self,
        auth: &AuthContext,
        key: &str,
        selected: ArchiveCandidateSelection,
    ) -> Result<Value> {
        if selected.job_id.is_nil() || selected.candidate_id.is_nil() {
            return Err(AppError::Invalid(
                "archive job and candidate must be non-nil".into(),
            ));
        }
        let (mut tx, cached) = self
            .command(
                auth,
                Permission::Write,
                RETAIN_SOURCE_KIND,
                key,
                &json!({"archive_candidate":selected}),
            )
            .await?;
        if !tx.require_archive_job_scope(selected.job_id).await? {
            return Err(AppError::NotFound);
        }
        let extraction = tx.job_view(selected.job_id).await?;
        if extraction["outcome"] != "awaiting_retain" {
            return Err(AppError::NotFound);
        }
        let candidates: Vec<ArchiveMemoryCandidate> =
            decode(extraction["result"]["candidates"].clone())?;
        let candidate = candidates
            .into_iter()
            .find(|item| item.candidate_id == selected.candidate_id)
            .ok_or(AppError::NotFound)?;
        let job = crate::graph::entity_id(&format!(
            "retain-archive-candidate:{}:{}",
            selected.job_id, selected.candidate_id
        ));
        let (asset, source) = match tx.job_row(job).await {
            Ok(existing) => {
                let asset = decode(existing["asset_id"].clone())?;
                let source = decode(existing["source_event_id"].clone())?;
                tx.valid_targets(Some(asset), Some(source)).await?;
                (asset, source)
            }
            Err(StorageError::NotFound) if cached.is_none() => {
                let asset = tx.unnormalized_memory_slot().await?;
                let source = tx
                    .create_event("archive_memory", &candidate.content, None)
                    .await?;
                let (kind, payload) = JobPayload::ArchiveMemorySave {
                    archive_extract_job: selected.job_id,
                    embedding_profile: self.models.profile.clone(),
                }
                .encode()?;
                tx.enqueue(WorkItem {
                    job_id: job,
                    kind: kind.as_str().into(),
                    payload,
                    asset: Some(asset),
                    source: Some(source),
                })
                .await?;
                tx.audit(
                    "memory.archive_candidate_retained",
                    source,
                    json!({"archive_candidate":selected,"asset_id":asset,"job_id":job}),
                )
                .await?;
                (asset, source)
            }
            Err(error) => return Err(error.into()),
        };
        if let Some(receipt) = cached {
            tx.commit().await?;
            return Ok(receipt);
        }
        Self::finish(
            tx,
            json!({"state":"accepted","asset_id":asset,"source_event_id":source,"job_id":job}),
        )
        .await
    }

    async fn retain_experience(
        &self,
        auth: &AuthContext,
        key: &str,
        input: DirectExperienceInput,
    ) -> Result<Value> {
        input
            .validate()
            .map_err(|error| AppError::Invalid(error.into()))?;
        let (mut tx, cached) = self
            .command(
                auth,
                Permission::Write,
                RETAIN_SOURCE_KIND,
                key,
                &serde_json::json!(input),
            )
            .await?;
        tx.require_experience_basis_visible(&input.basis).await?;
        if let Some(receipt) = cached {
            tx.commit().await?;
            return Ok(receipt);
        }
        let candidate = LearningCandidate {
            statement: input.statement,
            why: input.why,
            conditions: input.conditions,
            supports: Vec::new(),
        };
        let (asset, source, job) =
            Self::stage_learning_ingest(&mut tx, self.models.profile.clone()).await?;
        let receipt = tx
            .create_direct_learning(asset, source, job, &candidate, &input.basis)
            .await?;
        Self::finish(tx, receipt).await
    }

    pub(crate) async fn stage_learning_ingest(
        tx: &mut SqliteTx,
        embedding_profile: Option<String>,
    ) -> Result<(Uuid, Uuid, Uuid)> {
        let title = "Conditional learning";
        // The event tracks the source's identity and visibility. Its text is
        // rendered from the immutable candidate in the learning catalog.
        let source = tx.create_event("learning", "", None).await?;
        let asset = tx.insert_private_learning_asset(title).await?;
        let job = Self::enqueue(
            tx,
            JobPayload::Ingest {
                format: "text".into(),
                title: title.into(),
                expected_version: None,
                embedding_profile,
            },
            Some(asset),
            Some(source),
        )
        .await?;
        Ok((asset, source, job))
    }
}
