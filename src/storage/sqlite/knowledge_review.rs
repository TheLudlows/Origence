//! Scoped review authority. All methods borrow the caller's transaction.
use super::{read_model, *};
use crate::knowledge_review::{
    PreparedReview, Review, ReviewDocument, ReviewFile, ReviewPolicy, Revision,
};
use crate::types::{KnowledgeEnvironment, SearchHit};
use std::collections::HashSet;

type ReviewedVersion = (Uuid, i32, Uuid);

fn reviewed_version(hit: &SearchHit) -> ReviewedVersion {
    (hit.asset_id, hit.version, hit.source_event_id)
}

impl SqliteTx {
    pub(crate) async fn review_author(&mut self) -> StorageResult<Uuid> {
        self.check_permission(Permission::Write).await?;
        if super::deployment::is_admin_actor(self.principal_id) {
            Ok(Uuid::nil())
        } else {
            self.private_key_id().await
        }
    }

    pub(crate) async fn require_review_author(&mut self, author: Uuid) -> StorageResult<()> {
        if self.review_author().await? != author {
            return Err(StorageError::NotFound);
        }
        Ok(())
    }

    pub(crate) async fn knowledge_review_policy(
        &mut self,
        library: Uuid,
    ) -> StorageResult<ReviewPolicy> {
        self.require_knowledge_base(Some(library)).await?;
        let row: Option<(bool, i64)> = sqlite_db::query_as(
            "SELECT required,version FROM oc_knowledge_review_policies WHERE tenant_id=? AND workspace_id=? AND library=?",
        )
        .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(library)
        .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
        let (required, version) = row.unwrap_or((false, 1));
        Ok(ReviewPolicy { required, version })
    }

    pub(crate) async fn write_knowledge_review_policy(
        &mut self,
        library: Uuid,
        policy: ReviewPolicy,
    ) -> StorageResult<()> {
        sqlite_db::query(
            "INSERT INTO oc_knowledge_review_policies(tenant_id,workspace_id,library,required,version)
             VALUES(?,?,?,?,?) ON CONFLICT(tenant_id,workspace_id,library) DO UPDATE SET required=excluded.required,version=excluded.version",
        )
        .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(library)
        .bind(policy.required).bind(policy.version).execute(&mut *self.tx).await.map_err(sqlite_err)?;
        Ok(())
    }

    pub(crate) async fn require_ordinary_knowledge_write(
        &mut self,
        library: Option<Uuid>,
        asset: Option<Uuid>,
    ) -> StorageResult<()> {
        if let Some(library) = library
            && self.knowledge_review_policy(library).await?.required
        {
            return Err(StorageError::Conflict(
                "knowledge review required; use /v1/knowledge-reviews".into(),
            ));
        }
        if let Some(asset) = asset {
            let current: Option<i32> = sqlite_db::query_scalar(
                "SELECT current_version FROM oc_assets WHERE tenant_id=? AND workspace_id=? AND id=? AND current_version IS NOT NULL",
            )
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(asset)
            .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
            if let Some(version) = current {
                let source: Uuid = sqlite_db::query_scalar(
                    "SELECT source_event_id FROM oc_versions WHERE tenant_id=? AND workspace_id=? AND asset_id=? AND version=?",
                )
                .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(asset).bind(version)
                .fetch_one(&mut *self.tx).await.map_err(sqlite_err)?;
                if !self
                    .published_knowledge_environments(asset, version, source)
                    .await?
                    .is_empty()
                {
                    return Err(StorageError::Conflict(
                        "changing environment-scoped knowledge requires review; use /v1/knowledge-reviews".into(),
                    ));
                }
            }
        }
        Ok(())
    }

    /// The chosen source and version must already be authorized by the caller.
    /// A restore can reuse a source, but never the original publication version.
    pub(crate) async fn published_knowledge_environments(
        &mut self,
        asset: Uuid,
        version: i32,
        source: Uuid,
    ) -> StorageResult<Vec<KnowledgeEnvironment>> {
        let key = (asset, version, source);
        Ok(self
            .published_environments([key])
            .await?
            .remove(&key)
            .unwrap_or_default())
    }

