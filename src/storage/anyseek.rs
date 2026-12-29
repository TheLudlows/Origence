//! Immutable chunk content with unified lexical/vector indexes over HTTP.
//! Origence remains the visibility authority.
//!
//! A publication is immutable and uses one bounded Record group. Its UTC retry
//! epoch is saved in the ordinary publication plan before network IO. Each
//! application token is encoded as one SHA-256 word so engine query syntax and
//! a second tokenizer cannot reinterpret Origence's conjunctive lexical input.

use super::{
    FullTextEntry, FullTextHit, FullTextQuery, Scope, SourceVersion, StorageError, StorageResult,
    VectorEntry, VectorHit, VectorQuery, hash,
};
use reqwest::{Method, StatusCode, Url, header::HeaderValue};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    sync::OnceLock,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

mod graph;
#[cfg(feature = "embedded-anyseek")]
mod local;
#[cfg(feature = "host")]
pub(crate) mod private_archive;
pub use graph::{GraphEdgeCandidate, GraphEntityCandidate, GraphPublication};

const FORMAT: &str = "origence-content-sha256-v1";
pub(crate) const MAX_GROUP: usize = 64;
const MAX_RESPONSE: usize = 8 * 1024 * 1024;
const MAX_REQUEST: usize = 2 * 1024 * 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_CANDIDATES: usize = 10_000;
const GROUP_WITHDRAWAL_UNSUPPORTED: &str = "group_withdrawal_unsupported";
const META: &[&str] = &[
    "format",
    "kind",
    "tenant",
    "workspace",
    "chunk_id",
    "source_id",
    "source_version",
    "generation",
    "publication",
];
const VECTOR_META: &[&str] = &["profile", "dimension"];
const GRAPH_META: &[&str] = &["graph", "graph_keys", "endpoint_ids"];

fn metadata_fields(include_vector: bool) -> Vec<&'static str> {
    let mut fields = META.to_vec();
    if include_vector {
        fields.extend_from_slice(VECTOR_META);
    }
    fields
}

/// Server-owned connection details. Credentials are deliberately not Debug.
pub struct AnySeekConfig {
    endpoint: Endpoint,
    embedding: Option<(String, usize)>,
}

enum Endpoint {
    Http {
        base: Url,
        key: HeaderValue,
    },
    #[cfg(feature = "embedded-anyseek")]
    Embedded,
}

impl AnySeekConfig {
    #[cfg(feature = "embedded-anyseek")]
    pub(crate) fn embedded() -> Self {
        Self {
            endpoint: Endpoint::Embedded,
            embedding: None,
        }
    }

    #[cfg(feature = "host")]
    pub(crate) fn binding_identity(&self) -> Value {
        let endpoint = match &self.endpoint {
            Endpoint::Http { base, .. } => base.as_str(),
            #[cfg(feature = "embedded-anyseek")]
            Endpoint::Embedded => "embedded:local-catalog-v1",
        };
        json!({"format":"origence-content-backend-v2","backend":"anyseek","endpoint":endpoint,"routing":"tenant-uuid/workspace-ws-simple-uuid-v1","embedding":self.embedding})
    }

    /// CLI configuration. Libraries pass an explicit config instead of reading
    /// process environment; AnySeek connection details are required.
    pub fn from_env() -> StorageResult<Self> {
        match std::env::var("OC_FULL_TEXT_BACKEND").as_deref() {
            Err(std::env::VarError::NotPresent) | Ok("anyseek") => {
                let get = |name| {
                    std::env::var(name)
                        .map_err(|_| invalid("AnySeek URL and service key are required"))
                };
                Self::new(&get("OC_ANYSEEK_URL")?, &get("OC_ANYSEEK_API_KEY")?)
            }
            _ => Err(invalid("only the AnySeek retrieval backend is supported")),
        }
    }

    /// Pin the externally generated embedding space and dimension for this collection.
    pub fn with_embedding(mut self, profile: String, dimension: usize) -> StorageResult<Self> {
        if profile.is_empty() || !(1..=4096).contains(&dimension) {
            return Err(invalid("invalid embedding profile or dimension"));
        }
        if self
            .embedding
            .as_ref()
            .is_some_and(|old| old != &(profile.clone(), dimension))
        {
            return Err(invalid("embedding profile is already pinned"));
        }
        self.embedding = Some((profile, dimension));
        Ok(self)
    }

    /// Connect with a server-owned service credential; Scope determines routing.
    /// Require HTTPS except on loopback; do not accept URL credentials or paths.
    pub fn new(base: &str, key: &str) -> StorageResult<Self> {
        let base = Url::parse(base).map_err(|_| invalid("invalid AnySeek URL"))?;
        if base.host_str().is_none()
            || (base.scheme() != "https" && !(loopback(&base) && base.scheme() == "http"))
            || !base.username().is_empty()
            || base.password().is_some()
            || base.query().is_some()
            || base.fragment().is_some()
            || base.path() != "/"
        {
            return Err(invalid(
                "AnySeek URL requires HTTPS (HTTP on loopback) and an origin without credentials",
            ));
        }
        if key.is_empty() {
            return Err(invalid("AnySeek service key is required"));
        }
        let mut key =
            HeaderValue::from_str(key).map_err(|_| invalid("invalid AnySeek service key"))?;
        key.set_sensitive(true);
        Ok(Self {
            endpoint: Endpoint::Http { base, key },
            embedding: None,
        })
    }
}

fn loopback(base: &Url) -> bool {
    matches!(
        base.host_str(),
        Some("localhost" | "127.0.0.1" | "[::1]" | "::1")
    )
}

enum Backend {
    Http {
        base: Url,
        key: HeaderValue,
        client: reqwest::Client,
    },
    #[cfg(feature = "embedded-anyseek")]
    Embedded(anyseek::sdk::LocalEngine),
}

enum Request {
    Live,
    List,
    Info,
    Create(Value),
    Query(Value),
    Get(String),
    ReadGroups(Value),
    ReplaceGroup(Value),
    WithdrawGroup(Value),
}

impl Request {
    fn http(self, collection_id: Option<&str>) -> StorageResult<(Method, String, Option<Value>)> {
        let root = "/api/v1/index";
        let collection = || {
            collection_id
                .map(|id| format!("{root}/{id}"))
                .ok_or_else(inconsistent)
        };
        Ok(match self {
            Self::Live => (Method::GET, "/api/v1/live".into(), None),
            Self::List => (Method::GET, root.into(), None),
            Self::Info => (Method::GET, collection()?, None),
            Self::Create(body) => (Method::POST, root.into(), Some(body)),
            Self::Query(body) => (Method::POST, format!("{}/query", collection()?), Some(body)),
            Self::Get(id) => (Method::GET, format!("{}/doc/{id}", collection()?), None),
            Self::ReadGroups(body) => (
                Method::POST,
                format!("{}/group/read", collection()?),
                Some(body),
            ),
            Self::ReplaceGroup(body) => (
                Method::POST,
                format!("{}/group/replace", collection()?),
                Some(body),
            ),
            Self::WithdrawGroup(body) => (
                Method::POST,
                format!("{}/group/withdraw", collection()?),
                Some(body),
            ),
        })
    }
}

struct GroupSnapshot {
    version: Option<u64>,
    records: Vec<Value>,
}

fn decode_group_snapshots(mut response: Value, groups: &[&str]) -> Option<Vec<GroupSnapshot>> {
    let seq = response["visible_seq"].as_u64()?;
    let snapshots = response["groups"].as_array_mut()?;
    if snapshots.len() != groups.len() {
        return None;
    }
    snapshots
        .iter_mut()
        .zip(groups)
        .map(|(snapshot, &group)| {
            if snapshot["group_id"] != group {
                return None;
            }
            let Value::Array(records) = snapshot["records"].take() else {
                return None;
            };
            let version = match snapshot.get("group_version")? {
                Value::Null if records.is_empty() => None,
                value => Some(value.as_u64().filter(|v| (1..=seq).contains(v))?),
            };
            Some(GroupSnapshot { version, records })
        })
        .collect()
}

