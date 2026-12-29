//! Independent, current-only recall for the evidence bundle.
//!
//! These routes deliberately use original chunks only. Query embedding is
//! prepared once, then shared by every enabled document route. No summary,
//! graph, publication or background work is introduced here.

use std::collections::HashMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::{
    error::{AppError, Result},
    evidence::EvidenceInput,
    learning::{ExperiencePublication, SupportField},
    memory_identity::MemoryIdentity,
    parsing,
    service::{Service, scope},
    session::ArchivedEvidence,
    storage::sqlite::{
        SqliteTx,
        retrieval::{NativePublicationProof, NativeRankedCandidate},
    },
    storage::{DomainTx, FullTextQuery, Permission, VectorQuery},
    types::{AuthContext, SearchHit},
};

/// Separate candidate pools, never a label applied after a shared top-k.
#[derive(
    Clone, Copy, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq, Hash, PartialOrd, Ord,
)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ContextRoute {
    Memory,
    Knowledge,
    Learning,
}

pub(crate) const CONTEXT_CANDIDATE_LIMIT: usize = 100;

/// One query embedding and one explicit fallback decision for all routes.
pub(crate) struct ContextQuery {
    pub applicability_labels: crate::types::ApplicabilityLabels,
    pub terms: String,
    pub requested_mode: String,
    pub effective_mode: String,
    pub warnings: Vec<String>,
    pub(crate) embedding: Option<Vec<f32>>,
}

/// Reader-safe support metadata. Archived question/answer and verbatim quotes
/// are intentionally absent; raw session material requires Write permission.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ContextLearningSupport {
    pub turn_id: Uuid,
    pub field: SupportField,
    pub byte_start: usize,
    pub byte_end: usize,
    pub feedback_id: Uuid,
    pub principal_id: Uuid,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ContextLearning {
    pub learning_id: Uuid,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub improve_id: Option<Uuid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_id: Option<Uuid>,
    pub statement: String,
    pub why: String,
    pub conditions: Vec<String>,
    pub supports: Vec<ContextLearningSupport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publication: Option<ExperiencePublication>,
}

#[derive(Clone, Debug)]
pub(crate) struct ContextCandidate {
    pub route: ContextRoute,
    pub hit: SearchHit,
    pub version_root_source_event_id: Uuid,
    pub source_version: i32,
    pub learning: Option<ContextLearning>,
    pub retrieval_routes: Vec<String>,
    /// Only deterministic S2 single-valued assertions/conflicts qualify.
    pub single_valued: bool,
    pub semantic_identity: Option<MemoryIdentity>,
    pub semantic_value: Option<Value>,
}

pub(crate) struct ContextCandidateResult {
    pub candidates: Vec<ContextCandidate>,
    pub knowledge_limited: bool,
    pub ranked_native: Vec<NativeRankedCandidate>,
}

