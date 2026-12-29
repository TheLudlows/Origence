use crate::fixture_keys::FixtureKeys;
use crate::support::open_service;
use origence::{
    api::{McpHttpConfig, router_with_mcp},
    models::Models,
    service::Service,
    storage::Scope,
};
use reqwest::{RequestBuilder, StatusCode};
use serde_json::{Value, json};
use uuid::Uuid;

const PROTOCOL: &str = "2025-11-25";

pub(crate) struct Peer {
    url: String,
    client: reqwest::Client,
}

impl Peer {
    pub(crate) async fn start(service: Service, config: McpHttpConfig) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/mcp", listener.local_addr().unwrap());
        tokio::spawn(async move {
            axum::serve(listener, router_with_mcp(service, config))
                .await
                .unwrap()
        });
        Self::at(url)
    }

    pub(crate) fn at(url: String) -> Self {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .unwrap();
        Self { url, client }
    }

    pub(crate) fn post(&self, message: Value) -> RequestBuilder {
        self.client
            .post(&self.url)
            .header("Accept", "application/json, text/event-stream")
            .header("MCP-Protocol-Version", PROTOCOL)
            .json(&message)
    }

    pub(crate) async fn call(
        &self,
        token: &str,
        workspace: Option<Uuid>,
        tool: &str,
        args: Value,
    ) -> Result<Value, Value> {
        let mut request = self
            .post(rpc("tools/call", json!({"name":tool,"arguments":args})))
            .bearer_auth(token);
        if let Some(id) = workspace {
            request = request.header("X-Origence-Workspace", id.to_string());
        }
        let response = request.send().await.unwrap();
        if response.status() == StatusCode::UNAUTHORIZED {
            assert_eq!(response.headers()["www-authenticate"], "Bearer");
            return Err(json!({"http_status": 401}));
        }
        if response.status() == StatusCode::FORBIDDEN {
            return Err(json!({"http_status": 403}));
        }
        assert_eq!(response.status(), 200);
        let reply: Value = response.json().await.unwrap();
        if let Some(error) = reply.get("error") {
            return Err(error.clone());
        }
        assert_ne!(reply["result"]["isError"], true);
        Ok(serde_json::from_str(reply["result"]["content"][0]["text"].as_str().unwrap()).unwrap())
    }
}

fn rpc(method: &str, params: Value) -> Value {
    json!({"jsonrpc":"2.0","id":1,"method":method,"params":params})
}

async fn workspace(service: &Service, tenant_id: Uuid) -> Scope {
    let workspace_id = Uuid::new_v4();
    service
        .engine
        .relational()
        .create_workspace(tenant_id, workspace_id, "MCP fixture")
        .await
        .unwrap();
    Scope {
        tenant_id,
        workspace_id,
    }
}

