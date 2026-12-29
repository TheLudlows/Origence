//! Exercise the actual Wiki model adapter, shared publication queue and HTTP reads.
use super::{Room, id};
use axum::{Json, Router, routing::post};
use origence::{
    api,
    derived::{DerivedKind, SetDerivedPolicy},
    models::Models,
    service::Service,
    types::KnowledgeInput,
    worker,
};
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use uuid::Uuid;

const OLD_A: &str = "ticket 设计：上限 100。";
const A: &str = "ticket 设计：上限 80。";
const B: &str = "ticket 实测：允许重试。";
const C: &str = " 含共同条款：保留书面记录。";
const FOREIGN: &str = "ticket untouched outside publication cohort";
const RELATION: &str = r#"@relation {"from":{"id":"atlas","name":"Atlas","kind":"service"},"predicate":"routes_to","to":{"id":"birch","name":"Birch","kind":"service"}}"#;

async fn model(request: Value, wrong_inputs: Arc<AtomicUsize>) -> Json<Value> {
    let system = request["messages"][0]["content"].as_str().unwrap();
    if system == origence::models::GRAPH_EXTRACTION_PROMPT {
        return Json(
            json!({"choices":[{"message":{"content":json!({"entities":[],"relations":[]}).to_string()}}]}),
        );
    }
    let raw = request["messages"][1]["content"].as_str().unwrap();
    let Ok(input) = serde_json::from_str::<Value>(raw) else {
        return Json(json!({"choices":[{"message":{"content":"stub legacy summary"}}]}));
    };
    let Some(passages) = input.get("passages").and_then(Value::as_array) else {
        return Json(json!({"choices":[{"message":{"content":"stub legacy summary"}}]}));
    };
    if raw.contains("outside publication cohort") {
        wrong_inputs.fetch_add(1, Ordering::Relaxed);
    }
    let mut old = None;
    let mut ca = None;
    let mut cb = None;
    for row in passages {
        let body = row["text"].as_str().unwrap();
        if body.contains("malformed-model") {
            return Json(json!({"choices":[{"message":{"content":"not valid JSON"}}]}));
        }
        for (expected, c) in [(OLD_A, &mut old), (A, &mut ca), (B, &mut cb)] {
            if let Some(start) = body.find(expected) {
                *c = Some(
                    json!({"passage":row["id"],"quote":expected,"start":start,"end":start+expected.len()}),
                );
            }
        }
    }
    let independent: Vec<_> = passages
        .iter()
        .filter_map(|row| {
            let body = row["text"].as_str()?;
            let start = body.find(C)?;
            Some(vec![
                json!({"passage":row["id"],"start":start,"end":start+C.len(),"quote":C}),
            ])
        })
        .collect();
    let claim = |statement: &str, groups: Value| json!({"topic":"ticket","statement":statement,"groups":groups});
    let mut claims = vec![];
    if !independent.is_empty() {
        claims.push(claim("paper records required", json!(independent)));
    }

    if let Some(quote) = old {
        claims.push(json!({"topic":"上限","statement":"cap 100","groups":[[quote]]}));
    }
    if let Some(a) = ca.clone() {
        claims.push(claim("maximum 80", json!([[a]])));
        claims.push(json!({"topic":"上限","statement":"cap 80","groups":[[a]]}));
    }
    if let Some(b) = cb.clone() {
        claims.push(claim("retries are allowed", json!([[b]])));
    }
    if let (Some(a), Some(b)) = (ca, cb) {
        claims.push(claim("maximum 80 together with retries", json!([[a, b]])));
    }
    Json(json!({"choices":[{"message":{"content":json!({"claims":claims}).to_string()}}]}))
}

