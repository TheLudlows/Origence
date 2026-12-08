//! Exact source spans for one-hop relation evidence. A projection is not an
//! authorization: the caller supplies only hydrated, currently readable hits
//! from the selected library, checked in the final authority snapshot.
use super::{entity_id, relation_id};
use crate::{storage::hash, types::SearchHit};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

/// Byte offsets are local to the immutable chunk, including for paginated PDF.
/// The chunk's original locator is kept separately; it is never rewritten.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RelationSupport {
    pub asset_id: Uuid,
    pub version: i32,
    pub source_event_id: Uuid,
    pub chunk_id: Uuid,
    pub locator: Value,
    pub start: usize,
    pub end: usize,
    pub chunk_sha256: String,
    pub quote_sha256: String,
}

/// An edge must come from an actual directed candidate. Endpoints are not
/// interchangeable and neither a path nor entity-name co-occurrence is an edge.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DirectedRelation<'a> {
    pub library_id: Uuid,
    pub relation_id: Uuid,
    pub from: &'a str,
    pub predicate: &'a str,
    pub to: &'a str,
}

#[derive(Clone, Debug, Serialize)]
pub struct CitedQuote<'a> {
    #[serde(flatten)]
    pub source: &'a RelationSupport,
    pub quote: &'a str,
}

#[derive(Clone, Debug, Serialize)]
pub struct RelationEvidence<'a> {
    edge: DirectedRelation<'a>,
    witnesses: Vec<CitedQuote<'a>>,
}

impl RelationSupport {
    /// Build-time only. This freezes *where* an independently grounded claim
    /// was supported; merely finding these bytes does not prove its semantics.
    pub fn pin(hit: &SearchHit, start: usize, end: usize) -> Option<Self> {
        let quote = hit.content.get(start..end)?;
        if hit.kind != "knowledge" || quote.trim().is_empty() {
            return None;
        }
        Some(Self {
            asset_id: hit.asset_id,
            version: hit.version,
            source_event_id: hit.source_event_id,
            chunk_id: hit.chunk_id,
            locator: hit.locator.clone(),
            start,
            end,
            chunk_sha256: hash(&hit.content),
            quote_sha256: hash(quote),
        })
    }

    fn check<'a>(&'a self, hit: &'a SearchHit) -> Option<CitedQuote<'a>> {
        if hit.kind != "knowledge"
            || (hit.asset_id, hit.version, hit.source_event_id, hit.chunk_id)
                != (
                    self.asset_id,
                    self.version,
                    self.source_event_id,
                    self.chunk_id,
                )
            || hit.locator != self.locator
            || hash(&hit.content) != self.chunk_sha256
        {
            return None;
        }
        let quote = hit.content.get(self.start..self.end)?;
        (!quote.trim().is_empty() && hash(quote) == self.quote_sha256).then_some(CitedQuote {
            source: self,
            quote,
        })
    }
}

impl<'a> DirectedRelation<'a> {
    /// Check exactly one support group. The caller may try a separately
    /// sufficient group, but never mix surviving fragments of partial groups.
    pub fn prove(
        self,
        selected_library: Uuid,
        direct_seed: (Uuid, &RelationSupport),
        supports: &'a [RelationSupport],
        current_authorized_hits: &'a [SearchHit],
    ) -> Option<RelationEvidence<'a>> {
        if self.library_id != selected_library || supports.is_empty() || supports.len() > 20 {
            return None;
        }
        let (from, to) = (entity_id(self.from), entity_id(self.to));
        // A normalized name hash from another document is not an identity proof.
        // The queried seed must itself have a binding in this complete support group.
        if !supports.contains(direct_seed.1)
            || (direct_seed.0 != from && direct_seed.0 != to)
            || relation_id(from, self.predicate, to) != self.relation_id
            || [self.from, self.predicate, self.to]
                .iter()
                .any(|s| s.trim().is_empty() || s.len() > 256 || s.chars().any(char::is_control))
        {
            return None;
        }
        let witnesses = supports
            .iter()
            .map(|s| {
                let hit = current_authorized_hits
                    .iter()
                    .find(|h| h.chunk_id == s.chunk_id)?;
                s.check(hit)
            })
            .collect::<Option<Vec<_>>>()?;
        Some(RelationEvidence {
            edge: self,
            witnesses,
        })
    }
}

