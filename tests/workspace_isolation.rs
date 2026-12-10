//! Public library upload/job/search regression for isolated workspaces.
#![cfg(feature = "host")]
use origence::service::Service;
use origence::{
    error::AppError,
    models::Models,
    storage::Scope,
    types::{KnowledgeInput, SearchInput},
    worker,
};
use serde_json::Value;
use uuid::Uuid;

fn id(value: &Value, field: &str) -> Uuid {
    serde_json::from_value(value[field].clone()).unwrap()
}
fn query() -> SearchInput {
    SearchInput {
        applicability_labels: Default::default(),
        knowledge_base_id: None,
        query: "Atlas".into(),
        limit: 100,
        mode: "keyword".into(),
        allow_partial: false,
        memory_identity: None,
        components: Default::default(),
    }
}

async fn workspace_pair(
    service: &Service,
) -> (
    (Scope, origence::types::AuthContext),
    (Scope, origence::types::AuthContext),
) {
    let tenant_id = Uuid::new_v4();
    let create = |name| async move {
        let scope = Scope {
            tenant_id,
            workspace_id: Uuid::new_v4(),
        };
        let key = service
            .engine
            .relational()
            .create_key_workspace(scope, name)
            .await
            .unwrap();
        (scope, service.auth(&key.token).await.unwrap())
    };
    (create("Alice").await, create("Bob").await)
}

