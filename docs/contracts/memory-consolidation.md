# 长期记忆

**简体中文** · [English](memory-consolidation.en.md)

长期记忆统一接收事实和经验的来源，按稳定逻辑 Key 隔离。事实保存按生效时间归纳的结论，经验保存按适用条件整理的做法。同一 Key 可跨会话和客户端复用，轮换凭据保留归属；同 workspace 的其他 Key 不可读取。部署管理员可检查。只有晋升为知识时才需要审核发布。

| 操作 | HTTP | MCP | Rust |
| --- | --- | --- | --- |
| 提交来源 | `POST /v1/memories/retain` | `context_memory_retain` | `Service::retain_long_term_memory` |
| 按问题统一召回 | `POST /v1/context` | `recall` | `Service::evidence_bundle` |
| 按身份查看事实 | `POST /v1/memories/long-term/lookup` | `context_memory_recall` 仅带 `identity` 和可选时间、版本 | `Service::recall_long_term_memory` |
| 按 ID 查看事实 | `GET /v1/memories/long-term/{id}` | — | `Service::recall_long_term_memory_by_id` |

## 写入

新 Agent 接入通过 Retain 显式提交选定来源。调用方使用工作区 Key，并提供 1–200 个 ASCII 字符作为 HTTP `Idempotency-Key` 或 MCP `idempotency_key`。`content`、`experience`、`archive_candidate`（见下表）三选一。同键同请求复用原作业，修改请求返回冲突。

- `{content}` 提交事实原文，最大 64 KiB。原文、归纳作业和 `{state:"accepted",source_event_id,job_id}` 回执在同一事务保存。
- `{experience:{statement,why,conditions,basis}}` 直接提交已选定的做法、理由和适用条件。依据可为 `{kind:"asset_version",asset_id,version,content_sha256}`，固定本工作区已发布的知识版本和摘要，也可为 `{kind:"human_confirmation"}`，由提交者声明人工确认。系统记录提交凭据身份及时间。直接提交经过既有知识入库作业，无需私有会话或归档问答。回执含 `learning_id`、`asset_id`、`source_event_id`、`job_id` 和 `status:"accepted"`。作业发布后才进入召回。
- `{experience:{session_id,improve:{improve_id,conditions,max_feedback?}}}` 引用当前逻辑 key 所有的私有会话及其反馈，并授权按 `conditions` 核验和发布经验。原始问答和反馈受私有会话权限约束。回执含 `improve_id` 和 `job_id`，可通过 `GET /v1/improvements/{id}` 查看发布进度。[经验核验与发布](learning.zh-CN.md)

归纳需要已配置的提取模型，以及管理员通过 `/admin/memory-properties` 登记的单值属性和必填条件。主体标识、适用条件值和事实值须出现在原文引文中。引文使用 UTF-8 字节半开区间。不合法的引文导致作业失败。

无日期断言可作基线。指定生效起点时须明确，支持 `YYYY-MM-DD` 或 `YYYY年M月D日`，按 UTC 当日零点解释。缺少适用条件、检测到生效日期却漏报、或存在明确截止日期或临时有效期时，原文留存，相关事实暂不归纳。

`GET /v1/jobs/{job_id}` 可查看事实作业的结果。完成时返回 `outcome=consolidated`，`result.memories` 列出已生成的事实 ID 和版本，可能为空。

## 控制台写入与会话提取

这些 HTTP 写入要求可写工作区 Key 和幂等键。每个入口核对自己的请求内容，同键改动返回冲突。精确更正继续使用完整身份及预期版本。

| 入口 | 来源与发布行为 |
| --- | --- |
| `POST /v1/memories/identified` | 以完整身份和预期版本更正已确认正文，保留固定条目 ID 和版本历史。 |
| `POST /v1/memories/semantic` | 提交经确认的语义事实，复核登记属性、原文引文和预期版本。 |
| `POST /v1/captures/semantic` | 控制台使用调用方提供的候选身份和预期版本。服务核对目录与条件，按陈述状态发布或单独保留证据。 |
| 会话后台提取 | 归档后 `ArchiveExtract` 自动提取候选，返回 `outcome:awaiting_retain` 与 `result.candidates:[{candidate_id,content}]`，不创建长期记忆。原逻辑 Key 明确选择后，通过 Retain 的 `archive_candidate:{job_id,candidate_id}` 创建独立来源及保存作业，完成后才可召回。同条候选重复确认沿用一个作业；撤回后禁止重放，原始问答独立保留。 |

## 统一召回

调用方用工作区 Key 调用统一的[证据包接口](evidence-bundle.zh-CN.md)。只查记忆和经验时可传 `{"query":"Atlas","routes":[{"route":"memory"},{"route":"learning"}]}`。
用 `memory_identity` 限定记忆身份。用 `as_of_ms` 选择归纳事实的业务时点（Unix 毫秒，默认当前时间）。
每条路由有自己的候选和字节上限，各路由共用总字节预算。

