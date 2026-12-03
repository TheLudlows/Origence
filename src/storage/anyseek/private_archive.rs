//! Private archive collections have no route through workspace asset retrieval.
use super::*;
use crate::session::{ArchiveDomain, ArchivedEvidence, ArchivedTurnBody, SessionTurnInput};

const NATIVE_FORMAT: &str = "origence-private-archive-v2";
const NATIVE_FIELDS: &[&str] = &["archive", "kind", "session", "turn", "source", "sequence"];
const RECORD_BYTES: usize = 1024 * 1024;
const GROUPS_PER_READ: usize = 16;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NativeArchiveTurn {
    pub(crate) session: Uuid,
    pub(crate) turn: Uuid,
    pub(crate) source: Uuid,
    pub(crate) created_by: Uuid,
    pub(crate) created_at: i64,
    pub(crate) sequence: i64,
    pub(crate) request_hash: String,
    pub(crate) evidence: Vec<ArchivedEvidence>,
    pub(crate) body: ArchivedTurnBody,
}

impl NativeArchiveTurn {
    pub(crate) fn thread_id(&self) -> Uuid {
        let (client, thread) = self
            .body
            .client_thread
            .map_or(("unassigned", Uuid::nil()), |thread| {
                (thread.client.storage_name(), thread.thread_id)
            });
        crate::graph::entity_id(&format!(
            "archive-thread-v1:{}:{client}:{thread}",
            self.session
        ))
    }

    fn validate(&self) -> StorageResult<()> {
        let input = SessionTurnInput {
            turn_id: self.turn,
            question: self.body.question.clone(),
            answer: self.body.answer.clone(),
            used_evidence: self
                .evidence
                .iter()
                .map(|item| item.reference.clone())
                .collect(),
            evidence_use: self.body.evidence_use,
            client_thread: self.body.client_thread,
        };
        if self.session.is_nil()
            || self.source.is_nil()
            || self.created_by.is_nil()
            || self.created_at <= 0
            || !(1..i64::MAX).contains(&self.sequence)
            || input.validate().is_err()
            || self.evidence.iter().any(|item| item.validate().is_err())
            || self.request_hash
                != hash(json!({"session_id":self.session,"input":input}).to_string())
        {
            return Err(invalid_archive());
        }
        Ok(())
    }
}

fn native_collection(domain: ArchiveDomain) -> String {
    let digest = hash(format!("{NATIVE_FORMAT}:{}", domain.collection()));
    format!("pr_{}", &digest[..60])
}

fn archive_group(session: Uuid, turn: Uuid) -> String {
    format!("t{}", hash(format!("{session}:{turn}")))
}

fn archive_digest(domain: ArchiveDomain, payload: &Value) -> String {
    hash(
        json!([
            domain.scope.tenant_id,
            domain.scope.workspace_id,
            domain.owner,
            payload
        ])
        .to_string(),
    )
}

#[derive(Clone, Copy)]
pub(crate) enum ArchiveQuery<'a> {
    Keyword(&'a str),
    Vector(&'a [f32]),
}

impl ArchiveQuery<'_> {
    fn request(self, filters: Vec<Value>, fields: &[&str], limit: usize) -> Value {
        let mut request = json!({"filter":filters,"fields":fields,"length":limit,"count":true});
        match self {
            Self::Keyword(terms) => {
                request["query"] = json!(terms);
                request["operator"] = json!("and");
                request["search_fields"] = json!(["terms"]);
            }
            Self::Vector(vector) => {
                request["query_vector"] = json!(vector);
                request["all"] = json!(true);
            }
        }
        request
    }
}

struct ArchiveHits {
    hits: Vec<Value>,
    count: usize,
}

struct ArchiveGroup {
    version: Option<u64>,
    records: Vec<Value>,
}

struct ArchivePageEntry {
    group: String,
    turn: Uuid,
    source: Uuid,
    sequence: i64,
}

impl ArchiveGroup {
    fn pair(&self, group: &str) -> StorageResult<(&Value, &Value)> {
        let find = |id: &str, kind: &str| {
            self.records
                .iter()
                .find(|record| archive_member(record, id, group, kind))
                .ok_or_else(invalid_archive)
        };
        Ok((find(group, "body")?, find(&format!("{group}s"), "search")?))
    }
}

