//! Exercise installed hook commands and the real private archive API with synthetic text.
use crate::fixture_keys::FixtureKeys;
use axum::{
    Json,
    body::{Body, to_bytes},
    extract::{Request, State},
    http::StatusCode,
    middleware::{self, Next},
    response::{IntoResponse, Response},
};
use origence::{client::HostClient, error::AppError, models::Models, storage::Scope};
use reqwest::Method;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Output, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

const HOOK_ENTRY: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/plugins/origence/hooks/entry.mjs"
);

fn stderr_categories(output: &Output) -> Vec<(&str, &str, Option<u16>)> {
    const STAGES: &[&str] = &[
        "entry",
        "resolve-project",
        "decode-hook-input",
        "check-project-scope",
        "parse-event",
        "open-spool-directory",
        "read-spool-state",
        "identify-archive-target",
        "record-event",
        "obtain-spool-lock",
        "read-locked-spool",
        "prepare-spool-stage",
        "write-spool-stage",
        "sync-spool-stage",
        "commit-spool-stage",
    ];
    const KINDS: &[&str] = &[
        "TimeoutError",
        "AbortError",
        "TypeError",
        "SyntaxError",
        "EACCES",
        "EPERM",
        "ENOENT",
        "EBUSY",
        "ENAMETOOLONG",
        "EEXIST",
        "ENOSPC",
        "ERR_SQLITE_ERROR",
        "UND_ERR_CONNECT_TIMEOUT",
        "ECONNREFUSED",
        "ECONNRESET",
        "ETIMEDOUT",
        "other",
    ];
    String::from_utf8_lossy(&output.stderr)
        .lines()
        .map(|line| {
            if let Some(diagnostic) = line.strip_prefix("Origence fixture diagnostic: ") {
                let mut fields = diagnostic.split_whitespace();
                if let (Some(stage), Some(kind), Some(sqlite)) =
                    (fields.next(), fields.next(), fields.next())
                    && let (Some(stage), Some(kind)) = (
                        STAGES.iter().find(|&&s| s == stage),
                        KINDS.iter().find(|&&k| k == kind),
                    )
                {
                    return (
                        *stage,
                        *kind,
                        sqlite.strip_prefix("sqlite=").and_then(|s| s.parse().ok()),
                    );
                }
            }
            match line {
                "Origence turn sync: synchronization could not finish" => {
                    ("hook", "sync-failed", None)
                }
                "Origence turn sync: a turn could not be recorded" => {
                    ("hook", "record-failed", None)
                }
                _ => ("node-or-hook", "unrecognized-stderr", None),
            }
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Submission {
    key: String,
    body: Vec<u8>,
}

#[derive(Default)]
struct Wire {
    lost_receipt: AtomicBool,
    run_requested: AtomicBool,
    unavailable: AtomicBool,
    posts: Mutex<Vec<Submission>>,
    identity_reads: Mutex<Vec<(&'static str, u16, u128)>>,
}

async fn archive_wire(State(wire): State<Arc<Wire>>, request: Request, next: Next) -> Response {
    if request.uri().path().starts_with("/v1/runs") {
        wire.run_requested.store(true, Ordering::SeqCst);
    }
    if wire.unavailable.load(Ordering::SeqCst) {
        return (StatusCode::SERVICE_UNAVAILABLE, Json(json!({}))).into_response();
    }
    let identity_read = match request.uri().path() {
        "/v1/whoami" => Some("whoami"),
        "/v1/session" => Some("session"),
        _ => None,
    };
    if let Some(route) = identity_read {
        let started = Instant::now();
        let response = next.run(request).await;
        wire.identity_reads.lock().unwrap().push((
            route,
            response.status().as_u16(),
            started.elapsed().as_millis(),
        ));
        return response;
    }
    let archive = request.method() == Method::POST && request.uri().path().ends_with("/turns");
    if !archive {
        return next.run(request).await;
    }
    let (parts, body) = request.into_parts();
    let bytes = to_bytes(body, 1024 * 1024).await.unwrap();
    wire.posts.lock().unwrap().push(Submission {
        key: parts.headers["idempotency-key"].to_str().unwrap().into(),
        body: bytes.to_vec(),
    });
    let response = next
        .run(Request::from_parts(parts, Body::from(bytes)))
        .await;
    if response.status().is_success() && wire.lost_receipt.swap(false, Ordering::SeqCst) {
        return (StatusCode::SERVICE_UNAVAILABLE, Json(json!({}))).into_response();
    }
    response
}

#[derive(Clone)]
struct Plugin<'a> {
    project: &'a Path,
    data: PathBuf,
    base: &'a str,
    token: &'a str,
    workspace: Uuid,
    client: &'static str,
}

impl Plugin<'_> {
    fn command(&self, event: &Value) -> tokio::process::Command {
        let mut command = tokio::process::Command::new("node");
        if std::env::var_os("ORIGENCE_FIXTURE_HOOK_MANIFEST").is_none() {
            command.args([
                "--disable-warning=ExperimentalWarning",
                HOOK_ENTRY,
                self.client,
            ]);
            return command;
        }
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/plugins/origence");
        let manifest = match self.client {
            "codex" => include_str!("../plugins/origence/hooks/codex.json"),
            "claude-code" => include_str!("../plugins/origence/hooks/claude-code.json"),
            _ => unreachable!(),
        };
        let manifest: Value = serde_json::from_str(manifest).unwrap();
        let name = event["hook_event_name"].as_str().unwrap();
        let hook = &manifest["hooks"][name][0]["hooks"][0];
        let executable = hook["command"].as_str().unwrap();
        if self.client == "codex" {
            let (prefix, script) = executable.split_once(" -e \"").unwrap();
            assert_eq!(prefix, "node --disable-warning=ExperimentalWarning");
            command.env("PLUGIN_ROOT", root).args([
                "--disable-warning=ExperimentalWarning",
                "-e",
                script.strip_suffix('"').unwrap(),
            ]);
        } else {
            assert_eq!(executable, "node");
            command.args(
                hook["args"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|arg| arg.as_str().unwrap().replace("${CLAUDE_PLUGIN_ROOT}", root)),
            );
        }
        command
    }

    async fn invoke(&self, event: Value, enabled: bool) -> Output {
        self.invoke_from(self.project, event, enabled.then_some(self.project))
            .await
    }

    async fn invoke_from(&self, cwd: &Path, event: Value, project: Option<&Path>) -> Output {
        let mut command = self.command(&event);
        command
            .current_dir(cwd)
            .env("OC_API_KEY", self.token)
            .env("OC_WORKSPACE_ID", self.workspace.to_string())
            .env("OC_SERVER_URL", self.base)
            .env("PLUGIN_DATA", &self.data)
            .env("CLAUDE_PLUGIN_DATA", &self.data)
            .env_remove("OC_TURN_SYNC_PROJECT")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if let Some(project) = project {
            command.env("OC_TURN_SYNC_PROJECT", project);
        }
        let mut child = command.spawn().unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(event.to_string().as_bytes())
            .await
            .unwrap();
        let output = child.wait_with_output().await.unwrap();
        assert!(
            output.status.success(),
            "hook exit {:?}, stderr categories {:?}",
            output.status.code(),
            stderr_categories(&output)
        );
        assert!(
            output.stdout == b"{}\n",
            "unexpected hook stdout, stderr categories {:?}",
            stderr_categories(&output)
        );
        output
    }

    fn event(&self, event: &str, turn: &str) -> Value {
        let mut value = json!({
            "session_id": "synthetic-native-session",
            "hook_event_name": event,
            "transcript_path": "IGNORED_TRANSCRIPT",
            "tool_input": {"command":"IGNORED_RAW_COMMAND"},
            "tool_response": "IGNORED_TOOL_OUTPUT"
        });
        value[if self.client == "codex" {
            "turn_id"
        } else {
            "prompt_id"
        }] = json!(turn);
        value
    }

    fn open(&self, turn: &str, question: &str) -> Value {
        let mut event = self.event("UserPromptSubmit", turn);
        event["prompt"] = json!(question);
        event
    }

    fn stop(&self, turn: &str, answer: &str) -> Value {
        let mut event = self.event("Stop", turn);
        event["last_assistant_message"] = json!(answer);
        event
    }

    fn saved(&self) -> String {
        let queue = fs::read_dir(&self.data)
            .unwrap()
            .map(|entry| entry.unwrap().path().join("turns-v1.json"))
            .find(|file| file.is_file())
            .unwrap();
        fs::read_to_string(queue).unwrap()
    }
}

fn uuid(value: &Value, field: &str) -> Uuid {
    serde_json::from_value(value[field].clone()).unwrap()
}

#[tokio::test]
async fn turn_sync_pairs_both_clients_and_replays_lost_receipts_without_leaking_scope() {
    let db = tempfile::tempdir().unwrap();
    #[cfg(feature = "embedded-anyseek")]
    let service = origence::service::Service::open_embedded(db.path(), Models::disabled())
        .await
        .unwrap();
    #[cfg(not(feature = "embedded-anyseek"))]
    let service = super::support::open_service(db.path(), Models::disabled())
        .await
        .unwrap();
    let store = service.engine.relational();
    let scope = Scope {
        tenant_id: Uuid::new_v4(),
        workspace_id: Uuid::new_v4(),
    };
    store
        .create_workspace(scope.tenant_id, scope.workspace_id, "synthetic turn sync")
        .await
        .unwrap();
    let owner = store.seed_workspace_key(scope).await.unwrap();
    let other = store
        .create_key_workspace(
            Scope {
                workspace_id: Uuid::new_v4(),
                ..scope
            },
            "Other workspace",
        )
        .await
        .unwrap();
    let adjacent = Scope {
        workspace_id: Uuid::new_v4(),
        ..scope
    };
    store
        .create_workspace(adjacent.tenant_id, adjacent.workspace_id, "other workspace")
        .await
        .unwrap();

    let wire = Arc::new(Wire::default());
    let app = origence::api::router(service.clone())
        .layer(middleware::from_fn_with_state(wire.clone(), archive_wire));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let root = tempfile::tempdir().unwrap();
    let project = root.path().join("project");
    fs::create_dir(&project).unwrap();
    let data = root.path().join("plugin-data");
    fs::create_dir(&data).unwrap();
    let codex = Plugin {
        project: &project,
        data: data.join("codex-data"),
        base: &base,
        token: &owner.token,
        workspace: scope.workspace_id,
        client: "codex",
    };
    let claude = Plugin {
        data: data.join("claude-data"),
        client: "claude-code",
        ..codex
    };
    codex
        .invoke(codex.open("turn-1", "disabled prompt"), false)
        .await;
    let paused = codex
        .invoke_from(
            codex.project,
            codex.open("turn-1", "paused prompt"),
            Some(Path::new("")),
        )
        .await;
    assert!(paused.stderr.is_empty());
    codex
        .invoke_from(
            data.as_path(),
            codex.open("turn-1", "prompt outside the opted-in project"),
            Some(codex.project),
        )
        .await;
    assert!(!codex.data.exists());

    let question = format!(
        "中文测试 <private>PRIVATE_QUESTION</private> {}",
        owner.token
    );
    let submitted_started = Instant::now();
    let submitted = codex.invoke(codex.open("turn-1", &question), true).await;
    assert!(
        submitted.stderr.is_empty(),
        "first enabled Codex UserPromptSubmit after {} ms: {:?}; completed identity reads (route, HTTP status, ms): {:?}",
        submitted_started.elapsed().as_millis(),
        stderr_categories(&submitted),
        wire.identity_reads.lock().unwrap(),
    );
    // Stop can arrive before the transcript is written. Pair the documented hook fields.
    let missing = codex.invoke(codex.event("Stop", "turn-1"), true).await;
    assert!(String::from_utf8_lossy(&missing.stderr).contains("completed answer was unavailable"));
    assert!(wire.posts.lock().unwrap().is_empty());
    let stop = codex.stop(
        "turn-1",
        "final answer\nAuthorization: Bearer PRIVATE_REPLY",
    );
    wire.unavailable.store(true, Ordering::SeqCst);
    assert!(
        String::from_utf8_lossy(&codex.invoke(stop.clone(), true).await.stderr)
            .contains("delivery deferred")
    );
    assert!(wire.posts.lock().unwrap().is_empty());
    let waiting = codex.saved();
    assert!(waiting.contains("final answer"));
    for secret in [
        "PRIVATE_QUESTION",
        "PRIVATE_REPLY",
        &owner.token,
        "IGNORED_",
        "synthetic-native-session",
    ] {
        assert!(!waiting.contains(secret));
    }

    wire.unavailable.store(false, Ordering::SeqCst);
    let different_workspace = Plugin {
        workspace: adjacent.workspace_id,
        ..codex.clone()
    };
    let different_key = Plugin {
        token: &other.token,
        ..codex.clone()
    };
    different_workspace.invoke(stop.clone(), true).await;
    different_key.invoke(stop.clone(), true).await;
    assert!(wire.posts.lock().unwrap().is_empty());
    assert_eq!(codex.saved(), waiting);
    wire.lost_receipt.store(true, Ordering::SeqCst);
    assert!(
        String::from_utf8_lossy(&codex.invoke(stop.clone(), true).await.stderr)
            .contains("delivery deferred")
    );
    assert_eq!(codex.saved(), waiting);
    let end = codex.event("SessionEnd", "turn-1");
    let (a, b) = tokio::join!(codex.invoke(end.clone(), true), codex.invoke(end, true));
    assert!(a.stderr.is_empty() && b.stderr.is_empty());
    let first = {
        let posts = wire.posts.lock().unwrap();
        assert_eq!(posts.len(), 2);
        assert_eq!(posts[0], posts[1]);
        serde_json::from_slice::<Value>(&posts[1].body).unwrap()
    };
    assert_eq!(first["question"], "中文测试 [redacted] [redacted]");
    assert_eq!(first["answer"], "final answer\n[redacted]");
    assert_eq!(first["used_evidence"], json!([]));
    assert_eq!(first["evidence_use"], "unknown");
    assert_eq!(first["client_thread"]["client"], "codex");
    assert!(!codex.saved().contains("final answer"));
    let continuation = codex
        .invoke(codex.stop("turn-1", "changed after Stop"), true)
        .await;
    assert!(String::from_utf8_lossy(&continuation.stderr).contains("first answer kept"));
    assert_eq!(wire.posts.lock().unwrap().len(), 2);

    assert!(
        claude
            .invoke(claude.open("turn-1", "Claude prompt"), true)
            .await
            .stderr
            .is_empty()
    );
    assert!(
        claude
            .invoke(claude.stop("turn-1", "Claude answer"), true)
            .await
            .stderr
            .is_empty()
    );
    let second: Value = serde_json::from_slice(&wire.posts.lock().unwrap()[2].body).unwrap();
    assert_ne!(first["turn_id"], second["turn_id"]);
    claude
        .invoke(claude.open("turn-2", "interrupted question"), true)
        .await;
    claude
        .invoke(claude.event("StopFailure", "turn-2"), true)
        .await;
    claude
        .invoke(claude.stop("turn-2", "late failed reply"), true)
        .await;
    assert_eq!(wire.posts.lock().unwrap().len(), 3);

    assert!(!wire.run_requested.load(Ordering::SeqCst));
    let authorized = HostClient::new(&base, owner.token.clone())
        .unwrap()
        .with_workspace(scope.workspace_id);
    let unauthorized = HostClient::new(&base, other.token.clone())
        .unwrap()
        .with_workspace(scope.workspace_id);
    let private = authorized
        .call(Method::GET, "/v1/session", None, None)
        .await
        .unwrap();
    let session = uuid(&private, "session_id");
    let path = |turn: &Value| format!("/v1/sessions/{session}/turns/{}", uuid(turn, "turn_id"));
    let first_view = authorized
        .call(Method::GET, &path(&first), None, None)
        .await
        .unwrap();
    let second_view = authorized
        .call(Method::GET, &path(&second), None, None)
        .await
        .unwrap();
    assert_eq!(first_view["evidence_use"], "unknown");
    assert_eq!(second_view["answer"], "Claude answer");
    let bundle = authorized
        .call(
            Method::POST,
            "/v1/context",
            Some(&json!({
                "query": "Claude prompt", "mode": "keyword", "budget": 4096,
                "routes": [{"route": "session", "limit": 4, "max_bytes": 4096}]
            })),
            None,
        )
        .await
        .unwrap();
    assert_eq!(bundle["items"][0]["provenance"]["evidence_use"], "unknown");
    assert!(matches!(
        unauthorized
            .call(Method::GET, &path(&first), None, None)
            .await,
        Err(AppError::NotFound | AppError::Forbidden)
    ));

    let owner_auth = service.auth(&owner.token).await.unwrap();
    assert!(matches!(
        service
            .delete(
                &owner_auth,
                "withdraw-synthetic-turn",
                uuid(&first_view, "source_event_id"),
                "event"
            )
            .await,
        Err(AppError::Forbidden)
    ));
    let still_saved = authorized
        .call(Method::GET, &path(&first), None, None)
        .await
        .unwrap();
    assert_eq!(still_saved, first_view);
    assert!(
        authorized
            .call(Method::GET, &path(&second), None, None)
            .await
            .is_ok()
    );

    for (turn, thread) in [
        ("turn-2", "synthetic-native-session"),
        ("turn-1", "another-native-session"),
    ] {
        let mut prompt = codex.open(turn, "Another Codex prompt");
        let mut reply = codex.stop(turn, "Another Codex answer");
        prompt["session_id"] = json!(thread);
        reply["session_id"] = json!(thread);
        assert!(codex.invoke(prompt, true).await.stderr.is_empty());
        assert!(codex.invoke(reply, true).await.stderr.is_empty());
    }

    let threads = service
        .session_threads(&owner_auth, Uuid::nil(), 10)
        .await
        .unwrap();
    let items = threads["items"].as_array().unwrap();
    assert_eq!(items.len(), 3);
    let thread = items
        .iter()
        .find(|item| item["client"] == "codex" && item["turn_count"] == 2)
        .unwrap();
    let thread = uuid(thread, "thread_id");
    let first_catalog_page = authorized
        .call(Method::GET, "/v1/session-threads?limit=1", None, None)
        .await
        .unwrap();
    assert_eq!(first_catalog_page["items"], json!([items[0]]));
    let next = uuid(&first_catalog_page, "next_after");
    let rest = service
        .session_threads(&owner_auth, next, 10)
        .await
        .unwrap();
    assert_eq!(rest["items"], json!(items[1..]));

    let detail = format!("/v1/sessions/{session}/threads/{thread}/turns");
    let first_page = authorized
        .call(Method::GET, &format!("{detail}?limit=1"), None, None)
        .await
        .unwrap();
    assert_eq!(first_page["turns"], json!([first_view]));
    let second_page = service
        .session_thread_turns(
            &owner_auth,
            session,
            thread,
            first_page["next_after"].as_i64().unwrap(),
            1,
        )
        .await
        .unwrap();
    assert_eq!(second_page["turns"].as_array().unwrap().len(), 1);
    assert_eq!(second_page["turns"][0]["sequence"], 3);
    assert!(second_page["next_after"].is_null());
    assert!(matches!(
        unauthorized.call(Method::GET, &detail, None, None).await,
        Err(AppError::NotFound | AppError::Forbidden)
    ));

    let admin = HostClient::new(&base, store.rotate_deployment_admin().await.unwrap()).unwrap();
    let workspace = format!("/admin/deployment/workspaces/{}", scope.workspace_id);
    let admin_catalog = admin
        .call(
            Method::GET,
            &format!("{workspace}/session-threads"),
            None,
            None,
        )
        .await
        .unwrap();
    assert_eq!(admin_catalog, threads);
    let admin_first_page = admin
        .call(
            Method::GET,
            &format!("{workspace}/sessions/{session}/threads/{thread}/turns?limit=1"),
            None,
            None,
        )
        .await
        .unwrap();
    assert_eq!(admin_first_page, first_page);
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    service.engine.shutdown().await.unwrap();
    #[cfg(feature = "embedded-anyseek")]
    {
        drop(service);
        let reopened = origence::service::Service::open_embedded(db.path(), Models::disabled())
            .await
            .unwrap();
        let auth = reopened.auth(&owner.token).await.unwrap();
        assert_eq!(
            reopened
                .session_threads(&auth, Uuid::nil(), 10)
                .await
                .unwrap(),
            threads
        );
        assert_eq!(
            reopened
                .session_thread_turns(&auth, session, thread, 0, 1)
                .await
                .unwrap(),
            first_page
        );
        reopened.engine.shutdown().await.unwrap();
    }
}
