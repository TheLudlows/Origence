# Run retirement

**English** · [简体中文](runs.zh-CN.md)

Run reporting, replay, metering, and process-local agent activity are retired under [#216](https://github.com/TheLudlows/Origence/issues/216). Use [private session archiving](../API.en.md#session-archiving-and-idempotent-feedback) for questions and answers, `POST /v1/context` or MCP `context_bundle` for evidence, and an exact published asset version and digest for [Skill evidence](skills.md).

The current database schema omits Run tables and indexes. Startup rejects incompatible databases without modifying them.

<a id="run-retirement-inventory"></a>
## Historical inventory

[#219 mapped the old callers, endpoints, and Skill dependencies](https://github.com/TheLudlows/Origence/blob/377a02663b9306f1198a06cb9a332d7ec4dedcee/docs/contracts/runs.md#run-retirement-inventory). The old [verification contract](https://github.com/TheLudlows/Origence/blob/377a02663b9306f1198a06cb9a332d7ec4dedcee/docs/contracts/run-verification.md) describes the archived API. The project owner confirmed that there was no live deployment, external Run caller, or Run evidence requiring retention.

### Count Skill dependencies

Run only against an authorized standalone SQLite backup copy at a complete commit cut. The copy must have no adjacent WAL, SHM or rollback journal. The reader opens the copy as immutable and read-only and emits counts per tenant and workspace.

```sh
python3 -B tools/audit_run_skill_dependencies.py /path/to/authorized/standalone-copy.sqlite
```

Drafts count current Run-backed candidates without a pending or approved review. The two review counts cover review rows at the current revision. Published package counts use frozen sources and distinguish unwithdrawn and withdrawn versions. Each item counts once even if it has several Run sources. Unwithdrawn packages count even when another source makes them temporarily or permanently unreadable. Output omits turns, Run IDs, prefix sequences, digests, review basis and private notes.