/// Immutable lexical/vector publications stored in AnySeek.
pub struct AnySeekFullTextStore {
    backend: Backend,
    embedding: Option<(String, usize)>,
    checked_config: OnceLock<crate::retrieval_diagnostics::CheckedConfig>,
    checked_scopes: tokio::sync::Mutex<HashSet<(Uuid, Uuid)>>,
    #[cfg(feature = "host")]
    native_archive_provisioning: tokio::sync::Mutex<()>,
    #[cfg(feature = "host")]
    binding: Option<super::retrieval_store::binding::Binding>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Document {
    format: String,
    kind: String,
    tenant: Uuid,
    workspace: Uuid,
    chunk_id: Uuid,
    source_id: Uuid,
    source_version: String,
    generation: String,
    publication: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    payload: Option<super::ChunkPayload>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    terms: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    summary_terms: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dimension: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    vector: Option<Vec<f32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    graph: Option<graph::Projection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    graph_keys: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    endpoint_ids: Option<Vec<String>>,
}

#[derive(PartialEq, Eq)]
struct ChunkCandidates<'a> {
    scope: Scope,
    generation: i64,
    ids: Vec<Uuid>,
    sources: &'a HashMap<Uuid, SourceVersion>,
}

/// Request-local proof of a complete identity check without vector-only filters.
pub(crate) struct CandidatePreflight<'a>(ChunkCandidates<'a>);

#[derive(Clone, Copy)]
struct VectorSpace<'a> {
    profile: &'a str,
    dimension: &'a str,
}

impl VectorSpace<'_> {
    fn matches(self, doc: &Document) -> bool {
        doc.profile.as_deref() == Some(self.profile)
            && doc.dimension.as_deref() == Some(self.dimension)
    }
}

impl<'a> ChunkCandidates<'a> {
    fn new(
        scope: Scope,
        generation: i64,
        ids: Option<Vec<Uuid>>,
        limit: usize,
        sources: &'a HashMap<Uuid, SourceVersion>,
    ) -> StorageResult<Self> {
        let mut ids = ids.ok_or_else(|| invalid("AnySeek requires authorized candidate IDs"))?;
        ids.sort_unstable();
        ids.dedup();
        if ids.len() > MAX_CANDIDATES || limit > 100 {
            return Err(invalid("AnySeek candidate budget exceeded"));
        }
        Ok(Self {
            scope,
            generation,
            ids,
            sources,
        })
    }

    fn filters(&self, ids: &[Uuid], vector: Option<VectorSpace<'_>>) -> Vec<Value> {
        let mut filters = scope_filters(self.scope);
        filters.push(filter("kind", ["chunk".into()]));
        filters.push(filter("generation", [self.generation.to_string()]));
        if let Some(vector) = vector {
            filters.push(filter("profile", [vector.profile.into()]));
            filters.push(filter("dimension", [vector.dimension.into()]));
        }
        filters.push(filter("chunk_id", ids.iter().map(Uuid::to_string)));
        filters
    }

    fn check(
        &self,
        doc: &Document,
        ids: &[Uuid],
        seen: &mut HashSet<Uuid>,
    ) -> StorageResult<SourceVersion> {
        let source = SourceVersion {
            source_id: doc.source_id,
            version: doc.source_version.parse().map_err(|_| inconsistent())?,
        };
        if doc.kind != "chunk"
            || ids.binary_search(&doc.chunk_id).is_err()
            || !seen.insert(doc.chunk_id)
            || doc.generation != self.generation.to_string()
            || self.sources.get(&doc.chunk_id) != Some(&source)
        {
            return Err(inconsistent());
        }
        Ok(source)
    }
}

fn candidate_score(hit: &Value) -> StorageResult<f32> {
    hit["score"]
        .as_f64()
        .map(|score| score as f32)
        .filter(|score| score.is_finite())
        .ok_or_else(inconsistent)
}

fn invalid(message: &'static str) -> StorageError {
    StorageError::InvalidArgument(message)
}
fn unavailable() -> StorageError {
    StorageError::Unavailable("AnySeek retrieval unavailable".into())
}
fn transient() -> StorageError {
    StorageError::TransientUnavailable("AnySeek transport unavailable".into())
}
fn inconsistent() -> StorageError {
    StorageError::Conflict("AnySeek publication identity mismatch".into())
}

/// Current UTC day, used once when preparing a durable publication operation.
pub fn operation_epoch() -> StorageResult<u64> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| unavailable())?
        .as_secs()
        / 86400)
}

fn encode_terms(terms: &str, budget: usize) -> StorageResult<String> {
    let mut encoded = String::new();
    for word in terms.split_whitespace() {
        if encoded.len().saturating_add(66) > budget {
            return Err(invalid("AnySeek encoded terms exceed request budget"));
        }
        if !encoded.is_empty() {
            encoded.push(' ');
        }
        encoded.push('t');
        encoded.push_str(&hash(word));
    }
    Ok(encoded)
}

fn filter(field: &str, values: impl IntoIterator<Item = String>) -> Value {
    json!({"String":{"field":field,"filter":values.into_iter().collect::<Vec<_>>()}})
}

fn scope_filters(scope: Scope) -> Vec<Value> {
    vec![
        filter("format", [FORMAT.into()]),
        filter("tenant", [scope.tenant_id.to_string()]),
        filter("workspace", [scope.workspace_id.to_string()]),
    ]
}

fn record_id(doc: &Document) -> String {
    chunk_record_id(
        Scope {
            tenant_id: doc.tenant,
            workspace_id: doc.workspace,
        },
        doc.chunk_id,
        doc.source_id,
        &doc.source_version,
        &doc.generation,
    )
}

fn chunk_record_id(
    scope: Scope,
    chunk_id: Uuid,
    source_id: Uuid,
    source_version: &str,
    generation: &str,
) -> String {
    format!(
        "c{}",
        hash(format!(
            "{}:{}:{chunk_id}:{source_id}:{source_version}:{generation}",
            scope.tenant_id, scope.workspace_id
        ))
    )
}

fn decode_record(value: &Value, scope: Scope) -> StorageResult<(String, Document)> {
    let doc: Document =
        serde_json::from_value(value["document"].clone()).map_err(|_| inconsistent())?;
    let id = record_id(&doc);
    if doc.format != FORMAT
        || doc.tenant != scope.tenant_id
        || doc.workspace != scope.workspace_id
        || value["record_id"].as_str() != Some(id.as_str())
        || doc
            .source_version
            .parse::<i32>()
            .ok()
            .filter(|v| *v > 0)
            .is_none()
        || doc
            .generation
            .parse::<i64>()
            .ok()
            .filter(|v| *v > 0)
            .is_none()
    {
        return Err(inconsistent());
    }
    graph::validate_document(&doc)?;
    Ok((id, doc))
}

impl AnySeekFullTextStore {
    /// Read the exact publication identified by the caller's authority snapshot.
    /// The caller verifies the payload against its content proof and permission.
    pub async fn read_payload(
        &self,
        scope: Scope,
        chunk: Uuid,
        source: SourceVersion,
        generation: i64,
    ) -> StorageResult<super::ChunkPayload> {
        if source.version <= 0 || generation <= 0 {
            return Err(invalid(
                "AnySeek content read requires a publication identity",
            ));
        }
        let id = chunk_record_id(
            scope,
            chunk,
            source.source_id,
            &source.version.to_string(),
            &generation.to_string(),
        );
        let (status, result) = self.request(scope, Request::Get(id.clone())).await?;
        if !status.is_success() {
            return Err(unavailable());
        }
        let (received, doc) = decode_record(&result, scope)?;
        if received != id {
            return Err(inconsistent());
        }
        doc.payload.ok_or_else(inconsistent)
    }

