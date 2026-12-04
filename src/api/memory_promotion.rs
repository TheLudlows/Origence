use super::http::{auth, key, token, uncached_json};
use crate::{
    error::Result,
    memory_promotion::{EditMemoryPromotionInput, MemoryPromotionInput},
    service::{ReadAccess, Service},
};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::HeaderMap,
    response::IntoResponse,
    routing::{get, post},
};
use uuid::Uuid;

pub(super) fn routes() -> Router<Service> {
    Router::new()
        .route("/v1/memory-promotions", post(start))
        .route("/v1/memory-promotions/{draft}", get(read).put(edit))
        .route(
            "/admin/deployment/workspaces/{workspace}/memory-promotions/{draft}",
            get(inspect),
        )
}

async fn start(
    State(service): State<Service>,
    headers: HeaderMap,
    Json(input): Json<MemoryPromotionInput>,
) -> Result<impl IntoResponse> {
    let member = auth(&service, &headers).await?;
    Ok(uncached_json(
        service
            .start_memory_promotion(&member, key(&headers)?, input)
            .await?,
    ))
}

async fn read(
    State(service): State<Service>,
    headers: HeaderMap,
    Path(draft): Path<Uuid>,
) -> Result<impl IntoResponse> {
    let member = auth(&service, &headers).await?;
    Ok(uncached_json(
        service.memory_promotion(&member, draft).await?,
    ))
}

async fn edit(
    State(service): State<Service>,
    headers: HeaderMap,
    Path(draft): Path<Uuid>,
    Json(input): Json<EditMemoryPromotionInput>,
) -> Result<impl IntoResponse> {
    let member = auth(&service, &headers).await?;
    Ok(uncached_json(
        service
            .edit_memory_promotion(&member, key(&headers)?, draft, input)
            .await?,
    ))
}

async fn inspect(
    State(service): State<Service>,
    headers: HeaderMap,
    Path((workspace, draft)): Path<(Uuid, Uuid)>,
) -> Result<impl IntoResponse> {
    let access = ReadAccess::Deployment {
        token: token(&headers)?,
        workspace,
    };
    Ok(uncached_json(
        service.read_memory_promotion(access, draft).await?,
    ))
}
