# #91 Two-scenario pilot acceptance

**English** · [简体中文](README.md)

Claude Code makes the first attempt for database troubleshooting and Codex repeats it. For expense auditing, Codex goes first and Claude Code repeats it. Both directions completed public synthetic rehearsals. The official unseen-task pilot and independent sign-off remain **NOT_RUN**. [Issue #91](https://github.com/TheLudlows/Origence/issues/91)

| Task | Where to start |
| --- | --- |
| Verify a release candidate on both backends | [Product checks and release blockers](RUNBOOK.en.md#product-gate) |
| Check current knowledge, history, revocation and private isolation | [100-80-18 integration case](RUNBOOK.en.md#shared-card) · `CALIBRATION_ONLY` |
| Link an actual delivery, output and independent original to a frozen observation | [Current P6 check](RUNBOOK.en.md#case-evidence) · `pilot.py check-evidence` |
| Check freeze blockers and historical synthetic preflight | [Freeze readiness (Chinese)](FREEZE-READINESS.md) |
| Generate development tasks or seal unseen tasks, then fill out and check scoring sheets | [Runbook](RUNBOOK.en.md#question-sets-and-scoring-tables) |
| Read the historical public preflight with real clients | [Pinned guide](PREFLIGHT.en.md) |
| Freeze conditions, run P1–P7, recover, and clean up | [Runbook](RUNBOOK.en.md) · [Freeze template](freeze.template.json) · [Sign-off template](signoff.template.json) |
| Check PRD v0.3 requirements and official metric denominators | [A1–A7 mapping](PRD-MAPPING.en.md) |
| Review individual results, failed attempts, and coverage | [Verification record](VALIDATION.en.md) · [Native loading JSON](native-skill.windows.json) · [Cross-client handoff JSON](public-handoff.windows.json) |

**Historical only.** [Retired Run evidence](P6-EVIDENCE.en.md) covers `p6_check.py` and `p6_bind.py`. Neither is a step in the current pilot.
