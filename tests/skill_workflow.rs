//! Actual standalone CLI against loopback HTTP and a fresh SQLite authority.
mod support;
use origence::{
    client::HostClient,
    models::Models,
    storage::{Scope, sqlite_db},
};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use uuid::Uuid;

async fn cli(base: &str, key: &str, args: &[&str], success: bool) -> Value {
    let output = tokio::process::Command::new(env!("CARGO_BIN_EXE_origence-skill"))
        .arg("--server-url")
        .arg(base)
        .args(args)
        .env("OC_API_KEY", key)
        .output()
        .await
        .unwrap();
    assert_eq!(
        output.status.success(),
        success,
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    if success {
        serde_json::from_slice(&output.stdout).unwrap()
    } else {
        Value::Null
    }
}

#[tokio::test]
async fn cli_pinned_asset_edit_review_publish_and_withdraw() {
    let dir = tempfile::tempdir().unwrap();
    let service = support::open_archive_service(dir.path(), Models::disabled()).await;
    let store = service.engine.relational();
    let scope = Scope {
        tenant_id: Uuid::new_v4(),
        workspace_id: Uuid::new_v4(),
    };
    let writer = store
        .create_key_workspace(scope, "synthetic skill CLI")
        .await
        .unwrap();
    let foreign_scope = Scope {
        workspace_id: Uuid::new_v4(),
        ..scope
    };
    let other = store
        .create_key_workspace(foreign_scope, "foreign workspace")
        .await
        .unwrap();
    let administrator = store.rotate_deployment_admin().await.unwrap();
    let peer = service
        .issue_deployment_workspace_key(&administrator, scope.workspace_id)
        .await
        .unwrap();
    let peer = peer["token"].as_str().unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let app =
        origence::api::router_with_mcp(service.clone(), origence::api::McpHttpConfig::default());
    let host = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let writer_client = HostClient::new(&base, writer.token.clone()).unwrap();
    let admin_client = HostClient::new(&base, administrator.clone()).unwrap();
    let peer_client = HostClient::new(&base, peer.to_owned()).unwrap();
    let foreign_client = HostClient::new(&base, other.token.clone()).unwrap();
    let transport = reqwest::Client::new();
    let mcp_discover = async |token: &str, args: &Value| {
        let response: Value = transport
            .post(format!("{base}/mcp"))
            .bearer_auth(token)
            .header("Accept", "application/json, text/event-stream")
            .header("MCP-Protocol-Version", "2025-11-25")
            .json(&json!({"jsonrpc":"2.0","id":1,"method":"tools/call",
                "params":{"name":"context_skill_discover","arguments":args}}))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        if let Some(error) = response.get("error") {
            return Err(error.clone());
        }
        assert_ne!(response["result"]["isError"], true);
        Ok(serde_json::from_str::<Value>(
            response["result"]["content"][0]["text"].as_str().unwrap(),
        )
        .unwrap())
    };

    let first = writer_client
        .call(
            Method::POST,
            "/v1/knowledge",
            Some(&json!({
                "title":"Fixture guide","content":"PRIVATE original evidence","format":"text"
            })),
            Some("guide-v1"),
        )
        .await
        .unwrap();
    while origence::worker::process_next(&service).await.unwrap() {}
    let asset = first["asset_id"].as_str().unwrap();
    let source = cli(&base, &writer.token, &["asset-source", asset, "1"], true).await;
    cli(&base, &other.token, &["asset-source", asset, "1"], false).await;
    writer_client
        .call(
            Method::POST,
            "/v1/knowledge",
            Some(&json!({
                "asset_id":asset,"expected_version":1,"title":"Updated guide",
                "content":"Updated evidence after the original version.","format":"text"
            })),
            Some("guide-v2"),
        )
        .await
        .unwrap();
    while origence::worker::process_next(&service).await.unwrap() {}
    assert_eq!(
        source,
        cli(&base, &writer.token, &["asset-source", asset, "1"], true).await
    );
    assert_ne!(
        source,
        cli(&base, &writer.token, &["asset-source", asset, "2"], true).await
    );
    let discover = "/v1/skills/discover";
    let named = json!({"query":"SYNTHETIC-CHECK","limit":1});
    let candidate = Uuid::new_v4().to_string();
    let skill = Uuid::from_u128(1).to_string();
    let selection_path = dir.path().join("selection.json");
    let input = selection_path.to_str().unwrap();
    let mut selection = json!({"source":source,"name":"synthetic-check","description":"Verify outputs","steps":"Check outputs independently.","selected_basis":"Redacted synthetic observation","disclosure_confirmed":false,"private_notes":"PRIVATE support"});
    tokio::fs::write(&selection_path, selection.to_string())
        .await
        .unwrap();
    cli(
        &base,
        &writer.token,
        &[
            "save",
            &candidate,
            "--expected-revision",
            "0",
            "--input",
            input,
        ],
        false,
    )
    .await;
    selection["disclosure_confirmed"] = json!(true);
    tokio::fs::write(&selection_path, selection.to_string())
        .await
        .unwrap();
    for _ in 0..2 {
        assert_eq!(
            cli(
                &base,
                &writer.token,
                &[
                    "save",
                    &candidate,
                    "--expected-revision",
                    "0",
                    "--input",
                    input
                ],
                true
            )
            .await["revision"],
            1
        );
    }
    assert_eq!(
        peer_client
            .call(Method::POST, discover, Some(&named), None)
            .await
            .unwrap()["hits"],
        json!([])
    );
    assert_eq!(
        mcp_discover(&writer.token, &named).await.unwrap()["hits"],
        json!([])
    );
    cli(&base, &other.token, &["candidate", &candidate], false).await;
    cli(&base, &writer.token, &["package", &skill, "1"], false).await;
    let tenant = scope.tenant_id.to_string();
    let workspace = scope.workspace_id.to_string();
    let review = Uuid::new_v4().to_string();
    let submit = |review: &str, revision: &str, version: &str| {
        vec![
            "submit".to_string(),
            candidate.clone(),
            review.into(),
            "--revision".into(),
            revision.into(),
            "--tenant-id".into(),
            tenant.clone(),
            "--workspace-id".into(),
            workspace.clone(),
            "--skill-id".into(),
            skill.clone(),
            "--version".into(),
            version.into(),
        ]
    };
    let args = submit(&review, "1", "1");
    let packet = cli(
        &base,
        &writer.token,
        &args.iter().map(String::as_str).collect::<Vec<_>>(),
        true,
    )
    .await;
    assert!(!packet.to_string().contains("PRIVATE"));
    assert!(!packet.to_string().contains(asset));
    let digest = packet["digest"].as_str().unwrap();
    cli(&base, &writer.token, &["publish", &review, digest], false).await;
    let review_path =
        |id: &str| format!("/admin/deployment/workspaces/{workspace}/skill-reviews/{id}");
    let displayed = admin_client
        .call(Method::GET, &review_path(&review), None, None)
        .await
        .unwrap();
    assert_eq!(displayed["packet"], packet);
    admin_client
        .call(
            Method::POST,
            &format!("{}/decision", review_path(&review)),
            Some(&json!({"digest":digest,"approve":true})),
            None,
        )
        .await
        .unwrap();
    selection["selected_basis"] = json!("Changed redacted observation");
    tokio::fs::write(&selection_path, selection.to_string())
        .await
        .unwrap();
    assert_eq!(
        cli(
            &base,
            &writer.token,
            &[
                "save",
                &candidate,
                "--expected-revision",
                "1",
                "--input",
                input
            ],
            true
        )
        .await["revision"],
        2
    );
    cli(&base, &writer.token, &["publish", &review, digest], false).await;
    let review2 = Uuid::new_v4().to_string();
    let args = submit(&review2, "2", "1");
    let packet = cli(
        &base,
        &writer.token,
        &args.iter().map(String::as_str).collect::<Vec<_>>(),
        true,
    )
    .await;
    let digest = packet["digest"].as_str().unwrap();
    admin_client
        .call(
            Method::POST,
            &format!("{}/decision", review_path(&review2)),
            Some(&json!({"digest":digest,"approve":true})),
            None,
        )
        .await
        .unwrap();
    let package = cli(&base, &writer.token, &["publish", &review2, digest], true).await;
    assert!(!package.to_string().contains("observation"));
    cli(&base, &writer.token, &["package", &skill, "1"], true).await;
    selection["steps"] = json!("Check the current policy and record the exact version.");
    tokio::fs::write(&selection_path, selection.to_string())
        .await
        .unwrap();
    cli(
        &base,
        &writer.token,
        &[
            "save",
            &candidate,
            "--expected-revision",
            "2",
            "--input",
            input,
        ],
        true,
    )
    .await;
    let review3 = Uuid::new_v4().to_string();
    let args = submit(&review3, "3", "2");
    let packet = cli(
        &base,
        &writer.token,
        &args.iter().map(String::as_str).collect::<Vec<_>>(),
        true,
    )
    .await;
    let digest = packet["digest"].as_str().unwrap();
    admin_client
        .call(
            Method::POST,
            &format!("{}/decision", review_path(&review3)),
            Some(&json!({"digest":digest,"approve":true})),
            None,
        )
        .await
        .unwrap();
    cli(&base, &writer.token, &["publish", &review3, digest], true).await;

    let named_result = peer_client
        .call(Method::POST, discover, Some(&named), None)
        .await
        .unwrap();
    let download = format!("/v1/skills/{skill}/versions/2/package");
    assert_eq!(
        named_result,
        json!({
            "hits":[{
                "skill_id":skill,"version":2,"name":"synthetic-check","description":"Verify outputs",
                "exact_name":true,"matched_terms":["check","synthetic"],"download_path":download,
            }],
            "scan_exhausted":false
        })
    );
    assert_eq!(mcp_discover(peer, &named).await.unwrap(), named_result);
    assert_eq!(
        mcp_discover(&other.token, &named).await.unwrap()["hits"],
        json!([])
    );
    let unknown = json!({"query":"synthetic-check","workspace_id":scope.workspace_id});
    assert_eq!(
        mcp_discover(peer, &unknown).await.unwrap_err()["code"],
        -32602
    );
    let invalid_limit = json!({"query":"synthetic-check","limit":0});
    let error = mcp_discover(peer, &invalid_limit).await.unwrap_err();
    assert!(
        error["message"]
            .as_str()
            .unwrap()
            .starts_with("INVALID_ARGUMENT:")
    );
    let task = json!({"query":"Please verify outputs before reporting"});
    let task_result = peer_client
        .call(Method::POST, discover, Some(&task), None)
        .await
        .unwrap();
    let first_hit = &task_result["hits"][0];
    assert_eq!(first_hit["skill_id"], skill);
    assert_eq!(first_hit["exact_name"], false);
    assert_eq!(first_hit["matched_terms"], json!(["outputs", "verify"]));
    let mcp_task_result = mcp_discover(peer, &task).await.unwrap();
    assert_eq!(mcp_task_result, task_result);
    let mcp_download = mcp_task_result["hits"][0]["download_path"]
        .as_str()
        .unwrap();
    let loaded = peer_client
        .call(Method::GET, mcp_download, None, None)
        .await
        .unwrap();
    assert_eq!(loaded["manifest"]["version"], 2);
    assert!(matches!(
        foreign_client
            .call(Method::GET, &download, None, None)
            .await,
        Err(origence::error::AppError::NotFound)
    ));

    // Each command is a new OS process. A newer discovery must not advance
    // the pin, and retries must never serve an old download offline.
    let project = tempfile::tempdir().unwrap();
    let root = project.path().to_str().unwrap();
    let file = project
        .path()
        .join(".agents/skills/synthetic-check/SKILL.md");
    let run = async |url: &str, token: &str, command: &[&str], ok| {
        let mut args = vec!["project", "codex", "--dir", root];
        args.extend_from_slice(command);
        cli(url, token, &args, ok).await
    };
    let v1 = package["digest"].as_str().unwrap();
    let v2 = loaded["digest"].as_str().unwrap();
    let install = ["install", &skill, "1", v1];
    let update = ["install", &skill, "2", v2, "--replace", v1];
    let offline = "http://127.0.0.1:0";
    assert_eq!(run(offline, "", &["list"], true).await, json!({"pins":[]}));
    assert_eq!(
        run(offline, "", &["remove", &skill, v1], true).await,
        json!({"removed":false})
    );
    assert!(project.path().read_dir().unwrap().next().is_none());
    run(&base, &other.token, &install, false).await;
    run(&base, peer, &["install", &skill, "1", v2], false).await;
    assert!(!file.exists());
    let pinned = run(&base, peer, &install, true).await;
    assert_eq!(pinned["installed"]["digest"], v1);
    assert_eq!(run(&base, peer, &install, true).await, pinned);
    assert_eq!(
        cli(
            &base,
            peer,
            &["discover", "SYNTHETIC-CHECK", "--limit", "1"],
            true
        )
        .await,
        named_result
    );
    run(&base, peer, &["refresh"], true).await;
    run(&base, peer, &update[..4], false).await;
    assert_eq!(
        tokio::fs::read_to_string(&file).await.unwrap(),
        package["files"]["SKILL.md"]
    );
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::ExitStatusExt;
        // A one-byte file limit interrupts the first staged write. A limit
        // just large enough for the package interrupts writing pins.json.
        for limit in [1, loaded["files"]["SKILL.md"].as_str().unwrap().len()] {
            let output = tokio::process::Command::new("prlimit")
                .args(["--core=0:0", &format!("--fsize={limit}:{limit}"), "--"])
                .arg(env!("CARGO_BIN_EXE_origence-skill"))
                .args(["--server-url", &base, "project", "codex", "--dir", root])
                .args(update)
                .env("OC_API_KEY", peer)
                .output()
                .await
                .unwrap();
            assert_eq!(output.status.signal(), Some(25), "expected SIGXFSZ");
            assert_eq!(
                run(&base, peer, &["list"], true).await["pins"][0]["digest"],
                v1
            );
            assert_eq!(
                tokio::fs::read_to_string(&file).await.unwrap(),
                package["files"]["SKILL.md"]
            );
        }
        // A fresh process may recover only after obtaining live authorization.
        run("http://127.0.0.1:0", peer, &["refresh"], false).await;
        assert!(!file.exists());
        run(&base, peer, &["refresh"], true).await;
        assert_eq!(
            tokio::fs::read_to_string(&file).await.unwrap(),
            package["files"]["SKILL.md"]
        );
    }
    let changed = run(&base, peer, &update, true).await;
    assert_eq!(changed["installed"]["digest"], v2);
    assert_eq!(run(&base, peer, &update, true).await, changed);
    run(
        &base,
        peer,
        &["install", &skill, "1", v1, "--replace", v1],
        false,
    )
    .await;
    assert_eq!(
        tokio::fs::read_to_string(&file).await.unwrap(),
        loaded["files"]["SKILL.md"]
    );
    for (url, key) in [
        (offline, peer),
        (base.as_str(), other.token.as_str()),
        (&base, "invalid-key"),
    ] {
        run(url, key, &["refresh"], false).await;
        assert!(!file.exists());
        assert_eq!(
            run(offline, "", &["list"], true).await["pins"][0]["digest"],
            v2
        );
        run(&base, peer, &["refresh"], true).await;
        assert_eq!(
            tokio::fs::read_to_string(&file).await.unwrap(),
            loaded["files"]["SKILL.md"]
        );
    }

    // An actual previously authorized key loses access. Retrying install
    // cannot bypass revocation or leave the old copy active.
    let short_lived = service
        .issue_deployment_workspace_key(&administrator, scope.workspace_id)
        .await
        .unwrap();
    let former = short_lived["token"].as_str().unwrap();
    run(&base, former, &["refresh"], true).await;
    let former_id = service.auth(former).await.unwrap().id;
    service
        .revoke_deployment_workspace_key(&administrator, scope.workspace_id, former_id)
        .await
        .unwrap();
    run(&base, former, &update, false).await;
    assert!(!file.exists());
    run(&base, peer, &["refresh"], true).await;
    assert!(file.exists());

    run(offline, "", &["remove", &skill, v2], true).await;
    assert!(!file.exists());
    run(&base, peer, &["refresh"], false).await;
    run(&base, peer, &update[..4], true).await;

    let unrelated = json!({"query":"astronomy observatory"});
    for (client, query) in [(&peer_client, &unrelated), (&foreign_client, &named)] {
        assert_eq!(
            client
                .call(Method::POST, discover, Some(query), None)
                .await
                .unwrap()["hits"],
            json!([])
        );
    }

    let newer_id = Uuid::from_u128(2).to_string();
    let order_query = json!({"query":"synthetic-check","limit":2});
    for version in 1..=64 {
        let review = Uuid::new_v4().to_string();
        let packet = writer_client
            .call(
                Method::POST,
                &format!("/v1/skill-candidates/{candidate}/reviews/{review}"),
                Some(&json!({"revision":3,"basis":"Changed redacted observation","target":{
                    "tenant_id":tenant,"workspace_id":workspace,"skill_id":newer_id,"version":version
                }})),
                None,
            )
            .await
            .unwrap();
        admin_client
            .call(
                Method::POST,
                &format!("{}/decision", review_path(&review)),
                Some(&json!({"digest":packet["digest"],"approve":true})),
                None,
            )
            .await
            .unwrap();
        writer_client
            .call(
                Method::POST,
                &format!("/v1/skill-reviews/{review}/publish"),
                Some(&json!({"digest":packet["digest"]})),
                None,
            )
            .await
            .unwrap();
        if version < 62 {
            continue;
        }
        // The two versions of the smaller ID occupy the last positions at 64 rows.
        // At 65 rows its old version is past the scan boundary, at 66 both are past it.
        let expected = match version {
            62 => vec![(&skill, 2), (&newer_id, 62)],
            63 => vec![(&skill, 2), (&newer_id, 63)],
            _ => vec![(&newer_id, 64)],
        };
        for _ in 0..2 {
            let result = peer_client
                .call(Method::POST, discover, Some(&order_query), None)
                .await
                .unwrap();
            let hits = result["hits"].as_array().unwrap();
            assert_eq!(result["scan_exhausted"], version > 62, "{version}");
            assert_eq!(
                hits.iter()
                    .map(|hit| (
                        hit["skill_id"].as_str().unwrap(),
                        hit["version"].as_u64().unwrap()
                    ))
                    .collect::<Vec<_>>(),
                expected
                    .iter()
                    .map(|(id, v)| (id.as_str(), *v))
                    .collect::<Vec<_>>(),
                "{version}"
            );
        }
    }
    for version in [64, 63] {
        peer_client
            .call(
                Method::DELETE,
                &format!("/v1/skills/{newer_id}/versions/{version}"),
                None,
                None,
            )
            .await
            .unwrap();
    }
    assert_eq!(
        peer_client
            .call(Method::POST, discover, Some(&order_query), None)
            .await
            .unwrap()["scan_exhausted"],
        false
    );

    cli(&base, peer, &["withdraw", &skill, "2"], true).await;
    let remaining = peer_client
        .call(Method::POST, discover, Some(&named), None)
        .await
        .unwrap();
    assert_eq!(remaining["hits"][0]["version"], 1);
    assert_eq!(mcp_discover(peer, &named).await.unwrap(), remaining);

    assert!(matches!(
        peer_client.call(Method::GET, &download, None, None).await,
        Err(origence::error::AppError::NotFound)
    ));
    run(&base, peer, &["refresh"], false).await;
    assert!(!file.exists(), "a withdrawn pin must not fall back to v1");
    run(
        &base,
        peer,
        &["install", &skill, "1", v1, "--replace", v2],
        true,
    )
    .await;
    assert!(file.exists());
    let source_id = first["source_event_id"].as_str().unwrap();
    writer_client
        .call(
            Method::DELETE,
            &format!("/v1/events/{source_id}"),
            Some(&json!({})),
            Some("withdraw-skill-source"),
        )
        .await
        .unwrap();
    assert_eq!(
        peer_client
            .call(Method::POST, discover, Some(&named), None)
            .await
            .unwrap()["hits"],
        json!([])
    );
    assert_eq!(mcp_discover(peer, &named).await.unwrap()["hits"], json!([]));
    assert!(matches!(
        peer_client
            .call(
                Method::GET,
                remaining["hits"][0]["download_path"].as_str().unwrap(),
                None,
                None
            )
            .await,
        Err(origence::error::AppError::NotFound)
    ));
    run(&base, peer, &["refresh"], false).await;
    assert!(!file.exists(), "lost source must disable the managed copy");
    run(offline, "", &["remove", &skill, v2], false).await;
    for removed in [true, false] {
        assert_eq!(
            run(offline, "", &["remove", &skill, v1], true).await["removed"],
            removed
        );
    }
    cli(&base, &writer.token, &["withdraw", &skill, "1"], true).await;
    cli(&base, &writer.token, &["package", &skill, "1"], false).await;
    host.abort();
    service.engine.shutdown().await.unwrap();
}

