//! Shared wire types for dated memory conclusions and their original evidence.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::memory_semantics::Statement;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Evidence {
    pub source_event_id: Uuid,
    pub statement: Statement,
    pub effective_at_ms: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archive: Option<ArchiveCitation>,
}

/// A separately withdrawable fact cites an immutable, key-private user turn.
/// The statement span is relative to the cited field, in UTF-8 bytes.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArchiveCitation {
    pub session_id: Uuid,
    pub turn_id: Uuid,
    pub source_event_id: Uuid,
    pub sequence: i64,
    pub request_hash: String,
    pub field: String,
    pub policy: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub corrects_version: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ConclusionState {
    Unknown,
    Conflicting,
    Current { value: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryPeriod {
    pub effective_from_ms: Option<i64>,
    pub state: ConclusionState,
}