    async fn published_environments(
        &mut self,
        versions: impl IntoIterator<Item = ReviewedVersion>,
    ) -> StorageResult<HashMap<ReviewedVersion, Vec<KnowledgeEnvironment>>> {
        let versions: HashSet<_> = versions.into_iter().collect();
        let sources: Vec<_> = versions.iter().map(|&(_, _, source)| source).collect();
        let rows = read_model::rows_by_ids(
            &mut self.tx,
            self.scope,
            "oc_knowledge_reviews",
            "id,revision,publish_source,publish_asset,base_version,state",
            "publish_source",
            &sources,
        )
        .await?;
        let mut reviews = Vec::new();
        for row in rows {
            if row.try_get::<String>("state").map_err(sqlite_err)? != "published" {
                continue;
            }
            let asset: Uuid = row.try_get("publish_asset").map_err(sqlite_err)?;
            let source: Uuid = row.try_get("publish_source").map_err(sqlite_err)?;
            let base = row
                .try_get::<Option<i32>>("base_version")
                .map_err(sqlite_err)?;
            let Some(version) = base.unwrap_or(0).checked_add(1) else {
                continue;
            };
            let key = (asset, version, source);
            if versions.contains(&key) {
                reviews.push((
                    row.try_get::<Uuid>("id").map_err(sqlite_err)?,
                    row.try_get::<i64>("revision").map_err(sqlite_err)?,
                    key,
                ));
            }
        }
        let mut approved = HashMap::new();
        for batch in reviews.chunks(read_model::READ_KEYS) {
            // Bind exact revisions and read just their environment projection.
            let pairs = vec!["(draft=? AND revision=?)"; batch.len()].join(" OR ");
            let sql = format!(
                "SELECT draft, json_extract(input,'$.applicable_environments') AS environments
                 FROM oc_knowledge_review_revisions
                 WHERE tenant_id=? AND workspace_id=? AND decision='approved' AND ({pairs})"
            );
            let mut select = sqlite_db::query(&sql)
                .bind(self.scope.tenant_id)
                .bind(self.scope.workspace_id);
            for &(draft, revision, _) in batch {
                select = select.bind(draft).bind(revision);
            }
            let rows = select.fetch_all(&mut *self.tx).await.map_err(sqlite_err)?;
            if rows.len() != batch.len() {
                return Err(sqlite_err(sqlite_db::Error::RowNotFound));
            }
            let mut keys: HashMap<_, _> = batch.iter().map(|&(id, _, key)| (id, key)).collect();
            for row in rows {
                let draft: Uuid = row.try_get("draft").map_err(sqlite_err)?;
                let key = keys.remove(&draft).ok_or_else(|| {
                    StorageError::Unavailable("inconsistent published knowledge review".into())
                })?;
                let environments: Option<String> =
                    row.try_get("environments").map_err(sqlite_err)?;
                let environments = environments
                    .map(|value| serde_json::from_str(&value).map_err(review_json))
                    .transpose()?
                    .unwrap_or_default();
                approved.insert(key, environments);
            }
        }
        Ok(approved)
    }

    pub(crate) async fn restrict_knowledge_environment(
        &mut self,
        ids: &mut Vec<Uuid>,
        environment: Option<KnowledgeEnvironment>,
    ) -> StorageResult<()> {
        let Some(environment) = environment else {
            return Ok(());
        };
        let hits = self.visible_hits(ids).await?;
        let mut keys = Vec::new();
        for id in ids.iter() {
            let hit = hits.get(id).ok_or_else(|| {
                StorageError::Unavailable("inconsistent environment candidate".into())
            })?;
            if hit.kind == "knowledge" {
                keys.push(reviewed_version(hit));
            }
        }
        let approved = self.published_environments(keys).await?;
        ids.retain(|id| {
            let hit = &hits[id];
            hit.kind == "knowledge"
                && approved
                    .get(&reviewed_version(hit))
                    .is_some_and(|environments| environments.contains(&environment))
        });
        Ok(())
    }