fn invalid_archive() -> StorageError {
    StorageError::Unavailable("private archive contents failed integrity verification".into())
}

fn archive_records(group: &str, body: Value, search: Value) -> StorageResult<Value> {
    for document in [&body, &search] {
        if serde_json::to_vec(document)
            .map_err(|_| invalid_archive())?
            .len()
            > RECORD_BYTES
        {
            return Err(invalid("private archive record exceeds 1 MiB"));
        }
    }
    Ok(json!([
        {"record_id":group,"document":body},
        {"record_id":format!("{group}s"),"document":search}
    ]))
}

fn archive_member(record: &Value, id: &str, group: &str, kind: &str) -> bool {
    record["record_id"] == id
        && record["version"] == 1
        && record["document"]["kind"] == kind
        && record["document"]["archive"] == group
}

fn decode_archive_group(
    domain: ArchiveDomain,
    identity: (Uuid, Uuid),
    group: &str,
    snapshot: &ArchiveGroup,
    seen_in_index: bool,
    admitting: bool,
) -> StorageResult<Option<NativeArchiveTurn>> {
    let withdrawn = || {
        if admitting {
            Err(StorageError::NotFound)
        } else {
            Ok(None)
        }
    };
    match (snapshot.version, snapshot.records.as_slice()) {
        (None, []) if !seen_in_index => return Ok(None),
        (Some(2), []) => return withdrawn(),
        (Some(1), [record]) if archive_member(record, group, group, "withdrawn") => {
            if native_identity(record)? != identity {
                return Err(invalid_archive());
            }
            return withdrawn();
        }
        (Some(1), [_, _]) => {}
        _ => return Err(invalid_archive()),
    }
    let (canonical, search) = snapshot.pair(group)?;
    if native_identity(canonical)? != identity || native_identity(search)? != identity {
        return Err(invalid_archive());
    }
    let document = &canonical["document"];
    let mut payload = search["document"]["metadata"].clone();
    let metadata = payload.as_object_mut().ok_or_else(invalid_archive)?;
    if metadata
        .insert("body".into(), document["body"].clone())
        .is_some()
    {
        return Err(invalid_archive());
    }
    let digest = archive_digest(domain, &payload);
    let archive: NativeArchiveTurn =
        serde_json::from_value(payload).map_err(|_| invalid_archive())?;
    archive.validate()?;
    if (archive.session, archive.turn) != identity
        || document["source"] != archive.source.to_string()
        || document["sequence"] != archive.sequence
        || document["digest"] != digest
    {
        return Err(invalid_archive());
    }
    Ok(Some(archive))
}

fn receipt_sequence(
    result: &Value,
    group: &str,
    epoch: u64,
    nonce: &str,
    version: u64,
    records: usize,
) -> Option<u64> {
    let receipt = &result["receipt"];
    if result["atomic"] != true
        || result["operation_id"]["epoch"] != epoch
        || result["operation_id"]["nonce"] != nonce
        || receipt["group_id"] != group
        || receipt["group_version"] != version
        || receipt["record_count"] != records
    {
        return None;
    }
    receipt["seq"].as_u64().filter(|seq| *seq > 0)
}

impl AnySeekFullTextStore {
    pub(crate) async fn archive_backend_version(&self) -> StorageResult<String> {
        let (status, value) = self.request_inner(None, Request::Live, &mut None).await?;
        if !status.is_success() {
            return Err(unavailable());
        }
        value
            .as_str()
            .or_else(|| value["version"].as_str())
            .map(str::to_owned)
            .ok_or_else(unavailable)
    }

    async fn archive_request(
        &self,
        domain: ArchiveDomain,
        collection: &str,
        request: Request,
    ) -> StorageResult<(StatusCode, Value)> {
        self.request_collection(Some(domain.scope), Some(collection), request, &mut None)
            .await
    }