#[tokio::test]
async fn streamable_http_negotiates_and_checks_auth_host_origin_method_and_size() {
    let directory = tempfile::tempdir().unwrap();
    let service = open_service(directory.path(), Models::disabled())
        .await
        .unwrap();
    let scope = workspace(&service, Uuid::new_v4()).await;
    let key = service
        .engine
        .relational()
        .seed_workspace_key(scope)
        .await
        .unwrap();
    let peer = Peer::start(
        service,
        McpHttpConfig::with_public_origin("https://mcp.example.test:8443").unwrap(),
    )
    .await;
    assert!(McpHttpConfig::with_public_origin("http://mcp.example.test").is_err());
    assert!(McpHttpConfig::with_public_origin("https://mcp.example.test/mcp").is_err());
    let initialize = rpc(
        "initialize",
        json!({"protocolVersion":PROTOCOL,"capabilities":{},"clientInfo":{"name":"fixture","version":"1"}}),
    );
    let missing = peer.post(initialize.clone()).send().await.unwrap();
    assert_eq!(missing.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(missing.headers()["www-authenticate"], "Bearer");
    let request = || peer.post(initialize.clone()).bearer_auth(&key.token);
    assert_eq!(
        request()
            .header("Host", "unexpected.example")
            .send()
            .await
            .unwrap()
            .status(),
        403
    );
    assert_eq!(
        request()
            .header("Origin", "https://unexpected.example")
            .send()
            .await
            .unwrap()
            .status(),
        403
    );
    assert_eq!(
        request()
            .header("X-Origence-Workspace", Uuid::new_v4().to_string())
            .send()
            .await
            .unwrap()
            .status(),
        403
    );
    let init = request()
        .header("Host", "mcp.example.test:8443")
        .header("Origin", "https://mcp.example.test:8443")
        .send()
        .await
        .unwrap();
    assert_eq!(init.status(), 200);
    assert!(!init.headers().contains_key("mcp-session-id"));
    assert_eq!(init.headers()["cache-control"], "no-store");
    assert_eq!(
        init.json::<Value>().await.unwrap()["result"]["protocolVersion"],
        PROTOCOL
    );
    let ack = peer
        .post(json!({"jsonrpc":"2.0","method":"notifications/initialized"}))
        .bearer_auth(&key.token)
        .send()
        .await
        .unwrap();
    assert_eq!(ack.status(), 202);
    for method in [reqwest::Method::GET, reqwest::Method::DELETE] {
        let response = peer.client.request(method, &peer.url).send().await.unwrap();
        assert_eq!(response.status(), 405);
        assert_eq!(response.headers()["allow"], "POST");
    }
    let large = request()
        .body(vec![b' '; 1024 * 1024 + 1])
        .send()
        .await
        .unwrap();
    assert_eq!(large.status(), 413);
    let tools: Value = peer
        .post(rpc("tools/list", json!({})))
        .bearer_auth(&key.token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    for tool in [
        "context_session",
        "context_search",
        "context_memory_retain",
        "context_memory_recall",
        "context_get",
        "recall",
    ] {
        assert!(
            tools["result"]["tools"]
                .as_array()
                .unwrap()
                .iter()
                .any(|entry| entry["name"] == tool)
        );
    }
}

#[tokio::test]
async fn private_memory_tools_use_only_the_authenticated_member_and_current_version() {
    use std::collections::BTreeSet;

    let directory = tempfile::tempdir().unwrap();
    #[cfg(feature = "embedded-anyseek")]
    let service = Service::open_embedded(directory.path(), Models::disabled())
        .await
        .unwrap();
    #[cfg(not(feature = "embedded-anyseek"))]
    let service = open_service(directory.path(), Models::disabled())
        .await
        .unwrap();
    let scope = workspace(&service, Uuid::new_v4()).await;
    let foreign = workspace(&service, scope.tenant_id).await;
    let store = service.engine.relational();
    let owner = store.seed_workspace_key(scope).await.unwrap();
    let member = store.seed_workspace_key(scope).await.unwrap();
    let outsider = store.seed_workspace_key(foreign).await.unwrap();
    let peer = Peer::start(service.clone(), McpHttpConfig::default()).await;

    let save = "context_private_memory_save";
    let recall = "recall";
    let listing: Value = peer
        .post(rpc("tools/list", json!({})))
        .bearer_auth(&owner.token)
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    for (name, properties, required) in [
        (
            save,
            &["content", "expected_version", "idempotency_key", "identity"][..],
            &["content", "expected_version", "idempotency_key", "identity"][..],
        ),
        (
            "context_memory_recall",
            &["as_of_ms", "identity", "version"][..],
            &["identity"][..],
        ),
    ] {
        let schema = &listing["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["name"] == name)
            .unwrap()["inputSchema"];
        assert_eq!(schema["additionalProperties"], false);
        assert_eq!(
            schema["properties"]
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect::<BTreeSet<_>>(),
            properties.iter().copied().collect()
        );
        assert_eq!(
            schema["required"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap())
                .collect::<BTreeSet<_>>(),
            required.iter().copied().collect()
        );
    }

    let archive_schema = listing["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["name"] == "context_turn_archive")
        .unwrap();
    // The existing transport returns JSON in text content. Only input is advertised.
    assert!(archive_schema.get("outputSchema").is_none());
    let defs = &archive_schema["inputSchema"]["$defs"];
    let choices = defs["PrivateReference"]["oneOf"].as_array().unwrap();
    assert_eq!(choices.len(), 3);
    for (kind, fields) in [
        ("authored_memory", &["kind", "memory_id", "version"][..]),
        (
            "long_term_memory",
            &["kind", "memory_id", "version", "as_of_ms"][..],
        ),
        ("session_turn", &["kind", "session_id", "turn_id"][..]),
    ] {
        let schema = choices
            .iter()
            .find(|s| s["properties"]["kind"]["const"] == kind)
            .unwrap();
        assert_eq!(schema["additionalProperties"], false);
        assert_eq!(
            schema["required"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| s.as_str().unwrap())
                .collect::<BTreeSet<_>>(),
            fields.iter().copied().collect()
        );
    }

    let question = json!({
        "query":"When is the Atlas briefing?",
        "routes":[{"route":"memory","limit":1}]
    });
    let create = json!({
        "idempotency_key":"atlas-v1", "expected_version":0,
        "identity":{"subject":{"kind":"service","stable_id":"atlas"},"predicate":"briefing.time"},
        "content":"Atlas briefing is in the morning."
    });
    let mut foreign_owner = create.clone();
    foreign_owner["workspace_id"] = json!(foreign.workspace_id);
    let mut inferred_owner = create.clone();
    inferred_owner["identity"]["subject"]["key_id"] = json!(member.key_id);
    let mut incomplete = create.clone();
    incomplete
        .as_object_mut()
        .unwrap()
        .remove("expected_version");
    for (tool, invalid) in [
        (save, foreign_owner),
        (save, inferred_owner),
        (save, incomplete),
        ("context_memory_recall", json!({"query":"Atlas briefing"})),
        (
            recall,
            json!({"query":"Atlas briefing","owner_logical_key_id":owner.key_id}),
        ),
    ] {
        let error = peer
            .call(&owner.token, None, tool, invalid)
            .await
            .unwrap_err();
        assert_eq!(error["code"], -32602, "{error}");
    }

    let receipt = peer
        .call(&owner.token, None, save, create.clone())
        .await
        .unwrap();
    assert_eq!(receipt["version"], 1);
    let found = peer
        .call(&owner.token, None, recall, question.clone())
        .await
        .unwrap();
    assert_eq!(found["items"].as_array().unwrap().len(), 1);
    assert_eq!(
        found["items"][0]["provenance"],
        json!({"type":"authored_memory","memory_id":receipt["memory_id"],"version":1})
    );
    assert_eq!(found["items"][0]["content"], create["content"]);
    for key in [&member, &outsider] {
        let result = peer
            .call(&key.token, None, recall, question.clone())
            .await
            .unwrap();
        assert_eq!(result["items"], json!([]));
    }
    assert_eq!(
        peer.call(
            &owner.token,
            Some(foreign.workspace_id),
            recall,
            question.clone()
        )
        .await
        .unwrap_err(),
        json!({"http_status":403})
    );
    let other_receipt = peer
        .call(&member.token, None, save, create.clone())
        .await
        .unwrap();
    assert_ne!(other_receipt["memory_id"], receipt["memory_id"]);

    for (tool, field) in [("context_search", "hits"), ("context_resolve", "sources")] {
        let ordinary = peer
            .call(&owner.token, None, tool, json!({"query":"Atlas briefing"}))
            .await
            .unwrap();
        assert_eq!(ordinary[field], json!([]), "{tool}");
    }
    let daily_query = json!({"query":"Atlas briefing"});
    let daily = peer
        .call(&owner.token, None, "recall", daily_query.clone())
        .await
        .unwrap();
    assert_eq!(daily["items"].as_array().unwrap().len(), 1);
    assert_eq!(daily["items"][0]["content"], create["content"]);
    assert_eq!(
        daily["items"][0]["provenance"],
        json!({
            "type":"authored_memory","memory_id":receipt["memory_id"],"version":1
        })
    );

    let auth = service.auth(&owner.token).await.unwrap();
    let library = service
        .evidence_bundle(&auth, serde_json::from_value(daily_query.clone()).unwrap())
        .await
        .unwrap();
    assert_eq!(serde_json::to_value(library.items).unwrap(), daily["items"]);

    for (key, expected) in [
        (&member, Some(&other_receipt["memory_id"])),
        (&outsider, None),
    ] {
        let own = peer
            .call(&key.token, None, "recall", daily_query.clone())
            .await
            .unwrap();
        let items = own["items"].as_array().unwrap();
        assert_eq!(items.len(), usize::from(expected.is_some()));
        assert_eq!(
            items.first().map(|item| &item["provenance"]["memory_id"]),
            expected,
        );
    }
    for scoped in [
        json!({"query":"Atlas briefing","routes":[{"route":"knowledge"}]}),
        json!({"query":"Atlas briefing","as_of_ms":0}),
        json!({"query":"Atlas briefing","budget":1}),
    ] {
        let result = peer
            .call(&owner.token, None, "recall", scoped)
            .await
            .unwrap();
        assert_eq!(result["items"], json!([]));
        assert_eq!(result["rendered_context"], "");
    }

    let replacement = store
        .rotate_workspace_key(scope, owner.key_id)
        .await
        .unwrap();
    assert_eq!(
        peer.call(&owner.token, None, recall, question.clone())
            .await
            .unwrap_err(),
        json!({"http_status":401})
    );
    let token = &replacement.token;
    assert_eq!(
        peer.call(token, None, save, create.clone()).await.unwrap(),
        receipt
    );
    let mut update = create;
    update["content"] = json!("Atlas briefing is in the afternoon.");
    let changed_key = peer
        .call(token, None, save, update.clone())
        .await
        .unwrap_err();
    assert!(
        changed_key["message"]
            .as_str()
            .unwrap()
            .starts_with("VERSION_OR_IDEMPOTENCY_CONFLICT:")
    );
    update["idempotency_key"] = json!("atlas-v2");
    let stale_version = peer
        .call(token, None, save, update.clone())
        .await
        .unwrap_err();
    assert!(
        stale_version["message"]
            .as_str()
            .unwrap()
            .starts_with("VERSION_OR_IDEMPOTENCY_CONFLICT:")
    );
    update["expected_version"] = json!(1);
    let corrected = peer.call(token, None, save, update.clone()).await.unwrap();
    assert_eq!(
        corrected,
        json!({"memory_id":receipt["memory_id"],"version":2})
    );
    let recalled = peer
        .call(token, None, recall, question.clone())
        .await
        .unwrap();
    assert_eq!(
        recalled["items"][0]["provenance"],
        json!({"type":"authored_memory","memory_id":receipt["memory_id"],"version":2})
    );
    assert_eq!(recalled["items"][0]["content"], update["content"]);
    peer.call(token, None, save, json!({
        "idempotency_key":"atlas-distractor", "expected_version":0,
        "identity":{"subject":{"kind":"service","stable_id":"atlas-distractor"},"predicate":"briefing.time"},
        "content":"Atlas briefing extra"
    })).await.unwrap();
    let exact_daily = json!({
        "query":"Atlas briefing extra",
        "routes":[{"route":"memory","limit":1}],
        "memory_identity":update["identity"],
    });
    let latest = peer
        .call(token, None, "recall", exact_daily.clone())
        .await
        .unwrap();
    assert_eq!(latest["items"].as_array().unwrap().len(), 1);
    assert_eq!(latest["items"][0]["content"], update["content"]);
    assert_eq!(
        latest["items"][0]["provenance"],
        json!({
            "type":"authored_memory","memory_id":receipt["memory_id"],"version":2
        })
    );
    assert!(
        !latest["rendered_context"]
            .as_str()
            .unwrap()
            .contains("morning")
    );

    let memory_url = format!(
        "{}/v1/memories/private/{}",
        peer.url.trim_end_matches("/mcp"),
        receipt["memory_id"].as_str().unwrap(),
    );
    let fixed: Value = peer
        .client
        .get(&memory_url)
        .query(&[("version", 1)])
        .bearer_auth(token)
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(fixed["version"], 1);
    assert_eq!(fixed["content"], "Atlas briefing is in the morning.");
    assert_eq!(
        peer.client
            .get(&memory_url)
            .query(&[("version", 1)])
            .bearer_auth(&member.token)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_FOUND,
    );
    let reference = json!({"kind":"authored_memory","memory_id":receipt["memory_id"],"version":1});
    let use_memory = |id: Uuid, reference: &Value| json!({"turn":{"turn_id":id, "question":"Earlier schedule?", "answer":"Morning.", "used_evidence":[reference]}});
    let observed = Uuid::new_v4();
    let input = use_memory(observed, &reference);
    let archive = "context_turn_archive";
    for rejected in [&member, &outsider] {
        let err = peer
            .call(&rejected.token, None, archive, input.clone())
            .await
            .unwrap_err();
        assert_eq!(err["message"], "NOT_FOUND: resource not found");
    }
    let mut invalid = reference.clone();
    invalid["version"] = json!(3);
    assert_eq!(
        peer.call(token, None, archive, use_memory(observed, &invalid))
            .await
            .unwrap_err()["message"],
        "NOT_FOUND: resource not found"
    );
    invalid["source_event_id"] = json!(Uuid::new_v4());
    assert_eq!(
        peer.call(token, None, archive, use_memory(observed, &invalid))
            .await
            .unwrap_err()["code"],
        -32602
    );
    let archived = peer
        .call(token, None, archive, input.clone())
        .await
        .unwrap();
    let read = |id| peer.call(token, None, "context_turn_get", json!({"turn_id":id}));
    let first = read(observed).await.unwrap();
    assert_eq!(first["used_evidence"][0]["reference"], reference);
    assert_eq!(
        first["used_evidence"][0]["locator"]["content_sha256"],
        origence::storage::hash("Atlas briefing is in the morning.")
    );
    assert!(!first.to_string().contains("afternoon"));
    peer.client
        .delete(&memory_url)
        .header("Idempotency-Key", "atlas-withdraw")
        .bearer_auth(token)
        .json(&json!({"expected_version":2}))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();
    assert_eq!(read(observed).await.unwrap(), first);
    assert_eq!(
        peer.call(token, None, archive, input).await.unwrap(),
        archived
    );
    let err = peer
        .call(token, None, archive, use_memory(Uuid::new_v4(), &reference))
        .await
        .unwrap_err();
    assert_eq!(err["message"], "NOT_FOUND: resource not found");
    let withdrawn = peer.call(token, None, "recall", exact_daily).await.unwrap();
    assert_eq!(withdrawn["items"], json!([]));
    assert_eq!(
        peer.client
            .get(&memory_url)
            .query(&[("version", 1)])
            .bearer_auth(token)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_FOUND,
    );

    let administrator = store.rotate_deployment_admin().await.unwrap();
    service
        .revoke_deployment_workspace_key(&administrator, scope.workspace_id, owner.key_id)
        .await
        .unwrap();
    assert_eq!(
        peer.call(token, None, recall, question.clone())
            .await
            .unwrap_err(),
        json!({"http_status":401})
    );
    assert_eq!(
        peer.call(&member.token, None, recall, question)
            .await
            .unwrap()["items"][0]["provenance"]["memory_id"],
        other_receipt["memory_id"]
    );
    service.engine.shutdown().await.unwrap();
}

#[tokio::test]
async fn memory_tools_use_workspace_permissions_and_publish_cited_conclusions() {
    let content = "Atlas 报销政策，中国，每晚最多报 80 元。";
    let identity = json!({
        "subject":{"kind":"project","stable_id":"Atlas"},
        "predicate":"hotel.limit",
        "context":{"country":"中国","unit":"每晚"}
    });
    let model_result = json!({"facts":[{
        "identity":identity,
        "statement":{"value":"80 元","quote":content,"byte_start":0,"byte_end":content.len()}
    }]});
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let model_url = format!("http://{}", listener.local_addr().unwrap());
    let model_server = tokio::spawn(async move {
        let routes = axum::Router::new().route(
            "/chat/completions",
            axum::routing::post(move || {
                let content = model_result.to_string();
                async move { axum::Json(json!({"choices":[{"message":{"content":content}}]})) }
            }),
        );
        axum::serve(listener, routes).await.unwrap();
    });
    let models = Models::configured(
        model_url,
        "fixture".into(),
        None,
        Some("memory-fixture".into()),
        3,
    )
    .unwrap();
    let directory = tempfile::tempdir().unwrap();
    let service = open_service(directory.path(), models).await.unwrap();
    let scope = workspace(&service, Uuid::new_v4()).await;
    let other = workspace(&service, scope.tenant_id).await;
    let store = service.engine.relational();
    let admin = store.seed_workspace_key(scope).await.unwrap();
    let other_reader = store.seed_workspace_key(other).await.unwrap();
    service
        .register_memory_property(
            &service.auth(&admin.token).await.unwrap(),
            "mcp-retain-property-fixture",
            serde_json::from_value(json!({
                "predicate":"hotel.limit","cardinality":"single","required_context":["country","unit"]
            }))
            .unwrap(),
        )
        .await
        .unwrap();

    let peer = Peer::start(service.clone(), McpHttpConfig::default()).await;
    let input = json!({"idempotency_key":"mcp-retain-fixture","content":content});
    let receipt = peer
        .call(&admin.token, None, "context_memory_retain", input.clone())
        .await
        .unwrap();
    assert_eq!(receipt["state"], "accepted");
    assert_eq!(
        peer.call(&admin.token, None, "context_memory_retain", input)
            .await
            .unwrap(),
        receipt
    );
    assert!(origence::worker::process_next(&service).await.unwrap());

    let recall = json!({"identity":identity});
    let result = peer
        .call(&admin.token, None, "context_memory_recall", recall.clone())
        .await
        .unwrap();
    assert_eq!(result["version"], 1);
    assert_eq!(result["state"], json!({"status":"current","value":"80 元"}));
    assert_eq!(
        result["evidence"][0]["source_event_id"],
        receipt["source_event_id"]
    );
    let error = peer
        .call(&other_reader.token, None, "context_memory_recall", recall)
        .await
        .unwrap_err();
    assert!(error["message"].as_str().unwrap().starts_with("NOT_FOUND:"));
    model_server.abort();
}

#[tokio::test]
async fn streamable_http_reuses_scoped_tools_and_rechecks_live_credentials() {
    let directory = tempfile::tempdir().unwrap();
    let service = open_service(directory.path(), Models::disabled())
        .await
        .unwrap();
    let a = workspace(&service, Uuid::new_v4()).await;
    let b = workspace(&service, a.tenant_id).await;
    let store = service.engine.relational();
    let writer = store.seed_workspace_key(a).await.unwrap();
    let peer = Peer::start(service.clone(), McpHttpConfig::default()).await;
    let auth = service.auth(&writer.token).await.unwrap();
    let receipt = service
        .knowledge(
            &auth,
            "mcp-http-fixture",
            serde_json::from_value(
                json!({"title":"Atlas", "content":"Atlas evidence", "format":"text"}),
            )
            .unwrap(),
        )
        .await
        .unwrap();
    while origence::worker::process_next(&service).await.unwrap() {}
    let asset = &receipt["asset_id"];
    let token = &writer.token;
    let session = peer
        .call(token, None, "context_session", json!({}))
        .await
        .unwrap();
    assert_eq!(session["workspace_id"], a.workspace_id.to_string());
    let session_request = || {
        peer.post(rpc(
            "tools/call",
            json!({"name":"context_session","arguments":{}}),
        ))
        .bearer_auth(token)
    };
    let reply: Value = session_request()
        .header("X-Origence-Workspace", "")
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(reply["result"]["content"][0]["text"].as_str().unwrap())
            .unwrap(),
        session
    );
    assert_eq!(
        session_request()
            .header("X-Origence-Workspace", "invalid-workspace")
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        session_request()
            .header("X-Origence-Workspace", "")
            .header("X-Origence-Workspace", b.workspace_id.to_string())
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );

    let hits = peer
        .call(
            &writer.token,
            None,
            "context_search",
            json!({"query":"Atlas","mode":"keyword"}),
        )
        .await
        .unwrap();
    assert_eq!(hits["hits"][0]["asset_id"], *asset);
    assert_eq!(
        peer.call(
            &writer.token,
            None,
            "context_get",
            json!({"asset_id":asset,"version":1})
        )
        .await
        .unwrap()["content"],
        "Atlas evidence"
    );
    assert!(
        peer.call(
            token,
            Some(b.workspace_id),
            "context_get",
            json!({"asset_id":asset,"version":1})
        )
        .await
        .is_err()
    );

    let turn = Uuid::new_v4();
    peer.call(
        token,
        None,
        "context_turn_archive",
        json!({"turn": {
            "turn_id": turn, "question": "Synthetic question", "answer": "Synthetic answer",
            "used_evidence": [], "evidence_use": "unknown"
        }}),
    )
    .await
    .unwrap();
    let archived = peer
        .call(token, None, "context_turn_get", json!({"turn_id":turn}))
        .await
        .unwrap();
    assert_eq!(archived["answer"], "Synthetic answer");
    assert_eq!(archived["evidence_use"], "unknown");
    assert!(
        peer.call(
            token,
            Some(b.workspace_id),
            "context_turn_get",
            json!({"turn_id":turn})
        )
        .await
        .is_err()
    );
    store.rotate_workspace_key(a, writer.key_id).await.unwrap();
    assert_eq!(
        peer.post(rpc("tools/list", json!({})))
            .bearer_auth(token)
            .send()
            .await
            .unwrap()
            .status(),
        401
    );
}