    /// Read immutable payloads by scoped chunk identity. Residual generations
    /// may repeat identical bytes; conflicting payloads never select a winner.
    /// Callers must verify these bytes against the authority's content proof.
    pub async fn read_payloads(
        &self,
        scope: Scope,
        ids: &[Uuid],
    ) -> StorageResult<HashMap<Uuid, super::ChunkPayload>> {
        let mut ids = ids.to_vec();
        ids.sort_unstable();
        ids.dedup();
        if ids.len() > MAX_CANDIDATES {
            return Err(invalid("AnySeek content read exceeds candidate budget"));
        }
        let fields = [META, &["payload"], GRAPH_META].concat();
        let mut payloads = HashMap::new();
        for batch in ids.chunks(MAX_GROUP) {
            let mut filters = scope_filters(scope);
            filters.push(filter("kind", ["chunk".into()]));
            filters.push(filter("chunk_id", batch.iter().map(Uuid::to_string)));
            let result = self
                .browse(scope, filters, MAX_CANDIDATES, 0, &fields)
                .await?;
            let hits = result["hits"].as_array().ok_or_else(unavailable)?;
            if result["count_total"].as_u64() != Some(hits.len() as u64) {
                return Err(unavailable());
            }
            let mut seen = HashSet::new();
            for hit in hits {
                let (_, doc) = decode_record(&hit["record"], scope)?;
                if doc.kind != "chunk" || batch.binary_search(&doc.chunk_id).is_err() {
                    return Err(inconsistent());
                }
                let payload = doc.payload.ok_or_else(inconsistent)?;
                seen.insert(doc.chunk_id);
                match payloads.entry(doc.chunk_id) {
                    std::collections::hash_map::Entry::Vacant(entry) => {
                        entry.insert(payload);
                    }
                    std::collections::hash_map::Entry::Occupied(entry)
                        if entry.get() != &payload =>
                    {
                        return Err(inconsistent());
                    }
                    _ => {}
                }
            }
            if seen.len() != batch.len() {
                return Err(unavailable());
            }
        }
        Ok(payloads)
    }

    /// Construct a bounded client; collections follow authenticated workspace scopes.
    pub fn new(config: AnySeekConfig) -> StorageResult<Self> {
        match config.endpoint {
            Endpoint::Http { base, key } => {
                let mut http = reqwest::Client::builder()
                    .redirect(reqwest::redirect::Policy::none())
                    .timeout(REQUEST_TIMEOUT);
                if loopback(&base) {
                    http = http.no_proxy();
                }
                let client = http.build().map_err(|_| unavailable())?;
                Ok(Self::new_backend(
                    Backend::Http { base, key, client },
                    config.embedding,
                ))
            }
            #[cfg(feature = "embedded-anyseek")]
            Endpoint::Embedded => Err(invalid("embedded AnySeek requires a data directory")),
        }
    }

    fn new_backend(backend: Backend, embedding: Option<(String, usize)>) -> Self {
        Self {
            backend,
            embedding,
            checked_config: OnceLock::new(),
            checked_scopes: tokio::sync::Mutex::new(HashSet::new()),
            #[cfg(feature = "host")]
            native_archive_provisioning: tokio::sync::Mutex::new(()),
            #[cfg(feature = "host")]
            binding: None,
        }
    }

    #[cfg(feature = "embedded-anyseek")]
    pub(crate) async fn open_configured(
        config: AnySeekConfig,
        root: &std::path::Path,
        allow_create: bool,
    ) -> StorageResult<Self> {
        if matches!(config.endpoint, Endpoint::Embedded) {
            if !allow_create
                && !tokio::fs::try_exists(root)
                    .await
                    .map_err(|_| unavailable())?
            {
                return Err(StorageError::Conflict(
                    "local AnySeek data directory is missing for the existing backend binding"
                        .into(),
                ));
            }
            let engine = anyseek::sdk::LocalEngine::open(root, allow_create)
                .await
                .map_err(|_| unavailable())?;
            Ok(Self::new_backend(
                Backend::Embedded(engine),
                config.embedding,
            ))
        } else {
            Self::new(config)
        }
    }

    #[cfg(feature = "host")]
    pub(crate) async fn shutdown(&self) -> StorageResult<()> {
        #[cfg(feature = "embedded-anyseek")]
        if let Backend::Embedded(engine) = &self.backend {
            engine.shutdown().await.map_err(|_| unavailable())?;
        }
        Ok(())
    }

    #[cfg(feature = "host")]
    pub(crate) fn with_binding(
        mut self,
        binding: super::retrieval_store::binding::Binding,
    ) -> Self {
        self.binding = Some(binding);
        self
    }

    fn collection(scope: Scope) -> String {
        format!("ws_{}", scope.workspace_id.simple())
    }

    /// Exact collection configuration for a fresh dedicated lexical projection.
    pub fn collection_config() -> Value {
        let mut schema: Vec<Value> = META.iter().chain(VECTOR_META).map(|field| json!({"field":field,"field_type":"String","store":true,"index_lexical":false,"index_vector":false,"filterable":true,"boost":1.0})).collect();
        for field in ["terms", "summary_terms"] {
            schema.push(json!({"field":field,"field_type":"Text","store":true,"index_lexical":true,"index_vector":false,"filterable":false,"boost":1.0}));
        }
        schema.push(json!({"field":"payload","field_type":"Json","store":true,"index_lexical":false,"index_vector":false,"filterable":false,"boost":1.0}));
        schema.push(json!({"field":"graph","field_type":"Json","store":true,"index_lexical":false,"index_vector":false,"filterable":false,"boost":1.0}));
        schema.push(json!({"field":"endpoint_ids","field_type":"StringSet","store":true,"index_lexical":false,"index_vector":false,"filterable":true,"boost":1.0}));
        schema.push(json!({"field":"graph_keys","field_type":"StringSet","store":true,"index_lexical":false,"index_vector":false,"filterable":true,"boost":1.0}));
        json!({"index_name":FORMAT,"tokenizer":"TantivySimpleV1","text_normalization":"None","stop_words":"None","schema":schema})
    }

    /// Unified collection schema, with vectors generated by the caller's fixed profile.
    pub fn vector_collection_config(dimension: usize) -> StorageResult<Value> {
        if !(1..=4096).contains(&dimension) {
            return Err(invalid("invalid embedding dimension"));
        }
        let mut config = Self::collection_config();
        config["schema"].as_array_mut().unwrap().push(json!({"field":"vector","field_type":"Json","store":true,"index_lexical":false,"index_vector":true,"filterable":false,"boost":1.0}));
        config["vector"] = json!({"dimensions":dimension});
        Ok(config)
    }
    pub async fn check_vector(&self, profile: &str, dimension: usize) -> StorageResult<()> {
        if self.embedding.as_ref() != Some(&(profile.to_owned(), dimension)) {
            return Err(inconsistent());
        }
        self.check().await
    }

    async fn request(&self, scope: Scope, request: Request) -> StorageResult<(StatusCode, Value)> {
        self.ensure_scope(scope).await?;
        let mode = match &request {
            Request::Query(body) if body.get("query_vector").is_some() => Some("vector"),
            Request::Query(body) if body["query"].as_str().is_some_and(|s| !s.is_empty()) => {
                Some("lexical")
            }
            Request::Query(_) => Some("browse"),
            Request::Get(_) => Some("point"),
            _ => None,
        };
        let mut observation = mode.map(|mode| {
            crate::retrieval_diagnostics::QueryObservation::new(
                mode,
                self.checked_config.get().cloned(),
            )
        });
        let started = std::time::Instant::now();
        let result = self
            .request_inner(Some(scope), request, &mut observation)
            .await;
        if let Some(mut entry) = observation {
            entry.elapsed(started);
            if let Err(error) = &result
                && entry.outcome == "received"
            {
                entry.outcome = match error {
                    StorageError::TransientUnavailable(_) => "transport_unavailable",
                    StorageError::Conflict(_) => "invalid_backend_diagnostics",
                    _ => "invalid_response",
                }
                .into();
            }
            crate::retrieval_diagnostics::record(entry);
        }
        result
    }

