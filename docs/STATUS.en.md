# Origence · Current status

**English** · [简体中文](STATUS.md)

Updated 2026-12-08. The local implementation is based on main `fc8ef00` and the current changes. Origence is the unified data foundation for AI agents, covering memory, knowledge, and Skills. See the [product roadmap](ROADMAP.en.md) and [architecture plan](design/agent-data-foundation.en.md) for first-release goals.

AML evaluation-protocol HTTP endpoints and startup switches have been removed. Message batches remain available via the [common Rust library APIs](API.en.md#message-batch-rust-library-apis).

Claude Code and Codex passed cross-client reads of session records under the same key. Bidirectional Skill reuse worked on public synthetic tasks. The official pilot with unseen tasks and independent business sign-off remain open. [#87 Two-client integration](https://github.com/TheLudlows/Origence/issues/87) · [#91 Pilot and verification records](../evals/pilot/README.en.md)

The isolated implementation includes per-library, default-off derived policies, the original publication transaction, the durable worker and final source authorization. See [derived lifecycle](design/derived-knowledge.md). Wiki, graph and rollout have separate acceptance criteria.

| Area | Implemented | Pending |
| --- | --- | --- |
| Memory | Explicit writes and versioned corrections, identity conditions and exact filtering, controlled extraction, source references and withdrawal. Opposing extracted values become separate evidence. Explicit confirmation can update a published single value. See the [memory contract](contracts/memory.en.md). [Long-term memory](contracts/memory-consolidation.md) accepts fact and experience sources through one interface and recalls both together. | P0 real-task acceptance, consolidation quality with a real model |
| Private member memory | Dedicated HTTP, Rust, and MCP interfaces for explicit save and correction. Unified `recall` retrieves memories by question. HTTP and Rust also support withdrawal. Stable logical Key isolation and deployment administrator inspection in the selected workspace. See the earlier Windows client checks for explicit corrections and current versions in [#246](https://github.com/TheLudlows/Origence/issues/246). | Real task acceptance in [#218](https://github.com/TheLudlows/Origence/issues/218). |
| Knowledge | Create and list workspace knowledge bases, ingest into a selected base, and retrieve within it. Text, Markdown, and PDF use the existing asynchronous ingestion, version, publication, and withdrawal paths. Claude Code and Codex share a [local file upload command](CLIENTS.en.md#upload-a-local-file-to-a-knowledge-base). Named bases can require review. Text, Markdown, and PDFs with a text layer share private revisions, comparisons, exact approval, and explicit publication. The console can draft from a memory version. See [knowledge review](API.en.md#knowledge-review), the [knowledge base API](API.en.md#workspace-knowledge-bases) and [memory promotion](API.en.md#memory-promotion). | [#218](https://github.com/TheLudlows/Origence/issues/218) real Agent task acceptance |
| Skill | [Draft from an exact knowledge version](SKILL-CANDIDATE-CLI.md#draft-from-an-exact-knowledge-version), [selected-experience CLI](SKILL-CANDIDATE-CLI.md), selected review packages, exact approval, immutable publication, and online downloads. The deployment administrator reviews Skills and publication follows as a separate action. A historical Windows example verified native loading in both clients and the access restriction after source withdrawal. [Test record](../evals/pilot/native-skill.windows.json) | Cross-client reuse and independent verification with unseen tasks in both scenarios, managed online reload |
| Run retirement | Dedicated Run HTTP, MCP, library, activity, and database surfaces removed. [Retirement record](contracts/runs.md) | See the acceptance evidence for #216. |
| Retrieval and context assembly | AnySeek full-text, vector, and one-hop graph candidates with authoritative revalidation. Default keyword search requires all query terms. Local real-engine regressions passed. Regular context includes budgeted consolidated facts with business dates, timelines, and fixed citations that the console can verify. [EvidenceBundle contract](contracts/evidence-bundle.md) | Model retrieval quality, capacity, and latency acceptance on the current backend |
| Sessions and feedback | AnySeek holds new private turn bodies and directory data by logical key. **Sessions** renders saved questions and answers as Markdown in the console. Supports ID and ordered reads, keyword and vector recall, and explicit feedback. Original private conversations are retained. Use Retain to submit experience with human confirmation or a pinned document version, or to request an Improve job to verify feedback from a private session. | P0 session and feedback evidence in both scenarios |
| Node.js management UI | Workspace key sign-in, deployment administrator inspection across workspaces and global knowledge review, scoped catalogs, asynchronous ingestion, pinned versions and sources. Workspace overview shows the ID and service readiness. Administrator accounts use a separate deployment credential. [#76](https://github.com/TheLudlows/Origence/issues/76) is closed. | End-to-end traceability on frozen tasks is part of [#91](https://github.com/TheLudlows/Origence/issues/91). |

The administrator sidebar switches workspaces and opens Sessions, Memory, Knowledge, Content Management, Knowledge Review, Promotion Review, Skill, and API Key. Content Management contains source records, uploaded files, and Skill drafts. The Skill page supports review and publication; a separate published Skill list is not yet available. When there is one workspace, sign-in opens its Sessions page.

The workspace Knowledge page creates knowledge bases in a dialog and selects the new base. On upload, the console detects supported formats by extension and suggests an editable title from the filename. The page shows upload and ingestion stages. After direct ingestion is accepted, closing the upload dialog keeps its progress and final result on the current page. Successful publication refreshes the catalog and links to the exact published version. Review uploads show the draft status until publication adds the document to the catalog.

Sessions displays archived client threads as cards with turn counts and latest archive times, with distinct Q&A in light, dark, and narrow layouts. Archiving automatically extracts candidates. Only explicit confirmation schedules a save; completed saves are available in the owning stable key's catalog and retrieval. Other keys in the same workspace cannot read them, and rotation preserves ownership. Session details show extraction status and memory text; refresh the memory catalog to inspect saved results. Only knowledge promotion requires review and publication. The new storage layout targets fresh databases and does not convert existing databases.
Administrators and workspace key users can filter readable memories by text and type. The administrator catalog identifies the owning Key and lets administrators inspect source Q&A and withdraw an independently saved memory source.

See [VALIDATION](VALIDATION.md) for exact environments, commits, and results.

## Publication and experience copies

Ordinary model-free publication persists only its generation, operation epoch, and digest for retry. It rebuilds from fixed inputs and verifies the original output before writing. Jobs that use models retain their exact pending outputs and drop them in the SQLite publication transaction. Message batches retain exact receipt metadata. Completed Improve runs retain the proposal count, verification decisions, and child receipts. New experience source events render text from the immutable candidate. See the [publication and cleanup design](design/current-implementation.en.md#storage-consistency).

Skill distribution serves the same files approved for review.

SQLite stores immutable Learning candidates. Private conversation text is read from AnySeek.

Embedded and standalone modes use the same pinned AnySeek revision. Collection admission validates the query candidate limit without relying on the old record count limit. See [deployment](OPERATIONS.en.md#anyseek-full-text-and-vector-retrieval) for the revision and fresh-directory requirements.

Search shares candidate preflight across summary and body scoring. Vector scoring reuses the identity proof when the request shares the same scoped candidates, generation, and provenance. Exact single-chunk reads can use the verified record ID. Validation and outstanding experiments are tracked under [#202](https://github.com/TheLudlows/Origence/issues/202) and [VALIDATION](VALIDATION.md#anyseek-issue-202).

Startup validation and each readiness probe request Info once per required AnySeek collection. A missing collection, contract drift, or a mismatch between a local partition and its Catalog configuration blocks startup or readiness. Info still opens a cold collection. [Readiness deduplication](VALIDATION.md#anyseek-readiness-p19) · [Cold configuration validation](VALIDATION.md#anyseek-cold-config-p19)

Private-turn readback reads the group version, body and projection at one AnySeek cut. Paging reads up to 16 groups per batch in directory order and splits multi-group reads when the engine rejects the batch for its budget. The cursor advances through the last directory entry checked. Origence still verifies provenance, digest, authorization and final authority. [P1.6 verification](VALIDATION.md#anyseek-private-page-group-read)

Regular publication recovery and cleanup read the group version and members in one request. Local collections without archiving withdraw selected members at that version and preserve the retained Record versions. Archive-enrolled and S3 collections use whole-group CAS replacement after an explicit pre-admission refusal. Compact proof of current contents remains under evaluation. [Verification](VALIDATION.md#anyseek-native-group-withdrawal) [P1.7 verification](VALIDATION.md#anyseek-publication-group-cut) [P1 comparison](VALIDATION.md#anyseek-202-p1-gains) · [Group protocol design](design/current-implementation.en.md#anyseek-p1-group-protocol)

## Global knowledge content

AnySeek stores the chunks and keyword index of independent global releases. SQLite keeps each release’s source, review state, and the digests and ranges needed to validate frozen chunks. The shared release catalog exposes approved, live versions.

## Workspace member Keys

Workspaces support multiple member Keys. Each Key stays in its workspace. Private sessions, feedback and candidates are isolated by logical member identity. Rotation retains the member's archive and individual revocation leaves other members and published content available. The sole deployment administrator can inspect full content in any workspace, including private sessions, candidates, attachments and Skill drafts. Ordinary retrieval and explicit publication reads both use the Key's workspace. See the [API](API.en.md#deployment-administrator).

## Origence local and cloud startup

Direct `origence` startup loads `.env` from the current working directory; command-line arguments and existing environment variables take precedence. Normal starts run from the repository root and reuse the configured `OC_DATA_DIR`. The UI also reads the root configuration, with `ui/.env` and process environment overrides. Configuration read errors stop startup; old databases are not automatically migrated or replaced. See [operations](OPERATIONS.en.md) and [validation](VALIDATION.md).

The default build includes the full host and embedded SDK. The cloud image disables default features and enables `host`. Library callers can still enable `sqlite` for the standalone authority adapter.

`origence serve --local` opens the AnySeek Catalog at `OC_DATA_DIR/anyseek` in the same process through the Rust SDK. The host handles startup recovery, verification of published collections, and graceful shutdown. The Windows development script uses this entry point and optionally starts the Node UI. The cloud image runs `origence serve` against standalone AnySeek. The deployment environment provides the address and credential. [Operations guide](OPERATIONS.en.md#anyseek-full-text-and-vector-retrieval)

`origence` exposes `serve`. First startup registers a deployment administrator. The administrator creates workspaces in the console or through HTTP. `origence-deploy` manages the local API and console, and `origence-setup` connects an Agent with a workspace key. Interactive setup offers to reuse or replace an existing key and prompts for a new key after an HTTP 401. Each installer rolls back its own changes and preserves data. [Installation guide](INSTALLER.en.md)

A directly started loopback console can read the local HTTP API's administrator key from its data directory for `admin` / `123` sign-in. The installer generates a random password for remote APIs. [Direct startup](../ui/README.en.md#deployment-administration) · [Installation guide](INSTALLER.en.md#deploy-the-local-api-and-console)

## Streamable HTTP MCP

The Claude Code and Codex plugins use Origence's `/mcp` endpoint for retrieval and other explicit tool calls without a local Origence executable. The server checks the key and workspace permissions on every request and uses the key's default workspace when none is specified. With omitted `routes`, `recall` also searches archived turns for the same logical key. Current explicitly saved private memories use the memory route with versioned references. The two clients share a Node.js hook for optional private session archiving and project-scoped evidence lookup. An explicit source-only request shows the quotations and pinned references before ending the turn. See [client setup](CLIENTS.en.md#direct-http-mcp) and [verification](VALIDATION.md).

## Client session archiving

The plugins archive main-session questions and answers without reporting Runs. Codex pairs by `turn_id`; Claude Code pairs by `prompt_id`. A fresh install [archives new turns from any directory](CLIENTS.en.md#automatic-session-archiving) unless scoped or paused. At the end of each turn, the hook saves the pair to the local queue and a background process handles delivery and retries. The next prompt after reopening the client can resume pending turns in the same archive scope.

## Workspace credentials

Console administrator accounts use a separate deployment credential. Each workspace key is bound to its issuing workspace, and HTTP and MCP workspace parameters act as consistency checks. Administrators rotate Keys in the selected workspace. Sessions are scoped by workspace and logical key. See [identity and credential management](API.en.md#identity-and-credential-management).

## AnySeek service credential and workspace collections

Configure only `OC_ANYSEEK_URL` and `OC_ANYSEEK_API_KEY`. The authenticated tenant UUID is the AnySeek namespace, and the workspace UUID maps to a `ws_<无连字符 UUID>` collection (UUID without hyphens). No separate tenant or collection setup is needed. First use initializes the fixed schema and strictly verifies it by readback after concurrent creation or lost responses. Startup checks previously published collections and does not silently create replacements for missing collections or configuration drift. Binding `origence-content-backend-v2` pins text format, routing, and model configuration. The analysis digest is persisted on first collection use. AnySeek does not issue tenant keys. Origence user permissions and private sessions retain their original semantics. See VALIDATION.

## Unified text and index storage in AnySeek

Original and summary text and their provenance share one chunk Record with full-text, vector, and graph indexes. SQLite removed version/chunk and summary text columns. Follow-up review removed unused chunk terms and redundant summary model versions, and simplified candidate reads to ID sets. Source status, publication pointers, content hashes, and recovery state remain in SQLite. Summary terms live in a dedicated field on the same AnySeek chunk Record and are queried by the hybrid summary branch. Historical reads and recovery use immutable text in AnySeek and fail explicitly if missing or rewritten. They do not silently recompute from original events. Reads hold no SQL transaction during retrieval and recheck permissions, sources, and all native ranking participants before return. New directories and collections use `origence-sqlite-v2` / `origence-content-sha256-v1`. See VALIDATION for exact tests.

## SQLite authority and minimal metadata

SQLite and file-lock dependencies became optional. The core library works without default features, and pure core and Blob/PDF tests load no metadata database. The SQLite authority is verified separately with `--features sqlite`. The host consolidates repeated authorization queries at transaction entry. Keyword retrieval reuses its authorization and candidate snapshot. Empty read sets and subsequent no-candidate paths do not touch additional metadata tables. Current authorization and publication identity are still checked before commit and return.

Local relational data and durable jobs use only rusqlite and bundled SQLite. The old engine, dependencies, and public aliases are removed. Driver defaults are disabled without adding an ORM or asynchronous database library. The lockfile has 112 fewer packages net. The ledger retains composite-primary-key idempotency. After moving text out, persistent version hashes were restored and chunk content hashes added for cross-store verification. Authorization, sources, version history, frozen publication plans, and recovery status remain durable. See [storage contract](contracts/storage.en.md). Linux and Windows CI in the PR verified locks, WAL, transaction cancellation, and recovery using real SQLite. Details and unverified boundaries are in the PR and VALIDATION.

## Historical #76 Related Runs implementation

Synced with main `f62168b` (#81 SQLite). Content details can read Run references recorded by the current logical key for a specific content item version. The bounded index commits with events. Reads recheck authoritative references, content item, source, and ownership and return no Run body. Pinned v1 round trips, isolation from another administrator, withdrawal, pagination, and reopening are verified in [historical validation][validation-history]. The index retains proof of the first reference and does not establish complete collection or trace readability. The new schema is fresh-only and rejects legacy databases without migrating them. The change merged in #83. Subsequently #99 added PDF page text locators, and #100 added Run creation counts and trends.

## Retrieval module separation (merged in PR #79)

Synced with main `3d474d9` with #77 UI and #78 diagnostics. Ranking and fusion for individual lanes are in `retrieval::rank`. SQLite transaction methods own the final publication and pre-return checks. Search and EvidenceBundle retain their separate retrieval, original snapshot boundaries, and external I/O order, as well as mainline diagnostic collection and Run replay protections. See [historical validation][validation-history] for post-merge and historical results.

## Retrieval configuration and diagnostics

This implementation is based on main `44e06df`. It checks analysis configuration and embedding space and durably binds digests. Search/Context return bounded query diagnostics and Run preparation stores success and failure observations. Success replay checks original authorization and sources before reading the private snapshot, without depending on models or AnySeek. Query diagnostics v2 checks the embedding space digest each time and rejects changes after startup. The latest 128 attempts and explicit omissions do not constitute full client collection or a cross-storage snapshot. [API fields](API.en.md#retrieval-diagnostics) CI retains the Node UI build, real UI gate, and pinned fixture cache. Cache and checkout use the same precise SHA for the diagnostics v2 backend. Final checks and real AnySeek integration results are in VALIDATION. Historical CI results remain associated with their original commits.

## Historical Run UI verification

Local changes based on `01d4f82` distinguish preparation success, server-observed preparation failure, and client reports. Real Chromium verified Run → pinned v1 → source withdrawal, clicking an old reference again, and denial for another key. See [historical validation][validation-history] for the scope of that local check.

## Next steps

In the P2 local experiments, native Hybrid saved one engine scoring call. End-to-end p95 did not improve on the measured workload. ANN lost recall on the 1,000-vector fixture, so full-cluster scanning remains in use. Event-time and explicit one-hop entity retrieval passed HTTP and SDK engine checks. Application integration needs trusted projections and final authority checks. [P2 results](VALIDATION.md#anyseek-202-p2)

Freeze clients, models, and task materials under [#91](https://github.com/TheLudlows/Origence/issues/91). Verify private archives, Skill reuse and exact source citations, then obtain independent sign-off.

## Scope and evidence

Normal startup accepts the current schema and its exact predecessor without the derived tables and indexes. The predecessor continues running ordinary jobs with its original database, with derived Wiki and graph features unavailable. Same-version durability, restart, retry, and [paired backup and restore](OPERATIONS.en.md#private-archive-and-paired-recovery) remain required. Original sessions and unpublished candidates are private to their logical key. A workspace can reuse published memory, knowledge, and Skills while supporting sources remain valid. Skill reviews show selected evidence and package files. Original session citations follow the [archive contract](API.en.md#session-archiving-and-idempotent-feedback). Enterprise identity and per-document ACLs are not implemented. The platform supports archiving and query without restoring a client's work environment. Publishing a Skill conveys no tool execution permission.

## Local Windows development launcher

Based on main `c70a1aa`, added a PowerShell 7.4+ foreground launcher for AnySeek → Origence → optional Node UI using an initialized directory and existing environment credentials. First-time initialization is documented separately. Linux pwsh mock-process regressions and real service startup, shutdown, and reopening were verified. **Native Windows was not tested.** See [Windows development](WINDOWS-DEV.en.md) and VALIDATION for commands, readiness, and stop limits. This local delivery does not change deployment, production recovery, or existing CI scope.

[validation-history]: https://github.com/TheLudlows/Origence/blob/599e46d11a9df8045a151de0c5c85ac35845e99b/docs/VALIDATION.en.md
