# Run retirement

**English** · [简体中文](runs.zh-CN.md)

Run reporting, replay, metering, and process-local agent activity are retired under [#216](https://github.com/TheLudlows/Origence/issues/216). Use [private session archiving](../API.en.md#session-archiving-and-idempotent-feedback) for questions and answers, `POST /v1/context` or MCP `recall` for evidence, and an exact published asset version and digest for [Skill evidence](skills.md).

The current database schema omits Run tables and indexes. Startup rejects incompatible databases without modifying them.

<a id="run-retirement-inventory"></a>
## Historical inventory

[#219 mapped the old callers, endpoints, and Skill dependencies](https://github.com/TheLudlows/Origence/blob/377a02663b9306f1198a06cb9a332d7ec4dedcee/docs/contracts/runs.md#run-retirement-inventory). The old [verification contract](https://github.com/TheLudlows/Origence/blob/f41e27a41c5bf57d39510e67f7a2ab98a1339c78/docs/contracts/run-verification.md) describes the archived API. The project owner confirmed that there was no live deployment, external Run caller, or Run evidence requiring retention.