impl SqliteTx {
    /// Rebuild the candidate and verify its native content against the final
    /// relational snapshot. Callers must also verify the ranking participants.
    pub(crate) async fn refresh_context_candidate(
        &mut self,
        candidate: ContextCandidate,
        identity: Option<&MemoryIdentity>,
    ) -> Result<ContextCandidate> {
        let mut fresh = self
            .context_candidate(candidate.hit.chunk_id, candidate.route, identity)
            .await?
            .ok_or_else(|| AppError::Conflict("native context candidate route changed".into()))?;
        self.verify_content_hits(std::slice::from_ref(&candidate.hit))
            .await?;
        fresh.hit.score = candidate.hit.score;
        fresh.hit.content = candidate.hit.content;
        // The caller revalidated these tags in this same snapshot against
        // the asset, version, and source proved by verify_content_hits.
        fresh.hit.applicability_labels = candidate.hit.applicability_labels;
        fresh.retrieval_routes = candidate.retrieval_routes;
        Ok(fresh)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ContextSessionTurn {
    pub session_id: Uuid,
    pub turn_id: Uuid,
    pub source_event_id: Uuid,
    pub question: String,
    pub answer: String,
    pub evidence: Vec<ArchivedEvidence>,
    pub evidence_use: crate::session::EvidenceUse,
    pub created_at: i64,
    pub score: f64,
    pub retrieval_routes: Vec<String>,
}

impl Service {
    pub(crate) async fn prepare_context_query(
        &self,
        auth: &AuthContext,
        input: &mut EvidenceInput,
    ) -> Result<(ContextQuery, Permission)> {
        let permission = input
            .prepare_routes()
            .map_err(|reason| AppError::Invalid(reason.into()))?;
        // A forbidden raw-session request fails before any model/native IO.
        let mut preflight = self.read(auth, permission).await?;
        preflight
            .require_knowledge_base(input.knowledge_base_id)
            .await?;
        if let Some(session) = input.session_id {
            preflight.require_private_session(session).await?;
        }
        preflight.rollback().await?;
        let mut prepared = ContextQuery {
            applicability_labels: input.applicability_labels.clone(),
            terms: parsing::lexical(&input.query),
            requested_mode: input.mode.clone(),
            effective_mode: input.mode.clone(),
            warnings: Vec::new(),
            embedding: None,
        };
        if input.mode != "keyword" {
            let embedding = self
                .models
                .embed_observed(&input.query, |provider_reported_prompt_tokens| {
                    if let Some(profile) = &self.models.profile {
                        crate::retrieval_diagnostics::record_context_query_embedding(
                            crate::retrieval_diagnostics::ContextQueryEmbedding {
                                model_config_sha256: crate::storage::hash(profile),
                                provider_reported_prompt_tokens,
                            },
                        );
                    }
                })
                .await;
            match embedding {
                Ok(embedding) => prepared.embedding = Some(embedding),
                Err(_) if input.allow_partial => {
                    prepared.effective_mode = "keyword".into();
                    prepared
                        .warnings
                        .push("embedding unavailable; used keyword retrieval".into());
                }
                Err(error) => return Err(error),
            }
        }
        Ok((prepared, permission))
    }

    pub(crate) async fn context_candidates(
        &self,
        auth: &AuthContext,
        query: &ContextQuery,
        route: ContextRoute,
        input: &EvidenceInput,
        limit: usize,
    ) -> Result<ContextCandidateResult> {
        let search = async |terms: &str| {
            self.rank_context_candidates(auth, query, route, input, limit, terms)
                .await
        };
        let first = search(&query.terms).await?;
        // No retry on errors, partial delivery, or an exhausted candidate budget.
        if route == ContextRoute::Knowledge
            && query.requested_mode == "keyword"
            && first.ranked_native.is_empty()
            && let Some(terms) = question_terms(&input.query)
        {
            let mut second = search(&terms).await?;
            for item in &mut second.candidates {
                item.retrieval_routes = vec!["keyword_question".into()];
            }
            return Ok(second);
        }
        Ok(first)
    }

    async fn rank_context_candidates(
        &self,
        auth: &AuthContext,
        query: &ContextQuery,
        route: ContextRoute,
        input: &EvidenceInput,
        limit: usize,
        terms: &str,
    ) -> Result<ContextCandidateResult> {
        let knowledge_base_id = input
            .knowledge_base_id
            .filter(|_| route == ContextRoute::Knowledge);
        if !(1..=CONTEXT_CANDIDATE_LIMIT).contains(&limit) {
            return Err(AppError::Invalid("context candidate limit invalid".into()));
        }
        // A requested exact identity narrows only the Memory route.
        let identity = input
            .memory_identity
            .as_ref()
            .filter(|_| route == ContextRoute::Memory);
        if let Some(identity) = identity {
            identity
                .validate()
                .map_err(|_| AppError::Invalid("invalid memory identity filter".into()))?;
        }
        let mut tx = self.read(auth, Permission::Read).await?;
        let profile = self.models.profile.as_deref().unwrap_or("");
        let vector_dimension = query.embedding.as_ref().map_or(0, Vec::len);
        let mut eligible = Vec::new();
        if let Some(vector) = &query.embedding {
            for generation in tx.vector_generations(profile, vector.len()).await? {
                let mut ids = tx
                    .context_vector_candidates(
                        profile,
                        vector.len(),
                        generation,
                        route,
                        identity,
                        knowledge_base_id,
                    )
                    .await?;
                tx.restrict_knowledge_labels(&mut ids, &query.applicability_labels)
                    .await?;
                let sources = tx.native_candidate_sources(&ids).await?;
                eligible.push((generation, ids, sources));
            }
        }
        let mut full_text_eligible = Vec::new();
        if query.effective_mode != "vector" && !terms.is_empty() {
            for generation in tx.full_text_generations().await? {
                let mut ids = tx
                    .context_full_text_candidates(generation, route, identity, knowledge_base_id)
                    .await?;
                tx.restrict_knowledge_labels(&mut ids, &query.applicability_labels)
                    .await?;
                let sources = tx.native_candidate_sources(&ids).await?;
                full_text_eligible.push((generation, ids, sources));
            }
        }
        tx.commit().await?;
        let mut full_text_hits = Vec::new();
        for (generation, ids, sources) in full_text_eligible {
            if ids.is_empty() {
                continue;
            }
            for hit in self
                .engine
                .vector()
                .search_full_text_authorized(
                    FullTextQuery {
                        scope: scope(auth),
                        artifact_ids: Some(ids),
                        generation,
                        search_terms: terms.to_owned(),
                        limit: CONTEXT_CANDIDATE_LIMIT,
                    },
                    &sources,
                )
                .await?
            {
                full_text_hits.push((generation, hit));
            }
        }

        let mut native_hits = Vec::new();
        if let Some(vector) = &query.embedding {
            for (generation, ids, sources) in eligible {
                if !ids.is_empty() {
                    for hit in self
                        .engine
                        .vector()
                        .search_authorized(
                            VectorQuery {
                                scope: scope(auth),
                                artifact_ids: Some(ids),
                                profile: profile.into(),
                                dimension: vector.len(),
                                generation,
                                embedding: vector.clone(),
                                limit: CONTEXT_CANDIDATE_LIMIT,
                            },
                            &sources,
                        )
                        .await?
                    {
                        native_hits.push((generation, hit));
                    }
                }
            }
        }

        // Native IO is never authority. Re-read in a fresh authorized snapshot
        // and reject stale, cross-route or newly withdrawn candidates.
        let mut tx = self.read(auth, Permission::Read).await?;
        let mut branches = Vec::new();
        let mut ranked_native = Vec::new();
        if query.effective_mode != "vector" {
            let mut keyword = Vec::new();
            let mut seen = HashMap::new();
            for (generation, native) in full_text_hits {
                let candidate = tx
                    .full_text_hit(native.id, native.source, generation)
                    .await?;
                if let Some(mut hit) =
                    crate::retrieval::live_native_candidate(&mut tx, native.id, candidate).await?
                {
                    if !tx.context_route_matches(hit.asset_id, route).await?
                        || !tx.context_identity_matches(&hit, identity).await?
                    {
                        return Err(AppError::Conflict(
                            "native context candidate route changed".into(),
                        ));
                    }
                    if !crate::retrieval::unique_native(
                        &mut seen,
                        native.id,
                        generation,
                        native.source,
                        native.score,
                    )? {
                        continue;
                    }
                    hit.score = f64::from(native.score);
                    ranked_native.push(NativeRankedCandidate {
                        hit: hit.clone(),
                        proof: NativePublicationProof::FullText {
                            source: native.source,
                            generation,
                        },
                    });
                    keyword.push(hit);
                }
            }
            crate::retrieval::rank::prepare_branch(&mut keyword, CONTEXT_CANDIDATE_LIMIT);
            branches.push(("keyword", keyword));
        }
        if query.effective_mode != "keyword" {
            let mut vectors = Vec::new();
            let mut seen = HashMap::new();
            for (generation, native) in native_hits {
                let candidate = tx
                    .vector_hit_exact(
                        native.id,
                        native.source,
                        profile,
                        vector_dimension,
                        generation,
                    )
                    .await?;
                if let Some(mut hit) =
                    crate::retrieval::live_native_candidate(&mut tx, native.id, candidate).await?
                {
                    if !tx.context_route_matches(hit.asset_id, route).await?
                        || !tx.context_identity_matches(&hit, identity).await?
                    {
                        return Err(AppError::Conflict(
                            "native context candidate route changed".into(),
                        ));
                    }
                    if !crate::retrieval::unique_native(
                        &mut seen,
                        native.id,
                        generation,
                        native.source,
                        native.score,
                    )? {
                        continue;
                    }
                    hit.score = native.score as f64;
                    ranked_native.push(NativeRankedCandidate {
                        hit: hit.clone(),
                        proof: NativePublicationProof::Vector {
                            source: native.source,
                            generation,
                            profile: profile.into(),
                            dimension: vector_dimension,
                        },
                    });
                    vectors.push(hit);
                }
            }
            crate::retrieval::rank::prepare_branch(&mut vectors, CONTEXT_CANDIDATE_LIMIT);
            branches.push(("vector", vectors));
        }
        let full_branch = branches
            .iter()
            .any(|(_, hits)| hits.len() == CONTEXT_CANDIDATE_LIMIT);
        let mut fused = fuse_context_branches(branches, query.effective_mode == "hybrid");
        let knowledge_limited =
            route == ContextRoute::Knowledge && (full_branch || fused.len() > limit);
        if route == ContextRoute::Knowledge && fused.len() > limit {
            // Reserve the entire recalled revision on its first hit, in rank order.
            // A skipped revision leaves its slots available for independent sources.
            let mut sizes = HashMap::new();
            for (hit, _) in &fused {
                *sizes.entry((hit.asset_id, hit.version)).or_insert(0) += 1;
            }
            let mut remaining = limit;
            let mut selected = HashMap::new();
            fused.retain(|(hit, _)| {
                let revision = (hit.asset_id, hit.version);
                *selected.entry(revision).or_insert_with(|| {
                    let Some(rest) = remaining.checked_sub(sizes[&revision]) else {
                        return false;
                    };
                    remaining = rest;
                    true
                })
            });
        }
        let mut candidates = Vec::new();
        // Keep all native rank proofs for the caller. Only selected chunks need content reads.
        for (hit, origins) in fused {
            if let Some(mut candidate) = tx.context_candidate(hit.chunk_id, route, identity).await?
            {
                candidate.hit.score = hit.score;
                candidate.retrieval_routes = origins;
                candidates.push(candidate);
                if candidates.len() == limit {
                    break;
                }
            } else {
                return Err(AppError::Conflict(
                    "native context candidate route changed".into(),
                ));
            }
        }
        tx.commit().await?;
        let references: Vec<_> = candidates
            .iter()
            .map(|candidate| crate::storage::ChunkRef {
                id: candidate.hit.chunk_id,
                content_hash: candidate.hit.content_hash.clone(),
                locator: candidate.hit.locator.clone(),
            })
            .collect();
        for (candidate, chunk) in candidates.iter_mut().zip(
            self.read_ranked_chunk_content(scope(auth), &references, &ranked_native)
                .await?,
        ) {
            candidate.hit.content = chunk.content;
        }
        Ok(ContextCandidateResult {
            candidates,
            knowledge_limited,
            ranked_native,
        })
    }
}

/// Only strip an anchored question frame. Keep every qualifier in the body,
/// including dates, environments and negative terms. Never infer a route.
fn question_terms(raw: &str) -> Option<String> {
    let question = raw
        .trim()
        .strip_suffix(['?', '？'])?
        .trim()
        .to_ascii_lowercase();
    let body = question
        .strip_prefix("what is ")
        .or_else(|| question.strip_prefix("what are "))
        .or_else(|| question.strip_suffix("是什么"))
        .or_else(|| question.strip_suffix("是多少"))?;
    let terms = parsing::lexical(body);
    (!terms.is_empty()).then_some(terms)
}

fn hit_order(a: &SearchHit, b: &SearchHit) -> std::cmp::Ordering {
    b.score
        .total_cmp(&a.score)
        .then(a.chunk_id.cmp(&b.chunk_id))
}

fn fuse_context_branches(
    branches: Vec<(&str, Vec<SearchHit>)>,
    hybrid: bool,
) -> Vec<(SearchHit, Vec<String>)> {
    let mut merged: HashMap<Uuid, (SearchHit, Vec<String>)> = HashMap::new();
    for (origin, mut branch) in branches {
        crate::retrieval::rank::prepare_branch(&mut branch, CONTEXT_CANDIDATE_LIMIT);
        for (rank, mut hit) in branch.into_iter().enumerate() {
            if hybrid {
                hit.score = 1.0 / (60.0 + rank as f64 + 1.0);
            }
            merged
                .entry(hit.chunk_id)
                .and_modify(|(old, origins)| {
                    old.score += hit.score;
                    origins.push(origin.into());
                })
                .or_insert((hit, vec![origin.into()]));
        }
    }
    let mut hits: Vec<_> = merged.into_values().collect();
    hits.sort_by(|a, b| hit_order(&a.0, &b.0));
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn hit(id: u128, content: &str) -> SearchHit {
        SearchHit {
            applicability_labels: Default::default(),
            content_hash: String::new(),
            asset_id: Uuid::from_u128(id + 100),
            version: 1,
            chunk_id: Uuid::from_u128(id),
            kind: "memory".into(),
            title: String::new(),
            content: content.into(),
            locator: json!({}),
            source_event_id: Uuid::from_u128(id + 200),
            score: 1.0,
            identity: None,
        }
    }

    #[test]
    fn fusion_keeps_distinct_evidence_and_records_both_origins() {
        let first = hit(1, "enabled");
        let opposite = hit(2, "disabled");
        let fused = fuse_context_branches(
            vec![
                ("keyword", vec![first.clone(), opposite]),
                ("vector", vec![first]),
            ],
            true,
        );
        assert_eq!(fused.len(), 2);
        assert_eq!(fused[0].0.chunk_id, Uuid::from_u128(1));
        assert_eq!(fused[0].1, ["keyword", "vector"]);
        assert_eq!(fused[1].0.content, "disabled");
    }
}
