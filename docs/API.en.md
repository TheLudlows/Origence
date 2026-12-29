# Origence API and library interfaces

**English** · [简体中文](API.md)

Each knowledge base defaults to Wiki (`wiki-claims:v1`) and graph (`declared-one-hop-v1`) enabled. A deployment administrator can disable either for that library. Successful publication queues work for each enabled capability. Console and HTTP clients can browse Wiki topics, read verified claims, and look up one-hop relations in a selected library. Resolve and Context Bundle can also include these relations over HTTP or MCP. Pass `knowledge_base_id`, `mode: "hybrid"` and `one_hop_graph: true`. The effective retrieval mode must be hybrid. Bundle also needs the knowledge route, a positive byte budget and no `as_of_ms`. Requests without these options keep ordinary retrieval. Every returned proof is checked against current source access, version and applicability. See [policy, status and repair](design/derived-knowledge.md).

Covers the SQLite control state of a local host and AnySeek projections for text, summaries, full text, vectors, and one-hop graphs. This page defines the HTTP v1 and public library contracts. See [STATUS](STATUS.en.md) for progress, [OPERATIONS](OPERATIONS.en.md) for procedures, and [VALIDATION](VALIDATION.md) for exact revision evidence.

Jump to [library interfaces](#rust-library-interfaces) · [endpoints](#endpoints) · [job and read visibility](#jobs-and-read-visibility) · [retrieval](#retrieval) · [explicit identity](#explicit-memory-identity).

Every `/v1/*` request requires `Authorization: Bearer TOKEN`. A key belongs to its issuing workspace. `X-Origence-Workspace: <UUID>` can check that workspace. A mismatch returns 403 and a malformed header returns 422. `GET /v1/workspaces` returns the key's workspace.

Existing command-style mutations need a 1–200 ASCII character `Idempotency-Key`. Skill uses the stable IDs, revisions, and digests below. The idempotency scope is workspace + key principal + operation/target + idempotency key. Repeating an identical request reuses the result. The same key with different contents returns 409. Idempotent responses include identifiers and state only. Replaying after deletion neither re-writes data nor returns deleted text.

## Private sessions and Skills

`GET /v1/session` returns `{tenant_id,workspace_id,key_id,session_id}` and resolves a private session for the workspace and logical Key. The turn, feedback, and Improve endpoints use the archive of the current logical Key. Published Learning text, conditions and support pointers stay private to the owning logical Key. Other members can use a separately approved and explicitly published Skill package. The member rotates their own active credential using `POST /v1/key/rotate`. The replacement retains the original logical Key and workspace and revokes the old credential. Clients use the same private boundary through [`context_session` / `context_turn_archive` / `context_turn_get`](CLIENTS.en.md).

| Skill endpoint | Input and result |
| --- | --- |
| `PUT /v1/skill-candidates/{id}` | `{expected_revision,candidate}`. Use 0 to create. Changes generate a new revision. `candidate` accepts `SkillCandidateInput` or [selected-experience input](SKILL-CANDIDATE-CLI.md#select-and-edit-with-the-cli) with explicit consent to disclose. |
| `GET /v1/skill-candidates/{id}` | Only the creator can read the candidate, private notes, and exact basis. |
| `POST /v1/skill-candidates/{id}/reviews/{review}` | Submit the revision, target, and redacted basis to the administrator. |
| `GET /v1/skill-reviews/{review}` | Selected review packet, decision, and `published` state. |
| `POST /v1/skill-reviews/{review}/publish` | The candidate owner publishes an administrator-approved package using `{digest}`. |
| `POST /v1/skills/discover` | Find currently downloadable published Skills by name or task description using `{query,limit?}`. |
| `GET /v1/skills/{id}/versions/{version}/package` | Verifies scope, version, and source and returns a package containing only approved artifacts. |
| `DELETE /v1/skills/{id}/versions/{version}` | A Workspace Key withdraws the published Skill version and blocks later package downloads. |

Changing the candidate revision, the review package contents, or the destination requires a new approval. Original sessions and review evidence are not distributed with packages. The caller submits a candidate, or binds a manually drafted method to an exact source using the selected-experience CLI. See the [Skill contract](contracts/skills.md) and [selected-experience CLI](SKILL-CANDIDATE-CLI.md) for package format and boundaries.

Discovery requires workspace read permission. Set `query` to nonempty text up to 1024 bytes and `limit` to 1–20. The default is 10.
A request first takes up to 64 non-withdrawn publication rows in descending Skill ID order, then descending version order.
Every version of a Skill counts toward this workspace scan limit. A 65th row sets `scan_exhausted` to `true` even when fewer
than `limit` results match or the result is empty. Each Skill is evaluated at its latest non-withdrawn version within the
scanned range using the same authorization and source checks as a pinned download. Exact ASCII case-insensitive
name matches rank first, followed by the number of matched query terms, the name, and the ID. Matching uses the first 24 query terms.
`hits` includes `skill_id`, `version`, `name`, `description`, `exact_name`, `matched_terms`, and the pinned
`download_path`. An eligible older version can appear after withdrawal of the latest version. If the sources for the
latest non-withdrawn version become invalid, discovery omits that Skill. Downloads recheck the requested version and its sources.

The read-only MCP tool `context_skill_discover` takes the same `{query,limit?}` and returns the same discovery result.
Use the same workspace Key to request the hit's `download_path` and fetch that specific version.

## Retrieval diagnostics

Search, Resolve, and EvidenceBundle return `retrieval:{requests,omitted_requests}`. Each row represents one AnySeek read request. It includes Origence and available backend request IDs, route, actual mode (browse/lexical/vector/hybrid/point), elapsed call time, safe error code, returned candidate count, and available backend diagnostics. Standalone service requests record HTTP status. Embedded SDK requests use null `http_status` and record SDK failure as `sdk_error`. Browse includes candidate preflight. Point reads fetch one verified record identity and leave query diagnostics and `visible_seq` null. An expired embedded point-read wait is recorded as `sdk_timeout`.

Backend diagnostics v2 include service version, analysis configuration digest, embedding space SHA256 (null if unset), query time, `visible_seq`, and separately sampled committed/lexical/vector progress with failure and recovery flags. Configuration records the verified, positive `max_candidates` limit and the embedding space digest. Each query compares returned analysis and space digests and rejects post-start space changes. Sequences are per AnySeek collection, with no workspace sequence, SQLite version, or cross-store snapshot semantics. Client round trips and server timing cover different intervals. Neither proves client consumption or model use.

Each call retains only the 128 most recent attempts and explicitly returns the earlier omission count. Diagnostics omit raw queries, vectors, filter values, text, URLs, keys, and raw backend errors. Unknown or missing fields remain null. Malformed or mismatched backend diagnostics are rejected. Deterministic context content and references exclude changing request IDs and timing.

EvidenceBundle `retrieval` may include `context_query_embedding`. It captures only input usage for embedding that Origence context query. Fields are `model_config_sha256` (the configured embedding profile digest) and `provider_reported_prompt_tokens` (an unsigned 32-bit integer from the provider response's `usage.prompt_tokens`). If the provider explicitly reports 0, keep 0. Missing, invalid, or unavailable values are null. Do not substitute `total_tokens`, output tokens, or UTF-8 bytes. An absent field means the observation was not collected, for example for keyword-only queries. Do not infer overview, whole-turn Agent usage, or cost.

Diagnostics belong to the current response. For a dated memory view, use `POST /v1/context` or MCP `recall`.

## Knowledge document environments

Authors set `document.applicability_labels` on the review draft. It maps each dimension to one or more allowed values, for example `{"environment":["production","staging"],"region":["cn"]}`. Each document may have up to 16 dimensions, with 1–16 unique values per dimension. Keys and values are exact lowercase ASCII tokens of up to 64 bytes. They start with a letter or digit and may also contain `-` and `_`. Wildcards are unsupported. Split a manual when its sections apply in different circumstances. The author selects the labels explicitly. Classification, document prose, and access controls have their own contracts.

The approval digest binds the complete label map to the exact revision. Successful explicit publication activates it for the new version and source. Direct writes cannot set approved labels or replace a currently annotated document. Creating or editing a review for a tagged current version requires the complete map. Omission or `null` returns 422 and preserves the draft and current version. Send the existing map to retain it or `{}` to intentionally clear every label after approval and explicit publication. A review reads back `null` for an unspecified choice and `{}` for a deliberately empty choice. Fixed historical reads continue to enforce authorization and source validity and expose the labels approved for that version.

HTTP and MCP Search, Resolve, and EvidenceBundle accept optional `applicability_labels`. The filter `{"environment":["production","staging"],"region":["cn"]}` requests a document that applies in production or staging, and in cn. At least one value must match in every requested dimension. A missing dimension fails the filter. Omission or `{}` preserves ordinary retrieval. A nonempty filter delivers evidence only from authorized current published knowledge with a valid source. Bundle uses the knowledge route. Scoped results carry the approved `applicability_labels`, and Bundle sets the item's `applicability` to `approved_applicability_match`. Workspace, library, and Key protections still apply. The console offers production, staging, and test environment choices, displays other labels, and preserves them during ordinary revision edits.

## Unified AnySeek retrieval

A workspace's full-text, vector, and one-hop graph candidates use one AnySeek collection. The adapter encodes Origence's pretokenized text as fixed SHA-256 terms and preserves AND semantics. Origence generates vectors, and the directory binding fixes the model profile and dimension. AnySeek stores published chunk text and summaries. SQLite holds permissions, published versions, sources, and content hashes. Blob preserves original files. Origence verifies text, permissions, versions, and sources before return.

Before external I/O, the publication plan persists the original operation epoch. Each immutable publication is limited to 64 chunk Records and 2 MiB of encoded request data. Graph metadata attaches to one deterministic existing chunk and adds no Record. The publication commits as one group. A new business version uses a separate group. On unknown network outcomes inspect the complete group, and jobs reuse the durable plan. Residual indexes cannot revive withdrawn sources. Queries filter by scope, full source identity, and authorized chunk IDs and recheck authoritative state before return. Vector candidates also check the model profile and dimension. A failed dependency returns unavailable and never becomes empty retrieval.

See [OPERATIONS](OPERATIONS.en.md#anyseek-full-text-and-vector-retrieval) for deployment and directory binding and [VALIDATION](VALIDATION.md) for results.

## Rust library interfaces

- Core without a metadata database. `default-features = false` provides types, parsing, models, Blob, and the AnySeek interface.
- SQLite authority adapter. `default-features = false, features = ["sqlite"]`.
- The full HTTP/MCP host defaults to `embedded-anyseek`, including `host` and `sqlite`. For the remote cloud host, disable default features and enable `host`.

Use `cargo test --no-default-features` to test the standalone core. The authority-only check now explicitly uses `cargo test --no-default-features --features sqlite` and still runs the full authorization, queue, and recovery regressions.

The local embedded host is built through `Service::open_embedded(dir, models)`. A host with remote AnySeek uses `Service::open_with_anyseek(dir, models, config)`. Generic callers use the public Service and DTOs, while transactions and related queries stay in storage adapters. See the exports in [lib.rs](../src/lib.rs) and source for complete signatures.

The old standalone graph storage API and graph traversal were removed. `StorageEngine::new` no longer accepts graph storage, and `SqliteStore::cleanup_plan` returns only chunk IDs for cleanup. The existing HTTP/MCP graph-retrieval contract remains.

- `SqliteStore::check_memory_identity(path)` performs a full same-version schema check on an existing path under a read-only exclusive lock. It neither creates nor repairs tables.
- Command idempotency, job execution, and artifact owner/index/ledger responsibilities are distinct. See [storage invariants](contracts/storage.en.md).
- The message batch APIs are below. External protocol fields cannot enter generic storage or authorization decisions.

## Roles

A workspace can issue multiple member Keys. Each logical member has one active credential. Authentication returns `role: "workspace"`. Members read published content in their workspace and maintain content they created. Private archives, feedback and unconfirmed candidates are scoped to the member. The sole deployment administrator can select and inspect any workspace in the deployment. The source endpoint rejects withdrawal of original archived turns.

## Endpoints

A content item here is a versioned memory or knowledge entry identified by `asset_id`. Published Skills use separate endpoints.

### Deployment administrator

`origence serve` registers the deployment administrator credential on first startup. The deployment management endpoints accept this bearer key. The initialized console administrator uses the deployment credential on the server side.

| GET path | Data |
| --- | --- |
| `/admin/deployment/me` | Deployment administrator identity |
| `/admin/deployment/workspaces` | All workspaces, paginated by workspace ID |
| `/admin/deployment/workspaces/{id}/sessions` | Session IDs in the selected workspace |
| `/admin/deployment/workspaces/{id}/sessions/{session}/turns` | Original Q&A and references, paginated by session sequence |
| `/admin/deployment/workspaces/{id}/session-threads` | Archived client threads in the selected workspace |
| `/admin/deployment/workspaces/{id}/sessions/{session}/threads/{thread}/turns` | Archived turns for the selected thread |
| `/admin/deployment/workspaces/{id}/skill-reviews` | Skill reviews submitted to the administrator, paginated by ID |
| `/admin/deployment/workspaces/{id}/skill-reviews/{review}` | Selected review packet, decision, and publication state |
| `/admin/deployment/workspaces/{id}/assets?kind=memory\|knowledge` and `/admin/deployment/workspaces/{id}/assets/{asset}?version=N` | Published content directory and versioned body |
| `/admin/deployment/workspaces/{id}/keys` | Paginated active credentials in `items` with `next_after`, stable `member_id`, current `key_id` and issuance time |
| `/admin/deployment/workspaces/{id}/content/{kind}` | Paginated inspection of `sources`, `files` or `skills` |
| `/admin/deployment/workspaces/{id}/files/{file}`, `/admin/deployment/workspaces/{id}/skill-candidates/{id}` | Download an attachment or inspect a Skill draft, optionally at a specified `revision` |
| `/admin/deployment/workspaces/{id}/jobs/{job}` | Inspect a job, including private candidate results |

Administrators can search published knowledge with `POST /admin/deployment/workspaces/{id}/knowledge-search`. It uses the `/v1/context` request and response, with exactly one `knowledge` route. It supports `knowledge_base_id` and applicability labels. Results retain exact versions and sources under the existing visibility rules.

Administrative archive reads include full turns, feedback and `memory_extraction`. The administrator can verify a Retain publication's exact `source_turn` without exposing private material through ordinary workspace references.

Use `PUT /admin/deployment/workspaces/{id}` with `{name}` to create a workspace and issue its first Key. Only initial creation returns `key:{key_id,token}`. A retry with the same ID and name returns `created:false`. Issue an independent member credential with `POST /admin/deployment/workspaces/{id}/keys`. Revoke it by stable member ID with `DELETE /admin/deployment/workspaces/{id}/keys/{member}`. Repeated revocation returns `revoked:false`. Members rotate their active Key using `POST /v1/key/rotate`, preserving the stable identity and its archives. The plaintext is returned only on issuance or rotation.

The following paths are relative to `/admin/deployment/workspaces/{id}`. The `{id}` in the path selects the workspace. Content and job writes use `Idempotency-Key`. Skill retries use the review ID and packet digest. Audit entries record the administrator credential's internal identity, which changes on administrator credential rotation.

Accepted jobs continue in their original workspace after administrator credential rotation and retain their original submitter in the job record. The replaced credential cannot authenticate new requests. Cancellation, source withdrawal, and version checks still apply.

| Method and path | Operation |
| --- | --- |
| `POST /files`, `POST /knowledge` | Upload a knowledge file and create or revise knowledge |
| `DELETE /assets/{asset}` | Delete a memory or knowledge item in the selected workspace |
| `POST /assets/{asset}/restore` | Create a new version from an earlier version with a valid source. Supply the target version, expected current version, and reason. |
| `GET /events/{event}`, `DELETE /events/{event}` | Read or withdraw a content source. Dependent versions and references become unreadable, and the original record is retained. |
| `GET /jobs/{job}`, `POST /jobs/{job}/{action}` | Read a workspace job or apply `retry` or `cancel` under its existing state rules |
| `POST /skill-reviews/{review}/decision`, `POST /skill-reviews/{review}/publish` | Record a decision using `{digest,approve}` and publish the approved package in a separate request using `{digest}` |

Restore and withdrawal follow the workspace's version and source rules. Semantic memories are updated through explicit semantic writes. Paginated endpoints accept `after` and `limit`. Catalog pages contain up to 100 items and archive pages up to 32 turns. Responses disable caching. Administrators can read saved original turns in the selected workspace. Original turns follow the existing session retention rules. Regular workspace endpoints use workspace keys.

### Workspace knowledge bases

Members with write access can create knowledge bases in their workspace. The deployment administrator can do so in the selected workspace. Names must be 1–256 UTF-8 bytes after trimming and may contain no control characters. Exact duplicate names in a workspace return 409.

| Method and path | Request and result |
| --- | --- |
| `POST /v1/knowledge-bases` | Submit `{name}` with an `Idempotency-Key` and receive `{knowledge_base_id,name}`. A retry of the same command returns the original ID |
| `GET /v1/knowledge-bases` | List workspace bases by ID as `{items,next_after}`. Accepts `limit` (1–100, default 50) and `after` |
| `GET` or `POST /admin/deployment/workspaces/{id}/knowledge-bases` | List or create bases in the selected workspace with the same request and response |
| `GET /v1/assets?kind=knowledge&knowledge_base_id=<UUID>` | List published documents from the selected base. The administrator catalog accepts the same filter |

Set `knowledge_base_id` on `POST /v1/knowledge` to ingest into the selected base. File bytes still use `/v1/files`. An omitted or null ID puts a new document in the unfiled workspace collection and preserves membership on update. All versions of a document retain the same base. An update that specifies another base in the workspace returns 409. Knowledge receipts, details, and catalogs return `knowledge_base_id`, which is null for unfiled documents.

Search, Resolve, and their MCP tools accept an optional `knowledge_base_id` to retrieve only knowledge from that base. This parameter and `memory_identity` are mutually exclusive. The filter applies to body, vector, and summary candidates and disables workspace-wide graph expansion. Context Bundle and MCP `recall` accept the parameter when the knowledge route is requested and apply it to that route. Filtering precedes ranking and membership is rechecked before delivery. Unknown IDs and IDs from another workspace return 404. Omitting the filter retains workspace-wide recall.

### Knowledge review

Named bases default to optional review with direct ingestion available. A deployment administrator can require review for a selected base. The service enforces the policy on direct ingestion, updates, history restoration, and queued direct writes. To restore content in a required base, read the authorized pinned version and submit it as an update against the current version. Withdrawal retains the existing immediate behavior. An already approved memory promotion presents its exact approval to the same publication guard.

When the library requires review or the current knowledge version has applicability labels, the console starts a restoration review draft against the current version using the pinned historical title and readable text. The author selects scope again and explicitly publishes the approved draft as a new version. Historical labels are never copied automatically. Use the review API to submit the complete scope when a restoration needs dimensions beyond the console environment choices.

| Endpoint | Input and result |
| --- | --- |
| `GET /v1/knowledge-bases/{id}/review-policy` | Returns `{required,version}`. Defaults to `{required:false,version:1}`. |
| `POST /v1/knowledge-review-files?name=…&format=…` | Raw bytes up to 10 MiB. Returns `{attachment_id,size,format}`. Review attachments are private to the review and unavailable through `/v1/files`. |
| `POST /v1/knowledge-reviews` | `{knowledge_base_id,asset_id?,expected_version?,document:{title,format,content or attachment_id}}`. Omit both asset and expected version for a new document and specify both for an update. PDF requires an attachment with a text layer. |
| `GET /v1/knowledge-reviews/{id}?revision=…&after=…` | Selects the current revision by default. Returns up to eight located `parts` per page with a `next_after` cursor, the comparison and its evidence coverage, and an approval digest after preparation. |
| `GET /v1/knowledge-reviews/{id}/original?revision=…` | Downloads the authorized revision's original bytes. |
| `PUT /v1/knowledge-reviews/{id}` | `{expected_revision,document}` creates an immutable new revision and invalidates the earlier approval. |
| `POST /v1/knowledge-reviews/{id}/action` | `{expected_revision,action}`. `submit` queues preparation, `cancel` invalidates the active review, and `publish` binds the approved revision to one knowledge ingestion job. |

Draft `revision` and published asset `version` are separate counters.

- Saving a new revision of the same draft makes earlier revisions `state=superseded`. Each retains its own original, preparation job, digest, decision and reason where available. It has no publication job or published source. A prior approval cannot authorize revised content.
- `can_edit` is true only for the author reading the current revision before a publication job is bound. A new edit after binding returns 409. During `preparing` or `queued`, `can_manage_job` indicates author access to job controls. Cancellation and retry still depend on job state and permissions. A `publish_job_id` indicates acceptance. Only a successful publication supplies `published_asset_id`, `published_source_event_id` and an optional `published_file_id`.
- To update published content, create a separate draft using the same `asset_id` and the current `expected_version`. When a later version publishes, the earlier draft remains `published` with its original decision and receipt. Use `GET /v1/assets/{id}` for current content and append `?version=…` for a pinned version. Both check current access and source validity. Withdrawing the only current source makes the current read return 404 without falling back to an older version.

The deployment administrator uses the equivalent scoped paths under `/admin/deployment/workspaces/{workspace}`. `GET /knowledge-reviews` lists submitted reviews with `after` and `limit`. `PUT /knowledge-bases/{id}/review-policy` accepts `{required,expected_version}`. `POST /knowledge-reviews/{id}/decision` accepts `{expected_revision,digest,approve,reason}`. Use the exact `approval_digest` and revision returned by the draft. A deployment administrator who authors a draft still explicitly approves and publishes it.

Mutations require `Idempotency-Key`. The preparation job returns `review_ready`. The publication job uses the ordinary status and retry endpoints. A failed job can retry while its approval, policy, and sources are still live. Explicit cancellation invalidates the approval for publication. Conflicts return 409 and out-of-scope drafts return 404.

Preparation freezes parsed text and source locators. The comparison uses lines for text and Markdown and pages for PDFs. The same-base check selects up to eight published candidates in asset order and checks at most 2,000 lines per document. It reports up to twelve exact-overlap or possible-conflict hints and identifies incomplete coverage. Numeric comparisons require matching explicit scope and effective date, declared with `Scope:` and `Effective:` (or `范围：` and `生效：`). Reviewers can page through the full parsed text and download the original. The Worker publishes the approved text and checks policy, membership, baseline, and approval again after indexing. The new version receives its own source and remains independent of comparison references once published.

### Manual directory sync

Run `tools/directory_sync.py` from the repository and select a directory, workspace, and named knowledge base. Supply an authorized write-capable workspace Key as `OC_WORKSPACE_KEY`.

```bash
python3 tools/directory_sync.py --server "$ORIGENCE_URL" \
  --workspace "$WORKSPACE_ID" --library "$KNOWLEDGE_BASE_ID" \
  --directory ./manuals --state ./manuals-sync.json
```

The client verifies the workspace and target base before scanning regular Text, Markdown, and PDF files. It skips symlinks, tracks at most 1,000 files and limits uploads to 10 MiB per file. Use HTTPS for remote servers and HTTP for loopback. Keep the state file outside the selected directory. It binds the source to the server URL, workspace, base, logical Key, and resolved directory path. Rotating the same logical Key preserves that binding. The selected directory and the saved journal define the source, with an automatically assigned namespace and a stable ID per relative path. The journal may move independently. On another machine, keeping the journal and the same resolved directory path preserves source IDs with the same server, workspace, base, and logical Key. Selecting a different directory path requires a different binding. Each publication retains its own server source event. Renames appear as a new path and a missing path. Missing files leave published content available.

Each run hashes local files with SHA-256. For unchanged bytes it checks up to 100 tracked IDs per request against current publication metadata without downloading document bodies. Only an exact asset, library, version and source event match yields `unchanged`. Changed, withdrawn or unverifiable records yield `error` and preserve the local publication baseline. Batches have separate snapshots. This check does not establish readability of stored text or derived shards. Use `GET /v1/assets/{id}` to verify the full text.

Updates keep the asset ID and check the expected version. The client still reads the current document before an update and when accepting a new publication receipt. To reconcile an uncertain receipt, rerun with the same state file. Once the upload ID is journaled, the client replays the original command even if the file has changed or moved. If the upload ID was never recorded, restore the original bytes to retry. Failed publishing preserves the previous version. Roll back by restoring the earlier file bytes and synchronizing them as a new version under the current authorization, version, and review rules. An external version change or withdrawal causes a conflict.

Review-required bases create author drafts. Pass `--review` to create drafts in an optional-review base. If a base starts requiring review during a sync, the client can create a draft after the server explicitly rejects the direct write for that policy. Submit, approve, and explicitly publish through the existing workflow, then synchronize again to reconcile the publication. Correcting a file with a rejected draft creates a revision of that draft. A terminal preparation job is reported with its job ID and any server error code. Cancel that review explicitly before syncing corrected bytes. Exit code `0` means complete, `2` means waiting for a job or review, and `1` indicates a failure or conflict.

### Memory promotion

A member can explicitly select saved versions of memory they own for a private knowledge draft. The target is a named knowledge base in the same workspace. The server verifies the version, SHA-256 digest, live source, and ownership of each selection. The configured drafting model receives only the selected memory text.

The memory detail includes `can_promote: true` when a drafting model is configured and the current member can disclose that exact version. In the console, start from the version, select a target base, and confirm disclosure. The draft page supports editing, submitting, refreshing the review, and explicit publication. Deployment administrators open a draft by ID under promotion review in the selected workspace.

| Method and path | Request and result |
| --- | --- |
| `POST /v1/memory-promotions` | Submit `{knowledge_base_id,disclosure_confirmed:true,sources:[{asset_id,version,content_sha256}]}` with an `Idempotency-Key` and 1–8 distinct exact versions. Returns `{draft_id,job_id}`. A retry of the same command returns the original receipt |
| `GET /v1/jobs/{job_id}` | Read the drafting job state. Successful jobs have outcome `draft_ready`. Retry a failed job at its existing `/retry` endpoint |
| `GET /v1/memory-promotions/{draft}` | The original logical key reads the title, Markdown, revision, target base, and pinned versions with source event IDs. Returns 404 for unfinished drafts and unavailable sources |
| `PUT /v1/memory-promotions/{draft}` | Send `{expected_revision,title,markdown}` with an `Idempotency-Key` to get the new revision. The initial revision is 1. Stale edits return 409 |
| `GET /admin/deployment/workspaces/{workspace}/memory-promotions/{draft}` | A deployment administrator reads a generated draft by ID in the selected workspace |
| `POST /v1/memory-promotions/{draft}/review` | The draft owner sends `{expected_revision,action}` with an `Idempotency-Key`. Use `submit` to request review, `cancel` to cancel before enqueueing, and `publish` to enqueue the approved revision through knowledge ingest. Publishing the same revision again returns the original job and document IDs |
| `POST /admin/deployment/workspaces/{workspace}/memory-promotions/{draft}/review` | A deployment administrator sends `{expected_revision,approve}` to approve or reject a submitted revision |

Serialized model input is limited to 32 KiB and draft Markdown to 64 KiB. The model runs outside the transaction. Saving the result rechecks current permissions, the job attempt, and sources. Failure, cancellation, and retry preserve the original archived turns.

Draft details show the current revision's review in `review`. An edit before enqueueing requires a new review. After enqueueing, read the original job's status and use `/v1/jobs/{job_id}/cancel` to cancel before publication. An explicitly cancelled publication job cannot be retried. Before making knowledge visible, the worker rechecks the approved revision, library, and all exact sources. The catalog and retrieval only include successfully published documents.

A published document is an independent knowledge snapshot. Correcting or withdrawing the original memory leaves the document readable and retrievable under its own library's permissions. On the original knowledge version, `promotion_sources` lists only live references the caller may currently read through the ordinary source permissions. Use the existing asset delete endpoint to withdraw the document.

### Global knowledge

Each knowledge library belongs to its workspace. A caller with a workspace Key can submit an exact published version as a separate shared release. Repeating a submission returns the original publication ID and review state. A deployment administrator moderates submissions.

| Method and path | Behavior |
| --- | --- |
| `POST /v1/global-knowledge` | Submit a local `asset_id` and integer `version`. Returns `publication_id` and state |
| `GET /v1/global-knowledge` | Approved catalog in the current workspace with `after` and `limit` |
| `GET /v1/global-knowledge/{publication_id}` | Read the active version's body |
| `GET /admin/deployment/global-knowledge` | Review catalog. The default `state` is `pending`. Also accepts `approved`, `rejected`, and `withdrawn` |
| `GET /admin/deployment/global-knowledge/{publication_id}` | Inspect submitted text, source workspace, and exact version |
| `POST /admin/deployment/global-knowledge/{publication_id}/review` | Set `decision` to `approve`, `reject`, or `withdraw` |

Approval revalidates the original version. The approved copy has its own publication ID and lives in a dedicated AnySeek collection. It remains readable by publication ID after the workspace original changes or is deleted. Withdrawal blocks shared reads. Private files, turns, and source IDs retain their workspace authorization.

The console knowledge library, Search, Resolve, and the knowledge route of Context Bundle use the current workspace. Read an approved copy belonging to the current workspace through its explicit release endpoint above or call MCP `context_get` with `scope: "global"` and the publication ID.

### Read-only management catalogs

- `GET /v1/assets?kind=knowledge&knowledge_base_id=<UUID>&asset_ids=<UUID>,<UUID>` checks 1–100 requested assets in one authorized snapshot of a named library. IDs are deduplicated and sorted after checking the count. Only visible current publications appear. Each item contains only `asset_id`, `knowledge_base_id`, `version` and `source_event_id`. `next_after` is null. Omit `after`, `limit` and `memory_filter`.
- `GET /v1/assets?kind=memory|knowledge&limit=25&after=<UUID>`. Reader and above, with workspace from authentication. Scan current published nondeleted candidates by ascending `asset_id` and reuse the full ordinary source, semantic, and visibility checks for each. Returns `{items,next_after}`. Items contain metadata only, without text or semantic quotes. Invalid sources are excluded and other storage errors fail explicitly.

The catalog defaults to limit=50, range 1–100. With no after, begin at the start. Unknown parameters fail. Ordering is by UUID instead of creation time. `next_after` is the last scanned candidate, not a total. Pages may have fewer than limit or be empty if sources are invalid. Continue while next_after is non-null. Each page is a live authorized read without a frozen snapshot across requests. Reads create neither sessions nor publishing jobs.

Memory catalogs support `memory_filter=<URL 编码 JSON>` (URL-encoded JSON), for example `{"subject":{"kind":"service","stable_id":"Atlas"},"predicate":"release.rule","context":{"env":"production"}}`. The library entry point is `Service::list_memories(auth, &MemoryCatalogFilter, after, limit)`.

- `subject` is optional. If supplied, it must include an existing `kind` and precise application `stable_id`. Names and keys are not inferred.
- `predicate` is optional. If supplied, validate under the identity contract and match exactly.
- Omitting `context` leaves it unrestricted. If supplied, compare the entire set of string keys and values, ignoring key order while preserving case and Unicode. `{}` matches only empty conditions, without wildcard or subset semantics.
- Omitting `identified` leaves it unrestricted. `true` matches stored explicit identities only. `false` matches content items without identity. `false` cannot be combined with subject, predicate, or context. Unknown identities are not inferred. Reject unknown fields and invalid combinations.
- Only `kind=memory` accepts this field. The JSON string limit is 16,384 bytes.

Filtered catalogs are bounded live candidate cursors without full counts. Each call checks up to 100 candidates (plus one lookahead) after the scoped primary key cursor, including non-memory, unpublished, or hidden candidates. Apply exact filters and ordinary source and semantic visibility checks before return. `limit` caps results and pages can be short or empty. Continue while `next_after` is non-null and reset the cursor after changing filters. Scanning never grows unbounded to fill a page. Omitting `memory_filter` preserves existing catalog behavior. Memory UI uses server-side filtered pagination rather than page text filters or search hits. The knowledge page's “filter loaded content items” remains an explicit local filter.

The Node.js UI uses these and the HTTP endpoints below. It never opens databases or runs CLI commands directly.

| Method and path | Request / result |
| --- | --- |
| `GET /health/live` | Process liveness, unauthenticated |
| `GET /health/ready` | Single Worker running and local storage checks passed. External model health is separate. |
| `POST /v1/memories/identified` | `{identity:{subject:{kind,stable_id},predicate,context:{}},content}` → `asset_id` / `source_event_id` / `job_id`. The same scoped identity reuses the content item. `conflict` indicates an existing version. |
| `POST /v1/memories/semantic` | Write a fact using a registered property, an explicit operation, and a source quote. Determinate facts check the expected version. |
| `POST /v1/memories/lookup` | Complete `{subject,predicate,context:{}}`, readable with a Workspace Key. Returns the same current published view as `GET /v1/assets/{id}`. No Idempotency-Key or content item creation. |
| `POST /v1/memories/retain` | Entry point for memory writes in new Agent integrations. Submit fact text, confirm a selected private archive candidate, request verification of feedback from your private session, or submit an experience with human confirmation or a pinned document version. Returns a job receipt. [Long-term memory contract](contracts/memory-consolidation.md) |
| `POST /v1/memories/long-term/lookup` | Read a fact by complete identity with `{identity,version?,as_of_ms?}`. MCP uses `context_memory_recall` for the same lookup. |
| `GET /v1/memories/long-term/{id}` | Read a fact by ID. Optional `version` and `as_of_ms` query parameters select the revision and business time. |
| `POST /v1/captures/semantic` | `{content,targets:[{identity}]}` → source/job. Bounded model classification reuses memory semantics, described below. |
| `POST /v1/knowledge` | `{title,content or file_id,format:"text" or "markdown" or "pdf",asset_id:null or UUID,expected_version:null or integer,knowledge_base_id?:UUID}` |
| `POST /v1/files?name=...&format=...` | Raw binary body without multipart. Returns file_id. Filename is metadata only. |
| `GET /v1/files/{id}` | Verifies hash and returns attachment/octet-stream. Storage paths derive from scope and content hash. |
| `GET /v1/assets/{id}?version=N` | Current or historical published version with content/hash/title/source/restored_from. Includes the returned knowledge version’s `format` (`text`, `markdown`, or `pdf`) when known. |
| `POST /v1/assets/{id}/restore` | `{target_version,expected_version,reason}` → restore job. Completion adds a new version. |
| `DELETE /v1/assets/{id}` | Permanent logical tombstone blocks reads, including historical versions. |
| `GET /v1/events/{id}` | Writer and above reads valid original source `{event_id,kind,content,file_id,created_at}`. Reader gets 403. Cross-scope, withdrawn, and file-deleted sources return 404. |
| `DELETE /v1/events/{id}` | Withdraws source and blocks all referencing versions without automatically falling back. |
| `DELETE /v1/files/{id}` | Blocks the original file and withdraws all events referencing it. |
| `GET /v1/jobs/{id}` | operation/state/generation/outcome/result/error_code |
| `POST /v1/jobs/{id}/cancel` | Marks cancelled and advances generation/run_token so old execution cannot commit. Completed jobs and cleanup cannot be cancelled. |
| `POST /v1/jobs/{id}/retry` | Only failed/cancelled with valid source and content item. Atomically enqueues new generation. Cleanup retry needs admin. |
| `POST /v1/sessions/{session_id}/turns` | `{turn_id,question,answer,used_evidence:[]}` → synchronous archive ID. Writer and above. See session archiving. |
| `GET /v1/sessions/{session_id}/turns/{turn_id}` | Writer and above reads the complete valid question and answer, archive references, and feedback. |
| `POST /v1/sessions/{session_id}/turns/{turn_id}/feedback` | `{feedback_id,target,rating,comment?}` → synchronous record ID, with no weight changes or model trigger. |
| `GET /v1/sessions/{session_id}/turns/{turn_id}/feedback` | Writer and above reads the valid turn's feedback list. |
| `POST /v1/search` | `{query,limit:10,mode:"keyword",allow_partial:false}`. mode supports keyword/vector/hybrid. |
| `POST /v1/resolve` | `{query,budget_tokens:2000,mode:"keyword",allow_partial:false}` → rendered_context and sources |

Knowledge updates change the current version and title only after asynchronous publication succeeds. Supply either a file or text. PDFs require file_id. Each historical version keeps its own title. Restore copies content and title and adds `restored_from` without overwriting history or skipping source checks.

## Identity and credential management

| Method and path | Semantics |
| --- | --- |
| `GET /v1/whoami` | Returns the credential `id`, tenant_id, workspace_id, and effective role. Member responses also include their own `logical_key_id`, stable across authorized Key rotation. |
| `GET /v1/workspaces` | Returns the key workspace with workspace_id, name, role, and is_default. |

Administrators create new workspaces and inspect or rotate their keys through the [workspace administration API](#deployment-administrator).

## Version conflicts

Admission records the current content item version, which the Worker rechecks before commit. If another version publishes first, the job becomes superseded and cannot overwrite it. Read again before resubmission. Publication plans and ledger make replay idempotent. Explicit identity also supports [caller-supplied version preconditions](#caller-version-preconditions-for-explicit-writes).

## Jobs and read visibility

After member key rotation, accepted jobs use the current credential of their original logical member and retain the original submitter. Revoking that member prevents pending publication from proceeding under another member. If rotation invalidates the credential during processing, the worker reclaims the job under the normal retry policy.

`pending → processing → completed/failed/superseded`. Transient storage failure follows `processing → retry_wait → processing`. Cancellation is `cancelled`. Only completed + outcome=published indicates atomic commit of that version and index. capture result.memories lists each extracted fact's content item and version. Later updates, deletions, or source withdrawals can still occur.

A deletion response is `{id,blocked:true,cleanup_job_id,originals_retained:true}`. Once the logical deletion commits, new reads are blocked regardless of index cleanup. Already delivered data cannot be recalled. Requests started before deletion can finish first.

Business write transactions start with SQLite `BEGIN IMMEDIATE` and atomically commit business state, idempotency, audit, and enqueue. Model/file/native index I/O runs outside the relational transaction. Final commit revalidates permissions, tombstones, sources, expected version, generation, and run_token. Key revocation serializes with write transactions. This local adapter has no RLS and binds scope explicitly.

Save the publication plan and pending ledger in SQLite first. After full-text/vector/graph writes, commit versions, owners, ready indexes, committed ledger, and job completion together. External artifacts alone are not published evidence. Transient storage failures enter `retry_wait` for up to 5 attempts. Model and input failures need explicit retry. Exclusive host restart recovers processing jobs and advances run_token. Reconcile and clean up before accepting requests.

For cleanup, `completed + outcome=ok` means this round of derived-data cleanup finished. Original events, versions, and files remain. This is not physical erasure of source text.

## Retrieval

Search returns ranked hits. Resolve prepares budgeted Agent context and can change hybrid ranking through one-hop graph expansion. Context Bundle returns evidence with pinned source and version references.

Hits contain asset_id/version/chunk_id/source_event_id/locator/score. Locators identify UTF-8 byte ranges and line numbers of original text, plus PDF page numbers. Only currently published versions are returned. Use get for explicit historical versions.

The page number locates the source in the original PDF obtained through the existing authorized file endpoint.

Vectors must match the configured profile. Models and dimensions cannot be mixed. On embedding query failure, fallback to keyword requires `allow_partial=true` and returns `effective_mode` and warnings. Otherwise return 503. Historical keyword-only publications have no vectors and are absent from vector results, but the keyword lane of hybrid can retrieve them. There is no automatic profile backfill or reranker. Vector queries rank authorized candidates in AnySeek. Ranking equivalence and comparable performance with the former backend or production distribution are not guaranteed.

resolve returns `tokenizer=utf8-bytes-upper-bound-v1` and `count_is_estimate=true`. count is the UTF-8 byte count of rendered_context. The budget is 0–32000. Skip whole chunks exceeding the budget, and do not emit citations without text. Returned text is external evidence and cannot be treated as system instructions.

Original-text keyword search uses encoded terms and AND matching in AnySeek, requiring all query terms and restricting current scope, publication generation, and full source version. The summary branch applies AND within a chunk using a dedicated AnySeek summary field and contributes its BM25 ranking to fusion. Missing or inconsistent candidate identity fails explicitly instead of silently lowering recall. Hybrid maps keyword/vector/summary to chunk evidence for RRF and expands one hop from entity-name seeds. Each graph object has `evidence` (asset_id/version/chunk_id/source_event_id/locator). SQLite owner and committed ledger determine evidence validity. Withdrawn source descriptions are excluded.

Omitting `mode` selects keyword search. Every query term must occur in the same indexed chunk. The original-text keyword lane in hybrid mode uses the same rule. OR matching was specific to the benchmark experiment on the frozen #149 corpus. [Experiment #154](https://github.com/TheLudlows/Origence/pull/154)

search/resolve optionally accepts `components:{summaries:true,graph:true}`, both default true, used only with hybrid and no memory_identity restriction. Summary and graph branches can be switched off independently for same-database ablation. Original keyword/vector lanes remain. Omitting components retains existing behavior. `active_components` indicates enabled branches, regardless of whether artifacts or hits exist. resolve uses the same switches and source and byte budget checks. HTTP and MCP share this contract.

The graph lane uses AnySeek metadata filters to find entity names containing query terms, then finds incoming or outgoing edges for any initial entity ID. SQLite rechecks source, version, and generation. Withdrawn or unpublished projections cannot be used as evidence. Relations retain their original direction. Expanded entities do not expand again. Graph fields enter neither lexical terms nor vectors and add no records to BM25 statistics. Exceeding the server candidate cap fails explicitly without silent truncation. Engine-side graph candidate budgets are independent of the response cap of 20 entities and 20 relationships. This path does not change `/v1/context` or add a standalone graph API.

Only knowledge ingest with an extraction model produces summaries and graph projections. Short fact publish and restore do not create graphs automatically. A failure in enabled processing fails the whole job, with no partial graph readiness. Query embedding failure can fall back according to allow_partial. Storage failures cannot bypass authorization or source verification via fallback.

## Errors

Domain errors use `{error:{code,message}}` without exposing SQL, passwords, model responses, or document text. 401 unauthenticated, 403 forbidden, 404 absent or invisible, 409 version or idempotency conflict, 422 invalid input, 503 model or other dependency unavailable, and 500 internal or database error. Before the handler runs, Axum uses framework defaults for JSON, path, and request size errors, for example 400/413/422.

## Private member long-term memory

Members can save explicit facts through dedicated HTTP, Rust, and MCP interfaces. A memory belongs to the authenticated workspace and logical Key and stays with the member after rotation.

| HTTP | Input and result |
| --- | --- |
| `POST /v1/memories/private` | Send `{identity,content,expected_version}` with an `Idempotency-Key`. Use 0 to create and the current version to correct. Returns `{memory_id,version}`. Content is limited to 4096 UTF-8 bytes. |
| `GET /v1/memories/private/{id}?version=N` | Read the current or an exact historical version with its content, identity, logical Key, and version. |
| `DELETE /v1/memories/private/{id}` | Withdraw with an `Idempotency-Key` and `{expected_version}`. Returns the withdrawal version. The original identity remains reserved and all versions become unavailable through this read surface. |
| `GET /admin/deployment/workspaces/{id}/memories/private` | The deployment administrator pages active memories in the selected workspace using `after` and `limit`. Append `/{memory_id}?version=N` to inspect an exact version. |

Rust callers persist and read versions with `Service::{save_member_memory,member_memory,withdraw_member_memory}`.
Other members are denied and version conflicts return 409. A private authored revision uses its own identifier, separate from indexing source events.

Call `context_private_memory_save` explicitly with `{identity,content,expected_version,idempotency_key}` to receive
`{memory_id,version}`. Use 0 to create and the current version to correct. An identical retry returns the original receipt.
A stale version or a changed request with the same key returns `VERSION_OR_IDEMPOTENCY_CONFLICT`.
For question-based retrieval, use the `memory` route of `POST /v1/context` or MCP `recall`. Current explicitly saved matches
owned by the caller use `authored_memory` provenance within the shared candidate and byte budgets. Use the GET path in the table
to verify an exact version.

Recall checks member scope, active state, the current version, and content in one authorized SQLite read snapshot. New requests use the authorization in effect after Key rotation or revocation.

## Explicit memory identity

`POST /v1/memories/identified` example.

```json
{"identity":{"subject":{"kind":"service","stable_id":"billing"},"predicate":"release.approval","context":{"environment":"production"}},"content":"生产发布需要两人审批"}
```

Supported subject kinds are user/agent/project/service/team. stable_id is a stable application identity, distinct from the API key principal. Identity includes authenticated scope, subject, predicate, and sorted context, without content or version. Unknown fields are rejected. Predicates use lowercase ASCII. Context values compare verbatim without alias or semantic normalization. The same identity appends a version. Different subjects, conditions, and workspaces stay separate. Concurrent writes use optimistic expected_version checks, with job state authoritative.

Content item reads add `identity`, null for legacy memory or knowledge. Identity is bound to a content item and immutable, and cannot be recreated after deletion. A legacy fact key that collides with the canonical identity encoding causes a 409.

lookup accepts the identity above without content and matches exactly in the key's scope. Aliases and semantic approximations are unsupported. Missing, unpublished, deleted, or source-withdrawn content items return 404, without falling back or creating content items, sources, or jobs. A missing identity table is an error, not a valid miss or empty result. The returned version is not a write lock. The final job version check remains authoritative.

New databases always contain the complete identity schema. Startup rejects absent tables and incompatible databases. It performs no automatic repair or upgrade. See [OPERATIONS](OPERATIONS.en.md#memory-identity-checks) for the read-only check. MCP retrieval supports `memory_identity` filtering.

## Identity status and source verification

`GET /v1/assets/{id}` returns normalization_status. Explicitly bound memory uses explicit_identity. Standalone evidence uses unnormalized, including conflicts, negations, proposals and ambiguities. Legacy fact_key memory uses legacy_unidentified, and knowledge uses not_applicable. The status describes identity binding only, without assessing truth or model semantics. Historical versions use the same content item identity. Legacy memory is not normalized automatically.

A Workspace Key can use GET /v1/events/{id} to compare a search locator's byte range with the original source, including for failed or zero-result capture. Withdrawn sources, deleted file sources, and sources from another workspace are unavailable. Logical deletion retains underlying original text, with no physical erasure feature. Memory semantics supplies a separate status for unnormalized memories. Automatic identity merging is unimplemented.

## Identity annotation in retrieval and context

Each search hit adds identity (null if unbound) and normalization_status (explicit_identity/unnormalized/legacy_unidentified/not_applicable) as in content item reads. Full identity comes from the SQLite content item binding. The system does not trust model or vector store identity claims. Recheck current version, scope, and sources before returning.

resolve chunk citations and their JSON annotations before the text include kind, identity, normalization_status, and context_policy=identity-provenance-v1. Graph citation format is unchanged. Citations, titles, annotations, and text count against the byte budget. Chunks are included or omitted in full, so annotations can reduce text capacity. Status indicates binding and does not express truth, validity period, or confidence. Conflict detection and typed budgets are not implemented in this path.

## Exact identity retrieval filters

search/resolve accepts optional memory_identity as full `{subject,predicate,context:{}}`. Omission retains mixed retrieval. With the filter, only current-scope memory with an exact full identity is kept. Legacy unidentified memories, knowledge chunks, and graph expansion are excluded. Validate before model calls and reject aliases, semantic approximation, partial conditions, and unknown fields. Invalid identity returns 422 and valid misses return empty. The filter does not replace authorization, and versions, sources, and tombstones still apply. A complete current schema without an explicit binding has no match. A missing identity table is a storage failure and is neither an empty result nor automatically upgraded.

The complete identity first locates an authorized content item. Keyword/vector ranking and truncation only consider that content item, then recheck version, source, tombstone, and permissions. Unfiltered search still has branch candidate caps. Identity restriction does not guarantee semantic recall. Use lookup to locate the current content item by itself. Responses echo memory_identity, resolve forwards it, and HTTP/MCP support it. CLI omits the filter by default.

## Caller version preconditions for explicit writes

memories/identified and captures/identified accept optional nonnegative expected_version. 0 requires no published version, while an unpublished reservation may exist. Positive values must equal the current version in the acceptance transaction. A mismatch returns 409 and rolls back without creating source or job. Negative values return 422. Omitted or null uses the target version at admission. Explicit writes can append a version. Extraction saves separate evidence for a published identity.

Pass lookup's version to the write endpoint to cover the concurrency window between read and admission. After acceptance, the Worker still checks the admitted version. A change fails the job, and admission does not promise synchronous publication. A successful replay of the same idempotency key and request returns the original admission before checking later changes. A different expected_version changes the request and conflicts. Omitted and null are excluded from the canonical payload to preserve replay of existing keys.

## Message batch Rust library APIs

The following capabilities are available through the public Rust Service API.

- `submit_message_batch(auth, key, MessageBatch, AcceptedMessageSpec)`. Accepts an external batch_id, session_id, and ordered SourceMessage array. Atomically persists source, content item, job, and `oc_commands` receipt. Each batch uses workspace-scoped `message_batch.ingest` idempotency. Ordinary commands remain principal-scoped. The key is 1–200 ASCII bytes and callers cannot select the deduplication domain.
- MessageBatch batch_id/session_id are 1–4096 UTF-8 bytes without NUL. Each batch has 1–256 messages and a total body limit of 1,000,000 UTF-8 bytes under general text validation. role is a verbatim 1–64 UTF-8 byte label, not blank and containing no controls, for example system/tool, and grants no privilege. timestamp is optional signed i64 Unix milliseconds. Omitted/null values do not use current time, and timestamps do not reorder messages.
- `AcceptedMessageSpec::raw_only(profile)` pins `message-batch-ranges-v1`, parser_version=1, chunking_version=1, raw_only=true, and embedding profile. Admission writes the full specification into the original job payload. The full batch and spec enter the request hash. Reusing a key with changed content/session/order/role/time/parser/profile/mode conflicts without a new job. Recovery and explicit retry retain the original specification. Processing refuses model profile mismatch.
- `IngestReceipt` holds original `asset_id` / `source_event_id` / `job_id`, target version, and specification, not a permanent success. `message_batch_status` / `wait_message_batch` reauthorize and observe that batch, distinguishing Pending, Retrievable, Failed, CancelledOrSuperseded, and Invisible. Retrievable requires the exact target version, a valid source, original chunks indexed for all target profiles, and matching ledger generation.
- Message-batch receipts are scoped to the workspace. `job.created_by` records the original submitter. See [jobs and read visibility](#jobs-and-read-visibility) for member credential rotation. Worker, retry, final publication, and post-I/O reads revalidate live permissions. Cleanup is privileged reclamation. A current admin may explicitly retry cleanup after the creator is revoked.
- Original source JSON keeps complete batch/session/role/timestamp and input order. Chunk locators include source_event_id, external_batch_id, message_index, source_path, UTF-8 byte_start/end within the message, and parser spec. Batches in the same session are not differentiated solely by local message_index. Raw batches do not fabricate SessionTurn or Feedback.

## Explicit memory semantics

New databases provide the following endpoints. Existing databases do not install semantic memory tables automatically. All scope comes from authentication. Writes require Idempotency-Key.

- POST /admin/memory-properties. Admin only. Registers an immutable property, for example {"predicate":"database.engine","cardinality":"single","required_context":["env"]}. cardinality is single or multi. required_context has up to 32 valid condition names. Replaying the same definition is allowed. Changing it or taking over a property used by existing explicit identities returns 409.
- GET /v1/memory-properties/{predicate}. Reader can read a registered property in the workspace. An unregistered property returns 404.
- POST /v1/memories/semantic. Writer or above. A duplicate fact synchronously returns `{state:"duplicate",asset_id,version,source_event_id}` and saves this source without creating a version or job. No job_id is present. If publication is needed it returns `{state:"accepted",asset_id,source_event_id,job_id,semantic_status,normalization_status}`. The existing single Worker publishes, and a new publication can only be claimed after job completion. Registered properties cannot be written through /identified or /captures/identified (409). Legacy explicit identities with unregistered properties and legacy fact_key keep their semantics.

Example semantic request.

~~~json
{
  "identity": {"subject":{"kind":"service","stable_id":"Atlas"},"predicate":"database.engine","context":{"env":"production"}},
  "content": "Atlas production uses PostgreSQL.",
  "operation": "assert",
  "expected_version": 0,
  "statements": [{"value":"postgresql","quote":"Atlas production uses PostgreSQL.","byte_start":0,"byte_end":33}]
}
~~~

content is the immutable original source. quote must exactly match the UTF-8 half-open byte range. There are at most 32 statements or set members. value is 1–256 bytes with no surrounding whitespace or control characters. quote is at most 8192 bytes. Existing text limits also apply to content. Values compare as exact strings with no synonym or Unicode folding. The stable subject, predicate, and conditions in identity jointly locate the content item. Missing required conditions or an unregistered property returns 422.

| operation | Behavior |
| --- | --- |
| assert | Creates the first fact. An equal value returns duplicate without a version or job. An opposing single value publishes independent conflict evidence. For an existing multi-value set, a subset qualifies as duplicate. Use supplement to add values. |
| update | Single-value only. Explicitly updates and appends a version. |
| supplement | Multi-value only. Unions by exact value, retaining original sources and locators of existing members. |
| negate / propose / ambiguous | Publishes independent unnormalized evidence without binding or overwriting current identity. |

Multiple distinct values in a single-value request become conflict, without choosing the last. Omission of identity similarly retains ambiguous evidence, while negate/propose keep their specific statuses. expected_version must be 0. For uncertain input with identity, use it only as a suggestion. The registered property and required conditions are still checked, but expected_version does not authorize an override because no target fact is updated. The interface infers no alias and adds no review queue. The caller explicitly classifies operation and value. An exact quote does not establish truth.

Determinate facts require nonnegative expected_version (0 before publication, below i32::MAX), checked at admission and publication. A stale request returns 409. A job that loses a race after acceptance is superseded. The same key and request reuse the original response, and different content returns 409. Duplicates still save original source and audit evidence without adding the new input as extra support for an existing version.

Uncertain evidence has normalization_status=unnormalized in search/resolve/get, and locator.semantic_status is proposed/negated/ambiguous/conflict. Suggested identity appears only in locator.suggested_identity and does not bind the content item. Determinate facts have explicit_identity. Exact memory_identity retrieval excludes evidence with suggested identities.

Semantic locators use parser=memory-semantics:v1 and contain semantic_value, original source_event_id/source_version, byte_basis=source_utf8, byte_start/end, and full support_sources. SearchHit.source_event_id identifies the quote's original event. hit.version is the current content item snapshot version, and locator.source_version gives the original source version. get/lookup semantic_values lists members' sources and never treats concatenated snapshot content offsets as original offsets.

Multi-value state uses whole-snapshot validity. Withdrawing any supporting or operation source immediately excludes the entire snapshot from search/resolve/get/lookup, without historical fallback. A later explicit supplement may rebuild from valid remaining members and creates a publication job even if values duplicate. If the current snapshot's publication source was withdrawn, normal cleanup removes its chunks. Later writes must resubmit facts to keep, without automatically pulling from history. Generic restore cannot restore semantic memories. Submit a new semantic write. Original content and historical locators are not rewritten. The rule is conservative and does not provide per-member independent publication or automatic recovery.

## Semantic conversation capture

New databases can use `POST /v1/captures/semantic` or `Service::semantic_capture`. Writer or above and an extraction model are required. Capture occurs only on explicit requests, without background session monitoring. Callers supply original text preserving speakers and conditions plus a complete list of allowed identities. Source text and models cannot create stable subject IDs, property definitions, or authorizations.

```json
{
  "content": "用户：Atlas 在 production 使用 PostgreSQL。",
  "targets": [{
    "identity": {
      "subject": {"kind": "service", "stable_id": "Atlas"},
      "predicate": "database.engine",
      "context": {"env": "production"}
    }
  }]
}
```

Admin first registers the required properties. Each target's property must be registered with all required conditions. Only identity is needed for routine capture. When expected_version is omitted, the admission transaction reads the published version and saves it with the job. Explicit versions remain a precondition, with 0 for no published version. A mismatch returns 409 without a source or job. Duplicate identities in targets are disallowed. Targets authorize identity matching. The former `allow_update` field returns 422. Capture preserves a different single value classified as assert as conflict evidence. Use `/v1/memories/semantic` for an explicitly confirmed update.

The entire target list is not locked after admission. Deterministic candidates using semantic memory check the target version at routing. After the plan is saved, the Worker revalidates the actual memory entry's version after routing, sources, and visibility on retry/recovery and before final commit, including whether a duplicate is still a valid current fact. Unused targets and targets only retained as suggested_identity in unnormalized evidence are not identity-version preconditions for final commit. Negation, proposal, ambiguity, and an update classified by the model do not modify suggested identity. Deterministic assert checks the target version before routing to conflict, and then publishes independent conflict evidence. A lost version race for an actual determinate fact supersedes the entire job without partial publication.

content is limited to 64 KiB UTF-8 with up to 20 targets. Empty targets are valid but produce only unnormalized evidence. The model returns up to 20 candidates with 32 total statements, at most one candidate per non-null target (merge conflict statements in one candidate). Quotes are limited to 8192 bytes, values to 256 bytes, and final sets to 32 members. The model may return only target index/null, operation, and statements with exact source ranges. Unknown fields, duplicate targets, invalid ranges, and excess bounds reject the entire batch without partial publication. Invalid requests return 422, version/idempotency conflicts 409, and missing model 503. Model failures after acceptance appear in jobs. Error responses and logs omit source text and model diagnostics.

If the model classifies negation, proposal, ambiguity, or no target match, route through unnormalized memory semantics. If the model still returns update, capture saves its quote as ambiguous evidence. Use supplement to append to multi. Incompatible operations such as single supplement fail the job. Duplicate values retain the submitted source and add no version. Model extraction makes judgments within caller scope. Exact quotes, identity restrictions, and version checks do not prove semantic correctness.

Admission returns `{state:"accepted",source_event_id,job_id}`. On completion, `result.memories` lists asset_id, version, target, requested_operation, state (published/duplicate), semantic_status, identity, and normalization_status in model candidate order. An empty candidate list returns an empty array. All duplicates may complete without creating a version. lookup/get/search/resolve retain their endpoints, and `memory_identity` is the search filter.

Locators use the original source and byte ranges from memory semantics. New extracted members add `extraction:{parser:"semantic-capture:v2",model:"配置的模型名称"}` with the configured model name. Old members preserve their source version and extraction metadata. They are not marked as new model or input. Source withdrawal hides the whole semantic snapshot with no automatic fallback. Memories can be reused across sessions and clients using the same stable logical key; other keys in the workspace cannot read them. This endpoint stores neither structured SessionTurn/Feedback nor Improve/Learning distillation.

## Session archiving and idempotent feedback

Callers explicitly submit SessionTurn archives. `state:"archived"` confirms archival and `state:"recorded"` confirms feedback. Use Retain to [submit experience directly](contracts/memory-consolidation.md#写入) or [derive Learning from feedback](#use-retain-to-derive-learning-from-feedback).

Reading and writing archive turns and feedback require the Workspace Key. `session_id` must be bound to the authenticated logical key. Tenant, workspace, and logical key are authentication-derived. Reads, writes, and retries recheck credential validity. session_id, turn_id, feedback_id, and evidence UUIDs must be non-nil. POST requires `Idempotency-Key`. Unknown fields, missing required fields, and unknown enum values are rejected.

`POST /v1/sessions/{session_id}/turns` example.

```json
{
  "turn_id": "11111111-1111-4111-8111-111111111111",
  "question": "Atlas 使用哪个数据库？",
  "answer": "使用 SQLite。",
  "used_evidence": [{
    "kind": "chunk",
    "id": "22222222-2222-4222-8222-222222222222",
    "asset_id": "33333333-3333-4333-8333-333333333333",
    "asset_version": 2,
    "chunk_id": "22222222-2222-4222-8222-222222222222"
  }]
}
```

- Question and answer must be nonblank and no longer than 65,536 UTF-8 bytes each. `used_evidence` is required, with up to 64 distinct references. Submit only the subset actually used. When `evidence_use` is omitted or `reported`, an explicit `[]` reports that no evidence was used.
- When use was not observed, submit `evidence_use:"unknown"` with `used_evidence:[]`. Turn GET and private EvidenceBundle provenance retain the `unknown` state. The text and any private feedback remain scoped to the logical key. Improve skips these turns with `evidence_use_unknown`.
- Optional `client_thread:{client,thread_id}` reports the turn's client grouping. Use `codex` or `claude_code` and a stable, non-nil UUID derived from the native thread ID. Preserve it on retry.
- Asset reference kinds are chunk, entity and relation. A chunk id must equal chunk_id. A graph reference's id is the entity or relation ID; the caller selects chunk_id for the supporting chunk actually used. asset_version is the exact positive integer historical version, not an alias for current version.
- The server verifies chunk, content item version, root source, all semantic-memory snapshot support sources, and scope. Graph citations also match kind/id/root source/version owner and committed graph ledger. Current graph ownership is at source/version level. The selected chunk must belong to the same support source/version. The API does not prove per-chunk graph extraction alignment.
- Older versions with valid support can be archived after a newer update and need not match current_version. The archive stores the complete original locator, including parser, byte ranges, extraction, and semantic-memory support_sources. It does not reinterpret historic offsets.
- GET asset entries in used_evidence are `{evidence_ref_id,reference,source_event_id,source_version,version_source_event_id,locator}`. reference is the caller input above, and evidence_ref_id is allocated and persisted on first archive. source_event_id/source_version refer to a semantic member's original source. version_source_event_id is the snapshot's root source, and reference.asset_version is the content item version used. These identifiers are distinct.

The same ordered list also accepts the private references below. The server checks the authenticated workspace and logical key. A version is a positive integer, IDs are non-nil UUIDs, and all listed fields are required. Do not send a chunk ID, locator or source fields with private references.

| Input in `used_evidence` | Server-derived `locator` on read |
| --- | --- |
| `{kind:"authored_memory",memory_id,version}` | Original UTF-8 `byte_start`, exclusive `byte_end`, `content_sha256`. Read the same version with `GET /v1/memories/private/{id}?version=N`. |
| `{kind:"long_term_memory",memory_id,version,as_of_ms}` | All `citations` of the exact revision, each with `source_event_id`, `effective_at_ms`, UTF-8 `byte_start`, exclusive `byte_end` and `quote_sha256`. Reopen `GET /v1/memories/long-term/{id}?version=N&as_of_ms=T`. The reference names the whole dated conclusion, including conflict alternatives. |
| `{kind:"session_turn",session_id,turn_id}` | The committed original turn's `source_event_id` and `request_hash`. Use the authorized turn GET to inspect the original. This does not report use of its nested citations. |

The turn GET and MCP `context_turn_get` return each private item as `{evidence_ref_id,reference,locator}` with `locator.type` equal to `reference.kind`. MCP continues to return JSON in text content. The archive never copies quoted private text into these locators. A missing, inaccessible or withdrawn dependency rejects a new report as a whole. Existing immutable history and identical retries keep the original IDs and locators. New downstream use rechecks support, including earlier turns, with a bound of 64 distinct cited turns per dependency walk.

Successful archival returns HTTP 200 and `{session_id,turn_id,source_event_id,state:"archived"}`. Under the same authorized logical key, retrying the same turn, text, and ordered evidence returns the original IDs. The sequence reservation binds the original request even before embedding or the AnySeek write completes. Changing the input after reservation returns 409 even with another idempotency key. AnySeek commits the body and projection atomically. Retry with the original request after a lost receipt.

Archive receipts include `memory_job_id`. By default the durable worker only extracts candidates. The owner can inspect `GET /v1/jobs/{job_id}` or use `context_turn_get` with `include_memory_status: true`; thread pages also return `memory_extraction`. An ordinary candidate job returns `outcome:"awaiting_retain"` and `result.candidates:[{candidate_id,content}]`, which may be empty. Extraction failures preserve the original turn and retries reuse the extraction job.

**Personal preference consolidation is off by default.** Read `{version,preferences}` for your logical key with `GET /v1/memories/private/preferences`. With write access, POST `{expected_version,preferences}` to the same path with an `Idempotency-Key` to replace the complete list of approvals. Only registered single-valued preferences with finite choices qualify. An empty list disables consolidation. This applies to future turns without backfill or automatic sharing. A successful job returns `consolidated` and a separate source. Unconfirmed input may return `needs_confirmation`. Recognized sensitive turns return `skipped`. The original conversation is preserved. See [configuration, limits and withdrawal (Chinese)](contracts/memory-consolidation.md#按成员批准私有偏好归纳).

The originating logical key explicitly confirms one candidate with `POST /v1/memories/retain` (with `Idempotency-Key`) or `context_memory_retain` by submitting `{archive_candidate:{job_id,candidate_id}}` without `content` or `experience`. The response is `{state:"accepted",asset_id,source_event_id,job_id}`; inspect the save job by ID. After the save completes, the memory enters the owning key’s catalog, Search, and Context Bundle. Other keys in the same workspace cannot retrieve it. Confirming the same candidate again does not create a new job, and replay cannot republish it after withdrawal. Existing long-term memories are not bulk-modified. Sharing requires promoting selected memories to knowledge with disclosure, review, and publication. Withdrawing a memory source hides its derived memory and preserves the original turn. This layout targets fresh databases; existing incompatible layouts are rejected without converting memories or replaying old candidates.

Read one turn with `GET /v1/sessions/{session_id}/turns/{turn_id}` or page in registration order with `GET /v1/sessions/{session_id}/turns?after=0&limit=16`. Use `next_after` to continue. Write attempts and withdrawals can leave gaps. A missing established collection, incomplete known turn, or digest mismatch returns 503.

`GET /v1/session-threads?limit=30` lists the current logical key's threads in server-issued `thread_id` order. Items contain `session_id`, `thread_id`, `client`, `turn_count`, and `last_turn_at`. Turns with no client thread form one entry per private archive with `client` set to null. Pass `next_after` as `after` for the next page. Use the returned IDs in `GET /v1/sessions/{session_id}/threads/{thread_id}/turns?after=0&limit=16` to read that thread in archive sequence order.

Feedback request examples for the original turn or an exact archived reference returned by GET.

```json
{"feedback_id":"44444444-4444-4444-8444-444444444444","target":{"type":"turn"},"rating":"helpful","comment":"回答解决了当前问题"}
```

```json
{"feedback_id":"55555555-5555-4555-8555-555555555555","target":{"type":"evidence","evidence_ref_id":"66666666-6666-4666-8666-666666666666"},"rating":"unhelpful"}
```

rating accepts only helpful/unhelpful/neutral as the caller's judgment, without inferring truth. comment is optional or null and capped at 4096 UTF-8 bytes. Targets must belong to the archived turn in the path. Feedback may not refer to unused hits, other turns, or other scopes. At most 256 immutable entries per turn. At capacity, new entries return 409 while exact replays can still succeed without truncation. The unique domain key is tenant/workspace/principal/feedback_id. The same semantic request reuses results; changed turn, target, rating, or comment returns 409. Feedback does not overwrite, edit, or delete prior ratings or directly change ranking or weights. POST returns `{session_id,turn_id,feedback_id,principal_id,feedback_sequence,state:"recorded"}`. GET returns `{session_id,turn_id,feedback:[...]}`. Feedback retains the original request and created_by/created_at. Turn GET also includes feedback.

Archived turns support append and read. Workspace and administrator APIs retain the original turns.
[Backup and recovery](OPERATIONS.en.md#private-archive-and-paired-recovery)

`POST /v1/context` retrieves private turns when the caller selects the `session` route.
MCP `recall` includes it when `routes` is omitted. Both require an active Workspace Key.
`session_id` and `exclude_session_id` require the session route. Keyword, vector, and hybrid
search use the workspace and logical-key collection. Origence deduplicates by turn ID and checks
live authorization and withdrawal before delivery. `scanned` counts directory candidates before
final validation.
Keywords cover the complete turn. Vectors represent up to the first 4096 UTF-8 bytes of the
question and answer separately, cut at a character boundary. Meaning present only in a long
answer's tail is outside the vector projection. `allow_partial` permits keyword fallback when
embedding is unavailable.

## Use Retain to derive Learning from feedback

New databases only. Existing extraction configuration provides proposals and independent verification without an additional provider, trigger, rank reweighting, or identity override. Call explicitly.

- Send `{"experience":{"session_id":"<private session UUID>","improve":{"improve_id":"<operation UUID>","conditions":["staging releases only"],"max_feedback":32}}}` to `POST /v1/memories/retain` with a Workspace Key and `Idempotency-Key`. MCP `context_memory_retain` takes the same `experience` and an `idempotency_key`. `improve_id` must be a non-nil UUID. Reuse the same payload on retry. `conditions` requires 1–8 distinct nonblank entries of up to 256 UTF-8 bytes each. `max_feedback` defaults to 32 and accepts 1–32.
- `GET /v1/improvements/{improve_id}` (Workspace Key). Returns status, parent job, frozen watermark, counts, persisted proposal/verification state, Learning child jobs, and safe errors. Frozen Q&A and raw model responses are omitted. These administrative fields remain readable after dependency withdrawal.
- `GET /v1/learnings/{learning_id}` (original logical key only). Returns still-valid published Learning with a private statement, conditions and support pointers without original Q&A quotes. The owning logical key can reuse the content and conditions through Search/Bundle; workspace sharing requires knowledge promotion.

Feedback uses a monotonic workspace-transaction feedback_sequence. Identity remains tenant/workspace/principal/feedback_id. Equal or backward timestamps do not affect batching. A freeze contains up to 32 feedback entries and 128 KiB JSON. An oversized first entry fails without consuming the watermark. Each fully serialized proposal or verification model request is also capped at 128 KiB. A verification request that exceeds it after adding candidates fails before sending and without consuming the watermark. Cancel and retry with a smaller batch. Turns invalid at freeze keep only skip IDs, without hidden text. At most one accepted/publishing run per session. Repeating a command or improve_id reuses its domain result and changed requests return 409.

The Worker proposes, persists, independently verifies, persists, and then registers knowledge items, Learning support, and regular Ingest child jobs in one transaction. Up to 8 candidates. statement/why are limited to 8192/4096 UTF-8 bytes respectively, with 1–32 exact supports per candidate and each quote capped at 4096 UTF-8 bytes. Supports bind the frozen turn_id, principal_id, feedback_id, question/answer field, and UTF-8 quote range. Model conditions must exactly match the caller's entries. Verification reason accepts limited safe codes. helpful does not prove a fact, and unhelpful does not permit negating or overwriting memory.

The completion watermark advances atomically only after all accepted children publish. Empty candidates, rejection, and exact duplicates have explicit outcomes. Exact novelty compares only statement and conditions without semantic deduplication. Cross-session concurrency or persisted verification replay checks active accepted/published reservations in the registration transaction. A conflict rolls back all registration, supersedes the parent job, and leaves the watermark unchanged. Explicitly cancel the unfinished run and restart with a new improve_id. Generic retry cannot bypass reservations. Each Learning publishes atomically, without simultaneous visibility across Learnings. Failed children keep `asset_id`, `source_event_id`, and `job_id` and use existing `/v1/jobs/{id}/retry` with saved stage results. A crash between external model response and local commit can repeat the call. Exactly-once model network calls are not guaranteed.

An Improve run may remain publishing after its parent model job completes. Cancelling the parent also cancels unfinished children and releases the run without advancing the watermark. Already published Learning remains valid and visible. Cancelled runs and child jobs cannot be retried. Submit a new improve_id. Exact published duplicates do not create new content items. Completed runs cannot be cancelled. Permanent source invalidation can use cancel and a new request. A transient failure does not silently consume feedback.

Learning is a private experience with a dedicated retrieval route. Each chunk's locator.learning retains conditions and support IDs. resolve renders the conditions with the chunk and counts them toward budget. Learning generates keyword/vector only, without summaries or graph projections that could lose conditions. Other knowledge settings remain. Generic knowledge update and restore cannot rewrite Learning.

All support turns must be wholly valid, including actual citations not selected by a candidate, exact historical versions, root sources, and all original semantic-memory member sources. Recheck on proposal/plan replay, indexing, final commit, search, get, resolve, graph, and original-source reads. Candidate budgets apply after invalidation filtering. If a Learning is supported by turns referring to another Learning, transitive validation is capped at 64 distinct Learning/turn nodes. Cycles or over-limit chains fail without truncation. Withdrawal hides immediately before asynchronous cleanup. New versions and restore cannot resurrect invalid historical support.

Deterministic fixtures establish engineering flow only. Real verification accuracy, fact quality, and Agent gains require independent acceptance. See EvidenceBundle below for unified context. Real Agent comparisons remain separate.

## EvidenceBundle for unified context

`POST /v1/context` is read-only and takes no idempotency key. The HTTP response sets `Cache-Control: no-store`. It shares `EvidenceInput` / `EvidenceBundle` with MCP `recall` and Rust `Service::evidence_bundle`. The minimum input is `{"query":"Atlas"}`.

Optional fields include `mode` keyword (default)/vector/hybrid, `allow_partial` default false, and `budget` default 4000, range 0–32000, in **actual UTF-8 bytes**. `routes` is a list of unique route configurations. Each `route` is memory/knowledge/learning/session, with `limit` default 20, range 1–100, and `max_bytes` default 4000, range 0–32000. When `routes` is omitted, HTTP and Rust use the first three routes and MCP `recall` uses all four. An explicit list selects the requested sources. Unknown fields, repeated routes, and invalid budgets are input errors.

`memory_identity` only restricts memory by exact subject, predicate, and conditions. Knowledge and Learning scopes are unaffected. `applicability_context` is up to 32 nonblank caller condition strings, each at most 256 bytes. Every Learning condition must match verbatim to mark `caller_context_exact_match`. Otherwise retain and mark `unverified`. Neither establishes actual applicability.

The memory route includes consolidated topics for ordinary queries such as `{"query":"What is Atlas's domestic hotel reimbursement limit?","as_of_ms":1796083200000}`. `as_of_ms` selects the fact's business time in Unix milliseconds, defaulting to now. Each `long_term_memory` provenance has the chosen `state`, versioned `timeline`, and original UTF-8 quote spans. For automatic preferences, current recall cites the latest support per value. Pin `version` to retrieve all valid sources for that revision. `conflicting` and `unknown` have no selected value. The console opens the original text and verifies the published quote. [Field and budget details](contracts/evidence-bundle.md#typed-provenance-and-applicability)

Ordinary `memory` retrieval also matches current explicitly saved private memories owned by the authenticated logical key.
Their `authored_memory` provenance carries `memory_id` and `version` for `GET /v1/memories/private/{id}?version=N`.
An explicit `as_of_ms` leaves out these current private memories.

See the [session archive and retrieval rules](#session-archiving-and-idempotent-feedback).

Returns `rendered_context`, `items`, `conflicts`, `warnings`, scope, policy, requested/effective mode, byte counts, and per-route accounting. Each item retains type, retrieval lane, conditions, applicability, identity, score kind, and stable citation. `asset_chunk` distinguishes asset, source, and version-root identifiers. `session_turn` keeps its exact archival references. Shared candidates recheck sources before budgeting and in the final snapshot. Private candidates follow the session rules above. Validity describes the snapshot's visibility check.

Deterministic conflict grouping applies only to confirmed/conflict values under the same conditions and explicit single-value identity. All candidates and warnings within a group are retained or omitted together. Prose, different conditions, and multi-value sets are not inferred to be mutually exclusive. Conflict checks cover retrieved candidates only and do not establish absence of cross-document conflict. Deduplicate only exact evidence locations, merging keyword/vector paths without merging similar text.

All titles, citations, conditions, sources, conflict warnings, and separators count toward the actual UTF-8 context budget. Each consolidated topic and its citations form one whole block. Native memory, knowledge, and Learning retrieval share one embedding and use separate candidate filters and budgets. Native retrieval uses raw chunks. Each round prioritizes an explicit session ID, then a memory identity or business time, otherwise published knowledge. Recalled chunks of each knowledge revision stay together. Some keyword questions, including Chinese without punctuation, may get one knowledge-only retry after zero hits. Its matches carry `keyword_question`. Search without a memory identity may also retry only knowledge after zero hits. Search and Resolve report these matches in a `keyword_question:` warning. For memory-only or explicit identity lookups `memory_missing:` indicates no match. In any scope `memory_budget:` reports the largest omitted memory group in bytes. A historical turn cannot replace missing current evidence. Check `current_knowledge_missing:`, `current_knowledge_limit:` (candidate cap), and `current_knowledge_budget:` (byte limit) before applying a rule.

The `archive_roundtrip` markers `chunk_supported`, `authored_memory_supported`, `long_term_memory_supported` and `session_turn_supported` identify exact citation types. Map only observed use into `used_evidence`. Learning returns private support IDs and ranges only to the logical key that owns the archive. Use the authorized turn read to inspect the original text.

See the [EvidenceBundle contract](contracts/evidence-bundle.md). Run real Agent comparisons independently. Fixtures test the tool/model interaction framework and provide no evidence of task gains.
