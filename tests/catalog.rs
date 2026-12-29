//! Real SQLite + Service + HTTP contracts for the UI's bounded catalogs.
use crate::fixture_keys::FixtureKeys;
use crate::support::open_service;
use origence::{models::Models, storage::Scope, types::*, worker};
use serde_json::{Value, json};
use uuid::Uuid;

#[tokio::test]
async fn catalog_pages_preserve_visibility_ownership_and_rotation() {
    let dir = tempfile::tempdir().unwrap();
    let s = open_service(dir.path(), Models::disabled()).await.unwrap();
    let scope = Scope {
        tenant_id: Uuid::new_v4(),
        workspace_id: Uuid::new_v4(),
    };
    let store = s.engine.relational();
    store
        .create_workspace(scope.tenant_id, scope.workspace_id, "UI")
        .await
        .unwrap();
    let key = store.seed_workspace_key(scope).await.unwrap();
    let admin = s.auth(&key.token).await.unwrap();
    let token = store.rotate_deployment_admin().await.unwrap();
    let reader = s
        .authorize_deployment_workspace(&token, scope.workspace_id)
        .await
        .unwrap();
    let mut sources = Vec::new();
    for index in 0..3 {
        let receipt = s.identified_memory(&admin, &Uuid::new_v4().to_string(), serde_json::from_value(json!({
            "identity":{"subject":{"kind":"service","stable_id":format!("Atlas-{index}")},"predicate":"release.rule","context":{"env":"production"}},
            "content":"中文 🦀 é evidence", "expected_version":0
        })).unwrap()).await.unwrap();
        sources.push(serde_json::from_value::<Uuid>(receipt["source_event_id"].clone()).unwrap());
    }
    let library: Uuid = serde_json::from_value(
        s.create_knowledge_base(&admin, "create", "Closing rules")
            .await
            .unwrap()["knowledge_base_id"]
            .clone(),
    )
    .unwrap();
    let knowledge = s
        .knowledge(
            &admin,
            "document",
            KnowledgeInput {
                knowledge_base_id: Some(library),
                title: "知识文档".into(),
                content: Some("可读取知识".into()),
                file_id: None,
                format: "text".into(),
                asset_id: None,
                expected_version: None,
            },
        )
        .await
        .unwrap();
    while worker::process_next(&s).await.unwrap() {}
    let mut after = Uuid::nil();
    let mut ids = Vec::new();
    loop {
        let page = s
            .list_assets(&reader, "memory", after, 1, None)
            .await
            .unwrap();
        for asset in page["items"].as_array().unwrap() {
            assert!(asset.get("content").is_none());
            assert!(asset.get("semantic_values").is_none());
            assert_eq!(asset["identity"]["context"]["env"], "production");
            ids.push(asset["asset_id"].as_str().unwrap().to_owned());
        }
        if page["next_after"].is_null() {
            break;
        }
        after = serde_json::from_value(page["next_after"].clone()).unwrap();
    }
    assert_eq!(ids.len(), 3);
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 3);
    let docs = s
        .list_assets(&reader, "knowledge", Uuid::nil(), 25, None)
        .await
        .unwrap();
    assert_eq!(docs["items"][0]["asset_id"], knowledge["asset_id"]);
    s.delete(&admin, "withdraw", sources[0], "event")
        .await
        .unwrap();
    let visible = s
        .list_assets(&reader, "memory", Uuid::nil(), 25, None)
        .await
        .unwrap();
    assert_eq!(visible["items"].as_array().unwrap().len(), 2);
    let mut cursor = Uuid::nil();
    let mut visible_count = 0;
    loop {
        let page = s
            .list_assets(&reader, "memory", cursor, 1, None)
            .await
            .unwrap();
        visible_count += page["items"].as_array().unwrap().len();
        if page["next_after"].is_null() {
            break;
        }
        let next: Uuid = serde_json::from_value(page["next_after"].clone()).unwrap();
        assert!(next > cursor);
        cursor = next;
    }
    assert_eq!(visible_count, 2);
    let rotated = store.rotate_workspace_key(scope, key.key_id).await.unwrap();
    let rotated_auth = s.auth(&rotated.token).await.unwrap();
    assert!(
        s.list_assets(&admin, "memory", Uuid::nil(), 25, None)
            .await
            .is_err()
    );
    assert_eq!(
        s.list_assets(&rotated_auth, "memory", Uuid::nil(), 25, None)
            .await
            .unwrap()["items"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let separate = Scope {
        tenant_id: scope.tenant_id,
        workspace_id: Uuid::new_v4(),
    };
    store
        .create_workspace(separate.tenant_id, separate.workspace_id, "other workspace")
        .await
        .unwrap();
    let outsider_key = store.seed_workspace_key(separate).await.unwrap();
    let outsider = s.auth(&outsider_key.token).await.unwrap();
    assert!(
        s.list_assets(&outsider, "memory", Uuid::nil(), 25, None)
            .await
            .unwrap()["items"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(
        s.list_assets(&reader, "memory", Uuid::nil(), 0, None)
            .await
            .is_err()
    );
    assert!(
        s.list_assets(&reader, "invalid", Uuid::nil(), 10, None)
            .await
            .is_err()
    );

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let app = origence::api::router(s.clone());
    let host = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let http = reqwest::Client::new();
    let result = http
        .get(format!("{base}/v1/assets?kind=knowledge&limit=1"))
        .bearer_auth(&rotated.token)
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();
    assert!(result.json::<Value>().await.unwrap()["items"].is_array());
    assert_eq!(
        http.get(format!("{base}/v1/assets?kind=memory"))
            .send()
            .await
            .unwrap()
            .status(),
        401
    );
    // Exact publication checks stay scoped, never include bodies or memory,
    // and count input IDs before deduplication.
    let document: Uuid = serde_json::from_value(knowledge["asset_id"].clone()).unwrap();
    let expected = json!({"items":[{"knowledge_base_id":library,"asset_id":document,
        "version":1,"source_event_id":knowledge["source_event_id"]}],"next_after":null});
    assert_eq!(
        s.knowledge_publications(&rotated_auth, library, &[document; 100])
            .await
            .unwrap(),
        expected
    );
    assert!(
        s.knowledge_publications(&outsider, library, &[document])
            .await
            .is_err()
    );
    let selection =
        format!("{base}/v1/assets?kind=knowledge&knowledge_base_id={library}&asset_ids=");
    let requested = format!("{selection}{document},{},{document}", ids[1]);
    let selected = http
        .get(&requested)
        .bearer_auth(&rotated.token)
        .send()
        .await
        .unwrap();
    assert_eq!(selected.json::<Value>().await.unwrap(), expected);
    for url in [
        format!("{requested}&limit=1"),
        format!("{selection}{}", vec![document.to_string(); 101].join(",")),
    ] {
        assert_eq!(
            http.get(url)
                .bearer_auth(&rotated.token)
                .send()
                .await
                .unwrap()
                .status(),
            422
        );
    }
    s.delete(
        &rotated_auth,
        "withdraw-doc",
        serde_json::from_value(knowledge["source_event_id"].clone()).unwrap(),
        "event",
    )
    .await
    .unwrap();
    assert_eq!(
        s.knowledge_publications(&rotated_auth, library, &[document])
            .await
            .unwrap()["items"],
        json!([])
    );
    let admin = rotated_auth;
    // Exact server-side filters share the existing authority/visibility checks.
    let staging = s.identified_memory(&admin, "staging", serde_json::from_value(json!({
        "identity":{"subject":{"kind":"service","stable_id":"Atlas-1"},"predicate":"release.rule","context":{"env":"staging"}},
        "content":"staging evidence", "expected_version":0
    })).unwrap()).await.unwrap();
    s.semantic_memory(
        &admin,
        "unidentified-evidence",
        serde_json::from_value(json!({
            "identity":null,"operation":"ambiguous","expected_version":0,"content":"unknown identity",
            "statements":[{"value":"unknown","quote":"unknown identity","byte_start":0,"byte_end":16}]
        }))
        .unwrap(),
    )
    .await
    .unwrap();
    while worker::process_next(&s).await.unwrap() {}
    for (filter, expected) in [
        (json!({"context":{"env":"production"}}), 2),
        (
            json!({"subject":{"kind":"service","stable_id":"Atlas-1"},"predicate":"release.rule"}),
            2,
        ),
        (json!({"context":{"env":"staging"}}), 1),
        (json!({"context":{}}), 0),
        (json!({"identified":false}), 1),
        (json!({"predicate":"absent"}), 0),
        (
            json!({"subject":{"kind":"service","stable_id":"atlas-1"}}),
            0,
        ),
    ] {
        let filter = serde_json::from_value(filter).unwrap();
        let mut cursor = Uuid::nil();
        let mut found = Vec::new();
        loop {
            let page = s.list_memories(&reader, &filter, cursor, 1).await.unwrap();
            for item in page["items"].as_array().unwrap() {
                assert!(item.get("content").is_none());
                assert!(item.get("semantic_values").is_none());
                found.push(item["asset_id"].clone());
            }
            if page["next_after"].is_null() {
                break;
            }
            let next: Uuid = serde_json::from_value(page["next_after"].clone()).unwrap();
            assert!(next > cursor);
            cursor = next;
        }
        assert_eq!(found.len(), expected);
        assert!(
            s.list_memories(&outsider, &filter, Uuid::nil(), 25)
                .await
                .unwrap()["items"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }
    let filter = json!({"context":{"env":"staging"}}).to_string();
    let filtered = http
        .get(format!("{base}/v1/assets"))
        .query(&[
            ("kind", "memory"),
            ("memory_filter", &filter),
            ("limit", "1"),
        ])
        .bearer_auth(&rotated.token)
        .send()
        .await
        .unwrap();
    assert_eq!(filtered.status(), 200);
    assert_eq!(
        filtered.json::<Value>().await.unwrap()["items"][0]["asset_id"],
        staging["asset_id"]
    );
    for filter in [
        json!({"identified":false,"predicate":"release.rule"}),
        json!({"context":{"env":1}}),
        json!({"unknown":true}),
    ] {
        let response = http
            .get(format!("{base}/v1/assets"))
            .query(&[("kind", "memory"), ("memory_filter", &filter.to_string())])
            .bearer_auth(&rotated.token)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 422);
    }
    let empty = origence::memory_identity::MemoryCatalogFilter::default();
    assert!(
        s.list_memories(&reader, &empty, Uuid::nil(), 0)
            .await
            .is_err()
    );
    assert!(
        s.list_memories(&reader, &empty, Uuid::nil(), 101)
            .await
            .is_err()
    );
    assert_eq!(
        http.get(format!("{base}/v1/assets?kind=memory&memory_filter=%7B%7D"))
            .bearer_auth(&key.token)
            .send()
            .await
            .unwrap()
            .status(),
        401
    );
    assert_eq!(
        http.get(format!(
            "{base}/v1/assets?kind=knowledge&memory_filter=%7B%7D"
        ))
        .bearer_auth(&rotated.token)
        .send()
        .await
        .unwrap()
        .status(),
        422
    );
    // Pending rows also count against the fixed work budget. No worker/model IO
    // is needed to prove empty-page continuation beyond the 100-candidate cap.
    for n in 0..101 {
        s.identified_memory(
            &admin,
            &format!("pending-{n}"),
            crate::support::memory_fixture(format!("pending-{n}"), "pending"),
        )
        .await
        .unwrap();
    }
    let absent = serde_json::from_value(json!({"predicate":"absent"})).unwrap();
    let first = s
        .list_memories(&reader, &absent, Uuid::nil(), 25)
        .await
        .unwrap();
    assert_eq!(first["items"], json!([]));
    assert!(!first["next_after"].is_null());
    let last = s
        .list_memories(
            &reader,
            &absent,
            serde_json::from_value(first["next_after"].clone()).unwrap(),
            25,
        )
        .await
        .unwrap();
    assert_eq!(last["items"], json!([]));
    assert!(last["next_after"].is_null());
    let plan: Vec<(i64,i64,i64,String)> = origence::storage::sqlite_db::query_as(
        "EXPLAIN QUERY PLAN SELECT id,kind,deleted,current_version,identity_json FROM oc_assets WHERE tenant_id=? AND workspace_id=? AND id>? ORDER BY id LIMIT 101"
    ).bind(scope.tenant_id).bind(scope.workspace_id).bind(Uuid::nil()).fetch_all(store.pool()).await.unwrap();
    assert!(
        plan.iter()
            .any(|row| row.3.contains("SEARCH") && row.3.contains("INDEX")),
        "{plan:?}"
    );
    assert!(
        !plan
            .iter()
            .any(|row| row.3.contains("TEMP B-TREE") || row.3.contains("SCAN")),
        "{plan:?}"
    );
    host.abort();
}
