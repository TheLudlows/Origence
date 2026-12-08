//! Real SQLite publication contracts with an AnySeek HTTP protocol fixture through public callers.
//!
//! Existing message-batch tests cover vector failures and authority failures.
//! These tests cover the new full-text surface, its authority boundary, and the
//! retrieval behavior that must survive the backend replacement. All model/index IO
//! uses deterministic localhost fixtures; no model quality or native ranking is evaluated.
#![cfg(feature = "host")]

use crate::fixture_keys::FixtureKeys;
use axum::{Json, Router, routing::post};
use origence::{
    error::AppError,
    messages::{
        AcceptedMessageSpec, IngestReceipt, MessageBatch, PublicationStatus, SourceMessage,
    },
    models::Models,
    parsing,
    service::Service,
    storage::{
        AuthorizedScope, DomainTx, FullTextEntry, FullTextQuery, LedgerEntry, LedgerKey,
        Permission, RelationalStore, Scope, SourceVersion, Surface, VectorEntry, sqlite_db,
    },
    types::{AuthContext, RetrievalComponents, SearchInput},
    worker,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};
use tokio::task::JoinHandle;
use uuid::Uuid;

struct FixtureModels {
    base: String,
    embeddings: Arc<AtomicUsize>,
    chats: Arc<AtomicUsize>,
    task: JoinHandle<()>,
}

impl FixtureModels {
    async fn start() -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let embeddings = Arc::new(AtomicUsize::new(0));
        let chats = Arc::new(AtomicUsize::new(0));
        let embedding_calls = embeddings.clone();
        let chat_calls = chats.clone();
        let app = Router::new()
            .route(
                "/embeddings",
                post(move |Json(input): Json<Value>| {
                    let calls = embedding_calls.clone();
                    async move {
                        assert_eq!(input["dimensions"], 2);
                        calls.fetch_add(1, Ordering::SeqCst);
                        Json(json!({"data":[{"embedding":[1.0,0.5]}]}))
                    }
                }),
            )
            .route(
                "/chat/completions",
                post(move || {
                    let calls = chat_calls.clone();
                    async move {
                        calls.fetch_add(1, Ordering::SeqCst);
                        (
                            axum::http::StatusCode::SERVICE_UNAVAILABLE,
                            Json(json!({"error":"raw-only fixture must not extract"})),
                        )
                    }
                }),
            );
        let task = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Self {
            base,
            embeddings,
            chats,
            task,
        }
    }

    fn models(&self) -> Models {
        Models::configured(
            self.base.clone(),
            "local-fixture".into(),
            Some("storage-fixture-v1".into()),
            None,
            2,
        )
        .unwrap()
    }

    fn spec(&self) -> AcceptedMessageSpec {
        AcceptedMessageSpec::raw_only(self.models().profile.unwrap())
    }
}

impl Drop for FixtureModels {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn scope(auth: &AuthContext) -> Scope {
    Scope {
        tenant_id: auth.tenant_id,
        workspace_id: auth.workspace_id,
    }
}

fn authorized(auth: &AuthContext) -> AuthorizedScope {
    AuthorizedScope {
        scope: scope(auth),
        principal_id: auth.id,
        role: auth.role.clone(),
    }
}

async fn provision(service: &Service) -> (String, AuthContext) {
    let scope = Scope {
        tenant_id: Uuid::new_v4(),
        workspace_id: Uuid::new_v4(),
    };
    service
        .engine
        .relational()
        .create_workspace(
            scope.tenant_id,
            scope.workspace_id,
            "production storage regression",
        )
        .await
        .unwrap();
    let key = service
        .engine
        .relational()
        .seed_workspace_key(scope)
        .await
        .unwrap();
    let auth = service.auth(&key.token).await.unwrap();
    (key.token, auth)
}

fn batch(id: &str, texts: &[&str]) -> MessageBatch {
    MessageBatch {
        batch_id: id.into(),
        session_id: "storage-contract".into(),
        messages: texts
            .iter()
            .map(|text| SourceMessage {
                role: "tool".into(),
                content: (*text).into(),
                timestamp: None,
            })
            .collect(),
    }
}

fn query(text: &str, mode: &str, summaries: bool) -> SearchInput {
    SearchInput {
        applicability_labels: Default::default(),
        knowledge_base_id: None,
        query: text.into(),
        mode: mode.into(),
        limit: 100,
        allow_partial: false,
        memory_identity: None,
        components: RetrievalComponents {
            summaries,
            graph: false,
        },
    }
}

async fn context(service: &Service, auth: &AuthContext, text: &str, mode: &str) -> Value {
    serde_json::to_value(
        service
            .evidence_bundle(
                auth,
                serde_json::from_value(json!({
                    "query":text,"mode":mode,"budget":32000,
                    "routes":[{"route":"knowledge","limit":100,"max_bytes":32000}]
                }))
                .unwrap(),
            )
            .await
            .unwrap(),
    )
    .unwrap()
}

async fn assert_invisible(service: &Service, auth: &AuthContext) {
    for mode in ["keyword", "vector", "hybrid"] {
        let result = service
            .search(auth, query("Atlas", mode, false))
            .await
            .unwrap();
        assert_eq!(result["hits"], json!([]), "{mode}: {result}");
        let result = context(service, auth, "Atlas", mode).await;
        assert_eq!(result["items"], json!([]), "{mode}: {result}");
    }
}

async fn payload(service: &Service, receipt: &IngestReceipt) -> Value {
    let text: String = sqlite_db::query_scalar("SELECT payload FROM oc_jobs WHERE id=?")
        .bind(receipt.job_id)
        .fetch_one(service.engine.relational().pool())
        .await
        .unwrap();
    serde_json::from_str(&text).unwrap()
}

fn entries(receipt: &IngestReceipt, payload: &Value) -> Vec<FullTextEntry> {
    let generation = payload["publication"]["generation"].as_i64().unwrap();
    payload["publication"]["memories"][0]["chunks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|chunk| FullTextEntry {
            id: serde_json::from_value(chunk["id"].clone()).unwrap(),
            payload: origence::storage::ChunkPayload {
                content: chunk["chunk"]["content"].as_str().unwrap().into(),
                locator: chunk["chunk"]["locator"].clone(),
                summary: (!chunk["summary"].as_str().unwrap().is_empty()).then(|| {
                    origence::storage::ChunkSummary {
                        text: chunk["summary"].as_str().unwrap().into(),
                        model_revision: payload["publication"]["summary_model"]
                            .as_str()
                            .unwrap_or("")
                            .into(),
                    }
                }),
            },
            source: SourceVersion {
                source_id: receipt.source_event_id,
                version: receipt.target_version,
            },
            generation,
            search_terms: chunk["search_terms"].as_str().unwrap().to_owned(),
        })
        .collect()
}

