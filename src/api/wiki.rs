//! Explicit, authenticated Wiki topic navigation. Does not alter Search or Resolve.
use super::http::{auth, uncached_json};
use crate::{error::Result, service::Service, types::ApplicabilityLabels};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::HeaderMap,
    response::IntoResponse,
    routing::post,
};
use serde::Deserialize;
use uuid::Uuid;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TopicInput {
    topic: String,
    #[serde(default)]
    applicability_labels: ApplicabilityLabels,
    #[serde(default = "limit")]
    limit: usize,
}
fn limit() -> usize {
    8
}

pub(super) fn routes() -> Router<Service> {
    Router::new().route("/v1/knowledge-bases/{library}/wiki/topic", post(topic))
}
async fn topic(
    State(s): State<Service>,
    Path(library): Path<Uuid>,
    headers: HeaderMap,
    Json(input): Json<TopicInput>,
) -> Result<impl IntoResponse> {
    let a = auth(&s, &headers).await?;
    Ok(uncached_json(serde_json::json!(
        s.wiki_topic(
            &a,
            library,
            &input.topic,
            &input.applicability_labels,
            input.limit
        )
        .await?
    )))
}
