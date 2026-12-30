# Approved Skill handoff and paired task card

[简体中文](README.md) · **English**

## Public engineering check

Run from the repository root with Git, Python 3, Rust and a Codex CLI supporting native Skills and MCP namespaces. Cache locked dependencies before offline replay. Record the checkout SHA and binary hashes alongside the JSON summary. Append `--claude /absolute/path/to/claude` to the second command for optional Claude Code coverage. Omitting it records Claude Code and its database handoff as `NOT_RUN`.

```sh
cargo build --locked --offline --bin origence --bin origence-skill --example native_fixture
CARGO_NET_OFFLINE=true python3 tools/skill_handoff_smoke.py --binary target/debug/origence
```

The commands above use the embedded backend. To repeat against the pinned standalone server built by the [release candidate checks](../pilot/RUNBOOK.en.md#product-gate), prefix the Python invocation on the second line with `python3 tools/anyseek_smoke.py --anyseek-binary "$PEER_TARGET/debug/anyseek_server" --run` and keep the offline environment setting. Record `backend`, loading and withdrawal separately for each deployment.

The [fixture](../../tools/skill_handoff_smoke.py) scripts two corrections in a fresh temporary store. Claude Code mistakes pool pressure for a diagnosis. Codex uses an expired policy. The script archives native outputs through MCP, records feedback on both turns in one private archive and explicitly submits `context_memory_retain`. Fixed loopback responses drive proposal and verification. Check the private Learning against the corrected turn, feedback and exact byte range. A second workspace member must get 404 for the turn, Learning and exact asset.

The owner selects that version through the [Skill CLI](../../docs/SKILL-CANDIDATE-CLI.md) and writes a method cleared for disclosure. Use a separate test administrator to approve, then publish explicitly. Check stale approval after editing, missing publication, unauthorized publication and attempted overwrite. The second member discovers and installs the package through MCP and CLI. The check independently verifies the target, package digest and single file against the [contract](../../docs/contracts/skills.md). Codex explicitly invokes the Skill in a fresh project. A loopback responder checks the path and full text in native input and requests a real read-only `context_get`. The fixture compares the completion event, tool result and subsequent request.

Managed launch follows `origence-skill project <client> refresh && <client>`. When the service is offline, refresh must fail, deactivate the managed file and prevent launch. After a restart on the same store, refresh restores the approved bytes. Codex reads the specified revision again. If Claude Code is supplied, the check runs its slash command with tools disabled and inspects the registry and outgoing instructions. Compare fresh sessions with and without the package on the same new database input in Codex and expense input in Claude Code. Check instructions again in new sessions after rollback to v1 and upgrade to v2.

After withdrawal, open the unrefreshed project directly first to check whether each native client still loads the old file. Then require managed refresh to fail, remove the files and prevent launch. Claude Code must omit the Skill in a fresh session there. Codex repeats the same prompt in another clean project and session. The download must return 404 and the Skill must be absent from native input. After withdrawing v2, v1 remains discoverable without automatic fallback. Withdraw the Learning source as well and verify v1 can no longer be downloaded. The independent export remains. Withdrawal cannot remotely clear unrefreshed files, exports or previously delivered context.

Responses are scripted. Model judgment, business impact and the formal pilot are `NOT_RUN`. This covers the Skill row of the [shared card](https://github.com/TheLudlows/Origence/blob/940b41ea8d0c45a3c51abc6f9ad5c08e4bf4e662/evals/pilot/RUNBOOK.en.md#shared-card). Keep the synthetic summary outside formal denominators.

## Independent held-out task card

Use frozen tasks and sign-off criteria from the [shared pilot](../pilot/README.en.md). An independent custodian excludes development source families, sessions and near-duplicate templates, seals answers, counterexamples and rubrics, and releases only task inputs. Copy this card into restricted evidence storage for each case and repetition. Use the [case evidence instructions](https://github.com/TheLudlows/Origence/blob/940b41ea8d0c45a3c51abc6f9ad5c08e4bf4e662/evals/pilot/RUNBOOK.en.md#case-evidence) to link each observation to delivery, output and the independent original. Record this card alongside the evidence. Keep answers and scripted responses away from the replay client.

- Codex repeats database triage. Check pool queues, database blocking or insufficient evidence in the same time window and give a verifiable read-only next step.
- Claude Code repeats expense review. Check the claim date, policy version, duplicates and receipts. State the amount or identify missing evidence. Never issue a payment.
- Freeze integration SHA, input and prompt bytes, client, model revision, seed, knowledge and memory snapshots, key permissions, tools, call limits, time, total context and output budgets. Count the package in the budget. Randomize and balance order, using a fresh project and session per arm. Vary only availability of the approved package. If an approved previous version exists, report a separate previous-vs-new pair.

| Batch, scenario, case, repetition, freeze SHA-256, input digest | baseline without package | reuse with approval |
| --- | --- | --- |
| Order, client version, project and session, scope alias, delivered input hash and evidence reference | | |
| Discovery, authorized download, tenant/workspace, Skill ID/version, package and file SHA-256 values | | |
| Native load event, observed model input, steps used and evidence of counterexamples | | |
| Tool arguments, operation results, cited source IDs/versions/locators and verification | | |
| Business assertions, recurring mistakes, elapsed time, cost, timeouts, interventions and reasons | | |
| Collector, independent reviewer, UTC, signed record reference and digest | | |

Compare each pair as rescue (failure → success), regression (success → failure), both succeeded, both failed or undetermined. Retain all preregistered cases. Use `NOT_RUN` for unexecuted steps and `UNKNOWN` for insufficient evidence after execution. Downloads, self-reports and missing load or use evidence cannot establish reuse. Stop for cross-key leakage, online reuse after withdrawal, incorrect current versions, automatic persistence of sensitive data or unauthorized publication. Claim no benefit before independent sign-off.

## Check 16 pairs offline

Use the pilot `held-out` batch. Within each scenario sort the eight cases by ascending SHA-256 digest of ASCII `tasks_sha256 + id`, alternating baseline first and reuse first. Give an independent DBA or policy owner only randomly labeled task inputs and outputs. Hide client, arm, order, instructions, cost and author. Seal the checks before revealing assignments and reviewing native inputs, tools and corrections. Score the first response, count subsequent human corrections for the original mistake, and include retries in costs.

Extend the existing pilot files as follows. Use nonnegative integer counts, `null` for missing measurements, and lowercase SHA-256 digests. Work on test copies only. See [test_compare.py](test_compare.py).

| File | Fields |
| --- | --- |
| Freeze entries `skill_pair.database_wait` and `skill_pair.expense_review` | For each scenario pin `controls_sha256` of the shared model, client, snapshot, permissions, tool and budget record. Pin the approved `package_digest` and expected UTF-8 `instructions_sha256` of the complete Codex file or Claude Code instructions body. Independently retain the freeze hash before execution. |
| Per-arm delivery `skill_pair` | `controls_sha256`, `package_digest` (null for baseline), unique `session_sha256`, `order` (1 or 2), and `native_instructions_sha256` observed in the actual request (null if unobserved). |
| Per-arm evidence index `skill_pair` | Independent `judgment` of `PASS`, `FAIL` or `UNKNOWN`. Set `used` to true only with verified loading and application, false for known non-use, otherwise null. Record `repeat_corrections`, `elapsed_ms`, `human_ms`, `tokens`, and `cost_microusd` (millionths of a US dollar). |

```sh
python3 evals/skill-handoff/compare.py "$BATCH/observations.json" \
  --freeze "$FREEZE" --freeze-sha256 "$FREEZE_SHA256"
```

The tool scores the batch once and checks each recorded observation against its evidence. `reported_uses` counts confirmed uses. It is zero when the only known observations are non-use and null when usage is entirely unknown. Success rates use all eight tasks per arm and stay null when none were judged. It reports totals and recorded counts. Preview the order with an unexecuted sheet. Recorded evidence requires a frozen, uncontaminated batch. Checks cover file, field and digest bindings only. They cannot authenticate originals, usage claims or signatures.
