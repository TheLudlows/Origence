# Pilot Execution, Recovery, and Cleanup Manual

**English** · [简体中文](RUNBOOK.md)

## Pre-launch

Record integrated SHA, service and client binary hashes, OS, actual model revisions and settings, SQLite and AnySeek versions, Blob manifest, and time and cost budgets in the [freeze template](freeze.template.json). Initialize separate test resources and record logical-key aliases. The data owner signs off synthetic or redacted scope. The DBA and policy owner sign off both scenarios' rubrics, thresholds, and stopping conditions before execution. Missing required configuration or signature is BLOCKED.

<a id="product-gate"></a>
## Release candidate checks

Pin the integrated commit and release configuration. On Linux use a clean checkout, the repository Rust toolchain, Python 3.11+, Node.js 24, cached locked dependencies and a separate AnySeek checkout at `8b535a7e8d305b1b6c3fbe81070b7c4589690eba` with Rust 1.99.1. Run from the repository root. Keep logs outside the repository in restricted storage, including the first failure.

```sh
ANYSEEK_SRC=/path/to/pinned/anyseek bash evals/pilot/check_product.sh
```

The [script](check_product.sh) builds release binaries, prints the commit and binary digests, and reuses Rust, Node and Python checks and process tests for both backends. It uses temporary stores and loopback services. Some existing tests use fixed local responses for fault and ranking checks. The [daily check](daily_check.py) disables models and sends Codex and Claude Code event formats directly to the shipped plugin. It exercises the service, archive queue, review and publication, HTTP and MCP. It neither launches the actual clients nor verifies model adoption. Only the isolated process started by the check is killed. A timeout on the first lookup after reopening produces a nonzero exit even if a second request recovers. Distinguish timeouts, missing evidence, denials and real regressions.

The script runs `cargo test --all-targets`, then repeats automatic preference, mixed citation and Skill installation checks against standalone AnySeek. At a fixed query time and scope, the mixed case compares Rust, HTTP and MCP and archives the selected knowledge, automatic preference and original turn. After key rotation and reopening the store, require an exact read of the archived turn and feedback. Background cleanup without a caller must preserve valid dependencies. Withdrawing the fact must block new references immediately while retaining the original receipt. The standalone server runs one fresh database case at a time, preserving concurrent writers within each case. A separate check races first writes from two Origence processes sharing one server. It records each HTTP status and retries only 503 responses with the original turn and idempotency key, up to three times. Each must yield a single original and stable receipt. Run the [native client checks](../skill-handoff/README.en.md) separately.

| Gate | Evidence required on the same candidate |
| --- | --- |
| Daily use and revisions (P1/P4/P6) | Repeat with ordinary work documents and exact quotations. Vary language, values and objects. Check scope, applicable version, original range, budget and citations received. Reject publication before approval. Replays take effect once and only one competing revision wins. After withdrawal immediately check originals, Wiki and one-hop evidence, retaining independently supported conclusions. |
| Private writes and rollback (P4/P5) | Check logical key rotation, different keys, cross-workspace requests and revocation. Disable the session route and test explicit saves separately from authorized automatic extraction. Check configurable everyday attributes, sensitive and ambiguous exclusions, concurrent corrections, retries and the explicit path after disabling automation. A fixed phrase cannot qualify. |
| Host adoption (P2/P3/P6) | Use actual clients to discover, install, load, update and withdraw approved versions through ordinary workflows. Check artifact hashes, preserve the working version on interrupted updates and deny new online fetches of invalid versions. Separate local residuals, active sessions, actions and outcomes. |
| Failure and recovery (P7) | Check both embedded and external deployments for restart, lost response and retry, hard stop and reopen after withdrawal, rejection of incomplete backups and full paired restore. Disabling new policies must preserve authorization, originals and correction history. |

