# Origence · Current status

**English** · [简体中文](STATUS.md)

Updated 2026-12-10 against main `b209f57`. See the [roadmap](ROADMAP.en.md) for product goals and [VALIDATION](VALIDATION.md) for recent test results and their scope.

| Area | Current capabilities | Pending acceptance |
| --- | --- | --- |
| Memory | Explicit saves and versioned corrections, controlled extraction, identity filtering, provenance and withdrawal. Unified `recall` answers queries with current private memories, published facts and archived turns for the same key. Exact-version readback is also available. [Memory contract](contracts/memory.en.md) · [API](API.en.md) | Real tasks and consolidation quality with a real model |
| Knowledge | Named workspace libraries, asynchronous ingestion, pinned versions and provenance, review and explicit publication. Current knowledge can be retrieved by multidimensional applicability labels. Wiki and graph default on, are configurable by library and type, and queue builds on publication. [API](API.en.md#workspace-knowledge-bases) · [Derived lifecycle](design/derived-knowledge.md) | Real tasks, Wiki and graph quality, and rollout |
| Skills | Drafts can use a pinned knowledge or Learning version. Review binds selected evidence and the exact package. Online downloads recheck sources. [Candidate CLI](SKILL-CANDIDATE-CLI.md) · [Skill contract](contracts/skills.md) | Cross-client reuse on unseen tasks, independent verification, and managed online reloading |
| Sessions and feedback | Claude Code and Codex plugins support configurable private archiving. Native clients verified reads under the same logical key in a public synthetic environment. The turn-end hook persists a local queue, then a background process delivers and retries. Explicit feedback, Retain and Improve are available. [Client setup](CLIENTS.en.md#automatic-session-archiving) · [#87](https://github.com/TheLudlows/Origence/issues/87) | Formal pilot across two scenarios and independent business sign-off |
| Retrieval | AnySeek produces lexical, vector, and one-hop graph candidates. Origence checks permissions, versions, and sources. Context returns evidence with pinned citations within the request budget. [EvidenceBundle contract](contracts/evidence-bundle.md) | Retrieval quality with real models, capacity, and latency for the current backend |
| Console | Workspace members can configure context recall scopes and per-source budgets, inspect conflicts and their evidence, look up Wiki topics in named libraries, and record feedback on private archived turns or their references. Deployment administrators can search published knowledge and inspect archives and feedback within a selected workspace, and manage content, reviews, Skills, and keys. [Console guide](../ui/README.en.md) | End-to-end checks on the frozen tasks in [#91](https://github.com/TheLudlows/Origence/issues/91) |

## Integration and operation

- Claude Code, Codex, and CodeAgent connect through Streamable HTTP MCP. The installer registers the user-level connection for CodeAgent. The Claude Code and Codex plugins provide private archiving hooks. [Installer](INSTALLER.en.md) · [Client setup](CLIENTS.en.md)
- Embedded AnySeek is the local default. Standalone mode connects to a separately deployed AnySeek service. Start from the repository root and reuse the same `OC_DATA_DIR` on restart. Startup rejects incompatible databases. In the verified scope, the exact prior schema without the complete derivation structures can still run ordinary jobs. Derivation requires the complete schema. [Operations](OPERATIONS.en.md) · [Windows development](WINDOWS-DEV.en.md)
- SQLite holds authoritative metadata and durable jobs. AnySeek holds searchable text and conversations. Blob storage preserves originals. Same-version recovery requires paired data. See [recovery validation](VALIDATION.md#paired-backup-recovery) and the [operator procedure](OPERATIONS.en.md#private-archive-and-paired-recovery).
- Private sessions, memories and candidates are scoped by logical key, and rotation preserves ownership. Deployment administrators can inspect a selected workspace. Published content remains subject to authorization and valid sources. Origence supports archiving and query. Publishing a Skill conveys no tool execution permission. Enterprise identity and per-document ACLs remain open. [Roles](API.en.md#roles)
- Dedicated Run interfaces are retired. Questions and answers stay in private sessions, and context uses HTTP or MCP. The AML HTTP entry points are retired. Message batches remain available in the [common Rust library](API.en.md#message-batch-rust-library-apis). [Run retirement scope](contracts/runs.md)

See the [#91 pilot materials](../evals/pilot/README.en.md) for formal acceptance and independent sign-off.