    pub(crate) async fn verify_knowledge_environments<'a>(
        &mut self,
        hits: impl IntoIterator<Item = &'a mut SearchHit>,
        environment: Option<KnowledgeEnvironment>,
    ) -> StorageResult<()> {
        let Some(environment) = environment else {
            return Ok(());
        };
        let hits: Vec<_> = hits.into_iter().collect();
        let approved = self
            .published_environments(hits.iter().map(|hit| reviewed_version(hit)))
            .await?;
        for hit in hits {
            let applicable = approved
                .get(&reviewed_version(hit))
                .filter(|applicable| hit.kind == "knowledge" && applicable.contains(&environment))
                .ok_or_else(|| StorageError::Conflict("knowledge environment changed".into()))?;
            hit.applicable_environments.clone_from(applicable);
        }
        Ok(())
    }

    pub(crate) async fn put_review_file(
        &mut self,
        author: Uuid,
        file: &ReviewFile,
    ) -> StorageResult<Uuid> {
        let id = Uuid::new_v4();
        sqlite_db::query("INSERT INTO oc_knowledge_review_files(tenant_id,workspace_id,id,author,name,format,hash,size) VALUES(?,?,?,?,?,?,?,?)")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(id).bind(author)
            .bind(&file.name).bind(&file.format).bind(&file.hash).bind(file.size)
            .execute(&mut *self.tx).await.map_err(sqlite_err)?;
        Ok(id)
    }

    pub(crate) async fn review_file(
        &mut self,
        author: Uuid,
        id: Uuid,
    ) -> StorageResult<ReviewFile> {
        let row: Option<(String, String, String, i64)> = sqlite_db::query_as(
            "SELECT name,format,hash,size FROM oc_knowledge_review_files WHERE tenant_id=? AND workspace_id=? AND id=? AND author=?",
        )
        .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(id).bind(author)
        .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
        let (name, format, hash, size) = row.ok_or(StorageError::NotFound)?;
        Ok(ReviewFile {
            name,
            format,
            hash,
            size,
        })
    }

    pub(crate) async fn insert_knowledge_review(&mut self, review: &Review) -> StorageResult<()> {
        sqlite_db::query(
            "INSERT INTO oc_knowledge_reviews(tenant_id,workspace_id,id,library,author,target_asset,base_version,base_hash,revision,state)
             VALUES(?,?,?,?,?,?,?,?,1,'draft')",
        )
        .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(review.id).bind(review.knowledge_base_id)
        .bind(review.author).bind(review.asset_id).bind(review.base_version).bind(review.base_hash.as_deref())
        .execute(&mut *self.tx).await.map_err(sqlite_err)?;
        Ok(())
    }

    pub(crate) async fn knowledge_review(&mut self, id: Uuid) -> StorageResult<Review> {
        let row = sqlite_db::query(
            "SELECT library,author,target_asset,base_version,base_hash,revision,state,publish_job,publish_asset,publish_source,publish_file
             FROM oc_knowledge_reviews WHERE tenant_id=? AND workspace_id=? AND id=?",
        )
        .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(id)
        .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?.ok_or(StorageError::NotFound)?;
        Ok(Review {
            id,
            knowledge_base_id: row.try_get("library").map_err(sqlite_err)?,
            author: row.try_get("author").map_err(sqlite_err)?,
            asset_id: row.try_get("target_asset").map_err(sqlite_err)?,
            base_version: row.try_get("base_version").map_err(sqlite_err)?,
            base_hash: row.try_get("base_hash").map_err(sqlite_err)?,
            revision: row.try_get("revision").map_err(sqlite_err)?,
            state: row.try_get("state").map_err(sqlite_err)?,
            publish_job: row.try_get("publish_job").map_err(sqlite_err)?,
            publish_asset: row.try_get("publish_asset").map_err(sqlite_err)?,
            publish_source: row.try_get("publish_source").map_err(sqlite_err)?,
            publish_file: row.try_get("publish_file").map_err(sqlite_err)?,
        })
    }

    pub(crate) async fn knowledge_review_page(
        &mut self,
        after: Uuid,
        limit: usize,
    ) -> StorageResult<Value> {
        if !(1..=100).contains(&limit) {
            return Err(StorageError::InvalidArgument("invalid review page limit"));
        }
        let rows: Vec<(Uuid, Uuid, i64, String)> = sqlite_db::query_as(
            "SELECT id,library,revision,state FROM oc_knowledge_reviews WHERE tenant_id=? AND workspace_id=?
             AND state IN ('submitted','approved','rejected','queued','published','cancelled') AND id>? ORDER BY id LIMIT ?",
        )
        .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(after).bind(limit+1)
        .fetch_all(&mut *self.tx).await.map_err(sqlite_err)?;
        let next = (rows.len() > limit).then(|| rows[limit - 1].0);
        let items: Vec<_> = rows.into_iter().take(limit).map(|(id,library,revision,state)|
            json!({"draft_id":id,"knowledge_base_id":library,"revision":revision,"state":state})).collect();
        Ok(json!({"items":items,"next_after":next}))
    }

    pub(crate) async fn write_review_revision(
        &mut self,
        id: Uuid,
        revision: i64,
        document: &ReviewDocument,
        digest: &str,
    ) -> StorageResult<()> {
        sqlite_db::query("INSERT INTO oc_knowledge_review_revisions(tenant_id,workspace_id,draft,revision,input,input_digest) VALUES(?,?,?,?,?,?)")
            .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(id).bind(revision)
            .bind(serde_json::to_string(document).map_err(review_json)?).bind(digest)
            .execute(&mut *self.tx).await.map_err(sqlite_err)?;
        Ok(())
    }

    pub(crate) async fn review_revision(
        &mut self,
        id: Uuid,
        revision: i64,
    ) -> StorageResult<Revision> {
        let row = sqlite_db::query(
            "SELECT input,input_digest,policy_version,prepare_job,prepared,digest,decision,reason
             FROM oc_knowledge_review_revisions WHERE tenant_id=? AND workspace_id=? AND draft=? AND revision=?",
        )
        .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(id).bind(revision)
        .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?.ok_or(StorageError::NotFound)?;
        let input: String = row.try_get("input").map_err(sqlite_err)?;
        let plan: Option<String> = row.try_get("prepared").map_err(sqlite_err)?;
        Ok(Revision {
            document: serde_json::from_str(&input).map_err(review_json)?,
            input_digest: row.try_get("input_digest").map_err(sqlite_err)?,
            policy_version: row.try_get("policy_version").map_err(sqlite_err)?,
            prepare_job: row.try_get("prepare_job").map_err(sqlite_err)?,
            prepared: plan
                .map(|p| serde_json::from_str(&p).map_err(review_json))
                .transpose()?,
            digest: row.try_get("digest").map_err(sqlite_err)?,
            decision: row.try_get("decision").map_err(sqlite_err)?,
            reason: row.try_get("reason").map_err(sqlite_err)?,
        })
    }

    pub(crate) async fn review_set_state(
        &mut self,
        review: &Review,
        state: &str,
        revision: i64,
    ) -> StorageResult<()> {
        let changed = sqlite_db::query(
            "UPDATE oc_knowledge_reviews SET state=?,revision=? WHERE tenant_id=? AND workspace_id=? AND id=? AND state=? AND revision=?",
        )
        .bind(state).bind(revision).bind(self.scope.tenant_id).bind(self.scope.workspace_id)
        .bind(review.id).bind(&review.state).bind(review.revision)
        .execute(&mut *self.tx).await.map_err(sqlite_err)?;
        review_changed(changed.rows_affected())
    }

    pub(crate) async fn queue_review_preparation(
        &mut self,
        review: &Review,
        policy: i64,
        job: Uuid,
    ) -> StorageResult<()> {
        let changed = sqlite_db::query(
            "UPDATE oc_knowledge_review_revisions SET policy_version=?,prepare_job=?
             WHERE tenant_id=? AND workspace_id=? AND draft=? AND revision=? AND prepare_job IS NULL",
        )
        .bind(policy).bind(job).bind(self.scope.tenant_id).bind(self.scope.workspace_id)
        .bind(review.id).bind(review.revision).execute(&mut *self.tx).await.map_err(sqlite_err)?;
        review_changed(changed.rows_affected())?;
        self.review_set_state(review, "preparing", review.revision)
            .await
    }

    pub(crate) async fn store_review_preparation(
        &mut self,
        review: &Review,
        job: Uuid,
        plan: &PreparedReview,
        digest: &str,
    ) -> StorageResult<()> {
        let changed = sqlite_db::query(
            "UPDATE oc_knowledge_review_revisions SET prepared=?,digest=? WHERE tenant_id=? AND workspace_id=? AND draft=? AND revision=? AND prepare_job=? AND prepared IS NULL",
        )
        .bind(serde_json::to_string(plan).map_err(review_json)?).bind(digest)
        .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(review.id).bind(review.revision).bind(job)
        .execute(&mut *self.tx).await.map_err(sqlite_err)?;
        review_changed(changed.rows_affected())?;
        self.review_set_state(review, "submitted", review.revision)
            .await
    }

    pub(crate) async fn review_decision(
        &mut self,
        review: &Review,
        state: &str,
        reason: &str,
    ) -> StorageResult<()> {
        let changed = sqlite_db::query(
            "UPDATE oc_knowledge_review_revisions SET decision=?,reason=? WHERE tenant_id=? AND workspace_id=? AND draft=? AND revision=? AND decision IS NULL",
        )
        .bind(state).bind(reason).bind(self.scope.tenant_id).bind(self.scope.workspace_id)
        .bind(review.id).bind(review.revision).execute(&mut *self.tx).await.map_err(sqlite_err)?;
        review_changed(changed.rows_affected())?;
        self.review_set_state(review, state, review.revision).await
    }

    pub(crate) async fn bind_review_publication(
        &mut self,
        review: &Review,
        job: Uuid,
        asset: Uuid,
        source: Uuid,
        file: Option<Uuid>,
    ) -> StorageResult<()> {
        let changed = sqlite_db::query(
            "UPDATE oc_knowledge_reviews SET state='queued',publish_job=?,publish_asset=?,publish_source=?,publish_file=?
             WHERE tenant_id=? AND workspace_id=? AND id=? AND revision=? AND state='approved' AND publish_job IS NULL",
        )
        .bind(job).bind(asset).bind(source).bind(file).bind(self.scope.tenant_id).bind(self.scope.workspace_id)
        .bind(review.id).bind(review.revision).execute(&mut *self.tx).await.map_err(sqlite_err)?;
        review_changed(changed.rows_affected())
    }

    pub(crate) async fn review_for_publication(
        &mut self,
        job: Uuid,
    ) -> StorageResult<Option<Review>> {
        let id: Option<Uuid> = sqlite_db::query_scalar(
            "SELECT id FROM oc_knowledge_reviews WHERE tenant_id=? AND workspace_id=? AND publish_job=?",
        )
        .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(job)
        .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
        match id {
            Some(id) => self.knowledge_review(id).await.map(Some),
            None => Ok(None),
        }
    }

    pub(crate) async fn unpublished_review_asset(&mut self, asset: Uuid) -> StorageResult<bool> {
        sqlite_db::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM oc_knowledge_reviews WHERE tenant_id=? AND workspace_id=? AND publish_asset=? AND state<>'published')",
        )
        .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(asset)
        .fetch_one(&mut *self.tx).await.map_err(sqlite_err)
    }

    pub(crate) async fn review_candidate_ids(
        &mut self,
        library: Uuid,
        except: Option<Uuid>,
        limit: usize,
    ) -> StorageResult<Vec<Uuid>> {
        sqlite_db::query_scalar(
            "SELECT id FROM oc_assets WHERE tenant_id=? AND workspace_id=? AND kind='knowledge' AND knowledge_base_id=?
             AND id<>? AND NOT deleted AND current_version IS NOT NULL ORDER BY id LIMIT ?",
        )
        .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(library).bind(except.unwrap_or_default()).bind(limit)
        .fetch_all(&mut *self.tx).await.map_err(sqlite_err)
    }
}