    async fn request_inner(
        &self,
        scope: Option<Scope>,
        request: Request,
        observation: &mut Option<crate::retrieval_diagnostics::QueryObservation>,
    ) -> StorageResult<(StatusCode, Value)> {
        let collection = scope.map(Self::collection);
        self.request_collection(scope, collection.as_deref(), request, observation)
            .await
    }

    async fn request_collection(
        &self,
        scope: Option<Scope>,
        collection: Option<&str>,
        request: Request,
        observation: &mut Option<crate::retrieval_diagnostics::QueryObservation>,
    ) -> StorageResult<(StatusCode, Value)> {
        match &self.backend {
            Backend::Http { base, key, client } => {
                let operation = match &request {
                    Request::Live => "live",
                    Request::List => "list",
                    Request::Info => "info",
                    Request::Create(_) => "create",
                    Request::Query(_) => "query",
                    Request::Get(_) => "get",
                    Request::ReadGroups(_) => "read",
                    Request::ReplaceGroup(_) => "replace",
                    Request::WithdrawGroup(_) => "withdraw",
                };
                let withdrawal = matches!(&request, Request::WithdrawGroup(_));
                let (method, path, body) = request.http(collection)?;
                let url = base.join(&path).map_err(|_| unavailable())?;
                let request = client.request(method, url).header("apikey", key.clone());
                Self::request_http(scope, request, body, observation, operation, withdrawal).await
            }
            #[cfg(feature = "embedded-anyseek")]
            Backend::Embedded(engine) => {
                let request: std::pin::Pin<Box<dyn Future<Output = _> + Send>> = Box::pin(
                    local::request(engine, scope, collection, request, observation),
                );
                request.await
            }
        }
    }

    async fn request_http(
        scope: Option<Scope>,
        mut request: reqwest::RequestBuilder,
        body: Option<Value>,
        observation: &mut Option<crate::retrieval_diagnostics::QueryObservation>,
        operation: &'static str,
        withdrawal: bool,
    ) -> StorageResult<(StatusCode, Value)> {
        if let Some(scope) = scope {
            request = request.header("X-AnySeek-Tenant", scope.tenant_id.to_string());
        }
        if let Some(body) = body {
            let bytes = tokio::task::spawn_blocking(move || serde_json::to_vec(&body))
                .await
                .map_err(|_| unavailable())?
                .map_err(|_| unavailable())?;
            if bytes.len() > MAX_REQUEST {
                return Err(invalid("AnySeek request exceeds 2 MiB"));
            }
            request = request
                .header("Content-Type", "application/json")
                .body(bytes);
        }
        if let Some(entry) = observation {
            entry.outcome = "transport_unavailable".into();
        }
        let mut response = request.send().await.map_err(|error| {
            tracing::debug!(target: "origence::anyseek", operation, timeout = error.is_timeout(),
                connect = error.is_connect(), "AnySeek transport unavailable");
            transient()
        })?;
        let status = response.status();
        let header =
            |name: &'static str| response.headers().get(name).and_then(|s| s.to_str().ok());
        let request_id =
            header("x-anyseek-request-id").filter(|s| crate::retrieval_diagnostics::request_id(s));
        let code =
            header("x-anyseek-error-code").and_then(crate::retrieval_diagnostics::error_code);
        if let Some(entry) = observation {
            entry.http_status = Some(status.as_u16());
            entry.backend_request_id = request_id.map(str::to_owned);
            entry.backend_code = code.clone();
            entry.outcome = if status.is_success() {
                "received"
            } else {
                "http_error"
            }
            .into();
        }
        if status.is_server_error()
            || status == StatusCode::TOO_MANY_REQUESTS
            || status == StatusCode::REQUEST_TIMEOUT
        {
            tracing::debug!(target: "origence::anyseek", operation, http_status = status.as_u16(),
                backend_request_id = request_id, backend_code = code.as_deref(),
                "AnySeek temporarily unavailable");
            return Err(transient());
        }
        // Never expose a backend body, URL, key, or parser diagnostic.
        if !status.is_success() {
            if withdrawal
                && status == StatusCode::BAD_REQUEST
                && response
                    .headers()
                    .get("x-anyseek-error-code")
                    .is_some_and(|code| code == GROUP_WITHDRAWAL_UNSUPPORTED)
            {
                return Ok((status, json!(GROUP_WITHDRAWAL_UNSUPPORTED)));
            }
            return Ok((status, Value::Null));
        }
        let mut bytes = Vec::new();
        while let Some(part) = response.chunk().await.map_err(|_| transient())? {
            if part.len() > MAX_RESPONSE.saturating_sub(bytes.len()) {
                return Err(unavailable());
            }
            bytes.extend_from_slice(&part);
        }
        let value: Value = tokio::task::spawn_blocking(move || serde_json::from_slice(&bytes))
            .await
            .map_err(|_| unavailable())?
            .map_err(|_| unavailable())?;
        Self::observe_result(&value, observation)?;
        Ok((status, value))
    }

    fn observe_result(
        value: &Value,
        observation: &mut Option<crate::retrieval_diagnostics::QueryObservation>,
    ) -> StorageResult<()> {
        if let Some(entry) = observation {
            if entry.mode == "point" {
                entry.returned_candidates = value["record_id"].as_str().map(|_| 1);
                entry.outcome = "response_received_not_authority_verified".into();
                return Ok(());
            }
            let backend: crate::retrieval_diagnostics::BackendQuery =
                serde_json::from_value(value["diagnostics"].clone()).map_err(|_| unavailable())?;
            if !backend.valid(
                &entry.mode,
                entry.backend_request_id.as_deref(),
                entry.checked_config.as_ref(),
            ) {
                entry.outcome = "invalid_backend_diagnostics".into();
                return Err(unavailable());
            }
            entry.visible_seq = value["visible_seq"].as_u64();
            entry.returned_candidates = value["hits"].as_array().map(Vec::len);
            if entry.visible_seq.is_none() {
                return Err(unavailable());
            }
            entry.backend = Some(backend);
            entry.outcome = "response_received_not_authority_verified".into();
        }
        Ok(())
    }

    /// Service health needs no configured tenant or placeholder collection.
    pub async fn check(&self) -> StorageResult<()> {
        self.check_ready_surfaces(&[], &[]).await
    }

    pub(crate) async fn check_ready_surfaces(
        &self,
        committed: &[Scope],
        profiles: &[(String, usize)],
    ) -> StorageResult<()> {
        let (status, version) = self.request_inner(None, Request::Live, &mut None).await?;
        if !status.is_success()
            || version
                .as_str()
                .is_none_or(|s| !crate::retrieval_diagnostics::version(s))
        {
            return Err(unavailable());
        }
        if profiles
            .iter()
            .any(|profile| self.embedding.as_ref() != Some(profile))
        {
            return Err(inconsistent());
        }
        let mut scopes: BTreeSet<_> = self.checked_scopes.lock().await.iter().copied().collect();
        scopes.extend(
            committed
                .iter()
                .map(|scope| (scope.tenant_id, scope.workspace_id)),
        );
        for (tenant_id, workspace_id) in scopes {
            self.check_scope(
                Scope {
                    tenant_id,
                    workspace_id,
                },
                false,
            )
            .await?;
        }
        Ok(())
    }

    async fn ensure_scope(&self, scope: Scope) -> StorageResult<()> {
        if !self
            .checked_scopes
            .lock()
            .await
            .contains(&(scope.tenant_id, scope.workspace_id))
        {
            self.check_scope(scope, true).await?;
        }
        Ok(())
    }

