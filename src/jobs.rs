//! Typed internal jobs over the existing version-one durable JSON envelope.
//!
//! Queue and storage adapters keep their raw operation/payload contract. Decode
//! once at the application boundary; retain that original envelope for durable
//! `publication` and `semantic_capture_plan` recovery state. Encoding a typed
//! request intentionally contains only its accepted input fields.
use crate::{
    error::{AppError, Result},
    memory_identity::MemoryIdentity,
    memory_semantics::{Member, MemoryProperty},
    semantic_capture::CaptureTarget,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

pub const SCHEMA_VERSION: u32 = 1;

/// Persisted operation names are stable independently of the Rust variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobKind {
    Publish,
    Ingest,
    Restore,
    Extract,
    MessageBatchIngest,
    SemanticPublish,
    SemanticExtract,
    Improve,
    ConsolidateMemory,
    MemoryPromotion,
    PrepareKnowledgeReview,
    BuildDerived,
    ReplanDerived,
    Cleanup,
}
impl JobKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Publish => "publish",
            Self::Ingest => "ingest",
            Self::Restore => "restore",
            Self::Extract => "extract",
            Self::MessageBatchIngest => "message_batch_ingest",
            Self::SemanticPublish => "semantic_publish",
            Self::SemanticExtract => "semantic_extract",
            Self::Improve => "improve",
            Self::ConsolidateMemory => "consolidate_memory",
            Self::MemoryPromotion => "memory_promotion",
            Self::ReplanDerived => "replan_derived",
            Self::BuildDerived => "build_derived",
            Self::PrepareKnowledgeReview => "prepare_knowledge_review",
            Self::Cleanup => "cleanup",
        }
    }
}
impl TryFrom<&str> for JobKind {
    type Error = AppError;

    fn try_from(value: &str) -> Result<Self> {
        match value {
            "publish" => Ok(Self::Publish),
            "ingest" => Ok(Self::Ingest),
            "restore" => Ok(Self::Restore),
            "extract" => Ok(Self::Extract),
            "message_batch_ingest" => Ok(Self::MessageBatchIngest),
            "semantic_publish" => Ok(Self::SemanticPublish),
            "semantic_extract" => Ok(Self::SemanticExtract),
            "improve" => Ok(Self::Improve),
            "consolidate_memory" => Ok(Self::ConsolidateMemory),
            "memory_promotion" => Ok(Self::MemoryPromotion),
            "replan_derived" => Ok(Self::ReplanDerived),
            "build_derived" => Ok(Self::BuildDerived),
            "prepare_knowledge_review" => Ok(Self::PrepareKnowledgeReview),
            "cleanup" => Ok(Self::Cleanup),
            _ => Err(AppError::Invalid("unknown job operation".into())),
        }
    }
}
impl std::str::FromStr for JobKind {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self> {
        Self::try_from(value)
    }
}

/// The private Serde discriminator is an implementation detail of the codec;
/// callers must use `decode`/`encode` for the durable payload representation.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "__job_payload_kind", rename_all = "snake_case")]
pub enum JobPayload {
    Publish {
        expected_version: Option<i32>,
        format: String,
        embedding_profile: Option<String>,
    },
    ArchiveMemorySave {
        archive_extract_job: Uuid,
        embedding_profile: Option<String>,
    },
    Ingest {
        format: String,
        title: String,
        expected_version: Option<i32>,
        embedding_profile: Option<String>,
    },
    Restore {
        target_version: i32,
        expected_version: i32,
        title: Option<String>,
        embedding_profile: Option<String>,
    },
    ArchiveExtract {
        archive_turn: Uuid,
        session_id: Uuid,
    },
    MessageBatchIngest {
        expected_version: Option<i32>,
        accepted_spec: crate::messages::AcceptedMessageSpec,
    },
    SemanticPublish {
        expected_version: Option<i32>,
        embedding_profile: Option<String>,
        semantic_members: Vec<Member>,
        semantic_status: String,
        suggested_identity: Option<MemoryIdentity>,
        parser: String,
    },
    SemanticExtract {
        targets: Vec<CaptureTarget>,
        properties: Vec<MemoryProperty>,
        extractor: String,
        extraction_profile: String,
        extraction_model: String,
        embedding_profile: Option<String>,
    },
    Improve {
        session_id: Uuid,
        improve_id: Uuid,
        extraction_profile: String,
        extraction_model: String,
        embedding_profile: Option<String>,
    },
    ConsolidateMemory {
        extraction_profile: String,
    },
    MemoryPromotion {
        extraction_profile: String,
    },
    ReplanDerived {
        target: String,
        id: Uuid,
        cause: Uuid,
        after: Option<(Uuid, String, Uuid)>,
    },
    BuildDerived {
        generation: Uuid,
    },
    PrepareKnowledgeReview {
        draft: Uuid,
        revision: i64,
    },
    Cleanup {
        target: String,
        id: Uuid,
    },
}

