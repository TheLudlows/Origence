use super::*;
use origence::memory_promotion::{PromotionAction, PromotionActionInput};

#[cfg(feature = "embedded-anyseek")]
#[tokio::test]
async fn reviewed_promotion_publishes_an_independent_knowledge_version() {
    check_publication(
        async |dir, models| Service::open_embedded(dir, models).await,
        None,
    )
    .await;
}

#[cfg(not(feature = "embedded-anyseek"))]
#[tokio::test]
#[ignore = "requires an isolated real AnySeek server; run tools/anyseek_smoke.py"]
async fn real_anyseek_reviewed_promotion_rechecks_after_staging() {
    let (base, traffic, proxy) = crate::publication_proxy(false).await;
    let config = origence::storage::anyseek::AnySeekConfig::new(
        &base,
        &std::env::var("OC_ANYSEEK_API_KEY").unwrap(),
    )
    .unwrap();
    check_publication(
        async move |dir, models| Service::open_with_anyseek(dir, models, config).await,
        Some(Box::new(move |staged, resume| {
            traffic.lock().unwrap().hold_publication = Some((staged, resume));
        })),
    )
    .await;
    proxy.abort();
}

type HoldPublication = Box<dyn FnOnce(Arc<Notify>, Arc<Notify>)>;

struct Room {
    service: Service,
    owner: HostClient,
    owner_auth: origence::types::AuthContext,
    peer: HostClient,
    foreign: HostClient,
    admin: HostClient,
    workspace: Uuid,
    library: Value,
    other_library: Value,
}

struct Draft {
    id: Uuid,
    path: String,
    action: String,
    review: String,
}

impl Room {
    async fn memory(&self, identity: &str, content: &str, expected: i32) -> Value {
        let row = self.owner.call(
            Method::POST,
            "/v1/memories/identified",
            Some(&json!({
                "identity":{"subject":{"kind":"service","stable_id":identity},"predicate":"release.policy","context":{}},
                "content":content, "expected_version":expected,
            })),
            Some(&format!("{identity}-{expected}")),
        ).await.unwrap();
        assert!(worker::process_next(&self.service).await.unwrap());
        assert_eq!(self.job(&row).await["outcome"], "published");
        row
    }

    async fn job(&self, receipt: &Value) -> Value {
        get(&self.owner, &format!("/v1/jobs/{}", id(receipt, "job_id"))).await
    }

    async fn draft(&self, source: &Value, name: &str) -> Draft {
        let memory = get(&self.owner, &asset_path(source)).await;
        let result = self.owner.call(
            Method::POST,
            "/v1/memory-promotions",
            Some(&json!({"knowledge_base_id":self.library,"disclosure_confirmed":true,"sources":[{
                "asset_id":memory["asset_id"],"version":memory["version"],"content_sha256":memory["content_hash"]
            }]})),
            Some(name),
        ).await.unwrap();
        assert!(worker::process_next(&self.service).await.unwrap());
        assert_eq!(self.job(&result).await["outcome"], "draft_ready");
        let draft = id(&result, "draft_id");
        Draft {
            id: Uuid::parse_str(draft).unwrap(),
            path: format!("/v1/memory-promotions/{draft}"),
            action: format!("/v1/memory-promotions/{draft}/review"),
            review: format!(
                "/admin/deployment/workspaces/{}/memory-promotions/{draft}/review",
                self.workspace
            ),
        }
    }

    async fn decide(&self, draft: &Draft, revision: u32, approve: bool) -> Value {
        post(
            &self.admin,
            &draft.review,
            json!({"expected_revision":revision,"approve":approve}),
            "decision",
        )
        .await
        .unwrap()
    }

    async fn approve(&self, draft: &Draft, revision: u32) {
        action(
            &self.owner,
            draft,
            revision,
            "submit",
            &format!("submit-{revision}"),
        )
        .await
        .unwrap();
        assert_eq!(
            self.decide(draft, revision, true).await["state"],
            "approved"
        );
    }

    async fn search(&self, client: &HostClient, marker: &str, library: &Value) -> Value {
        post(
            client,
            "/v1/search",
            json!({"query":marker,"knowledge_base_id":library}),
            "query",
        )
        .await
        .unwrap()["hits"]
            .clone()
    }

    async fn withdraw(&self, path: &str) {
        self.owner
            .call(Method::DELETE, path, None, Some("retract"))
            .await
            .unwrap();
    }
}

async fn post(
    client: &HostClient,
    path: &str,
    body: Value,
    key: &str,
) -> origence::error::Result<Value> {
    client
        .call(Method::POST, path, Some(&body), Some(key))
        .await
}

async fn get(client: &HostClient, path: &str) -> Value {
    client.call(Method::GET, path, None, None).await.unwrap()
}

