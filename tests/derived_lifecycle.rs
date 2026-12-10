//! Exercise the shared pipeline through the service and its actual durable worker.
use super::{Room, id, open};
use origence::{
    derived::*,
    error::Result,
    service::Service,
    types::{AuthContext, KnowledgeInput},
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
struct SyntheticCompiler {
    earlier: Mutex<Option<SourceProof>>,
}
impl DerivedCompiler for SyntheticCompiler {
    fn recipe(&self) -> &'static str {
        "synthetic-v1"
    }
    fn compile<'a>(
        &'a self,
        s: &'a Service,
        a: &'a AuthContext,
        t: &'a BuildInput,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<DerivedUnit>>> + Send + 'a>> {
        Box::pin(async move {
            let mut chunks = s.derived_source_chunks(a, t).await?;
            let (mut current, text) = chunks.remove(0);
            if text == "incorrect excerpt" {
                current.excerpt_digest = "0".repeat(64);
            }
            let mut prior = self.earlier.lock().unwrap();
            let make = |key: &str, groups| DerivedUnit {
                key: key.into(),
                text: key.into(),
                lookup_keys: vec![key.into()],
                data: json!({"fixture":true}),
                support_groups: groups,
            };
            let mut units = vec![make("self", vec![vec![current.clone()]])];
            if text.contains("first") {
                *prior = Some(current);
            } else if let Some(first) = prior.clone() {
                units.push(make("joint", vec![vec![current.clone(), first.clone()]]));
                units.push(make("either", vec![vec![first], vec![current]]));
            }
            Ok(units)
        })
    }
}
async fn save(
    s: &Service,
    r: &Room,
    op: &str,
    text: &str,
    asset: Option<Uuid>,
    version: Option<i32>,
) -> Value {
    s.knowledge(
        &r.auth,
        op,
        KnowledgeInput {
            title: "shared fixture".into(),
            content: Some(text.into()),
            format: "text".into(),
            file_id: None,
            asset_id: asset,
            expected_version: version,
            knowledge_base_id: Some(r.library),
        },
    )
    .await
    .unwrap()
}
async fn read(s: &Service, r: &Room, key: &str) -> Vec<CheckedUnit> {
    s.derived_evidence(
        &r.auth,
        r.library,
        DerivedKind::Wiki,
        &[key.into()],
        &Default::default(),
        8,
    )
    .await
    .unwrap()
}