fn invalid_payload() -> AppError {
    // Deserialization diagnostics may contain source text, paths, or tokens.
    AppError::Invalid("invalid job payload".into())
}

impl JobPayload {
    pub fn decode(kind: &str, payload: &Value) -> Result<Self> {
        let kind = JobKind::try_from(kind)?;
        let object = payload.as_object().ok_or_else(invalid_payload)?;
        if object.get("schema_version").and_then(Value::as_u64) != Some(u64::from(SCHEMA_VERSION)) {
            return Err(AppError::Invalid("unsupported job payload schema".into()));
        }
        let discriminator = match kind {
            JobKind::Publish if object.contains_key("archive_extract_job") => "archive_memory_save",
            JobKind::Extract => "archive_extract",
            _ => kind.as_str(),
        };
        // Recovery fields are read by their workers, independently of the
        // accepted job inputs. Avoid cloning them just to discard them.
        let mut fields: serde_json::Map<String, Value> = object
            .iter()
            .filter(|(key, _)| !matches!(key.as_str(), "publication" | "consolidation_plan"))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        fields.insert("__job_payload_kind".into(), json!(discriminator));
        let decoded: Self =
            serde_json::from_value(Value::Object(fields)).map_err(|_| invalid_payload())?;
        decoded.validate_identity()?;
        Ok(decoded)
    }

    pub fn encode(self) -> Result<(JobKind, Value)> {
        self.validate_identity()?;
        let kind = self.kind();
        let mut payload = serde_json::to_value(self).map_err(|_| invalid_payload())?;
        let fields = payload.as_object_mut().ok_or_else(invalid_payload)?;
        fields.remove("__job_payload_kind");
        fields.insert("schema_version".into(), json!(SCHEMA_VERSION));
        Ok((kind, payload))
    }

    fn validate_identity(&self) -> Result<()> {
        let validate =
            |identity: &MemoryIdentity| identity.validate().map_err(|_| invalid_payload());
        match self {
            Self::ArchiveExtract {
                archive_turn,
                session_id,
                ..
            } if archive_turn.is_nil() || session_id.is_nil() => Err(invalid_payload()),
            Self::ArchiveMemorySave {
                archive_extract_job,
                ..
            } if archive_extract_job.is_nil() => Err(invalid_payload()),
            Self::MessageBatchIngest { accepted_spec, .. } => {
                accepted_spec.validate().map_err(|_| invalid_payload())
            }
            Self::SemanticPublish {
                suggested_identity: Some(identity),
                ..
            } => validate(identity),
            Self::SemanticExtract { targets, .. } => {
                for target in targets {
                    validate(&target.identity)?;
                    if !target
                        .expected_version
                        .is_some_and(|version| (0..i32::MAX).contains(&version))
                    {
                        return Err(invalid_payload());
                    }
                }
                Ok(())
            }
            Self::Improve {
                session_id,
                improve_id,
                extraction_profile,
                extraction_model,
                ..
            } => {
                if session_id.is_nil()
                    || improve_id.is_nil()
                    || extraction_profile.trim().is_empty()
                    || extraction_model.trim().is_empty()
                {
                    return Err(invalid_payload());
                }
                Ok(())
            }
            Self::ConsolidateMemory { extraction_profile }
                if extraction_profile.trim().is_empty() =>
            {
                Err(invalid_payload())
            }
            Self::MemoryPromotion { extraction_profile }
                if extraction_profile.trim().is_empty() =>
            {
                Err(invalid_payload())
            }
            Self::BuildDerived { generation } if generation.is_nil() => Err(invalid_payload()),
            Self::ReplanDerived {
                target,
                id,
                cause,
                after,
            } if !matches!(target.as_str(), "asset" | "file" | "event")
                || id.is_nil()
                || cause.is_nil()
                || after.as_ref().is_some_and(|(library, kind, owner)| {
                    library.is_nil() || owner.is_nil() || !matches!(kind.as_str(), "wiki" | "graph")
                }) =>
            {
                Err(invalid_payload())
            }
            Self::PrepareKnowledgeReview { draft, revision }
                if draft.is_nil() || *revision <= 0 =>
            {
                Err(invalid_payload())
            }
            _ => Ok(()),
        }
    }

