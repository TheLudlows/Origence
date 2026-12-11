//! Explicit library-scoped derived evidence, policy and status.
use super::http::{auth, key, token, uncached_json};
use crate::{
    derived::{DerivedKind, RebuildDerived, SetDerivedPolicy},
    error::{AppError, Result},
    service::Service,
    types::{ApplicabilityLabels, AuthContext},
};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::HeaderMap,
    response::IntoResponse,
    routing::{get, post, put},
};
use serde::Deserialize;
use uuid::Uuid;

pub(super) fn routes() -> Router<Service> {
    let views = Router::new()
        .route("/wiki/topics", post(wiki_topics))
        .route("/wiki/topic", post(wiki_topic))
        .route("/graph/one-hop", post(graph_one_hop));
    Router::new()
        .nest("/v1/knowledge-bases/{library}", views.clone())
        .nest(
            "/admin/deployment/workspaces/{workspace}/knowledge-bases/{library}",
            views,
        )
        .route("/admin/deployment/workspaces/{workspace}/knowledge-bases/{library}/derived/{kind}/rebuild",post(rebuild))
        .route("/v1/knowledge-bases/{library}/derived/{kind}", get(status))
        .route(
            "/admin/deployment/workspaces/{workspace}/knowledge-bases/{library}/derived/{kind}",
            put(set),
        )
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    asset_id: Option<Uuid>,
}

async fn status(
    State(s): State<Service>,
    Path((lib, kind)): Path<(Uuid, DerivedKind)>,
    headers: HeaderMap,
    Query(query): Query<Selection>,
) -> Result<impl IntoResponse> {
    let a = auth(&s, &headers).await?;
    Ok(uncached_json(
        s.derived_status(&a, lib, kind, query.asset_id).await?,
    ))
}
async fn set(
    State(s): State<Service>,
    Path((space, lib, kind)): Path<(Uuid, Uuid, DerivedKind)>,
    headers: HeaderMap,
    Json(input): Json<SetDerivedPolicy>,
) -> Result<impl IntoResponse> {
    Ok(uncached_json(serde_json::json!(
        s.set_derived_policy(token(&headers)?, space, key(&headers)?, lib, kind, input)
            .await?
    )))
}

async fn rebuild(
    State(s): State<Service>,
    Path((space, lib, kind)): Path<(Uuid, Uuid, DerivedKind)>,
    headers: HeaderMap,
    Json(input): Json<RebuildDerived>,
) -> Result<impl IntoResponse> {
    Ok(uncached_json(
        s.rebuild_derived(token(&headers)?, space, key(&headers)?, lib, kind, input)
            .await?,
    ))
}

#[derive(Deserialize)]
struct LibraryScope {
    library: Uuid,
    workspace: Option<Uuid>,
}

impl LibraryScope {
    async fn authorize(&self, service: &Service, headers: &HeaderMap) -> Result<AuthContext> {
        if let Some(workspace) = self.workspace {
            service
                .authorize_deployment_workspace(token(headers)?, workspace)
                .await
        } else {
            auth(service, headers).await
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TopicsInput {
    #[serde(default)]
    prefix: String,
    #[serde(default)]
    applicability_labels: ApplicabilityLabels,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TopicInput {
    topic: String,
    #[serde(default)]
    applicability_labels: ApplicabilityLabels,
    #[serde(default = "default_claim_limit")]
    limit: usize,
}

fn default_claim_limit() -> usize {
    8
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GraphInput {
    query: String,
    #[serde(default)]
    applicability_labels: ApplicabilityLabels,
}

async fn wiki_topics(
    State(service): State<Service>,
    Path(scope): Path<LibraryScope>,
    headers: HeaderMap,
    Json(input): Json<TopicsInput>,
) -> Result<impl IntoResponse> {
    let auth = scope.authorize(&service, &headers).await?;
    let topics = service
        .wiki_topics(
            &auth,
            scope.library,
            &input.prefix,
            &input.applicability_labels,
        )
        .await?;
    Ok(uncached_json(serde_json::json!({ "topics": topics })))
}

async fn wiki_topic(
    State(service): State<Service>,
    Path(scope): Path<LibraryScope>,
    headers: HeaderMap,
    Json(input): Json<TopicInput>,
) -> Result<impl IntoResponse> {
    let auth = scope.authorize(&service, &headers).await?;
    Ok(uncached_json(serde_json::json!(
        service
            .wiki_topic(
                &auth,
                scope.library,
                &input.topic,
                &input.applicability_labels,
                input.limit,
            )
            .await?
    )))
}

async fn graph_one_hop(
    State(service): State<Service>,
    Path(scope): Path<LibraryScope>,
    headers: HeaderMap,
    Json(input): Json<GraphInput>,
) -> Result<impl IntoResponse> {
    let auth = scope.authorize(&service, &headers).await?;
    if input.query.trim().is_empty() || input.query.len() > 256 {
        return Err(AppError::Invalid("invalid graph entity query".into()));
    }
    let relations = service
        .graph_one_hop(
            &auth,
            scope.library,
            &input.query,
            &input.applicability_labels,
        )
        .await?;
    Ok(uncached_json(serde_json::json!({ "relations": relations })))
}