    async fn archive_query(
        &self,
        domain: ArchiveDomain,
        collection: &str,
        query: Value,
    ) -> StorageResult<ArchiveHits> {
        let (status, mut value) = self
            .archive_request(domain, collection, Request::Query(query))
            .await?;
        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(transient());
        }
        if !status.is_success() {
            return Err(unavailable());
        }
        let visible_seq = value["visible_seq"].as_u64().ok_or_else(invalid_archive)?;
        let count = value["count_total"]
            .as_u64()
            .and_then(|count| usize::try_from(count).ok())
            .ok_or_else(invalid_archive)?;
        let Value::Array(hits) = value["hits"].take() else {
            return Err(invalid_archive());
        };
        if count < hits.len() || (count > 0 && visible_seq == 0) {
            return Err(invalid_archive());
        }
        Ok(ArchiveHits { hits, count })
    }

    fn private_config(&self) -> Value {
        let mut config = json!({
            "index_name":NATIVE_FORMAT,"tokenizer":"TantivySimpleV1",
            "text_normalization":"None","stop_words":"None",
            "schema":[
                {"field":"archive","field_type":"String","store":true,"index_lexical":false,"index_vector":false,"filterable":true,"boost":1.0},
                {"field":"kind","field_type":"String","store":true,"index_lexical":false,"index_vector":false,"filterable":true,"boost":1.0},
                {"field":"body","field_type":"Json","store":true,"index_lexical":false,"index_vector":false,"filterable":false,"boost":1.0},
                {"field":"terms","field_type":"Text","store":false,"index_lexical":true,"index_vector":false,"filterable":false,"boost":1.0}
            ]
        });
        {
            let schema = config["schema"].as_array_mut().unwrap();
            for (field, field_type) in [
                ("session", "String"),
                ("turn", "String"),
                ("source", "String"),
                ("sequence", "Int"),
            ] {
                schema.push(json!({
                    "field":field,"field_type":field_type,"store":true,
                    "index_lexical":false,"index_vector":false,"filterable":true,"boost":1.0
                }));
            }
            for (field, field_type) in [("digest", "String"), ("metadata", "Json")] {
                schema.push(json!({
                    "field":field,"field_type":field_type,"store":true,
                    "index_lexical":false,"index_vector":false,"filterable":false,"boost":1.0
                }));
            }
        }
        if let Some((_, dimension)) = &self.embedding {
            config["vector"] = json!({"dimensions":dimension});
            config["schema"].as_array_mut().unwrap().push(json!({
                "field":"vector","field_type":"Json","store":false,
                "index_lexical":false,"index_vector":true,"filterable":false,"boost":1.0
            }));
        }
        config
    }

    pub(crate) async fn native_archive_collection(
        &self,
        domain: ArchiveDomain,
        create: bool,
    ) -> StorageResult<bool> {
        // The pinned engine admits only one collection recovery operation per
        // collection. Concurrent first writers recheck after the initializer.
        let _provisioning = if create {
            Some(self.native_archive_provisioning.lock().await)
        } else {
            None
        };
        self.archive_collection(domain, &native_collection(domain), create)
            .await
    }

    async fn archive_collection(
        &self,
        domain: ArchiveDomain,
        id: &str,
        create: bool,
    ) -> StorageResult<bool> {
        let (mut status, mut info) = self.archive_request(domain, id, Request::Info).await?;
        let absent = if status == StatusCode::FORBIDDEN {
            let (listed, collections) = self.archive_request(domain, id, Request::List).await?;
            if !listed.is_success() {
                return Err(unavailable());
            }
            let collections = collections.as_array().ok_or_else(unavailable)?;
            if collections.iter().any(|item| !item["id"].is_string()) {
                return Err(unavailable());
            }
            if collections.iter().any(|item| item["id"] == id) {
                // Another request may have provisioned it after the first Info.
                (status, info) = self.archive_request(domain, id, Request::Info).await?;
                false
            } else {
                true
            }
        } else {
            status == StatusCode::NOT_FOUND
        };
        if absent && !create {
            return Ok(false);
        }
        let config = self.private_config();
        let profile = self.embedding.as_ref().map(|(p, _)| p);
        if absent {
            let epoch = operation_epoch()?;
            let nonce = format!(
                "private-init:{}",
                hash(json!([id, &config, profile]).to_string())
            );
            let create_result = self
                .archive_request(
                    domain,
                    id,
                    Request::Create(json!({
                        "operation_id":{"epoch":epoch,"nonce":nonce},"collection_id":id,
                        "config":config,"embedding_space_id":profile
                    })),
                )
                .await;
            (status, info) = self.archive_request(domain, id, Request::Info).await?;
            if !status.is_success() {
                create_result?;
            }
        }
        if !status.is_success() {
            return Err(unavailable());
        }
        if info["schema"] != config["schema"]
            || info["name"] != config["index_name"]
            || info["text_normalization"] != "None"
            || info["analysis"]["tokenizer"] != "TantivySimpleV1"
            || info["analysis"]["stop_words"] != "None"
            || info["embedding_space_id"] != json!(profile)
            || info["vector_dimensions"] != config["vector"]["dimensions"]
        {
            return Err(invalid_archive());
        }
        Ok(true)
    }

    async fn read_archive_group(
        &self,
        domain: ArchiveDomain,
        group: &str,
    ) -> StorageResult<ArchiveGroup> {
        self.read_archive_groups(domain, &[group])
            .await?
            .and_then(|mut snapshots| snapshots.pop())
            .ok_or_else(unavailable)
    }

    async fn read_archive_groups(
        &self,
        domain: ArchiveDomain,
        groups: &[&str],
    ) -> StorageResult<Option<Vec<ArchiveGroup>>> {
        let (status, mut value) = self
            .archive_request(
                domain,
                &native_collection(domain),
                Request::ReadGroups(json!({
                    "group_ids":groups,"fields":[
                        "archive","kind","session","turn","source","sequence","body","digest","metadata"
                    ]
                })),
            )
            .await?;
        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(transient());
        }
        if status == StatusCode::BAD_REQUEST {
            // The pinned protocol uses this status for an over-budget group read.
            return Ok(None);
        }
        if !status.is_success() {
            return Err(unavailable());
        }
        let seq = value["visible_seq"].as_u64().ok_or_else(invalid_archive)?;
        let snapshots = value["groups"]
            .as_array_mut()
            .filter(|snapshots| snapshots.len() == groups.len())
            .ok_or_else(invalid_archive)?;
        snapshots
            .iter_mut()
            .zip(groups)
            .map(|(snapshot, &group)| {
                if snapshot["group_id"] != group {
                    return Err(invalid_archive());
                }
                let Value::Array(records) = snapshot["records"].take() else {
                    return Err(invalid_archive());
                };
                let version = match snapshot.get("group_version") {
                    Some(Value::Null) if records.is_empty() => None,
                    Some(version) => Some(
                        version
                            .as_u64()
                            .filter(|v| (1..=seq).contains(v))
                            .ok_or_else(invalid_archive)?,
                    ),
                    None => return Err(invalid_archive()),
                };
                Ok(ArchiveGroup { version, records })
            })
            .collect::<StorageResult<Vec<_>>>()
            .map(Some)
    }

    async fn require_native_collection(&self, domain: ArchiveDomain) -> StorageResult<()> {
        if !self.native_archive_collection(domain, false).await? {
            return Err(StorageError::Unavailable(
                "private archive collection unavailable".into(),
            ));
        }
        Ok(())
    }

    /// Offline restore proof for a registered turn absent from the directory.
    pub(crate) async fn absent_archive_version(
        &self,
        domain: ArchiveDomain,
        session: Uuid,
        turn: Uuid,
    ) -> StorageResult<Option<u64>> {
        let group = archive_group(session, turn);
        let snapshot = self.read_archive_group(domain, &group).await?;
        if decode_archive_group(domain, (session, turn), &group, &snapshot, false, false)?.is_some()
        {
            return Err(invalid_archive());
        }
        Ok(snapshot.version)
    }

    pub(crate) async fn native_archive_read(
        &self,
        domain: ArchiveDomain,
        session: Uuid,
        turn: Uuid,
    ) -> StorageResult<Option<NativeArchiveTurn>> {
        self.read_native_archive(domain, session, turn, false, false)
            .await
    }

    pub(crate) async fn native_archive_for_admission(
        &self,
        domain: ArchiveDomain,
        session: Uuid,
        turn: Uuid,
    ) -> StorageResult<Option<NativeArchiveTurn>> {
        self.read_native_archive(domain, session, turn, false, true)
            .await
    }

    /// An index hit proves the group once existed. Withdrawals keep a group
    /// witness, including when the first write was fenced before it committed.
    pub(crate) async fn native_archive_read_candidate(
        &self,
        domain: ArchiveDomain,
        session: Uuid,
        turn: Uuid,
    ) -> StorageResult<Option<NativeArchiveTurn>> {
        self.read_native_archive(domain, session, turn, true, false)
            .await
    }

    async fn read_native_archive(
        &self,
        domain: ArchiveDomain,
        session: Uuid,
        turn: Uuid,
        seen_in_index: bool,
        admitting: bool,
    ) -> StorageResult<Option<NativeArchiveTurn>> {
        let group = archive_group(session, turn);
        let snapshot = self.read_archive_group(domain, &group).await?;
        decode_archive_group(
            domain,
            (session, turn),
            &group,
            &snapshot,
            seen_in_index,
            admitting,
        )
    }

    pub(crate) async fn native_archive_source(
        &self,
        domain: ArchiveDomain,
        session: Uuid,
        source: Uuid,
    ) -> StorageResult<Option<NativeArchiveTurn>> {
        let ArchiveHits { hits, count, .. } = self
            .archive_query(
                domain,
                &native_collection(domain),
                json!({
                    "query":"","fields":NATIVE_FIELDS,"length":2,"count":true,
                    "filter":[filter("kind",["body".into()]),filter("source",[source.to_string()])]
                }),
            )
            .await?;
        if count == 0 {
            return Ok(None);
        }
        if count != 1 || hits.len() != 1 {
            return Err(invalid_archive());
        }
        let (found_session, turn, found_source, sequence) = native_directory_hit(&hits[0])?;
        if found_session != session || found_source != source {
            return Err(invalid_archive());
        }
        let found = self
            .native_archive_read_candidate(domain, session, turn)
            .await?;
        if found
            .as_ref()
            .is_some_and(|archive| archive.source != source || archive.sequence != sequence)
        {
            return Err(invalid_archive());
        }
        Ok(found)
    }

    pub(crate) async fn native_archive_write(
        &self,
        domain: ArchiveDomain,
        archive: &NativeArchiveTurn,
        terms: String,
        embedding: Option<Vec<f32>>,
    ) -> StorageResult<NativeArchiveTurn> {
        archive.validate()?;
        let group = archive_group(archive.session, archive.turn);
        let mut metadata = json!(archive);
        let digest = archive_digest(domain, &metadata);
        let body = metadata
            .as_object_mut()
            .and_then(|fields| fields.remove("body"))
            .ok_or_else(invalid_archive)?;
        let canonical = json!({
            "archive": group, "kind": "body", "session": archive.session, "turn": archive.turn,
            "source": archive.source, "sequence": archive.sequence, "body": body,
            "digest": digest
        });
        let mut projection = json!({
            "archive": group, "kind": "search", "session": archive.session, "turn": archive.turn,
            "metadata": metadata, "terms": terms
        });
        if let Some(vector) = embedding {
            projection["vector"] = json!(vector);
        }
        let records = archive_records(&group, canonical, projection)?;
        let epoch = operation_epoch()?;
        let nonce = format!("private-archive:{group}");
        let response = self
            .archive_request(
                domain,
                &native_collection(domain),
                Request::ReplaceGroup(json!({
                    "operation_id":{"epoch":epoch,"nonce":nonce},"group_id":group,
                    "expected_group_version":0,"records":records
                })),
            )
            .await;
        if let Some(live) = self
            .native_archive_read(domain, archive.session, archive.turn)
            .await?
        {
            if live.request_hash != archive.request_hash {
                return Err(StorageError::Conflict(
                    "session turn identity reused with different input".into(),
                ));
            }
            return Ok(live);
        }
        let (status, value) = response?;
        if status == StatusCode::CONFLICT
            || status.is_success()
                && receipt_sequence(&value, &group, epoch, &nonce, 1, 2).is_some()
        {
            return Err(StorageError::NotFound);
        }
        Err(transient())
    }

    pub(crate) async fn native_archive_page(
        &self,
        domain: ArchiveDomain,
        session: Uuid,
        after: i64,
        limit: usize,
    ) -> StorageResult<(Option<i64>, Vec<NativeArchiveTurn>)> {
        if after >= i64::MAX - 1 {
            self.require_native_collection(domain).await?;
            return Ok((None, Vec::new()));
        }
        let ArchiveHits { hits, count, .. } = self.archive_query(domain, &native_collection(domain), json!({
            "query":"","fields":NATIVE_FIELDS,"length":limit,"count":true,
            "filter":[filter("kind",["body".into()]),filter("session",[session.to_string()]),
                {"Int":{"field":"sequence","filter":{"start":after + 1,"end":i64::MAX}}}],
            "sort":[{"field":"sequence","order":"Ascending"}]
        })).await?;
        if hits.len() != count.min(limit) {
            return Err(invalid_archive());
        }
        let mut next = None;
        let mut directory = Vec::with_capacity(hits.len());
        let mut seen = HashSet::with_capacity(hits.len());
        for hit in &hits {
            let (found_session, turn, source, sequence) = native_directory_hit(hit)?;
            if found_session != session || sequence <= next.unwrap_or(after) || !seen.insert(turn) {
                return Err(invalid_archive());
            }
            next = Some(sequence);
            directory.push(ArchivePageEntry {
                group: archive_group(session, turn),
                turn,
                source,
                sequence,
            });
        }
        let mut pending: Vec<_> = (0..directory.len())
            .step_by(GROUPS_PER_READ)
            .rev()
            .map(|start| start..(start + GROUPS_PER_READ).min(directory.len()))
            .collect();
        let mut turns = Vec::with_capacity(directory.len());
        while let Some(batch) = pending.pop() {
            let entries = &directory[batch.clone()];
            let groups: Vec<_> = entries.iter().map(|entry| entry.group.as_str()).collect();
            let Some(snapshots) = self.read_archive_groups(domain, &groups).await? else {
                if batch.len() == 1 {
                    return Err(unavailable());
                }
                let middle = batch.start + batch.len() / 2;
                // Revisit the left half first to preserve directory order.
                pending.push(middle..batch.end);
                pending.push(batch.start..middle);
                continue;
            };
            for (entry, snapshot) in entries.iter().zip(snapshots) {
                if let Some(archive) = decode_archive_group(
                    domain,
                    (session, entry.turn),
                    &entry.group,
                    &snapshot,
                    true,
                    false,
                )? {
                    if archive.source != entry.source || archive.sequence != entry.sequence {
                        return Err(invalid_archive());
                    }
                    turns.push(archive);
                }
            }
        }
        Ok((next, turns))
    }

    pub(crate) async fn native_archive_search(
        &self,
        domain: ArchiveDomain,
        query: ArchiveQuery<'_>,
        limit: usize,
    ) -> StorageResult<(usize, Vec<(Uuid, f64)>)> {
        let request = query.request(
            vec![filter("kind", ["search".to_owned()])],
            NATIVE_FIELDS,
            limit,
        );
        let ArchiveHits { hits, count, .. } = self
            .archive_query(domain, &native_collection(domain), request)
            .await?;
        if hits.len() > limit {
            return Err(invalid_archive());
        }
        let mut seen = HashSet::new();
        let mut out = Vec::with_capacity(hits.len());
        for hit in hits {
            let record = &hit["record"];
            let (session, turn) = native_identity(record)?;
            let group = archive_group(session, turn);
            if !archive_member(record, &format!("{group}s"), &group, "search") || !seen.insert(turn)
            {
                return Err(invalid_archive());
            }
            let score = hit["score"]
                .as_f64()
                .filter(|score| score.is_finite())
                .ok_or_else(invalid_archive)?;
            out.push((turn, score));
        }
        Ok((count, out))
    }
}