async fn put(s: &Service, r: &Room, lib: Uuid, nonce: &str, text: &str) -> Value {
    let uploaded = s
        .upload(&r.auth, nonce, "ticket.txt", "text", text.as_bytes())
        .await
        .unwrap();
    let original = s
        .knowledge(
            &r.auth,
            nonce,
            KnowledgeInput {
                title: "Ticket quota".into(),
                content: None,
                format: "text".into(),
                file_id: Some(id(&uploaded, "file_id")),
                asset_id: None,
                expected_version: None,
                knowledge_base_id: Some(lib),
            },
        )
        .await
        .unwrap();
    assert!(worker::process_next(s).await.unwrap());
    assert_eq!(
        s.job(&r.auth, id(&original, "job_id")).await.unwrap()["outcome"],
        "published"
    );
    original
}

async fn assert_no_cap_or_relation(s: &Service, r: &Room) {
    let topic = s
        .wiki_topic(&r.auth, r.library, "上限", &Default::default(), 8)
        .await
        .unwrap();
    assert_eq!(topic.coverage, "no_verified_claims");
    assert!(topic.claims.is_empty());
    assert!(
        s.graph_one_hop(&r.auth, r.library, "Atlas", &Default::default())
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn wiki_http_answers_from_checked_quotes_while_worker_is_stopped() {
    let wrong = Arc::new(AtomicUsize::new(0));
    let model_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let model_url = format!("http://{}/v1", model_listener.local_addr().unwrap());
    let c = wrong.clone();
    let model_router = Router::new().route(
        "/v1/chat/completions",
        post(move |Json(j): Json<Value>| model(j, c.clone())),
    );
    let model_host = tokio::spawn(async move {
        axum::serve(model_listener, model_router).await.unwrap();
    });
    let models = Models::configured(
        model_url,
        String::new(),
        None,
        Some("deterministic-wiki-fixture".into()),
        0,
    )
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    #[cfg(feature = "embedded-anyseek")]
    let s = Service::open_embedded(dir.path(), models).await.unwrap();
    #[cfg(not(feature = "embedded-anyseek"))]
    let s = Service::open_with_anyseek(dir.path(), models, crate::config())
        .await
        .unwrap();
    let mut r = Room::create(&s).await;
    let other_library = id(
        &s.create_knowledge_base(&r.auth, "elsewhere", "Elsewhere")
            .await
            .unwrap(),
        "knowledge_base_id",
    );
    s.set_derived_policy(
        &r.admin,
        r.space,
        "disable-foreign-wiki",
        other_library,
        DerivedKind::Wiki,
        SetDerivedPolicy {
            enabled: false,
            expected_revision: 0,
            recipe: String::new(),
        },
    )
    .await
    .unwrap();
    put(&s, &r, other_library, "foreign-library", FOREIGN).await;
    while worker::process_next(&s).await.unwrap() {}
    let bad = put(
        &s,
        &r,
        r.library,
        "failed-model",
        "malformed-model remains searchable",
    )
    .await;
    while worker::process_next(&s).await.unwrap() {}
    r.policy(&s, 1, true).await;
    r.labels = Some(serde_json::from_value(json!({"environment":["production"]})).unwrap());
    let old_relation = RELATION.replace("routes_to", "used_by");
    let v1 = format!("{OLD_A}\n{old_relation}");
    let original = r.approve(&s, None, None, &v1).await;
    let asset = id(&r.publish(&s, original, "initial").await, "asset_id");
    assert!(worker::process_next(&s).await.unwrap());
    let mut job_ids = Vec::new();
    for (kind, recipe) in [
        (DerivedKind::Wiki, "wiki-claims:v1"),
        (DerivedKind::Graph, "declared-one-hop-v1"),
    ] {
        let status = s
            .derived_status(&r.auth, r.library, kind, Some(asset))
            .await
            .unwrap();
        assert_eq!(status["state"], "pending");
        assert_eq!(
            status["policy"],
            json!({"enabled":true,"revision":0,"recipe":recipe})
        );
        job_ids.push(id(&status, "job_id"));
    }
    assert_ne!(job_ids[0], job_ids[1]);
    while worker::process_next(&s).await.unwrap() {}
    let v2 = format!("{A}{C}\n{RELATION}");
    let updated = r.approve(&s, Some(asset), Some(1), &v2).await;
    let labels = r.labels.as_ref().unwrap();
    let prior = s
        .wiki_topic(&r.auth, r.library, "上限", labels, 8)
        .await
        .unwrap();
    assert_eq!(prior.claims.len(), 1);
    assert_eq!(prior.claims[0].sources[0].1, OLD_A);
    let old_source = prior.claims[0].sources[0].0.source_event_id;
    let edges = s
        .graph_one_hop(&r.auth, r.library, "Atlas", labels)
        .await
        .unwrap();
    assert_eq!(edges.len(), 1);
    assert_eq!(edges[0].sources[0].1, old_relation);
    assert_eq!(edges[0].sources[0].0.source_event_id, old_source);

    let publication = r.publish(&s, updated, "update").await;
    assert_eq!(id(&publication, "asset_id"), asset);
    assert!(worker::process_next(&s).await.unwrap());
    let first = s.get(&r.auth, asset, None).await.unwrap();
    assert_eq!(first["version"], 2);
    assert_eq!(first["content"], v2);
    assert_ne!(id(&first, "source_event_id"), old_source);
    assert_eq!(first["applicability_labels"], json!(labels));
    // v2 has committed, but only the v1 Wiki and graph have been built.
    assert_no_cap_or_relation(&s, &r).await;
    while worker::process_next(&s).await.unwrap() {}
    let independent = r.approve(&s, None, None, &format!("{B}{C}")).await;
    let second_asset = id(&r.publish(&s, independent, "output").await, "asset_id");
    while worker::process_next(&s).await.unwrap() {}
    let second = s.get(&r.auth, second_asset, None).await.unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let router = api::router(s.clone());
    let host = tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    let client = reqwest::Client::new();
    let topic = |token: &str, library| {
        client
            .post(format!("{url}/v1/knowledge-bases/{library}/wiki/topic"))
            .bearer_auth(token)
            .json(&json!({"topic":"ticket"}))
    };
    let topics = |token: &str, library, input: Value| {
        client
            .post(format!("{url}/v1/knowledge-bases/{library}/wiki/topics"))
            .bearer_auth(token)
            .json(&input)
    };
    assert_eq!(
        s.wiki_topics(&r.auth, r.library, "上", &Default::default())
            .await
            .unwrap()
            .into_iter()
            .collect::<Vec<_>>(),
        ["上限"]
    );
    let names: Value = topics(&r.token, r.library, json!({}))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(names, json!({"topics":["ticket", "上限"]}));
    let filtered: Value = topics(
        &r.token,
        r.library,
        json!({"applicability_labels":{"environment":["staging"]}}),
    )
    .send()
    .await
    .unwrap()
    .error_for_status()
    .unwrap()
    .json()
    .await
    .unwrap();
    assert_eq!(filtered, json!({"topics":[]}));

    let admin_library = format!(
        "{url}/admin/deployment/workspaces/{}/knowledge-bases/{}",
        r.space, r.library
    );
    for (route, input) in [
        ("wiki/topics", json!({"prefix":"上"})),
        ("wiki/topic", json!({"topic":"上限"})),
        ("graph/one-hop", json!({"query":"Atlas"})),
    ] {
        let admin_call = client.post(format!("{admin_library}/{route}")).json(&input);
        let reply: Value = admin_call
            .try_clone()
            .unwrap()
            .bearer_auth(&r.admin)
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        match route {
            "wiki/topics" => assert_eq!(reply, json!({"topics":["上限"]})),
            "wiki/topic" => {
                let claim = &reply["claims"][0];
                assert_eq!(claim["applicability_labels"], json!(labels));
                assert_eq!(claim["sources"][0][1], A);
                assert_eq!(
                    claim["sources"][0][0]["source_event_id"],
                    first["source_event_id"]
                );
            }
            _ => {
                let relation = &reply["relations"][0];
                assert_eq!(relation["edge"]["predicate"], "routes_to");
                assert_eq!(relation["sources"][0][0]["asset_id"], first["asset_id"]);
                assert_eq!(relation["sources"][0][0]["version"], 2);
                assert_eq!(
                    relation["sources"][0][0]["source_event_id"],
                    first["source_event_id"]
                );
                assert_eq!(relation["sources"][0][1], RELATION);
            }
        }
        assert!(
            admin_call
                .bearer_auth(&r.token)
                .send()
                .await
                .unwrap()
                .status()
                .is_client_error()
        );
    }
    let before: Value = topic(&r.token, r.library)
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(before["coverage"], "bounded_topic_candidates");
    let both = before["claims"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["statement"] == "maximum 80 together with retries")
        .unwrap();
    let sources = both["sources"].as_array().unwrap();
    assert_eq!(sources.len(), 2);
    for (text, original, version) in [(A, &first, 2), (B, &second, 1)] {
        let row = sources
            .iter()
            .find(|p| p[1] == text)
            .unwrap_or_else(|| panic!("missing {text}"));
        assert_eq!(row[0]["asset_id"], original["asset_id"]);
        assert_eq!(row[0]["source_event_id"], original["source_event_id"]);
        assert_eq!(row[0]["version"], version);
        assert_eq!(row[0]["locator"]["byte_start"], 0);
        assert_eq!(row[0]["start"], 0);
        assert_eq!(row[0]["end"], text.len());
    }
    let other = Room::create(&s).await;
    assert_eq!(
        topic(&other.token, r.library)
            .send()
            .await
            .unwrap()
            .status()
            .as_u16(),
        404
    );
    assert_eq!(
        topics(&other.token, r.library, json!({}))
            .send()
            .await
            .unwrap()
            .status()
            .as_u16(),
        404
    );
    assert_eq!(wrong.load(Ordering::Relaxed), 0);
    s.delete(
        &r.auth,
        "withdraw-a",
        id(&first, "source_event_id"),
        "event",
    )
    .await
    .unwrap();
    // Do not advance the worker. The last authority check hides the withdrawn
    // theme and relation, while the other claims of the shared topic survive.
    assert!(matches!(
        s.get(&r.auth, asset, None).await,
        Err(origence::error::AppError::NotFound)
    ));
    let history = s.get(&r.auth, asset, Some(1)).await.unwrap();
    assert_eq!(history["content"], v1);
    assert_eq!(history["applicability_labels"], json!(labels));
    assert_eq!(id(&history, "source_event_id"), old_source);
    assert_eq!(
        s.source_event(&r.auth, old_source).await.unwrap()["content"],
        v1
    );
    assert_no_cap_or_relation(&s, &r).await;
    let names: Value = topics(&r.token, r.library, json!({}))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(names, json!({"topics":["ticket"]}));
    let relations: Value = client
        .post(format!(
            "{url}/v1/knowledge-bases/{}/graph/one-hop",
            r.library
        ))
        .bearer_auth(&r.token)
        .json(&json!({"query":"Atlas"}))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(relations, json!({"relations":[]}));
    let after: Value = topic(&r.token, r.library)
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    let claims = after["claims"].as_array().unwrap();
    assert_eq!(claims.len(), 2);
    for (statement, quote) in [("retries are allowed", B), ("paper records required", C)] {
        let row = claims.iter().find(|c| c["statement"] == statement).unwrap();
        assert_eq!(row["sources"][0][1], quote);
        assert_eq!(row["sources"][0][0]["asset_id"], second["asset_id"]);
    }
    while worker::process_next(&s).await.unwrap() {}
    assert_no_cap_or_relation(&s, &r).await;
    let status = s
        .derived_status(
            &r.auth,
            r.library,
            DerivedKind::Wiki,
            Some(id(&bad, "asset_id")),
        )
        .await
        .unwrap();
    assert_ne!(status["state"], "ready");

    let raw: Value = client
        .post(format!("{url}/v1/search"))
        .bearer_auth(&r.token)
        .json(&json!({"query":"remains searchable","knowledge_base_id":r.library}))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(raw["hits"][0]["asset_id"], bad["asset_id"]);
    host.abort();
    model_host.abort();
    let _ = host.await;
    let _ = model_host.await;
    s.engine.shutdown().await.unwrap();
}