    /// Existing committed scopes pass create=false: missing data is never repaired.
    pub async fn check_scope(&self, scope: Scope, create: bool) -> StorageResult<()> {
        let mut scopes = self.checked_scopes.lock().await;
        let (mut status, mut info) = self
            .request_inner(Some(scope), Request::Info, &mut None)
            .await?;
        let uninitialized = create && !scopes.contains(&(scope.tenant_id, scope.workspace_id));
        // AnySeek hides unknown scoped IDs behind 403. Confirm absence through
        // the authenticated namespace listing; a bare authorization error never
        // grants permission to provision or reuse a collection.
        let absent = if uninitialized && status == StatusCode::FORBIDDEN {
            let (listed, collections) = self
                .request_inner(Some(scope), Request::List, &mut None)
                .await?;
            if !listed.is_success() {
                return Err(unavailable());
            }
            let collections = collections.as_array().ok_or_else(unavailable)?;
            if collections.iter().any(|item| item["id"].as_str().is_none()) {
                return Err(unavailable());
            }
            !collections
                .iter()
                .any(|item| item["id"] == Self::collection(scope))
        } else {
            status == StatusCode::NOT_FOUND
        };
        if uninitialized && absent {
            let config = match &self.embedding {
                Some((_, d)) => Self::vector_collection_config(*d)?,
                None => Self::collection_config(),
            };
            let epoch = operation_epoch()?;
            let nonce = format!(
                "oc-init-{}",
                hash(
                    serde_json::to_vec(&(
                        scope.tenant_id,
                        scope.workspace_id,
                        &config,
                        &self.embedding
                    ))
                    .map_err(|_| inconsistent())?
                )
            );
            let body = json!({"operation_id":{"epoch":epoch,"nonce":nonce},"collection_id":Self::collection(scope),"config":config,"embedding_space_id":self.embedding.as_ref().map(|(p,_)|p)});
            // A race or lost create response is settled only by a strict read.
            let created = self
                .request_inner(Some(scope), Request::Create(body), &mut None)
                .await;
            (status, info) = self
                .request_inner(Some(scope), Request::Info, &mut None)
                .await?;
            if !status.is_success() {
                created?;
                return Err(unavailable());
            }
        }
        if !status.is_success() {
            return Err(unavailable());
        }
        let expected = match &self.embedding {
            Some((_, d)) => Self::vector_collection_config(*d)?,
            None => Self::collection_config(),
        };
        if info["schema"] != expected["schema"]
            || info["name"] != FORMAT
            || info["text_normalization"] != "None"
            || info["vector_dimensions"]
                != self
                    .embedding
                    .as_ref()
                    .map_or(Value::Null, |(_, d)| json!(d))
            || info["analysis"]["format"] != "native-package-analysis:v1"
            || info["analysis"]["tokenizer"] != "TantivySimpleV1"
            || info["analysis"]["tokenizer_identity"]
                != "tantivy-simple-v1;tantivy=0.27.0;lowercase;no-stopwords;no-length-filter"
            || info["analysis"]["stop_words"] != "None"
            || info["analysis"]["stop_words_fingerprint"] != hash(b"\"None\"")
            || info["analysis"]["fingerprint"]
                .as_str()
                .is_none_or(|s| !crate::retrieval_diagnostics::digest(s))
            || info["version"]
                .as_str()
                .is_none_or(|s| !crate::retrieval_diagnostics::version(s))
            || info["limits"]["max_candidates"]
                .as_u64()
                .is_none_or(|n| n == 0)
            || info["embedding_space_id"]
                != self
                    .embedding
                    .as_ref()
                    .map_or(Value::Null, |(p, _)| json!(p))
        {
            return Err(StorageError::Conflict(
                "incompatible AnySeek retrieval collection".into(),
            ));
        }
        let checked = crate::retrieval_diagnostics::CheckedConfig {
            engine_version: info["version"].as_str().unwrap().to_owned(),
            analysis_fingerprint: info["analysis"]["fingerprint"].as_str().unwrap().to_owned(),
            embedding_space_sha256: self.embedding.as_ref().map(|(p, _)| hash(p)),
            max_candidates: info["limits"]["max_candidates"].as_u64().unwrap(),
        };
        #[cfg(feature = "host")]
        if let Some(binding) = &self.binding {
            binding
                .check_analysis(&checked.analysis_fingerprint)
                .await?;
        }
        if self.checked_config.get_or_init(|| checked.clone()) != &checked {
            return Err(inconsistent());
        }
        scopes.insert((scope.tenant_id, scope.workspace_id));
        Ok(())
    }

    async fn browse(
        &self,
        scope: Scope,
        filters: Vec<Value>,
        length: usize,
        offset: usize,
        fields: &[&str],
    ) -> StorageResult<Value> {
        let result = self
            .query_result(
                scope,
                json!({
                    "query":"", "operator":"and", "search_fields":["terms"], "filter":filters,
                    "fields":fields, "length":length, "offset":offset, "count":true,
                }),
            )
            .await?;
        if result["count_total"].as_u64().is_none() {
            return Err(unavailable());
        }
        Ok(result)
    }

    async fn query_result(&self, scope: Scope, body: Value) -> StorageResult<Value> {
        let (status, result) = self.request(scope, Request::Query(body)).await?;
        if !status.is_success() || !result["hits"].is_array() {
            return Err(unavailable());
        }
        Ok(result)
    }

    async fn publication_group(&self, scope: Scope, group: &str) -> StorageResult<GroupSnapshot> {
        if group.len() != 65
            || !group.starts_with('p')
            || !group[1..].bytes().all(|c| c.is_ascii_hexdigit())
        {
            return Err(inconsistent());
        }
        let (status, result) = self
            .request(scope, Request::ReadGroups(json!({"group_ids":[group]})))
            .await?;
        if !status.is_success() {
            return Err(unavailable());
        }
        let mut snapshot = decode_group_snapshots(result, &[group])
            .and_then(|mut snapshots| snapshots.pop())
            .ok_or_else(inconsistent)?;
        let rows = &mut snapshot.records;
        if rows.len() > MAX_GROUP {
            return Err(inconsistent());
        }
        let mut seen = HashSet::new();
        for row in rows.iter_mut() {
            let (id, doc) = decode_record(row, scope)?;
            if doc.publication != group
                || (doc.kind == "chunk" && doc.terms.is_none())
                || !seen.insert(id.clone())
            {
                return Err(inconsistent());
            }
            *row = json!({"record_id":id,"document":doc});
        }
        let anchors: Vec<_> = rows
            .iter()
            .filter(|r| !r["document"]["graph"].is_null())
            .collect();
        if anchors.len() > 1 {
            return Err(inconsistent());
        }
        if let Some(anchor) = anchors.first() {
            let d = &anchor["document"];
            if rows.iter().any(|r| {
                r["document"]["source_id"] != d["source_id"]
                    || r["document"]["source_version"] != d["source_version"]
                    || r["document"]["generation"] != d["generation"]
                    || r["document"]["chunk_id"].as_str() < d["chunk_id"].as_str()
            }) {
                return Err(inconsistent());
            }
        }
        rows.sort_by(|a, b| a["record_id"].as_str().cmp(&b["record_id"].as_str()));
        Ok(snapshot)
    }

    /// Publish one immutable <=64-chunk group using the saved operation epoch.
    pub async fn upsert(
        &self,
        scope: Scope,
        entries: Vec<FullTextEntry>,
        epoch: u64,
    ) -> StorageResult<()> {
        self.upsert_combined(scope, entries, Vec::new(), epoch)
            .await
    }

    /// Publish lexical and optional vector data together under the durable retry identity.
    pub async fn upsert_combined(
        &self,
        scope: Scope,
        entries: Vec<FullTextEntry>,
        vectors: Vec<VectorEntry>,
        epoch: u64,
    ) -> StorageResult<()> {
        self.upsert_with_graph(scope, entries, vectors, None, epoch)
            .await
    }