    pub const fn kind(&self) -> JobKind {
        match self {
            Self::Publish { .. } | Self::ArchiveMemorySave { .. } => JobKind::Publish,
            Self::Ingest { .. } => JobKind::Ingest,
            Self::Restore { .. } => JobKind::Restore,
            Self::ArchiveExtract { .. } => JobKind::Extract,
            Self::MessageBatchIngest { .. } => JobKind::MessageBatchIngest,
            Self::SemanticPublish { .. } => JobKind::SemanticPublish,
            Self::SemanticExtract { .. } => JobKind::SemanticExtract,
            Self::Improve { .. } => JobKind::Improve,
            Self::ConsolidateMemory { .. } => JobKind::ConsolidateMemory,
            Self::MemoryPromotion { .. } => JobKind::MemoryPromotion,
            Self::ReplanDerived { .. } => JobKind::ReplanDerived,
            Self::BuildDerived { .. } => JobKind::BuildDerived,
            Self::PrepareKnowledgeReview { .. } => JobKind::PrepareKnowledgeReview,
            Self::Cleanup { .. } => JobKind::Cleanup,
        }
    }

    pub fn embedding_profile(&self) -> Option<&str> {
        match self {
            Self::Publish {
                embedding_profile, ..
            }
            | Self::Ingest {
                embedding_profile, ..
            }
            | Self::Restore {
                embedding_profile, ..
            }
            | Self::ArchiveMemorySave {
                embedding_profile, ..
            }
            | Self::SemanticPublish {
                embedding_profile, ..
            }
            | Self::SemanticExtract {
                embedding_profile, ..
            }
            | Self::Improve {
                embedding_profile, ..
            } => embedding_profile.as_deref(),
            Self::MessageBatchIngest { accepted_spec, .. } => {
                Some(&accepted_spec.embedding_profile)
            }
            Self::ArchiveExtract { .. }
            | Self::ConsolidateMemory { .. }
            | Self::MemoryPromotion { .. }
            | Self::PrepareKnowledgeReview { .. }
            | Self::ReplanDerived { .. }
            | Self::BuildDerived { .. }
            | Self::Cleanup { .. } => None,
        }
    }

    pub fn expected_version(&self) -> Option<i32> {
        match self {
            Self::Publish {
                expected_version, ..
            }
            | Self::Ingest {
                expected_version, ..
            }
            | Self::MessageBatchIngest {
                expected_version, ..
            }
            | Self::SemanticPublish {
                expected_version, ..
            } => *expected_version,
            Self::Restore {
                expected_version, ..
            } => Some(*expected_version),
            Self::ArchiveMemorySave { .. }
            | Self::ArchiveExtract { .. }
            | Self::SemanticExtract { .. }
            | Self::Improve { .. }
            | Self::ConsolidateMemory { .. }
            | Self::MemoryPromotion { .. }
            | Self::PrepareKnowledgeReview { .. }
            | Self::ReplanDerived { .. }
            | Self::BuildDerived { .. }
            | Self::Cleanup { .. } => None,
        }
    }