async fn published_entries(
    service: &Service,
    dir: &std::path::Path,
    auth: &AuthContext,
    receipt: &IngestReceipt,
) -> Vec<FullTextEntry> {
    let ids: Vec<Uuid> =
        sqlite_db::query_scalar("SELECT id FROM oc_chunks WHERE asset_id=? ORDER BY ordinal")
            .bind(receipt.asset_id)
            .fetch_all(service.engine.relational().pool())
            .await
            .unwrap();
    let mut stored = crate::support::fixture(dir, Some(2)).published_payloads(scope(auth), &ids);
    let generation = payload(service, receipt).await["publication"]["generation"]
        .as_i64()
        .unwrap();
    ids.into_iter()
        .map(|id| {
            let payload = stored.remove(&id).unwrap();
            FullTextEntry {
                id,
                search_terms: parsing::lexical(&payload.content),
                payload,
                source: SourceVersion {
                    source_id: receipt.source_event_id,
                    version: receipt.target_version,
                },
                generation,
            }
        })
        .collect()
}

async fn native_ids(service: &Service, auth: &AuthContext, generation: i64) -> BTreeSet<Uuid> {
    crate::support::projection(service)
        .search_full_text(FullTextQuery {
            scope: scope(auth),
            artifact_ids: None,
            generation,
            search_terms: parsing::lexical("Atlas"),
            limit: 100,
        })
        .await
        .unwrap()
        .into_iter()
        .map(|hit| hit.id)
        .collect()
}

async fn publish(
    service: &Service,
    auth: &AuthContext,
    models: &FixtureModels,
    id: &str,
    text: &str,
) -> IngestReceipt {
    let receipt = service
        .submit_message_batch(auth, id, batch(id, &[text]), models.spec())
        .await
        .unwrap();
    assert!(worker::process_next(service).await.unwrap());
    assert_eq!(
        service.message_batch_status(auth, &receipt).await.unwrap(),
        PublicationStatus::Retrievable
    );
    receipt
}

