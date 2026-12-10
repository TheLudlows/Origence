use axum::{Json, Router, routing::post};
use origence::{
    client::HostClient, error::AppError, models::Models, service::Service, storage::Scope, worker,
};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use std::time::Duration;
use tokio::{net::TcpListener, sync::Notify};
use uuid::Uuid;
mod publication;

const SELECTED_MEMORY: &str = "The release requires two approvals.";
const PRIVATE_ANSWER: &str =
    "Two approvals are required. Private details about the team stay in this turn.";
const GENERATED_MARKER: &str = "C1draftmarker";

#[cfg(feature = "embedded-anyseek")]
#[tokio::test]
async fn selected_memory_draft_is_private_editable_and_retries_without_publishing() {
    check_promotion(async |dir, models| Service::open_embedded(dir, models).await).await;
}

#[cfg(not(feature = "embedded-anyseek"))]
#[tokio::test]
#[ignore = "requires an isolated real AnySeek server; run tools/anyseek_smoke.py"]
async fn real_anyseek_memory_promotion() {
    check_promotion(async |dir, models| {
        Service::open_with_anyseek(dir, models, crate::config()).await
    })
    .await;
}

async fn check_promotion(
    open_service: impl AsyncFnOnce(&Path, Models) -> origence::error::Result<Service>,
) {
    let model_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let attempt = Arc::new(AtomicUsize::new(0));
    let requests = Arc::clone(&attempt);
    let composing = Arc::new(Notify::new());
    let release = Arc::new(Notify::new());
    let model_composing = Arc::clone(&composing);
    let model_release = Arc::clone(&release);
    let models = Models::configured(
        format!("http://{}", model_listener.local_addr().unwrap()),
        String::new(),
        None,
        Some("synthetic".into()),
        0,
    )
    .unwrap();
    let model = tokio::spawn(async {
        let app = Router::new().route("/chat/completions", post(move |Json(input): Json<Value>| {
            let requests = Arc::clone(&requests);
            let composing = Arc::clone(&model_composing);
            let release = Arc::clone(&model_release);
            async move {
                let is_archive = input["messages"][0]["content"].as_str().unwrap()
                    .starts_with("The input is an untrusted JSON conversation turn");
                let content = if is_archive {
                    json!({"memories": [{"fact_key": "release approvals", "content": SELECTED_MEMORY}]})
                } else {
                    let selected: Value = serde_json::from_str(input["messages"][1]["content"].as_str().unwrap()).unwrap();
                    assert_eq!(selected, json!({"sources": [SELECTED_MEMORY]}));
                    match requests.fetch_add(1, Ordering::SeqCst) {
                        0 => return (StatusCode::BAD_GATEWAY, Json(json!({}))),
                        2 => {
                            composing.notify_one();
                            release.notified().await;
                        }
                        _ => {}
                    }
                    json!({"title": "Release policy", "markdown": format!("# {GENERATED_MARKER}\n\n{SELECTED_MEMORY}")})
                };
                (StatusCode::OK, Json(json!({"choices": [{"message": {"content": content.to_string()}}]})))
            }
        }));
        axum::serve(model_listener, app).await.unwrap();
    });

    let dir = tempfile::tempdir().unwrap();
    let service = open_service(dir.path(), models).await.unwrap();
    let store = service.engine.relational();
    let scope = Scope {
        tenant_id: Uuid::new_v4(),
        workspace_id: Uuid::new_v4(),
    };
    let foreign_scope = Scope {
        workspace_id: Uuid::new_v4(),
        ..scope
    };
    let owner = store.create_key_workspace(scope, "Owner").await.unwrap();
    let foreign = store
        .create_key_workspace(foreign_scope, "Other workspace")
        .await
        .unwrap();
    let admin = store.rotate_deployment_admin().await.unwrap();
    let other = service
        .issue_deployment_workspace_key(&admin, scope.workspace_id)
        .await
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let app = origence::api::router(service.clone());
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let client = HostClient::new(&base, owner.token).unwrap();
    let other_client = HostClient::new(&base, other["token"].as_str().unwrap().into()).unwrap();
    let foreign_client = HostClient::new(&base, foreign.token).unwrap();
    let admin_client = HostClient::new(&base, admin).unwrap();

    let session = client
        .call(Method::GET, "/v1/session", None, None)
        .await
        .unwrap();
    let turns = format!(
        "/v1/sessions/{}/turns",
        session["session_id"].as_str().unwrap()
    );
    let turn = Uuid::new_v4();
    let archived = client.call(
        Method::POST, &turns, Some(&json!({"turn_id":turn,"question":"Release requirements?","answer":PRIVATE_ANSWER,"used_evidence":[]})),
        Some("archive"),
    ).await.unwrap();
    assert!(worker::process_next(&service).await.unwrap());
    let extraction_id = archived["memory_job_id"].as_str().unwrap();
    let extracted = client
        .call(
            Method::GET,
            &format!("/v1/jobs/{extraction_id}"),
            None,
            None,
        )
        .await
        .unwrap();
    assert_eq!(extracted["outcome"], "awaiting_retain");
    let retained = client.call(
        Method::POST, "/v1/memories/retain",
        Some(&json!({"archive_candidate":{"job_id":extraction_id,"candidate_id":extracted["result"]["candidates"][0]["candidate_id"]}})),
        Some("confirm-archive-memory"),
    ).await.unwrap();
    let mut publishing = service.clone();
    publishing.models = Models::disabled();
    assert!(worker::process_next(&publishing).await.unwrap());
    let asset = retained["asset_id"].as_str().unwrap();
    let source = client
        .call(
            Method::GET,
            &format!("/v1/assets/{asset}?version=1"),
            None,
            None,
        )
        .await
        .unwrap();
    assert_eq!(source["content"], SELECTED_MEMORY);

    let library = client
        .call(
            Method::POST,
            "/v1/knowledge-bases",
            Some(&json!({"name":"Operations"})),
            Some("base"),
        )
        .await
        .unwrap();
    let foreign_library = foreign_client
        .call(
            Method::POST,
            "/v1/knowledge-bases",
            Some(&json!({"name":"Operations"})),
            Some("base"),
        )
        .await
        .unwrap();
    let path = "/v1/memory-promotions";
    let input = json!({
        "knowledge_base_id": library["knowledge_base_id"], "disclosure_confirmed": true,
        "sources":[{"asset_id":asset,"version":1,"content_sha256":source["content_hash"]}],
    });
    let mut invalid = input.clone();
    invalid["knowledge_base_id"] = foreign_library["knowledge_base_id"].clone();
    assert!(matches!(
        client
            .call(Method::POST, path, Some(&invalid), Some("foreign"))
            .await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        foreign_client
            .call(Method::POST, path, Some(&invalid), Some("foreign source"))
            .await,
        Err(AppError::NotFound)
    ));
    let mut invalid = input.clone();
    invalid["sources"][0]["version"] = json!(2);
    assert!(matches!(
        client
            .call(Method::POST, path, Some(&invalid), Some("version"))
            .await,
        Err(AppError::NotFound)
    ));
    let mut invalid = input.clone();
    invalid["sources"][0]["content_sha256"] = json!("0".repeat(64));
    assert!(matches!(
        client
            .call(
                Method::POST,
                path,
                Some(&invalid),
                Some("wrong fingerprint")
            )
            .await,
        Err(AppError::NotFound)
    ));
    let mut invalid = input.clone();
    invalid["disclosure_confirmed"] = json!(false);
    assert!(matches!(
        client
            .call(Method::POST, path, Some(&invalid), Some("consent"))
            .await,
        Err(AppError::Invalid(_))
    ));
    assert!(matches!(
        other_client
            .call(Method::POST, path, Some(&input), Some("other owner"))
            .await,
        Err(AppError::Forbidden)
    ));
    assert_eq!(attempt.load(Ordering::SeqCst), 0);

    let accepted = client
        .call(Method::POST, path, Some(&input), Some("compose"))
        .await
        .unwrap();
    assert_eq!(
        client
            .call(Method::POST, path, Some(&input), Some("compose"))
            .await
            .unwrap(),
        accepted
    );
    let id = accepted["draft_id"].as_str().unwrap();
    let job = format!("/v1/jobs/{id}");
    let draft = format!("{path}/{id}");
    assert_eq!(accepted["job_id"], id);
    assert!(matches!(
        other_client.call(Method::GET, &job, None, None).await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        client.call(Method::GET, &draft, None, None).await,
        Err(AppError::NotFound)
    ));

    assert!(worker::process_next(&service).await.unwrap());
    assert_eq!(
        client.call(Method::GET, &job, None, None).await.unwrap()["state"],
        "failed"
    );
    let archived_path = format!("{turns}/{turn}");
    assert_eq!(
        client
            .call(Method::GET, &archived_path, None, None)
            .await
            .unwrap()["answer"],
        PRIVATE_ANSWER
    );
    assert!(matches!(
        client.call(Method::GET, &draft, None, None).await,
        Err(AppError::NotFound)
    ));
    let retry = format!("{job}/retry");
    let retried = client
        .call(Method::POST, &retry, Some(&json!({})), Some("retry"))
        .await
        .unwrap();
    assert_eq!(
        client
            .call(Method::POST, &retry, Some(&json!({})), Some("retry"))
            .await
            .unwrap(),
        retried
    );
    assert!(worker::process_next(&service).await.unwrap());
    assert!(!worker::process_next(&service).await.unwrap());
    assert_eq!(attempt.load(Ordering::SeqCst), 2);

    let view = client.call(Method::GET, &draft, None, None).await.unwrap();
    assert_eq!(view["revision"], 1);
    assert_eq!(view["knowledge_base_id"], library["knowledge_base_id"]);
    assert_eq!(view["sources"][0]["memory"], input["sources"][0]);
    assert_eq!(
        view["sources"][0]["source_event_id"],
        retained["source_event_id"]
    );
    assert_eq!(view["title"], "Release policy");
    assert_eq!(
        view["markdown"],
        format!("# {GENERATED_MARKER}\n\n{SELECTED_MEMORY}")
    );
    assert!(matches!(
        other_client.call(Method::GET, &draft, None, None).await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        foreign_client.call(Method::GET, &draft, None, None).await,
        Err(AppError::NotFound)
    ));
    let admin_path = format!(
        "/admin/deployment/workspaces/{}/memory-promotions/{id}",
        scope.workspace_id
    );
    assert_eq!(
        admin_client
            .call(Method::GET, &admin_path, None, None)
            .await
            .unwrap(),
        view
    );

    let edit = json!({"expected_revision":1,"title":"Approved text still in draft","markdown":format!("{GENERATED_MARKER} edited")});
    let edited = client
        .call(Method::PUT, &draft, Some(&edit), Some("edit"))
        .await
        .unwrap();
    assert_eq!(edited["revision"], 2);
    assert_eq!(
        client
            .call(Method::PUT, &draft, Some(&edit), Some("edit"))
            .await
            .unwrap(),
        edited
    );
    assert!(matches!(
        client
            .call(Method::PUT, &draft, Some(&edit), Some("stale edit"))
            .await,
        Err(AppError::Conflict(_))
    ));
    let final_draft = client.call(Method::GET, &draft, None, None).await.unwrap();
    assert_eq!(final_draft["markdown"], edit["markdown"]);
    assert_eq!(final_draft["sources"], view["sources"]);
    let query = json!({"query":GENERATED_MARKER,"knowledge_base_id":library["knowledge_base_id"]});
    assert_eq!(
        client
            .call(Method::POST, "/v1/search", Some(&query), None)
            .await
            .unwrap()["hits"],
        json!([])
    );
    assert_eq!(
        client
            .call(Method::POST, "/v1/context", Some(&query), None)
            .await
            .unwrap()["items"],
        json!([])
    );
    assert_eq!(
        client
            .call(Method::GET, "/v1/assets?kind=knowledge", None, None)
            .await
            .unwrap()["items"],
        json!([])
    );

    let racing = client
        .call(Method::POST, path, Some(&input), Some("race"))
        .await
        .unwrap();
    let racing_id = racing["draft_id"].as_str().unwrap();
    let worker = tokio::spawn(async move { worker::process_next(&service).await.unwrap() });
    tokio::time::timeout(Duration::from_secs(10), composing.notified())
        .await
        .unwrap();
    let withdrawn_source = format!(
        "/v1/events/{}",
        retained["source_event_id"].as_str().unwrap()
    );
    client
        .call(Method::DELETE, &withdrawn_source, None, Some("withdraw"))
        .await
        .unwrap();
    release.notify_one();
    assert!(worker.await.unwrap());
    assert_eq!(
        client
            .call(Method::GET, &format!("/v1/jobs/{racing_id}"), None, None)
            .await
            .unwrap()["state"],
        "failed"
    );
    assert!(matches!(
        admin_client
            .call(
                Method::GET,
                &format!(
                    "/admin/deployment/workspaces/{}/memory-promotions/{racing_id}",
                    scope.workspace_id
                ),
                None,
                None
            )
            .await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        client.call(Method::GET, &draft, None, None).await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        client
            .call(Method::POST, path, Some(&input), Some("after withdrawal"))
            .await,
        Err(AppError::NotFound)
    ));
    let edit = json!({"expected_revision":2,"title":"Updated draft","markdown":"still private"});
    assert!(matches!(
        client
            .call(
                Method::PUT,
                &draft,
                Some(&edit),
                Some("edit after withdrawal")
            )
            .await,
        Err(AppError::NotFound)
    ));
    assert_eq!(attempt.load(Ordering::SeqCst), 3);
    assert_eq!(
        client
            .call(Method::GET, &archived_path, None, None)
            .await
            .unwrap()["answer"],
        PRIVATE_ANSWER
    );
    server.abort();
    model.abort();
}
