//! HTTP adapter for agent-data foundation features.
use super::http::auth;
use crate::{
    error::Result,
    service::Service,
    skill::{
        SkillCandidateInput, SkillDiscovery, SkillPackage, SkillReviewInput, SkillReviewPacket,
    },
    skill_candidate::SelectedExperience,
};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::HeaderMap,
    routing::{get, post, put},
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

pub(super) fn routes() -> Router<Service> {
    Router::new()
        .route(
            "/v1/skill-candidates/{id}",
            put(save_skill_candidate).get(skill_candidate),
        )
        .route(
            "/v1/skill-candidates/{id}/reviews/{review}",
            post(submit_skill_review),
        )
        .route("/v1/skill-reviews/{id}", get(skill_review))
        .route("/v1/skill-reviews/{id}/publish", post(publish_skill))
        .route("/v1/skills/discover", post(discover_skills))
        .route(
            "/v1/skills/{id}/versions/{version}/package",
            get(skill_package),
        )
        .route(
            "/v1/skills/{id}/versions/{version}",
            axum::routing::delete(withdraw_skill),
        )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CandidateUpdate {
    expected_revision: u32,
    candidate: CandidateDraft,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum CandidateDraft {
    Manual(SkillCandidateInput),
    Selected(SelectedExperience),
}

async fn save_skill_candidate(
    State(s): State<Service>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(i): Json<CandidateUpdate>,
) -> Result<Json<Value>> {
    let auth = auth(&s, &h).await?;
    let candidate = match i.candidate {
        CandidateDraft::Manual(candidate) => candidate,
        CandidateDraft::Selected(selection) => selection.candidate()?,
    };
    Ok(Json(
        s.save_skill_candidate(&auth, id, i.expected_revision, candidate)
            .await?,
    ))
}

async fn skill_candidate(
    State(s): State<Service>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    Ok(Json(s.skill_candidate(&auth(&s, &h).await?, id).await?))
}

async fn submit_skill_review(
    State(s): State<Service>,
    h: HeaderMap,
    Path((id, review)): Path<(Uuid, Uuid)>,
    Json(i): Json<SkillReviewInput>,
) -> Result<Json<SkillReviewPacket>> {
    Ok(Json(
        s.submit_skill_review(&auth(&s, &h).await?, id, review, i)
            .await?,
    ))
}

async fn skill_review(
    State(s): State<Service>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    Ok(Json(s.skill_review(&auth(&s, &h).await?, id).await?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ReviewDecision {
    pub(super) digest: String,
    pub(super) approve: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PublishInput {
    pub(super) digest: String,
}

async fn publish_skill(
    State(s): State<Service>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(i): Json<PublishInput>,
) -> Result<Json<SkillPackage>> {
    Ok(Json(
        s.publish_skill(&auth(&s, &h).await?, id, &i.digest).await?,
    ))
}

async fn discover_skills(
    State(s): State<Service>,
    h: HeaderMap,
    Json(input): Json<crate::skill::SkillDiscoveryInput>,
) -> Result<impl axum::response::IntoResponse> {
    let result = s.discover_skills(&auth(&s, &h).await?, input).await?;
    Ok(super::http::uncached_json(skill_discovery_response(result)))
}

pub(crate) fn skill_discovery_response(result: SkillDiscovery) -> Value {
    let hits: Vec<_> = result.hits.into_iter().map(|hit| {
        json!({
            "skill_id": hit.skill_id,
            "version": hit.version,
            "name": hit.name,
            "description": hit.description,
            "exact_name": hit.exact_name,
            "matched_terms": hit.matched_terms,
            "download_path": format!("/v1/skills/{}/versions/{}/package", hit.skill_id, hit.version),
        })
    }).collect();
    json!({"hits": hits, "scan_exhausted": result.scan_exhausted})
}

async fn skill_package(
    State(s): State<Service>,
    h: HeaderMap,
    Path((id, version)): Path<(Uuid, u32)>,
) -> Result<Json<SkillPackage>> {
    Ok(Json(
        s.skill_package(&auth(&s, &h).await?, id, version).await?,
    ))
}

async fn withdraw_skill(
    State(s): State<Service>,
    h: HeaderMap,
    Path((id, version)): Path<(Uuid, u32)>,
) -> Result<Json<Value>> {
    Ok(Json(
        s.withdraw_skill(&auth(&s, &h).await?, id, version).await?,
    ))
}