- `long_term_memory` 是归纳事实。词项匹配最多扫描 512 条已授权的事实证据，完整身份可跳过扫描。命中保留该时点的结论、版本、时间线和来源原文区间。
- `learning` 查当前可见的经验。结果保留结论、解释、条件和发布分块定位。直接提交的经验还携带 `publication`，包含选定依据和提交记录。调用方传入的 `applicability_context` 与全部原始条件逐字匹配时标记 `caller_context_exact_match`，否则标记 `unverified`。
- `memory` 也返回保存的原始记忆分块及本成员显式保存的当前私有记忆。已经返回归纳事实的同身份原始分块不重复交付。`authored_memory` 的 `memory_id` 和 `version` 用于[精确读取私有版本](../API.md#成员私有长期记忆)。显式指定 `as_of_ms` 时省略仅表示当前版本的私有记忆。

最终授权快照复核归属、版本和来源有效性。`routes[].scan_exhausted` 报告已执行的扫描是否到达边界，候选上限和字节预算也可能省略结果。带分块定位的证据可用于会话归档的 `used_evidence`。

## 事实详情和撤回

按身份查看时提交 `{identity,version?,as_of_ms?}`，其中 `identity` 包含主体、属性和适用条件。按 `memory_id` 查看时通过查询参数传 `version` 和 `as_of_ms`。详情返回 `{memory_id,version,identity,state,timeline,evidence}`，默认使用最新版本和当前时间。

例如，先后提交同一酒店报销规则「每晚 100 元」和「2026-12-01 起每晚 80 元」，即可按同一身份查询不同生效时点的结论。

- 按最近已生效的日期取值，未到生效日时使用无日期事实作为基线。同一日期或无日期基线内的值不一致时返回 `conflicting`，没有适用证据时返回 `unknown`。`current` 提供 `value`。
- 证据集合变化时新增版本，主题保留稳定 ID。`timeline` 保存结论变化及生效时间，`evidence` 提供来源事件、引文和生效时间。
- 撤回事实来源后基于剩余证据重新计算。没有可用证据或历史版本引用了已撤回来源时返回 404。主题收到新证据时继续沿用原 ID。撤回经验的支持来源会使该经验退出召回。
- 每个主题最多 256 条有效事实，每个工作区最多读取 128 个单值属性。超限时保留原文和失败回执。

<a id="private-consolidation"></a>
## 目标设计 · 自动归纳私有事实

**现状。** [归档](../../src/sessions.rs)登记证明后，[Worker](../../src/worker.rs)只产出候选 ID 与文本。[确认候选](../../src/long_term_memory.rs)创建 `ArchiveMemorySave` 作业，不能把它等同于对 `content` 的[带日期事实归纳](../../src/consolidation.rs)。候选文本本身缺少足以自动写入的逐字支持和身份。以下设计尚未启用。

1. **准入与原件。** 用户已授权归档且获准处理的私有范围内，默认后台归纳符合策略的可信事实，提供停用与按条纠正。沿用单持久 Worker，按归档序号有界取件。以租户、空间、逻辑 Key、轮次来源、原文摘要、提取策略版本固定输入。每个断言另绑定说话方、原文字段与 UTF-8 半开区间。保存计划后重试复用，最终提交复核归属、策略、权限、作业代次和全部来源。提取失败可查可重试，不能损失问答或重写原文。
2. **可信条件。** 只自动接纳成员明确陈述的自身事实、偏好或已确认决定，且属性在允许清单内，主体、条件、值与时间均能逐字核对。按[身份规则](memory.md)校验登记的单值属性、稳定主体和完整规范条件。别名须有获准绑定。相似度只供找候选。回答自述、转述、否定、假设、提示注入、歧义与未核实日期只留私有候选或跳过，不进事实召回或共享。敏感排除项不生成候选。模型置信度不能独自放行。
3. **更正与冲突。** 同来源同断言只登记一次，新独立证据保留各自来源。自动路径不得覆盖显式保存的内容。本人明确更正须指向原身份、被更正断言和预期版本，追加修订并保留旧版，竞争失败转待确认。仅日期不同的真实变更按生效时间分段，同条件同生效点异值且无明确更正时保留双方并返回 `conflicting`。不同环境各自求值。个人陈述与正式制度相悖时提示差异，不更新知识。
4. **时点与失效。** 分开记录得知时间和业务生效时间。拟对明确截止期支持左闭右开区间，无适用证据返回 `unknown`，未支持前继续保留原文并跳过。迟到证据只能生成新版本，按旧版本回读不受后见信息影响。当前撤权始终优先。来源失效时阻断依赖读取，按剩余有效证据重算。删除保留来源与断言的抑制记录，重试或策略升级均不得复活。原始问答保持独立。共享仍须选定、确认披露、走知识评审与发布。

**验收。** 同一 Key 跨端复核原文、固定版本与指定业务时点。覆盖同名异人、条件缺失、迟到更正、重复归档、低可信回答、过期、并发撤权、删除后重放及其他 Key 拒绝。分开统计自动写入精确率、应记事实召回率、错覆盖、候选确认量与人工纠正成本，按[冻结对照](../Origence_效果评估与对比标准.md#versioned-evaluation)决定是否启用。

[验证记录](../VALIDATION.md)
