//! The pilot accepts only whole, first-person user messages. A model can
//! abstain, but cannot choose the subject, scope, operation, value or span.
use super::GroundedFact;
use crate::{
    memory_identity::{MemoryIdentity, MemorySubject, SubjectKind},
    memory_semantics::{Cardinality, MemoryProperty, Statement},
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub(crate) const POLICY: &str = "private-rust-indent:v1";
const PREDICATE: &str = "code.indent";
const VALUES: [&str; 3] = ["2 个空格", "4 个空格", "制表符"];

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct IndentPlan {
    pub owner: Uuid,
    pub request_hash: String,
    pub policy: String,
    pub extraction_profile: String,
    // None means the turn was in the pilot arm but was not eligible.
    pub expected_version: Option<i32>,
    pub approved: bool,
}

pub(crate) struct IndentClaim {
    pub fact: GroundedFact,
    pub previous: Option<&'static str>,
}

pub(crate) fn property() -> MemoryProperty {
    MemoryProperty {
        predicate: PREDICATE.into(),
        cardinality: Cardinality::Single,
        required_context: vec!["language".into()],
    }
}

impl IndentClaim {
    pub fn parse(question: &str) -> Option<Self> {
        // Never pass arbitrary text, suffixes, or the assistant's answer to
        // the extractor. Only the exact allowlisted clauses can qualify.
        let allowed = |text: &str| VALUES.into_iter().find(|value| *value == text);
        let (value, previous) = if let Some(text) = question.strip_prefix("我在 Rust 中偏好用")
        {
            (allowed(text.strip_suffix("缩进。")?)?, None)
        } else {
            let (old, new) = question
                .strip_prefix("我在 Rust 中的缩进偏好从")?
                .strip_suffix('。')?
                .split_once("更正为")?;
            if old == new {
                return None;
            }
            (allowed(new)?, Some(allowed(old)?))
        };
        Some(Self {
            previous,
            fact: GroundedFact {
                identity: MemoryIdentity {
                    subject: MemorySubject {
                        kind: SubjectKind::User,
                        stable_id: "我".into(),
                    },
                    predicate: PREDICATE.into(),
                    context: [("language".into(), "Rust".into())].into(),
                },
                statement: Statement {
                    value: value.into(),
                    quote: question.into(),
                    byte_start: 0,
                    byte_end: question.len(),
                },
                effective_at_ms: None,
            },
        })
    }

    pub fn confirmed_by(&self, facts: &[GroundedFact]) -> bool {
        matches!(facts, [fact] if fact.identity == self.fact.identity
            && fact.statement.value == self.fact.statement.value
            && fact.statement.quote == self.fact.statement.quote
            && fact.statement.byte_start == 0
            && fact.statement.byte_end == self.fact.statement.byte_end
            && fact.effective_at_ms.is_none())
    }
}