#[tokio::test]
async fn full_text_write_failure_restarts_the_original_plan_without_partial_publication() {
    let models = FixtureModels::start().await;
    let dir = tempfile::tempdir().unwrap();
    let service = crate::support::open_service(dir.path(), models.models())
        .await
        .unwrap();
    let (token, auth) = provision(&service).await;
    // Reject actual adapter HTTP writes; no production worker fault hook.
    let remote = crate::support::fixture(dir.path(), Some(2));
    remote.reject_writes(true);
    let input = batch(
        "full-text-restart",
        &["Atlas 中文🙂 first", "Atlas café second"],
    );
    let receipt = service
        .submit_message_batch(&auth, "full-text-restart", input.clone(), models.spec())
        .await
        .unwrap();
    // Cleanup may encounter the intentionally broken native table too; the
    // durable job state below must be settled in either case.
    assert!(matches!(
        worker::process_next(&service).await,
        Ok(true) | Err(AppError::Unavailable(_))
    ));
    let job = service.job(&auth, receipt.job_id).await.unwrap();
    assert_eq!(job["state"], "retry_wait");
    assert_eq!(job["generation"], 1);
    assert_eq!(job["error_code"], "DEPENDENCY_UNAVAILABLE");
    assert_eq!(
        service.message_batch_status(&auth, &receipt).await.unwrap(),
        PublicationStatus::Pending
    );
    for table in ["oc_versions", "oc_chunks", "oc_index_entries"] {
        let count: i64 = sqlite_db::query_scalar(&format!("SELECT count(*) FROM {table}"))
            .fetch_one(service.engine.relational().pool())
            .await
            .unwrap();
        assert_eq!(count, 0, "{table}");
    }
    let saved = payload(&service, &receipt).await;
    let planned = entries(&receipt, &saved);
    assert_eq!(planned.len(), 2);
    let committed: i64 = sqlite_db::query_scalar(
        "SELECT count(*) FROM oc_artifact_ledger WHERE surface='full_text' AND state='committed'",
    )
    .fetch_one(service.engine.relational().pool())
    .await
    .unwrap();
    assert_eq!(committed, 0);
    let registered: i64 = sqlite_db::query_scalar(
        "SELECT count(*) FROM oc_artifact_ledger WHERE surface='full_text'",
    )
    .fetch_one(service.engine.relational().pool())
    .await
    .unwrap();
    assert_eq!(registered, planned.len() as i64);
    assert_invisible(&service, &auth).await;
    assert_eq!(
        service
            .submit_message_batch(&auth, "full-text-restart", input.clone(), models.spec())
            .await
            .unwrap(),
        receipt
    );
    let calls = models.embeddings.load(Ordering::SeqCst);
    remote.reject_writes(false);
    // Model a due retry abandoned in processing. Production scheduling and
    // recovery policy stay unchanged; only this fixture's clock/state moves.
    assert_eq!(
        sqlite_db::query(
            "UPDATE oc_jobs SET state='processing',next_retry_at=0 WHERE id=? AND state='retry_wait'",
        )
        .bind(receipt.job_id)
        .execute(service.engine.relational().pool())
        .await
        .unwrap()
        .rows_affected(),
        1
    );
    service.engine.shutdown().await.unwrap();
    drop(service);

    let service = crate::support::open_service(dir.path(), models.models())
        .await
        .unwrap();
    let auth = service.auth(&token).await.unwrap();
    assert_eq!(payload(&service, &receipt).await, saved);
    assert!(worker::process_next(&service).await.unwrap());
    assert_eq!(models.embeddings.load(Ordering::SeqCst), calls);
    assert_eq!(models.chats.load(Ordering::SeqCst), 0);
    assert_eq!(
        service.message_batch_status(&auth, &receipt).await.unwrap(),
        PublicationStatus::Retrievable
    );
    let expected: BTreeSet<_> = planned.iter().map(|entry| entry.id).collect();
    assert_eq!(native_ids(&service, &auth, 1).await, expected);
    let committed: i64 = sqlite_db::query_scalar(
        "SELECT count(*) FROM oc_artifact_ledger WHERE surface='full_text' AND state='committed'",
    )
    .fetch_one(service.engine.relational().pool())
    .await
    .unwrap();
    assert_eq!(committed, planned.len() as i64);
    for mode in ["keyword", "vector", "hybrid"] {
        let result = service
            .search(&auth, query("Atlas", mode, false))
            .await
            .unwrap();
        let hits = result["hits"].as_array().unwrap();
        let actual: BTreeSet<Uuid> = hits
            .iter()
            .map(|hit| serde_json::from_value(hit["chunk_id"].clone()).unwrap())
            .collect();
        assert_eq!(actual, expected, "{mode}");
        assert_eq!(hits.len(), expected.len());
        let result = context(&service, &auth, "Atlas", mode).await;
        assert_eq!(result["items"].as_array().unwrap().len(), expected.len());
        assert!(result["items"].as_array().unwrap().iter().all(|item| {
            item["provenance"]["asset_id"] == json!(receipt.asset_id)
                && item["content"].as_str().unwrap().contains("Atlas")
        }));
    }
    assert_eq!(
        service
            .submit_message_batch(&auth, "full-text-restart", input.clone(), models.spec())
            .await
            .unwrap(),
        receipt
    );
    let mut changed = input;
    changed.messages[0].content.push_str(" changed");
    assert!(matches!(
        service
            .submit_message_batch(&auth, "full-text-restart", changed, models.spec())
            .await,
        Err(AppError::Conflict(_))
    ));
    assert!(matches!(
        service
            .job_action(&auth, "no-republish", receipt.job_id, "retry")
            .await,
        Err(AppError::Conflict(_))
    ));
    let completed = payload(&service, &receipt).await;
    assert_eq!(
        completed["publication"]["receipt_metadata"],
        saved["publication"]["receipt_metadata"]
    );
    assert_eq!(
        completed["publication"]["memories"][0]["chunks"],
        json!(
            planned
                .iter()
                .map(|entry| json!({"id":entry.id}))
                .collect::<Vec<_>>()
        )
    );
    for (table, expected) in [
        ("oc_jobs", 1),
        ("oc_events", 1),
        ("oc_assets", 1),
        ("oc_versions", 1),
        ("oc_chunks", 2),
    ] {
        let count: i64 = sqlite_db::query_scalar(&format!("SELECT count(*) FROM {table}"))
            .fetch_one(service.engine.relational().pool())
            .await
            .unwrap();
        assert_eq!(count, expected, "{table}");
    }
    assert!(!worker::process_next(&service).await.unwrap());
    service.engine.shutdown().await.unwrap();
}

