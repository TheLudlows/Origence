use super::*;
use crate::{
    error::{AppError, Result},
    jobs::JobPayload,
    service::{Service, decode},
    storage::{BlobStore, DomainTx, Permission, hash, sqlite::SqliteTx},
    types::AuthContext,
};
use serde_json::json;
use tokio::io::AsyncReadExt;

fn changed() -> AppError {
    AppError::Conflict("knowledge review revision, base, or policy changed".into())
}

impl Service {
    pub async fn knowledge_review_policy(
        &self,
        auth: &AuthContext,
        library: Uuid,
    ) -> Result<Value> {
        let mut tx = self.read(auth, Permission::Read).await?;
        let policy = tx.knowledge_review_policy(library).await?;
        tx.commit().await?;
        Ok(json!(policy))
    }

    pub async fn set_knowledge_review_policy(
        &self,
        token: &str,
        workspace: Uuid,
        key: &str,
        library: Uuid,
        input: KnowledgeReviewPolicyUpdate,
    ) -> Result<Value> {
        let auth = self
            .authorize_deployment_workspace(token, workspace)
            .await?;
        let (mut tx, cached) = self
            .command(
                &auth,
                Permission::Write,
                &format!("knowledge_review/policy/{library}"),
                key,
                &json!(input),
            )
            .await?;
        if let Some(cached) = cached {
            return Ok(cached);
        }
        let mut policy = tx.knowledge_review_policy(library).await?;
        if policy.version != input.expected_version {
            return Err(changed());
        }
        if policy.required != input.required {
            policy.required = input.required;
            policy.version = policy.version.checked_add(1).ok_or_else(changed)?;
            tx.write_knowledge_review_policy(library, policy).await?;
            tx.audit("knowledge_review.policy", library, json!(policy))
                .await?;
        }
        Self::finish(tx, json!(policy)).await
    }

    pub async fn upload_review_file(
        &self,
        auth: &AuthContext,
        key: &str,
        name: &str,
        format: &str,
        bytes: &[u8],
    ) -> Result<Value> {
        crate::service::validate_upload(name, format, bytes)?;
        self.read(auth, Permission::Write).await?.rollback().await?;
        let digest = hash(bytes);
        self.engine
            .blobs()
            .put(&Self::blob_key(auth, &digest), bytes.to_vec())
            .await?;
        let (mut tx, cached) = self
            .command(
                auth,
                Permission::Write,
                "knowledge_review/upload",
                key,
                &json!({"name":name,"format":format,"hash":digest}),
            )
            .await?;
        if let Some(cached) = cached {
            return Ok(cached);
        }
        let owner = tx.review_author().await?;
        let file = ReviewFile {
            name: name.into(),
            format: format.into(),
            hash: digest,
            size: bytes.len() as i64,
        };
        let id = tx.put_review_file(owner, &file).await?;
        Self::finish(
            tx,
            json!({"attachment_id":id,"size":file.size,"format":format}),
        )
        .await
    }

    pub async fn create_knowledge_review(
        &self,
        auth: &AuthContext,
        key: &str,
        mut input: NewKnowledgeReview,
    ) -> Result<Value> {
        normalize_environments(&mut input.document)?;
        let (mut tx, cached) = self
            .command(
                auth,
                Permission::Write,
                "knowledge_review/create",
                key,
                &json!(input),
            )
            .await?;
        if let Some(cached) = cached {
            return Ok(cached);
        }
        let library = input.knowledge_base_id;
        tx.require_knowledge_base(Some(library)).await?;
        let author = tx.review_author().await?;
        let original_digest = inspect_document(&mut tx, author, &input.document).await?;
        let base_hash = match (input.asset_id, input.expected_version) {
            (None, None) => None,
            (Some(asset), Some(version)) if (1..i32::MAX).contains(&version) => {
                tx.require_content_owner("asset", asset).await?;
                let view = current_baseline(&mut tx, library, asset, version).await?;
                require_environment_selection(&mut tx, &view, &input.document).await?;
                Some(view.content_hash)
            }
            _ => {
                return Err(AppError::Invalid(
                    "asset_id and a positive expected_version must be supplied together".into(),
                ));
            }
        };
        let draft = Review {
            id: Uuid::new_v4(),
            author,
            knowledge_base_id: library,
            asset_id: input.asset_id,
            base_version: input.expected_version,
            base_hash,
            revision: 1,
            state: "draft".into(),
            publish_job: None,
            publish_asset: None,
            publish_source: None,
            publish_file: None,
        };
        tx.insert_knowledge_review(&draft).await?;
        tx.write_review_revision(draft.id, 1, &input.document, &original_digest)
            .await?;
        Self::finish(
            tx,
            json!({"draft_id":draft.id,"revision":1,"state":"draft","knowledge_base_id":library}),
        )
        .await
    }

