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
    async fn start(service: Service, config: McpHttpConfig) -> Self {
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
        "context_bundle",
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