#[tokio::test]
async fn withdrawn_source_is_hidden_before_cleanup_and_cannot_be_resurrected_by_native_rows() {
    let models = FixtureModels::start().await;
    let dir = tempfile::tempdir().unwrap();
    let service = crate::support::open_service(dir.path(), models.models())
        .await
        .unwrap();
    let (token, auth) = provision(&service).await;
    let (_, other) = provision(&service).await;
    let receipt = publish(
        &service,
        &auth,
        &models,
        "withdraw",
        "Atlas retained original",
    )
    .await;
    let indexed = published_entries(&service, dir.path(), &auth, &receipt).await;
    let expected: BTreeSet<_> = indexed.iter().map(|entry| entry.id).collect();
    assert_eq!(native_ids(&service, &auth, 1).await, expected);
    service
        .delete(&auth, "withdraw-source", receipt.source_event_id, "event")
        .await
        .unwrap();
    // Native data is still present, but withdrawal is immediately authoritative.
    assert_eq!(native_ids(&service, &auth, 1).await, expected);
    assert_invisible(&service, &auth).await;
    assert_eq!(
        service.message_batch_status(&auth, &receipt).await.unwrap(),
        PublicationStatus::Invisible
    );
    assert!(worker::process_next(&service).await.unwrap());
    assert!(native_ids(&service, &auth, 1).await.is_empty());
    crate::support::projection(&service)
        .upsert_full_text(scope(&auth), indexed.clone())
        .await
        .unwrap();
    // A residual/replayed index record is never permission to publish. Reusing
    // every native ID in another scope also cannot lend it relational authority.
    crate::support::projection(&service)
        .upsert_full_text(scope(&other), indexed)
        .await
        .unwrap();
    assert_eq!(native_ids(&service, &auth, 1).await, expected);
    assert_eq!(native_ids(&service, &other, 1).await, expected);
    assert_invisible(&service, &auth).await;
    assert_invisible(&service, &other).await;
    assert_eq!(
        service
            .submit_message_batch(
                &auth,
                "withdraw",
                batch("withdraw", &["Atlas retained original"]),
                models.spec(),
            )
            .await
            .unwrap(),
        receipt
    );
    assert_eq!(
        service.message_batch_status(&auth, &receipt).await.unwrap(),
        PublicationStatus::Invisible
    );
    service.engine.shutdown().await.unwrap();
    drop(service);
    let service = crate::support::open_service(dir.path(), models.models())
        .await
        .unwrap();
    let auth = service.auth(&token).await.unwrap();
    assert_invisible(&service, &auth).await;
    assert_eq!(
        service.message_batch_status(&auth, &receipt).await.unwrap(),
        PublicationStatus::Invisible
    );
    service.engine.shutdown().await.unwrap();
}

#[tokio::test]
async fn native_replays_vote_once_and_conflicting_committed_generations_fail_closed() {
    let models = FixtureModels::start().await;
    let dir = tempfile::tempdir().unwrap();
    let service = crate::support::open_service(dir.path(), models.models())
        .await
        .unwrap();
    let (_, auth) = provision(&service).await;
    let receipt = publish(&service, &auth, &models, "rrf", "Atlas single evidence").await;
    let entry = published_entries(&service, dir.path(), &auth, &receipt)
        .await
        .remove(0);
    let before = service
        .search(&auth, query("Atlas", "hybrid", false))
        .await
        .unwrap();
    let context_before = context(&service, &auth, "Atlas", "hybrid").await;
    assert_eq!(before["hits"].as_array().unwrap().len(), 1);
    assert!((before["hits"][0]["score"].as_f64().unwrap() - 2.0 / 61.0).abs() < 1e-12);
    assert_eq!(
        context_before["items"][0]["retrieval_routes"],
        json!(["keyword", "vector"])
    );
    for _ in 0..2 {
        crate::support::projection(&service)
            .upsert_full_text(scope(&auth), vec![entry.clone()])
            .await
            .unwrap();
        crate::support::projection(&service)
            .upsert(
                scope(&auth),
                vec![VectorEntry {
                    id: entry.id,
                    source: entry.source,
                    generation: entry.generation,
                    profile: models.spec().embedding_profile,
                    dimension: 2,
                    embedding: vec![1.0, 0.5],
                }],
            )
            .await
            .unwrap();
    }
    let native = crate::support::projection(&service)
        .search_full_text(FullTextQuery {
            scope: scope(&auth),
            artifact_ids: Some(vec![entry.id]),
            generation: entry.generation,
            search_terms: parsing::lexical("Atlas"),
            limit: 100,
        })
        .await
        .unwrap();
    assert_eq!(native.len(), 1);
    assert_eq!(native[0].id, entry.id);
    assert_eq!(native[0].source, entry.source);
    assert_eq!(
        service
            .search(&auth, query("Atlas", "hybrid", false))
            .await
            .unwrap()["hits"],
        before["hits"]
    );
    assert_eq!(
        context(&service, &auth, "Atlas", "hybrid").await["items"],
        context_before["items"]
    );

    // An uncommitted generation never lends its score or visibility. Unlike a
    // corrupted source within an eligible generation, it is not queried at all.
    let mut uncommitted = entry.clone();
    uncommitted.generation = 2;
    crate::support::projection(&service)
        .upsert_full_text(scope(&auth), vec![uncommitted.clone()])
        .await
        .unwrap();
    let mut vectors = vec![VectorEntry {
        id: uncommitted.id,
        source: uncommitted.source,
        generation: uncommitted.generation,
        profile: models.spec().embedding_profile,
        dimension: 2,
        embedding: vec![1.0, 0.5],
    }];
    // If this candidate passes validation, its 1.0 would replace the only
    // legitimate cosine score of 2.25 / sqrt(5.3125) and make this boundary failure observable.
    vectors.push(VectorEntry {
        id: entry.id,
        source: entry.source,
        generation: entry.generation,
        profile: models.spec().embedding_profile,
        dimension: 2,
        embedding: vec![2.0, 0.5],
    });
    crate::support::projection(&service)
        .upsert(scope(&auth), vectors)
        .await
        .unwrap();
    let expected_cosine = 2.25_f64 / 5.3125_f64.sqrt();
    let vectors = service
        .search(&auth, query("Atlas", "vector", false))
        .await
        .unwrap();
    assert_eq!(vectors["hits"].as_array().unwrap().len(), 1);
    assert!((vectors["hits"][0]["score"].as_f64().unwrap() - expected_cosine).abs() < 1e-6);
    let vectors = context(&service, &auth, "Atlas", "vector").await;
    assert_eq!(vectors["items"].as_array().unwrap().len(), 1);
    assert!((vectors["items"][0]["score"].as_f64().unwrap() - expected_cosine).abs() < 1e-6);
    assert_eq!(
        service
            .search(&auth, query("Atlas", "hybrid", false))
            .await
            .unwrap()["hits"],
        before["hits"]
    );
    assert_eq!(
        context(&service, &auth, "Atlas", "hybrid").await["items"],
        context_before["items"]
    );

    // Normal plans never reuse one chunk UUID for two committed generations.
    // There is no active-generation pointer to choose between these records;
    // injecting conflicting authority must fail closed, never take max/first.
    let mut tx = service
        .engine
        .relational()
        .begin(authorized(&auth))
        .await
        .unwrap();
    tx.check_permission(Permission::Write).await.unwrap();
    tx.index_ready(
        entry.id,
        &models.spec().embedding_profile,
        2,
        uncommitted.generation,
    )
    .await
    .unwrap();
    for surface in [Surface::FullText, Surface::Vector] {
        let key = LedgerKey {
            scope: scope(&auth),
            source: entry.source,
            artifact_id: entry.id,
            generation: uncommitted.generation,
            surface,
        };
        tx.register_pending(LedgerEntry {
            key,
            artifact_type: "chunk".into(),
        })
        .await
        .unwrap();
        tx.confirm_committed(key).await.unwrap();
    }
    tx.commit().await.unwrap();
    for mode in ["keyword", "vector", "hybrid"] {
        assert!(
            matches!(
                service.search(&auth, query("Atlas", mode, false)).await,
                Err(AppError::Conflict(_))
            ),
            "{mode}"
        );
        let input = serde_json::from_value(json!({
            "query":"Atlas","mode":mode,"budget":32000,
            "routes":[{"route":"knowledge","limit":100,"max_bytes":32000}]
        }))
        .unwrap();
        assert!(
            matches!(
                service.evidence_bundle(&auth, input).await,
                Err(AppError::Conflict(_))
            ),
            "{mode}"
        );
    }
    // This fixture never asserts membership at a tied top-k cutoff.
    service.engine.shutdown().await.unwrap();
}

