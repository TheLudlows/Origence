//! Trusted adapters compile one publication shard. The service owns scheduling,
//! policy, atomic activation and the last authority check before delivery.
use crate::{error::Result, service::Service, types::AuthContext};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{future::Future, pin::Pin};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DerivedKind { Wiki, Graph }
impl DerivedKind {
    pub(crate) fn token(self) -> &'static str {
        match self { Self::Wiki => "wiki", Self::Graph => "graph" }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BuildInput {
    pub library: Uuid,
    pub kind: DerivedKind,
    pub generation: Uuid,
    pub policy_revision: i64,
    pub recipe: String,
    pub asset: Uuid,
    pub version: i32,
    pub source_event_id: Uuid,
}

/// Chunk-local UTF-8 byte offsets. The locator and both digests are compared
/// to the current published original. The adapter supplies no access decisions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SourceProof {
    pub asset_id: Uuid, pub version: i32, pub source_event_id: Uuid, pub chunk_id: Uuid,
    pub locator: Value, pub chunk_digest: String, pub start: usize, pub end: usize,
    pub excerpt_digest: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DerivedUnit {
    pub key: String, pub text: String,
    pub lookup_keys: Vec<String>, pub data: Value,
    /// All proofs inside any one group are necessary. Groups are alternatives.
    pub support_groups: Vec<Vec<SourceProof>>,
}

pub trait DerivedCompiler: Send + Sync {
    fn recipe(&self) -> &'static str;
    fn compile<'a>(&'a self, service: &'a Service, author: &'a AuthContext, input: &'a BuildInput)
        -> Pin<Box<dyn Future<Output = Result<Vec<DerivedUnit>>> + Send + 'a>>;
}

#[derive(Clone, Debug, Serialize)]
pub struct CheckedUnit {
    pub generation: Uuid, pub key: String, pub text: String, pub data: Value,
    pub sources: Vec<(SourceProof, String)>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DerivedPolicy {
    pub enabled: bool, pub revision: i64, pub recipe: String,
}
