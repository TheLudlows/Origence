//! Public HTTP acceptance for the scoped graph branch, with real storage and
//! the durable worker. The model fixture supplies only inert two-dimensional
//! embeddings; ordinary text is never treated as an extracted assertion.
use super::{Room, id};
use origence::{
    api::router,
    derived::{
        BuildInput, DerivedCompiler, DerivedKind, DerivedUnit, SetDerivedPolicy, SourceProof,
    },
    error::Result,
    graph::witness::DeclaredOneHop,
    models::Models,
    service::Service,
    types::AuthContext,
    worker,
};
use serde_json::{Value, json};
use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
};
use uuid::Uuid;

#[derive(Default)]
struct FixtureCompiler {
    declaration: DeclaredOneHop,
    identity: Mutex<Option<SourceProof>>,
}

impl DerivedCompiler for FixtureCompiler {
    fn recipe(&self) -> &'static str {
        "graph-http-fixture-v1"
    }
    fn compile<'a>(
        &'a self,
        service: &'a Service,
        auth: &'a AuthContext,
        input: &'a BuildInput,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<DerivedUnit>>> + Send + 'a>> {
        Box::pin(async move {
            let passages = service
                .derived_input_passages(
                    auth,
                    input,
                    input.asset,
                    input.version,
                    input.source_event_id,
                )
                .await?;
            let mut normal = self.declaration.compile(service, auth, input).await?;
            for passage in passages {
                if passage.text.contains("registered as AT-17") {
                    *self.identity.lock().unwrap() = Some(passage.proof);
                }
            }
            let identity = self.identity.lock().unwrap();
            for relation in &mut normal {
                if relation.data["from"]["id"] == "at-17" {
                    let Some(earlier) = identity.as_ref() else {
                        continue;
                    };
                    for group in &mut relation.support_groups {
                        group.push(earlier.clone());
                    }
                }
            }
            Ok(normal)
        })
    }
}

fn assertion(left: (&str, &str), predicate: &str, right: (&str, &str)) -> String {
    format!(
        "@relation {}",
        json!({"from":{"id":left.0,"name":left.1,"kind":"service"},
        "predicate":predicate,"to":{"id":right.0,"name":right.1,"kind":"service"}})
    )
}

async fn save(s: &Service, r: &Room, doc: &str) -> (Uuid, Uuid) {
    let draft = r.approve(s, None, None, doc).await;
    let response = r.publish(s, draft, "graph-fixture").await;
    while worker::process_next(s).await.unwrap() {}
    let status = s.job(&r.auth, id(&response, "job_id")).await.unwrap();
    assert_eq!(status["outcome"], "published", "{status}");
    let published = s
        .read_knowledge_review(&r.auth, draft, None, 0)
        .await
        .unwrap();
    (
        id(&response, "asset_id"),
        id(&published, "published_source_event_id"),
    )
}

async fn request(base: &str, token: &str, path: &str, input: Value, status: u16) -> Value {
    let reply = reqwest::Client::new()
        .post(format!("{base}{path}"))
        .bearer_auth(token)
        .json(&input)
        .send()
        .await
        .unwrap();
    assert_eq!(reply.status().as_u16(), status);
    reply.json().await.unwrap()
}

