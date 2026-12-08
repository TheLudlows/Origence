use crate::support::open_service;
use origence::{error::AppError, models::Models, service::GlobalKnowledgeDecision, storage::Scope};
use reqwest::StatusCode;
use serde_json::{Value, json};
use uuid::Uuid;

fn id(receipt: &Value, name: &str) -> Uuid {
    serde_json::from_value(receipt[name].clone()).unwrap()
}

#[tokio::test]
async fn direct_global_release_and_workspace_retrieval_have_separate_scope() {
    let dir = tempfile::tempdir().unwrap();
    let service = open_service(dir.path(), Models::disabled()).await.unwrap();
    let store = service.engine.relational();
    let tenant_id = Uuid::new_v4();
    let owner = store
        .create_key_workspace(
            Scope {
                tenant_id,
                workspace_id: Uuid::new_v4(),
            },
            "Origin",
        )
        .await
        .unwrap();
    let reader = store
        .create_key_workspace(
            Scope {
                tenant_id,
                workspace_id: Uuid::new_v4(),
            },
            "Another workspace",
        )
        .await
        .unwrap();
    let other_tenant_key = store
        .create_key_workspace(
            Scope {
                tenant_id: Uuid::new_v4(),
                workspace_id: Uuid::new_v4(),
            },
            "Another tenant",
        )
        .await
        .unwrap();
    let admin = store.rotate_deployment_admin().await.unwrap();
    let author = service.auth(&owner.token).await.unwrap();
    let reader = service.auth(&reader.token).await.unwrap();
    let text = "Cascade 原始版本。Deploy the Zürich service on Mondays.";
    let source = service
        .knowledge(
            &author,
            "knowledge",
            serde_json::from_value(json!({
                "title":"Cascade guide","content":text,"format":"markdown"
            }))
            .unwrap(),
        )
        .await
        .unwrap();
    let asset = id(&source, "asset_id");
    let memory = service
        .identified_memory(
            &reader,
            "local-memory",
            crate::support::memory_fixture(
                "local",
                "Cascade is also configured in this workspace.",
            ),
        )
        .await
        .unwrap();
    let local_doc = service
        .knowledge(
            &reader,
            "local-knowledge",
            serde_json::from_value(json!({
                "title":"Workspace runbook","content":"Cascade reader workspace runbook."
            }))
            .unwrap(),
        )
        .await
        .unwrap();
    let mut local_ids = [id(&memory, "asset_id"), id(&local_doc, "asset_id")];
    local_ids.sort_unstable();
    while origence::worker::process_next(&service).await.unwrap() {}
    assert_eq!(
        service.get(&author, asset, Some(1)).await.unwrap()["format"],
        "markdown"
    );

    assert!(matches!(
        service.submit_global_knowledge(&reader, asset, 1).await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        service
            .submit_global_knowledge(&reader, id(&memory, "asset_id"), 1)
            .await,
        Err(AppError::Invalid(_))
    ));
    let backend = crate::support::fixture(dir.path(), None);
    backend.lose_next_write();
    assert!(
        service
            .submit_global_knowledge(&author, asset, 1)
            .await
            .is_err()
    );
    assert!(
        service
            .global_review_catalog(&admin, "pending", Uuid::nil(), 10)
            .await
            .unwrap()["items"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let attempts = backend.posts();
    let submission = service
        .submit_global_knowledge(&author, asset, 1)
        .await
        .unwrap();
    assert_eq!(
        backend.posts(),
        attempts,
        "retry must reuse the native write"
    );
    let publication = id(&submission, "publication_id");
    assert_eq!(submission["state"], "pending");
    assert_eq!(
        service
            .submit_global_knowledge(&author, asset, 1)
            .await
            .unwrap(),
        submission
    );
    assert!(matches!(
        service.global_knowledge(&author, publication).await,
        Err(AppError::NotFound)
    ));
    assert_eq!(
        service
            .global_review_detail(&admin, publication)
            .await
            .unwrap()["content"],
        text
    );
    assert_eq!(
        service
            .global_review_catalog(&admin, "pending", Uuid::nil(), 1)
            .await
            .unwrap()["items"][0]["asset_id"],
        json!(asset)
    );
    let search: origence::types::SearchInput =
        serde_json::from_value(json!({"query":"Cascade"})).unwrap();
    assert_eq!(
        service.search(&reader, search.clone()).await.unwrap()["hits"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    service.knowledge(&author, "new-version", serde_json::from_value(json!({
        "asset_id":asset,"expected_version":1,"title":"Cascade revised","content":"Cascade now deploys on Fridays."
    })).unwrap()).await.unwrap();
    while origence::worker::process_next(&service).await.unwrap() {}
    let rejected = service
        .submit_global_knowledge(&author, asset, 2)
        .await
        .unwrap();
    let rejected = id(&rejected, "publication_id");
    service
        .review_global_knowledge(&admin, rejected, GlobalKnowledgeDecision::Reject)
        .await
        .unwrap();
    assert!(matches!(
        service
            .review_global_knowledge(&admin, rejected, GlobalKnowledgeDecision::Approve)
            .await,
        Err(AppError::Conflict(_))
    ));
    service.engine.shutdown().await.unwrap();
    drop(service);

    let service = open_service(dir.path(), Models::disabled()).await.unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let router = origence::api::router(service.clone());
    let host = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let http = reqwest::Client::new();
    let review_path = format!("{base}/admin/deployment/global-knowledge/{publication}/review");
    let release_path = format!("{base}/v1/global-knowledge/{publication}");
    let approval = json!({"decision":"approve"});
    assert_eq!(
        http.post(&review_path)
            .bearer_auth(&owner.token)
            .json(&approval)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        http.post(&review_path)
            .bearer_auth(&admin)
            .json(&approval)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    let snapshot = service
        .global_knowledge(&author, publication)
        .await
        .unwrap();
    assert_eq!(snapshot["content"], text);
    assert_eq!(snapshot["version"], 1);
    assert!(snapshot.get("workspace_id").is_none() && snapshot.get("source_event_id").is_none());
    let other_tenant_reader = service.auth(&other_tenant_key.token).await.unwrap();
    let shared = http
        .get(&release_path)
        .bearer_auth(&other_tenant_key.token)
        .send()
        .await
        .unwrap();
    assert_eq!(shared.status(), StatusCode::NOT_FOUND);
    assert!(matches!(
        service.global_knowledge(&reader, publication).await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        service.get(&reader, asset, Some(1)).await,
        Err(AppError::NotFound)
    ));
    assert_eq!(
        service
            .global_knowledge_catalog(&author, Uuid::nil(), 10)
            .await
            .unwrap()["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        service
            .global_knowledge_catalog(&reader, Uuid::nil(), 10)
            .await
            .unwrap()["items"],
        json!([])
    );
    let hits = service.search(&reader, search.clone()).await.unwrap();
    let mut hit_ids = Vec::new();
    for hit in hits["hits"].as_array().unwrap() {
        assert_eq!(hit["scope"], "workspace");
        hit_ids.push(id(hit, "asset_id"));
    }
    hit_ids.sort_unstable();
    assert_eq!(hit_ids, local_ids);
    let resolve_input: origence::types::ResolveInput = serde_json::from_value(json!({
        "query":"Cascade","budget_tokens":4000
    }))
    .unwrap();
    let resolve = service
        .resolve(&reader, resolve_input.clone())
        .await
        .unwrap();
    let mut resolved_ids = Vec::new();
    for source in resolve["sources"].as_array().unwrap() {
        assert_eq!(source["scope"], "workspace");
        resolved_ids.push(id(source, "asset_id"));
    }
    resolved_ids.sort_unstable();
    assert_eq!(resolved_ids, local_ids);
    let query: origence::evidence::EvidenceInput = serde_json::from_value(json!({
        "query":"Cascade","routes":[{"route":"knowledge","limit":8,"max_bytes":2048}]
    }))
    .unwrap();
    let context = service
        .evidence_bundle(&reader, query.clone())
        .await
        .unwrap();
    assert_eq!(context.workspace_id, reader.workspace_id);
    let [item] = context.items.as_slice() else {
        panic!("expected only the reader's knowledge item");
    };
    assert!(matches!(item.provenance,
        origence::evidence::EvidenceProvenance::AssetChunk { asset_id, .. }
        if asset_id == id(&local_doc, "asset_id")
    ));
    assert!(
        context
            .rendered_context
            .contains("Cascade reader workspace runbook.")
    );
    assert_eq!(
        service
            .search(&other_tenant_reader, search.clone())
            .await
            .unwrap()["hits"],
        json!([])
    );
    assert_eq!(
        service
            .resolve(&other_tenant_reader, resolve_input)
            .await
            .unwrap()["sources"],
        json!([])
    );
    let other_tenant_context = service
        .evidence_bundle(&other_tenant_reader, query.clone())
        .await
        .unwrap();
    assert_eq!(
        other_tenant_context.workspace_id,
        other_tenant_reader.workspace_id
    );
    assert!(other_tenant_context.items.is_empty());
    let owner_results = service.search(&author, search.clone()).await.unwrap();
    let [hit] = owner_results["hits"].as_array().unwrap().as_slice() else {
        panic!("expected only the author's knowledge item");
    };
    assert_eq!(id(hit, "asset_id"), asset);
    assert_eq!(hit["version"], 2);
    // The published copy remains readable when the source workspace changes its content.
    service
        .delete(&author, "remove-private-source", asset, "asset")
        .await
        .unwrap();
    assert_eq!(
        service
            .global_knowledge(&author, publication)
            .await
            .unwrap()["content"],
        text
    );
    let native_chunk = backend
        .snapshot_records()
        .into_iter()
        .find(|record| record["document"]["source_id"] == json!(publication))
        .unwrap();
    let chunk = id(&native_chunk["document"], "chunk_id");
    backend.mutate_payload(chunk, |payload| {
        payload["content"] = json!("unverified text")
    });
    assert!(matches!(
        service.global_knowledge(&author, publication).await,
        Err(AppError::Unavailable(_))
    ));
    assert_eq!(
        service.search(&reader, search.clone()).await.unwrap()["hits"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    backend.mutate_payload(chunk, |payload| {
        *payload = native_chunk["document"]["payload"].clone()
    });
    let gate = backend.pause_next_content_read();
    let concurrent = tokio::spawn({
        let service = service.clone();
        let author = author.clone();
        async move { service.global_knowledge(&author, publication).await }
    });
    tokio::time::timeout(std::time::Duration::from_secs(10), gate.entered.notified())
        .await
        .expect("global body read did not start");
    service
        .review_global_knowledge(&admin, publication, GlobalKnowledgeDecision::Withdraw)
        .await
        .unwrap();
    gate.resume.notify_one();
    assert!(matches!(concurrent.await.unwrap(), Err(AppError::NotFound)));
    assert!(matches!(
        service.global_knowledge(&author, publication).await,
        Err(AppError::NotFound)
    ));
    assert_eq!(
        http.get(&release_path)
            .bearer_auth(&owner.token)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        service.search(&reader, search).await.unwrap()["hits"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let context = service.evidence_bundle(&reader, query).await.unwrap();
    assert!(!context.rendered_context.contains(text));
    host.abort();
    service.engine.shutdown().await.unwrap();
}