    /// Publish chunks and owner-bound graph support in one bounded atomic group.
    pub async fn upsert_with_graph(
        &self,
        scope: Scope,
        entries: Vec<FullTextEntry>,
        vectors: Vec<VectorEntry>,
        graph: Option<GraphPublication>,
        epoch: u64,
    ) -> StorageResult<()> {
        if entries.len() > MAX_GROUP || (entries.is_empty() && graph.is_some()) {
            return Err(invalid("invalid AnySeek publication chunk count"));
        }
        let mut vector_map = HashMap::new();
        for vector in vectors {
            if self.embedding.as_ref() != Some(&(vector.profile.clone(), vector.dimension))
                || vector.embedding.len() != vector.dimension
                || vector.embedding.iter().any(|v| !v.is_finite())
                || vector.embedding.iter().all(|v| *v == 0.0)
                || vector_map.insert(vector.id, vector).is_some()
            {
                return Err(invalid("invalid publication embedding"));
            }
        }
        if entries.is_empty() {
            return if vector_map.is_empty() {
                Ok(())
            } else {
                Err(inconsistent())
            };
        }
        let (group, records, digest) = tokio::task::spawn_blocking(move || -> StorageResult<_> {
            let graph = graph::prepare(graph, &entries)?;
            let mut docs = BTreeMap::new();
            let mut remaining = MAX_REQUEST;
            for entry in entries {
                if entry.source.version <= 0 || entry.generation <= 0 {
                    return Err(invalid("invalid full-text publication version"));
                }
                let terms = encode_terms(&entry.search_terms, remaining)?;
                remaining -= terms.len();
                let summary_terms = entry
                    .payload
                    .summary
                    .as_ref()
                    .map(|summary| encode_terms(&crate::parsing::lexical(&summary.text), remaining))
                    .transpose()?;
                remaining -= summary_terms.as_ref().map_or(0, String::len);
                let vector = vector_map.remove(&entry.id);
                if vector
                    .as_ref()
                    .is_some_and(|v| v.source != entry.source || v.generation != entry.generation)
                {
                    return Err(inconsistent());
                }
                let doc = Document {
                    format: FORMAT.into(),
                    kind: "chunk".into(),
                    tenant: scope.tenant_id,
                    workspace: scope.workspace_id,
                    chunk_id: entry.id,
                    source_id: entry.source.source_id,
                    source_version: entry.source.version.to_string(),
                    generation: entry.generation.to_string(),
                    publication: String::new(),
                    payload: Some(entry.payload),
                    terms: Some(terms),
                    summary_terms,
                    profile: vector.as_ref().map(|v| v.profile.clone()),
                    dimension: vector.as_ref().map(|v| v.dimension.to_string()),
                    vector: vector.map(|v| v.embedding),
                    graph: None,
                    graph_keys: None,
                    endpoint_ids: None,
                };
                let id = record_id(&doc);
                if let Some(old) = docs.insert(id, doc.clone())
                    && old != doc
                {
                    return Err(inconsistent());
                }
            }
            if !vector_map.is_empty() {
                return Err(inconsistent());
            }
            graph::attach(&mut docs, graph)?;
            let group = format!(
                "p{}",
                hash(docs.keys().cloned().collect::<Vec<_>>().join(":"))
            );
            let records: Vec<Value> = docs
                .into_iter()
                .map(|(id, mut doc)| {
                    doc.publication = group.clone();
                    json!({"record_id":id,"document":doc})
                })
                .collect();
            let digest = hash(serde_json::to_vec(&records).map_err(|_| unavailable())?);
            Ok((group, records, digest))
        })
        .await
        .map_err(|_| unavailable())??;
        // A matching group settles a lost response without a new write. Startup
        // cleanup may have cleared an uncommitted projection; its active job
        // can rebuild the empty group under a new CAS and the saved epoch.
        let current = self.publication_group(scope, &group).await?;
        if current.records == records {
            return Ok(());
        }
        if !current.records.is_empty() {
            return Err(inconsistent());
        }
        let expected_version = current.version.unwrap_or(0);
        let next_version = expected_version.checked_add(1).ok_or_else(inconsistent)?;
        let nonce = format!("origence:{}", hash(format!("{expected_version}:{digest}")));
        let request = json!({"operation_id":{"epoch":epoch,"nonce":nonce},"group_id":group,"expected_group_version":expected_version,"records":records});
        let (status, result) = self.request(scope, Request::ReplaceGroup(request)).await?;
        if !status.is_success() {
            return Err(unavailable());
        }
        if result["atomic"] != true
            || result["operation_id"]["epoch"] != epoch
            || result["operation_id"]["nonce"] != nonce
            || result["receipt"]["group_id"] != group
            || result["receipt"]["group_version"].as_u64() != Some(next_version)
            || result["receipt"]["record_count"].as_u64() != Some(records.len() as u64)
        {
            return Err(inconsistent());
        }
        Ok(())
    }

    /// Preflight every eligible identity before ranking, then recheck each hit.
    /// The caller must still perform final live authority/permission checks.
    pub async fn search(
        &self,
        query: FullTextQuery,
        expected: &HashMap<Uuid, SourceVersion>,
    ) -> StorageResult<Vec<FullTextHit>> {
        let (body, _) = self.search_lexical(query, expected, false, None).await?;
        Ok(body)
    }

    pub(crate) async fn search_lexical(
        &self,
        query: FullTextQuery,
        expected: &HashMap<Uuid, SourceVersion>,
        summaries: bool,
        validated: Option<&CandidatePreflight<'_>>,
    ) -> StorageResult<(Vec<FullTextHit>, Vec<FullTextHit>)> {
        let candidates = ChunkCandidates::new(
            query.scope,
            query.generation,
            query.artifact_ids,
            query.limit,
            expected,
        )?;
        if candidates.ids.is_empty() || query.limit == 0 || query.search_terms.trim().is_empty() {
            return Ok((Vec::new(), Vec::new()));
        }
        if !validated.is_some_and(|proof| proof.0 == candidates) {
            self.preflight_candidates(&candidates, None, false).await?;
        }
        let terms = encode_terms(&query.search_terms, MAX_REQUEST)?;
        let summaries = if summaries {
            self.score_full_text(&candidates, &terms, "summary_terms", query.limit)
                .await?
        } else {
            Vec::new()
        };
        let body = self
            .score_full_text(&candidates, &terms, "terms", query.limit)
            .await?;
        Ok((body, summaries))
    }

    async fn preflight_candidates(
        &self,
        candidates: &ChunkCandidates<'_>,
        vector: Option<VectorSpace<'_>>,
        shared_with_lexical: bool,
    ) -> StorageResult<()> {
        // A vector-only filter could hide an extra Record that would have
        // failed the lexical completeness check for the same candidate ID.
        let preflight_filters = if shared_with_lexical { None } else { vector };
        let fields = metadata_fields(vector.is_some());
        for batch in candidates.ids.chunks(MAX_GROUP) {
            let result = self
                .browse(
                    candidates.scope,
                    candidates.filters(batch, preflight_filters),
                    batch.len() + 1,
                    0,
                    &fields,
                )
                .await?;
            let hits = result["hits"].as_array().unwrap();
            if result["count_total"].as_u64() != Some(batch.len() as u64)
                || hits.len() != batch.len()
            {
                return Err(unavailable());
            }
            let mut seen = HashSet::new();
            for hit in hits {
                let (_, doc) = decode_record(&hit["record"], candidates.scope)?;
                candidates.check(&doc, batch, &mut seen)?;
                if vector.is_some_and(|space| !space.matches(&doc)) {
                    return Err(if shared_with_lexical {
                        unavailable() // The vector filter would have excluded it.
                    } else {
                        inconsistent()
                    });
                }
            }
        }
        Ok(())
    }

