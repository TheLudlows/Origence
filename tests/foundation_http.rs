//! Loopback HTTP regressions for deployment authority and reviewed Skill packages.
use crate::support::open_service;
use origence::{client::HostClient, models::Models, storage::Scope};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use uuid::Uuid;

#[tokio::test]
async fn pinned_source_skill_never_discloses_source_text_or_notes() {
    let dir = tempfile::tempdir().unwrap();
    let service = open_service(dir.path(), Models::disabled()).await.unwrap();
    let store = service.engine.relational();
    let scope = Scope {
        tenant_id: Uuid::new_v4(),
        workspace_id: Uuid::new_v4(),
    };
    let writer = store
        .create_key_workspace(scope, "foundation HTTP")
        .await
        .unwrap();
    let foreign = Scope {
        workspace_id: Uuid::new_v4(),
        ..scope
    };
    let foreign_key = store
        .create_key_workspace(foreign, "other workspace")
        .await
        .unwrap();
    let administrator = store.rotate_deployment_admin().await.unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let app = origence::api::router(service.clone());
    let host = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let client = |key: &str| HostClient::new(&base, key.to_string()).unwrap();
    let writer_client = client(&writer.token);
    let reviewer_client = client(&administrator);
    let foreign_client = client(&foreign_key.token);
    let http = reqwest::Client::new();
    let id = Uuid::new_v4();
    for (method, path, key) in [
        (Method::POST, "/v1/runs".into(), writer.token.as_str()),
        (
            Method::GET,
            format!("/v1/runs/{id}/pdf-source"),
            writer.token.as_str(),
        ),
        (
            Method::POST,
            format!("/v1/runs/{id}/context"),
            writer.token.as_str(),
        ),
        (
            Method::GET,
            format!("/v1/assets/{id}/runs"),
            writer.token.as_str(),
        ),
        (Method::GET, "/admin/agents".into(), writer.token.as_str()),
        (
            Method::GET,
            format!("/admin/deployment/workspaces/{}/runs", scope.workspace_id),
            administrator.as_str(),
        ),
    ] {
        assert_eq!(
            http.request(method, format!("{base}{path}"))
                .bearer_auth(key)
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::NOT_FOUND,
            "{path}"
        );
    }
    let http_session = writer_client
        .call(Method::GET, "/v1/session", None, None)
        .await
        .unwrap();
    assert_eq!(
        http_session,
        session_from_mcp(&base, &writer.token, None).await
    );
    let knowledge = writer_client
        .call(
            Method::POST,
            "/v1/knowledge",
            Some(&json!({
                "title":"Fixture guide","content":"private original evidence","format":"text",
            })),
            Some("skill-source"),
        )
        .await
        .unwrap();
    while origence::worker::process_next(&service).await.unwrap() {}
    let asset = knowledge["asset_id"].as_str().unwrap();
    let version = writer_client
        .call(
            Method::GET,
            &format!("/v1/assets/{asset}?version=1"),
            None,
            None,
        )
        .await
        .unwrap();
    assert_eq!(version["content"], "private original evidence");
    let candidate = Uuid::new_v4();
    let candidate_path = format!("/v1/skill-candidates/{candidate}");
    let body = json!({
        "expected_revision":0,
        "candidate":{
            "draft":{"name":"reviewed-runbook","description":"Check a service","body":"Check inputs and verify the result."},
            "sources":[{"kind":"asset","asset_id":asset,"version":1,"content_sha256":version["content_hash"]}],
            "private_notes":"private scratch notes"
        }
    });
    let mut retired = body.clone();
    retired["candidate"]["sources"] = json!([{"kind":"run","run_id":Uuid::new_v4(),"through_sequence":0,"digest":"a".repeat(64)}]);
    let response = reqwest::Client::new()
        .put(format!("{base}{candidate_path}"))
        .bearer_auth(&writer.token)
        .json(&retired)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    writer_client
        .call(Method::PUT, &candidate_path, Some(&body), None)
        .await
        .unwrap();
    let skill = Uuid::new_v4();
    let review = Uuid::new_v4();
    let review_input = json!({
        "revision":1, "basis":"Redacted selected evidence",
        "target":{"tenant_id":scope.tenant_id,"workspace_id":scope.workspace_id,"skill_id":skill,"version":1}
    });
    writer_client
        .call(
            Method::POST,
            &format!("{candidate_path}/reviews/{review}"),
            Some(&review_input),
            None,
        )
        .await
        .unwrap();
    assert!(matches!(
        foreign_client
            .call(Method::GET, &candidate_path, None, None)
            .await,
        Err(origence::error::AppError::NotFound)
    ));
    let review_path = format!(
        "/admin/deployment/workspaces/{}/skill-reviews/{review}",
        scope.workspace_id
    );
    let packet = reviewer_client
        .call(Method::GET, &review_path, None, None)
        .await
        .unwrap();
    assert_eq!(packet["packet"]["basis"], "Redacted selected evidence");
    assert!(!packet.to_string().contains("private scratch notes"));
    assert!(!packet.to_string().contains("private original evidence"));
    let digest = &packet["packet"]["digest"];
    let exact = json!({"digest":digest});
    assert!(matches!(
        reviewer_client
            .call(
                Method::POST,
                &format!("{review_path}/publish"),
                Some(&exact),
                None
            )
            .await,
        Err(origence::error::AppError::Conflict(_))
    ));
    reviewer_client
        .call(
            Method::POST,
            &format!("{review_path}/decision"),
            Some(&json!({"digest":digest,"approve":true})),
            None,
        )
        .await
        .unwrap();
    assert!(matches!(
        foreign_client
            .call(
                Method::POST,
                &format!("/v1/skill-reviews/{review}/publish"),
                Some(&exact),
                None,
            )
            .await,
        Err(origence::error::AppError::NotFound)
    ));
    let published = reviewer_client
        .call(
            Method::POST,
            &format!("{review_path}/publish"),
            Some(&exact),
            None,
        )
        .await
        .unwrap();
    assert_eq!(published["manifest"]["skill_id"], skill.to_string());
    assert!(!published.to_string().contains("Redacted selected evidence"));

    let package_path = format!("/v1/skills/{skill}/versions/1/package");
    let package = writer_client
        .call(Method::GET, &package_path, None, None)
        .await
        .unwrap();
    assert_eq!(package, published);
    let package: origence::skill::SkillPackage = serde_json::from_value(package).unwrap();
    package.validate().unwrap();
    let response = reqwest::Client::new()
        .get(format!("{base}/v1/skills/{skill}/versions/1/package"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        response.json::<Value>().await.unwrap()["error"]["code"],
        "UNAUTHENTICATED"
    );
    host.abort();
    let _ = host.await;
    service.engine.shutdown().await.unwrap();
}

pub(crate) async fn session_from_mcp(base: &str, key: &str, workspace: Option<Uuid>) -> Value {
    crate::mcp_http::Peer::at(format!("{base}/mcp"))
        .call(key, workspace, "context_session", json!({}))
        .await
        .unwrap()
}

#[tokio::test]
async fn deployment_admin_provisions_and_rotates_only_single_workspace_keys() {
    let dir = tempfile::tempdir().unwrap();
    let service = open_service(dir.path(), Models::disabled()).await.unwrap();
    let store = service.engine.relational();
    let member = Scope {
        tenant_id: Uuid::new_v4(),
        workspace_id: Uuid::new_v4(),
    };
    let member_key = store
        .create_key_workspace(member, "Other workspace")
        .await
        .unwrap();
    let admin = store.rotate_deployment_admin().await.unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let serve =
        tokio::spawn(axum::serve(listener, origence::api::router(service.clone())).into_future());
    let http = reqwest::Client::new();
    let path = "/admin/deployment/workspaces";
    let workspace = Uuid::new_v4();
    let destination = format!("{path}/{workspace}");
    let call = |method, path: &str, token: &str| {
        http.request(method, format!("{base}{path}"))
            .bearer_auth(token)
    };
    let create = |token: &str, name: &str| {
        call(Method::PUT, &destination, token)
            .json(&json!({"name":name}))
            .send()
    };

    assert_eq!(
        create(&member_key.token, "Independent")
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        call(
            Method::PUT,
            &format!("/v1/workspaces/owned/{workspace}"),
            &member_key.token
        )
        .json(&json!({"name":"Child"}))
        .send()
        .await
        .unwrap()
        .status(),
        StatusCode::NOT_FOUND
    );
    let first = create(&admin, "Independent")
        .await
        .unwrap()
        .error_for_status()
        .unwrap();
    assert_eq!(first.headers()["cache-control"], "no-store");
    let first: Value = first.json().await.unwrap();
    assert_eq!(first["workspace_id"], json!(workspace));
    assert_eq!(first["created"], true);
    let key = first["key"]["token"].as_str().unwrap();
    let before = service.auth(key).await.unwrap();
    assert_eq!(before.workspace_id, workspace);
    assert_eq!(before.role, "workspace");
    let session = service.private_session(&before).await.unwrap();
    let replay: Value = create(&admin, "Independent")
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        replay,
        json!({"workspace_id":workspace,"name":"Independent","created":false})
    );
    assert_eq!(
        create(&admin, "Different").await.unwrap().status(),
        StatusCode::CONFLICT
    );

    let list: Value = call(Method::GET, &format!("{destination}/keys"), &admin)
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(list["key"]["key_id"], first["key"]["key_id"]);
    assert!(!list.to_string().contains(key));
    let rotate = format!("{destination}/keys/rotate");
    assert_eq!(
        call(Method::POST, &rotate, key)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let replacement: Value = call(Method::POST, &rotate, &admin)
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(service.auth(key).await.is_err());
    let after = service
        .auth(replacement["token"].as_str().unwrap())
        .await
        .unwrap();
    assert_eq!(service.private_session(&after).await.unwrap(), session);

    let other = format!("{path}/{}", member.workspace_id);
    let other_key: Value = call(Method::GET, &format!("{other}/keys"), &admin)
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(other_key["key"]["key_id"], json!(member_key.key_id));
    for (method, target, expected) in [
        (
            Method::POST,
            format!("{other}/keys"),
            StatusCode::METHOD_NOT_ALLOWED,
        ),
        (
            Method::POST,
            format!("{destination}/keys"),
            StatusCode::METHOD_NOT_ALLOWED,
        ),
        (
            Method::POST,
            format!("{other}/keys/{}/rotate", member_key.key_id),
            StatusCode::NOT_FOUND,
        ),
        (
            Method::DELETE,
            format!("{other}/keys/{}", member_key.key_id),
            StatusCode::NOT_FOUND,
        ),
        (
            Method::GET,
            format!("{other}/workspace-key-grants"),
            StatusCode::NOT_FOUND,
        ),
        (
            Method::PUT,
            format!("{other}/workspace-key-grants/{}", member_key.key_id),
            StatusCode::NOT_FOUND,
        ),
        (
            Method::DELETE,
            format!("{other}/workspace-key-grants/{}", member_key.key_id),
            StatusCode::NOT_FOUND,
        ),
        (
            Method::GET,
            "/v1/workspaces/owned".into(),
            StatusCode::NOT_FOUND,
        ),
    ] {
        let status = call(method, &target, &admin)
            .json(&json!({"workspace_id":member.workspace_id,"role":"writer"}))
            .send()
            .await
            .unwrap()
            .status();
        assert_eq!(status, expected, "{target}");
    }
    assert_eq!(
        service.auth(&member_key.token).await.unwrap().id,
        member_key.key_id
    );
    store.rotate_deployment_admin().await.unwrap();
    assert_eq!(
        call(Method::POST, &rotate, &admin)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    serve.abort();
}
