//! Synthetic review authority and actual AnySeek lifecycle tests.
#[path = "derived_lifecycle.rs"]
mod derived_lifecycle;
#[path = "graph_257.rs"]
mod graph_257;
#[path = "wiki_derived.rs"]
mod wiki_derived;
use origence::{
    error::AppError,
    knowledge_review::{
        EditKnowledgeReview, KnowledgeReviewAction, KnowledgeReviewDecision,
        KnowledgeReviewPolicyUpdate, NewKnowledgeReview, ReviewAction, ReviewDocument,
    },
    models::Models,
    service::Service,
    storage::{JobQueue, Scope},
    types::{ApplicabilityLabels, AuthContext, KnowledgeInput},
    worker,
};
use serde_json::Value;
use std::path::Path;
use uuid::Uuid;

struct Room {
    auth: AuthContext,
    token: String,
    admin: String,
    space: Uuid,
    library: Uuid,
    labels: Option<ApplicabilityLabels>,
}

fn id(row: &Value, key: &str) -> Uuid {
    row[key].as_str().unwrap().parse().unwrap()
}

impl Room {
    async fn create(s: &Service) -> Self {
        let scope = Scope {
            tenant_id: Uuid::new_v4(),
            workspace_id: Uuid::new_v4(),
        };
        let token = s
            .engine
            .relational()
            .create_key_workspace(scope, "Knowledge review")
            .await
            .unwrap()
            .token;
        let auth = s.auth(&token).await.unwrap();
        let admin = s
            .engine
            .relational()
            .rotate_deployment_admin()
            .await
            .unwrap();
        let library = id(
            &s.create_knowledge_base(&auth, "library", "Operations")
                .await
                .unwrap(),
            "knowledge_base_id",
        );
        Self {
            auth,
            token,
            admin,
            space: scope.workspace_id,
            library,
            labels: None,
        }
    }
    async fn policy(&self, s: &Service, version: i64, required: bool) {
        s.set_knowledge_review_policy(
            &self.admin,
            self.space,
            &Uuid::new_v4().to_string(),
            self.library,
            KnowledgeReviewPolicyUpdate {
                required,
                expected_version: version,
            },
        )
        .await
        .unwrap();
    }
    async fn approve(
        &self,
        s: &Service,
        asset: Option<Uuid>,
        version: Option<i32>,
        text: &str,
    ) -> Uuid {
        let draft = id(
            &s.create_knowledge_review(
                &self.auth,
                &Uuid::new_v4().to_string(),
                NewKnowledgeReview {
                    knowledge_base_id: self.library,
                    asset_id: asset,
                    expected_version: version,
                    document: ReviewDocument {
                        applicability_labels: self.labels.clone(),
                        title: "Operations handbook".into(),
                        format: "text".into(),
                        content: Some(text.into()),
                        attachment_id: None,
                    },
                },
            )
            .await
            .unwrap(),
            "draft_id",
        );
        let prep = s
            .knowledge_review_action(
                &self.auth,
                "submit",
                draft,
                KnowledgeReviewAction {
                    expected_revision: 1,
                    action: ReviewAction::Submit,
                },
            )
            .await
            .unwrap();
        assert!(worker::process_next(s).await.unwrap());
        assert_eq!(
            s.job(&self.auth, id(&prep, "job_id")).await.unwrap()["outcome"],
            "review_ready"
        );
        let review = s
            .read_knowledge_review(&self.auth, draft, None, 0)
            .await
            .unwrap();
        s.decide_knowledge_review(
            &self.admin,
            self.space,
            &Uuid::new_v4().to_string(),
            draft,
            KnowledgeReviewDecision {
                expected_revision: 1,
                digest: review["approval_digest"].as_str().unwrap().into(),
                approve: true,
                reason: "Read exact synthetic revision".into(),
            },
        )
        .await
        .unwrap();
        draft
    }
    async fn publish(&self, s: &Service, draft: Uuid, key: &str) -> Value {
        s.knowledge_review_action(
            &self.auth,
            key,
            draft,
            KnowledgeReviewAction {
                expected_revision: 1,
                action: ReviewAction::Publish,
            },
        )
        .await
        .unwrap()
    }
}