    async fn score_full_text(
        &self,
        candidates: &ChunkCandidates<'_>,
        terms: &str,
        field: &str,
        limit: usize,
    ) -> StorageResult<Vec<FullTextHit>> {
        let result = self
            .query_result(
                candidates.scope,
                json!({
                    "query":terms, "operator":"and", "search_fields":[field],
                    "filter":candidates.filters(&candidates.ids, None),
                    "fields":META, "length":limit, "offset":0, "count":false,
                }),
            )
            .await?;
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        let hits = result["hits"].as_array().unwrap();
        if hits.len() > limit {
            return Err(inconsistent());
        }
        for hit in hits {
            let (_, doc) = decode_record(&hit["record"], candidates.scope)?;
            let source = candidates.check(&doc, &candidates.ids, &mut seen)?;
            out.push(FullTextHit {
                id: doc.chunk_id,
                source,
                score: candidate_score(hit)?,
            });
        }
        Ok(out)
    }

    /// Vector candidates from the same scoped, versioned projection as lexical search.
    pub async fn search_vector(
        &self,
        query: VectorQuery,
        expected: &HashMap<Uuid, SourceVersion>,
    ) -> StorageResult<Vec<VectorHit>> {
        let (hits, _) = self.search_vector_validated(query, expected, None).await?;
        Ok(hits)
    }

