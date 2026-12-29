# Origence · Product goals and roadmap

**English** · [简体中文](ROADMAP.md)

**Help an existing agent apply prior experience to the next task and show its sources.** Initial users run Claude Code and Codex on enterprise intranets. Sessions preserve original statements, memory retains personal facts and corrections, knowledge supplies formal evidence and Skills carry verified methods. All four serve one workflow.

## Milestones

| Priority and benefit | Gap and smallest deliverable | Evidence to continue |
| --- | --- | --- |
| P0 · Find the right evidence next time | Hits may never reach an answer. Use existing recall to select formal clauses, personal facts or historical wording by question. Keep precise citations and flag gaps. | Check complete evidence within budget, actual cited objects and versions, and abstention per case. Unauthorized or withdrawn results block rollout. |
| P0 · Apply revised knowledge | Ingestion, review and derivation exist. Cross-version tasks remain unverified. Use [incremental sync and publication](design/derived-knowledge.md) to correct claims against originals. | After a same-ID update, an independent task cites the current clause. Old versions cannot stand in for it. Withdrawal invalidates dependent evidence. |
| P0 · Avoid repeating corrections | Archiving only produces candidates. Automatically consolidate trusted, permitted facts privately by default. Keep Q&A, explicit corrections and confirmation for remaining candidates. | Verify corrections and historical reads on new tasks under the same key. Compare omissions, false writes, repeated corrections and manual effort. |
| P0 · Solve a new problem | Explicitly verify Learning from a real correction. Manually select evidence and approve a pinned Skill. Downloads cannot prove use. | Switch clients on small independent holdouts for database troubleshooting and expense review. Verify actual loads, rescues and regressions. Obtain independent DBA and policy owner sign-off. |
| P1 · Fix demonstrated failures only | Try multi-library retrieval, reranking or derived evidence improvements only for candidate or ordering failures. Try automatic proposals only after Skills help and drafting is costly. | Change one factor at a time. Disable changes with inadequate benefit or new risk. Keep approval, publication and tool authority independent. |

Freeze samples and permissions before testing retrieval, consolidation and experience reuse. Keep [evals](../evals/README.en.md) and existing storage. AnySeek stays pinned pending proof of equivalence. These are targets. [Issue #91](https://github.com/TheLudlows/Origence/issues/91) is closed. The formal pilot and independent sign-off remain `NOT_RUN`.

## Scope and open decisions

General document management, comprehensive connectors, multi-hop graphs, general tracing, agent hosting or orchestration, training or evaluation platforms, and broad enterprise administration are outside scope. Existing governance and recovery contracts remain in force.

[Design and decisions](design/agent-data-foundation.en.md) · [Evaluation](Origence_效果评估与对比标准.en.md#versioned-evaluation) · [Status](STATUS.en.md) · [Validation](VALIDATION.md)
