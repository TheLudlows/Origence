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
            let (current, text) = chunks.remove(0);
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

#[tokio::test]
async fn published_originals_and_derived_generations_have_independent_lifetimes() {
    let dir = tempfile::tempdir().unwrap();
    let compiler = Arc::new(SyntheticCompiler::default());
    let s = open(dir.path())
        .await
        .with_derived_compiler(DerivedKind::Wiki, compiler.clone());
    let r = Room::create(&s).await;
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
            expected_revision: 0,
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
            expected_revision: 0,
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
    // Reopen against the same original and sealed generation; unavailable graph never poisoned Wiki.
    s.engine.shutdown().await.unwrap();
    drop(s);
    let s = open(dir.path())
        .await
        .with_derived_compiler(DerivedKind::Wiki, compiler);
    assert_eq!(read(&s, &r, "either").await[0].generation, g);
    assert!(read(&s, &r, "joint").await.is_empty());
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
            expected_revision: 1,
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
            expected_revision: 2,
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
    let s = open(dir.path()).await;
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
    s.engine.shutdown().await.unwrap();
}

#[tokio::test]
async fn failed_switch_rolls_back_manifest_and_index_then_retry_activates_once() {
    let dir = tempfile::tempdir().unwrap();
    let s = open(dir.path())
        .await
        .with_derived_compiler(DerivedKind::Wiki, Arc::new(SyntheticCompiler::default()));
    let r = Room::create(&s).await;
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
