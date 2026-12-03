# Origence · Current platform design

**English** · [简体中文](current-implementation.md)

Product and storage boundaries reviewed against main `d4867aa` on 2026-11-27. See [API](../API.en.md) for contracts, [OPERATIONS](../OPERATIONS.en.md) for operation and recovery, [STATUS](../STATUS.en.md) for progress, and [VALIDATION](../VALIDATION.en.md) for acceptance. A1–A6 numbers and explicit anchors are retained for source-code references. Historical designs are in Git. The [architecture plan](agent-data-foundation.en.md) describes first-release goals and acceptance contracts.

## 1. Product scope

Origence is the unified data foundation for AI agents, covering memory, knowledge, Skills, and Trace. It currently provides memory and knowledge writes and retrieval, Skill candidates and approved publication, Run recording and authorized reading, context assembly, and explicit session learning.

- Origence stores, delivers, and traces authorized data. Claude Code and Codex handle inference, orchestration, Skill loading, and tool execution. Origence can call configured models for its data processing and record explicitly submitted turns. Agent hosts manage their native chats, tool processes, and working state. Tool calls still require execution-side authorization after Skill publication.
- New deployments can use the same workspace key for console sign-in and agent access. Private Q&A, feedback, and unpublished candidates are isolated by stable logical key. Rotation preserves ownership of the archive. Deployment administrators can inspect original conversations, Runs, and published memory and knowledge across all workspaces. In membership-based workspaces, workspace admins can still read local Run traces. Writing or replaying a Run requires ownership.
- Memory, knowledge, Learning, and Skills are published in their original workspace. Publishing original private material requires explicit submission and source validation. A workspace can submit a pinned version of its published knowledge for deployment administrator review. Approved copies are available in the global catalog and can be recalled alongside workspace content.
- Claude Code and Codex are the initial pilot hosts. Server preparation, client reports, and owner-transcribed external assessments are recorded separately. Uncollected activity stays unknown. The pilot evaluates real task outcomes and independent assessment. [STATUS](../STATUS.en.md) · [P0 pilot #91](https://github.com/TheLudlows/Origence/issues/91)

## 2. Current architecture

```mermaid
flowchart TD
    C[Claude Code / Codex] --> M[Streamable HTTP MCP]
    M --> H[Origence HTTP host]
    H --> S[Service authentication, scope, use cases, and evidence]
    S --> A[SQLite authority, jobs, and publication ledger]
    S --> K[Skill candidates, selected review packages, approval, and publication]
    K --> A
    K --> E[Explicit package export]
    E --> C
    S --> O[Trace / Run preparation, reports, coverage gaps, and external verification]
    O --> A
    X[Explicit Run event caller] -. HTTP reporting .-> H
    W[Single Worker] --> A
    W --> B[Blob original files]
    W --> R[RetrievalStore]
    S --> R
    R --> F[AnySeek shared text, private turn bodies, and retrieval]
    W --> P[Configured models and parsers]
```

HTTP and the single Worker share one `StorageEngine`. SQLite holds the data directory's exclusive OS lock. MCP clients connect directly to the host's `/mcp` endpoint, the Node.js console uses HTTP, and offline CLI access opens the directory exclusively. Origence can open AnySeek in-process through the Rust SDK or connect to a standalone server over HTTP. Origence holds the standalone service credential. [Operations and deployment](../OPERATIONS.en.md#anyseek-full-text-and-vector-retrieval)

<a id="a1-assets-sources-and-publication"></a>
## A1. Content, sources, and publication

Source events and original Blobs, content items and versions, chunks, summaries, graph objects, SessionTurn, and Learning have separate lifecycles. Preserve original input, historical versions, immutable locators, and parser markers. Indexes are not authoritative for sources. Business versions, source versions, index generations, and technical AnySeek Record/group versions are distinct. Explicit input and controlled extraction reuse a publication path. Commands are idempotent, and retrying a write with a new ID cannot resolve an unknown result.

<a id="storage-design"></a>
## A2. Storage, isolation, and consistency

### A2.1 Storage ownership

| Component | Current responsibilities | Implementation |
| --- | --- | --- |
| SQLite | Permissions, sources, versions and publication ledger, durable jobs, versioned long-term facts, session numbering and withdrawal, evidence used by Run or feedback, Skill records and packages | `context.db` |
| AnySeek shared collections | Published chunk text, summaries, and full-text, vector, and one-hop graph indexes | Routed by tenant and workspace |
| Global AnySeek collection | Pinned global releases, chunks, and keyword index | Dedicated scope reserved for global publication |
| AnySeek private collections | Complete original Q&A, turn sequence, references, and hashes with keyword and vector projections | Routed by tenant, workspace, and logical key |
| BlobStore | Original upload bytes | Local directories addressed by scope/hash |

Origence determines permissions, provenance, and visibility. AnySeek persists text and serves candidates. Recovery of archived or published text requires the matching AnySeek data.

<a id="storage-interfaces"></a>
### A2.2 Interface boundaries

Without default features, the core library does not depend on SQLite. Callers can use pure data contracts, parsing, models, Blob storage, and the remote AnySeek client independently. `sqlite` supplies the authoritative transaction adapter. `host` enables the full host. With defaults disabled, enabling `host` builds for a standalone AnySeek service. The default `embedded-anyseek` includes the host and local SDK. The host still persists and validates permissions, text and versions, sources, idempotency, and recovery state. Empty read sets avoid unrelated tables. Initialization and explicit checks validate full structure.

`StorageEngine` composes `RelationalStore`, `JobQueue`, `VectorStore`, and `BlobStore`. `Service` currently binds to `LocalEngine` and SQLite transactions and is not a generic database runtime. `VectorStore` also carries full-text interfaces for now and `RetrievalStore` implements delegation. Storage SQL stays in adapters. All business transactions carry scope. Model, file, and remote index I/O execute outside transactions. Business state, idempotency, audit, and enqueue commit together. The JobQueue consumer does not register jobs on a separate connection. The old storage capability flags do not exist. `KeyCapabilities` refers to authorization capabilities.

<a id="storage-initialization"></a>
### A2.3 Initialization lifecycle

On startup, open and validate SQLite exclusively, check the backend binding, open the local AnySeek Catalog or verify the remote service credential, persist the routing binding, assemble and check projections and Blob storage, check committed workspace collections, recover jobs and remove orphans, then open the service. Normal startup requires a compatible schema. Automatic upgrades, data conversion, and rebuilding of missing collections are outside startup. See [paired backup and restore](../OPERATIONS.en.md#private-archive-and-paired-recovery) for offline private archive verification.

An AnySeek backend can be selected initially only for an unbound directory with no published full text. Successful initialization stores format, endpoint, tenant/workspace routing, and model profile and dimensions in `full-text-backend.json` format `origence-content-backend-v2` without an API key. On first use, persist the collection analysis digest before publication. It may be absent only without published full text. The read is bounded under the authority's exclusive lock. Sync the staging file and publish it atomically. On Unix also sync the parent directory. Later target or model mismatches and corrupt bindings fail before remote I/O. Rotating a service credential for the same endpoint, route, and model leaves the binding intact. An authenticated Scope determines the tenant UUID namespace and `ws_<workspace UUID 无连字符>` (workspace UUID with no hyphens) collection. First use creates the fixed schema. Reopen strictly checks published collections and does not rebuild missing ones. Ordinary process restart and arbitrary power loss have separate acceptance. Staging remnants are not valid bindings.

<a id="storage-scope"></a>
### A2.4 Scope and retrieval visibility

Scope is derived from authentication and cannot be chosen by models. Full identity, current version, sources, and ownership constrain candidates first. Native search filters before top-k. Recheck before return in a fresh authorization transaction and revalidate permissions at commit. AnySeek namespaces and generic metadata filters do not authorize employees. Origence keeps user and session keys, permissions, and business scope checks. Withdrawn sources and tombstones leave later reads after authoritative commit without waiting for physical projection cleanup. Historical reads still validate sources.

Origence checks all authorized AnySeek candidates in batches for missing or duplicate IDs, source, and generation. Search shares one preflight for summary and body scoring within a request. It can reuse the same identity proof for vector scoring when the scoped generation, candidate IDs, and source versions match exactly. Vector profile and dimensions are verified separately. Scoring stays independent. Metadata and storage errors fail explicitly.

A single ranked chunk with a verified publication identity, or a single chunk in an immutable global release, can be read directly by its AnySeek record ID. The scoped batch read handles multiple chunks and references without an exact generation. Origence verifies the text hash and locator and rechecks authorization and visibility after AnySeek I/O.

<a id="storage-queue"></a>
### A2.5 Single Worker and recovery

Job leases carry creator, scope, generation, and run_token. After model calls, parsing, or external indexing, the final transaction rechecks creator permission, cancellation, sources, current content item version, and run identity. Explicit cancellation blocks late publication without guaranteeing immediate stop of blocking parsing or in-flight remote writes. The existing queue owns bounded durable retry. Database and internal failures and explicitly transient dependencies can be retried. Model and configuration failures keep their classifications. `spawn_blocking` is not a second business Worker.

<a id="storage-consistency"></a>
### A2.6 Cross-storage publication and cleanup

1. The authoritative transaction saves a publication plan and pending ledger. The AnySeek plan retains the original operation epoch.
2. Outside the transaction, write text, summaries, full text, vectors, and graph projections to the same AnySeek collection with complete deterministic identities.
3. The authoritative transaction rechecks run, sources, permissions, and version, then commits version metadata and content hash, owner, ready index, and job completion.
4. After failure or withdrawal, follow the authoritative cleanup plan to remove orphans. Valid evidence for a relationship retains its own owner and projection.

AnySeek writes the immutable publication's chunks as one atomic Record group. One chunk can carry graph metadata. Each new business version uses a separate group. There is no shared Origence/AnySeek transaction. On a lost response, check the complete current group first. Recover with the original plan and epoch. Cleanup uses a CAS on the current group version to preserve other members. A still-valid job after startup cleanup can rebuild with the original plan. If no complete commit can be proved outside the original operation window, preserve failed state without guessing using a new identity.

Job completion removes the retry copies of chunk text, summaries, vectors, and extraction plans in the publication transaction. Message batch receipts retain the target version, generation, model profile, and chunk witnesses for live visibility checks. Ordinary model-free publication stores only the generation, operation epoch, and original plan digest. Retry rebuilds from fixed inputs and checks the original digest before resuming the same write. Pending model outputs remain frozen for exact retry.

One atomic AnySeek group commits a new private turn's body, directory data, and search projection. Stable turn IDs and request digests confirm writes and retries. AnySeek confirms deletion of the group. SQLite reuses ordinary source retraction for existing dependency proofs. [Archive API](../API.en.md#session-archiving-and-idempotent-feedback)

The console thread catalog uses the grouping ID, client type, and archive sequence saved in the final archive proof transaction. Reading a thread loads the AnySeek bodies outside the transaction and rechecks archive scope, group membership, sequence, and source proofs before delivery.

<a id="anyseek-p1-group-protocol"></a>
#### AnySeek group protocol requirements for P1

The pinned SDK and HTTP API expose group replacement, version lookup, and group reads at one cut. Origence uses group reads for individual private turns and paging. Regular publication recovery and cleanup also read the group version and complete membership at one cut. Recovery compares the members with the saved plan. Cleanup verifies that the previously discovered records still belong to the group and protects its graph anchor. Partial withdrawal submits the exact Record IDs with the group version as the CAS. On an explicit `group_withdrawal_unsupported` response it atomically replaces the group with its retained members at the original version. Clearing a whole group still uses group replacement. Rejection, conflict, and unknown outcomes keep their existing handling.

- **Read the version and members together.** The SDK and HTTP operation return the group version and members from one cut. They distinguish an absent group, an empty group with a version witness, and an unavailable collection. AnySeek checks the collection generation, publication barrier, and expiry before handoff. Origence checks the canonical and search members, sequence, digest, and directory or search hit, then verifies authorization, archive scope, and source proof in SQLite.
- **Batch page reads.** The protocol returns a result per requested ID in request order with group and byte limits. Paging must preserve its cursor and withdrawal rules and surface missing groups and errors. The directory and group reads select their own cuts. Multiple batches can have different cuts.
- **Distinguish an original receipt from proof of current contents.** Replaying the original operation ID and complete request can return the original receipt within its retry window. That receipt alone cannot prove the group still contains the publication. Any compact current-state proof must bind collection generation, group ID, version, record count and a versioned canonical digest of all member identities and stored semantics, including text, vectors, graph fields, and any temporal metadata. Origence verifies that proof against the frozen input before publication. Keep the original CAS in any replay path. An expired or missing receipt leaves the outcome unresolved. A later empty group may be rebuilt under its current CAS when the original plan and job are still valid.
- **Remove a subset atomically.** A deletion operation should bind the operation ID, expected group version, and exact member IDs. Commit removals, the new version, and the receipt together. Preserve retained records and the graph-anchor rule. A retry with the same request returns the original receipt. A stale CAS, a member owned by another group, or an operation ID reused with different parameters must fail before mutation.

Acceptance covers concurrent withdrawal, missing and duplicate members, wrong group or collection generation, lost response and restart, unchanged retry receipts, and stale CAS. Validate both the SDK and HTTP paths on fresh data through the normal archive, source, evidence, publication, and cleanup callers. [P1 validation](../VALIDATION.en.md#anyseek-202-p1)

<a id="storage-configuration"></a>
### A2.7 Configuration and failure boundaries

The host selects embedded local or remote AnySeek. In remote mode, library callers use `Service::open_with_anyseek(dir, models, config)`. Unknown backends, missing remote settings, and storage errors do not silently fall back. Only model failures allowed by the request can fall back to keyword under the existing contract.

Origence sends SHA-256 encoded terms to AnySeek, preserving AND and term frequency. Evaluate BM25 ranking on the actual backend and task set. See [API](../API.en.md#unified-anyseek-retrieval) and [OPERATIONS](../OPERATIONS.en.md#anyseek-full-text-and-vector-retrieval) for publication, candidate, response, timeout, analysis configuration, and parsing limits. Full-corpus relevance, capacity, and latency are unaccepted.

<a id="storage-acceptance"></a>
### A2.8 Acceptance

Record engineering regressions, actual engine and Streamable HTTP MCP, real Claude Code clients, and real task outcomes separately. Prior passing revisions do not establish the current head. Average quality cannot offset isolation and source validity failures. See [VALIDATION](../VALIDATION.en.md) for entry points and precise results and STATUS for gaps.

## A3. Identity, sessions, and conditional experience

Explicit memory identity comprises scope + subject + predicate + canonical context. Similarity does not authorize replacement. The [identity specification](../contracts/memory.en.md) defines single/multi-value state, conflict evidence, and whole-snapshot withdrawal. SessionTurn explicitly archives evidence actually used. Single-key workspaces retain original conversations. The durable worker extracts memories into the workspace after archiving. Reprocessing the same source preserves memory deletions. Feedback is idempotent without automatic ranking changes. Improve explicitly proposes, verifies, and publishes Learning via ordinary knowledge publication. It preserves conditions and complete support closure, without learning from all interactions automatically or a separate Guidance lifecycle.

Long-term facts retain versions, sources, and effective times in SQLite. Ordinary Context can evaluate them at a business time. Experience retrieval uses currently visible published Learning. Dated queries use ordinary Context or the long-term memory APIs. Run context preparation rejects `as_of_ms`. [Long-term memory](../contracts/memory-consolidation.md)

Workspace writers can also publish experience on the same publication path with human confirmation or a pinned knowledge version.
New experience source events keep identity and visibility metadata. Ingest and the source reader render the same text from the immutable candidate. Completed Improve runs discard proposal content and retain the count, verification decisions, and child receipts.

EvidenceBundle gives memory, knowledge, and Learning independent retrieval and UTF-8 byte budgets. Session defaults off and only a writer on the current key can read it. Only explicit single-value identity conflicts are recognized. General prose contradictions are not inferred. Session references must not be fabricated as chunk/entity/relation archive references. See the [memory](../contracts/memory.en.md), [learning](../contracts/learning.md), and [context](../contracts/evidence-bundle.md) contracts.

## A4. Skills and Runs

The caller submits Skill candidates. The selected-experience CLI can populate a candidate from a supplied method and one exact source, such as a Run prefix or published Learning version. Candidates, revisions, and notes are private. Owners select a review package for named reviewers. Approval binds exact package and destination. Immutable publications point to the approved review record and package digest. Distribution revalidates sources and can export two client-specific directory formats. Export does not prove native loading or recall of offline copies. See the [Skill contract](../contracts/skills.md) and [selected-experience CLI](../SKILL-CANDIDATE-CLI.md).

Trace is stored by Run under the logical key. The server records exact prepared evidence and reconstructs the rendered context on replay. Clients report tools, Skills, results, and artifact references. Artifact reports keep external IDs and digests. Run owners can link an external assessment record or transcribe its result for an exact prefix. The record identifies how the evidence was provided. Unreported activity stays unknown. See the [Run contract](../contracts/runs.md) and [external verification contract](../contracts/run-verification.md).

## A5. Data model and sources of constraints

DDL defines the physical schema. See [storage invariants](../contracts/storage.en.md) for identity reservations, independent lifecycles, and recovery. New queries follow [AGENTS](../../AGENTS.md) for JOIN-free SQL, transactions, and provenance. Retaining original text, same-version backup/restore, durability, and retry remain required.

## A6. Protocol boundaries

See [API](../API.en.md) for HTTP and library DTOs. MCP exposes retrieval for memory, knowledge, and Learning, explicit private archiving, and Run tools. Run tools forward over HTTP to a running host. Skill download and native client loading are recorded separately. The server cannot recall explicit exported copies. [Dual-client integration](../CLIENTS.en.md)
