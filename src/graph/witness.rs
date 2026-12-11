//! Scoped one-hop evidence. SQLite/AnySeek source checks belong to the shared
//! derived lifecycle. This adapter never manufactures an edge from endpoints.
use crate::{
    derived::{BuildInput, CheckedUnit, DerivedCompiler, DerivedKind, DerivedUnit, SourceProof},
    error::{AppError, Result},
    evidence::{EvidenceItem, EvidenceProvenance, EvidenceRoute},
    service::Service,
    storage::hash,
    types::{ApplicabilityLabels, AuthContext},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    future::Future,
    pin::Pin,
};
use uuid::Uuid;

const PREFIX: &str = "@relation ";
pub(crate) const DECLARED_ONE_HOP_RECIPE: &str = "declared-one-hop-v1";

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Endpoint {
    pub id: String,
    pub name: String,
    pub kind: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edge {
    pub from: Endpoint,
    pub predicate: String,
    pub to: Endpoint,
}

fn token(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
}

fn key(s: &str) -> String {
    s.trim().to_lowercase()
}

impl Edge {
    fn valid(&self) -> bool {
        token(&self.predicate)
            && [&self.from, &self.to].iter().all(|e| {
                token(&e.id)
                    && token(&e.kind)
                    && !key(&e.name).is_empty()
                    && key(&e.name).len() <= 256
                    && !e.name.chars().any(char::is_control)
            })
            && (self.from.id != self.to.id || self.from == self.to)
    }

    fn unit_key(&self) -> String {
        hash(
            json!([
                self.from.kind,
                self.from.id,
                self.predicate,
                self.to.kind,
                self.to.id
            ])
            .to_string(),
        )
    }

    /// A trusted compiler must set these from independently verified structured
    /// declarations; display names alone never define an identity.
    pub fn checked_manifest_unit(
        &self,
        support_groups: Vec<Vec<SourceProof>>,
    ) -> Option<DerivedUnit> {
        if !self.valid() || support_groups.is_empty() {
            return None;
        }
        let lookup_keys = [&self.from, &self.to]
            .into_iter()
            .map(|endpoint| key(&endpoint.name))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        Some(DerivedUnit {
            key: self.unit_key(),
            text: format!("{} —{}→ {}", self.from.name, self.predicate, self.to.name),
            lookup_keys,
            data: json!(self),
            support_groups,
        })
    }
}

/// Declaration compiler for bounded isolated workloads. No inference,
/// model call, cross-asset join, or new storage service.
#[derive(Default)]
pub struct DeclaredOneHop;

impl DerivedCompiler for DeclaredOneHop {
    fn recipe(&self) -> &'static str {
        DECLARED_ONE_HOP_RECIPE
    }

    fn compile<'a>(
        &'a self,
        service: &'a Service,
        auth: &'a AuthContext,
        input: &'a BuildInput,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<DerivedUnit>>> + Send + 'a>> {
        Box::pin(async move {
            let passages = service
                .derived_input_passages(
                    auth,
                    input,
                    input.asset,
                    input.version,
                    input.source_event_id,
                )
                .await?;
            let mut units = BTreeMap::new();
            for passage in passages {
                let mut start = 0;
                for line in passage.text.split_inclusive('\n') {
                    let end = start + line.len();
                    let quote = line.trim_end_matches(['\r', '\n']);
                    if let Some(encoded) = quote.strip_prefix(PREFIX)
                        && encoded.len() <= 2048
                        && let Ok(edge) = serde_json::from_str::<Edge>(encoded)
                    {
                        let mut proof = passage.proof.clone();
                        proof.start = start;
                        proof.end = start + quote.len();
                        proof.excerpt_digest = hash(quote);
                        if let Some(unit) = edge.checked_manifest_unit(vec![vec![proof]]) {
                            if units
                                .get(&unit.key)
                                .is_some_and(|old: &DerivedUnit| old.data != unit.data)
                            {
                                return Err(AppError::Invalid(
                                    "ambiguous declaration for one graph identity".into(),
                                ));
                            }
                            units.entry(unit.key.clone()).or_insert(unit);
                            if units.len() > 32 {
                                return Err(AppError::Invalid(
                                    "graph declaration count exceeds bound".into(),
                                ));
                            }
                        }
                    }
                    start = end;
                }
            }
            Ok(units.into_values().collect())
        })
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct RelationWitness {
    pub edge: Edge,
    pub generation: Uuid,
    pub sources: Vec<(SourceProof, String)>,
}

impl Service {
    /// Read up to four one-hop relations and their verified original citations.
    pub async fn graph_one_hop(
        &self,
        auth: &AuthContext,
        library: Uuid,
        query: &str,
        labels: &ApplicabilityLabels,
    ) -> Result<Vec<RelationWitness>> {
        let terms = key(query);
        // Full display-name match plus a bounded set of exact word matches.
        // Neighbor endpoints are never used as follow-up lookup keys.
        let keys = std::iter::once(terms.as_str())
            .chain(terms.split(|c: char| !c.is_alphanumeric() && !matches!(c, '-' | '_')))
            .filter(|s| !s.is_empty() && s.len() <= 256)
            .take(8)
            .map(str::to_owned)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        let checked = match self
            .derived_evidence(auth, library, DerivedKind::Graph, &keys, labels, 16)
            .await
        {
            Ok(v) => v,
            Err(AppError::Unavailable(_) | AppError::RetryableUnavailable(_)) => {
                return Ok(Vec::new());
            }
            Err(e) => return Err(e),
        };
        // Do not suppress a namesake merely because it fell after the returned
        // window. A filled inspection window is not reliable disambiguation.
        if checked.len() == 16 {
            return Ok(Vec::new());
        }
        Ok(select_edges(checked, &keys).into_iter().take(4).collect())
    }

    pub(crate) async fn graph_resolve_blocks(
        &self,
        auth: &AuthContext,
        library: Uuid,
        query: &str,
        labels: &ApplicabilityLabels,
        budget: usize,
    ) -> Result<(String, Vec<Value>)> {
        let mut body = String::new();
        let mut sources = Vec::new();
        for witness in self
            .graph_one_hop(auth, library, query, labels)
            .await?
            .into_iter()
        {
            let marker = format!("[relation:{}]", witness.edge.unit_key());
            let block = format!("{marker} {}\n\n", json!(witness));
            if block.len() <= budget.saturating_sub(body.len()) {
                body.push_str(&block);
                sources
                    .push(json!({"citation":marker,"type":"one_hop_relation","relation":witness}));
            }
        }
        Ok((body, sources))
    }

    pub(crate) async fn graph_bundle_items(
        &self,
        auth: &AuthContext,
        library: Uuid,
        query: &str,
        labels: &ApplicabilityLabels,
        limit: usize,
    ) -> Result<Vec<EvidenceItem>> {
        Ok(self
            .graph_one_hop(auth, library, query, labels)
            .await?
            .into_iter()
            .take(limit)
            .map(|w| {
                let id = w.edge.unit_key();
                let title = format!(
                    "{} —{}→ {}",
                    w.edge.from.name, w.edge.predicate, w.edge.to.name
                );
                // Raw excerpts are JSON-escaped, and are delivered alongside,
                // not instead of, their original locators in the same item.
                let content =
                    json!(w.sources.iter().map(|(_, quote)| quote).collect::<Vec<_>>()).to_string();
                EvidenceItem {
                    applicability_labels: Default::default(),
                    evidence_id: format!("relation:{id}"),
                    route: EvidenceRoute::Knowledge,
                    retrieval_routes: vec!["one_hop_graph".into()],
                    title,
                    content,
                    provenance: EvidenceProvenance::OneHopRelation {
                        edge: json!(w.edge),
                        generation: w.generation,
                        sources: json!(w.sources.into_iter().map(|(p, _)| p).collect::<Vec<_>>()),
                    },
                    identity: None,
                    normalization_status: "not_applicable".into(),
                    semantic_status: None,
                    semantic_value: None,
                    conditions: Vec::new(),
                    learning: None,
                    applicability: "checked_current_approved_source_filter".into(),
                    score: 0.,
                    score_kind: "direct_relation_not_ranked".into(),
                    conflict_id: None,
                    archive_roundtrip: "cite_original_support_chunks".into(),
                    single_valued: false,
                }
            })
            .collect())
    }
}

fn select_edges(checked: Vec<CheckedUnit>, keys: &[String]) -> Vec<RelationWitness> {
    let mut matches = BTreeMap::<String, BTreeSet<(String, String)>>::new();
    let mut candidates = Vec::new();
    for unit in checked {
        let Ok(edge) = serde_json::from_value::<Edge>(unit.data) else {
            continue;
        };
        if !edge.valid() || unit.key != edge.unit_key() || unit.sources.is_empty() {
            continue;
        }
        let exact: Vec<_> = [&edge.from, &edge.to]
            .into_iter()
            .filter_map(|endpoint| {
                let name = key(&endpoint.name);
                if !keys.contains(&name) {
                    return None;
                }
                matches
                    .entry(name.clone())
                    .or_default()
                    .insert((endpoint.kind.clone(), endpoint.id.clone()));
                Some(name)
            })
            .collect();
        if !exact.is_empty() {
            candidates.push((
                unit.key,
                exact,
                RelationWitness {
                    edge,
                    generation: unit.generation,
                    sources: unit.sources,
                },
            ));
        }
    }
    let mut emitted = BTreeSet::new();
    candidates
        .into_iter()
        .filter_map(|(id, seeds, w)| {
            (seeds.iter().all(|s| matches[s].len() == 1) && emitted.insert(id)).then_some(w)
        })
        .collect()
}