    pub async fn edit_knowledge_review(
        &self,
        auth: &AuthContext,
        key: &str,
        id: Uuid,
        mut input: EditKnowledgeReview,
    ) -> Result<Value> {
        normalize_environments(&mut input.document)?;
        let (mut tx, cached) = self
            .command(
                auth,
                Permission::Write,
                &format!("knowledge_review/edit/{id}"),
                key,
                &json!(input),
            )
            .await?;
        if let Some(cached) = cached {
            return Ok(cached);
        }
        let draft = tx.knowledge_review(id).await?;
        tx.require_review_author(draft.author).await?;
        if draft.revision != input.expected_revision || draft.publish_job.is_some() {
            return Err(changed());
        }
        check_baseline(&mut tx, &draft, &input.document).await?;
        let original_digest = inspect_document(&mut tx, draft.author, &input.document).await?;
        let revision = draft.revision.checked_add(1).ok_or_else(changed)?;
        tx.write_review_revision(id, revision, &input.document, &original_digest)
            .await?;
        tx.review_set_state(&draft, "draft", revision).await?;
        tx.audit(
            "knowledge_review.edited",
            id,
            json!({"revision":revision,"previous_revision":draft.revision}),
        )
        .await?;
        Self::finish(
            tx,
            json!({"draft_id":id,"revision":revision,"state":"draft"}),
        )
        .await
    }

    pub async fn knowledge_review_page(
        &self,
        token: &str,
        workspace: Uuid,
        after: Uuid,
        limit: usize,
    ) -> Result<Value> {
        let auth = self
            .authorize_deployment_workspace(token, workspace)
            .await?;
        let mut tx = self.read(&auth, Permission::Read).await?;
        let page = tx.knowledge_review_page(after, limit).await?;
        tx.commit().await?;
        Ok(page)
    }

    pub async fn read_knowledge_review(
        &self,
        auth: &AuthContext,
        id: Uuid,
        revision: Option<i64>,
        after: usize,
    ) -> Result<Value> {
        let mut tx = self.read(auth, Permission::Read).await?;
        let draft = tx.knowledge_review(id).await?;
        require_reader(&mut tx, &draft).await?;
        let can_edit = tx.review_author().await? == draft.author;
        let requested = revision.unwrap_or(draft.revision);
        let entry = tx.review_revision(id, requested).await?;
        let (parts, next, count, evidence, evidence_stale, parser, content_sha256) =
            if let Some(prepared) = &entry.prepared {
                let fresh = evidence_is_live(&mut tx, &prepared.evidence_sources).await?;
                let count = prepared.chunks.len();
                let items: Vec<_> = prepared.chunks.iter().skip(after).take(8).collect();
                let next = after.saturating_add(items.len());
                (
                    json!(items),
                    (next < count).then_some(next),
                    count,
                    fresh.then_some(&prepared.evidence),
                    !fresh,
                    Some(prepared.parser.as_str()),
                    Some(prepared.content_sha256.as_str()),
                )
            } else {
                (json!([]), None, 0, None, false, None, None)
            };
        tx.commit().await?;
        let published = draft.state == "published";
        Ok(
            json!({"draft_id":draft.id,"knowledge_base_id":draft.knowledge_base_id,"author_logical_key":draft.author,
            "asset_id":draft.asset_id,"base_version":draft.base_version,"base_hash":draft.base_hash,
            "revision":requested,"current_revision":draft.revision,"state":draft.state,"can_edit":can_edit,
            "document":{"title":entry.document.title,"format":entry.document.format,"has_attachment":entry.document.attachment_id.is_some(),"applicable_environments":entry.document.applicable_environments},
            "parser":parser,"original_sha256":entry.input_digest,"content_sha256":content_sha256,
            "approval_digest":entry.digest,"decision":entry.decision,"reason":entry.reason,
            "prepare_job_id":entry.prepare_job,"publish_job_id":draft.publish_job,
            "published_asset_id":published.then_some(draft.publish_asset).flatten(),
            "published_source_event_id":published.then_some(draft.publish_source).flatten(),
            "published_file_id":published.then_some(draft.publish_file).flatten(),
            "parts":parts,"part_count":count,"next_after":next,"evidence":evidence,"evidence_stale":evidence_stale}),
        )
    }

