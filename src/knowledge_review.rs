//! Knowledge review freezes source evidence before a separate publication command.
pub(crate) mod evidence;
pub(crate) mod service;

use crate::types::Chunk;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewDocument {
    // Omission defers the choice, while an explicit empty set removes all tags.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub applicable_environments: Option<Vec<crate::types::KnowledgeEnvironment>>,
    pub title: String,
    pub format: String,
    pub content: Option<String>,
    pub attachment_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NewKnowledgeReview {
    pub knowledge_base_id: Uuid,
    pub asset_id: Option<Uuid>,
    pub expected_version: Option<i32>,
    pub document: ReviewDocument,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EditKnowledgeReview {
    pub expected_revision: i64,
    pub document: ReviewDocument,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewAction {
    Submit,
    Cancel,
    Publish,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct KnowledgeReviewAction {
    pub expected_revision: i64,
    pub action: ReviewAction,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct KnowledgeReviewDecision {
    pub expected_revision: i64,
    pub digest: String,
    pub approve: bool,
    pub reason: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct KnowledgeReviewPolicyUpdate {
    pub required: bool,
    pub expected_version: i64,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub(crate) struct ReviewPolicy {
    pub required: bool,
    pub version: i64,
}

pub(crate) struct Review {
    pub id: Uuid,
    pub author: Uuid,
    pub knowledge_base_id: Uuid,
    pub asset_id: Option<Uuid>,
    pub base_version: Option<i32>,
    pub base_hash: Option<String>,
    pub revision: i64,
    pub state: String,
    pub publish_job: Option<Uuid>,
    pub publish_asset: Option<Uuid>,
    pub publish_source: Option<Uuid>,
    pub publish_file: Option<Uuid>,
}

pub(crate) struct Revision {
    pub document: ReviewDocument,
    pub input_digest: String,
    pub policy_version: Option<i64>,
    pub prepare_job: Option<Uuid>,
    pub prepared: Option<PreparedReview>,
    pub digest: Option<String>,
    pub decision: Option<String>,
    pub reason: Option<String>,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct PreparedReview {
    pub parser: String,
    pub original_sha256: String,
    pub content_sha256: String,
    pub chunks: Vec<Chunk>,
    pub evidence: Value,
    pub evidence_sources: Vec<ReviewSource>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct ReviewSource {
    pub asset: Uuid,
    pub version: i32,
    pub content_hash: String,
    pub source_event_id: Uuid,
}

pub(crate) struct ReviewFile {
    pub name: String,
    pub format: String,
    pub hash: String,
    pub size: i64,
}
