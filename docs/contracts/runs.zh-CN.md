# Run 退役记录

**简体中文** · [English](runs.md)

[#216](https://github.com/TheLudlows/Origence/issues/216) 退役 Run 上报、重放、计量和进程内 Agent 活动观测。问答使用[私有会话归档](../API.md#会话归档与幂等反馈)，上下文证据使用 `POST /v1/context` 或 MCP `recall`，[Skill 依据](skills.zh-CN.md)使用精确的已发布内容版本与摘要。

新库移除 Run 专属表和索引。启动时仍按完整结构核验，不兼容的数据库会在修改前被拒绝。

<a id="run-retirement-inventory"></a>
## 历史盘点

[#219 的调用方、接口和 Skill 依赖清单](https://github.com/TheLudlows/Origence/blob/377a02663b9306f1198a06cb9a332d7ec4dedcee/docs/contracts/runs.zh-CN.md#run-retirement-inventory)与[旧核验契约](https://github.com/TheLudlows/Origence/blob/f41e27a41c5bf57d39510e67f7a2ab98a1339c78/docs/contracts/run-verification.zh-CN.md)保留在原版本。项目所有者确认不存在实际部署、外部 Run 调用及需保留的 Run 证据。