#[tokio::test]
async fn single_workspace_key_submits_and_only_administrator_decides() {
    let dir = tempfile::tempdir().unwrap();
    let service = support::open_service(dir.path(), Models::disabled())
        .await
        .unwrap();
    let store = service.engine.relational();
    let tenant = Uuid::new_v4();
    let scope = Scope {
        tenant_id: tenant,
        workspace_id: Uuid::new_v4(),
    };
    let foreign = Scope {
        workspace_id: Uuid::new_v4(),
        ..scope
    };
    let key = store
        .create_key_workspace(scope, "Skill workspace")
        .await
        .unwrap();
    let foreign_key = store
        .create_key_workspace(foreign, "Other workspace")
        .await
        .unwrap();
    let old_admin = store.rotate_deployment_admin().await.unwrap();
    let owner = service.auth(&key.token).await.unwrap();
    let session = service.private_session(&owner).await.unwrap();
    let session = serde_json::from_value(session["session_id"].clone()).unwrap();
    let turn = Uuid::new_v4();
    let question = "syntheticreviewproofneedle";
    service.archive_turn(&owner, "skill-private-source", session, serde_json::from_value(json!({
        "turn_id":turn,"question":question,"answer":"PRIVATE source answer","used_evidence":[]
    })).unwrap()).await.unwrap();
    let prepared = service
        .evidence_bundle(
            &owner,
            serde_json::from_value(json!({
                "query":question,"routes":[{"route":"session","limit":1}]
            }))
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        serde_json::to_value(prepared).unwrap()["items"][0]["provenance"]["turn_id"],
        json!(turn)
    );
    let public = service.knowledge(&owner, "skill-public-source", serde_json::from_value(json!({
        "title":"Review guide","content":"Check one synthetic result independently.","format":"text"
    })).unwrap()).await.unwrap();
    while origence::worker::process_next(&service).await.unwrap() {}
    let evidence = service
        .get(
            &owner,
            serde_json::from_value(public["asset_id"].clone()).unwrap(),
            Some(1),
        )
        .await
        .unwrap();
    let lesson = service.retain_long_term_memory(&owner, "skill-private-lesson", serde_json::from_value(json!({
        "experience": {
            "statement":"PRIVATE confirmation procedure", "conditions":["synthetic review"],
            "why":"PRIVATE rationale", "basis":{"kind":"asset_version", "asset_id":public["asset_id"],
                "version":1,"content_sha256":evidence["content_hash"]}
        }
    })).unwrap()).await.unwrap();
    while origence::worker::process_next(&service).await.unwrap() {}
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let app = origence::api::router(service.clone());
    let host = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let client = reqwest::Client::new();
    let request = async |method, path: &str, token: &str, body: Option<&Value>| {
        let mut req = client
            .request(method, format!("{base}{path}"))
            .bearer_auth(token);
        if let Some(body) = body {
            req = req.json(body);
        }
        req.send().await.unwrap()
    };
    let candidate = Uuid::new_v4().to_string();
    let skill = Uuid::new_v4().to_string();
    let tenant = tenant.to_string();
    let workspace = scope.workspace_id.to_string();
    let review = Uuid::new_v4().to_string();
    let source = cli(
        &base,
        &key.token,
        &["asset-source", lesson["asset_id"].as_str().unwrap(), "1"],
        true,
    )
    .await;
    let path = dir.path().join("single-workspace-selection.json");
    tokio::fs::write(&path, json!({
        "source":source,"name":"synthetic-review","description":"Check output","steps":"Verify output independently.",
        "selected_basis":"Only this redacted observation","disclosure_confirmed":true,"private_notes":"PRIVATE notes"
    }).to_string()).await.unwrap();
    cli(
        &base,
        &key.token,
        &[
            "save",
            &candidate,
            "--expected-revision",
            "0",
            "--input",
            path.to_str().unwrap(),
        ],
        true,
    )
    .await;
    let mut submit = vec![
        "submit",
        &candidate,
        &review,
        "--revision",
        "1",
        "--tenant-id",
        &tenant,
        "--workspace-id",
        &workspace,
        "--skill-id",
        &skill,
        "--version",
        "1",
    ];
    let key_id = key.key_id.to_string();
    submit.extend(["--reviewer-id", &key_id]);
    cli(&base, &key.token, &submit, false).await;
    submit.truncate(submit.len() - 2);
    let packet = cli(&base, &key.token, &submit, true).await;
    assert_eq!(cli(&base, &key.token, &submit, true).await, packet);
    let digest = packet["digest"].as_str().unwrap();
    let list = format!("/admin/deployment/workspaces/{workspace}/skill-reviews");
    let detail = format!("{list}/{review}");
    let decision = format!("{detail}/decision");
    let publish = format!("{detail}/publish");
    let owner_decision = format!("/v1/skill-reviews/{review}/decision");
    let approved = json!({"digest":digest,"approve":true});
    let foreign_list = format!(
        "/admin/deployment/workspaces/{}/skill-reviews",
        foreign.workspace_id
    );
    for (method, path, token, body, status) in [
        (
            Method::POST,
            owner_decision.as_str(),
            key.token.as_str(),
            Some(&approved),
            StatusCode::NOT_FOUND,
        ),
        (
            Method::POST,
            decision.as_str(),
            key.token.as_str(),
            Some(&approved),
            StatusCode::UNAUTHORIZED,
        ),
        (
            Method::GET,
            list.as_str(),
            foreign_key.token.as_str(),
            None,
            StatusCode::UNAUTHORIZED,
        ),
        (
            Method::GET,
            &format!("{foreign_list}/{review}"),
            &old_admin,
            None,
            StatusCode::NOT_FOUND,
        ),
    ] {
        assert_eq!(
            request(method, path, token, body).await.status(),
            status,
            "{path}"
        );
    }
    cli(&base, &key.token, &["publish", &review, digest], false).await;

    let admin = store.rotate_deployment_admin().await.unwrap();
    assert_eq!(
        request(Method::POST, &decision, &old_admin, Some(&approved))
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let admin_auth = service
        .authorize_deployment_workspace(&admin, scope.workspace_id)
        .await
        .unwrap();
    let review_list = service
        .deployment_skill_reviews(&admin_auth, Uuid::nil(), 1)
        .await
        .unwrap();
    assert_eq!(
        review_list,
        json!({"items":[{"review_id":review,"revision":1,"decision":"pending"}],"next_after":null})
    );
    let foreign_auth = service
        .authorize_deployment_workspace(&admin, foreign.workspace_id)
        .await
        .unwrap();
    assert_eq!(
        service
            .deployment_skill_reviews(&foreign_auth, Uuid::nil(), 1)
            .await
            .unwrap()["items"],
        json!([])
    );
    assert!(matches!(
        service
            .deployment_skill_reviews(&owner, Uuid::nil(), 1)
            .await,
        Err(origence::error::AppError::Forbidden)
    ));
    assert!(matches!(
        service
            .skill_candidate(&admin_auth, Uuid::parse_str(&candidate).unwrap())
            .await,
        Err(origence::error::AppError::Forbidden)
    ));
    let response = request(Method::GET, &detail, &admin, None)
        .await
        .error_for_status()
        .unwrap();
    assert_eq!(response.headers()["cache-control"], "no-store");
    let displayed: Value = response.json().await.unwrap();
    assert_eq!(displayed["packet"], packet);
    assert_eq!(displayed["published"], false);
    assert!(
        !displayed.to_string().contains("PRIVATE") && !displayed.to_string().contains(question)
    );
    let wrong_digest = json!({"digest":"wrong","approve":true});
    assert_eq!(
        request(Method::POST, &decision, &admin, Some(&wrong_digest))
            .await
            .status(),
        StatusCode::CONFLICT
    );
    let rejected = Uuid::new_v4().to_string();
    submit[2] = &rejected;
    let rejected_packet = cli(&base, &key.token, &submit, true).await;
    let reject_digest = rejected_packet["digest"].as_str().unwrap();
    let rejected_detail = format!("{list}/{rejected}");
    let first: Value = request(Method::GET, &format!("{list}?limit=1"), &admin, None)
        .await
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    let cursor = first["next_after"].as_str().unwrap();
    assert_eq!(first["items"][0]["review_id"], cursor);
    let second: Value = request(
        Method::GET,
        &format!("{list}?limit=1&after={cursor}"),
        &admin,
        None,
    )
    .await
    .error_for_status()
    .unwrap()
    .json()
    .await
    .unwrap();
    let remaining = if cursor == review {
        rejected.as_str()
    } else {
        review.as_str()
    };
    assert_eq!(second["items"][0]["review_id"], remaining);
    assert!(second["next_after"].is_null());
    let rejection = json!({"digest":reject_digest,"approve":false});
    request(
        Method::POST,
        &format!("{rejected_detail}/decision"),
        &admin,
        Some(&rejection),
    )
    .await
    .error_for_status()
    .unwrap();
    assert_eq!(
        request(
            Method::POST,
            &format!("{rejected_detail}/publish"),
            &admin,
            Some(&json!({"digest":reject_digest}))
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    for _ in 0..2 {
        request(Method::POST, &decision, &admin, Some(&approved))
            .await
            .error_for_status()
            .unwrap();
    }
    let actors: Vec<Uuid> = sqlite_db::query_scalar("SELECT actor FROM oc_audit WHERE tenant_id=? AND workspace_id=? AND target=? AND action='skill.review.approved'")
        .bind(scope.tenant_id).bind(scope.workspace_id).bind(Uuid::parse_str(&review).unwrap()).fetch_all(store.pool()).await.unwrap();
    assert_eq!(actors, vec![admin_auth.id]);
    let next_key = store.rotate_workspace_key(scope, key.key_id).await.unwrap();
    cli(&base, &key.token, &["candidate", &candidate], false).await;
    assert_eq!(
        cli(&base, &next_key.token, &["candidate", &candidate], true).await["revision"],
        1
    );
    let next_admin = store.rotate_deployment_admin().await.unwrap();
    let exported = cli(&base, &next_key.token, &["publish", &review, digest], true).await;
    assert_eq!(exported, packet["package"]);
    let published: Value = request(
        Method::POST,
        &publish,
        &next_admin,
        Some(&json!({"digest":digest})),
    )
    .await
    .error_for_status()
    .unwrap()
    .json()
    .await
    .unwrap();
    assert_eq!(published, exported);
    let displayed: Value = request(Method::GET, &detail, &next_admin, None)
        .await
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(displayed["published"], true);
    assert_eq!(
        cli(&base, &next_key.token, &["package", &skill, "1"], true).await,
        exported
    );
    // A new member may use the approved method but cannot inspect or resubmit
    // the private lesson, even if given its exact address and digest.
    let member = service
        .issue_deployment_workspace_key(&next_admin, scope.workspace_id)
        .await
        .unwrap();
    let peer = member["token"].as_str().unwrap();
    let private = lesson["asset_id"].as_str().unwrap();
    cli(&base, peer, &["asset-source", private, "1"], false).await;
    cli(
        &base,
        peer,
        &[
            "save",
            &Uuid::new_v4().to_string(),
            "--expected-revision",
            "0",
            "--input",
            path.to_str().unwrap(),
        ],
        false,
    )
    .await;
    let peer_auth = service.auth(peer).await.unwrap();
    let package = service
        .skill_package(&peer_auth, Uuid::parse_str(&skill).unwrap(), 1)
        .await
        .expect("peer must receive the approved package only");
    let shared = serde_json::to_value(package).unwrap();
    assert_eq!(shared, exported);
    assert!(!shared.to_string().contains(private) && !shared.to_string().contains("PRIVATE"));
    let writer = service.auth(&next_key.token).await.unwrap();
    let learning_id = serde_json::from_value(lesson["learning_id"].clone()).unwrap();
    assert!(service.learning(&writer, learning_id).await.is_ok());
    assert!(matches!(
        service.learning(&peer_auth, learning_id).await,
        Err(origence::error::AppError::NotFound)
    ));
    service
        .delete(
            &writer,
            "withdraw-lesson-basis",
            serde_json::from_value(public["source_event_id"].clone()).unwrap(),
            "event",
        )
        .await
        .unwrap();
    for token in [peer, &next_key.token] {
        cli(&base, token, &["package", &skill, "1"], false).await;
    }
    host.abort();
    service.engine.shutdown().await.unwrap();
}

#[path = "support/fixture_keys.rs"]
mod fixture_keys;