#[tokio::test]
async fn completed_receipt_requires_every_exact_full_text_ledger_member() {
    let models = FixtureModels::start().await;
    let dir = tempfile::tempdir().unwrap();
    let service = crate::support::open_service(dir.path(), models.models())
        .await
        .unwrap();
    let (_, auth) = provision(&service).await;
    let receipt = service
        .submit_message_batch(
            &auth,
            "full-text-readiness",
            batch("full-text-readiness", &["Atlas first", "Atlas second"]),
            models.spec(),
        )
        .await
        .unwrap();
    assert!(worker::process_next(&service).await.unwrap());
    let planned = published_entries(&service, dir.path(), &auth, &receipt).await;
    assert_eq!(planned.len(), 2);
    assert_eq!(
        service.message_batch_status(&auth, &receipt).await.unwrap(),
        PublicationStatus::Retrievable
    );
    // The native index still contains both chunks throughout. A completed job
    // or another chunk's committed ledger cannot substitute for this member.
    for entry in planned {
        for state in ["pending", "retry_wait", "orphan"] {
            assert_eq!(
                sqlite_db::query(
                    "UPDATE oc_artifact_ledger SET state=? WHERE tenant_id=? AND workspace_id=? AND artifact_id=? AND surface='full_text'",
                )
                .bind(state)
                .bind(auth.tenant_id)
                .bind(auth.workspace_id)
                .bind(entry.id)
                .execute(service.engine.relational().pool())
                .await
                .unwrap()
                .rows_affected(),
                1
            );
            assert_eq!(
                service.message_batch_status(&auth, &receipt).await.unwrap(),
                PublicationStatus::Invisible,
                "{state}"
            );
        }
        sqlite_db::query(
            "UPDATE oc_artifact_ledger SET state='committed' WHERE tenant_id=? AND workspace_id=? AND artifact_id=? AND surface='full_text'",
        )
        .bind(auth.tenant_id)
        .bind(auth.workspace_id)
        .bind(entry.id)
        .execute(service.engine.relational().pool())
        .await
        .unwrap();
        assert_eq!(
            service.message_batch_status(&auth, &receipt).await.unwrap(),
            PublicationStatus::Retrievable
        );
    }
    service.engine.shutdown().await.unwrap();
}

fn scores(result: &Value) -> BTreeMap<Uuid, f64> {
    result["hits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|hit| {
            (
                serde_json::from_value(hit["chunk_id"].clone()).unwrap(),
                hit["score"].as_f64().unwrap(),
            )
        })
        .collect()
}