async fn mcp(base: &str, token: &str, tool: &str, args: Value) -> Value {
    let response=reqwest::Client::new()
        .post(format!("{base}/mcp")).bearer_auth(token)
        .header("Accept","application/json, text/event-stream")
        .header("MCP-Protocol-Version","2025-11-25")
        .json(&json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":tool,"arguments":args}}))
        .send().await.unwrap();
    assert_eq!(response.status(), 200);
    let reply: Value = response.json().await.unwrap();
    assert!(reply.get("error").is_none(), "{reply}");
    assert_ne!(reply["result"]["isError"], true, "{reply}");
    serde_json::from_str(reply["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
}

fn graph_lines(value: &Value) -> Vec<&str> {
    value["rendered_context"]
        .as_str()
        .unwrap()
        .lines()
        .filter(|l| l.starts_with("[relation:"))
        .collect()
}

#[tokio::test]
#[cfg_attr(
    not(feature = "embedded-anyseek"),
    ignore = "requires isolated real AnySeek fixture"
)]
async fn graph_257_actual_http_direction_budget_scope_and_paused_withdrawal() {
    let dir = tempfile::tempdir().unwrap();
    let model = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let model_url = format!("http://{}/v1", model.local_addr().unwrap());
    tokio::spawn(async move {
        axum::serve(
            model,
            axum::Router::new().route(
                "/v1/embeddings",
                axum::routing::post(|| async {
                    axum::Json(json!({"data":[{"embedding":[0.6,0.8]}]}))
                }),
            ),
        )
        .await
        .unwrap();
    });
    let models = Models::configured(
        model_url,
        String::new(),
        Some("graph-fixture".into()),
        None,
        2,
    )
    .unwrap();
    #[cfg(feature = "embedded-anyseek")]
    let service = Service::open_embedded(dir.path(), models).await.unwrap();
    #[cfg(not(feature = "embedded-anyseek"))]
    let service = Service::open_with_anyseek(dir.path(), models, crate::config())
        .await
        .unwrap();
    let service =
        service.with_derived_compiler(DerivedKind::Graph, Arc::new(FixtureCompiler::default()));
    let http = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", http.local_addr().unwrap());
    let app = router(service.clone());
    tokio::spawn(async move {
        axum::serve(http, app).await.unwrap();
    });
    let mut room = Room::create(&service).await;
    let alternate = id(
        &service
            .create_knowledge_base(&room.auth, "graph-alt", "Other graph")
            .await
            .unwrap(),
        "knowledge_base_id",
    );
    let labels = |s: &str| serde_json::from_value(json!({"stage":[s]})).unwrap();
    room.labels = Some(labels("prod"));
    for library in [room.library, alternate] {
        service
            .set_derived_policy(
                &room.admin,
                room.space,
                &format!("graph-policy-{library}"),
                library,
                DerivedKind::Graph,
                SetDerivedPolicy {
                    enabled: true,
                    recipe: "graph-http-fixture-v1".into(),
                    expected_revision: 0,
                },
            )
            .await
            .unwrap();
    }
    let fixture: Value = serde_json::from_str(include_str!("fixtures/graph/one-hop.json")).unwrap();
    let (_, identity_event) = save(
        &service,
        &room,
        fixture["documents"][1]["v1"].as_str().unwrap(),
    )
    .await;
    let edge = assertion(("at-17", "Atlas"), "routes_to", ("birch", "Birch"));
    let hop2 = assertion(("birch", "Birch"), "belongs_to", ("cedar", "Cedar"));
    let paragraph = format!("路由说明\nAtlas routes_to Birch.\n{edge}\n{hop2}");
    let (_, route_event) = save(&service, &room, &paragraph).await;
    let (_, _) = save(
        &service,
        &room,
        fixture["documents"][4]["v1"].as_str().unwrap(),
    )
    .await;
    room.labels = Some(labels("dev"));
    save(
        &service,
        &room,
        &assertion(("another-atlas", "Atlas"), "routes_to", ("dune", "Dune")),
    )
    .await;
    room.labels = Some(labels("prod"));
    let selected = room.library;
    room.library = alternate;
    save(
        &service,
        &room,
        &assertion(("contacts-atlas", "Atlas"), "routes_to", ("echo", "Echo")),
    )
    .await;
    room.library = selected;
    let resolve = |budget: usize| json!({"query":"Atlas","mode":"hybrid","one_hop_graph":true,"applicability_labels":{"stage":["prod"]},"knowledge_base_id":selected,"budget_tokens":budget});
    let bundle = |budget: usize, max: usize| json!({"query":"Atlas","mode":"hybrid","one_hop_graph":true,"applicability_labels":{"stage":["prod"]},"knowledge_base_id":selected,"budget":budget,"routes":[{"route":"knowledge","limit":20,"max_bytes":max}]});
    let disabled = id(
        &service
            .create_knowledge_base(&room.auth, "graph-disabled", "Raw only")
            .await
            .unwrap(),
        "knowledge_base_id",
    );
    service
        .set_derived_policy(
            &room.admin,
            room.space,
            "disable-raw-graph",
            disabled,
            DerivedKind::Graph,
            SetDerivedPolicy {
                enabled: false,
                recipe: String::new(),
                expected_revision: 0,
            },
        )
        .await
        .unwrap();
    room.library = disabled;
    save(
        &service,
        &room,
        &assertion(("raw-atlas", "Atlas"), "routes_to", ("ivy", "Ivy")),
    )
    .await;
    room.library = selected;
    let mut raw_only = bundle(8192, 8192);
    raw_only["knowledge_base_id"] = json!(disabled);
    let no_graph = request(&base, &room.token, "/v1/context", raw_only, 200).await;
    assert!(graph_lines(&no_graph).is_empty());
    assert!(
        no_graph["rendered_context"]
            .as_str()
            .unwrap()
            .contains("Ivy")
    );
    let r = request(&base, &room.token, "/v1/resolve", resolve(8192), 200).await;
    let r_line = graph_lines(&r);
    assert_eq!(r_line.len(), 1, "{r}");
    let witness: Value = serde_json::from_str(r_line[0].split_once("] ").unwrap().1).unwrap();
    assert_eq!(witness["edge"]["from"]["id"], "at-17");
    assert_eq!(witness["edge"]["predicate"], "routes_to");
    assert_eq!(witness["edge"]["to"]["id"], "birch");
    assert_eq!(witness["sources"].as_array().unwrap().len(), 2);
    for pair in witness["sources"].as_array().unwrap() {
        let proof = &pair[0];
        let quote = pair[1].as_str().unwrap();
        let event = id(proof, "source_event_id");
        let text = if event == route_event {
            &paragraph[..]
        } else {
            assert_eq!(event, identity_event);
            fixture["documents"][1]["v1"].as_str().unwrap()
        };
        // Locator points into the stable original; full chunk and excerpt hashes agree.
        assert_eq!(proof["version"], 1);
        assert!(proof["locator"].is_object());
        assert_eq!(
            &text[proof["start"].as_u64().unwrap() as usize
                ..proof["end"].as_u64().unwrap() as usize],
            quote
        );
        assert_eq!(proof["excerpt_digest"], origence::storage::hash(quote));
    }
    let b = request(&base, &room.token, "/v1/context", bundle(8192, 8192), 200).await;
    assert_eq!(graph_lines(&b).len(), 1, "{b}");
    assert!(
        b["rendered_context"]
            .as_str()
            .unwrap()
            .contains("registered as AT-17")
    );
    let relation = b["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["provenance"]["type"] == "one_hop_relation")
        .unwrap();
    assert_eq!(relation["provenance"]["edge"]["to"]["id"], "birch");
    assert_eq!(
        relation["provenance"]["sources"].as_array().unwrap().len(),
        2
    );
    for (tool, mut input, body) in [
        ("context_resolve", resolve(8192), &r),
        ("recall", bundle(8192, 8192), &b),
    ] {
        let same = mcp(&base, &room.token, tool, input.clone()).await;
        assert_eq!(same["rendered_context"], body["rendered_context"]);
        input.as_object_mut().unwrap().remove("one_hop_graph");
        assert!(graph_lines(&mcp(&base, &room.token, tool, input).await).is_empty());
    }
    let r_bytes = r_line[0].len() + 2;
    let b_bytes = b["rendered_context"]
        .as_str()
        .unwrap()
        .split_once("\n\n")
        .unwrap()
        .0
        .len()
        + 2;
    for (route, input) in [
        ("/v1/resolve", resolve(r_bytes - 1)),
        ("/v1/context", bundle(b_bytes - 1, 8192)),
        ("/v1/context", bundle(8192, b_bytes - 1)),
    ] {
        let too_short = request(&base, &room.token, route, input, 200).await;
        assert!(graph_lines(&too_short).is_empty(), "{too_short}");
        assert!(
            !too_short["sources"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|s| s["type"] == "one_hop_relation")
        );
        assert!(
            !too_short["items"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|i| i["provenance"]["type"] == "one_hop_relation")
        );
    }
    assert_eq!(
        graph_lines(&request(&base, &room.token, "/v1/resolve", resolve(r_bytes), 200).await).len(),
        1
    );
    assert_eq!(
        graph_lines(
            &request(
                &base,
                &room.token,
                "/v1/context",
                bundle(b_bytes, b_bytes),
                200
            )
            .await
        )
        .len(),
        1
    );
    for (route, mut input) in [
        ("/v1/resolve", resolve(8192)),
        ("/v1/context", bundle(8192, 8192)),
    ] {
        input.as_object_mut().unwrap().remove("knowledge_base_id");
        assert!(graph_lines(&request(&base, &room.token, route, input, 200).await).is_empty());
    }
    for (route, mut input) in [
        ("/v1/resolve", resolve(8192)),
        ("/v1/context", bundle(8192, 8192)),
    ] {
        input.as_object_mut().unwrap().remove("one_hop_graph");
        let omitted = request(&base, &room.token, route, input.clone(), 200).await;
        assert!(graph_lines(&omitted).is_empty());
        input["one_hop_graph"] = json!(false);
        let off = request(&base, &room.token, route, input, 200).await;
        assert_eq!(omitted["rendered_context"], off["rendered_context"]);
    }
    room.labels = Some(labels("prod"));
    let (_, namesake) = save(
        &service,
        &room,
        &assertion(("prod-namesake", "Atlas"), "routes_to", ("other", "Other")),
    )
    .await;
    assert!(
        graph_lines(&request(&base, &room.token, "/v1/resolve", resolve(8192), 200).await)
            .is_empty()
    );
    service
        .delete(&room.auth, "withdraw-namesake", namesake, "event")
        .await
        .unwrap();
    assert_eq!(
        graph_lines(&request(&base, &room.token, "/v1/resolve", resolve(8192), 200).await).len(),
        1
    );
    // The queue is not running; withdrawing only one proof is enough.
    service
        .delete(&room.auth, "withdraw-identity", identity_event, "event")
        .await
        .unwrap();
    for (route, input) in [
        ("/v1/resolve", resolve(8192)),
        ("/v1/context", bundle(8192, 8192)),
    ] {
        let reply = request(&base, &room.token, route, input, 200).await;
        assert!(graph_lines(&reply).is_empty(), "{reply}");
        assert!(
            reply["rendered_context"]
                .as_str()
                .unwrap()
                .contains("Atlas routes_to Birch.")
        );
    }
    let foreign = Room::create(&service).await;
    request(&base, &foreign.token, "/v1/resolve", resolve(8192), 404).await;
    request(
        &base,
        &foreign.token,
        "/v1/context",
        bundle(8192, 8192),
        404,
    )
    .await;
}
