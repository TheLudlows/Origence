# Storage invariants

**English** · [简体中文](storage.md)

This page defines the data semantics the current code must preserve. See [implementation architecture](../design/current-implementation.en.md) for component responsibilities and [OPERATIONS](../OPERATIONS.en.md) for initialization, failures, and backups. The complete fields and constraints are defined by the [authority schema](../../src/storage/sqlite/schema.rs) and its DDL. This page does not duplicate each field or physical table count.

## AnySeek connection boundary

Local mode uses the Rust SDK to open `OC_DATA_DIR/anyseek` in the host process. Cloud mode configures a remote endpoint and service credential. Both route from authenticated `Scope` to the tenant_id canonical UUID string and a `ws_<workspace_id.simple()>` collection. There is no default namespace, collection setting, or cross-workspace fallback. Remote data requests use `X-AnySeek-Tenant = tenant_id` and `apikey`. Startup opens the local Catalog or checks remote connectivity and credentials, and verifies workspace collections with existing publications. On first use, a new workspace creates a collection using fixed schema. Verify unknown creation outcomes through strict readback. A missing or incompatible published collection or changed analysis digest fails rather than serving an empty collection. Origence still authoritatively checks candidate scope, source, and version. The `origence-content-backend-v2` binding pins target, routing, model space, and analysis digest on first use. It contains no credential. Refuse to open a directory with publications and no initialized digest. AnySeek neither stores nor issues tenant keys.

<a id="adapter-gate"></a>
## Adapter requirements before backend replacement