#[cfg(feature = "embedded-anyseek")]
async fn open(path: &Path) -> Service {
    Service::open_embedded(path, Models::disabled())
        .await
        .unwrap()
}
#[cfg(not(feature = "embedded-anyseek"))]
async fn open(path: &Path) -> Service {
    Service::open_with_anyseek(path, Models::disabled(), crate::config())
        .await
        .unwrap()
}

#[tokio::test]
#[cfg_attr(
    not(feature = "embedded-anyseek"),
    ignore = "requires the isolated real AnySeek fixture"
)]
async fn tagged_review_update_requires_an_explicit_applicability_choice() {
    let dir = tempfile::tempdir().unwrap();
    let service = open(dir.path()).await;
    let mut room = Room::create(&service).await;
    room.labels = Some(
        serde_json::from_value(serde_json::json!({"environment":["production"],"region":["cn"]}))
            .unwrap(),
    );
    let first = room
        .approve(&service, None, None, "scopechoice first")
        .await;
    let asset = id(&room.publish(&service, first, "scope-v1").await, "asset_id");
    assert!(worker::process_next(&service).await.unwrap());

    let omitted = ReviewDocument {
        title: "Operations handbook".into(),
        format: "text".into(),
        content: Some("scopechoice incoming edit".into()),
        attachment_id: None,
        applicability_labels: None,
    };
    let result = service
        .create_knowledge_review(
            &room.auth,
            "scope-new-omitted",
            NewKnowledgeReview {
                knowledge_base_id: room.library,
                asset_id: Some(asset),
                expected_version: Some(1),
                document: omitted.clone(),
            },
        )
        .await;
    assert!(matches!(result, Err(AppError::Invalid(message))
        if message.contains("document.applicability_labels")));

    let keep = room
        .approve(&service, Some(asset), Some(1), "scopechoice keeps scope")
        .await;
    let result = service
        .edit_knowledge_review(
            &room.auth,
            "scope-revision-omitted",
            keep,
            EditKnowledgeReview {
                expected_revision: 1,
                document: omitted,
            },
        )
        .await;
    assert!(matches!(result, Err(AppError::Invalid(message))
        if message.contains("document.applicability_labels")));
    assert_eq!(
        service.get(&room.auth, asset, None).await.unwrap()["version"],
        1
    );
    room.publish(&service, keep, "scope-v2").await;
    assert!(worker::process_next(&service).await.unwrap());

    let search = |environment: Option<&str>| {
        serde_json::from_value(serde_json::json!({
            "query": "scopechoice", "knowledge_base_id": room.library, "applicability_labels": environment.map_or_else(|| serde_json::json!({}), |value| serde_json::json!({"environment": [value],"region":["cn"]})),
        }))
        .unwrap()
    };
    assert_eq!(
        service
            .search(&room.auth, search(Some("production")))
            .await
            .unwrap()["hits"][0]["version"],
        2
    );
    room.labels = Some(ApplicabilityLabels::default());
    let clear = room
        .approve(&service, Some(asset), Some(2), "scopechoice removes scope")
        .await;
    assert_eq!(
        service.get(&room.auth, asset, None).await.unwrap()["applicability_labels"],
        serde_json::json!({"environment":["production"],"region":["cn"]})
    );
    room.publish(&service, clear, "scope-v3").await;
    assert!(worker::process_next(&service).await.unwrap());
    assert_eq!(
        service
            .search(&room.auth, search(Some("production")))
            .await
            .unwrap()["hits"],
        serde_json::json!([])
    );
    assert_eq!(
        service.search(&room.auth, search(None)).await.unwrap()["hits"][0]["version"],
        3
    );
    assert_eq!(
        service.get(&room.auth, asset, Some(2)).await.unwrap()["applicability_labels"],
        serde_json::json!({"environment":["production"],"region":["cn"]})
    );
    service.engine.shutdown().await.unwrap();
}

