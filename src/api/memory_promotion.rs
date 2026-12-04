use super::http::{auth, key, token, uncached_json};
use crate::{
    error::Result,
    memory_promotion::{
        EditMemoryPromotionInput, MemoryPromotionInput, PromotionActionInput,
        PromotionReviewDecision,
    },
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
        .route("/v1/memory-promotions/{draft}/review", post(review_action))
        .route(
            "/admin/deployment/workspaces/{workspace}/memory-promotions/{draft}",
            get(inspect),
        )
        .route(
            "/admin/deployment/workspaces/{workspace}/memory-promotions/{draft}/review",
            post(review_decision),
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

async fn review_action(
    State(service): State<Service>,
    headers: HeaderMap,
    Path(draft): Path<Uuid>,
    Json(input): Json<PromotionActionInput>,
) -> Result<impl IntoResponse> {
    let member = auth(&service, &headers).await?;
    Ok(uncached_json(
        service
            .memory_promotion_action(&member, key(&headers)?, draft, input)
            .await?,
    ))
}

async fn review_decision(
    State(service): State<Service>,
    headers: HeaderMap,
    Path((workspace, draft)): Path<(Uuid, Uuid)>,
    Json(input): Json<PromotionReviewDecision>,
) -> Result<impl IntoResponse> {
    Ok(uncached_json(
        service
            .decide_memory_promotion(token(&headers)?, workspace, draft, input)
            .await?,
    ))
}
