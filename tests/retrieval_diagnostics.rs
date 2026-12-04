//! Public HTTP/worker/SQLite checks; the protocol peer is not the real engine.
use crate::fixture_keys::FixtureKeys;
use crate::support::{fixture, open_service};
use origence::{client::HostClient, models::Models, storage::Scope, worker};
use reqwest::Method;
use serde_json::{Value, json};
use uuid::Uuid;

#[tokio::test]
async fn context_query_embedding_usage_is_bounded_and_redacted() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    let model_calls = Arc::new(AtomicUsize::new(0));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let model_base = format!("http://{}", listener.local_addr().unwrap());
    let handler = {
        let model_calls = model_calls.clone();
        move |axum::Json(body): axum::Json<Value>| {
            let model_calls = model_calls.clone();
            async move {
                model_calls.fetch_add(1, Ordering::SeqCst);
                let input = body["input"].as_str().unwrap();
                let mut response = json!({"data":[{"embedding":[1.0,0.5,0.25]}],"unused_provider_body":"PRIVATE MODEL RESPONSE"});
                let usage = match input {
                    "PRIVATE QUERY known" => Some(json!(7)),
                    "explicit zero" => Some(json!(0)),
                    "malformed usage" => Some(json!("0")),
                    "out of range usage" => Some(json!(u64::MAX)),
                    "invalid vector" => {
                        response["data"][0]["embedding"] = json!([0, 0, 0]);
                        Some(json!(4))
                    }
                    _ => None,
                };
                response["usage"] = json!({"total_tokens":99,"completion_tokens":99});
                if let Some(usage) = usage {
                    response["usage"]["prompt_tokens"] = usage;
                }
                axum::Json(response)
            }
        }
    };
    let app = axum::Router::new().route("/embeddings", axum::routing::post(handler));
    let model_host = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let models = Models::configured(
        model_base.clone(),
        "private-fixture-model-key".into(),
        Some("private-fixture-model-label".into()),
        None,
        3,
    )
    .unwrap();
    let fingerprint = origence::storage::hash(models.profile.as_ref().unwrap());
    let dir = tempfile::tempdir().unwrap();
    let service = open_service(dir.path(), models).await.unwrap();
    let scope = Scope {
        tenant_id: Uuid::new_v4(),
        workspace_id: Uuid::new_v4(),
    };
    let store = service.engine.relational();
    store
        .create_workspace(scope.tenant_id, scope.workspace_id, "query embedding usage")
        .await
        .unwrap();
    let owner = store.seed_workspace_key(scope).await.unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let app = origence::api::router(service);
    let host = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let client = HostClient::new(&base, owner.token).unwrap();
    let context = |query: &str, mode: &str| {
        let client = &client;
        let request = json!({"query":query,"mode":mode});
        async move {
            client
                .call(Method::POST, "/v1/context", Some(&request), None)
                .await
        }
    };
    let observation = |value: &Value| value["retrieval"]["context_query_embedding"].clone();
    let expected = |tokens: Value| {
        json!({
            "model_config_sha256":fingerprint,
            "provider_reported_prompt_tokens":tokens,
        })
    };

    let first = context("PRIVATE QUERY known", "hybrid").await.unwrap();
    assert_eq!(
        model_calls.load(Ordering::SeqCst),
        1,
        "one query embedding for all routes"
    );
    assert_eq!(observation(&first), expected(json!(7)));
    for (query, tokens) in [
        ("explicit zero", json!(0)),
        ("missing prompt usage", Value::Null),
        ("malformed usage", Value::Null),
        ("out of range usage", Value::Null),
    ] {
        let result = context(query, "vector").await.unwrap();
        assert_eq!(observation(&result), expected(tokens));
    }
    let calls_before_keyword = model_calls.load(Ordering::SeqCst);
    let keyword = context("keyword only", "keyword").await.unwrap();
    assert!(
        keyword["retrieval"]
            .get("context_query_embedding")
            .is_none()
    );
    assert_eq!(model_calls.load(Ordering::SeqCst), calls_before_keyword);
    assert!(matches!(
        context("invalid vector", "vector").await,
        Err(origence::error::AppError::Unavailable(_))
    ));
    let visible = first.to_string();
    for private in [
        "PRIVATE QUERY",
        "PRIVATE MODEL RESPONSE",
        &model_base,
        "private-fixture-model-key",
        "private-fixture-model-label",
    ] {
        assert!(!visible.contains(private));
    }
    model_host.abort();
    host.abort();
}