#[tokio::test]
async fn summary_and_matches_inside_one_native_chunk_without_cross_chunk_leakage() {
    let models = FixtureModels::start().await;
    let dir = tempfile::tempdir().unwrap();
    let service = crate::support::open_service(dir.path(), models.models())
        .await
        .unwrap();
    let (_, auth) = provision(&service).await;
    let mut chunks = Vec::new();
    for (id, text, summary) in [
        ("both", "original first", "alpha beta"),
        ("alpha", "original second", "alpha"),
        ("beta", "original third", "beta"),
    ] {
        let receipt = publish(&service, &auth, &models, id, text).await;
        let mut entry = published_entries(&service, dir.path(), &auth, &receipt)
            .await
            .remove(0);
        chunks.push(entry.id);
        entry.payload.summary = Some(origence::storage::ChunkSummary {
            text: summary.to_owned(),
            model_revision: "fixture".into(),
        });
        crate::support::projection(&service)
            .upsert_full_text(scope(&auth), vec![entry])
            .await
            .unwrap();
    }
    assert_eq!(
        service
            .search(&auth, query("alpha beta", "keyword", false))
            .await
            .unwrap()["hits"],
        json!([])
    );
    assert_eq!(
        context(&service, &auth, "alpha beta", "keyword").await["items"],
        json!([])
    );
    let without = service
        .search(&auth, query("alpha beta", "hybrid", false))
        .await
        .unwrap();
    let remote = crate::support::fixture(dir.path(), Some(2));
    remote.clear_queries();
    let with = service
        .search(&auth, query("alpha beta", "hybrid", true))
        .await
        .unwrap();
    let requests = remote.queries();
    let reads_payload = |request: &Value| {
        request["fields"]
            .as_array()
            .is_some_and(|fields| fields.iter().any(|field| field == "payload"))
    };
    let preflights = requests.iter().filter(|request| {
        request["query"] == ""
            && request["fields"].as_array().is_some_and(|f| !f.is_empty())
            && !reads_payload(request)
    });
    let vector_requests = requests.iter().filter(|r| r.get("query_vector").is_some());
    assert_eq!(preflights.clone().count(), vector_requests.count());
    assert!(preflights.clone().count() > 0);
    for preflight in preflights {
        assert_eq!(preflight["count"], true);
        assert!(
            preflight["fields"]
                .as_array()
                .unwrap()
                .contains(&json!("profile"))
        );
        assert!(
            preflight["filter"]
                .as_array()
                .unwrap()
                .iter()
                .all(|filter| {
                    !matches!(
                        filter["String"]["field"].as_str(),
                        Some("profile" | "dimension")
                    )
                })
        );
    }
    for score in requests.iter().filter(|request| {
        request.get("query_vector").is_some()
            || request["query"]
                .as_str()
                .is_some_and(|terms| !terms.is_empty())
    }) {
        let fields = score["fields"].as_array().unwrap();
        assert_eq!(score["count"], false);
        assert!(fields.contains(&json!("source_version")));
        assert!(fields.contains(&json!("generation")));
        assert!(!fields.contains(&json!("payload")));
        let vector = score.get("query_vector").is_some();
        assert_eq!(fields.contains(&json!("profile")), vector);
        assert_eq!(fields.contains(&json!("dimension")), vector);
    }
    let content_reads: Vec<_> = requests.iter().filter(|r| reads_payload(r)).collect();
    assert_eq!(content_reads.len(), 1, "read the final hits as one batch");
    let content_read = content_reads[0];
    assert_eq!(content_read["count"], true);
    let fields = content_read["fields"].as_array().unwrap();
    for field in [
        "source_version",
        "generation",
        "graph",
        "graph_keys",
        "endpoint_ids",
    ] {
        assert!(fields.iter().any(|f| f == field));
    }
    for field in ["vector", "terms", "summary_terms"] {
        assert!(fields.iter().all(|f| f != field));
    }
    let (without, with) = (scores(&without), scores(&with));
    assert_eq!(without.len(), 3);
    assert_eq!(with.len(), 3);
    assert!((with[&chunks[0]] - without[&chunks[0]] - 1.0 / 61.0).abs() < 1e-12);
    for chunk in &chunks[1..] {
        assert_eq!(with[chunk], without[chunk]);
    }
    assert_eq!(models.chats.load(Ordering::SeqCst), 0);
    service.engine.shutdown().await.unwrap();
}

async fn assert_storage_mismatch(service: &Service, auth: &AuthContext) {
    for mode in ["keyword", "vector", "hybrid"] {
        let search = service.search(auth, query("Atlas", mode, false)).await;
        assert!(
            matches!(
                search,
                Err(AppError::Conflict(_) | AppError::Unavailable(_))
            ),
            "{mode} must report native/authority mismatch, got {search:?}"
        );
        let request = serde_json::from_value(json!({
            "query":"Atlas","mode":mode,"budget":32000,
            "routes":[{"route":"knowledge","limit":100,"max_bytes":32000}]
        }))
        .unwrap();
        let context = service.evidence_bundle(auth, request).await;
        assert!(
            matches!(
                context,
                Err(AppError::Conflict(_) | AppError::Unavailable(_))
            ),
            "{mode} Context must report native/authority mismatch, got {context:?}"
        );
    }
}

