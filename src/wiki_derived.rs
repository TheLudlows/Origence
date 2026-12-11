//! Opt-in Wiki adapter for the shared publication worker and authority read.
use crate::{
    derived::{
        BuildInput, CheckedUnit, DerivedCompiler, DerivedKind, DerivedLookup, DerivedUnit,
        SourcePassage, SourceProof,
    },
    error::{AppError, Result},
    service::Service,
    storage::hash,
    types::{ApplicabilityLabels, AuthContext, RetrievalComponents, SearchHit, SearchInput},
    wiki_compile::{Passage, WikiPage, WikiScope},
};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    future::Future,
    pin::Pin,
};
use uuid::Uuid;

pub const WIKI_RECIPE: &str = crate::wiki_compile::RECIPE;
const MAX_TOPIC_LOOKUPS: usize = 2;
const MAX_ADDITIONAL_SOURCES: usize = 2;
const PASSAGE_BYTES: usize = 12 * 1024;

/// No constructor or policy automatically registers this compiler.
pub struct WikiCompiler;

fn bounded(source: Vec<SourcePassage>, passages: &mut Vec<SourcePassage>) {
    let mut remaining = PASSAGE_BYTES;
    for mut row in source.into_iter().take(8) {
        if remaining == 0 {
            break;
        }
        let mut end = remaining.min(row.text.len());
        while !row.text.is_char_boundary(end) {
            end -= 1;
        }
        if end == 0 {
            continue;
        }
        row.text.truncate(end);
        remaining -= end;
        // Only an in-memory model view is cropped. The pinned chunk digest
        // stays that of the complete original, and exact ranges are rebuilt.
        passages.push(row);
    }
}

async fn compile(
    service: &Service,
    scope: WikiScope,
    rows: &[SourcePassage],
) -> Result<BTreeMap<String, WikiPage<usize>>> {
    let rows: Vec<_> = rows
        .iter()
        .enumerate()
        .map(|(i, p)| Passage {
            scope,
            current_publication: true,
            pinned: i,
            text: &p.text,
            labels: &p.labels,
        })
        .collect();
    service.models.compile_wiki(scope, &rows).await
}

fn intersect_labels(
    rows: impl IntoIterator<Item = ApplicabilityLabels>,
) -> Option<ApplicabilityLabels> {
    let mut merged: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for labels in rows {
        let map: BTreeMap<String, BTreeSet<String>> =
            serde_json::from_value(serde_json::to_value(labels).ok()?).ok()?;
        for (dimension, values) in map {
            let allowed = merged.entry(dimension).or_insert_with(|| values.clone());
            allowed.retain(|v| values.contains(v));
            if allowed.is_empty() {
                return None;
            }
        }
    }
    serde_json::from_value(json!(merged)).ok()
}

fn units(
    topic_pages: BTreeMap<String, WikiPage<usize>>,
    rows: &[SourcePassage],
    trigger: Uuid,
) -> Result<Vec<DerivedUnit>> {
    let mut out = Vec::new();
    let mut count = 0;
    for (topic, page) in topic_pages {
        for (statement, groups) in page.into_frozen_claims() {
            let mut includes_trigger = false;
            let mut supports = Vec::new();
            let mut qualifiers = Vec::new();
            for group in groups {
                let Some(labels) =
                    intersect_labels(group.iter().map(|c| rows[c.pinned].labels.clone()))
                else {
                    continue;
                };
                let mut proofs = Vec::new();
                for citation in group {
                    let mut proof = rows[citation.pinned].proof.clone();
                    includes_trigger |= proof.asset_id == trigger;
                    proof.start = citation.start;
                    proof.end = citation.end;
                    proof.excerpt_digest = hash(citation.quote.as_bytes());
                    proofs.push(proof);
                }
                supports.push(proofs);
                qualifiers.push(json!({"proofs":hash(serde_json::to_vec(&supports[supports.len()-1]).map_err(anyhow::Error::from)?),"labels":labels}));
            }
            if !includes_trigger || supports.is_empty() {
                continue;
            }
            count += supports.iter().map(Vec::len).sum::<usize>();
            if out.len() == 32 || count > 128 {
                return Err(AppError::Invalid(
                    "wiki manifest exceeds proof budget".into(),
                ));
            }
            out.push(DerivedUnit {
                key: hash(json!([topic, statement]).to_string()),
                text: statement,
                lookup_keys: vec![topic.clone()],
                data: json!({"topic":topic,"alternatives":qualifiers}),
                support_groups: supports,
            });
        }
    }
    Ok(out)
}