#[tokio::test]
#[cfg_attr(
    not(feature = "embedded-anyseek"),
    ignore = "requires the isolated real AnySeek fixture"
)]
async fn reviewed_publication_rechecks_policy_and_recovers_same_job() {
    let dir = tempfile::tempdir().unwrap();
    let mut service = open(dir.path()).await;
    let mut room = Room::create(&service).await;
    let normal = service
        .knowledge(
            &room.auth,
            "queued-direct",
            KnowledgeInput {
                title: "Unreviewed handbook".into(),
                format: "text".into(),
                content: Some("review lifecycle older direct write".into()),
                file_id: None,
                asset_id: None,
                expected_version: None,
                knowledge_base_id: Some(room.library),
            },
        )
        .await
        .unwrap();
    room.policy(&service, 1, true).await;
    assert!(worker::process_next(&service).await.unwrap());
    assert_eq!(
        service
            .job(&room.auth, id(&normal, "job_id"))
            .await
            .unwrap()["state"],
        "superseded"
    );
    assert!(matches!(
        service.get(&room.auth, id(&normal, "asset_id"), None).await,
        Err(AppError::NotFound)
    ));

    let first = room
        .approve(
            &service,
            None,
            None,
            "recoveryhandbook limits deliveries to 100 units",
        )
        .await;
    let (one, two) = tokio::join!(
        room.publish(&service, first, "publish-a"),
        room.publish(&service, first, "publish-b")
    );
    assert_eq!(one, two);
    let asset = id(&one, "asset_id");
    let job = id(&one, "job_id");
    let queued = service
        .read_knowledge_review(&room.auth, first, None, 0)
        .await
        .unwrap();
    assert_eq!(queued["can_edit"], false);
    assert_eq!(queued["can_manage_job"], true);
    let claim = service.engine.queue().claim_next().await.unwrap().unwrap();
    assert_eq!(claim.job_id, job);
    let placeholder = claim.source.unwrap();
    assert!(service.source_event(&room.auth, placeholder).await.is_err());
    assert!(
        service
            .inspect_content_source(&room.admin, room.space, placeholder)
            .await
            .is_err()
    );
    // Leave the attempt in processing. Reopening must recover that same job ID.
    service.engine.shutdown().await.unwrap();
    drop(service);
    service = open(dir.path()).await;
    room.auth = service.auth(&room.token).await.unwrap();
    assert!(worker::process_next(&service).await.unwrap());
    assert_eq!(
        service.job(&room.auth, job).await.unwrap()["result"]["version"],
        1
    );
    assert_eq!(room.publish(&service, first, "publish-a").await, one);
    assert_eq!(
        service.source_event(&room.auth, placeholder).await.unwrap()["kind"],
        "knowledge"
    );

    let stale = room
        .approve(
            &service,
            Some(asset),
            Some(1),
            "recoveryhandbook limits deliveries to 99 units",
        )
        .await;
    let changed = room
        .approve(
            &service,
            Some(asset),
            Some(1),
            "recoveryhandbook limits deliveries to 80 units",
        )
        .await;
    let (proposal, competitor) = tokio::join!(
        room.publish(&service, changed, "proposal"),
        room.publish(&service, stale, "competitor")
    );
    assert!(worker::process_next(&service).await.unwrap());
    assert!(worker::process_next(&service).await.unwrap());
    let current = service.get(&room.auth, asset, None).await.unwrap();
    assert_eq!(current["version"], 2);
    let mut publications = 0;
    for (draft, receipt) in [(changed, proposal), (stale, competitor)] {
        let job = id(&receipt, "job_id");
        let result = service.job(&room.auth, job).await.unwrap();
        let review = service
            .read_knowledge_review(&room.auth, draft, None, 0)
            .await
            .unwrap();
        if result["state"] == "completed" {
            publications += 1;
            assert_eq!(current["content"], review["parts"][0]["content"]);
            assert_eq!(
                current["source_event_id"],
                review["published_source_event_id"]
            );
        } else {
            assert_eq!(result["state"], "superseded");
            assert!(review["published_source_event_id"].is_null());
            assert!(matches!(
                service
                    .job_action(&room.auth, "retry-loser", job, "retry")
                    .await,
                Err(AppError::Conflict(_))
            ));
        }
    }
    assert_eq!(publications, 1);
    assert!(service.get(&room.auth, asset, Some(3)).await.is_err());

    let cancelled = room
        .approve(
            &service,
            Some(asset),
            Some(2),
            "recoveryhandbook limits deliveries to 60 units",
        )
        .await;
    let cancelling = room.publish(&service, cancelled, "cancel-once").await;
    let job = id(&cancelling, "job_id");
    service
        .job_action(&room.auth, "cancel-mutation", job, "cancel")
        .await
        .unwrap();
    assert!(matches!(
        service
            .job_action(&room.auth, "cancelled-retry", job, "retry")
            .await,
        Err(AppError::Conflict(_))
    ));
    assert_eq!(
        service.get(&room.auth, asset, None).await.unwrap()["version"],
        2
    );

    let withdrawn = room
        .approve(
            &service,
            Some(asset),
            Some(2),
            "recoveryhandbook limits deliveries to 70 units",
        )
        .await;
    let withdrawal = room.publish(&service, withdrawn, "withdraw-baseline").await;
    let source = id(&current, "source_event_id");
    service
        .delete(&room.auth, "withdraw-source", source, "event")
        .await
        .unwrap();
    while worker::process_next(&service).await.unwrap() {}
    let settled = service
        .job(&room.auth, id(&withdrawal, "job_id"))
        .await
        .unwrap();
    assert!(matches!(
        settled["state"].as_str(),
        Some("failed" | "superseded")
    ));
    service.engine.shutdown().await.unwrap();
    drop(service);
    service = open(dir.path()).await;
    room.auth = service.auth(&room.token).await.unwrap();
    assert_eq!(
        room.publish(&service, withdrawn, "withdraw-baseline").await,
        withdrawal
    );
    assert!(!worker::process_next(&service).await.unwrap());
    assert!(service.get(&room.auth, asset, None).await.is_err());
    assert_eq!(
        service.get(&room.auth, asset, Some(1)).await.unwrap()["version"],
        1
    );
    let revoked = room
        .approve(&service, None, None, "revoked review fixture")
        .await;
    let pending = room.publish(&service, revoked, "revoked-author").await;
    service
        .revoke_deployment_workspace_key(&room.admin, room.space, room.auth.id)
        .await
        .unwrap();
    assert!(
        service
            .read_knowledge_review(&room.auth, revoked, None, 0)
            .await
            .is_err()
    );
    while worker::process_next(&service).await.unwrap() {}
    let job = service
        .inspect_job(&room.admin, room.space, id(&pending, "job_id"))
        .await
        .unwrap();
    assert_eq!(job["state"], "failed");
    assert!(
        service
            .inspect_asset(&room.admin, room.space, id(&pending, "asset_id"), None)
            .await
            .is_err()
    );
    service.engine.shutdown().await.unwrap();
}

