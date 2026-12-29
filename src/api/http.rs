use crate::{
    error::{AppError, Result},
    member_memory::{MemberMemoryInput, MemberMemoryWithdrawal},
    service::Service,
    storage::{DomainTx, Permission},
    types::*,
};
use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::IntoResponse,
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

pub fn router(service: Service) -> Router {
    router_with_mcp(service, super::McpHttpConfig::default())
}

pub fn router_with_mcp(service: Service, config: super::McpHttpConfig) -> Router {
    let mcp = super::mcp_http::router(service.clone(), config);
    Router::new()
        .route(
            "/health/live",
            get(|| async { Json(json!({"status":"ok"})) }),
        )
        .route("/health/ready", get(ready))
        .route("/v1/whoami", get(whoami))
        .route("/v1/workspaces", get(workspaces))
        .route("/v1/key/rotate", post(rotate_member_key))
        .route("/v1/session", get(private_session))
        .route("/v1/session-threads", get(session_threads))
        .route(
            "/v1/sessions/{session_id}/threads/{thread_id}/turns",
            get(session_thread_turns),
        )
        .route("/admin/memory-properties", post(register_memory_property))
        .route("/v1/memory-properties/{predicate}", get(memory_property))
        .route("/v1/memories/identified", post(identified_memory))
        .route("/v1/memories/semantic", post(semantic_memory))
        .route("/v1/memories/lookup", post(lookup_memory))
        .route("/v1/memories/retain", post(retain_memory))
        .route("/v1/memories/private", post(save_member_memory))
        .route(
            "/v1/memories/private/preferences",
            get(private_preferences).post(set_private_preferences),
        )
        .route(
            "/v1/memories/private/{id}",
            get(member_memory).delete(withdraw_member_memory),
        )
        .route(
            "/v1/memories/long-term/lookup",
            post(recall_long_term_memory),
        )
        .route(
            "/v1/memories/long-term/{id}",
            get(recall_long_term_memory_by_id),
        )
        .route("/v1/captures/semantic", post(semantic_capture))
        .route("/v1/knowledge", post(knowledge))
        .route(
            "/v1/knowledge-bases",
            get(knowledge_bases).post(create_knowledge_base),
        )
        .merge(super::global_knowledge::routes())
        .merge(super::memory_promotion::routes())
        .merge(super::knowledge_review::routes())
        .route(
            "/v1/sessions/{session_id}/turns",
            post(archive_turn).get(session_turns),
        )
        .route(
            "/v1/sessions/{session_id}/turns/{turn_id}",
            get(session_turn),
        )
        .route(
            "/v1/sessions/{session_id}/turns/{turn_id}/feedback",
            post(record_feedback).get(session_feedback),
        )
        .route("/v1/improvements/{id}", get(improvement))
        .route("/v1/learnings/{id}", get(learning))
        .route("/v1/search", post(search))
        .route("/v1/context", post(context_bundle))
        .route("/v1/resolve", post(resolve))
        .route("/v1/assets", get(assets))
        .route("/v1/assets/{id}", get(asset).delete(delete_asset))
        .route("/v1/assets/{id}/restore", post(restore))
        .route("/v1/events/{id}", get(source_event).delete(delete_event))
        .route("/v1/jobs/{id}", get(job))
        .route("/v1/jobs/{id}/{action}", post(job_action))
        .route("/v1/files", post(upload))
        .route("/v1/files/{id}", get(file).delete(delete_file))
        .merge(super::foundation::routes())
        .merge(super::deployment::routes())
        .merge(super::derived::routes())
        .layer(DefaultBodyLimit::max(crate::parsing::MAX_FILE))
        .with_state(service)
        .merge(mcp)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CursorPage {
    pub(super) after: Option<Uuid>,
    pub(super) limit: Option<usize>,
}

pub(super) fn uncached_json(value: impl serde::Serialize) -> impl IntoResponse {
    ([(header::CACHE_CONTROL, "no-store")], Json(value))
}

pub(super) fn token(h: &HeaderMap) -> Result<&str> {
    h.get("Authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or(AppError::Unauthorized)
}
pub(super) fn key(h: &HeaderMap) -> Result<&str> {
    h.get("Idempotency-Key")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| AppError::Invalid("Idempotency-Key is required for mutations".into()))
}
pub(super) async fn auth(s: &Service, h: &HeaderMap) -> Result<AuthContext> {
    let token = token(h)?;
    let mut selections = h.get_all("x-origence-workspace").iter();
    let workspace = selections
        .next()
        .map(|value| {
            value
                .to_str()
                .ok()
                .and_then(|id| Uuid::parse_str(id).ok())
                .filter(|id| !id.is_nil())
                .ok_or_else(|| {
                    AppError::Invalid("X-Origence-Workspace must be a workspace UUID".into())
                })
        })
        .transpose()?;
    if selections.next().is_some() {
        return Err(AppError::Invalid(
            "X-Origence-Workspace must occur once".into(),
        ));
    }
    s.auth_workspace(token, workspace).await
}

async fn rotate_member_key(
    State(service): State<Service>,
    headers: HeaderMap,
) -> Result<impl IntoResponse> {
    let auth = auth(&service, &headers).await?;
    Ok(uncached_json(json!(
        service.rotate_member_key(&auth).await?
    )))
}
async fn ready(State(s): State<Service>) -> impl IntoResponse {
    if s.ready().await {
        (StatusCode::OK, Json(json!({"status":"ready"})))
    } else {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"status":"unavailable"})),
        )
    }
}
async fn private_preferences(State(s): State<Service>, h: HeaderMap) -> Result<impl IntoResponse> {
    Ok(uncached_json(
        s.private_preferences(&auth(&s, &h).await?).await?,
    ))
}
async fn set_private_preferences(
    State(s): State<Service>,
    h: HeaderMap,
    Json(input): Json<crate::consolidation::preferences::SetPreferences>,
) -> Result<impl IntoResponse> {
    Ok(uncached_json(
        s.set_private_preferences(&auth(&s, &h).await?, key(&h)?, input)
            .await?,
    ))
}
async fn register_memory_property(
    State(s): State<Service>,
    h: HeaderMap,
    Json(i): Json<crate::memory_semantics::MemoryProperty>,
) -> Result<Json<Value>> {
    Ok(Json(
        s.register_memory_property(&auth(&s, &h).await?, key(&h)?, i)
            .await?,
    ))
}
async fn memory_property(
    State(s): State<Service>,
    h: HeaderMap,
    Path(predicate): Path<String>,
) -> Result<Json<Value>> {
    Ok(Json(
        s.memory_property(&auth(&s, &h).await?, &predicate).await?,
    ))
}
async fn semantic_memory(
    State(s): State<Service>,
    h: HeaderMap,
    Json(i): Json<crate::memory_semantics::SemanticMemoryInput>,
) -> Result<Json<Value>> {
    Ok(Json(
        s.semantic_memory(&auth(&s, &h).await?, key(&h)?, i).await?,
    ))
}
async fn identified_memory(
    State(s): State<Service>,
    h: HeaderMap,
    Json(i): Json<IdentifiedMemoryInput>,
) -> Result<Json<Value>> {
    Ok(Json(
        s.identified_memory(&auth(&s, &h).await?, key(&h)?, i)
            .await?,
    ))
}
async fn lookup_memory(
    State(s): State<Service>,
    h: HeaderMap,
    Json(identity): Json<crate::memory_identity::MemoryIdentity>,
) -> Result<Json<Value>> {
    Ok(Json(s.lookup_memory(&auth(&s, &h).await?, identity).await?))
}
async fn retain_memory(
    State(s): State<Service>,
    h: HeaderMap,
    Json(input): Json<crate::long_term_memory::LongTermRetainInput>,
) -> Result<Json<Value>> {
    Ok(Json(
        s.retain_long_term_memory(&auth(&s, &h).await?, key(&h)?, input)
            .await?,
    ))
}
async fn save_member_memory(
    State(s): State<Service>,
    h: HeaderMap,
    Json(input): Json<MemberMemoryInput>,
) -> Result<impl IntoResponse> {
    Ok(uncached_json(
        s.save_member_memory(&auth(&s, &h).await?, key(&h)?, input)
            .await?,
    ))
}
async fn member_memory(
    State(s): State<Service>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Query(query): Query<Version>,
) -> Result<impl IntoResponse> {
    Ok(uncached_json(json!(
        s.member_memory(&auth(&s, &h).await?, id, query.version)
            .await?
    )))
}
async fn withdraw_member_memory(
    State(s): State<Service>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(input): Json<MemberMemoryWithdrawal>,
) -> Result<impl IntoResponse> {
    Ok(uncached_json(
        s.withdraw_member_memory(&auth(&s, &h).await?, key(&h)?, id, input)
            .await?,
    ))
}