#[cfg(feature = "embedded-anyseek")]
#[tokio::test]
async fn knowledge_bases_scope_upload_catalog_and_recall_before_ranking() {
    use axum::{Json, Router, routing::post};
    use origence::client::HostClient;
    use reqwest::Method;
    use serde_json::json;

    let model_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let models = Models::configured(
        format!("http://{}", model_listener.local_addr().unwrap()),
        "fixture".into(),
        Some("fixture".into()),
        None,
        2,
    )
    .unwrap();
    let model = tokio::spawn(async {
        let app = Router::new().route(
            "/embeddings",
            post(|Json(input): Json<Value>| async move {
                let text = input["input"].to_string();
                let embedding = if text.contains("预定时间") {
                    [0.5, 1.0]
                } else {
                    [1.0, 0.0]
                };
                Json(json!({"data":[{"embedding":embedding}]}))
            }),
        );
        axum::serve(model_listener, app).await.unwrap();
    });
    let dir = tempfile::tempdir().unwrap();
    let service = Service::open_embedded(dir.path(), models).await.unwrap();
    let ((first_scope, first), (_, foreign)) = workspace_pair(&service).await;
    let target = service
        .create_knowledge_base(&first, "base-one", "运维手册")
        .await
        .unwrap();
    assert_eq!(
        service
            .create_knowledge_base(&first, "base-one", "运维手册")
            .await
            .unwrap(),
        target,
    );
    assert!(matches!(
        service
            .create_knowledge_base(&first, "duplicate-name", "运维手册")
            .await,
        Err(AppError::Conflict(_))
    ));
    let target_id = id(&target, "knowledge_base_id");
    let other = service
        .create_knowledge_base(&first, "base-two", "发布说明")
        .await
        .unwrap();
    let other_id = id(&other, "knowledge_base_id");
    let foreign_id = id(
        &service
            .create_knowledge_base(&foreign, "same-name", "运维手册")
            .await
            .unwrap(),
        "knowledge_base_id",
    );
    let store = service.engine.relational();
    let admin = store.rotate_deployment_admin().await.unwrap();
    let member = service
        .issue_deployment_workspace_key(&admin, first_scope.workspace_id)
        .await
        .unwrap();
    let member_key = member["token"].as_str().unwrap();
    let member_auth = service.auth(member_key).await.unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let client = HostClient::new(
        &format!("http://{}", listener.local_addr().unwrap()),
        member_key.into(),
    )
    .unwrap();
    let app = origence::api::router(service.clone());
    let server = tokio::spawn(async { axum::serve(listener, app).await.unwrap() });

    let page = client
        .call(Method::GET, "/v1/knowledge-bases?limit=1", None, None)
        .await
        .unwrap();
    let next = page["next_after"].as_str().unwrap();
    let rest = client
        .call(
            Method::GET,
            &format!("/v1/knowledge-bases?limit=1&after={next}"),
            None,
            None,
        )
        .await
        .unwrap();
    assert_eq!(rest["next_after"], Value::Null);
    let mut listed = [
        id(&page["items"][0], "knowledge_base_id"),
        id(&rest["items"][0], "knowledge_base_id"),
    ];
    let mut expected = [target_id, other_id];
    listed.sort();
    expected.sort();
    assert_eq!(listed, expected);

    let file = service
        .upload(
            &member_auth,
            "file",
            "runbook.md",
            "markdown",
            "Atlas 预定时间为周三。".as_bytes(),
        )
        .await
        .unwrap();
    let body = json!({"title":"Atlas 指南","format":"markdown","file_id":file["file_id"],"knowledge_base_id":target_id});
    let receipt = client
        .call(Method::POST, "/v1/knowledge", Some(&body), Some("upload"))
        .await
        .unwrap();
    let asset_id = id(&receipt, "asset_id");
    assert_eq!(receipt["knowledge_base_id"], json!(target_id));
    let mut invalid = body.clone();
    invalid["knowledge_base_id"] = json!(foreign_id);
    assert!(matches!(
        client
            .call(
                Method::POST,
                "/v1/knowledge",
                Some(&invalid),
                Some("foreign")
            )
            .await,
        Err(AppError::NotFound)
    ));
    for (key, base, content) in [
        (
            "other",
            Some(other_id),
            "Atlas Atlas Atlas 另一份发布说明。",
        ),
        ("unfiled", None, "Atlas 未分库。"),
    ] {
        client.call(Method::POST, "/v1/knowledge", Some(&json!({
            "title":"Atlas 指南", "format":"text", "content":content, "knowledge_base_id":base,
        })), Some(key)).await.unwrap();
    }
    let search = |base| json!({"query":"Atlas","limit":1,"mode":"vector","knowledge_base_id":base});
    let pending = client
        .call(
            Method::POST,
            "/v1/search",
            Some(&json!({
                "query":"Atlas","knowledge_base_id":target_id
            })),
            None,
        )
        .await
        .unwrap();
    assert_eq!(pending["hits"], json!([]));
    while worker::process_next(&service).await.unwrap() {}
    assert_eq!(
        service
            .job(&member_auth, id(&receipt, "job_id"))
            .await
            .unwrap()["state"],
        "completed"
    );
    let all = service.search(&member_auth, query()).await.unwrap();
    assert_eq!(all["hits"].as_array().unwrap().len(), 3);
    let global_vector = client
        .call(Method::POST, "/v1/search", Some(&search(None)), None)
        .await
        .unwrap();
    assert_ne!(global_vector["hits"][0]["asset_id"], json!(asset_id));
    for mode in ["keyword", "vector", "hybrid"] {
        let mut input = search(Some(target_id));
        input["mode"] = json!(mode);
        let scoped = client
            .call(Method::POST, "/v1/search", Some(&input), None)
            .await
            .unwrap();
        assert_eq!(scoped["hits"].as_array().unwrap().len(), 1);
        assert_eq!(scoped["hits"][0]["asset_id"], json!(asset_id));
        assert_eq!(scoped["active_components"]["graph"], false);
        let bundle = client
            .call(
                Method::POST,
                "/v1/context",
                Some(&json!({
                    "query":"Atlas", "mode":mode, "knowledge_base_id":target_id,
                    "routes":[{"route":"knowledge","limit":1,"max_bytes":3000}],"budget":4000,
                })),
                None,
            )
            .await
            .unwrap();
        assert_eq!(bundle["items"].as_array().unwrap().len(), 1);
        assert_eq!(
            bundle["items"][0]["provenance"]["asset_id"],
            json!(asset_id)
        );
    }
    let resolved = client
        .call(
            Method::POST,
            "/v1/resolve",
            Some(&json!({
                "query":"Atlas","knowledge_base_id":target_id
            })),
            None,
        )
        .await
        .unwrap();
    assert_eq!(resolved["sources"].as_array().unwrap().len(), 1);
    assert!(
        resolved["rendered_context"]
            .as_str()
            .unwrap()
            .contains("预定时间")
    );
    let catalog = client
        .call(
            Method::GET,
            &format!("/v1/assets?kind=knowledge&knowledge_base_id={target_id}"),
            None,
            None,
        )
        .await
        .unwrap();
    assert_eq!(catalog["items"].as_array().unwrap().len(), 1);
    assert_eq!(catalog["items"][0]["knowledge_base_id"], json!(target_id));
    assert!(matches!(
        client
            .call(
                Method::POST,
                "/v1/search",
                Some(&search(Some(foreign_id))),
                None
            )
            .await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        service
            .search(
                &foreign,
                SearchInput {
                    applicability_labels: Default::default(),
                    knowledge_base_id: Some(target_id),
                    ..query()
                }
            )
            .await,
        Err(AppError::NotFound)
    ));

    let update = json!({
        "title":"Atlas 指南", "format":"text", "content":"Atlas 预定时间延至周五。",
        "asset_id":asset_id, "expected_version":1,
    });
    let mut move_asset = update.clone();
    move_asset["knowledge_base_id"] = json!(other_id);
    assert!(matches!(
        client
            .call(
                Method::POST,
                "/v1/knowledge",
                Some(&move_asset),
                Some("wrong-base")
            )
            .await,
        Err(AppError::Conflict(_))
    ));
    let latest = client
        .call(Method::POST, "/v1/knowledge", Some(&update), Some("update"))
        .await
        .unwrap();
    assert_eq!(latest["knowledge_base_id"], json!(target_id));
    while worker::process_next(&service).await.unwrap() {}
    let version = service.get(&member_auth, asset_id, None).await.unwrap();
    assert_eq!(version["version"], 2);
    assert_eq!(version["knowledge_base_id"], json!(target_id));
    let asset_path = format!("/v1/assets/{asset_id}");
    client
        .call(Method::DELETE, &asset_path, None, Some("withdraw"))
        .await
        .unwrap();
    let gone = client
        .call(
            Method::POST,
            "/v1/search",
            Some(&search(Some(target_id))),
            None,
        )
        .await
        .unwrap();
    assert_eq!(gone["hits"], json!([]));
    server.abort();
    model.abort();
}

