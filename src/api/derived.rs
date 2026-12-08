//! Explicit library policy and status only. Existing retrieval routes retain their semantics.
use super::http::{auth, key, token, uncached_json};
use crate::{
    derived::{DerivedKind, RebuildDerived, SetDerivedPolicy},
    error::Result,
    service::Service,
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
    Router::new()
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