    pub(crate) async fn search_vector_validated<'a>(
        &self,
        query: VectorQuery,
        expected: &'a HashMap<Uuid, SourceVersion>,
        lexical: Option<(&[Uuid], &HashMap<Uuid, SourceVersion>)>,
    ) -> StorageResult<(Vec<VectorHit>, Option<CandidatePreflight<'a>>)> {
        if self.embedding.as_ref() != Some(&(query.profile.clone(), query.dimension))
            || query.embedding.len() != query.dimension
            || query.embedding.iter().any(|v| !v.is_finite())
            || query.embedding.iter().all(|v| *v == 0.0)
        {
            return Err(invalid("invalid query embedding"));
        }
        let candidates = ChunkCandidates::new(
            query.scope,
            query.generation,
            query.artifact_ids,
            query.limit,
            expected,
        )?;
        if candidates.ids.is_empty() || query.limit == 0 {
            return Ok((Vec::new(), None));
        }
        let dimension = query.dimension.to_string();
        let vector = Some(VectorSpace {
            profile: &query.profile,
            dimension: &dimension,
        });
        let shared = lexical
            .is_some_and(|(ids, sources)| candidates.ids == ids && candidates.sources == sources);
        self.preflight_candidates(&candidates, vector, shared)
            .await?;
        let filters = candidates.filters(&candidates.ids, vector);
        let result = self
            .query_result(
                query.scope,
                json!({
                    "query_vector":query.embedding, "all":true, "filter":filters,
                    "fields":metadata_fields(true), "length":query.limit, "count":false,
                }),
            )
            .await?;
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        let hits = result["hits"].as_array().unwrap();
        if hits.len() > query.limit {
            return Err(inconsistent());
        }
        for hit in hits {
            let (_, doc) = decode_record(&hit["record"], candidates.scope)?;
            let source = candidates.check(&doc, &candidates.ids, &mut seen)?;
            if vector.is_some_and(|space| !space.matches(&doc)) {
                return Err(inconsistent());
            }
            out.push(VectorHit {
                id: doc.chunk_id,
                source,
                score: candidate_score(hit)?,
            });
        }
        Ok((out, shared.then_some(CandidatePreflight(candidates))))
    }

    /// Reconcile orphan removal against a current group version. A lost cleanup
    /// response is resolved by reading current membership before another CAS.
    pub async fn delete_objects(&self, scope: Scope, ids: Vec<Uuid>) -> StorageResult<()> {
        let ids: HashSet<Uuid> = ids.into_iter().collect();
        if ids.is_empty() {
            return Ok(());
        }
        let wanted: Vec<_> = ids.iter().copied().collect();
        let mut groups = HashMap::<String, HashSet<String>>::new();
        let fields = metadata_fields(true);
        for batch in wanted.chunks(MAX_GROUP) {
            let mut filters = scope_filters(scope);
            filters.push(filter("kind", ["chunk".into()]));
            filters.push(filter("chunk_id", batch.iter().map(Uuid::to_string)));
            let mut offset = 0;
            loop {
                let result = self
                    .browse(scope, filters.clone(), MAX_GROUP, offset, &fields)
                    .await?;
                let count = result["count_total"].as_u64().unwrap();
                if count > MAX_CANDIDATES as u64 {
                    return Err(unavailable());
                }
                let hits = result["hits"].as_array().unwrap();
                for hit in hits {
                    let (record_id, doc) = decode_record(&hit["record"], scope)?;
                    if doc.kind != "chunk" || !ids.contains(&doc.chunk_id) {
                        return Err(inconsistent());
                    }
                    groups.entry(doc.publication).or_default().insert(record_id);
                }
                offset += hits.len();
                if offset as u64 >= count {
                    break;
                }
                if hits.is_empty() {
                    return Err(unavailable());
                }
            }
        }
        for (group, mut selected) in groups {
            let snapshot = self.publication_group(scope, &group).await?;
            let version = snapshot.version.ok_or_else(inconsistent)?;
            let next_version = version.checked_add(1).ok_or_else(inconsistent)?;
            let rows = snapshot.records;
            for row in &rows {
                if let Some(id) = row["record_id"].as_str() {
                    selected.remove(id);
                }
            }
            // Discovery uses a separate cut. Recheck its selected members before
            // reporting cleanup success or writing under this group's CAS.
            if !selected.is_empty() {
                return Err(unavailable());
            }
            let mut retained = Vec::new();
            let mut removed = Vec::new();
            let mut removed_anchor = false;
            for row in &rows {
                let chunk = serde_json::from_value::<Uuid>(row["document"]["chunk_id"].clone())
                    .map_err(|_| inconsistent())?;
                if ids.contains(&chunk) {
                    removed.push(row["record_id"].as_str().ok_or_else(inconsistent)?);
                    removed_anchor |= !row["document"]["graph"].is_null();
                } else {
                    retained.push(row);
                }
            }
            if removed_anchor && !retained.is_empty() {
                return Err(invalid(
                    "graph anchor cleanup requires complete source publication",
                ));
            }
            if removed.is_empty() {
                continue;
            }
            let epoch = operation_epoch()?;
            let withdrawn = if retained.is_empty() {
                None
            } else {
                let intent = serde_json::to_vec(&json!([group, version, removed]))
                    .map_err(|_| unavailable())?;
                let request = Request::WithdrawGroup(json!({
                    "operation_id": {"epoch": epoch, "nonce": format!("withdraw:{}", hash(intent))},
                    "group_id": group, "expected_group_version": version, "record_ids": removed,
                }));
                // This error code is emitted before the engine accepts a write.
                match self.request(scope, request).await? {
                    (StatusCode::BAD_REQUEST, result) if result == GROUP_WITHDRAWAL_UNSUPPORTED => {
                        None
                    }
                    response => Some(response),
                }
            };
            let (status, result) = match withdrawn {
                Some(response) => response,
                None => {
                    let intent = serde_json::to_vec(&json!([group, version, retained]))
                        .map_err(|_| unavailable())?;
                    let request = Request::ReplaceGroup(json!({
                        "operation_id": {"epoch": epoch, "nonce": format!("cleanup:{}", hash(intent))},
                        "group_id": group, "expected_group_version": version, "records": retained,
                    }));
                    self.request(scope, request).await?
                }
            };
            if !status.is_success() {
                return Err(unavailable());
            }
            if result["atomic"] != true
                || result["receipt"]["group_id"] != group
                || result["receipt"]["group_version"].as_u64() != Some(next_version)
                || result["receipt"]["record_count"].as_u64() != Some(retained.len() as u64)
            {
                return Err(inconsistent());
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod unified_tests {
    use super::*;
    fn store() -> AnySeekFullTextStore {
        AnySeekFullTextStore::new(
            AnySeekConfig::new("http://127.0.0.1:1", "test")
                .unwrap()
                .with_embedding("fixed-profile".into(), 2)
                .unwrap(),
        )
        .unwrap()
    }
    #[test]
    fn unified_schema_and_binding_pin_embedding_space() {
        let config = AnySeekFullTextStore::vector_collection_config(2).unwrap();
        assert_eq!(config["vector"]["dimensions"], 2);
        assert!(
            config["schema"]
                .as_array()
                .unwrap()
                .iter()
                .any(|f| f["field"] == "vector" && f["index_vector"] == true)
        );
        assert!(AnySeekFullTextStore::vector_collection_config(0).is_err());
        assert!(
            AnySeekConfig::new("http://127.0.0.1:1", "key")
                .unwrap()
                .with_embedding(String::new(), 2)
                .is_err()
        );
        #[cfg(feature = "host")]
        assert_eq!(
            AnySeekConfig::new("http://127.0.0.1:1", "test")
                .unwrap()
                .with_embedding("fixed-profile".into(), 2)
                .unwrap()
                .binding_identity()["embedding"],
            json!(["fixed-profile", 2])
        );
    }
    #[cfg(feature = "embedded-anyseek")]
    #[tokio::test]
    async fn embedded_vector_and_graph_share_the_local_record() {
        use crate::types::{Entity, GraphExtraction, Relation};

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("anyseek");
        let open = |create| {
            AnySeekFullTextStore::open_configured(
                AnySeekConfig::embedded()
                    .with_embedding("local:v1".into(), 2)
                    .unwrap(),
                &root,
                create,
            )
        };
        let store = open(true).await.unwrap();
        let scope = Scope {
            tenant_id: Uuid::new_v4(),
            workspace_id: Uuid::new_v4(),
        };
        let id = Uuid::from_u128(1);
        let sibling = Uuid::from_u128(2);
        let source = SourceVersion {
            source_id: Uuid::new_v4(),
            version: 1,
        };
        let graph = GraphPublication {
            source,
            generation: 1,
            graph: GraphExtraction {
                entities: ["connection", "timeout"]
                    .into_iter()
                    .map(|name| Entity {
                        name: name.into(),
                        entity_type: "concept".into(),
                        description: String::new(),
                    })
                    .collect(),
                relations: vec![Relation {
                    source: "connection".into(),
                    predicate: "raises".into(),
                    target: "timeout".into(),
                }],
            },
        };
        let full_text = FullTextEntry {
            id,
            source,
            generation: 1,
            search_terms: "connection timeout".into(),
            payload: super::super::ChunkPayload {
                content: "连接超时".into(),
                locator: json!({}),
                summary: None,
            },
        };
        let vector = VectorEntry {
            id,
            source,
            generation: 1,
            profile: "local:v1".into(),
            dimension: 2,
            embedding: vec![0.1, 0.3],
        };
        store
            .upsert_with_graph(
                scope,
                vec![
                    full_text.clone(),
                    FullTextEntry {
                        id: sibling,
                        ..full_text
                    },
                ],
                vec![vector],
                Some(graph),
                operation_epoch().unwrap(),
            )
            .await
            .unwrap();
        let query = VectorQuery {
            scope,
            artifact_ids: Some(vec![id]),
            generation: 1,
            profile: "local:v1".into(),
            dimension: 2,
            embedding: vec![0.1, 0.3],
            limit: 1,
        };
        assert_eq!(
            store
                .search_vector(query, &[(id, source)].into())
                .await
                .unwrap()[0]
                .id,
            id
        );
        let seeds = store
            .graph_seed_candidates(scope, "connection")
            .await
            .unwrap();
        assert_eq!(seeds.len(), 1);
        let neighbors = store.graph_neighbors(scope, &[seeds[0].id]).await.unwrap();
        assert_eq!(neighbors[0].to_name, "timeout");
        assert_eq!(
            store.read_payloads(scope, &[id]).await.unwrap()[&id].content,
            "连接超时"
        );
        assert_eq!(
            store
                .read_payload(scope, id, source, 1)
                .await
                .unwrap()
                .content,
            "连接超时"
        );
        let initial = store
            .browse(
                scope,
                scope_filters(scope),
                MAX_GROUP,
                0,
                &["publication", "chunk_id"],
            )
            .await
            .unwrap();
        let group = initial["hits"][0]["record"]["document"]["publication"]
            .as_str()
            .unwrap();
        let read_group = || Request::ReadGroups(json!({"group_ids": [group]}));
        let (_, before) = store.request(scope, read_group()).await.unwrap();
        let retained = before["groups"][0]["records"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["document"]["chunk_id"] == id.to_string())
            .unwrap();
        assert_eq!(retained["version"], 1);
        assert!(matches!(
            store.delete_objects(scope, vec![id]).await,
            Err(StorageError::InvalidArgument(_))
        ));
        store.delete_objects(scope, vec![sibling]).await.unwrap();
        let stale = Request::WithdrawGroup(json!({
            "operation_id": {"epoch": operation_epoch().unwrap(), "nonce": "stale-test"},
            "group_id": group, "expected_group_version": 1, "record_ids": [retained["record_id"]],
        }));
        assert_eq!(
            store.request(scope, stale).await.unwrap().0,
            StatusCode::CONFLICT
        );
        store.shutdown().await.unwrap();
        drop(store);
        let store = open(false).await.unwrap();
        store.delete_objects(scope, vec![sibling]).await.unwrap();
        let (status, after) = store.request(scope, read_group()).await.unwrap();
        assert_eq!(status, StatusCode::OK);
        assert_eq!(after["groups"][0]["group_version"], 2);
        assert_eq!(after["groups"][0]["records"], json!([retained]));
        store.delete_objects(scope, vec![id]).await.unwrap();
        assert!(matches!(
            store.read_payload(scope, id, source, 1).await,
            Err(StorageError::Unavailable(_))
        ));
        assert!(
            store
                .graph_seed_candidates(scope, "connection")
                .await
                .unwrap()
                .is_empty()
        );
        store.shutdown().await.unwrap();
    }

    #[cfg(feature = "host")]
    #[test]
    fn binding_pins_workspace_routing_and_allows_service_credential_rotation() {
        let make = |key| {
            AnySeekConfig::new("http://127.0.0.1:8080", key)
                .unwrap()
                .binding_identity()
        };
        let selected = make("service-key-one");
        assert_eq!(selected, make("service-key-two"));
        assert_eq!(selected["format"], "origence-content-backend-v2");
        assert_eq!(
            selected["routing"],
            "tenant-uuid/workspace-ws-simple-uuid-v1"
        );
        assert!(!selected.to_string().contains("service-key"));
        assert!(selected.get("tenant").is_none());
        assert!(selected.get("collection").is_none());
    }
    #[tokio::test]
    async fn vector_validation_rejects_before_transport() {
        let scope = Scope {
            tenant_id: Uuid::new_v4(),
            workspace_id: Uuid::new_v4(),
        };
        let source = SourceVersion {
            source_id: Uuid::new_v4(),
            version: 1,
        };
        for embedding in [vec![0.0, 0.0], vec![f32::NAN, 1.0], vec![1.0]] {
            let entry = VectorEntry {
                id: Uuid::new_v4(),
                embedding: embedding.clone(),
                profile: "fixed-profile".into(),
                dimension: 2,
                generation: 1,
                source,
            };
            assert!(matches!(
                store().upsert_combined(scope, vec![], vec![entry], 0).await,
                Err(StorageError::InvalidArgument(_))
            ));
            let query = VectorQuery {
                scope,
                artifact_ids: Some(vec![]),
                profile: "fixed-profile".into(),
                dimension: 2,
                generation: 1,
                embedding,
                limit: 10,
            };
            assert!(matches!(
                store().search_vector(query, &HashMap::new()).await,
                Err(StorageError::InvalidArgument(_))
            ));
        }
        let orphan = VectorEntry {
            id: Uuid::new_v4(),
            embedding: vec![1.0, 0.0],
            profile: "fixed-profile".into(),
            dimension: 2,
            generation: 1,
            source,
        };
        assert!(matches!(
            store()
                .upsert_combined(scope, vec![], vec![orphan], 0)
                .await,
            Err(StorageError::Conflict(_))
        ));
    }
}