async fn missing(client: &HostClient, path: &str) {
    assert!(matches!(
        client.call(Method::GET, path, None, None).await,
        Err(AppError::NotFound)
    ));
}

async fn check_recall_citation(room: &Room, query: &Value, document: &Value) {
    let hits = room
        .search(&room.peer, id(query, "query"), &room.library)
        .await;
    assert_eq!(hits.as_array().unwrap().len(), 1);
    let hit = &hits[0];
    assert_eq!(hit["asset_id"], document["asset_id"]);
    assert_eq!(hit["version"], document["version"]);
    assert_eq!(hit["source_event_id"], document["source_event_id"]);

    let bundle = post(&room.peer, "/v1/context", query.clone(), "context")
        .await
        .unwrap();
    let items = bundle["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    let evidence = &items[0];
    assert_eq!(evidence["route"], "knowledge");
    let provenance = &evidence["provenance"];
    assert_eq!(provenance["asset_id"], hit["asset_id"]);
    assert_eq!(provenance["asset_version"], hit["version"]);
    assert_eq!(provenance["chunk_id"], hit["chunk_id"]);
    assert_eq!(provenance["source_event_id"], hit["source_event_id"]);
    assert_eq!(provenance["locator"], hit["locator"]);
}

async fn action(
    client: &HostClient,
    draft: &Draft,
    revision: u32,
    action: &str,
    key: &str,
) -> origence::error::Result<Value> {
    post(
        client,
        &draft.action,
        json!({"expected_revision":revision,"action":action}),
        key,
    )
    .await
}

fn id<'a>(receipt: &'a Value, field: &str) -> &'a str {
    receipt[field].as_str().unwrap()
}

fn asset_path(receipt: &Value) -> String {
    format!("/v1/assets/{}", id(receipt, "asset_id"))
}

