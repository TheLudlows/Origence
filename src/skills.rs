//! Explicit Skill review workflow. Candidate generation never publishes.
use crate::{
    error::{AppError, Result},
    parsing,
    service::Service,
    skill::{
        SkillCandidateInput, SkillDiscovery, SkillDiscoveryHit, SkillDiscoveryInput, SkillPackage,
        SkillReviewInput, SkillReviewPacket,
    },
    storage::{DomainTx, Permission, StorageError},
    types::AuthContext,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use uuid::Uuid;

const MAX_DISCOVERY_SCAN: usize = 64;
const MAX_DISCOVERY_QUERY_BYTES: usize = 1024;
const MAX_DISCOVERY_QUERY_TERMS: usize = 24;
const MAX_DISCOVERY_RESULTS: usize = 20;

impl Service {
    pub async fn deployment_skill_reviews(
        &self,
        auth: &AuthContext,
        after: Uuid,
        limit: usize,
    ) -> Result<Value> {
        let mut tx = self.read(auth, Permission::Read).await?;
        let result = tx.deployment_skill_reviews(after, limit).await?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn save_skill_candidate(
        &self,
        auth: &AuthContext,
        id: Uuid,
        expected_revision: u32,
        input: SkillCandidateInput,
    ) -> Result<Value> {
        let mut tx = self.write(auth, Permission::Write).await?;
        let revision = tx
            .save_skill_candidate(id, expected_revision, &input)
            .await?;
        tx.commit().await?;
        Ok(json!({"candidate_id":id,"revision":revision}))
    }
    pub async fn skill_candidate(&self, auth: &AuthContext, id: Uuid) -> Result<Value> {
        let mut tx = self.read(auth, Permission::Write).await?;
        let result = tx.skill_candidate(id).await?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn submit_skill_review(
        &self,
        auth: &AuthContext,
        candidate: Uuid,
        review: Uuid,
        input: SkillReviewInput,
    ) -> Result<SkillReviewPacket> {
        let mut tx = self.write(auth, Permission::Write).await?;
        let result = tx.submit_skill_review(candidate, review, &input).await?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn skill_review(&self, auth: &AuthContext, review: Uuid) -> Result<Value> {
        let mut tx = self.read(auth, Permission::Read).await?;
        let result = tx.skill_review(review).await?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn decide_skill_review(
        &self,
        auth: &AuthContext,
        review: Uuid,
        digest: &str,
        approve: bool,
    ) -> Result<Value> {
        let mut tx = self.write(auth, Permission::Write).await?;
        tx.decide_skill_review(review, digest, approve).await?;
        tx.commit().await?;
        Ok(json!({"review_id":review,"approved":approve}))
    }
    pub async fn publish_skill(
        &self,
        auth: &AuthContext,
        review: Uuid,
        digest: &str,
    ) -> Result<SkillPackage> {
        let mut tx = self.write(auth, Permission::Write).await?;
        let result = tx.publish_skill(review, digest).await?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn discover_skills(
        &self,
        auth: &AuthContext,
        input: SkillDiscoveryInput,
    ) -> Result<SkillDiscovery> {
        let query = input.query.trim();
        let limit = input.limit.unwrap_or(10);
        if query.is_empty()
            || input.query.len() > MAX_DISCOVERY_QUERY_BYTES
            || input.query.contains('\0')
            || !(1..=MAX_DISCOVERY_RESULTS).contains(&limit)
        {
            return Err(AppError::Invalid(
                "invalid Skill discovery query or limit".into(),
            ));
        }
        let lexical = parsing::lexical(query);
        let terms: BTreeSet<_> = lexical
            .split_whitespace()
            .take(MAX_DISCOVERY_QUERY_TERMS)
            .collect();
        let mut tx = self.read(auth, Permission::Read).await?;
        let mut candidates = tx.published_skill_versions(MAX_DISCOVERY_SCAN + 1).await?;
        let scan_exhausted = candidates.len() > MAX_DISCOVERY_SCAN;
        candidates.truncate(MAX_DISCOVERY_SCAN);

        let mut hits = Vec::new();
        let mut previous = None;
        for (skill_id, version) in candidates {
            if previous.replace(skill_id) == Some(skill_id) {
                continue;
            }
            let package = match tx.skill_package(skill_id, version).await {
                Ok(package) => package,
                Err(StorageError::NotFound | StorageError::Forbidden) => continue,
                Err(error) => return Err(error.into()),
            };
            let manifest = package.manifest;
            let exact_name = manifest.name.eq_ignore_ascii_case(query);
            let metadata = parsing::lexical(&format!("{} {}", manifest.name, manifest.description));
            let words: BTreeSet<_> = metadata.split_whitespace().collect();
            let matched_terms = terms
                .intersection(&words)
                .map(|term| (*term).to_owned())
                .collect::<Vec<_>>();
            if exact_name || !matched_terms.is_empty() {
                hits.push(SkillDiscoveryHit {
                    skill_id,
                    version,
                    name: manifest.name,
                    description: manifest.description,
                    exact_name,
                    matched_terms,
                });
            }
        }
        hits.sort_by(|a, b| {
            b.exact_name
                .cmp(&a.exact_name)
                .then(b.matched_terms.len().cmp(&a.matched_terms.len()))
                .then(a.name.cmp(&b.name))
                .then(a.skill_id.cmp(&b.skill_id))
        });
        hits.truncate(limit);
        tx.commit().await?;
        Ok(SkillDiscovery {
            hits,
            scan_exhausted,
        })
    }

    pub async fn skill_package(
        &self,
        auth: &AuthContext,
        id: Uuid,
        version: u32,
    ) -> Result<SkillPackage> {
        let mut tx = self.read(auth, Permission::Read).await?;
        let result = tx.skill_package(id, version).await?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn withdraw_skill(
        &self,
        auth: &AuthContext,
        id: Uuid,
        version: u32,
    ) -> Result<Value> {
        let mut tx = self.write(auth, Permission::Write).await?;
        tx.withdraw_skill(id, version).await?;
        tx.commit().await?;
        Ok(json!({"skill_id":id,"version":version,"withdrawn":true}))
    }
}
