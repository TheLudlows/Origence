# Origence · Architecture plan for the unified agent data foundation

**English** · [简体中文](agent-data-foundation.md)

**Give existing agents trustworthy context across sessions, verifiable sources and proven corrections they can reuse on the next task.**

This is the target design. The implementation baseline is [main on 2026-12-11](https://github.com/TheLudlows/Origence/tree/884e0786ee980ccc33dccf5c38368669b2626ecb). Automatic consolidation, routing policy, citation extensions, managed loading and the evaluation plan below await implementation or validation. See the [current architecture](current-implementation.en.md), [API](../API.en.md) and domain contracts for existing behavior. [Status](../STATUS.en.md) · [Validation](../VALIDATION.md) · [Roadmap](../ROADMAP.en.md)

## 1. Who decides what

Origence supplies attributable, withdrawable data to hosts such as Claude Code and Codex on enterprise intranets. Hosts handle reasoning, task orchestration, Skill loading, tool execution, user confirmation and business authorization. Origence may use configured models to process data. Restoring client state, taking over tasks and rebuilding [retired Run/Trace](../contracts/runs.md) or a retrieval engine are outside its scope.

| Domain | Authority | Target and gaps |
| --- | --- | --- |
| Unified context engine | Select authorized evidence for `EvidenceBundle`. Skill discovery and download use dedicated interfaces. | [Query planning and delivery](../contracts/evidence-bundle.md#context-plan) distinguish retrieval, delivery within budget and actual use. |
| Long-term memory | Personal facts, preferences, corrections and conditional Learning are private to a key. Internal publication makes them readable to that owner. | Extend [private consolidation](../contracts/memory-consolidation.en.md#private-consolidation) from item confirmation to automatic retention of trusted facts by default. |
| Knowledge management and evolution | Connect originals, formal versions, applicability and derived proofs. | After a [same-document update](derived-knowledge.md), a new task cites the new clause. Withdrawal immediately blocks invalid evidence. |
| Experience and Skill reuse | Drafts are private. Review exposes only selected material. Distribution includes approved artifacts only. | [Select corrections manually](../contracts/skills.md#skill-evolution). Verify actual loads and task gains before considering automated drafting. |

Sessions preserve original Q&A and feedback. The authenticated tenant, workspace and stable logical key bind the archive. Threads only group turns. Rotation preserves ownership. New keys start separately. One logical key can use the same archive across clients. A workspace can issue multiple member keys. Private records stay separate. A deployment administrator can inspect the selected workspace through the designated management interfaces. Revoking a credential blocks access. Source withdrawal and data deletion follow independent lifecycles. Models, document text and caller-supplied IDs cannot grant permission.

## 2. Data flow

```mermaid
flowchart LR
    H[Existing agent] --> C[Authorized context]
    O[Source document] --> K[Published knowledge]
    K --> C
    M[Private memory and Learning] --> C
    C --> E[Evidence and citations]
    E --> H
    H --> Q[Private turns and corrections]
    Q --> M
    M --> D[Selected evidence and review]
    K --> D
    D --> K
    D --> S[Approved Skill]
    S --> H
    Q --> C
```

Arrows represent data or call dependencies. Server authorization applies to every path. SQLite governs ownership, visible versions, sources, support chains, review, publication ledgers and durable jobs. AnySeek stores published text, private Q&A and search projections and supplies full-text, vector and existing graph candidates. Blob storage preserves uploaded originals. SQLite alone cannot restore all text. Keep the pinned dependency until a replacement meets the [adapter and recovery requirements](../contracts/storage.en.md#adapter-gate).

### From a private record to formal knowledge

The owner selects private memory and confirms disclosure. [Promotion](../API.en.md#memory-promotion), review and explicit publication produce a separate knowledge version. Exclude full conversations, private pointers and unselected material. Cross-workspace copies use [global knowledge](../API.en.md#global-knowledge) approval and takedown. Missing evidence in a library never expands search authority. Label the respective sources for formal rules, personal choices and historical statements. They cannot rewrite one another.

### One acceptance case

In a synthetic archive a member said “I claimed 100 last time.” Current domestic policy v2 caps the amount at 80. For “How much can I claim now?”, establish date and scope and cite the v2 clause. For “What did we say last time?”, check the member's original turn and its v1 reference. Historical reads require an exact locator and currently valid support. After v2 withdrawal with no replacement, the old conversation cannot establish current policy. Memory may retain “I usually book without breakfast.” A Skill can teach “Check applicable policy, then dates and receipts.” Neither sets the limit. After verifying a correction for an outdated rule, check whether the agent applies the current clause to an unseen receipt.

## 3. Delivery order and stop conditions

| Stage | Dependency and deliverable | Evidence to proceed |
| --- | --- | --- |
| P0.1 · Fix boundaries | Freeze backend, authorization matrix, same-ID knowledge updates and withdrawals, and a [small independent holdout](../Origence_效果评估与对比标准.en.md#versioned-evaluation) on fresh databases. Test existing explicit paths first. | Both modes yield the same visible versions after interruption and recovery. Block on cross-key or cross-library leaks, withdrawn results, duplicate publication or unknown outcomes reported as success. |
| P0.2 · Evidence and memory | Requires P0.1. Reuse originals, route budgets and chunk writeback. Add private fact references. Compare automatic consolidation with explicit Retain in isolated copies. | Check per-case abstention, complete conflicts, corrections and pinned historical reads. Enable default private writes only after frozen false-write and omission thresholds pass. Keep the explicit path when disabled. |
| P0.3 · Real reuse | Requires P0.2. Start with manually selected evidence and approved versions. Claude Code starts database troubleshooting and Codex repeats it. Reverse roles for expense review. | One build, unseen tasks, native loading evidence, actions, withdrawal and paired recovery. Independent sign-off from the DBA and policy owner. Missing evidence keeps acceptance open. |
| P1 · Incremental extensions | Test targeted changes only for recurring P0 gaps in evidence, expiry handling, drafting effort or reloads after withdrawal. Backend changes have their own gate. | Run ablations before joint trials. Expand use only after safety gates and frozen benefit, latency and cost criteria pass. Disable regressing policies and retain versions, failures and originals. |

At every stage exercise revocation, source invalidation and late retries through actual entry points. The scenarios come from [closed issue #91](https://github.com/TheLudlows/Origence/issues/91). [Formal freeze and independent sign-off](../../evals/pilot/README.en.md) remain `NOT_RUN`. Run-dependent scripts provide historical evidence only.

**Decisions before freeze.** Business owners must select eligible automatic properties and sensitive exclusions, independent custodians and signers for both scenarios, tolerable false writes and thresholds for task gains, latency and cost. Unapproved properties continue to require confirmation. Report observations only until thresholds are frozen.

## 4. Design sources and tradeoffs

Rolling documentation checked on 2026-12-29. Papers and dated specifications include versions below. These mechanisms inform design. Project performance requires separate evidence.

| Primary source | Application and limit |
| --- | --- |
| [Mem0 v1, 2025-04-28](https://arxiv.org/html/2504.19413v1) · [Zep / Graphiti v1, 2025-01-20](https://arxiv.org/html/2501.13956v1) | Separate extraction from updates and business validity from recording time. Similarity grants no overwrite authority. Keep exact identities and originals without adding a temporal graph store. |
| [Elastic RRF](https://www.elastic.co/docs/reference/elasticsearch/rest-apis/reciprocal-rank-fusion) · [Azure hybrid ranking](https://learn.microsoft.com/en-us/azure/search/hybrid-search-ranking) | Fuse heterogeneous signals by rank and record reranking separately. Keep AnySeek. Rank cannot determine permission or source authority. |
| [etcd v3.6 Txn](https://etcd.io/docs/v3.6/learning/api/) | Borrow conditional comparisons and atomic multi-item changes. A revision in one store cannot prove cross-store publication. No extra coordinator is needed. |
| [Anthropic, 2025-10-16](https://www.anthropic.com/research/equipping-agents-for-the-real-world-with-agent-skills) · [Agent Skills specification](https://agentskills.io/specification) · [MCP Tools, 2025-11-25](https://modelcontextprotocol.io/specification/2025-11-25/server/tools) | Separate discovery, instruction loading and on-demand references. Preserve the user's ability to deny tool calls. Limit distribution risk by excluding scripts and tool preauthorization. |
| [LongMemEval v2, 2025-03-04](https://arxiv.org/abs/2410.10813v2) · LangSmith [dataset versions](https://docs.langchain.com/langsmith/manage-datasets) and [case comparisons](https://docs.langchain.com/langsmith/compare-experiment-results) | Use temporal updates, abstention, frozen versions and per-case regression analysis. Test enterprise permissions and outcomes separately with repository evaluators. Keep private samples local. |