#[cfg(not(feature = "embedded-anyseek"))]
#[tokio::test]
#[ignore = "requires the isolated real AnySeek fixture"]
async fn policy_change_after_native_staging_preserves_the_old_version() {
    use std::{sync::Arc, time::Duration};
    use tokio::sync::Notify;
    let (proxy_url, traffic, proxy) = crate::publication_proxy(false).await;
    let config = origence::storage::anyseek::AnySeekConfig::new(
        &proxy_url,
        &std::env::var("OC_ANYSEEK_API_KEY").unwrap(),
    )
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let service = Service::open_with_anyseek(dir.path(), Models::disabled(), config)
        .await
        .unwrap();
    let room = Room::create(&service).await;
    let first = room
        .approve(
            &service,
            None,
            None,
            "stagedreviewhandbook is limited to 100 units",
        )
        .await;
    let first = room.publish(&service, first, "v1").await;
    let asset = id(&first, "asset_id");
    assert!(worker::process_next(&service).await.unwrap());
    let second = room
        .approve(
            &service,
            Some(asset),
            Some(1),
            "stagedreviewhandbook is limited to 80 units",
        )
        .await;
    let second = room.publish(&service, second, "v2").await;
    let (staged, resume) = (Arc::new(Notify::new()), Arc::new(Notify::new()));
    traffic.lock().unwrap().hold_publication = Some((staged.clone(), resume.clone()));
    let task = tokio::spawn({
        let service = service.clone();
        async move { worker::process_next(&service).await }
    });
    tokio::time::timeout(Duration::from_secs(15), staged.notified())
        .await
        .unwrap();
    assert_eq!(
        service.get(&room.auth, asset, None).await.unwrap()["version"],
        1
    );
    room.policy(&service, 1, true).await;
    resume.notify_one();
    assert!(task.await.unwrap().unwrap());
    assert_eq!(
        service
            .job(&room.auth, id(&second, "job_id"))
            .await
            .unwrap()["state"],
        "superseded"
    );
    assert_eq!(
        service.get(&room.auth, asset, None).await.unwrap()["version"],
        1
    );
    assert!(service.get(&room.auth, asset, Some(2)).await.is_err());
    service.engine.shutdown().await.unwrap();
    proxy.abort();
}

