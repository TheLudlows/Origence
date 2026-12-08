//! HTTP protocol adapter for the local host.
mod deployment;
mod derived;
mod foundation;
mod global_knowledge;
mod http;
mod knowledge_review;
mod mcp_http;
mod memory_promotion;
mod wiki;
pub(crate) use foundation::skill_discovery_response;
pub use http::{router, router_with_mcp};
pub use mcp_http::McpHttpConfig;