#[tokio::test]
async fn wrong_source_rows_cannot_silently_consume_the_authorized_candidate_budget() {
    let models = FixtureModels::start().await;
    let dir = tempfile::tempdir().unwrap();
    let service = crate::support::open_service(dir.path(), models.models())
        .await
        .unwrap();
    let (_, auth) = provision(&service).await;
    let receipt = service
        .submit_message_batch(
            &auth,
            "native-coverage",
            batch("native-coverage", &["Atlas first", "Atlas second"]),
            models.spec(),
        )
        .await
        .unwrap();
    assert!(worker::process_next(&service).await.unwrap());
    let originals = published_entries(&service, dir.path(), &auth, &receipt).await;
    assert_eq!(originals.len(), 2);
    let vector = |entry: &FullTextEntry| VectorEntry {
        id: entry.id,
        source: entry.source,
        generation: entry.generation,
        profile: models.spec().embedding_profile,
        dimension: 2,
        embedding: vec![1.0, 0.5],
    };
    let mut wrong = originals[0].clone();
    wrong.source.source_id = Uuid::new_v4();
    crate::support::projection(&service)
        .upsert_full_text(scope(&auth), vec![wrong.clone()])
        .await
        .unwrap();
    // A lexical-only extra record is invisible behind the vector profile
    // filter. The common hybrid check must still reject that duplicate.
    assert_eq!(
        scores(
            &service
                .search(&auth, query("Atlas", "vector", false))
                .await
                .unwrap()
        )
        .len(),
        2
    );
    assert!(matches!(
        service.search(&auth, query("Atlas", "hybrid", true)).await,
        Err(AppError::Conflict(_) | AppError::Unavailable(_))
    ));

    // A total row count is insufficient: one absent eligible chunk plus one
    // wrong-source copy of another chunk still equals two physical rows.
    crate::support::projection(&service)
        .delete_objects(scope(&auth), vec![originals[1].id])
        .await
        .unwrap();
    crate::support::projection(&service)
        .upsert(scope(&auth), vec![vector(&wrong)])
        .await
        .unwrap();
    assert_storage_mismatch(&service, &auth).await;

    crate::support::projection(&service)
        .upsert_full_text(scope(&auth), vec![originals[1].clone()])
        .await
        .unwrap();
    crate::support::projection(&service)
        .upsert(scope(&auth), vec![vector(&originals[1])])
        .await
        .unwrap();
    // More than the production branch cap have a legal chunk UUID and scope,
    // but the wrong source version. Post-limit hiding would silently lose
    // valid matches; exact vector routing cannot fix that ordering mistake.
    let residuals: Vec<_> = (2..=126)
        .map(|version| FullTextEntry {
            source: SourceVersion {
                source_id: originals[0].source.source_id,
                version,
            },
            ..originals[0].clone()
        })
        .collect();
    crate::support::projection(&service)
        .upsert_full_text(scope(&auth), residuals.clone())
        .await
        .unwrap();
    crate::support::projection(&service)
        .upsert(scope(&auth), residuals.iter().map(&vector).collect())
        .await
        .unwrap();
    assert_storage_mismatch(&service, &auth).await;
    // Even exact ID coverage and one row per ID are insufficient if a lone
    // replacement carries the wrong source/version and no longer matches the
    // query. It cannot be detected by validating returned top-k hits alone.
    for replace_source in [true, false] {
        crate::support::projection(&service)
            .delete_objects(
                scope(&auth),
                originals.iter().map(|entry| entry.id).collect(),
            )
            .await
            .unwrap();
        let mut replacement = originals[0].clone();
        if replace_source {
            replacement.source.source_id = Uuid::new_v4();
        } else {
            replacement.source.version += 1;
        }
        replacement.search_terms = parsing::lexical("unrelated tokens");
        let rows = vec![replacement, originals[1].clone()];
        crate::support::projection(&service)
            .upsert_full_text(scope(&auth), rows.clone())
            .await
            .unwrap();
        crate::support::projection(&service)
            .upsert(scope(&auth), rows.iter().map(&vector).collect())
            .await
            .unwrap();
        let native = crate::support::projection(&service)
            .search_full_text(FullTextQuery {
                scope: scope(&auth),
                artifact_ids: None,
                generation: 1,
                search_terms: parsing::lexical("Atlas"),
                limit: 100,
            })
            .await
            .unwrap();
        assert_eq!(native.len(), 1);
        assert_eq!(native[0].id, originals[1].id);
        assert_storage_mismatch(&service, &auth).await;
    }
    // Fail-closed detection is the contract here. This is not an ANN recall
    // proof, a tied-cutoff membership oracle, or a concurrent-snapshot claim.
    service.engine.shutdown().await.unwrap();
}

#[tokio::test]
async fn committed_full_text_table_loss_blocks_readiness_search_and_reopen() {
    let models = FixtureModels::start().await;
    let dir = tempfile::tempdir().unwrap();
    let service = crate::support::open_service(dir.path(), models.models())
        .await
        .unwrap();
    let (_, auth) = provision(&service).await;
    assert!(
        !service
            .engine
            .relational()
            .has_committed_full_text()
            .await
            .unwrap()
    );
    service.worker_running.store(true, Ordering::Release);
    assert!(
        service.ready().await,
        "a fresh empty authority does not require an FTS table"
    );
    service.worker_running.store(false, Ordering::Release);
    let receipt = publish(
        &service,
        &auth,
        &models,
        "missing-table",
        "Atlas committed evidence",
    )
    .await;
    let indexed = published_entries(&service, dir.path(), &auth, &receipt).await;
    let (_, second) = provision(&service).await;
    publish(
        &service,
        &second,
        &models,
        "another-table",
        "Another publication",
    )
    .await;
    // Isolate the storage half of readiness without starting another worker.
    // No job is pending, and no background task races the test-owned move.
    service.worker_running.store(true, Ordering::Release);
    let remote = crate::support::fixture(dir.path(), Some(2));
    let (live_before, info_before) = (remote.live_requests(), remote.routes().len());
    assert!(service.ready().await);
    assert_eq!(remote.live_requests() - live_before, 1);
    let mut expected = [&auth, &second].map(|auth| {
        let scope = scope(auth);
        (
            scope.tenant_id.to_string(),
            format!("ws_{}", scope.workspace_id.simple()),
        )
    });
    expected.sort_unstable();
    assert_eq!(&remote.routes()[info_before..], expected.as_slice());
    remote.info_override("vector_dimensions", json!(3));
    assert!(!service.ready().await);
    remote.info_override("vector_dimensions", json!(2));
    assert!(service.ready().await);
    remote.unavailable(true);
    assert!(!service.ready().await);
    let native = crate::support::projection(&service)
        .search_full_text(FullTextQuery {
            scope: scope(&auth),
            artifact_ids: Some(indexed.iter().map(|entry| entry.id).collect()),
            generation: 1,
            search_terms: parsing::lexical("Atlas"),
            limit: 100,
        })
        .await;
    assert!(matches!(
        native,
        Err(origence::storage::StorageError::Unavailable(_))
    ));
    assert!(matches!(
        service.message_batch_status(&auth, &receipt).await,
        Err(AppError::Unavailable(_))
    ));
    assert!(matches!(
        service
            .search(&auth, query("Atlas", "keyword", false))
            .await,
        Err(AppError::Unavailable(_))
    ));
    let request = serde_json::from_value(json!({
        "query":"Atlas","mode":"keyword","budget":32000,
        "routes":[{"route":"knowledge","limit":100,"max_bytes":32000}]
    }))
    .unwrap();
    assert!(matches!(
        service.evidence_bundle(&auth, request).await,
        Err(AppError::Unavailable(_))
    ));
    service.worker_running.store(false, Ordering::Release);
    service.engine.shutdown().await.unwrap();
    drop(service);
    assert!(matches!(
        crate::support::open_service(dir.path(), models.models()).await,
        Err(AppError::Unavailable(_))
    ));
    // The missing derived surface must not cause silent authority deletion or
    // automatic recreation. Restore the same dataset to verify the same source.
    remote.unavailable(false);
    let service = crate::support::open_service(dir.path(), models.models())
        .await
        .unwrap();
    let result = service
        .search(&auth, query("Atlas", "keyword", false))
        .await
        .unwrap();
    assert_eq!(result["hits"].as_array().unwrap().len(), 1);
    assert_eq!(result["hits"][0]["content"], "Atlas committed evidence");
    assert_eq!(
        service.message_batch_status(&auth, &receipt).await.unwrap(),
        PublicationStatus::Retrievable
    );
    service.engine.shutdown().await.unwrap();
}