**Decision.** Keep AnySeek `3.4.1` (`8b535a7e8d305b1b6c3fbe81070b7c4589690eba`) pinned in [Cargo.toml](../../Cargo.toml) and [Cargo.lock](../../Cargo.lock). [Embedded](../../src/storage/anyseek/local.rs) calls `read_groups`, `replace_group` and `withdraw_group`. [Remote](../../src/storage/anyseek.rs) uses `/api/v1/index/{id}/group/{read,replace,withdraw}`. Judge any v2-only candidate against the existing [group protocol and recovery](../design/current-implementation.en.md#anyseek-p1-group-protocol) and [private archive](../../src/storage/anyseek/private_archive.rs). Changing a URL or dependency cannot establish equivalence. Keep the pin to protect original Q&A and prevent partial document delivery.

**Minimal mapping.** Business identity is a scoped item and pinned version or a private turn. Check source version, index generation and business version independently. A collection UID binds a physical instance. Name reuse or alias changes cannot silently rebind it. Use DocID only as a conditional token for a record revision within that instance. Never use it as a citation, group version or idempotency key. Atomic batches, multi-get and row conditions alone cannot prove complete group membership and version at one cut.

| Inject on fresh databases through both SDK and HTTP | Required equivalent observation |
| --- | --- |
| First write, replacement, oversize or interrupted write | One group per immutable version. Commit all chunks, summaries and projections atomically. Private turn body and search members become visible together. Never split into partial successes. |
| Concurrent replacement during read, missing, duplicate or foreign members, UID change | Read group identity, version and complete membership at one cut. Distinguish absence, versioned empty and unavailable. Check text, source, locator, vector profile and graph anchor. Reject mixed generations. Pages can use distinct cuts. |
| Stale CAS, partial or repeated withdrawal and delayed writes | Guard exact member removal or replacement with expected group version. Preserve survivors and required graph anchors. Conflicts change nothing. SQLite hides withdrawn data before cleanup. Cleanup cannot resurrect it. |
| Lost or expired receipt, changed request under one key, restart | Bind operation identity, request digest and CAS. Reject parameter changes. An old receipt proves only a past commit. Confirm only after matching the current complete group to the frozen plan. Only a live job facing a safely rebuildable empty group may rebuild under the original epoch and current CAS. Other unknown outcomes stay unavailable. Never retry blindly with a new ID. |
| Interrupt after Blob persistence, pending ledger, external commit or final commit | Restore the paired, stopped, same-version stores. Compare original hashes, SQLite sources and owners, AnySeek members and projections. Require final authorization, job, source and version checks before visibility. Reject mismatches without reinterpreting history or migrating old directories. |

Extend the [backend checks](../../tools/anyseek_smoke.py) and [archive checks](../../tools/private_archive_smoke.py) for missing fault cases. Compare visible text, pinned citations, denials, error classes and retries for identical inputs through an independent Rust caller and HTTP/MCP. Require equivalent service authentication and tenant isolation. Keep the pin if any evidence is missing. Do not build a transaction coordinator.

## SQLite and minimal metadata

Authority data and jobs use bundled SQLite 3.54.1 (rusqlite 0.43.0, defaults off and bundled enabled), with no ORM or separate async database dependency. `SqliteStore` / `SqliteTx` are the only local relational implementation. Engine marker is `origence-sqlite-v2`. The old engine has no adapter, alias, or fallback path.

SQLite is optional in the library. Under `--no-default-features` the core, parsing, models, Blob storage, and remote AnySeek adapter do not compile or access SQLite. `--features sqlite` enables the authority adapter. `host` enables the full host and SQLite. With defaults disabled, enabling `host` builds for a standalone AnySeek service. The default `embedded-anyseek` also includes the local SDK. The full host keeps original source events, permissions, ownership, version pointers, idempotency, durable jobs, and recovery facts in SQLite. Published text and summary text live in AnySeek.

Requests read metadata that participates in the operation. Empty batches and empty search words return empty. Without upstream candidates, downstream indexes, Summary, sources, and owners are not queried. Missing Learning, failed preconditions, and cancelled parent jobs also stop unrelated reads. Nonempty evidence and required reads/writes still use strict validation. Open and explicit health checks validate full DDL. Business no-ops do not probe the whole schema.

The service transaction performs one initial identity/permission lookup in the same snapshot and records commit requirements. Permissions are checked again before commit and are not cached across requests. Keyword requests reuse the initial transaction for candidate reads. Vector and hybrid close it before model I/O and retain a fresh later snapshot and final publication, withdrawal, and authorization checks.

Persist only business facts, authorization evidence, and recovery state that cannot safely be reconstructed.

- The adapter calculates and stores version and chunk `content_hash` from the original UTF-8 bytes, binding immutable AnySeek text. The host rehashes on read. A version joins chunks in ordinal order without another complete text copy. HTTP and Skill evidence hash fields are unchanged.
- The publication ledger uses its existing complete primary key for idempotent registration. It no longer stores a concatenated `idempotency_key` or makes the Worker carry the redundant string. External publication retains frozen plans and original operation epoch.
- Command request digests, Skill review packet digests, original-file hashes, parser/model provenance, frozen retrieval terms, and owner/index/ledger each support validation or recovery and cannot be removed as duplicates.

Writable connections explicitly use WAL, `synchronous=FULL`, foreign keys, and a 5-second busy timeout. Each pool has at most five exclusive leases. Synchronous SQLite I/O runs on ordered blocking connection threads. Cancelling an await cannot hard-stop SQL. Later operations reject that lease, while queued rollback runs after the original operation and returns the connection. Shutdown waits for leases, rollback, and handles before releasing the host lock, with no additional durable Worker. An issued COMMIT may complete without caller confirmation. Check the original idempotency key and durable state to resolve uncertainty. Await cancellation cannot undo committed data.

With the host stopped and no nonempty WAL, read-only admission uses an immutable connection and creates no sidecar. A committed WAL must be read without immutable mode. SHM read marks are transient SQLite coordination state and are not backup business facts. A read-only access can update them without rewriting the database or committed WAL.

## Collection shared by text and indexes

Each `origence-content-sha256-v1` Record represents one chunk. `payload` is stored unindexed JSON with original UTF-8 text, full locator, optional summary, and model version. The same Record supplies `terms`, a dedicated `summary_terms` field, vector, and graph to their retrieval branches. SQLite removes the `oc_summaries` table and separate summary owners. Summary model versions live in the chunk payload.

SQL retains source and visibility locators, archive proofs and Skill review records, and recovery metadata.
Private AnySeek collections hold complete Q&A, the turn directory, and search fields. SQLite
holds workspace and logical-key ownership, session sequence allocation, command receipts, and
proofs for actual dependencies. AnySeek deletes each body and its index as one group and retains the
group version to fence delayed writes. Directory binding
and collection schema are versioned together.
[Private archive backup and restore](../OPERATIONS.en.md#private-archive-and-paired-recovery)

Parse AnySeek payload outside transactions and compare chunk hash and full locator. Residual generations may have duplicates only if the same chunk payload is identical. Conflicting content cannot be picked arbitrarily. Check the assembled version hash too. GET, Search, and Context start a fresh transaction after remote I/O to revalidate permissions, source, and publication identity. A nonempty Search takes a final snapshot after reading text. Empty results avoid that read. Historical restore reads the original version's immutable chunks, then uses the original publication guard. Missing, truncated, or mismatched data fails explicitly without reparsing original sources. Internal semantic memory merging reconstructs exact quotes from original historical source byte ranges and verifies hashes without remote I/O inside the transaction.

## Identity reservations

- `oc_assets.identity_key` and `identity_json` are both null or both present on a memory entry. `oc_memory_identity_slot` is unique across tenant/workspace, stable logical key, and canonical identity key, preserving reservations after deletion. Memory assets store their stable logical key in `created_by`; audit actors still record the actual credential. Knowledge ownership is unchanged.
- `fact_key` is a separate fact slot. Normal structured writes set it to the same canonical identity key, but the two columns cannot be merged, and legacy fact_key is not a full identity.
- Identity stays bound to the content item. Historical restore does not change it, and deletion does not release the reservation.
- A selected structured identity must validate type, application fields, canonical key, and text consistency. Corruption is not repaired. Check identity mismatch before tombstones so inconsistent content items do not look like ordinary deletion conflicts. Corrupt structured identity is Unavailable. Native column type errors remain Backend. Absence of an identity means unbound.
- Exact identity lookup depends on the schema-guaranteed `oc_memory_identity_slot` index. No silent fallback if it is missing. Combine batched reads in the same transaction without replacing them with row-by-row queries.

## Independent lifecycles

| Object | Semantics to preserve |
| --- | --- |
| Original event / Blob | Immutable input, file bytes, and independent source withdrawal |
| Content item / version | Stable content item identity, current version pointer, and append-only historical text |
| Command / job | Call idempotency, async work, cancel/retry, and creator reauthorization |
| artifact owner | Exact source/version ownership of an artifact. Shared artifacts may have multiple owners. |
| index entry | Index readiness and dimension for artifact, field, profile, and generation |
| publication ledger | External publication status and recovery identity for source, version, surface, and generation |
| Private session / Skill | Logical-key ownership, immutable events and revisions, designated review credentials, and published versions |

`index entry` and `publication ledger` have distinct keys, states, and lifecycles. They cannot substitute for each other. ready plus committed does not establish visibility. Reads still check permissions, current content item version, sources, owner, and semantic snapshot or Learning supports. Job generation, business version, model profile, and execution run_token are independent identities.

Term generation runs in blocking tasks outside transactions. Model-backed jobs save the exact pending plan, and summary terms are derived from the fixed summary in that plan. Ordinary model-free jobs persist the generation, operation epoch, and plan SHA-256. A rebuilt plan must match the original digest. Both paths persist recovery metadata and the pending ledger before writing text, summary, locators, and indexes to the same AnySeek Record outside the transaction. The final authority transaction revalidates and commits. Prepared MessageBatch plans persist with a lightweight receipt digest. Same-generation recovery reuses the plan and verifies the digest. Missing or corrupt data fails explicitly. The digest neither replaces actual index and ledger checks nor rescans all vectors. Job attempts and error text remain with the queue, and the job controls retry limits and execution fencing.

## Sources and validity

Preserve historical locators, parser markers, pages, UTF-8 byte ranges, model provenance, and original support sources. Content item version, original source version, and root source of the snapshot are separate. Never reinterpret historical offsets using the current parser. Withdrawal blocks reads in authority first and then cleans projections. Logical removal does not erase bytes.

All relation composition follows the single-table reads and same-transaction Rust rules in [AGENTS](../../AGENTS.md#sql-query-constraints). Model, parsing, files, and remote index I/O run outside the authority transaction. Recheck authorization before return and commit.

## Initialization and recovery

Create only the complete current schema. A format marker cannot replace full DDL validation. The only older layout accepted is the exact predecessor without the full set of derived tables and indexes. It runs ordinary jobs only. Incompatible databases are rejected without installing tables, migrating, rewriting, or deleting data. Changing models or index targets does not reinterpret durable plans. Same-version reopening, original-plan retries, and offline backup and restore remain. Back up the embedded Catalog with the entire Origence directory. Back up standalone AnySeek collections separately. The Origence directory and remote indexes have no shared transaction or online consistent snapshot.

Field inventory, table-consolidation reviews, and measurements remain at the [pinned historical revision](https://github.com/TheLudlows/Origence/tree/0a1a56c1da74e78be0118782b04a3f5a37251060/docs/contracts) and do not describe current schema or performance.
