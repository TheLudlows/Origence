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
        r.library,
        DerivedKind::Wiki,
        0,
        true,
        "synthetic-v1",
    )
    .await
    .unwrap();
    assert!(!worker::process_next(&s).await.unwrap()); // enabling never backfills the earlier original
    s.set_derived_policy(
        &r.admin,
        r.space,
        r.library,
        DerivedKind::Graph,
        0,
        true,
        "missing-compiler",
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
        r.library,
        DerivedKind::Wiki,
        1,
        false,
        "synthetic-v1",
    )
    .await
    .unwrap();
    s.set_derived_policy(
        &admin,
        r.space,
        r.library,
        DerivedKind::Wiki,
        2,
        true,
        "synthetic-v1",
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