async fn recall_long_term_memory(
    State(s): State<Service>,
    h: HeaderMap,
    Json(input): Json<crate::consolidation::RecallInput>,
) -> Result<Json<crate::consolidation::MemoryView>> {
    Ok(Json(
        s.recall_long_term_memory(&auth(&s, &h).await?, input)
            .await?,
    ))
}
async fn recall_long_term_memory_by_id(
    State(s): State<Service>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Query(query): Query<crate::consolidation::RecallVersion>,
) -> Result<Json<crate::consolidation::MemoryView>> {
    Ok(Json(
        s.recall_long_term_memory_by_id(&auth(&s, &h).await?, id, query)
            .await?,
    ))
}
async fn semantic_capture(
    State(s): State<Service>,
    h: HeaderMap,
    Json(i): Json<crate::semantic_capture::SemanticCaptureInput>,
) -> Result<Json<Value>> {
    Ok(Json(
        s.semantic_capture(&auth(&s, &h).await?, key(&h)?, i)
            .await?,
    ))
}
async fn knowledge(
    State(s): State<Service>,
    h: HeaderMap,
    Json(i): Json<KnowledgeInput>,
) -> Result<Json<Value>> {
    Ok(Json(s.knowledge(&auth(&s, &h).await?, key(&h)?, i).await?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct KnowledgeBaseInput {
    pub(super) name: String,
}

async fn knowledge_bases(
    State(service): State<Service>,
    headers: HeaderMap,
    Query(page): Query<CursorPage>,
) -> Result<impl IntoResponse> {
    Ok(uncached_json(
        service
            .list_knowledge_bases(
                &auth(&service, &headers).await?,
                page.after.unwrap_or_default(),
                page.limit.unwrap_or(50),
            )
            .await?,
    ))
}

async fn create_knowledge_base(
    State(service): State<Service>,
    headers: HeaderMap,
    Json(input): Json<KnowledgeBaseInput>,
) -> Result<impl IntoResponse> {
    Ok(uncached_json(
        service
            .create_knowledge_base(
                &auth(&service, &headers).await?,
                key(&headers)?,
                &input.name,
            )
            .await?,
    ))
}
async fn search(
    State(s): State<Service>,
    h: HeaderMap,
    Json(i): Json<SearchInput>,
) -> Result<Json<Value>> {
    Ok(Json(s.search(&auth(&s, &h).await?, i).await?))
}
async fn resolve(
    State(s): State<Service>,
    h: HeaderMap,
    Json(i): Json<ResolveInput>,
) -> Result<Json<Value>> {
    Ok(Json(s.resolve(&auth(&s, &h).await?, i).await?))
}
#[derive(Deserialize)]
struct Version {
    version: Option<i32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AssetPage {
    kind: String,
    asset_ids: Option<String>,
    memory_filter: Option<String>,
    knowledge_base_id: Option<Uuid>,
    after: Option<Uuid>,
    limit: Option<usize>,
}

async fn assets(
    State(s): State<Service>,
    h: HeaderMap,
    Query(page): Query<AssetPage>,
) -> Result<Json<Value>> {
    if let Some(ids) = page.asset_ids {
        let invalid = || AppError::Invalid("invalid knowledge asset selection".into());
        let library = page.knowledge_base_id.ok_or_else(invalid)?;
        if page.kind != "knowledge"
            || page.memory_filter.is_some()
            || page.limit.is_some()
            || page.after.is_some()
        {
            return Err(invalid());
        }
        let ids = ids
            .split(',')
            .take(101)
            .map(|id| Uuid::parse_str(id).map_err(|_| invalid()))
            .collect::<Result<Vec<_>>>()?;
        return Ok(Json(
            s.knowledge_publications(&auth(&s, &h).await?, library, &ids)
                .await?,
        ));
    }
    if let Some(filter) = page.memory_filter {
        if page.kind != "memory" || filter.len() > 16384 || page.knowledge_base_id.is_some() {
            return Err(AppError::Invalid("invalid memory filter".into()));
        }
        let filter = serde_json::from_str::<crate::memory_identity::MemoryCatalogFilter>(&filter)
            .map_err(|_| AppError::Invalid("invalid memory filter".into()))?;
        return Ok(Json(
            s.list_memories(
                &auth(&s, &h).await?,
                &filter,
                page.after.unwrap_or_default(),
                page.limit.unwrap_or(50),
            )
            .await?,
        ));
    }
    Ok(Json(
        s.list_assets(
            &auth(&s, &h).await?,
            &page.kind,
            page.after.unwrap_or_default(),
            page.limit.unwrap_or(50),
            page.knowledge_base_id,
        )
        .await?,
    ))
}
async fn asset(
    State(s): State<Service>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Query(v): Query<Version>,
) -> Result<Json<Value>> {
    Ok(Json(s.get(&auth(&s, &h).await?, id, v.version).await?))
}
async fn restore(
    State(s): State<Service>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(i): Json<RestoreInput>,
) -> Result<Json<Value>> {
    Ok(Json(
        s.restore(&auth(&s, &h).await?, key(&h)?, id, i).await?,
    ))
}
async fn delete_asset(
    State(s): State<Service>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    Ok(Json(
        s.delete(&auth(&s, &h).await?, key(&h)?, id, "asset")
            .await?,
    ))
}
async fn source_event(
    State(s): State<Service>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    Ok(Json(s.source_event(&auth(&s, &h).await?, id).await?))
}
async fn delete_event(
    State(s): State<Service>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    Ok(Json(
        s.delete(&auth(&s, &h).await?, key(&h)?, id, "event")
            .await?,
    ))
}
async fn delete_file(
    State(s): State<Service>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    Ok(Json(
        s.delete(&auth(&s, &h).await?, key(&h)?, id, "file").await?,
    ))
}
async fn job(
    State(s): State<Service>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse> {
    Ok(uncached_json(s.job(&auth(&s, &h).await?, id).await?))
}
async fn job_action(
    State(s): State<Service>,
    h: HeaderMap,
    Path((id, action)): Path<(Uuid, String)>,
) -> Result<Json<Value>> {
    Ok(Json(
        s.job_action(&auth(&s, &h).await?, key(&h)?, id, &action)
            .await?,
    ))
}
#[derive(Deserialize)]
pub(super) struct Upload {
    pub(super) name: String,
    pub(super) format: String,
}
async fn upload(
    State(s): State<Service>,
    h: HeaderMap,
    Query(q): Query<Upload>,
    body: Bytes,
) -> Result<Json<Value>> {
    Ok(Json(
        s.upload(&auth(&s, &h).await?, key(&h)?, &q.name, &q.format, &body)
            .await?,
    ))
}
async fn file(
    State(s): State<Service>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse> {
    Ok(file_download(s.file(&auth(&s, &h).await?, id).await?))
}

pub(super) fn file_download(content: Vec<u8>) -> impl IntoResponse {
    (
        [
            (axum::http::header::CONTENT_TYPE, "application/octet-stream"),
            (axum::http::header::CONTENT_DISPOSITION, "attachment"),
            (axum::http::header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (axum::http::header::CACHE_CONTROL, "no-store"),
        ],
        content,
    )
}

async fn whoami(State(s): State<Service>, h: HeaderMap) -> Result<Json<Value>> {
    let auth = auth(&s, &h).await?;
    let mut identity = json!(auth);
    if auth.role == "workspace" {
        let mut tx = s.read(&auth, Permission::Read).await?;
        identity["logical_key_id"] = json!(tx.private_key_id().await?);
        tx.commit().await?;
    }
    Ok(Json(identity))
}

async fn workspaces(State(s): State<Service>, h: HeaderMap) -> Result<Json<Value>> {
    Ok(Json(
        json!({"workspaces": s.workspace_access(token(&h)?).await?}),
    ))
}

async fn archive_turn(
    State(s): State<Service>,
    h: HeaderMap,
    Path(session): Path<Uuid>,
    Json(input): Json<crate::session::SessionTurnInput>,
) -> Result<Json<Value>> {
    Ok(Json(
        s.archive_turn(&auth(&s, &h).await?, key(&h)?, session, input)
            .await?,
    ))
}
#[derive(Deserialize)]
struct TurnPage {
    after: Option<i64>,
    limit: Option<usize>,
}

async fn session_threads(
    State(s): State<Service>,
    h: HeaderMap,
    Query(page): Query<CursorPage>,
) -> Result<impl IntoResponse> {
    Ok(uncached_json(
        s.session_threads(
            &auth(&s, &h).await?,
            page.after.unwrap_or_default(),
            page.limit.unwrap_or(30),
        )
        .await?,
    ))
}

async fn session_thread_turns(
    State(s): State<Service>,
    h: HeaderMap,
    Path((session, thread)): Path<(Uuid, Uuid)>,
    Query(page): Query<TurnPage>,
) -> Result<impl IntoResponse> {
    Ok(uncached_json(
        s.session_thread_turns(
            &auth(&s, &h).await?,
            session,
            thread,
            page.after.unwrap_or_default(),
            page.limit.unwrap_or(16),
        )
        .await?,
    ))
}

async fn session_turns(
    State(s): State<Service>,
    h: HeaderMap,
    Path(session): Path<Uuid>,
    Query(page): Query<TurnPage>,
) -> Result<Json<Value>> {
    Ok(Json(
        s.session_turns(
            &auth(&s, &h).await?,
            session,
            page.after.unwrap_or(0),
            page.limit.unwrap_or(16),
        )
        .await?,
    ))
}

async fn session_turn(
    State(s): State<Service>,
    h: HeaderMap,
    Path((session, turn)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>> {
    Ok(Json(
        s.session_turn(&auth(&s, &h).await?, session, turn).await?,
    ))
}
async fn record_feedback(
    State(s): State<Service>,
    h: HeaderMap,
    Path((session, turn)): Path<(Uuid, Uuid)>,
    Json(input): Json<crate::session::FeedbackInput>,
) -> Result<Json<Value>> {
    Ok(Json(
        s.record_feedback(&auth(&s, &h).await?, key(&h)?, session, turn, input)
            .await?,
    ))
}
async fn session_feedback(
    State(s): State<Service>,
    h: HeaderMap,
    Path((session, turn)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>> {
    Ok(Json(
        s.session_feedback(&auth(&s, &h).await?, session, turn)
            .await?,
    ))
}

async fn improvement(
    State(s): State<Service>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    Ok(Json(s.improvement(&auth(&s, &h).await?, id).await?))
}
async fn learning(
    State(s): State<Service>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    Ok(Json(s.learning(&auth(&s, &h).await?, id).await?))
}

async fn context_bundle(
    State(s): State<Service>,
    h: HeaderMap,
    Json(input): Json<crate::evidence::EvidenceInput>,
) -> Result<impl IntoResponse> {
    Ok(uncached_json(
        s.evidence_bundle(&auth(&s, &h).await?, input).await?,
    ))
}

async fn private_session(State(s): State<Service>, h: HeaderMap) -> Result<Json<Value>> {
    Ok(Json(s.private_session(&auth(&s, &h).await?).await?))
}