#[cfg(not(feature = "embedded-anyseek"))]
#[tokio::test]
#[ignore = "requires the isolated real AnySeek fixture"]
async fn review_index_fault_retains_old_content_and_one_retry_version() {
    use std::time::Duration;
    let (url, traffic, proxy) = crate::publication_proxy(false).await;
    let config = origence::storage::anyseek::AnySeekConfig::new(
        &url,
        &std::env::var("OC_ANYSEEK_API_KEY").unwrap(),
    )
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let service = Service::open_with_anyseek(dir.path(), Models::disabled(), config)
        .await
        .unwrap();
    let room = Room::create(&service).await;
    room.policy(&service, 1, true).await;
    let draft = room
        .approve(&service, None, None, "faultfixture limit is 100 units")
        .await;
    let first = room.publish(&service, draft, "v1").await;
    let asset = id(&first, "asset_id");
    assert!(worker::process_next(&service).await.unwrap());
    let draft = room
        .approve(
            &service,
            Some(asset),
            Some(1),
            "faultfixture limit is 80 units",
        )
        .await;
    let receipt = room.publish(&service, draft, "v2").await;
    let job = id(&receipt, "job_id");
    traffic.lock().unwrap().reject_review_index_writes = true;
    assert!(worker::process_next(&service).await.unwrap());
    let state = service.job(&room.auth, job).await.unwrap();
    assert!(matches!(
        state["state"].as_str(),
        Some("retry_wait" | "failed")
    ));
    assert_eq!(
        service.get(&room.auth, asset, None).await.unwrap()["version"],
        1
    );
    assert!(service.get(&room.auth, asset, Some(2)).await.is_err());
    traffic.lock().unwrap().reject_review_index_writes = false;
    if state["state"] == "failed" {
        service
            .job_action(&room.auth, "retry-v2", job, "retry")
            .await
            .unwrap();
    } else {
        tokio::time::sleep(Duration::from_millis(2200)).await;
    }
    assert!(worker::process_next(&service).await.unwrap());
    assert_eq!(
        service.job(&room.auth, job).await.unwrap()["result"]["version"],
        2
    );
    assert_eq!(room.publish(&service, draft, "repeat-v2").await, receipt);
    assert_eq!(
        service.get(&room.auth, asset, None).await.unwrap()["content"],
        "faultfixture limit is 80 units"
    );
    assert!(service.get(&room.auth, asset, Some(3)).await.is_err());
    service.engine.shutdown().await.unwrap();
    proxy.abort();
}