#[tokio::test]
async fn upload_worker_and_search_stay_scoped_across_workspace_key_rotation() {
    let dir = tempfile::tempdir().unwrap();
    let service = crate::support::open_service(dir.path(), Models::disabled())
        .await
        .unwrap();
    let ((alice_scope, alice), (_, bob)) = workspace_pair(&service).await;
    let mut alice_assets = Vec::new();
    for (auth, content, session) in [
        (&alice, "Atlas 审批需要两人。", "session-1"),
        (&alice, "Atlas release happened on Monday.", "session-2"),
        (&bob, "Atlas 审批不需要两人。", "session-1"),
    ] {
        let file = service
            .upload(auth, session, "session.txt", "text", content.as_bytes())
            .await
            .unwrap();
        let file_id = id(&file, "file_id");
        assert_eq!(
            service.file(auth, file_id).await.unwrap(),
            content.as_bytes()
        );
        let other = if auth.workspace_id == alice.workspace_id {
            &bob
        } else {
            &alice
        };
        assert!(matches!(
            service.file(other, file_id).await,
            Err(AppError::NotFound)
        ));
        let input = KnowledgeInput {
            knowledge_base_id: None,
            title: session.into(),
            content: None,
            file_id: Some(file_id),
            format: "text".into(),
            asset_id: None,
            expected_version: None,
        };
        let accepted = service
            .knowledge(auth, session, input.clone())
            .await
            .unwrap();
        assert_eq!(
            service.knowledge(auth, session, input).await.unwrap(),
            accepted
        );
        assert!(worker::process_next(&service).await.unwrap());
        assert_eq!(
            service.job(auth, id(&accepted, "job_id")).await.unwrap()["state"],
            "completed"
        );
        assert!(matches!(
            service.job(other, id(&accepted, "job_id")).await,
            Err(AppError::NotFound)
        ));
        let asset = id(&accepted, "asset_id");
        assert!(matches!(
            service.get(other, asset, None).await,
            Err(AppError::NotFound)
        ));
        if auth.workspace_id == alice.workspace_id {
            alice_assets.push(asset);
        }
    }
    let hits = service.search(&alice, query()).await.unwrap();
    assert_eq!(hits["hits"].as_array().unwrap().len(), 2);
    for hit in hits["hits"].as_array().unwrap() {
        assert!(alice_assets.contains(&id(hit, "asset_id")));
    }
    let hits = service.search(&bob, query()).await.unwrap();
    assert_eq!(hits["hits"].as_array().unwrap().len(), 1);
    assert!(
        hits["hits"][0]["content"]
            .as_str()
            .unwrap()
            .contains("不需要")
    );
    let pending = service
        .knowledge(
            &alice,
            "pending",
            KnowledgeInput {
                knowledge_base_id: None,
                title: "pending".into(),
                content: Some("Atlas pending".into()),
                file_id: None,
                format: "text".into(),
                asset_id: None,
                expected_version: None,
            },
        )
        .await
        .unwrap();
    let replacement = service
        .engine
        .relational()
        .rotate_workspace_key(alice_scope, alice.id)
        .await
        .unwrap();
    let rotated = service.auth(&replacement.token).await.unwrap();
    assert_eq!(
        service.search(&rotated, query()).await.unwrap()["hits"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert!(matches!(
        service.search(&alice, query()).await,
        Err(AppError::Forbidden)
    ));
    assert!(worker::process_next(&service).await.unwrap());
    let job = service.job(&rotated, id(&pending, "job_id")).await.unwrap();
    assert_eq!(job["state"], "completed");
    assert_eq!(
        service.search(&bob, query()).await.unwrap()["hits"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    service.engine.shutdown().await.unwrap();
}

// Fixed model outputs exercise each storage branch, not semantic quality.
#[tokio::test]
async fn workspaces_isolate_summary_graph_and_repeated_queries() {
    use axum::{Json, Router, routing::post};
    use origence::types::{ResolveInput, RetrievalComponents};
    use serde_json::json;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        axum::serve(listener, Router::new()
            .route("/embeddings", post(|| async { Json(json!({"data":[{"embedding":[1.0,0.5]}]})) }))
            .route("/chat/completions", post(|Json(input): Json<Value>| async move {
                let source = input["messages"][1]["content"].as_str().unwrap();
                let owner = if source.contains("ALICE_ONLY") { "ALICE_ONLY" } else { "BOB_ONLY" };
                let content = if input["messages"][0]["content"].as_str().unwrap().contains("Summarize") {
                    format!("summaryneedle {owner}")
                } else {
                    json!({"entities":[{"name":"Atlas","entity_type":"service","description":owner},{"name":owner,"entity_type":"team","description":owner}],"relations":[{"source":"Atlas","predicate":"owned_by","target":owner}]}).to_string()
                };
                Json(json!({"choices":[{"message":{"content":content}}]}))
            })))
            .await.unwrap();
    });
    let dir = tempfile::tempdir().unwrap();
    let models = Models::configured(
        base,
        "fixture".into(),
        Some("fixture".into()),
        Some("fixture".into()),
        2,
    )
    .unwrap();
    let service = crate::support::open_service(dir.path(), models)
        .await
        .unwrap();
    let ((alice_scope, alice), (bob_scope, bob)) = workspace_pair(&service).await;
    let mut assets = Vec::new();
    for (auth, content) in [
        (&alice, "Atlas ALICE_ONLY requires approval."),
        (&bob, "Atlas BOB_ONLY forbids approval."),
    ] {
        let input = KnowledgeInput {
            knowledge_base_id: None,
            title: "same title".into(),
            content: Some(content.into()),
            file_id: None,
            format: "text".into(),
            asset_id: None,
            expected_version: None,
        };
        let accepted = service
            .knowledge(auth, "same-idempotency-key", input.clone())
            .await
            .unwrap();
        assert_eq!(
            service
                .knowledge(auth, "same-idempotency-key", input)
                .await
                .unwrap(),
            accepted
        );
        assert!(worker::process_next(&service).await.unwrap());
        assert_eq!(
            service.job(auth, id(&accepted, "job_id")).await.unwrap()["state"],
            "completed"
        );
        assets.push(id(&accepted, "asset_id"));
    }
    assert_ne!(assets[0], assets[1]);
    // Alternate users repeatedly so cached/reused state cannot hide scope leakage.
    for _ in 0..2 {
        for (index, auth, own, foreign) in [
            (0, &alice, "ALICE_ONLY", "BOB_ONLY"),
            (1, &bob, "BOB_ONLY", "ALICE_ONLY"),
        ] {
            for mode in ["keyword", "vector", "hybrid"] {
                for summaries in [false, true] {
                    for graph in [false, true] {
                        let components = RetrievalComponents { summaries, graph };
                        let result = service
                            .search(
                                auth,
                                SearchInput {
                                    applicability_labels: Default::default(),
                                    query: "Atlas".into(),
                                    mode: mode.into(),
                                    components: components.clone(),
                                    ..query()
                                },
                            )
                            .await
                            .unwrap();
                        assert_eq!(result["hits"].as_array().unwrap().len(), 1);
                        assert_eq!(id(&result["hits"][0], "asset_id"), assets[index]);
                        assert!(
                            !result
                                .to_string()
                                .to_lowercase()
                                .contains(&foreign.to_lowercase())
                        );
                        assert_eq!(
                            result["graph"]["entities"].as_array().unwrap().len(),
                            if mode == "hybrid" && graph { 2 } else { 0 }
                        );
                        if mode == "hybrid" && graph {
                            assert_eq!(result["graph"]["relations"].as_array().unwrap().len(), 1);
                            assert!(
                                result["graph"]
                                    .to_string()
                                    .to_lowercase()
                                    .contains(&own.to_lowercase())
                            );
                        }
                        let context = service
                            .resolve(
                                auth,
                                ResolveInput {
                                    one_hop_graph: false,
                                    applicability_labels: Default::default(),
                                    knowledge_base_id: None,
                                    query: "Atlas".into(),
                                    mode: mode.into(),
                                    components,
                                    budget_tokens: 16000,
                                    allow_partial: false,
                                    memory_identity: None,
                                },
                            )
                            .await
                            .unwrap();
                        assert!(context["rendered_context"].as_str().unwrap().contains(own));
                        assert!(
                            !context
                                .to_string()
                                .to_lowercase()
                                .contains(&foreign.to_lowercase())
                        );
                    }
                }
            }
            // A summary-only token proves the summary branch contributes a score.
            let mut scores = Vec::new();
            for summaries in [false, true] {
                let result = service
                    .search(
                        auth,
                        SearchInput {
                            applicability_labels: Default::default(),
                            query: "summaryneedle".into(),
                            mode: "hybrid".into(),
                            components: RetrievalComponents {
                                summaries,
                                graph: false,
                            },
                            ..query()
                        },
                    )
                    .await
                    .unwrap();
                assert_eq!(id(&result["hits"][0], "asset_id"), assets[index]);
                scores.push(result["hits"][0]["score"].as_f64().unwrap());
                assert!(
                    !result
                        .to_string()
                        .to_lowercase()
                        .contains(&foreign.to_lowercase())
                );
            }
            assert!(scores[1] > scores[0]);
        }
    }
    for (scope, key_id) in [(alice_scope, alice.id), (bob_scope, bob.id)] {
        service
            .engine
            .relational()
            .rotate_workspace_key(scope, key_id)
            .await
            .unwrap();
    }
    for auth in [&alice, &bob] {
        for mode in ["keyword", "vector", "hybrid"] {
            assert!(matches!(
                service
                    .search(
                        auth,
                        SearchInput {
                            applicability_labels: Default::default(),
                            mode: mode.into(),
                            ..query()
                        }
                    )
                    .await,
                Err(AppError::Forbidden)
            ));
        }
    }
    service.engine.shutdown().await.unwrap();
    server.abort();
}
