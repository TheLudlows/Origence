#[cfg(feature = "host")]
pub mod api;
#[cfg(feature = "host")]
pub mod archive_maintenance;
#[cfg(feature = "host")]
pub mod consolidation;
#[cfg(feature = "host")]
mod context;
#[cfg(feature = "host")]
mod context_retrieval;
#[cfg(feature = "host")]
pub mod derived;
pub mod error;
pub mod evidence;
pub mod graph;
#[cfg(feature = "host")]
mod improvements;
#[cfg(any(feature = "host", test))]
mod jobs;
#[cfg(feature = "host")]
pub mod knowledge_review;
pub mod learning;
#[cfg(feature = "host")]
pub mod long_term_memory;
#[cfg(feature = "host")]
mod mcp;
#[cfg(feature = "host")]
pub mod member_memory;
pub mod memory_identity;
#[cfg(feature = "host")]
pub mod memory_promotion;
pub mod memory_semantics;
pub mod memory_timeline;
pub mod messages;
pub mod models;
pub mod parsing;
#[cfg(feature = "host")]
pub mod retrieval;
pub mod retrieval_diagnostics;
pub mod semantic_capture;
#[cfg(feature = "host")]
mod semantics;
#[cfg(feature = "host")]
pub mod service;
pub mod session;
#[cfg(feature = "host")]
mod sessions;
pub mod skill;
pub mod skill_candidate;
#[cfg(feature = "host")]
pub mod skill_workflow;
#[cfg(feature = "host")]
mod skills;
pub mod storage;
pub mod types;
#[cfg(feature = "host")]
pub mod worker;

#[cfg(feature = "host")]
pub mod client;
#[cfg(feature = "host")]
pub mod host;

#[cfg(all(test, feature = "sqlite"))]
extern crate self as origence;
#[cfg(all(test, feature = "sqlite"))]
#[path = "../tests/support/fixture_keys.rs"]
mod fixture_keys;

#[cfg(feature = "host")]
mod wiki_compile;
#[cfg(feature = "host")]
pub mod wiki_derived;