#[tokio::test]
async fn configuration_checks_reject_wrong_embedding_space_and_persist_analysis_binding() {
    use origence::storage::anyseek::AnySeekFullTextStore;
    let vector = crate::support::AnySeekFixture::start(Some(2));
    vector.bind_profile(Some("model-a".into()));
    let backend =
        AnySeekFullTextStore::new(vector.config().with_embedding("model-a".into(), 2).unwrap())
            .unwrap();
    backend.check().await.unwrap();
    use origence::storage::{FullTextEntry, SourceVersion, VectorEntry, VectorQuery};
    let scope = Scope {
        tenant_id: Uuid::new_v4(),
        workspace_id: Uuid::new_v4(),
    };
    let id = Uuid::new_v4();
    let source = SourceVersion {
        source_id: Uuid::new_v4(),
        version: 1,
    };
    backend
        .upsert_combined(
            scope,
            vec![FullTextEntry {
                id,
                source,
                generation: 1,
                search_terms: "alpha".into(),
                payload: origence::storage::ChunkPayload {
                    content: "alpha".into(),
                    locator: json!({}),
                    summary: None,
                },
            }],
            vec![VectorEntry {
                id,
                source,
                generation: 1,
                embedding: vec![1., 0.],
                profile: "model-a".into(),
                dimension: 2,
            }],
            origence::storage::anyseek::operation_epoch().unwrap(),
        )
        .await
        .unwrap();
    let query = VectorQuery {
        scope,
        artifact_ids: Some(vec![id]),
        profile: "model-a".into(),
        dimension: 2,
        generation: 1,
        embedding: vec![1., 0.],
        limit: 1,
    };
    let expected = [(id, source)].into_iter().collect();
    assert_eq!(
        backend
            .search_vector(query.clone(), &expected)
            .await
            .unwrap()
            .len(),
        1
    );
    vector.info_override("embedding_space_id", json!("model-b"));
    assert!(
        backend.search_vector(query, &expected).await.is_err(),
        "query must detect space drift without a health probe"
    );
    assert!(backend.check().await.is_err());
    let dir = tempfile::tempdir().unwrap();
    let remote = fixture(dir.path(), None);
    let service = open_service(dir.path(), Models::disabled()).await.unwrap();
    service
        .engine
        .relational()
        .create_workspace(scope.tenant_id, scope.workspace_id, "analysis binding")
        .await
        .unwrap();
    let key = service
        .engine
        .relational()
        .seed_workspace_key(scope)
        .await
        .unwrap();
    let auth = service.auth(&key.token).await.unwrap();
    service
        .memory(
            &auth,
            "pin-analysis",
            serde_json::from_value(
                json!({"fact_key":"analysis.policy", "content":"Pin analysis before publication"}),
            )
            .unwrap(),
        )
        .await
        .unwrap();
    while worker::process_next(&service).await.unwrap() {}
    service.engine.shutdown().await.unwrap();
    drop(service);
    let binding = std::fs::read(dir.path().join("full-text-backend.json")).unwrap();
    let mut info: Value = reqwest::Client::new()
        .get(format!(
            "{}/api/v1/index/ws_{}",
            remote.base,
            scope.workspace_id.simple()
        ))
        .header("apikey", "test-owned-key")
        .header("X-AnySeek-Tenant", scope.tenant_id.to_string())
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let original_analysis = info["analysis"].clone();
    info["analysis"]["fingerprint"] =
        json!(origence::storage::hash("different native configuration"));
    remote.info_override("analysis", info["analysis"].clone());
    assert!(open_service(dir.path(), Models::disabled()).await.is_err());
    assert_eq!(
        binding,
        std::fs::read(dir.path().join("full-text-backend.json")).unwrap()
    );
    remote.info_override("analysis", original_analysis);
    let reopened = open_service(dir.path(), Models::disabled()).await.unwrap();
    reopened.engine.shutdown().await.unwrap();
    drop(reopened);
    let created = remote.creations();
    remote.remove_collection(scope);
    assert!(open_service(dir.path(), Models::disabled()).await.is_err());
    assert_eq!(
        remote.creations(),
        created,
        "restart must not recreate a missing published collection"
    );
}
