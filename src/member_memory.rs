//! Explicit member-authored long-term memories.
use crate::{
    error::{AppError, Result},
    long_term_memory::{
        FACT_SCAN_LIMIT, MAX_RECALL_PER_KIND, fact_query_terms, matched_fact_terms,
    },
    memory_identity::MemoryIdentity,
    parsing,
    service::{ReadAccess, Service},
    storage::{Permission, sqlite::SqliteTx, traits::DomainTx},
    types::AuthContext,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

const MAX_CONTENT_BYTES: usize = 4096;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MemberMemoryInput {
    pub identity: MemoryIdentity,
    pub content: String,
    pub expected_version: i32,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MemberMemoryQuery {
    pub query: String,
    pub limit: Option<usize>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MemberMemoryWithdrawal {
    pub expected_version: i32,
}

#[derive(Debug, Serialize)]
pub struct MemberMemory {
    pub memory_id: Uuid,
    pub owner_logical_key_id: Uuid,
    pub identity: MemoryIdentity,
    pub version: i32,
    pub content: String,
}

#[derive(Debug, Serialize)]
pub struct MemberMemoryRecall {
    pub memories: Vec<MemberMemory>,
    pub scan_exhausted: bool,
}

pub(crate) struct AuthoredMemoryMatches {
    pub(crate) ranked: Vec<(MemberMemory, usize)>,
    pub(crate) scanned: usize,
    pub(crate) exhausted: bool,
}

impl Service {
    pub async fn save_member_memory(
        &self,
        auth: &AuthContext,
        key: &str,
        input: MemberMemoryInput,
    ) -> Result<Value> {
        if input.expected_version < 0
            || input.content.trim().is_empty()
            || input.content.contains('\0')
            || input.content.len() > MAX_CONTENT_BYTES
        {
            return Err(AppError::Invalid(
                "invalid member memory content or version".into(),
            ));
        }
        input
            .identity
            .validate()
            .map_err(|_| AppError::Invalid("invalid member memory identity".into()))?;
        let terms = parsing::lexical(&input.content);
        let (mut tx, cached) = self
            .command(
                auth,
                Permission::Write,
                "member_memory.save",
                key,
                &json!(&input),
            )
            .await?;
        let owner = tx.private_key_id().await?;
        if let Some(receipt) = cached {
            tx.commit().await?;
            return Ok(receipt);
        }
        let (id, version) = tx
            .save_member_memory(
                owner,
                &input.identity,
                input.expected_version,
                &input.content,
                &terms,
            )
            .await?;
        tx.audit("member_memory.saved", id, json!({"version": version}))
            .await?;
        Self::finish(tx, json!({"memory_id":id,"version":version})).await
    }

    pub async fn withdraw_member_memory(
        &self,
        auth: &AuthContext,
        key: &str,
        id: Uuid,
        input: MemberMemoryWithdrawal,
    ) -> Result<Value> {
        if input.expected_version < 1 {
            return Err(AppError::Invalid("invalid member memory version".into()));
        }
        let (mut tx, cached) = self
            .command(
                auth,
                Permission::Write,
                "member_memory.withdraw",
                key,
                &json!({"memory_id":id,"expected_version":input.expected_version}),
            )
            .await?;
        let owner = tx.private_key_id().await?;
        if let Some(receipt) = cached {
            tx.commit().await?;
            return Ok(receipt);
        }
        let version = tx
            .withdraw_member_memory(owner, id, input.expected_version)
            .await?;
        tx.audit("member_memory.withdrawn", id, json!({"version": version}))
            .await?;
        Self::finish(tx, json!({"memory_id":id,"version":version})).await
    }

    pub async fn member_memory(
        &self,
        auth: &AuthContext,
        id: Uuid,
        version: Option<i32>,
    ) -> Result<MemberMemory> {
        self.read_member_memory(ReadAccess::Workspace(auth), id, version)
            .await
    }

    pub(crate) async fn read_member_memory(
        &self,
        access: ReadAccess<'_>,
        id: Uuid,
        version: Option<i32>,
    ) -> Result<MemberMemory> {
        let member = matches!(&access, ReadAccess::Workspace(..));
        let mut tx = self.read_with_access(access, Permission::Read).await?;
        let owner = if member {
            Some(tx.private_key_id().await?)
        } else {
            None
        };
        let result = tx.member_memory(id, owner, version).await?;
        tx.commit().await?;
        Ok(result)
    }

    pub(crate) async fn inspect_member_memories(
        &self,
        token: &str,
        workspace: Uuid,
        after: Uuid,
        limit: usize,
    ) -> Result<Value> {
        if !(1..=100).contains(&limit) {
            return Err(AppError::Invalid("invalid member memory page size".into()));
        }
        let mut tx = self
            .read_with_access(
                ReadAccess::Deployment { token, workspace },
                Permission::Read,
            )
            .await?;
        let mut ids = tx.member_memory_ids(after, limit + 1).await?;
        let more = ids.len() > limit;
        ids.truncate(limit);
        let next = ids.last().copied().filter(|_| more);
        let mut items = Vec::with_capacity(ids.len());
        for id in ids {
            items.push(tx.member_memory(id, None, None).await?);
        }
        tx.commit().await?;
        Ok(json!({"items":items,"next_after":next}))
    }

    pub async fn recall_member_memories(
        &self,
        auth: &AuthContext,
        input: MemberMemoryQuery,
    ) -> Result<MemberMemoryRecall> {
        self.recall_authored_memories(auth, input, None).await
    }

    pub(crate) async fn recall_authored_memories(
        &self,
        auth: &AuthContext,
        input: MemberMemoryQuery,
        identity: Option<&MemoryIdentity>,
    ) -> Result<MemberMemoryRecall> {
        let limit = input.limit.unwrap_or(10);
        if input.query.trim().is_empty()
            || input.query.len() > MAX_CONTENT_BYTES
            || !(1..=MAX_RECALL_PER_KIND).contains(&limit)
        {
            return Err(AppError::Invalid(
                "invalid member memory query or limit".into(),
            ));
        }
        let lexical = parsing::lexical(&input.query);
        let mut tx = self.read(auth, Permission::Read).await?;
        let matches = tx
            .authored_memory_matches(&lexical, limit, identity)
            .await?;
        tx.commit().await?;
        Ok(MemberMemoryRecall {
            memories: matches
                .ranked
                .into_iter()
                .map(|(memory, _)| memory)
                .collect(),
            scan_exhausted: matches.exhausted,
        })
    }
}

impl SqliteTx {
    pub(crate) async fn authored_memory_matches(
        &mut self,
        lexical: &str,
        limit: usize,
        identity: Option<&MemoryIdentity>,
    ) -> Result<AuthoredMemoryMatches> {
        let owner = self.private_key_id().await?;
        let mut candidates = self
            .member_memory_terms(owner, FACT_SCAN_LIMIT + 1, identity)
            .await?;
        let exhausted = candidates.len() > FACT_SCAN_LIMIT;
        candidates.truncate(FACT_SCAN_LIMIT);
        let scanned = candidates.len();
        let terms = fact_query_terms(lexical);
        let mut ranked: Vec<_> = candidates
            .into_iter()
            .filter_map(|(id, body)| {
                let score = matched_fact_terms(&terms, &body);
                (score > 0).then_some((id, score))
            })
            .collect();
        ranked.sort_by(|(a, left), (b, right)| right.cmp(left).then(a.cmp(b)));
        let mut matches = Vec::new();
        for (id, score) in ranked.into_iter().take(limit) {
            matches.push((self.member_memory(id, Some(owner), None).await?, score));
        }
        Ok(AuthoredMemoryMatches {
            ranked: matches,
            scanned,
            exhausted,
        })
    }
}