#[tokio::test]
async fn committed_vector_table_loss_blocks_readiness_and_receipt_but_withdrawal_allows_cleanup() {
    let models = FixtureModels::start().await;
    let dir = tempfile::tempdir().unwrap();
    let service = crate::support::open_service(dir.path(), models.models())
        .await
        .unwrap();
    let (_, auth) = provision(&service).await;
    assert!(
        service
            .engine
            .relational()
            .committed_vector_profiles()
            .await
            .unwrap()
            .is_empty()
    );
    let receipt = publish(
        &service,
        &auth,
        &models,
        "missing-vector",
        "Atlas vector evidence",
    )
    .await;
    let profile = models.spec().embedding_profile;
    assert_eq!(
        service
            .engine
            .relational()
            .committed_vector_profiles()
            .await
            .unwrap(),
        vec![(profile.clone(), 2)]
    );
    let remote = crate::support::fixture(dir.path(), Some(2));
    service.worker_running.store(true, Ordering::Release);
    assert!(service.ready().await);
    remote.unavailable(true);
    // Full text and vectors now share one collection: an outage affects both.
    assert!(
        crate::support::projection(&service)
            .check_full_text_available()
            .await
            .is_err()
    );
    assert!(!service.ready().await);
    assert!(matches!(
        service.message_batch_status(&auth, &receipt).await,
        Err(AppError::Unavailable(_))
    ));
    assert!(matches!(
        service.search(&auth, query("Atlas", "vector", false)).await,
        Err(AppError::Unavailable(_))
    ));
    service.worker_running.store(false, Ordering::Release);
    service.engine.shutdown().await.unwrap();
    drop(service);
    assert!(matches!(
        crate::support::open_service(dir.path(), models.models()).await,
        Err(AppError::Unavailable(_))
    ));

    remote.unavailable(false);
    let service = crate::support::open_service(dir.path(), models.models())
        .await
        .unwrap();
    assert_eq!(
        service.message_batch_status(&auth, &receipt).await.unwrap(),
        PublicationStatus::Retrievable
    );
    let result = service
        .search(&auth, query("Atlas", "vector", false))
        .await
        .unwrap();
    assert_eq!(result["hits"][0]["content"], "Atlas vector evidence");
    assert!(matches!(
        crate::support::projection(&service)
            .check_vector_available(&profile, 3)
            .await,
        Err(origence::storage::StorageError::Conflict(_))
    ));

    // These health queries deliberately check active current version roots,
    // not semantic support closure. A retracted root needs neither surface;
    // leftover committed ledger rows must not prevent startup from cleaning up.
    service
        .delete(
            &auth,
            "withdraw-before-reopen",
            receipt.source_event_id,
            "event",
        )
        .await
        .unwrap();
    assert!(
        !service
            .engine
            .relational()
            .has_committed_full_text()
            .await
            .unwrap()
    );
    assert!(
        service
            .engine
            .relational()
            .committed_vector_profiles()
            .await
            .unwrap()
            .is_empty()
    );
    let committed: i64 =
        sqlite_db::query_scalar("SELECT count(*) FROM oc_artifact_ledger WHERE state='committed'")
            .fetch_one(service.engine.relational().pool())
            .await
            .unwrap();
    assert!(
        committed > 0,
        "the fixture must retain the pre-cleanup publication ledger"
    );
    remote.unavailable(true);
    service.worker_running.store(true, Ordering::Release);
    assert!(
        !service.ready().await,
        "a unified dependency outage is not healthy, even after withdrawal"
    );
    service.worker_running.store(false, Ordering::Release);
    service.engine.shutdown().await.unwrap();
    drop(service);
    assert!(
        crate::support::open_service(dir.path(), models.models())
            .await
            .is_err()
    );
    remote.unavailable(false);
    let service = crate::support::open_service(dir.path(), models.models())
        .await
        .unwrap();
    assert_eq!(
        service.message_batch_status(&auth, &receipt).await.unwrap(),
        PublicationStatus::Invisible
    );
    assert_invisible(&service, &auth).await;
    service.engine.shutdown().await.unwrap();
}