impl DerivedCompiler for WikiCompiler {
    fn recipe(&self) -> &'static str {
        WIKI_RECIPE
    }
    fn compile<'a>(
        &'a self,
        s: &'a Service,
        a: &'a AuthContext,
        t: &'a BuildInput,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<DerivedUnit>>> + Send + 'a>> {
        Box::pin(async move {
            if t.kind != DerivedKind::Wiki {
                return Err(AppError::Invalid(
                    "wiki compiler requires wiki draft".into(),
                ));
            }
            let scope = WikiScope {
                workspace_id: a.workspace_id,
                library_id: t.library,
            };
            let mut rows = Vec::new();
            bounded(
                s.derived_input_passages(a, t, t.asset, t.version, t.source_event_id)
                    .await?,
                &mut rows,
            );
            if rows.is_empty() {
                return Ok(Vec::new());
            }
            let draft = compile(s, scope, &rows).await?;
            let mut seen = BTreeSet::from([t.asset]);
            let mut found = 0;
            'topics: for topic in draft.keys().take(MAX_TOPIC_LOOKUPS) {
                let found_raw = Box::pin(s.search(
                    a,
                    SearchInput {
                        applicability_labels: Default::default(),
                        components: RetrievalComponents {
                            summaries: false,
                            graph: false,
                        },
                        memory_identity: None,
                        knowledge_base_id: Some(t.library),
                        query: topic.to_owned(),
                        limit: 8,
                        mode: "keyword".into(),
                        allow_partial: false,
                    },
                ))
                .await?;
                let hits: Vec<SearchHit> = serde_json::from_value(found_raw["hits"].clone())
                    .map_err(anyhow::Error::from)?;
                for hit in hits {
                    if !seen.insert(hit.asset_id) {
                        continue;
                    }
                    let originals = s
                        .derived_input_passages(
                            a,
                            t,
                            hit.asset_id,
                            hit.version,
                            hit.source_event_id,
                        )
                        .await;
                    let originals = match originals {
                        Ok(rows) => rows,
                        Err(AppError::NotFound) => continue, // This asset may predate opt-in.
                        Err(e) => return Err(e),
                    };
                    // Retain only the matched chunk, not the whole related document.
                    bounded(
                        originals
                            .into_iter()
                            .filter(|p| p.proof.chunk_id == hit.chunk_id)
                            .collect(),
                        &mut rows,
                    );
                    found += 1;
                    if found == MAX_ADDITIONAL_SOURCES {
                        break 'topics;
                    }
                }
            }
            let pages = if found > 0 {
                compile(s, scope, &rows).await?
            } else {
                draft
            };
            units(pages, &rows, t.asset)
        })
    }
}

#[derive(Debug, Serialize)]
pub struct WikiClaim {
    pub claim_id: String,
    pub generation: Uuid,
    pub statement: String,
    pub applicability_labels: ApplicabilityLabels,
    pub sources: Vec<(SourceProof, String)>,
}
#[derive(Debug, Serialize)]
pub struct WikiTopic {
    pub topic: String,
    /// A bounded navigation result is not a full review of the topic.
    pub coverage: &'static str,
    pub claims: Vec<WikiClaim>,
}

fn verified_labels(
    unit: &CheckedUnit,
    filter: &ApplicabilityLabels,
) -> Result<Option<ApplicabilityLabels>> {
    let proofs: Vec<_> = unit.sources.iter().map(|(proof, _)| proof).collect();
    let digest = hash(serde_json::to_vec(&proofs).map_err(anyhow::Error::from)?);
    let Some(selected) = unit.data["alternatives"].as_array().and_then(|entries| {
        entries
            .iter()
            .find(|entry| entry["proofs"].as_str() == Some(digest.as_str()))
    }) else {
        return Ok(None);
    };
    let labels: ApplicabilityLabels =
        serde_json::from_value(selected["labels"].clone()).map_err(anyhow::Error::from)?;
    Ok(labels.matches_filter(filter).then_some(labels))
}

impl Service {
    /// Bounded topic navigation. Only names backed by a deliverable claim are disclosed.
    pub async fn wiki_topics(
        &self,
        auth: &AuthContext,
        library: Uuid,
        prefix: &str,
        labels: &ApplicabilityLabels,
    ) -> Result<BTreeSet<String>> {
        if prefix.len() > 256 || prefix.chars().any(char::is_control) {
            return Err(AppError::Invalid("invalid Wiki topic prefix".into()));
        }
        let units = self
            .checked_derived_candidates(
                auth,
                library,
                DerivedKind::Wiki,
                DerivedLookup::WikiTopicPrefix(prefix),
                labels,
                32,
            )
            .await?;
        let mut names = BTreeSet::new();
        for unit in units {
            if let Some(topic) = unit.data["topic"].as_str()
                && topic.starts_with(prefix)
                && verified_labels(&unit, labels)?.is_some()
            {
                names.insert(topic.to_owned());
            }
        }
        Ok(names)
    }

    /// Exact topic navigation for explicit Wiki callers only. AnySeek's raw
    /// retrieval is kept separate. Never copies the unchecked model page body.
    pub async fn wiki_topic(
        &self,
        a: &AuthContext,
        library: Uuid,
        topic: &str,
        labels: &ApplicabilityLabels,
        limit: usize,
    ) -> Result<WikiTopic> {
        let units = self
            .derived_evidence(
                a,
                library,
                DerivedKind::Wiki,
                &[topic.to_owned()],
                labels,
                limit,
            )
            .await?;
        let mut seen = BTreeSet::new();
        let mut claims = Vec::new();
        for u in units {
            if u.data.get("topic").and_then(Value::as_str) != Some(topic) || seen.contains(&u.key) {
                continue;
            }
            let Some(applicability_labels) = verified_labels(&u, labels)? else {
                continue;
            };
            seen.insert(u.key.clone());
            claims.push(WikiClaim {
                claim_id: u.key,
                generation: u.generation,
                statement: u.text,
                applicability_labels,
                sources: u.sources,
            });
        }
        let coverage = if claims.is_empty() {
            "no_verified_claims"
        } else {
            "bounded_topic_candidates"
        };
        Ok(WikiTopic {
            topic: topic.to_owned(),
            coverage,
            claims,
        })
    }
}