fn native_identity(record: &Value) -> StorageResult<(Uuid, Uuid)> {
    let document = &record["document"];
    Ok((
        native_uuid(&document["session"])?,
        native_uuid(&document["turn"])?,
    ))
}

fn native_uuid(value: &Value) -> StorageResult<Uuid> {
    value
        .as_str()
        .and_then(|id| Uuid::parse_str(id).ok())
        .filter(|id| !id.is_nil())
        .ok_or_else(invalid_archive)
}

fn native_directory_hit(hit: &Value) -> StorageResult<(Uuid, Uuid, Uuid, i64)> {
    let record = &hit["record"];
    let (session, turn) = native_identity(record)?;
    let group = archive_group(session, turn);
    if !archive_member(record, &group, &group, "body") {
        return Err(invalid_archive());
    }
    let document = &record["document"];
    let source = native_uuid(&document["source"])?;
    let sequence = document["sequence"]
        .as_i64()
        .filter(|sequence| (1..i64::MAX).contains(sequence))
        .ok_or_else(invalid_archive)?;
    Ok((session, turn, source, sequence))
}

#[cfg(all(test, feature = "embedded-anyseek"))]
mod tests {
    use super::*;

    fn turn(session: Uuid, turn: Uuid, sequence: i64, text: &str) -> NativeArchiveTurn {
        let input = SessionTurnInput {
            turn_id: turn,
            question: text.into(),
            answer: "fixture reply".into(),
            used_evidence: Vec::new(),
            evidence_use: Default::default(),
            client_thread: None,
        };
        NativeArchiveTurn {
            session,
            turn,
            source: Uuid::new_v4(),
            created_by: Uuid::new_v4(),
            created_at: 1,
            sequence,
            request_hash: hash(json!({"session_id":session,"input":input}).to_string()),
            body: ArchivedTurnBody::from_input(&input),
            evidence: Vec::new(),
        }
    }