fn review_changed(rows: u64) -> StorageResult<()> {
    if rows != 1 {
        return Err(StorageError::Conflict(
            "knowledge review state changed".into(),
        ));
    }
    Ok(())
}

fn review_json(_: serde_json::Error) -> StorageError {
    StorageError::Unavailable("invalid stored knowledge review".into())
}

impl SqliteTx {
    pub(crate) async fn require_live_review_author(&mut self, author: Uuid) -> StorageResult<()> {
        if author.is_nil() {
            return Ok(());
        }
        let live: bool = sqlite_db::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM oc_api_keys WHERE tenant_id=? AND workspace_id=? AND logical_key_id=? AND NOT revoked)",
        )
        .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(author)
        .fetch_one(&mut *self.tx).await.map_err(sqlite_err)?;
        if !live {
            return Err(StorageError::NotFound);
        }
        Ok(())
    }

    pub(crate) async fn review_for_preparation(
        &mut self,
        job: Uuid,
    ) -> StorageResult<Option<(Review, i64)>> {
        let row: Option<(Uuid, i64)> = sqlite_db::query_as(
            "SELECT draft,revision FROM oc_knowledge_review_revisions WHERE tenant_id=? AND workspace_id=? AND prepare_job=?",
        ).bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(job)
            .fetch_optional(&mut *self.tx).await.map_err(sqlite_err)?;
        match row {
            Some((id, revision)) => Ok(Some((self.knowledge_review(id).await?, revision))),
            None => Ok(None),
        }
    }

    pub(crate) async fn complete_review_publication(
        &mut self,
        draft: &Review,
        entry: &Revision,
        version: i32,
    ) -> StorageResult<()> {
        let file = match entry.document.attachment_id {
            Some(id) => {
                let file = self.review_file(draft.author, id).await?;
                Some(
                    self.insert_file_inner(&file.name, &file.format, &file.hash, file.size)
                        .await?,
                )
            }
            None => None,
        };
        let source = draft.publish_source.ok_or(StorageError::NotFound)?;
        let changed = sqlite_db::query(
            "UPDATE oc_events SET kind='knowledge',content=?,file_id=? WHERE tenant_id=? AND workspace_id=? AND id=? AND state='active' AND kind='knowledge_review_pending'",
        )
        .bind(entry.document.content.as_deref().unwrap_or("")).bind(file)
        .bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(source)
        .execute(&mut *self.tx).await.map_err(sqlite_err)?;
        review_changed(changed.rows_affected())?;
        let changed = sqlite_db::query(
            "UPDATE oc_knowledge_reviews SET state='published',publish_file=? WHERE tenant_id=? AND workspace_id=? AND id=? AND revision=? AND state='queued'",
        )
        .bind(file).bind(self.scope.tenant_id).bind(self.scope.workspace_id).bind(draft.id).bind(draft.revision)
        .execute(&mut *self.tx).await.map_err(sqlite_err)?;
        review_changed(changed.rows_affected())?;
        self.audit("knowledge_review.published",draft.id,json!({"revision":draft.revision,"job_id":draft.publish_job,"version":version,"source_event_id":source})).await
    }
}