#[cfg(feature = "embedded-anyseek")]
#[tokio::test]
async fn review_recovers_same_job_after_embedded_index_shutdown() {
    use origence::storage::Lifecycle;
    use std::time::Duration;
    let dir = tempfile::tempdir().unwrap();
    let service = open(dir.path()).await;
    let mut room = Room::create(&service).await;
    room.policy(&service, 1, true).await;
    room.labels = Some(
        serde_json::from_value(serde_json::json!({"environment":["production"],"region":["cn"]}))
            .unwrap(),
    );
    let draft = room
        .approve(
            &service,
            None,
            None,
            "embeddedfaultreview limit is 100 units",
        )
        .await;
    let first = room.publish(&service, draft, "v1").await;
    let asset = id(&first, "asset_id");
    assert!(worker::process_next(&service).await.unwrap());
    room.labels = Some(
        serde_json::from_value(serde_json::json!({"environment":["staging"],"region":["cn"]}))
            .unwrap(),
    );
    let draft = room
        .approve(
            &service,
            Some(asset),
            Some(1),
            "embeddedfaultreview limit is 80 units",
        )
        .await;
    let receipt = room.publish(&service, draft, "v2").await;
    let job = id(&receipt, "job_id");
    // Close the real embedded index and leave SQLite available to observe failure settlement.
    service.engine.vector().shutdown().await.unwrap();
    let attempt = worker::process_next(&service).await;
    assert!(!matches!(attempt, Ok(false)));
    let state = service.job(&room.auth, job).await.unwrap();
    assert!(matches!(
        state["state"].as_str(),
        Some("retry_wait" | "failed")
    ));
    service.engine.relational().shutdown().await.unwrap();
    drop(service);
    let service = open(dir.path()).await;
    room.auth = service.auth(&room.token).await.unwrap();
    assert_eq!(
        service.get(&room.auth, asset, None).await.unwrap()["version"],
        1
    );
    assert!(service.get(&room.auth, asset, Some(2)).await.is_err());
    let scoped = |environment: &str| {
        serde_json::from_value(serde_json::json!({
        "query": "embeddedfaultreview", "knowledge_base_id": room.library, "applicability_labels": {"environment": [environment],"region":["cn"]},
    })).unwrap()
    };
    assert_eq!(
        service
            .search(&room.auth, scoped("production"))
            .await
            .unwrap()["hits"][0]["version"],
        1
    );
    assert_eq!(
        service.search(&room.auth, scoped("staging")).await.unwrap()["hits"],
        serde_json::json!([])
    );
    if state["state"] == "failed" {
        service
            .job_action(&room.auth, "retry-v2", job, "retry")
            .await
            .unwrap();
    } else {
        tokio::time::sleep(Duration::from_millis(2200)).await;
    }
    assert!(worker::process_next(&service).await.unwrap());
    assert_eq!(
        service.job(&room.auth, job).await.unwrap()["result"]["version"],
        2
    );
    assert_eq!(room.publish(&service, draft, "repeat-v2").await, receipt);
    assert_eq!(
        service
            .search(&room.auth, scoped("production"))
            .await
            .unwrap()["hits"],
        serde_json::json!([])
    );
    assert_eq!(
        service.search(&room.auth, scoped("staging")).await.unwrap()["hits"][0]["version"],
        2
    );
    assert!(service.get(&room.auth, asset, Some(3)).await.is_err());
    service.engine.shutdown().await.unwrap();
}