async fn check_publication(
    open: impl AsyncFnOnce(&Path, Models) -> origence::error::Result<Service>,
    hold_publication: Option<HoldPublication>,
) {
    let model_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let models = Models::configured(
        format!("http://{}", model_listener.local_addr().unwrap()),
        String::new(),
        None,
        Some("synthetic".into()),
        0,
    )
    .unwrap();
    let stub = tokio::spawn(async {
        let app = Router::new().route("/chat/completions", post_model());
        axum::serve(model_listener, app).await.unwrap();
    });
    let dir = tempfile::tempdir().unwrap();
    let service = open(dir.path(), models).await.unwrap();
    let scope = Scope {
        tenant_id: Uuid::new_v4(),
        workspace_id: Uuid::new_v4(),
    };
    let store = service.engine.relational();
    let owner = store
        .create_key_workspace(scope, "Reviewer fixture")
        .await
        .unwrap();
    let foreign = store
        .create_key_workspace(
            Scope {
                workspace_id: Uuid::new_v4(),
                ..scope
            },
            "Foreign fixture",
        )
        .await
        .unwrap();
    let admin = store.rotate_deployment_admin().await.unwrap();
    let peer = service
        .issue_deployment_workspace_key(&admin, scope.workspace_id)
        .await
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let app = origence::api::router(service.clone());
    let app = tokio::spawn(async { axum::serve(listener, app).await.unwrap() });
    let owner_auth = service.auth(&owner.token).await.unwrap();
    let owner = HostClient::new(&base, owner.token).unwrap();
    let library = post(
        &owner,
        "/v1/knowledge-bases",
        json!({"name":"Operations"}),
        "library",
    )
    .await
    .unwrap();
    let other_library = post(
        &owner,
        "/v1/knowledge-bases",
        json!({"name":"Other"}),
        "library-other",
    )
    .await
    .unwrap();
    let room = Room {
        service,
        owner,
        owner_auth,
        peer: HostClient::new(&base, id(&peer, "token").into()).unwrap(),
        foreign: HostClient::new(&base, foreign.token).unwrap(),
        admin: HostClient::new(&base, admin).unwrap(),
        workspace: scope.workspace_id,
        library: library["knowledge_base_id"].clone(),
        other_library: other_library["knowledge_base_id"].clone(),
    };
    room.admin
        .call(
            Method::PUT,
            &format!(
                "/admin/deployment/workspaces/{}/knowledge-bases/{}/review-policy",
                room.workspace,
                room.library.as_str().unwrap()
            ),
            Some(&json!({"required":true,"expected_version":1})),
            Some("require-review"),
        )
        .await
        .unwrap();
    let source = room.memory("release", "c2releasefixture", 0).await;
    let marker = "c2releasefixture";

    let rejected = room.draft(&source, "rejected").await;
    action(&room.owner, &rejected, 1, "submit", "submit")
        .await
        .unwrap();
    assert!(matches!(
        post(
            &room.peer,
            &rejected.review,
            json!({"expected_revision":1,"approve":true}),
            "unauthorized"
        )
        .await,
        Err(AppError::Unauthorized | AppError::Forbidden)
    ));
    assert_eq!(room.decide(&rejected, 1, false).await["state"], "rejected");
    assert!(matches!(
        action(&room.owner, &rejected, 1, "publish", "publish").await,
        Err(AppError::Conflict(_))
    ));

    let cancelled = room.draft(&source, "cancelled").await;
    room.approve(&cancelled, 1).await;
    action(&room.owner, &cancelled, 1, "cancel", "cancel")
        .await
        .unwrap();
    assert!(matches!(
        action(&room.owner, &cancelled, 1, "publish", "publish").await,
        Err(AppError::Conflict(_))
    ));

    let queued = room.draft(&source, "queued").await;
    room.approve(&queued, 1).await;
    let cancelled_job = action(&room.owner, &queued, 1, "publish", "publish")
        .await
        .unwrap();
    let queued_job = format!("/v1/jobs/{}", id(&cancelled_job, "job_id"));
    missing(&room.peer, &queued_job).await;
    post(
        &room.owner,
        &format!("{queued_job}/cancel"),
        json!({}),
        "cancel",
    )
    .await
    .unwrap();
    assert!(matches!(
        post(
            &room.owner,
            &format!("{queued_job}/retry"),
            json!({}),
            "retry"
        )
        .await,
        Err(AppError::Conflict(_))
    ));
    missing(&room.owner, &asset_path(&cancelled_job)).await;
    assert!(matches!(
        post(
            &room.owner,
            "/v1/knowledge",
            json!({"asset_id":cancelled_job["asset_id"],"title":"Other content","content":marker}),
            "replace-unpublished"
        )
        .await,
        Err(AppError::Conflict(_))
    ));
    assert_eq!(
        room.search(&room.peer, marker, &room.library).await,
        json!([])
    );
    let query =
        json!({"query":marker,"knowledge_base_id":room.library,"routes":[{"route":"knowledge"}]});
    assert_eq!(
        post(&room.peer, "/v1/context", query.clone(), "context")
            .await
            .unwrap()["items"],
        json!([])
    );
    assert_eq!(
        get(&room.peer, "/v1/assets?kind=knowledge").await["items"],
        json!([])
    );

    let draft = room.draft(&source, "publish").await;
    room.approve(&draft, 1).await;
    room.owner.call(Method::PUT, &draft.path, Some(&json!({"expected_revision":1,"title":"Approved release","markdown":format!("# Release\n\n{marker}")})), Some("edit")).await.unwrap();
    for revision in [1, 2] {
        assert!(matches!(
            action(
                &room.owner,
                &draft,
                revision,
                "publish",
                &format!("stale-{revision}")
            )
            .await,
            Err(AppError::Conflict(_))
        ));
    }
    room.approve(&draft, 2).await;
    missing(&room.peer, &draft.path).await;
    let (a, b) = tokio::join!(
        action(&room.owner, &draft, 2, "publish", "publish"),
        room.service.memory_promotion_action(
            &room.owner_auth,
            "publish-replay",
            draft.id,
            PromotionActionInput {
                expected_revision: 2,
                action: PromotionAction::Publish
            },
        ),
    );
    let published = a.unwrap();
    assert_eq!(published, b.unwrap());
    assert_eq!(published["knowledge_base_id"], room.library);
    let document = format!("{}?version=1", asset_path(&published));
    missing(&room.peer, &document).await;
    assert!(worker::process_next(&room.service).await.unwrap());
    assert_eq!(room.job(&published).await["outcome"], "published");
    for kind in ["wiki", "graph"] {
        let path = format!(
            "/v1/knowledge-bases/{}/derived/{kind}?asset_id={}",
            room.library.as_str().unwrap(),
            id(&published, "asset_id")
        );
        assert_eq!(get(&room.owner, &path).await["state"], "pending");
    }
    let mut derived_jobs = 0;
    while worker::process_next(&room.service).await.unwrap() {
        derived_jobs += 1;
    }
    assert_eq!(derived_jobs, 2);
    assert_eq!(
        room.search(&room.peer, marker, &room.other_library).await,
        json!([])
    );
    missing(&room.foreign, &document).await;
    let found = get(&room.peer, &document).await;
    assert_eq!(found["title"], "Approved release");
    assert_eq!(found["version"], 1);
    assert_eq!(found["format"], "markdown");
    assert!(id(&found, "content").contains(marker));
    assert_eq!(found["promotion_sources"], json!([]));
    let own_document = get(&room.owner, &document).await;
    assert_eq!(
        own_document["promotion_sources"][0]["source_event_id"],
        source["source_event_id"]
    );
    assert_eq!(own_document["promotion_sources"][0]["memory"]["version"], 1);
    check_recall_citation(&room, &query, &found).await;

    let updated = room.memory("release", "newreleasefixture", 1).await;
    assert_eq!(source["asset_id"], updated["asset_id"]);
    assert_eq!(get(&room.peer, &document).await, found);
    let source_event = format!("/v1/events/{}", id(&source, "source_event_id"));
    missing(&room.peer, &source_event).await;
    assert_eq!(get(&room.owner, &source_event).await["content"], marker);
    room.withdraw(&source_event).await;
    missing(&room.peer, &source_event).await;
    let after = get(&room.peer, &document).await;
    assert_eq!(after["content"], found["content"]);
    assert_eq!(after["promotion_sources"], json!([]));
    check_recall_citation(&room, &query, &after).await;
    assert_eq!(
        action(&room.owner, &draft, 2, "publish", "published-replay")
            .await
            .unwrap(),
        published
    );
    assert!(worker::process_next(&room.service).await.unwrap());

    let racing_source = room.memory("race", "c2racingfixture", 0).await;
    let blocked = room.draft(&racing_source, "blocked-draft").await;
    room.approve(&blocked, 1).await;
    let racing_draft = room.draft(&racing_source, "racing-draft").await;
    room.approve(&racing_draft, 1).await;
    let racing = action(&room.owner, &racing_draft, 1, "publish", "publish")
        .await
        .unwrap();
    let race_source = format!("/v1/events/{}", id(&racing_source, "source_event_id"));
    if let Some(hold) = hold_publication {
        let staged = Arc::new(Notify::new());
        let resume = Arc::new(Notify::new());
        hold(staged.clone(), resume.clone());
        let service = room.service.clone();
        let worker = tokio::spawn(async move { worker::process_next(&service).await.unwrap() });
        tokio::time::timeout(Duration::from_secs(10), staged.notified())
            .await
            .unwrap();
        missing(&room.peer, &asset_path(&racing)).await;
        assert_eq!(
            room.search(&room.peer, "c2racingfixture", &room.library)
                .await,
            json!([])
        );
        room.withdraw(&race_source).await;
        resume.notify_one();
        assert!(worker.await.unwrap());
    } else {
        room.withdraw(&race_source).await;
        assert!(worker::process_next(&room.service).await.unwrap());
    }
    assert!(worker::process_next(&room.service).await.unwrap());
    assert_eq!(room.job(&racing).await["state"], "failed");
    assert!(matches!(
        action(&room.owner, &blocked, 1, "publish", "publish").await,
        Err(AppError::NotFound)
    ));
    missing(&room.peer, &asset_path(&racing)).await;
    assert_eq!(
        room.search(&room.peer, "c2racingfixture", &room.library)
            .await,
        json!([])
    );

    let session = get(&room.owner, "/v1/session").await;
    let turns = format!("/v1/sessions/{}/turns", id(&session, "session_id"));
    let turn = Uuid::new_v4();
    let private = post(&room.owner, &turns, json!({"turn_id":turn,"question":"Private fixture?","answer":PRIVATE_ANSWER,"used_evidence":[]}), "private").await.unwrap();
    let turn_path = format!("{turns}/{turn}");
    assert_eq!(get(&room.owner, &turn_path).await["answer"], PRIVATE_ANSWER);
    missing(&room.peer, &turn_path).await;
    missing(
        &room.peer,
        &format!("/v1/events/{}", id(&private, "source_event_id")),
    )
    .await;
    assert!(!found.to_string().contains(PRIVATE_ANSWER));

    room.withdraw(&asset_path(&published)).await;
    missing(&room.peer, &document).await;
    assert_eq!(
        room.search(&room.peer, marker, &room.library).await,
        json!([])
    );
    assert_eq!(
        post(&room.peer, "/v1/context", query, "context")
            .await
            .unwrap()["items"],
        json!([])
    );
    app.abort();
    stub.abort();
}

fn post_model() -> axum::routing::MethodRouter {
    axum::routing::post(|Json(input): Json<Value>| async move {
        let system = input["messages"][0]["content"].as_str().unwrap();
        let content = if system.starts_with("Compose a knowledge draft") {
            let sources: Value =
                serde_json::from_str(input["messages"][1]["content"].as_str().unwrap()).unwrap();
            assert_eq!(sources["sources"].as_array().unwrap().len(), 1);
            json!({"title":"Synthetic draft","markdown":format!("# Promotion\n\n{}", sources["sources"][0].as_str().unwrap())}).to_string()
        } else if input["response_format"].is_object() {
            json!({"entities":[],"relations":[]}).to_string()
        } else {
            "Synthetic knowledge summary".into()
        };
        Json(json!({"choices":[{"message":{"content":content}}]}))
    })
}