    pub async fn review_original(
        &self,
        auth: &AuthContext,
        id: Uuid,
        revision: Option<i64>,
    ) -> Result<Vec<u8>> {
        let mut tx = self.read(auth, Permission::Read).await?;
        let draft = tx.knowledge_review(id).await?;
        require_reader(&mut tx, &draft).await?;
        let revision = revision.unwrap_or(draft.revision);
        let entry = tx.review_revision(id, revision).await?;
        let attachment = if let Some(file) = entry.document.attachment_id {
            Some(tx.review_file(draft.author, file).await?)
        } else {
            None
        };
        tx.commit().await?;
        let bytes = match attachment {
            Some(file) => self.review_blob(auth, &file).await?,
            None => entry
                .document
                .content
                .ok_or(AppError::NotFound)?
                .into_bytes(),
        };
        if hash(&bytes) != entry.input_digest {
            return Err(AppError::Unavailable(
                "review original no longer matches its digest".into(),
            ));
        }
        let mut tx = self.read(auth, Permission::Read).await?;
        let draft = tx.knowledge_review(id).await?;
        require_reader(&mut tx, &draft).await?;
        tx.commit().await?;
        Ok(bytes)
    }

    pub(crate) async fn review_blob(
        &self,
        auth: &AuthContext,
        file: &ReviewFile,
    ) -> Result<Vec<u8>> {
        let size = u64::try_from(file.size).map_err(|_| AppError::NotFound)?;
        if size == 0 || size > crate::parsing::MAX_FILE as u64 {
            return Err(AppError::Unavailable(
                "review attachment exceeds its size limit".into(),
            ));
        }
        let path = self
            .engine
            .blobs()
            .path_for(&Self::blob_key(auth, &file.hash))?;
        let mut bytes = Vec::with_capacity(size as usize);
        tokio::fs::File::open(path)
            .await
            .map_err(anyhow::Error::from)?
            .take(size + 1)
            .read_to_end(&mut bytes)
            .await
            .map_err(anyhow::Error::from)?;
        if bytes.len() as i64 != file.size || hash(&bytes) != file.hash {
            return Err(AppError::Unavailable(
                "review attachment integrity check failed".into(),
            ));
        }
        Ok(bytes)
    }

    pub async fn knowledge_review_action(
        &self,
        auth: &AuthContext,
        key: &str,
        id: Uuid,
        input: KnowledgeReviewAction,
    ) -> Result<Value> {
        let (mut tx, cached) = self
            .command(
                auth,
                Permission::Write,
                &format!("knowledge_review/action/{id}"),
                key,
                &json!(input),
            )
            .await?;
        if let Some(cached) = cached {
            return Ok(cached);
        }
        let draft = tx.knowledge_review(id).await?;
        tx.require_review_author(draft.author).await?;
        if draft.revision != input.expected_revision {
            return Err(changed());
        }
        let entry = tx.review_revision(id, draft.revision).await?;
        let revision = draft.revision;
        let response = match input.action {
            ReviewAction::Submit => {
                if let Some(job) = entry.prepare_job
                    && matches!(draft.state.as_str(), "preparing" | "submitted" | "approved")
                {
                    return Self::finish(
                        tx,
                        json!({"draft_id":id,"revision":revision,"state":draft.state,"job_id":job}),
                    )
                    .await;
                }
                if draft.state != "draft" {
                    return Err(changed());
                }
                check_baseline(&mut tx, &draft, &entry.document).await?;
                let policy = tx.knowledge_review_policy(draft.knowledge_base_id).await?;
                let job = Self::enqueue(
                    &mut tx,
                    JobPayload::PrepareKnowledgeReview {
                        draft: id,
                        revision,
                    },
                    None,
                    None,
                )
                .await?;
                tx.queue_review_preparation(&draft, policy.version, job)
                    .await?;
                tx.audit(
                    "knowledge_review.submitted",
                    id,
                    json!({"revision":revision,"job_id":job,"base_version":draft.base_version}),
                )
                .await?;
                json!({"draft_id":id,"revision":revision,"state":"preparing","job_id":job})
            }
            ReviewAction::Cancel => {
                if !matches!(
                    draft.state.as_str(),
                    "draft" | "preparing" | "submitted" | "approved"
                ) {
                    return Err(changed());
                }
                tx.review_set_state(&draft, "cancelled", revision).await?;
                if draft.state == "preparing"
                    && let Some(job) = entry.prepare_job
                {
                    tx.set_job_action(job, "cancel").await?;
                }
                tx.audit(
                    "knowledge_review.cancelled",
                    id,
                    json!({"revision":revision}),
                )
                .await?;
                json!({"draft_id":id,"revision":revision,"state":"cancelled"})
            }
            ReviewAction::Publish => {
                if let Some(job) = draft.publish_job
                    && matches!(draft.state.as_str(), "queued" | "published")
                {
                    return Self::finish(
                        tx,
                        publication_receipt(
                            &draft,
                            job,
                            draft.publish_asset.ok_or(AppError::NotFound)?,
                        ),
                    )
                    .await;
                }
                if draft.state != "approved" {
                    return Err(changed());
                }
                check_review_snapshot(&mut tx, &draft, &entry).await?;
                let asset = match draft.asset_id {
                    Some(asset) => asset,
                    None => {
                        tx.insert_knowledge_asset(
                            &entry.document.title,
                            Some(draft.knowledge_base_id),
                        )
                        .await?
                    }
                };
                // The ledger needs a stable source ID before native I/O. Its private
                // placeholder holds no content and the public event/view is installed on commit.
                let source = tx
                    .create_event("knowledge_review_pending", "", None)
                    .await?;
                let job = Self::enqueue(
                    &mut tx,
                    JobPayload::Ingest {
                        format: entry.document.format,
                        title: entry.document.title,
                        expected_version: draft.base_version,
                        embedding_profile: self.models.profile.clone(),
                    },
                    Some(asset),
                    Some(source),
                )
                .await?;
                tx.bind_review_publication(&draft, job, asset, source, None)
                    .await?;
                tx.audit(
                    "knowledge_review.publication_requested",
                    id,
                    json!({"revision":revision,"job_id":job,"asset_id":asset}),
                )
                .await?;
                publication_receipt(&draft, job, asset)
            }
        };
        Self::finish(tx, response).await
    }