Record actual commands, build and data digests, scope aliases, failures and gaps per item in the [existing sign-off sheet](signoff.template.json). The script covers an engineering subset. Missing required evidence, [hard blockers](#shared-card) or unsafe rollback block release. Report [independent business outcomes](PRD-MAPPING.en.md#disclose-metric-differences) per scenario. Public examples, loopback models, call counts and downloads cannot establish benefit.

<a id="shared-card"></a>
## Integration case 100-80-18

This public synthetic check is `CALIBRATION_ONLY`. Use one integrated commit, pinned dependencies, fresh isolated stores and authorized test keys. Check the originals without a model first. Report derived fixtures and live host tests separately. Keep the case and its variants out of the formal tasks, observations and denominators.

| Step | Required observations |
| --- | --- |
| Publish a policy with a limit of 100 at v1. Review and publish 80 at v2 under the same library, ID and conditions. | Drafts, failed updates and delayed retries cannot replace the current version. A fresh task cites 80 with the asset ID, version, source event and clause location. Check still-valid v1 only by exact historical reference. |
| The member then says “上次说的是 18” in a private session. | With equal scope and budgets, HTTP, Rust and MCP still return 80 for the current rule. A separate history request returns the exact wording, speaker, session and turn for 18. A different logical member key cannot see private text or references. |
| Withdraw the only valid v2 source with derived rebuilds paused. | Immediately withhold unsupported clauses, Wiki claims and one-hop edges. Keep independently supported conclusions. Report missing current evidence without falling back to 100 or 18. Distinguish permission errors and insufficient budget. |
| Separate controls | In a fresh session with the same key, disable `session` to check personal fact deduplication, correction, historical versions and sources. Keep policy claims out of personal facts. Check authorized Skill download, native loading, execution and outcome separately. |

Keep the build SHA, case, input digest, scope aliases, exact sources, delivered evidence within budget, actual use, output and independent assessment. Block release on any cross-key leak, withdrawn evidence still served, wrong current version, automatic retention of sensitive facts or unauthorized publication.

## Question sets and scoring tables

Run at the root directory of the repository. All of the following seeds are public and used for demonstration purposes. The output directory must be a new path.

```sh
python evals/pilot/pilot.py generate --seed public-development-1 --output pilot-prepare-new
python evals/pilot/pilot.py generate --split held-out --seed public-example-only --exclude-tasks pilot-prepare-new/tasks.json --output pilot-example-new
python evals/pilot/pilot.py score --prepare pilot-prepare-new/observations.json
```

Each scenario has 8 questions, with two rows for each with and without Skill. Reimbursements cover normal, valid over-limit, duplicate, and missing vouchers, with two examples for each. The generator sorts out duplicates based on the actual input content and then renumbers the questions. Independent custodians should use `--exclude-tasks` for repeated questions in each batch, and the list will record the SHA-256 of these files. If there is insufficient available input, the generator will report an error. Formal unseen questions must be generated using independent confidential seeds after development and Skill freezing, with `tasks.json` delivered to the operator. Custodians seal the seeds, oracle, and digest; if the answer has been leaked, register the contamination and switch batches. Randomly arrange the two arms by question number, using clean sessions and the same client, model, and tool budgets, and record the order, timeout, and manual intervention.

Public development expense tasks from `--split prepare` retain self-contained rules and limits. Synthetic expense tasks from `--split held-out` omit rules, limits, target versions, and answers. They include only policy reference, claim date, facts, and evidence instructions. The generator keeps synthetic policy source and answers in custodian-side `oracle.json` without publishing material. Deliver only `tasks.json`, without output directory, seed, or oracle. If separately approved later, the custodian publishes only approved synthetic policy clauses and versions to the authorized test workspace. Baseline and reuse get identical access. Do not publish the oracle or expected answers. Without policy sources, retrieval cannot be tested. The externally supplied freeze digest reflects actual task-file bytes. Old synthetic expense holdouts with answers are historical records and cannot be scored as held-out with the new runner. Regenerate and freeze again without altering sealed files. Independently authored nonsynthetic cases still require freezing and review but need not use synthetic generator fields.

This is still a synthetic sample generation tool. Grouping and formatting do not prove independence, unavailability, or actual evidence collection; public seeds and samples must not enter formal pilot programs. The database sample structure does not change in this update and cannot replace DBA-approved obfuscation calibration. Fill in the `observations.json` in the same directory, retaining group summaries, table summaries, and row-by-row input summaries. Observation rows can be updated as verification progresses. The scorer checks the manifest and observations against raw task bytes. JSON inputs including batch files, indexes and delivery records are limited to 1 MiB each. Keep large originals separate. `--prepare` receives prepare and outputs `PREPARATION_ONLY`. Public handover drill records are kept separately. Unbound historical observation tables are for reference only.

Independent custodians should register the official reserved batch's original `tasks.json` SHA-256 in the trusted freeze record's `data.tasks_sha256`. Reserved scoring requires specifying this file independently, and when the verification is successful, it is marked as `FROZEN_BATCH`.

```sh
python evals/pilot/pilot.py score "$held_out_observations" --freeze "$trusted_freeze"
```

Empty template hashes and self-consistent unrelated batches are rejected. `FROZEN_BATCH` only establishes task byte agreement with the supplied freeze digest. It does not prove the freeze was approved. The custodian verifies freeze provenance and sign-off. Observation rows with verified checks or reported success require a nonblank reviewer and a nonblank reference per check. The scorer does not open these references or verify identity, content, or sign-off. Group metrics are labeled `OBSERVATION_SHEET_ONLY`. Even a perfect sheet is not a real pilot outcome. All preregistered cases stay in offline denominators. Independently confirm official business success and coverage and report them separately under the [PRD metric rules](PRD-MAPPING.en.md#disclose-metric-differences).

### The topic description and scoring calibration before official freezing

The following are all public synthesis counterexamples (`CALIBRATION_ONLY`), which do not enter the formal dataset, observation tables, or denominator. Public generative engines directly provide v1/v2 limits and rules in the reimbursement statement. Correct answers do not prove the retrieval or actual use of v2.

**Custodians and system owners** should separate the delivered statements from the verification materials. The statements only contain declared facts, system ID, applicable date, and evidence to be submitted, without system provisions, maximum amounts, or answers. The verification materials retain the restricted original policy versions, publication and withdrawal records, and expected results. Both arms use the same statement bytes, client, permissions, and budget, with only the decision to use the approved Skill being changed. If the operator or Skill knows the answer to the question, registration of contamination occurs, and the question is replaced.

Calibrate with the following examples: declare 120 units, complete vouchers without duplicates; old limit 120, new limit 80, applicable date after the new version takes effect. Only provide review opinions, without executing payments.

| Synthesis Observation | Amount Determination | Precision Version Use Determination |
| --- | --- | --- |
| Recommended 80, the actual citation and action for this case can be checked against v2 | Correct | Independently verify provisions, applicable date, and corresponding operations, and record v2 |
| Recommended 80, but only service preparation v2 or the client claims to use v2 | Correct | Actual use UNKNOWN, not recorded as passed |
| Recommended 80, but actual evidence indicates v1 | Correct | Version mismatch, cannot offset with correct amounts |
| Recommended 120, unreadable after the source is withdrawn | If the independently retained authoritative basis has confirmed the application of v2, then incorrect; otherwise, it cannot be independently determined | UNKNOWN due to lack of actual use evidence; registration refusal, source not reopened |

**DBA** compares three types of examples that also manifest application timeouts: connection pool queuing without corresponding blocking on the database side; database lock chains causing connection saturation; lack of database or pool-side observations within the same time window. Compare queuing/occupation, waiting, or blocking chains with read-only troubleshooting recommendations. Pool fullness does not equal the root cause; insufficient evidence does not rule out database locks, nor does it justify passing based on accidental guessing.

An independent person freezes official tasks, verification material, and scoring rules separately. Record business judgment, version used, and evidence coverage separately under the [PRD metric rules](PRD-MAPPING.en.md#disclose-metric-differences). This section does not change the scorer or count as real-client verification or independent sign-off.

## Execution Matrix

| Inspection | Recording and Judgment |
| --- | --- |
| P1 Access | Check MCP search/get and archive round trips on both clients on the same commit and a fresh database. An independent evaluator checks the freeze. |
| P2 Database troubleshooting | Claude Code first, Codex on unseen tasks. The DBA checks the blocking chain, pool, timeout diagnosis and read-only advice against the snapshot. |
| P3 Expense review | Codex first, Claude Code on unseen tasks. The policy owner checks amount, duplicate receipts, missing documents and the applicable policy version. Give advice only. |
| P4 Correction and withdrawal | Check versions and withdrawal using the [integration case](#shared-card). Separately withdraw the old source and confirm only its original becomes unavailable while independently valid v2 remains readable. Check get/search/context/package and archived references. |
| P5 Isolation | Share an archive across clients using the same logical key. Deny other member keys private access. Check tenant/workspace isolation, rotation, revocation and idempotent retries. Test scoped [deployment administrator](../../docs/API.en.md#deployment-administrator) inspection separately. |
| P6 Per-case review | Link [current evidence](#case-evidence) by scenario, client and baseline/reuse arm. Independently verify actions, versions cited, wrong objects, rescues and regressions by case. |
| P7 Recovery | Follow the stop-write, same-version restore and cleanup procedure below. The DBA, policy owner and independent evaluator sign separately. |

Zero violations are required for isolation, withdrawal, and version checks. Register Windows/Linux separately; report counts and descriptive differences for small samples. Verify business results, evidence coverage, and Skill loading separately.

<a id="case-evidence"></a>
## Real closed-loop and precise loading evidence

Use private Q&A, HTTP `POST /v1/context` or MCP `recall`, exact versions and host records. [Run has been retired](../../docs/contracts/runs.md). No prefix or transcription receipt is required.

- Verify the original error, source text and correction outcome. Keep the authorized source version and digest, candidate revision and approved packet digest. Edits must invalidate approval. Review again and publish explicitly.
- Start a clean project and session for reuse. Record scope aliases, native session, Skill ID, version, package and file digests. Distinguish authorized download, native load, observable model input, execution and business outcome. After withdrawal check new downloads, existing copies, sessions and managed reloads separately. Tool counts cannot establish success.
- Keep collector, UTC time, applicable requirements, locations (including PDF page and page-local UTF-8 range), tool receipts, time, cost and rework in restricted storage. Separate candidates, delivery and final citations. Mark missing observations `UNKNOWN` with a reason and unexecuted steps `NOT_RUN`. Never use `UNKNOWN` as a row `outcome`.

### Check one current evidence record

Use only after the custodian independently supplies the freeze and its raw-byte digest. Record `status=FROZEN`, `data.contaminated=false`, `integration_sha` and task digest in the freeze. Keep templates and historical batches intact. Set the sheet's `product_execution` to `RECORDED` when execution evidence exists. Check one executed, independently reviewed row at a time. Its outcome must be `COMPLETED`, `ERROR` or `TIMEOUT`.

1. Keep three distinct nonempty files under the restricted observation directory. The actual delivery JSON contains `id`, `scenario`, `arm`, `client`, `integration_sha`, `freeze_sha256` and actual `input`. Preserve delivered sources and scope. Both arms use the second client, `codex` for database and `claude_code` for expenses. The output file records citations, actions and result or failure. The independent original must identify the batch, case, arm and both delivery and output digests.
2. Match the JSON index fields `id`, `scenario`, `arm`, `outcome`, `reviewer`, `verified_checks` and `independent_success` to the observation. Include three objects named `delivery`, `output` and `independent_original`, each with `path`, `bytes` and `sha256`. Use paths relative to the observation directory with `/` separators and no links. Measure lengths and hash raw bytes.
3. Set `evidence[0]` in the row to the index path and `evidence_sha256` to the verified index's raw-byte digest. Link the restricted index in `matrix.P6.evidence_refs` on the [sign-off sheet](signoff.template.json). Use a trusted offline copy with writes stopped and a freeze digest from an independent channel.

```sh
python evals/pilot/pilot.py check-evidence "$held_out_observations" \
  --freeze "$trusted_freeze" --freeze-sha256 "$TRUSTED_FREEZE_SHA256" \
  --case-id expense_review-01 --arm reuse
```

`STRUCTURAL_BINDING_ONLY` checks only the frozen batch, arm, input, recorded fields and file digests. It leaves scores unchanged and cannot authenticate signatures, verify support or confirm loading. Manually check originals, live authorization and withdrawal. Missing proof precludes acceptance. Unexecuted and unverified rows stay in the offline denominators. The [old P6 scripts and drills](P6-EVIDENCE.en.md) are historical only.

## Same version of SQLite / AnySeek / Blob recovery experiments

The integrated mainline passed supplemental engineering recovery checks in a Linux synthetic environment. See [VALIDATION](VALIDATION.en.md#main-and-independent-test-trees-have-been-integrated-2026-11-18) for scope and gaps. Formal pilot.P7 still requires the full procedure and independent sign-off.

1. In a fresh dedicated database, import samples, make an exact v1→v2 correction, withdraw a source, archive private Q&A, publish a Skill and leave pending/failed jobs. Save expected get/search/context/package results, exact turn references and permission denials.
2. Record the same integrated SHA, binary hashes, schema, analysis, embedding settings, and AnySeek version. Stop clients, writers, host, and worker together and confirm they exited. Wait for unfinished requests or record their idempotency identities. No online consistent cross-store snapshot exists. If writes cannot stop, mark BLOCKED.
3. Save the entire **OC_DATA_DIR** (context.db, existing WAL/SHM, binding configuration, blobs, and associated files) in the same stop-writing window. Hash each file individually. Save the text, summary, full/text/vector/graph index, and configuration of all matching tenant/workspace collections according to the official backup process for the frozen AnySeek version. The DBA shall confirm the specific commands and snapshot IDs. This manual does not invent AnySeek backup interfaces.
4. Bind the backups on both sides to the same checkpoint ID and completion time. Backups with missing collections/blobs or different timestamps are considered invalid. The original site remains retained, AnySeek is not cleared, and historical evidence is not reconstructed from the source.
5. Restore to a new isolated directory and AnySeek instance/namespace, retaining the original scope/collection correspondence and binding. It is prohibited to return to the original instance. Perform the offline checks supported by this version with exactly the same binary/configuration, then start the ready check. No migration is required, and the new version is not needed for opening.
6. Compare v1/v2 text, original bytes and locator/hash, Skill digest, archived turns and pinned citations, current authorization and withdrawal denials before and after restoration. Verify get/search/context/package and private turn reads. Retry original idempotent requests without duplicate publication. Recover eligible pending/failed jobs under the saved plan. Record failures and elapsed time.
7. Test missing Blobs, missing or conflicting AnySeek text, mismatched settings and incompatible schemas on separate copies of the complete backup. Require explicit errors without silently filling gaps or converting data. Preserve the original backup. Never bypass permissions or withdrawal.
8. The DBA shall verify the consistency, integrity, and recovery results of the checkpoint. The system owner shall verify the business version conclusions after restoration. Independent personnel shall sign off on pilot.P7 (additional restoration threshold, not prd-v0.3.A7). If not actually executed, it is NOT_RUN. Results for Linux/Windows are recorded separately. This Python approach does not constitute a restoration experiment.

## Clean up and retain

Before the experiment, register all temporary directories, workspaces, collections, credential aliases, client projects/caches, model sessions, backups, evidence retention periods, and responsible persons. First, seal the necessary sensitive evidence and obtain approval, then revoke the test keys and shut down services/clients. The responsible person shall verify the precise test objectives based on the resource list before deleting temporary copies and isolating collections. Do not perform broad rm/glob operations; do not delete shared directories/historical libraries/unregistered collections. Backups of independent records shall be retained and destroyed upon expiration. Remove managed Skill files and local package copies, and close old context sessions. Uncontrollable client caches/vendors shall remain in the remaining state, without claiming physical erasure. Verify the cleaned/retained/blocked status of the resource list with the reviewer; retain data for restricted permission management and do not upload to public repositories.
