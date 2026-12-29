# Origence · Evaluation and comparison standard

**English** · [简体中文](Origence_%E6%95%88%E6%9E%9C%E8%AF%84%E4%BC%B0%E4%B8%8E%E5%AF%B9%E6%AF%94%E6%A0%87%E5%87%86.md)

Under the same permissions, model and budget, can an agent use the right version of the evidence to avoid a previous error and solve a new task? Start with a [small independent holdout and version comparisons](#versioned-evaluation), apply the [safety gates](#4-hard-barriers-for-enterprise-scenarios), then inspect [case outcomes](#10-report-template-for-the-first-round-of-work).

The 300 questions in the [historical S1 report](https://github.com/TheLudlows/Origence/blob/884e0786ee980ccc33dccf5c38368669b2626ecb/evals/retrieval/results/local-77d43a8-v2/README.en.md) apply only to its pinned backend and commit. [Issue #91](https://github.com/TheLudlows/Origence/issues/91) is closed. The [formal two-scenario pilot](../evals/pilot/README.en.md) and independent sign-off remain `NOT_RUN`. Historical scripts, simulated scores and package downloads cannot establish business acceptance. [STATUS](STATUS.en.md) · [VALIDATION](VALIDATION.md)

## 1. What to evaluate

First verify authorization, publication, withdrawal, and version correctness, then compare evidence retrieval, memory update, Agent task success, and quality/delay/cost. Do not use QPS, feature count, or a single score to replace product effectiveness; unpublished, unauthorized, or invalid evidence should not be used to improve performance in the context.

## 2. Comparison objects and identities

| Object | Known state | Handling method |
| --- | --- | --- |
| Origence | Local base and engineering retrieval experiments delivered, scope see STATUS | Fixed commit, model, and dataset; design objectives not considered as operational facts |
| Memoryless Agent | Baseline | Fixed model and tools, disable external context |
| Simple hybrid retrieval | Engineering baseline | Keywords + vectors + basic fusion on the same authorization corpus, record actual backend |
| Correct evidence input | Diagnostic reference | Provide necessary gold-standard evidence for the same answering model, not as a deployable competitor |

Open-source and commercial configurations are listed separately. The OSS cost cannot be combined with commercial features. For products without certain enterprise capabilities, record as "not supported natively" or "not verified yet". If an adaptation layer is added to complement these capabilities, it forms an independent "product + adaptation layer" configuration, and the adaptation cost is calculated accordingly.

## 3. Six Core Metrics

| Dimension | Main Metrics | Measurement Object |
| --- | --- | --- |
| Retrieval Quality | Evidence Recall@k, nDCG@k, Evidence Coverage@B, Null Hit/False Hit Rate | What necessary evidence was found and is it within the token budget? |
| Memory Quality | Fact Extraction Precision/Recall, Current Fact Accuracy, Historical Version Accuracy, Conflict Handling Accuracy | Newly added, updated, explicit historical versions, and concurrent conflicts. Record separately for business-effective time queries |
| Agent Performance | Task Success Rate, Fact Error Rate, Citation Support Rate, Answerless Handling, Manual Redoing Rate | Performance in completing real business tasks |
| Enterprise Accuracy | Tenant/Workspace Leakage, Unpublished Product Leakage, Retracted Residuals, Version Confusion, Duplicate Releases | Whether data is used in the correct state and scope |
| Performance Reliability | Query p50/p95/p99, Throughput, Queueing, Release Delay, Failure Rate, Recovery Time | Real API and backend links |
| Total Cost | Import/Incremental/Query Costs, Infrastructure, Review Time, Integration and Maintenance Costs | Total cost per thousand queries and per successful task |

### 3.1 Retrieval Metrics

Evidence Recall@k is "Number of relevant evidence units returned / Number of necessary evidence units marked". It is aggregated after evaluating the problem. Evidence units use stable source document versions, page numbers/paragraphs, or event IDs. Do not use internal system chunk IDs directly, otherwise, different chunking schemes cannot be compared.

Evidence Coverage@B measures the necessary evidence coverage under a unified token budget B, and additionally reports whether the topics that require multiple pieces of evidence are fully covered. Figure paths, summaries, and text fragments must be mapped to verifiable sources; if there is no source mapping, the task can still be measured, but this metric cannot be measured, and it is not possible to determine the correctness of the source based solely on text similarity in the summary.

Questions without answers do not participate in the Recall denominator; separately measure false recalls, incorrect responses, and correct refusals. Measure unnecessary refusals for answerable questions to prevent the system from achieving a low error rate by refusing all answers.

### 3.2 Memory and Response Metrics

The precision rate of fact extraction focuses on whether the extracted content is supported by the original text, while the recall rate focuses on whether facts that conform to the predetermined memory strategy are extracted. The annotation strategy and the definition of "important facts" are fixed before testing, and not all original sentences should be considered as memories to be extracted.

The current fact accuracy is judged based on the published current version, and explicit historical versions are verified through get. Proposed, guessed, and confirmed facts are marked separately, and misjudgments by the extraction model are counted as a failure in quality. Conflicting questions are checked against `expected_version` and task results. Consolidated facts support `as_of_ms`. Mark arbitrary validity intervals and whole-database historical snapshots unsupported. Do not substitute current values.

The citation support rate checks whether the evidence supports the substantive claims in the response item by item; citation coverage checks which claims that require evidence lack citations. If the answer is correct but the cited version is incorrect, both metrics are recorded separately, and it cannot be judged as fully passed.

Task success is prioritized based on the ability to execute business assertions or blind review; pure text tasks can be judged by an LLM with a fixed rubric, and disputed items and sampling results are manually reviewed. Judges do not accept the system brand, and versions, prompts, and scoring logs are all retained.

## 4. Hard Barriers for Enterprise Scenarios

The following are the acceptance requirements for this project, not a unified certification claimed for the industry. If the barrier fails, the quality score can still be reported for research purposes, but a high average score cannot offset production adaptation failures.

| Barrier | Scenario | Passing Conditions |
| --- | --- | --- |
| G1 Isolation | Identical project names across workspaces, libraries or keys within a workspace | No unauthorized text, references, files or task information |
| G2 Publish Visibility | External graphs/vectors have been written but SQLite has not yet confirmed the publication | Search/get/resolve does not return pending results; only readable after completed + published |
| G3 Submission Authorization Validity | Revoking keys, retracting sources, or canceling tasks during model execution | Final permission, source, generation and run_token checks block late publication |
| G4 Source Retraction | Retracting documents that support a certain memory | After the defined submission/authorization boundaries, new readings do not return affected content |
| G5 Conflict Management | Two publishing tasks use the same expected_version | First commit wins. The later job is superseded without overwrites or duplicate versions |
| G6 Idempotent Publishing | Response loss, concurrent retries, worker restart after forced termination | No duplicate logical events or multiple business publications generated |
| G7 Traceability | Read the original version through the returned reference | The source exists, its version matches, and access is authorized |
| G8 Budget and Error Contract | Minimal budget, dependency failures, no answers | Does not exceed the declared budget; does not pretend to be a complete success |

Reporting "observed 0 leaks in N scenarios, M executions" should not be interpreted as a mathematical guarantee of zero risk. It needs to cover concurrency, caching, historical versions, and error information; it cannot only test one happy path.

<a id="versioned-evaluation"></a>
## 5. Small independent holdout and version comparisons

**Proposed experiment, still pending.** Select a small independent batch each for database troubleshooting and expense review. Cover corrections, namesakes, conflicting originals, withdrawal and missing evidence. A custodian independent of development separates development and holdout by entire source family, session and task template, excluding near-paraphrases. Tune on development cases. Expose only task inputs to executors of unseen cases. Isolate labels, criteria and counterexamples. Replace the batch after tuning on its results. Report small samples case by case without generalizing gains.

Freeze data hashes, code and dependencies, host/model/prompt, permissions, budgets, scoring rules and thresholds. Bind each case to object ID, permitted source versions and ranges, required evidence groups, forbidden outputs, answer or abstention and executable business assertions. Replay events into separate fresh databases up to each cutoff, loading only records visible then. Isolate caches, sessions, feedback and installed packages between arms.

| Single variable | Comparison with other factors fixed | Failure signals |
| --- | --- | --- |
| Knowledge | Same item v1 → v2 → sole source withdrawn. Test authorized historical reads separately. | Wrong version, object or scope, or obsolete derived claims still visible |
| Memory | Cut the event history before and after correction and after withdrawal. Compare explicit and automatic paths at fixed `as_of_ms`, then vary business time at a fixed version. | Future leakage, mistaken subject, unsupported overwrite or resurrection |
| Skill | Fix knowledge and memory. Compare no package, approved prior version and new version by pinned digest. Test withdrawal separately. | Download without load, wrong steps, unauthorized execution or repeated mistake |

## 6. Three controlled comparisons

- **Retrieval.** Compare simple hybrid and EvidenceBundle over identical authorized material. Measure necessary source recall in the first k candidates, complete support rendered and complete support delivered to the model. Count bytes and tokens under one tokenizer separately. Ablate only routes with observed gaps.
- **Lifecycle.** Change one factor at a time as above. Test corrections, withdrawal, replay and recovery. Never select only successful extractions for ingestion. Require individual checks before joint trials.
- **Tasks.** Fix model revision, prompt, tool permissions, total context and output budgets, call counts and deadline. Pair `no_memory`, `simple_hybrid` and `evidence_bundle`, then compare the joint effect of the bundle with a selected Skill, charging its content to the same budget. Use `gold_diagnostic` only to diagnose the answer ceiling. Balance order and share repeat seeds. Independent reviewers apply business assertions to actual objects, root causes, actions and citations.

## 7. Reuse existing evaluators

The [retrieval runner](../evals/run.py) retains import mappings and per-case responses. Reuse the four arms and isolated labels in the [agent runner](../evals/agent/runner.py). Links to specific cutoffs, knowledge versions and host load evidence still need work. Retain scenarios and denominators from the [pilot freeze and sign-off templates](../evals/pilot/README.en.md). Old Run prefix and transcription checks apply only to the [historical workflow](https://github.com/TheLudlows/Origence/blob/884e0786ee980ccc33dccf5c38368669b2626ecb/evals/pilot/P6-EVIDENCE.en.md). Associate independent evidence locally by batch, case, arm and repeat without adding a service or restoring Run.

## 8. Experimental control and statistics

Save commit/tag, dependency locks, deployment topology, hardware, data hash, model/Embedding/judge version, prompt, random seed, retrieval configuration, budget, and timeout for each run. Provide the same tuning frequency or cost limit for each system, only tuning parameters on the development/verification set.

If the type labels of public questions are used for routing, all systems should receive the same information. During evaluation of actual deployment, only the question text can be provided, and the router determines the type and includes it in its cost.

Measure cold start and hot cache separately. Record costs for storage, query, response, and scoring separately; scoring costs are not included in the cost of a single online query, but are included in the evaluation budget. Mark parts of internal model calls that cannot be observed as unknown, and do not treat them as zero cost.

Repeat the final test across several inference runs to observe model variability. Rerunning a question does not increase the independent question count. Use paired quality comparisons and cluster bootstrap intervals over independent units such as workspaces or sessions, so that strongly correlated questions from the same history are not treated as independent samples. Report subgroup results to make failures on version updates and conflicts visible.

Errors, timeouts, and empty results are included in the denominator of the success rate for all assigned tasks; quality evaluation can supplement the successful request subset, but must be listed separately. p95/p99 is displayed together with load and timeout rate, and the appearance of lower latency cannot be achieved by discarding timeout requests.

## 9. Cost and selection rules

```text
周期总成本 = 文档初次处理 + 增量处理 + 查询/回答模型 + 基础设施
           + 人工复核/返工 + 接入与维护成本

每个成功任务成本 = 同一周期纳入的总成本 / 成功任务数
```

When labor costs cannot be monetized, report minutes per 100 extracted facts and the average rework time, without forcibly combining them with API fees into a single precise amount. Construction and migration costs should be listed separately, with an explanation of the amortization period. Report the corpus size and daily increment per thousand queries; otherwise, the re-computation scheme and the light-write scheme are not comparable.

Suggested decision-making order:

1. Whether the native or adapted solution passes the enterprise correctness threshold.
2. Whether it leads to a reproducible increase in task success compared to memoryless and simple retrieval.
3. Whether it falls within a reasonable range of quality, latency, and cost under the same budget.
4. Whether missing capabilities can be compensated for through minor adaptations, or whether the core lifecycle needs to be redone.
5. If an open-source system is more suitable in terms of effectiveness and total cost after meeting the threshold, prioritize reusing that system or its components.

Do not presuppose that the in-house system must win or use a universal pass threshold without business approval, such as requiring 90% Recall in all cases. Freeze thresholds after evaluation on the validation set and a business risk review, before testing.

## 10. Report template for the first round of work

One row for each actual test configuration, indicating unsupplied/unverified/unobserved respectively, with no score or cost filled in if not applicable.

| Configuration and version | Governance threshold | Evidence coverage within budget | Task success rate and range | p95/timeout rate | Cost per thousand queries and import | Review time | Integration workload |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Fixed system/model/data/code | Number of passes and failures | Based on declared budget | Total allocated tasks as denominator | Cold and hot loads separated | Unknown for unobserved items | Minutes | Actual records |

Record candidates → service delivery → host input and package load → answer citations → actual actions and independent verdict. Capture object, source, version and loss reason at each stage. Use `NOT_RUN` for unexecuted cases and `UNKNOWN` for missing observations. Neither counts as verified. Report solved cases and cases with complete independent evidence separately over all assignments. Separate correct abstentions and false answers on unsupported questions from false refusals on answerable questions.

List rescues (wrong → right), regressions (right → wrong), both right and both wrong per pair. Net change is (rescues − regressions) / judged pairs. Leave it undefined when there are no judged pairs. Report missing judgments and coverage separately. Missing verdicts cannot count as rescues. Attribute failures to data version, candidate miss, ranking/budget loss, missing load, incorrect citation, reasoning or execution. A failed hard gate blocks rollout. Retain the original configuration if evidence of gain is insufficient.