    pub async fn decide_knowledge_review(
        &self,
        token: &str,
        workspace: Uuid,
        key: &str,
        id: Uuid,
        input: KnowledgeReviewDecision,
    ) -> Result<Value> {
        if input.reason.trim().is_empty()
            || input.reason.len() > 2000
            || input.reason.contains('\0')
        {
            return Err(AppError::Invalid(
                "a review reason of 1–2000 bytes is required".into(),
            ));
        }
        let admin = self
            .authorize_deployment_workspace(token, workspace)
            .await?;
        let (mut tx, cached) = self
            .command(
                &admin,
                Permission::Write,
                &format!("knowledge_review/decision/{id}"),
                key,
                &json!(input),
            )
            .await?;
        if let Some(cached) = cached {
            return Ok(cached);
        }
        let draft = tx.knowledge_review(id).await?;
        let entry = tx.review_revision(id, draft.revision).await?;
        if draft.state != "submitted"
            || draft.revision != input.expected_revision
            || entry.digest.as_deref() != Some(&input.digest)
        {
            return Err(changed());
        }
        if input.approve {
            check_review_snapshot(&mut tx, &draft, &entry).await?;
        }
        let state = if input.approve {
            "approved"
        } else {
            "rejected"
        };
        tx.review_decision(&draft, state, input.reason.trim())
            .await?;
        tx.audit(
            &format!("knowledge_review.{state}"),
            id,
            json!({"revision":draft.revision,"digest":input.digest}),
        )
        .await?;
        Self::finish(
            tx,
            json!({"draft_id":id,"revision":draft.revision,"state":state}),
        )
        .await
    }
}

fn publication_receipt(draft: &Review, job: Uuid, asset: Uuid) -> Value {
    json!({"draft_id":draft.id,"revision":draft.revision,"job_id":job,"asset_id":asset,
        "knowledge_base_id":draft.knowledge_base_id,"state":"accepted"})
}

async fn require_reader(tx: &mut SqliteTx, draft: &Review) -> Result<()> {
    if !tx.review_author().await?.is_nil() {
        tx.require_review_author(draft.author).await?;
    }
    Ok(())
}

async fn inspect_document(
    tx: &mut SqliteTx,
    author: Uuid,
    document: &ReviewDocument,
) -> Result<String> {
    crate::service::validate_knowledge_input(
        &document.title,
        &document.format,
        document.content.as_deref(),
        document.attachment_id.is_some(),
    )?;
    if let Some(id) = document.attachment_id {
        let file = tx.review_file(author, id).await?;
        if file.format != document.format {
            return Err(AppError::Invalid(
                "attachment format differs from draft".into(),
            ));
        }
        Ok(file.hash)
    } else {
        Ok(hash(document.content.as_deref().ok_or(AppError::NotFound)?))
    }
}

