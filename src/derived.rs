//! Trusted adapters compile one publication shard. The service owns scheduling,
//! policy, atomic activation and the last authority check before delivery.
use crate::{error::Result, service::Service, types::AuthContext};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{future::Future, pin::Pin};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DerivedKind {
    Wiki,
    Graph,
}
impl DerivedKind {
    pub(crate) fn token(self) -> &'static str {
        match self {
            Self::Wiki => "wiki",
            Self::Graph => "graph",
        }
    }

    pub(crate) fn default_policy(self) -> DerivedPolicy {
        let recipe = match self {
            Self::Wiki => crate::wiki_derived::WIKI_RECIPE,
            Self::Graph => crate::graph::witness::DECLARED_ONE_HOP_RECIPE,
        };
        DerivedPolicy {
            enabled: true,
            revision: 0,
            recipe: recipe.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildInput {
    pub library: Uuid,
    pub kind: DerivedKind,
    pub generation: Uuid,
    pub policy_revision: i64,
    pub recipe: String,
    pub asset: Uuid,
    pub version: i32,
    pub source_event_id: Uuid,
}

/// Chunk-local UTF-8 byte offsets. The locator and both digests are compared
/// to the current published original. The adapter supplies no access decisions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SourceProof {
    pub asset_id: Uuid,
    pub version: i32,
    pub source_event_id: Uuid,
    pub chunk_id: Uuid,
    pub locator: Value,
    pub chunk_digest: String,
    pub start: usize,
    pub end: usize,
    pub excerpt_digest: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DerivedUnit {
    pub key: String,
    pub text: String,
    pub lookup_keys: Vec<String>,
    pub data: Value,
    /// All proofs inside any one group are necessary. Groups are alternatives.
    pub support_groups: Vec<Vec<SourceProof>>,
}

pub trait DerivedCompiler: Send + Sync {
    fn recipe(&self) -> &'static str;
    fn compile<'a>(
        &'a self,
        service: &'a Service,
        author: &'a AuthContext,
        input: &'a BuildInput,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<DerivedUnit>>> + Send + 'a>>;
}

/// A current, same-library publication read for compilation. Labels are read
/// from the approved version in the final authorization transaction.
#[derive(Clone, Debug)]
pub struct SourcePassage {
    pub proof: SourceProof,
    pub text: String,
    pub title: String,
    pub labels: ApplicabilityLabels,
}
#[derive(Clone, Copy)]
pub(crate) enum DerivedLookup<'a> {
    Exact(&'a [String]),
    WikiTopicPrefix(&'a str),
}

#[derive(Clone, Debug, Serialize)]
pub struct CheckedUnit {
    pub generation: Uuid,
    pub key: String,
    pub text: String,
    pub data: Value,
    pub sources: Vec<(SourceProof, String)>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetDerivedPolicy {
    pub enabled: bool,
    pub expected_revision: i64,
    pub recipe: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RebuildDerived {
    pub expected_policy_revision: i64,
    pub asset_id: Uuid,
    pub version: i32,
    pub source_event_id: Uuid,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DerivedPolicy {
    pub enabled: bool,
    pub revision: i64,
    pub recipe: String,
}

use crate::{
    error::AppError,
    storage::{ClaimedJob, DomainTx, Permission, hash},
    types::{ApplicabilityLabels, SearchHit},
};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

#[derive(Clone, Default)]
pub(crate) struct Compilers {
    wiki: Option<Arc<dyn DerivedCompiler>>,
    graph: Option<Arc<dyn DerivedCompiler>>,
}
impl Compilers {
    fn slot(&mut self, k: DerivedKind) -> &mut Option<Arc<dyn DerivedCompiler>> {
        match k {
            DerivedKind::Wiki => &mut self.wiki,
            DerivedKind::Graph => &mut self.graph,
        }
    }
    fn get(&self, k: DerivedKind) -> Option<&dyn DerivedCompiler> {
        match k {
            DerivedKind::Wiki => self.wiki.as_deref(),
            DerivedKind::Graph => self.graph.as_deref(),
        }
    }
}

fn matches_hit(p: &SourceProof, h: &SearchHit) -> bool {
    h.chunk_id == p.chunk_id
        && h.asset_id == p.asset_id
        && h.version == p.version
        && h.source_event_id == p.source_event_id
        && h.locator == p.locator
        && h.content_hash == p.chunk_digest
}

fn check_units(units: &[DerivedUnit]) -> Result<String> {
    let invalid = || AppError::Invalid("invalid or oversized derived manifest".into());
    let mut keys = HashSet::new();
    if units.len() > 32 {
        return Err(invalid());
    }
    let mut proof_count = 0;
    for u in units {
        if u.key.is_empty()
            || u.key.len() > 256
            || !keys.insert(&u.key)
            || u.text.trim().is_empty()
            || u.text.len() > 8192
            || !(1..=8).contains(&u.lookup_keys.len())
            || u.lookup_keys
                .iter()
                .any(|k| k.trim().is_empty() || k.len() > 256)
            || u.lookup_keys.iter().collect::<HashSet<_>>().len() != u.lookup_keys.len()
            || !(1..=4).contains(&u.support_groups.len())
        {
            return Err(invalid());
        }
        for group in &u.support_groups {
            proof_count += group.len();
            if !(1..=8).contains(&group.len())
                || proof_count > 128
                || group.iter().any(|p| {
                    p.end <= p.start
                        || p.end - p.start > 8192
                        || p.chunk_digest.len() != 64
                        || p.excerpt_digest.len() != 64
                })
            {
                return Err(invalid());
            }
        }
    }
    struct BoundedJson(Vec<u8>);
    impl std::io::Write for BoundedJson {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if bytes.len() > 131072 - self.0.len() {
                return Err(std::io::Error::other("manifest budget exceeded"));
            }
            self.0.extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut encoded = BoundedJson(Vec::new());
    serde_json::to_writer(&mut encoded, units).map_err(|_| invalid())?;
    String::from_utf8(encoded.0).map_err(|_| invalid())
}

impl Service {
    fn require_derived_schema(&self) -> Result<()> {
        if !self.engine.relational().has_derived_schema() {
            return Err(AppError::Unavailable(
                "derived knowledge is unavailable for this database".into(),
            ));
        }
        Ok(())
    }

    /// Installs a trusted in-process compiler in this service instance.
    /// A subsequent publication must select this recipe under its library policy.
    pub fn with_derived_compiler(
        mut self,
        kind: DerivedKind,
        compiler: Arc<dyn DerivedCompiler>,
    ) -> Self {
        *self.derived_compilers.slot(kind) = Some(compiler);
        self
    }
    pub async fn set_derived_policy(
        &self,
        token: &str,
        workspace: Uuid,
        idempotency_key: &str,
        library: Uuid,
        kind: DerivedKind,
        input: SetDerivedPolicy,
    ) -> Result<DerivedPolicy> {
        let auth = self
            .authorize_deployment_workspace(token, workspace)
            .await?;
        self.require_derived_schema()?;
        if input.recipe.len() > 128 || (input.enabled && input.recipe.trim().is_empty()) {
            return Err(AppError::Invalid("invalid derived recipe".into()));
        }
        let (mut tx, receipt) = self
            .command(
                &auth,
                Permission::Write,
                &format!("derived/policy/{library}/{}", kind.token()),
                idempotency_key,
                &serde_json::json!(input),
            )
            .await?;
        if let Some(receipt) = receipt {
            return crate::service::decode(receipt);
        }
        let mut policy = tx.derived_policy(library, kind).await?;
        if policy.revision != input.expected_revision {
            return Err(AppError::Conflict("derived policy revision changed".into()));
        }
        if policy.enabled != input.enabled || policy.recipe != input.recipe {
            policy.enabled = input.enabled;
            policy.recipe = input.recipe;
            policy.revision = policy
                .revision
                .checked_add(1)
                .ok_or_else(|| AppError::Conflict("derived policy revision exhausted".into()))?;
            tx.set_derived_policy(library, kind, &policy).await?;
            tx.audit(
                "derived.policy",
                library,
                serde_json::json!({"kind":kind,"policy":policy}),
            )
            .await?;
        }
        Self::finish(tx, serde_json::json!(policy)).await?;
        Ok(policy)
    }

    /// Yields chunk proofs and verified original bytes of the trigger publication
    /// to a registered compiler, with a final checked snapshot after AnySeek I/O.
    pub async fn derived_source_chunks(
        &self,
        a: &AuthContext,
        input: &BuildInput,
    ) -> Result<Vec<(SourceProof, String)>> {
        Ok(self
            .derived_input_passages(a, input, input.asset, input.version, input.source_event_id)
            .await?
            .into_iter()
            .map(|p| (p.proof, p.text))
            .collect())
    }

    /// The adapter may request an exact second publication observed in this epoch.
    /// Looking up a different library or a pre-enable asset never enrolls it.
    pub async fn derived_input_passages(
        &self,
        a: &AuthContext,
        input: &BuildInput,
        asset: Uuid,
        version: i32,
        source: Uuid,
    ) -> Result<Vec<SourcePassage>> {
        let mut tx = self.read(a, Permission::Read).await?;
        self.require_derived_schema()?;
        let task = tx.derived_task(input.generation).await?;
        if &task != input {
            return Err(AppError::Conflict("derived source cut changed".into()));
        }
        tx.require_epoch_source(&task, asset, version, source)
            .await?;
        let refs = tx.derived_chunk_refs(asset, version).await?;
        let mut proofs: Vec<_> = refs
            .into_iter()
            .map(|r| SourceProof {
                asset_id: asset,
                version,
                source_event_id: source,
                chunk_id: r.id,
                locator: r.locator,
                chunk_digest: r.content_hash,
                start: 0,
                end: 0,
                excerpt_digest: String::new(),
            })
            .collect();
        let ps: Vec<_> = proofs.iter().collect();
        let filter = ApplicabilityLabels::default();
        let hits = tx.derived_proof_hits(task.library, &ps, &filter).await?;
        tx.commit().await?;
        if ps
            .iter()
            .any(|p| !hits.get(&p.chunk_id).is_some_and(|h| matches_hit(p, h)))
        {
            return Err(AppError::NotFound);
        }
        let contents = self.derived_content(a, hits).await?;
        let mut tx = self.read(a, Permission::Read).await?;
        tx.derived_task(task.generation).await?;
        let hits = tx.derived_proof_hits(task.library, &ps, &filter).await?;
        let mut out = Vec::new();
        for mut p in proofs.drain(..) {
            let h = hits
                .get(&p.chunk_id)
                .filter(|h| matches_hit(&p, h))
                .ok_or(AppError::NotFound)?;
            let text = contents.get(&h.chunk_id).ok_or(AppError::NotFound)?;
            p.end = text.len();
            p.excerpt_digest = p.chunk_digest.clone();
            out.push(SourcePassage {
                proof: p,
                text: text.clone(),
                title: h.title.clone(),
                labels: h.applicability_labels.clone(),
            });
        }
        tx.commit().await?;
        Ok(out)
    }

    async fn derived_content(
        &self,
        a: &AuthContext,
        hits: HashMap<Uuid, SearchHit>,
    ) -> Result<HashMap<Uuid, String>> {
        if hits.is_empty() {
            return Ok(HashMap::new());
        }
        let mut hits: Vec<_> = hits.into_values().collect();
        self.hydrate_hits(crate::service::scope(a), &mut hits, &[])
            .await?;
        Ok(hits.into_iter().map(|h| (h.chunk_id, h.content)).collect())
    }

    pub(crate) async fn run_derived(
        &self,
        a: &AuthContext,
        claim: &ClaimedJob,
        generation: Uuid,
    ) -> Result<()> {
        if claim.job_id != generation {
            return Err(AppError::Conflict("derived claim mismatch".into()));
        }
        let mut tx = self.read(a, Permission::Read).await?;
        if !tx
            .active_job(claim.job_id, claim.generation, claim.run_token)
            .await?
        {
            return Err(AppError::Conflict("stale derived job".into()));
        }
        let input = tx.derived_task(generation).await?;
        tx.commit().await?;
        let compiler = self
            .derived_compilers
            .get(input.kind)
            .filter(|c| c.recipe() == input.recipe)
            .ok_or_else(|| AppError::Unavailable("derived compiler unavailable".into()))?;
        let units = tokio::time::timeout(
            std::time::Duration::from_secs(20),
            compiler.compile(self, a, &input),
        )
        .await
        .map_err(|_| AppError::Unavailable("derived compiler timed out".into()))??;
        let manifest = check_units(&units)?;
        let proofs: Vec<_> = units
            .iter()
            .flat_map(|u| u.support_groups.iter().flatten())
            .collect();
        let filter = ApplicabilityLabels::default();
        let mut tx = self.read(a, Permission::Read).await?;
        tx.derived_task(generation).await?;
        let hits = tx
            .derived_proof_hits(input.library, &proofs, &filter)
            .await?;
        for p in &proofs {
            if !hits.get(&p.chunk_id).is_some_and(|h| matches_hit(p, h)) {
                return Err(AppError::Conflict("derived source changed".into()));
            }
        }
        tx.commit().await?;
        let contents = self.derived_content(a, hits).await?;
        for p in &proofs {
            if !contents
                .get(&p.chunk_id)
                .and_then(|s| s.get(p.start..p.end))
                .is_some_and(|s| hash(s) == p.excerpt_digest)
            {
                return Err(AppError::Invalid("derived source span mismatch".into()));
            }
        }
        let mut tx = self.write(a, Permission::Write).await?;
        if !tx
            .active_job(claim.job_id, claim.generation, claim.run_token)
            .await?
        {
            return Err(AppError::Conflict("stale derived job".into()));
        }
        tx.derived_task(generation).await?;
        let hits = tx
            .derived_proof_hits(input.library, &proofs, &filter)
            .await?;
        if proofs
            .iter()
            .any(|p| !hits.get(&p.chunk_id).is_some_and(|h| matches_hit(p, h)))
        {
            return Err(AppError::Conflict("derived source changed".into()));
        }
        tx.activate_derived(&input, &units, &manifest).await?;
        tx.settle_completed(
            generation,
            "derived_published",
            &serde_json::json!({"generation":generation,"unit_count":units.len()}),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn derived_evidence(
        &self,
        a: &AuthContext,
        library: Uuid,
        kind: DerivedKind,
        lookup_keys: &[String],
        labels: &ApplicabilityLabels,
        limit: usize,
    ) -> Result<Vec<CheckedUnit>> {
        if !(1..=8).contains(&lookup_keys.len())
            || lookup_keys.iter().any(|k| k.is_empty() || k.len() > 256)
            || !(1..=16).contains(&limit)
        {
            return Err(AppError::Invalid("derived query exceeds bounds".into()));
        }
        self.checked_derived_candidates(
            a,
            library,
            kind,
            DerivedLookup::Exact(lookup_keys),
            labels,
            limit,
        )
        .await
    }

    pub(crate) async fn checked_derived_candidates(
        &self,
        a: &AuthContext,
        library: Uuid,
        kind: DerivedKind,
        lookup: DerivedLookup<'_>,
        labels: &ApplicabilityLabels,
        limit: usize,
    ) -> Result<Vec<CheckedUnit>> {
        let mut tx = self.read(a, Permission::Read).await?;
        if !self.engine.relational().has_derived_schema() {
            tx.require_knowledge_base(Some(library)).await?;
            tx.commit().await?;
            return Ok(Vec::new());
        }
        let candidates = tx.derived_candidates(library, kind, lookup, 32).await?;
        // Inspect a bounded candidate window before applying the delivery limit.
        // A withdrawn or unauthorized first unit must not consume the last result slot.
        let mut remaining_proofs = 256;
        let units: Vec<_> = candidates
            .into_iter()
            .filter(|(_, u)| {
                let count: usize = u.support_groups.iter().map(Vec::len).sum();
                if count > remaining_proofs {
                    return false;
                }
                remaining_proofs -= count;
                true
            })
            .collect();
        let proofs: Vec<_> = units
            .iter()
            .flat_map(|(_, u)| u.support_groups.iter().flatten())
            .collect();
        let hits = tx.derived_proof_hits(library, &proofs, labels).await?;
        tx.commit().await?;
        if units.is_empty() {
            return Ok(Vec::new());
        }
        let contents = match self.derived_content(a, hits).await {
            Ok(c) => c,
            Err(AppError::Unavailable(_) | AppError::RetryableUnavailable(_)) => {
                return Ok(Vec::new());
            }
            Err(e) => return Err(e),
        };
        let mut tx = self.read(a, Permission::Read).await?;
        let latest = tx.derived_candidates(library, kind, lookup, 32).await?;
        let live = tx.derived_proof_hits(library, &proofs, labels).await?;
        let allowed: HashSet<_> = latest.iter().map(|(g, u)| (*g, u.key.as_str())).collect();
        let mut out = Vec::new();
        for (generation, u) in units {
            if !allowed.contains(&(generation, u.key.as_str())) {
                continue;
            }
            let group = u.support_groups.iter().find_map(|group| {
                group
                    .iter()
                    .map(|p| {
                        let h = live.get(&p.chunk_id)?;
                        if !matches_hit(p, h) {
                            return None;
                        }
                        let excerpt = contents.get(&p.chunk_id)?.get(p.start..p.end)?;
                        (hash(excerpt) == p.excerpt_digest).then(|| (p.clone(), excerpt.to_owned()))
                    })
                    .collect::<Option<Vec<_>>>()
            });
            if let Some(sources) = group {
                out.push(CheckedUnit {
                    generation,
                    key: u.key,
                    text: u.text,
                    data: u.data,
                    sources,
                });
                if out.len() == limit {
                    break;
                }
            }
        }
        tx.commit().await?;
        Ok(out)
    }
}

impl Service {
    /// Metadata only. A ready manifest still needs per-unit checks for each reader.
    pub async fn derived_status(
        &self,
        auth: &AuthContext,
        library: Uuid,
        kind: DerivedKind,
        asset: Option<Uuid>,
    ) -> Result<Value> {
        let mut tx = self.read(auth, Permission::Read).await?;
        self.require_derived_schema()?;
        let result = if let Some(asset) = asset {
            tx.derived_shard_status(library, kind, asset).await?
        } else {
            serde_json::json!(tx.derived_policy(library, kind).await?)
        };
        tx.commit().await?;
        Ok(result)
    }
}

impl Service {
    /// Rebuild one already enrolled, currently published source. This operation
    /// cannot enable a policy, enumerate a library, or opt a historical asset in.
    pub async fn rebuild_derived(
        &self,
        token: &str,
        workspace: Uuid,
        key: &str,
        library: Uuid,
        kind: DerivedKind,
        input: RebuildDerived,
    ) -> Result<Value> {
        let auth = self
            .authorize_deployment_workspace(token, workspace)
            .await?;
        self.require_derived_schema()?;
        let (mut tx, cached) = self
            .command(
                &auth,
                Permission::Write,
                &format!("derived/rebuild/{library}/{}", kind.token()),
                key,
                &serde_json::json!(input),
            )
            .await?;
        if let Some(receipt) = cached {
            return Ok(receipt);
        }
        let p = tx.derived_policy(library, kind).await?;
        if !p.enabled || p.revision != input.expected_policy_revision {
            return Err(AppError::Conflict(
                "derived policy changed or disabled".into(),
            ));
        }
        let task = BuildInput {
            library,
            kind,
            policy_revision: p.revision,
            recipe: p.recipe,
            asset: input.asset_id,
            version: input.version,
            source_event_id: input.source_event_id,
            generation: Uuid::new_v4(),
        };
        tx.require_epoch_source(&task, task.asset, task.version, task.source_event_id)
            .await?;
        tx.valid_targets(Some(task.asset), Some(task.source_event_id))
            .await?;
        tx.queue_derived_shard(&task, task.generation).await?;
        tx.audit(
            "derived.rebuild",
            task.asset,
            serde_json::json!({"generation":task.generation,"kind":kind}),
        )
        .await?;
        Self::finish(
            tx,
            serde_json::json!({"job_id":task.generation,"state":"pending"}),
        )
        .await
    }
}