async fn disable_default(s: &Service, r: &Room, kind: DerivedKind) {
    s.set_derived_policy(
        &r.admin,
        r.space,
        &format!("disable-{kind:?}"),
        r.library,
        kind,
        SetDerivedPolicy {
            expected_revision: 0,
            enabled: false,
            recipe: String::new(),
        },
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn published_originals_and_derived_generations_have_independent_lifetimes() {
    let dir = tempfile::tempdir().unwrap();
    let compiler = Arc::new(SyntheticCompiler::default());
    let s = open(dir.path())
        .await
        .with_derived_compiler(DerivedKind::Wiki, compiler.clone());
    let r = Room::create(&s).await;
    disable_default(&s, &r, DerivedKind::Wiki).await;
    disable_default(&s, &r, DerivedKind::Graph).await;
    let initial = save(&s, &r, "initial", "before policy", None, None).await;
    assert!(worker::process_next(&s).await.unwrap());
    assert!(!worker::process_next(&s).await.unwrap());
    assert!(read(&s, &r, "self").await.is_empty());
    assert_eq!(
        s.job(&r.auth, id(&initial, "job_id")).await.unwrap()["outcome"],
        "published"
    );
    s.set_derived_policy(
        &r.admin,
        r.space,
        "policy-Wiki0",
        r.library,
        DerivedKind::Wiki,
        SetDerivedPolicy {
            expected_revision: 1,
            enabled: true,
            recipe: "synthetic-v1".into(),
        },
    )
    .await
    .unwrap();
    assert!(!worker::process_next(&s).await.unwrap()); // enabling never backfills the earlier original
    s.set_derived_policy(
        &r.admin,
        r.space,
        "policy-Graph0",
        r.library,
        DerivedKind::Graph,
        SetDerivedPolicy {
            expected_revision: 1,
            enabled: true,
            recipe: "missing-compiler".into(),
        },
    )
    .await
    .unwrap();
    let first = save(&s, &r, "first", "first obligation", None, None).await;
    assert_eq!(
        save(&s, &r, "first", "first obligation", None, None).await,
        first
    );
    let mut processed = 0;
    while worker::process_next(&s).await.unwrap() {
        processed += 1
    }
    assert_eq!(processed, 3); // one original + one job for each enabled kind
    assert_eq!(read(&s, &r, "self").await.len(), 1);
    assert_eq!(
        s.job(&r.auth, id(&first, "job_id")).await.unwrap()["state"],
        "completed"
    );
    let second = save(&s, &r, "second", "second obligation", None, None).await;
    while worker::process_next(&s).await.unwrap() {}
    let joint = read(&s, &r, "joint").await;
    assert_eq!(joint.len(), 1);
    assert_eq!(
        joint[0]
            .sources
            .iter()
            .map(|(_, t)| t.as_str())
            .collect::<Vec<_>>(),
        ["second obligation", "first obligation"]
    );
    let g = joint[0].generation;
    let bad = save(&s, &r, "bad-proof", "incorrect excerpt", None, None).await;
    while worker::process_next(&s).await.unwrap() {}
    let status = s
        .derived_status(
            &r.auth,
            r.library,
            DerivedKind::Wiki,
            Some(id(&bad, "asset_id")),
        )
        .await
        .unwrap();
    assert_eq!(status["state"], "failed");
    assert_eq!(
        s.job(&r.auth, id(&status, "job_id")).await.unwrap()["error_code"],
        "INVALID_ARGUMENT"
    );
    assert_eq!(
        s.job(&r.auth, id(&bad, "job_id")).await.unwrap()["outcome"],
        "published"
    );
    assert_eq!(read(&s, &r, "self").await.len(), 2);
    let wrong = Room::create(&s).await;
    assert!(
        s.derived_evidence(
            &wrong.auth,
            r.library,
            DerivedKind::Wiki,
            &["joint".into()],
            &Default::default(),
            4
        )
        .await
        .is_err()
    );
    assert!(
        s.derived_evidence(
            &r.auth,
            r.library,
            DerivedKind::Wiki,
            &["joint".into()],
            &serde_json::from_value(json!({"region":["cn"]})).unwrap(),
            4
        )
        .await
        .unwrap()
        .is_empty()
    );
    // Pause queue and withdraw one required source. The surviving alternative stays available.
    s.delete(&r.auth, "withdraw", id(&first, "source_event_id"), "event")
        .await
        .unwrap();
    assert!(read(&s, &r, "joint").await.is_empty());
    assert_eq!(
        read(&s, &r, "either").await[0].sources[0].1,
        "second obligation"
    );
    assert_eq!(read(&s, &r, "self").await.len(), 1);
    assert_eq!(
        s.derived_evidence(
            &r.auth,
            r.library,
            DerivedKind::Wiki,
            &["self".into()],
            &Default::default(),
            1
        )
        .await
        .unwrap()[0]
            .sources[0]
            .1,
        "second obligation"
    );
    // Reopen against the same original and sealed generation; unavailable graph never poisoned Wiki.
    s.engine.shutdown().await.unwrap();
    drop(s);
    let s = open(dir.path())
        .await
        .with_derived_compiler(DerivedKind::Wiki, compiler);
    assert_eq!(read(&s, &r, "either").await[0].generation, g);
    assert!(read(&s, &r, "joint").await.is_empty());
    // The withdrawal planner schedules the dependent second shard. Its stale
    // synthetic AND proof cannot replace the independently valid active group.
    while worker::process_next(&s).await.unwrap() {}
    let refreshed = s
        .derived_status(
            &r.auth,
            r.library,
            DerivedKind::Wiki,
            Some(id(&second, "asset_id")),
        )
        .await
        .unwrap();
    assert_ne!(id(&refreshed, "desired_generation"), g);
    assert_eq!(id(&refreshed, "generation"), g);
    assert_eq!(refreshed["state"], "superseded");
    assert_eq!(
        read(&s, &r, "either").await[0].sources[0].1,
        "second obligation"
    );
    let updated = save(
        &s,
        &r,
        "next",
        "replacement",
        Some(id(&second, "asset_id")),
        Some(1),
    )
    .await;
    while worker::process_next(&s).await.unwrap() {}
    assert_eq!(
        s.job(&r.auth, id(&updated, "job_id")).await.unwrap()["result"]["version"],
        2
    );
    assert!(read(&s, &r, "either").await.is_empty());
    // A policy epoch never resurrects a prior manifest.
    let admin = s
        .engine
        .relational()
        .rotate_deployment_admin()
        .await
        .unwrap();
    s.set_derived_policy(
        &admin,
        r.space,
        "policy-Wiki1",
        r.library,
        DerivedKind::Wiki,
        SetDerivedPolicy {
            expected_revision: 2,
            enabled: false,
            recipe: "synthetic-v1".into(),
        },
    )
    .await
    .unwrap();
    s.set_derived_policy(
        &admin,
        r.space,
        "policy-Wiki2",
        r.library,
        DerivedKind::Wiki,
        SetDerivedPolicy {
            expected_revision: 3,
            enabled: true,
            recipe: "synthetic-v1".into(),
        },
    )
    .await
    .unwrap();
    assert!(read(&s, &r, "self").await.is_empty());
    s.revoke_deployment_workspace_key(&admin, r.space, r.auth.id)
        .await
        .unwrap();
    assert!(
        s.derived_evidence(
            &r.auth,
            r.library,
            DerivedKind::Wiki,
            &["self".into()],
            &Default::default(),
            4
        )
        .await
        .is_err()
    );
    s.engine.shutdown().await.unwrap();
}

#[tokio::test]
async fn abandoned_claim_reopens_once_and_an_incomplete_restored_manifest_is_disabled() {
    use origence::storage::JobQueue;
    let dir = tempfile::tempdir().unwrap();
    let s = open(dir.path()).await;
    let r = Room::create(&s).await;
    disable_default(&s, &r, DerivedKind::Graph).await;
    let policy = SetDerivedPolicy {
        enabled: true,
        recipe: "synthetic-v1".into(),
        expected_revision: 0,
    };
    for _ in 0..2 {
        assert_eq!(
            s.set_derived_policy(
                &r.admin,
                r.space,
                "same-policy",
                r.library,
                DerivedKind::Wiki,
                policy.clone()
            )
            .await
            .unwrap()
            .revision,
            1
        );
    }
    assert!(
        s.set_derived_policy(
            &r.token,
            r.space,
            "no-admin",
            r.library,
            DerivedKind::Wiki,
            policy
        )
        .await
        .is_err()
    );
    let receipt = save(&s, &r, "s", "stable original", None, None).await;
    let asset = id(&receipt, "asset_id");
    assert!(worker::process_next(&s).await.unwrap());
    let claimed = s.engine.queue().claim_next().await.unwrap().unwrap();
    assert_eq!(claimed.kind, "build_derived");
    assert!(read(&s, &r, "self").await.is_empty());
    s.engine.shutdown().await.unwrap();
    drop(s);
    // The durable processing claim is abandoned here, before its pointer swap.
    let s = open(dir.path())
        .await
        .with_derived_compiler(DerivedKind::Wiki, Arc::new(SyntheticCompiler::default()));
    assert!(worker::process_next(&s).await.unwrap());
    assert!(!worker::process_next(&s).await.unwrap());
    let ready = s
        .derived_status(&r.auth, r.library, DerivedKind::Wiki, Some(asset))
        .await
        .unwrap();
    assert_eq!(ready["state"], "ready");
    assert_eq!(id(&ready, "generation"), claimed.job_id);
    assert_eq!(
        read(&s, &r, "self").await[0].sources[0].1,
        "stable original"
    );
    s.engine.shutdown().await.unwrap();
    drop(s);
    // Restore fault in a disposable store: the immutable manifest survived, its lookup record did not.
    let db = rusqlite::Connection::open(dir.path().join("context.db")).unwrap();
    assert_eq!(
        db.execute(
            "DELETE FROM oc_derived_lookup WHERE generation=?",
            [claimed.job_id.as_bytes().as_slice()]
        )
        .unwrap(),
        1
    );
    drop(db);
    let s = open(dir.path())
        .await
        .with_derived_compiler(DerivedKind::Wiki, Arc::new(SyntheticCompiler::default()));
    assert!(read(&s, &r, "self").await.is_empty());
    assert_eq!(
        s.derived_status(&r.auth, r.library, DerivedKind::Wiki, Some(asset))
            .await
            .unwrap()["state"],
        "degraded"
    );
    assert_eq!(
        s.job(&r.auth, id(&receipt, "job_id")).await.unwrap()["outcome"],
        "published"
    );
    let result = s
        .search(
            &r.auth,
            serde_json::from_value(
                json!({"query":"stable original","knowledge_base_id":r.library}),
            )
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(result["hits"][0]["content"], "stable original");
    let new_request = RebuildDerived {
        expected_policy_revision: 1,
        asset_id: asset,
        version: 1,
        source_event_id: id(&receipt, "source_event_id"),
    };
    let scheduled = s
        .rebuild_derived(
            &r.admin,
            r.space,
            "recover-manifest",
            r.library,
            DerivedKind::Wiki,
            new_request.clone(),
        )
        .await
        .unwrap();
    assert_eq!(
        s.rebuild_derived(
            &r.admin,
            r.space,
            "recover-manifest",
            r.library,
            DerivedKind::Wiki,
            new_request
        )
        .await
        .unwrap(),
        scheduled
    );
    assert!(worker::process_next(&s).await.unwrap());
    let replacement = read(&s, &r, "self").await;
    assert_eq!(replacement[0].generation, id(&scheduled, "job_id"));
    assert_ne!(replacement[0].generation, claimed.job_id);
    s.engine.shutdown().await.unwrap();
}

#[tokio::test]
async fn failed_switch_rolls_back_manifest_and_index_then_retry_activates_once() {
    let dir = tempfile::tempdir().unwrap();
    let s = open(dir.path())
        .await
        .with_derived_compiler(DerivedKind::Wiki, Arc::new(SyntheticCompiler::default()));
    let r = Room::create(&s).await;
    disable_default(&s, &r, DerivedKind::Graph).await;
    s.set_derived_policy(
        &r.admin,
        r.space,
        "switch-policy",
        r.library,
        DerivedKind::Wiki,
        SetDerivedPolicy {
            enabled: true,
            recipe: "synthetic-v1".into(),
            expected_revision: 0,
        },
    )
    .await
    .unwrap();
    let receipt = save(&s, &r, "switch", "switch fixture", None, None).await;
    let asset = id(&receipt, "asset_id");
    assert!(worker::process_next(&s).await.unwrap());
    let db = rusqlite::Connection::open(dir.path().join("context.db")).unwrap();
    // Inject at the last write of activation, after manifest and candidate writes.
    db.execute_batch("CREATE TRIGGER fixture_interrupt_switch BEFORE UPDATE OF active ON oc_derived_slots BEGIN SELECT RAISE(ABORT,'fixture interrupted'); END").unwrap();
    assert!(worker::process_next(&s).await.unwrap());
    let failed = s
        .derived_status(&r.auth, r.library, DerivedKind::Wiki, Some(asset))
        .await
        .unwrap();
    assert_eq!(failed["state"], "pending");
    assert_eq!(
        db.query_row(
            "SELECT COUNT(*) FROM oc_derived_builds WHERE manifest IS NOT NULL",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    assert_eq!(
        db.query_row("SELECT COUNT(*) FROM oc_derived_lookup", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert!(read(&s, &r, "self").await.is_empty());
    assert_eq!(
        s.job(&r.auth, id(&receipt, "job_id")).await.unwrap()["outcome"],
        "published"
    );
    db.execute_batch("DROP TRIGGER fixture_interrupt_switch")
        .unwrap();
    let g = id(&failed, "job_id");
    assert_eq!(s.job(&r.auth, g).await.unwrap()["state"], "retry_wait");
    // Advance only the synthetic retry timestamp, retaining the real retry claim and generation.
    assert_eq!(
        db.execute(
            "UPDATE oc_jobs SET next_retry_at=0 WHERE id=? AND state='retry_wait'",
            [g.as_bytes().as_slice()]
        )
        .unwrap(),
        1
    );
    assert!(worker::process_next(&s).await.unwrap());
    assert!(!worker::process_next(&s).await.unwrap());
    let unit = read(&s, &r, "self").await;
    assert_eq!(unit.len(), 1);
    assert_eq!(unit[0].generation, g);
    drop(db);
    s.engine.shutdown().await.unwrap();
}

#[tokio::test]
async fn http_policy_and_worker_prioritize_the_new_original_over_an_obsolete_build() {
    let dir = tempfile::tempdir().unwrap();
    let s = open(dir.path())
        .await
        .with_derived_compiler(DerivedKind::Wiki, Arc::new(SyntheticCompiler::default()));
    let r = Room::create(&s).await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let app = origence::api::router(s.clone());
    let host = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let http = reqwest::Client::new();
    let path = format!("{base}/v1/knowledge-bases/{}/derived/wiki", r.library);
    let admin_path = format!(
        "{base}/admin/deployment/workspaces/{}/knowledge-bases/{}/derived/wiki",
        r.space, r.library
    );
    let set = json!({"enabled":true,"expected_revision":0,"recipe":"synthetic-v1"});
    let before: Value = http
        .get(&path)
        .bearer_auth(&r.token)
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        before,
        json!({"enabled":true,"revision":0,"recipe":"wiki-claims:v1"})
    );
    let denied = http
        .put(&admin_path)
        .bearer_auth(&r.token)
        .header("Idempotency-Key", "no")
        .json(&set)
        .send()
        .await
        .unwrap();
    assert!(matches!(denied.status().as_u16(), 401 | 403));
    for _ in 0..2 {
        let policy: Value = http
            .put(&admin_path)
            .bearer_auth(&r.admin)
            .header("Idempotency-Key", "set-http")
            .json(&set)
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(policy["revision"], 1);
    }
    let initial = save(&s, &r, "orig1", "original one", None, None).await;
    assert!(worker::process_next(&s).await.unwrap());
    let asset = id(&initial, "asset_id");
    let status_url = format!("{path}?asset_id={asset}");
    let pending: Value = http
        .get(&status_url)
        .bearer_auth(&r.token)
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(pending["state"], "pending");
    let old = id(&pending, "job_id");
    let latest = save(&s, &r, "orig2", "replacement two", Some(asset), Some(1)).await;
    // The earlier derived task is already pending. The next job still publishes the new original.
    assert!(worker::process_next(&s).await.unwrap());
    assert_eq!(
        s.job(&r.auth, id(&latest, "job_id")).await.unwrap()["result"]["version"],
        2
    );
    assert!(read(&s, &r, "self").await.is_empty());
    while worker::process_next(&s).await.unwrap() {}
    assert_eq!(s.job(&r.auth, old).await.unwrap()["state"], "superseded");
    assert!(
        s.job_action(&r.auth, "old-retry", old, "retry")
            .await
            .is_err()
    );
    let ready: Value = http
        .get(&status_url)
        .bearer_auth(&r.token)
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(ready["state"], "ready");
    let items = read(&s, &r, "self").await;
    assert_eq!(items[0].sources[0].0.version, 2);
    assert_eq!(items[0].sources[0].1, "replacement two");
    assert_eq!(id(&ready, "generation"), items[0].generation);
    host.abort();
    let _ = host.await;
    s.engine.shutdown().await.unwrap();
}

#[tokio::test]
async fn reviewed_labels_and_policy_epoch_are_rechecked_after_the_compiler_reads_original_bytes() {
    use tokio::sync::Notify;
    struct Paused {
        started: Arc<Notify>,
        resume: Arc<Notify>,
    }
    impl DerivedCompiler for Paused {
        fn recipe(&self) -> &'static str {
            "synthetic-v1"
        }
        fn compile<'a>(
            &'a self,
            s: &'a Service,
            a: &'a AuthContext,
            t: &'a BuildInput,
        ) -> Pin<Box<dyn Future<Output = Result<Vec<DerivedUnit>>> + Send + 'a>> {
            Box::pin(async move {
                let mut originals = s
                    .derived_input_passages(a, t, t.asset, t.version, t.source_event_id)
                    .await?;
                let p = originals.remove(0);
                assert_eq!(
                    serde_json::to_value(p.labels).unwrap(),
                    json!({"environment":["production"],"region":["cn"]})
                );
                self.started.notify_one();
                self.resume.notified().await;
                Ok(vec![DerivedUnit {
                    key: "scope".into(),
                    text: "approved scope".into(),
                    data: Value::Null,
                    lookup_keys: vec!["scope".into()],
                    support_groups: vec![vec![p.proof]],
                }])
            })
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let started = Arc::new(Notify::new());
    let resume = Arc::new(Notify::new());
    let s = open(dir.path()).await.with_derived_compiler(
        DerivedKind::Wiki,
        Arc::new(Paused {
            started: started.clone(),
            resume: resume.clone(),
        }),
    );
    let mut r = Room::create(&s).await;
    disable_default(&s, &r, DerivedKind::Graph).await;
    let labels =
        serde_json::from_value(json!({"environment":["production"],"region":["cn"]})).unwrap();
    r.labels = Some(labels);
    s.set_derived_policy(
        &r.admin,
        r.space,
        "paused-policy",
        r.library,
        DerivedKind::Wiki,
        SetDerivedPolicy {
            enabled: true,
            expected_revision: 0,
            recipe: "synthetic-v1".into(),
        },
    )
    .await
    .unwrap();
    let draft = r.approve(&s, None, None, "reviewed scope fixture").await;
    let published = r.publish(&s, draft, "publish-reviewed").await;
    assert!(worker::process_next(&s).await.unwrap());
    let asset = id(&published, "asset_id");
    let queued = s
        .derived_status(&r.auth, r.library, DerivedKind::Wiki, Some(asset))
        .await
        .unwrap();
    let g = id(&queued, "job_id");
    // First let this valid generation through and check both sides of the label filter.
    resume.notify_one();
    assert!(worker::process_next(&s).await.unwrap());
    started.notified().await;
    let positive = s
        .derived_evidence(
            &r.auth,
            r.library,
            DerivedKind::Wiki,
            &["scope".into()],
            r.labels.as_ref().unwrap(),
            1,
        )
        .await
        .unwrap();
    assert_eq!(positive[0].generation, g);
    assert_eq!(positive[0].sources[0].1, "reviewed scope fixture");
    let wrong =
        serde_json::from_value(json!({"environment":["production"],"region":["eu"]})).unwrap();
    assert!(
        s.derived_evidence(
            &r.auth,
            r.library,
            DerivedKind::Wiki,
            &["scope".into()],
            &wrong,
            1
        )
        .await
        .unwrap()
        .is_empty()
    );
    let next = s
        .rebuild_derived(
            &r.admin,
            r.space,
            "pause-next",
            r.library,
            DerivedKind::Wiki,
            RebuildDerived {
                asset_id: asset,
                version: 1,
                source_event_id: positive[0].sources[0].0.source_event_id,
                expected_policy_revision: 1,
            },
        )
        .await
        .unwrap();
    let work = {
        let s = s.clone();
        tokio::spawn(async move { worker::process_next(&s).await })
    };
    tokio::time::timeout(std::time::Duration::from_secs(8), started.notified())
        .await
        .unwrap();
    s.set_derived_policy(
        &r.admin,
        r.space,
        "disable-during-build",
        r.library,
        DerivedKind::Wiki,
        SetDerivedPolicy {
            enabled: false,
            expected_revision: 1,
            recipe: "synthetic-v1".into(),
        },
    )
    .await
    .unwrap();
    assert!(read(&s, &r, "scope").await.is_empty());
    resume.notify_one();
    assert!(work.await.unwrap().unwrap());
    assert_eq!(
        s.job(&r.auth, id(&next, "job_id")).await.unwrap()["state"],
        "superseded"
    );
    assert!(read(&s, &r, "scope").await.is_empty());
    s.engine.shutdown().await.unwrap();
}
