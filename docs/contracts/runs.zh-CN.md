# Run 退役记录

**简体中文** · [English](runs.md)

[#216](https://github.com/TheLudlows/Origence/issues/216) 退役 Run 上报、重放、计量和进程内 Agent 活动观测。问答使用[私有会话归档](../API.md#会话归档与幂等反馈)，上下文证据使用 `POST /v1/context` 或 MCP `context_bundle`，[Skill 依据](skills.zh-CN.md)使用精确的已发布内容版本与摘要。

新库移除 Run 专属表和索引。启动时仍按完整结构核验，不兼容的数据库会在修改前被拒绝。

<a id="run-retirement-inventory"></a>
## 历史盘点

[#219 的调用方、接口和 Skill 依赖清单](https://github.com/TheLudlows/Origence/blob/377a02663b9306f1198a06cb9a332d7ec4dedcee/docs/contracts/runs.zh-CN.md#run-retirement-inventory)与[旧核验契约](https://github.com/TheLudlows/Origence/blob/377a02663b9306f1198a06cb9a332d7ec4dedcee/docs/contracts/run-verification.zh-CN.md)保留在原版本。项目所有者确认不存在实际部署、外部 Run 调用及需保留的 Run 证据。

### 汇总 Skill 依赖

仅对已授权的独立、完整 SQLite 备份副本运行。输入应已包含完整提交切点，旁边没有 WAL、SHM 或 rollback journal 文件。工具以只读、不可变方式打开副本，只输出每个租户和工作区的计数。

```sh
python3 -B tools/audit_run_skill_dependencies.py /path/to/authorized/standalone-copy.sqlite
```

草稿计数取没有当前待审或已批准记录的 Run 候选。待审和已批准分别计当前版本的审阅记录。已发布包按冻结来源分别计未撤回和已撤回版本，单个记录有多个 Run 来源时仍计一次。未撤回包即使因其他来源不可用也计入，避免低估退役影响。输出不包含问答、Run ID、前缀序号、摘要、审阅依据和私有备注。