pub(crate) async fn review_source(
    tx: &mut SqliteTx,
    asset: Uuid,
    version: Option<i32>,
) -> Result<ReviewSource> {
    let view = tx.asset_view(asset, version).await?;
    Ok(ReviewSource {
        asset,
        version: decode(view["version"].clone())?,
        content_hash: decode(view["content_hash"].clone())?,
        source_event_id: decode(view["source_event_id"].clone())?,
    })
}

async fn current_baseline(
    tx: &mut SqliteTx,
    library: Uuid,
    asset: Uuid,
    version: i32,
) -> Result<ReviewSource> {
    let metadata = tx.asset_metadata(asset).await?;
    if metadata["deleted"] == true
        || metadata["kind"] != "knowledge"
        || metadata["knowledge_base_id"] != json!(library)
        || metadata["current_version"] != version
    {
        return Err(changed());
    }
    review_source(tx, asset, Some(version)).await
}

async fn require_environment_selection(
    tx: &mut SqliteTx,
    baseline: &ReviewSource,
    document: &ReviewDocument,
) -> Result<()> {
    if document.applicable_environments.is_none()
        && !tx
            .published_knowledge_environments(
                baseline.asset,
                baseline.version,
                baseline.source_event_id,
            )
            .await?
            .is_empty()
    {
        return Err(AppError::Invalid(
            "set document.applicable_environments to keep or change the current scope; use [] to remove it".into(),
        ));
    }
    Ok(())
}

pub(crate) async fn check_baseline(
    tx: &mut SqliteTx,
    draft: &Review,
    document: &ReviewDocument,
) -> Result<Option<ReviewSource>> {
    let Some(asset) = draft.asset_id else {
        return Ok(None);
    };
    let source = current_baseline(
        tx,
        draft.knowledge_base_id,
        asset,
        draft.base_version.ok_or_else(changed)?,
    )
    .await?;
    if Some(source.content_hash.as_str()) != draft.base_hash.as_deref() {
        return Err(changed());
    }
    require_environment_selection(tx, &source, document).await?;
    Ok(Some(source))
}

pub(crate) async fn evidence_is_live(tx: &mut SqliteTx, sources: &[ReviewSource]) -> Result<bool> {
    for stored in sources {
        match review_source(tx, stored.asset, Some(stored.version)).await {
            Ok(current)
                if current.content_hash == stored.content_hash
                    && current.source_event_id == stored.source_event_id => {}
            Ok(_) | Err(AppError::NotFound) => return Ok(false),
            Err(error) => return Err(error),
        }
    }
    Ok(true)
}

fn normalize_environments(document: &mut ReviewDocument) -> Result<()> {
    let Some(environments) = &mut document.applicable_environments else {
        return Ok(());
    };
    environments.sort_unstable();
    if environments.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(AppError::Invalid("duplicate applicable environment".into()));
    }
    Ok(())
}

pub(crate) fn seal(draft: &Review, entry: &Revision, plan: &PreparedReview) -> String {
    let mut sealed = json!({"draft":draft.id,"library":draft.knowledge_base_id,"author":draft.author,"asset":draft.asset_id,
        "base_version":draft.base_version,"base_hash":draft.base_hash,"revision":draft.revision,"policy":entry.policy_version,
        "title":entry.document.title,"format":entry.document.format,"attachment":entry.document.attachment_id,
        "original":entry.input_digest,"plan":plan});
    if let Some(environments) = &entry.document.applicable_environments {
        sealed["applicable_environments"] = json!(environments);
    }
    hash(sealed.to_string())
}

pub(crate) async fn check_review_snapshot(
    tx: &mut SqliteTx,
    draft: &Review,
    entry: &Revision,
) -> Result<()> {
    tx.require_live_review_author(draft.author).await?;
    let plan = entry.prepared.as_ref().ok_or_else(changed)?;
    if entry.policy_version
        != Some(
            tx.knowledge_review_policy(draft.knowledge_base_id)
                .await?
                .version,
        )
        || entry.digest.as_deref() != Some(&seal(draft, entry, plan))
        || plan.original_sha256 != entry.input_digest
    {
        return Err(changed());
    }
    check_baseline(tx, draft, &entry.document).await?;
    if !evidence_is_live(tx, &plan.evidence_sources).await? {
        return Err(changed());
    }
    Ok(())
}