    #[tokio::test]
    async fn native_archive_orders_and_recovers_groups() {
        let directory = tempfile::tempdir().unwrap();
        let store = AnySeekFullTextStore::open_configured(
            AnySeekConfig::embedded(),
            &directory.path().join("native"),
            true,
        )
        .await
        .unwrap();
        let domain = ArchiveDomain {
            scope: Scope {
                tenant_id: Uuid::new_v4(),
                workspace_id: Uuid::new_v4(),
            },
            owner: Uuid::new_v4(),
        };
        let session = Uuid::new_v4();
        let first = turn(session, Uuid::new_v4(), 2, "alpha");
        let second = turn(session, Uuid::new_v4(), 9, "beta");
        assert!(
            !store
                .native_archive_collection(domain, false)
                .await
                .unwrap()
        );
        assert!(matches!(
            store.native_archive_read(domain, session, first.turn).await,
            Err(StorageError::Unavailable(_))
        ));
        let create = || store.native_archive_collection(domain, true);
        let (a, b, c, d, e) = tokio::join!(create(), create(), create(), create(), create());
        for result in [a, b, c, d, e] {
            assert!(result.unwrap());
        }
        assert!(
            store
                .native_archive_read(domain, session, first.turn)
                .await
                .unwrap()
                .is_none()
        );
        assert!(matches!(
            store
                .native_archive_read_candidate(domain, session, first.turn)
                .await,
            Err(StorageError::Unavailable(_))
        ));
        store
            .native_archive_write(domain, &second, "beta".into(), None)
            .await
            .unwrap();
        store
            .native_archive_write(domain, &first, "alpha".into(), None)
            .await
            .unwrap();

        let (next, rows) = store
            .native_archive_page(domain, session, 0, 1)
            .await
            .unwrap();
        assert_eq!(next, Some(first.sequence));
        assert_eq!(rows[0].turn, first.turn);
        let (next, rows) = store
            .native_archive_page(domain, session, next.unwrap(), 1)
            .await
            .unwrap();
        assert_eq!(next, Some(second.sequence));
        assert_eq!(rows[0].turn, second.turn);

        let retry = turn(session, first.turn, 11, "alpha");
        let recovered = store
            .native_archive_write(domain, &retry, "alpha".into(), None)
            .await
            .unwrap();
        assert_eq!(recovered.source, first.source);
        assert_eq!(recovered.sequence, first.sequence);
        let changed = turn(session, first.turn, 12, "changed");
        assert!(matches!(
            store
                .native_archive_write(domain, &changed, "changed".into(), None)
                .await,
            Err(StorageError::Conflict(_))
        ));
        assert_eq!(
            store
                .native_archive_source(domain, session, second.source)
                .await
                .unwrap()
                .unwrap()
                .turn,
            second.turn
        );
        let (_, hits) = store
            .native_archive_search(domain, ArchiveQuery::Keyword("beta"), 5)
            .await
            .unwrap();
        assert_eq!(hits[0].0, second.turn);

        store.shutdown().await.unwrap();
    }
}