impl RelationEvidence<'_> {
    /// A body block includes direction, predicate, exact source locations and
    /// all original quotations. Do not emit metadata when the body cannot fit.
    pub fn render(&self, budget_bytes: usize) -> Option<String> {
        let serialized = serde_json::to_string(self).ok()?;
        let text = format!("[relation:{}] {}\n", self.edge.relation_id, serialized);
        (text.len() <= budget_bytes).then_some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn hit(i: u128, content: &str) -> SearchHit {
        serde_json::from_value(json!({
            "asset_id":Uuid::from_u128(i),"chunk_id":Uuid::from_u128(i+10),
            "source_event_id":Uuid::from_u128(i+20),"version":1,"kind":"knowledge",
            "title":"Manual","content":content,"locator":{"page":2,"byte_start":19},"score":1.
        }))
        .unwrap()
    }

    #[test]
    fn all_required_quotes_direction_and_citations_share_one_utf8_budget() {
        let fixture: Value =
            serde_json::from_str(include_str!("../../tests/fixtures/graph/one-hop.json")).unwrap();
        let documents = fixture["documents"].as_array().unwrap();
        let route = hit(1, documents[0]["v1"].as_str().unwrap());
        let identity = hit(2, documents[1]["v1"].as_str().unwrap());
        let raw = [route, identity];
        let quotes = [
            "Atlas routes_to Birch.",
            "Atlas is the service registered as AT-17.",
        ];
        let refs = raw
            .iter()
            .zip(quotes)
            .map(|(h, q)| {
                let start = h.content.find(q).unwrap();
                RelationSupport::pin(h, start, start + q.len()).unwrap()
            })
            .collect::<Vec<_>>();
        let library = Uuid::from_u128(33);
        let rel = DirectedRelation {
            library_id: library,
            relation_id: relation_id(entity_id("AT-17"), "routes_to", entity_id("Birch")),
            from: "AT-17",
            predicate: "routes_to",
            to: "Birch",
        };
        let seed = (entity_id("AT-17"), &refs[1]);
        let verified = rel.clone().prove(library, seed, &refs, &raw).unwrap();
        let body = verified.render(4096).unwrap();
        assert!(body.contains(r#""from":"AT-17","predicate":"routes_to","to":"Birch""#));
        for q in quotes {
            assert!(body.contains(q));
        }
        for hit in &raw {
            assert!(body.contains(&hit.source_event_id.to_string()));
        }
        assert!(verified.render(body.len() - 1).is_none());
        assert_eq!(verified.render(body.len()).unwrap(), body);
        // Withdrawal of either required source invalidates the entire edge.
        assert!(rel.clone().prove(library, seed, &refs, &raw[..1]).is_none());
        assert!(rel.clone().prove(library, seed, &refs, &raw[1..]).is_none());
        // The same name in another library and a second hop cannot become seeds.
        assert!(
            rel.clone()
                .prove(Uuid::from_u128(34), seed, &refs, &raw)
                .is_none()
        );
        assert!(
            rel.clone()
                .prove(library, (entity_id("Cedar"), &refs[0]), &refs, &raw)
                .is_none()
        );
        // Even within this library a same-name seed from a different document
        // is not interchangeable with the explicitly supported identity.
        let other = hit(3, "AT-17 is a contact.");
        let unrelated_seed = RelationSupport::pin(&other, 0, 5).unwrap();
        assert!(
            rel.clone()
                .prove(library, (seed.0, &unrelated_seed), &refs, &raw)
                .is_none()
        );
        let mut reversed = rel.clone();
        std::mem::swap(&mut reversed.from, &mut reversed.to);
        assert!(reversed.prove(library, seed, &refs, &raw).is_none());
        let mut stale = raw.clone();
        stale[0].version += 1;
        assert!(rel.clone().prove(library, seed, &refs, &stale).is_none());
        let mut wrong_locator = raw.clone();
        wrong_locator[1].locator = json!({"page":3});
        assert!(
            rel.clone()
                .prove(library, seed, &refs, &wrong_locator)
                .is_none()
        );
        let mut changed_elsewhere = raw.clone();
        changed_elsewhere[0].content.push('!');
        assert!(
            rel.prove(library, seed, &refs, &changed_elsewhere)
                .is_none()
        );
        assert!(RelationSupport::pin(&raw[0], 1, 3).is_none()); // inside UTF-8 code point
    }
}
