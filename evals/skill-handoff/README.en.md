# Approved Skill handoff and paired task card

[简体中文](README.md) · **English**

## Public engineering check

Run from the repository root with Git, Python 3, Rust and a Codex CLI supporting native Skills and MCP namespaces. Cache locked dependencies before offline replay. Record the checkout SHA and binary hashes alongside the JSON summary. Append `--claude /absolute/path/to/claude` to the second command for optional Claude Code coverage. Omitting it records `NOT_RUN`.

```sh
cargo build --locked --offline --bin origence --bin origence-skill --example native_fixture
CARGO_NET_OFFLINE=true python3 tools/skill_handoff_smoke.py --binary target/debug/origence
```

The commands above use the embedded backend. To repeat against the pinned standalone server built by the [release candidate checks](../pilot/RUNBOOK.en.md#product-gate), prefix the Python invocation on the second line with `python3 tools/anyseek_smoke.py --anyseek-binary "$PEER_TARGET/debug/anyseek_server" --run` and keep the offline environment setting. Record `backend`, loading and withdrawal separately for each deployment.

The [fixture](../../tools/skill_handoff_smoke.py) uses synthetic keys and hand-written knowledge, steps and review examples in a fresh temporary store. It checks the source hash, rejection of stale approval after editing and refusal to overwrite a published version. A second member discovers the Skill through MCP and the [Skill CLI](../../docs/SKILL-CANDIDATE-CLI.md), downloads it online and installs it. The check independently verifies the target, package digest and single file against the [contract](../../docs/contracts/skills.md). Codex explicitly invokes the Skill in a fresh project. A loopback responder checks the path and full text in native input and requests a real read-only `context_get`. The fixture compares the completion event, tool result and subsequent request.

Managed launch follows `origence-skill project <client> refresh && <client>`. When the service is offline, refresh must fail, deactivate the managed file and prevent launch. After a restart on the same store, refresh restores the approved bytes. Codex reads the specified revision again. If Claude Code is supplied, the check runs its slash command with tools disabled and inspects the registry and outgoing instructions.

After withdrawal, open the unrefreshed project directly first to check whether each native client still loads the old file. Then require managed refresh to fail, remove the files and prevent launch. Claude Code must omit the Skill in a fresh session there. Codex repeats the same prompt in another clean project and session. The download must return 404 and the Skill must be absent from native input. The independent export remains. Withdrawal cannot remotely clear unrefreshed files, exports or previously delivered context.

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