    pub fn title(&self) -> Option<&str> {
        match self {
            Self::Ingest { title, .. } => Some(title),
            Self::Restore { title, .. } => title.as_deref(),
            _ => None,
        }
    }

    pub fn target_version(&self) -> Option<i32> {
        match self {
            Self::Restore { target_version, .. } => Some(*target_version),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory_semantics::{Cardinality, Statement};

    fn identity() -> MemoryIdentity {
        serde_json::from_value(json!({
            "subject":{"kind":"service","stable_id":"Atlas"},
            "predicate":"language", "context":{"env":"prod"}
        }))
        .unwrap()
    }

    fn fixtures() -> Vec<(JobPayload, &'static str, Value)> {
        let identity = identity();
        let member = Member {
            statement: Statement {
                value: "Rust".into(),
                quote: "uses Rust".into(),
                byte_start: 0,
                byte_end: 9,
            },
            source_event_id: Uuid::from_u128(1),
            source_version: 1,
            extraction: None,
        };
        let target = CaptureTarget {
            identity: identity.clone(),
            expected_version: Some(1),
        };
        let property = MemoryProperty {
            predicate: "language".into(),
            cardinality: Cardinality::Single,
            required_context: vec!["env".into()],
        };
        vec![
            (
                JobPayload::Publish {
                    expected_version: None,
                    format: "text".into(),
                    embedding_profile: None,
                },
                "publish",
                json!({"schema_version":1,"expected_version":null,"format":"text","embedding_profile":null}),
            ),
            (
                JobPayload::Ingest {
                    format: "markdown".into(),
                    title: "Knowledge".into(),
                    expected_version: Some(2),
                    embedding_profile: Some("embedding:v1".into()),
                },
                "ingest",
                json!({"schema_version":1,"format":"markdown","title":"Knowledge","expected_version":2,"embedding_profile":"embedding:v1"}),
            ),
            (
                JobPayload::Restore {
                    target_version: 1,
                    expected_version: 3,
                    title: None,
                    embedding_profile: Some("embedding:v1".into()),
                },
                "restore",
                json!({"schema_version":1,"target_version":1,"expected_version":3,"title":null,"embedding_profile":"embedding:v1"}),
            ),
            (
                JobPayload::ArchiveExtract {
                    archive_turn: Uuid::from_u128(1),
                    session_id: Uuid::from_u128(2),
                },
                "extract",
                json!({"schema_version":1,"archive_turn":"00000000-0000-0000-0000-000000000001","session_id":"00000000-0000-0000-0000-000000000002"}),
            ),
            (
                JobPayload::ArchiveMemorySave {
                    archive_extract_job: Uuid::from_u128(3),
                    embedding_profile: None,
                },
                "publish",
                json!({"schema_version":1,"archive_extract_job":"00000000-0000-0000-0000-000000000003","embedding_profile":null}),
            ),
            (
                JobPayload::MessageBatchIngest {
                    expected_version: None,
                    accepted_spec: crate::messages::AcceptedMessageSpec::raw_only("embedding:v1"),
                },
                "message_batch_ingest",
                json!({"schema_version":1,"expected_version":null,"accepted_spec":{"parser":"message-batch-ranges-v1","parser_version":1,"chunking_version":1,"raw_only":true,"embedding_profile":"embedding:v1"}}),
            ),
            (
                JobPayload::SemanticPublish {
                    expected_version: Some(1),
                    embedding_profile: None,
                    semantic_members: vec![member.clone()],
                    semantic_status: "confirmed".into(),
                    suggested_identity: Some(identity.clone()),
                    parser: "memory-semantics:v1".into(),
                },
                "semantic_publish",
                json!({"schema_version":1,"expected_version":1,"embedding_profile":null,"semantic_members":[member],"semantic_status":"confirmed","suggested_identity":identity,"parser":"memory-semantics:v1"}),
            ),
            (
                JobPayload::SemanticExtract {
                    targets: vec![target.clone()],
                    properties: vec![property.clone()],
                    extractor: "semantic-capture:v2".into(),
                    extraction_profile: "extract:v1".into(),
                    extraction_model: "model".into(),
                    embedding_profile: None,
                },
                "semantic_extract",
                json!({"schema_version":1,"targets":[target],"properties":[property],"extractor":"semantic-capture:v2","extraction_profile":"extract:v1","extraction_model":"model","embedding_profile":null}),
            ),
            (
                JobPayload::Improve {
                    session_id: Uuid::from_u128(1),
                    improve_id: Uuid::from_u128(2),
                    extraction_profile: "improve:v1".into(),
                    extraction_model: "model".into(),
                    embedding_profile: None,
                },
                "improve",
                json!({"schema_version":1,"session_id":"00000000-0000-0000-0000-000000000001","improve_id":"00000000-0000-0000-0000-000000000002","extraction_profile":"improve:v1","extraction_model":"model","embedding_profile":null}),
            ),
            (
                JobPayload::ConsolidateMemory {
                    extraction_profile: "consolidate:v1".into(),
                },
                "consolidate_memory",
                json!({"schema_version":1,"extraction_profile":"consolidate:v1"}),
            ),
            (
                JobPayload::PrepareKnowledgeReview {
                    draft: Uuid::from_u128(1),
                    revision: 2,
                },
                "prepare_knowledge_review",
                json!({"schema_version":1,"draft":"00000000-0000-0000-0000-000000000001","revision":2}),
            ),
            (
                JobPayload::Cleanup {
                    target: "event".into(),
                    id: Uuid::from_u128(1),
                },
                "cleanup",
                json!({"schema_version":1,"target":"event","id":"00000000-0000-0000-0000-000000000001"}),
            ),
        ]
    }

    #[test]
    fn all_job_variants_preserve_golden_version_one_payloads() {
        let fixtures = fixtures();
        assert_eq!(fixtures.len(), 12);
        for (typed, operation, golden) in fixtures {
            let (kind, encoded) = typed.clone().encode().unwrap();
            assert_eq!(kind.as_str(), operation);
            assert_eq!(JobKind::try_from(operation).unwrap(), kind);
            assert_eq!(encoded, golden);
            let decoded = JobPayload::decode(operation, &golden).unwrap();
            assert_eq!(
                std::mem::discriminant(&decoded),
                std::mem::discriminant(&typed)
            );
            assert_eq!(decoded.kind(), typed.kind());
            assert_eq!(decoded.embedding_profile(), typed.embedding_profile());
            assert_eq!(decoded.expected_version(), typed.expected_version());
            assert_eq!(decoded.title(), typed.title());
            assert_eq!(decoded.target_version(), typed.target_version());
            assert_eq!(decoded.encode().unwrap(), (kind, golden));
        }
    }

    #[test]
    fn malformed_fields_and_required_fields_fail_without_raw_diagnostics() {
        let (_, operation, mut capture) = fixtures()
            .into_iter()
            .find(|(_, operation, _)| *operation == "semantic_extract")
            .unwrap();
        capture["targets"][0]
            .as_object_mut()
            .unwrap()
            .remove("expected_version");
        assert!(JobPayload::decode(operation, &capture).is_err());
        for (_, operation, golden) in fixtures() {
            for (field, value) in golden.as_object().unwrap() {
                if field == "schema_version" || value.is_null() {
                    continue;
                }
                let mut malformed = golden.clone();
                malformed[field] = json!({"private_source":"must not appear in errors"});
                let error = JobPayload::decode(operation, &malformed).unwrap_err();
                assert!(
                    matches!(error, AppError::Invalid(ref text) if text == "invalid job payload")
                );
            }
        }
        for (operation, fields) in [
            ("publish", &["format"][..]),
            ("ingest", &["format", "title"][..]),
            ("restore", &["target_version", "expected_version"][..]),
            ("extract", &["archive_turn", "session_id"][..]),
            ("message_batch_ingest", &["accepted_spec"][..]),
            (
                "semantic_publish",
                &["semantic_members", "semantic_status", "parser"][..],
            ),
            (
                "semantic_extract",
                &[
                    "targets",
                    "properties",
                    "extractor",
                    "extraction_profile",
                    "extraction_model",
                ][..],
            ),
            ("prepare_knowledge_review", &["draft", "revision"][..]),
            ("cleanup", &["target", "id"][..]),
            (
                "improve",
                &[
                    "session_id",
                    "improve_id",
                    "extraction_profile",
                    "extraction_model",
                ][..],
            ),
            ("consolidate_memory", &["extraction_profile"][..]),
        ] {
            let golden = fixtures()
                .into_iter()
                .find(|(_, op, _)| *op == operation)
                .unwrap()
                .2;
            for field in fields {
                let mut malformed = golden.clone();
                malformed.as_object_mut().unwrap().remove(*field);
                assert!(JobPayload::decode(operation, &malformed).is_err());
            }
        }
        for (_, operation, golden) in fixtures() {
            for field in [
                "embedding_profile",
                "expected_version",
                "title",
                "suggested_identity",
            ] {
                if golden.get(field).is_some_and(Value::is_null) {
                    let mut malformed = golden.clone();
                    malformed[field] = json!(["private source"]);
                    assert!(JobPayload::decode(operation, &malformed).is_err());
                }
            }
        }
    }

    #[test]
    fn absent_optional_fields_keep_existing_none_semantics() {
        for (typed, operation, golden) in fixtures() {
            let mut absent = golden.clone();
            for field in [
                "embedding_profile",
                "expected_version",
                "title",
                "suggested_identity",
            ] {
                if golden.get(field).is_some_and(Value::is_null) {
                    absent.as_object_mut().unwrap().remove(field);
                }
            }
            assert_eq!(
                JobPayload::decode(operation, &absent)
                    .unwrap()
                    .encode()
                    .unwrap(),
                typed.encode().unwrap()
            );
        }
    }

    #[test]
    fn schema_and_unknown_operation_errors_are_fixed_and_redacted() {
        let base = json!({"schema_version":1,"embedding_profile":null});
        for version in [
            Value::Null,
            json!(0),
            json!(2),
            json!("1"),
            json!(1.0),
            json!(-1),
        ] {
            let mut value = base.clone();
            value["schema_version"] = version;
            assert!(
                matches!(JobPayload::decode("extract", &value), Err(AppError::Invalid(ref text)) if text == "unsupported job payload schema")
            );
        }
        assert!(JobPayload::decode("extract", &json!({})).is_err());
        for malformed in [Value::Null, json!([]), json!("private source")] {
            assert!(
                matches!(JobPayload::decode("extract", &malformed), Err(AppError::Invalid(ref text)) if text == "invalid job payload")
            );
        }
        assert!(
            matches!(JobPayload::decode("private source", &base), Err(AppError::Invalid(ref text)) if text == "unknown job operation")
        );
    }

    #[test]
    fn recovery_extras_stay_in_original_envelope_and_do_not_affect_decode() {
        for (_, operation, golden) in fixtures() {
            let mut envelope = golden.clone();
            envelope["publication"] = json!({"generation":7,"opaque":"saved publication"});
            envelope["semantic_capture_plan"] = json!({"opaque":"saved plan"});
            envelope["future_field"] = json!([1, 2, 3]);
            // A payload field cannot override the operation selected by storage.
            envelope["__job_payload_kind"] = json!("cleanup");
            let original = envelope.clone();
            let decoded = JobPayload::decode(operation, &envelope).unwrap();
            assert_eq!(envelope, original);
            assert_eq!(decoded.encode().unwrap().1, golden);
        }
    }
}
