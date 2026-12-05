use super::http::{CursorPage, Upload, auth, file_download, key, token, uncached_json};
use crate::{
    error::{AppError, Result},
    knowledge_review::*,
    service::Service,
    types::AuthContext,
};
use axum::{
    Json, Router,
    body::Bytes,
    extract::{Path, Query, State},
    http::HeaderMap,
    response::IntoResponse,
    routing::{get, post},
};
use serde::Deserialize;
use uuid::Uuid;

const ADMIN: &str = "/admin/deployment/workspaces/{workspace}";

pub(super) fn routes() -> Router<Service> {
    let mut routes = Router::new();
    for prefix in ["/v1", ADMIN] {
        routes = routes
            .route(&format!("{prefix}/knowledge-review-files"), post(upload))
            .route(&format!("{prefix}/knowledge-reviews"), post(create))
            .route(
                &format!("{prefix}/knowledge-reviews/{{id}}"),
                get(read).put(edit),
            )
            .route(
                &format!("{prefix}/knowledge-reviews/{{id}}/original"),
                get(original),
            )
            .route(
                &format!("{prefix}/knowledge-reviews/{{id}}/action"),
                post(action),
            )
            .route(
                &format!("{prefix}/knowledge-bases/{{id}}/review-policy"),
                get(policy),
            );
    }
    routes
        .route(&format!("{ADMIN}/knowledge-reviews"), get(list))
        .route(
            &format!("{ADMIN}/knowledge-reviews/{{id}}/decision"),
            post(decide),
        )
        .route(
            &format!("{ADMIN}/knowledge-bases/{{id}}/review-policy"),
            axum::routing::put(set_policy),
        )
}

#[derive(Default, Deserialize)]
struct Params {
    workspace: Option<Uuid>,
    id: Option<Uuid>,
}

async fn actor(
    service: &Service,
    headers: &HeaderMap,
    path: &Option<Path<Params>>,
) -> Result<AuthContext> {
    if let Some(workspace) = path.as_ref().and_then(|path| path.workspace) {
        service
            .authorize_deployment_workspace(token(headers)?, workspace)
            .await
    } else {
        auth(service, headers).await
    }
}

async fn upload(
    State(service): State<Service>,
    path: Option<Path<Params>>,
    headers: HeaderMap,
    Query(input): Query<Upload>,
    bytes: Bytes,
) -> Result<impl IntoResponse> {
    let auth = actor(&service, &headers, &path).await?;
    Ok(uncached_json(
        service
            .upload_review_file(&auth, key(&headers)?, &input.name, &input.format, &bytes)
            .await?,
    ))
}

async fn create(
    State(service): State<Service>,
    path: Option<Path<Params>>,
    headers: HeaderMap,
    Json(input): Json<NewKnowledgeReview>,
) -> Result<impl IntoResponse> {
    let auth = actor(&service, &headers, &path).await?;
    Ok(uncached_json(
        service
            .create_knowledge_review(&auth, key(&headers)?, input)
            .await?,
    ))
}

fn id(path: Option<Path<Params>>) -> Result<Uuid> {
    path.and_then(|path| path.id).ok_or(AppError::NotFound)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RevisionPage {
    revision: Option<i64>,
    after: Option<usize>,
}

async fn read(
    State(service): State<Service>,
    path: Option<Path<Params>>,
    headers: HeaderMap,
    Query(page): Query<RevisionPage>,
) -> Result<impl IntoResponse> {
    let auth = actor(&service, &headers, &path).await?;
    Ok(uncached_json(
        service
            .read_knowledge_review(
                &auth,
                id(path)?,
                page.revision,
                page.after.unwrap_or_default(),
            )
            .await?,
    ))
}

async fn original(
    State(service): State<Service>,
    path: Option<Path<Params>>,
    headers: HeaderMap,
    Query(page): Query<RevisionPage>,
) -> Result<impl IntoResponse> {
    let auth = actor(&service, &headers, &path).await?;
    Ok(file_download(
        service
            .review_original(&auth, id(path)?, page.revision)
            .await?,
    ))
}

async fn edit(
    State(service): State<Service>,
    path: Option<Path<Params>>,
    headers: HeaderMap,
    Json(input): Json<EditKnowledgeReview>,
) -> Result<impl IntoResponse> {
    let auth = actor(&service, &headers, &path).await?;
    Ok(uncached_json(
        service
            .edit_knowledge_review(&auth, key(&headers)?, id(path)?, input)
            .await?,
    ))
}

async fn action(
    State(service): State<Service>,
    path: Option<Path<Params>>,
    headers: HeaderMap,
    Json(input): Json<KnowledgeReviewAction>,
) -> Result<impl IntoResponse> {
    let auth = actor(&service, &headers, &path).await?;
    Ok(uncached_json(
        service
            .knowledge_review_action(&auth, key(&headers)?, id(path)?, input)
            .await?,
    ))
}

async fn list(
    State(service): State<Service>,
    Path(workspace): Path<Uuid>,
    headers: HeaderMap,
    Query(page): Query<CursorPage>,
) -> Result<impl IntoResponse> {
    Ok(uncached_json(
        service
            .knowledge_review_page(
                token(&headers)?,
                workspace,
                page.after.unwrap_or_default(),
                page.limit.unwrap_or(25),
            )
            .await?,
    ))
}

async fn policy(
    State(service): State<Service>,
    path: Option<Path<Params>>,
    headers: HeaderMap,
) -> Result<impl IntoResponse> {
    let auth = actor(&service, &headers, &path).await?;
    Ok(uncached_json(
        service.knowledge_review_policy(&auth, id(path)?).await?,
    ))
}

async fn decide(
    State(service): State<Service>,
    Path((workspace, id)): Path<(Uuid, Uuid)>,
    headers: HeaderMap,
    Json(input): Json<KnowledgeReviewDecision>,
) -> Result<impl IntoResponse> {
    Ok(uncached_json(
        service
            .decide_knowledge_review(token(&headers)?, workspace, key(&headers)?, id, input)
            .await?,
    ))
}

async fn set_policy(
    State(service): State<Service>,
    Path((workspace, id)): Path<(Uuid, Uuid)>,
    headers: HeaderMap,
    Json(input): Json<KnowledgeReviewPolicyUpdate>,
) -> Result<impl IntoResponse> {
    Ok(uncached_json(
        service
            .set_knowledge_review_policy(token(&headers)?, workspace, key(&headers)?, id, input)
            .await?,
    ))
}
