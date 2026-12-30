# 长期记忆

长期记忆统一接收事实和经验的来源，按稳定逻辑 Key 隔离。事实保存按生效时间归纳的结论，经验保存按适用条件整理的做法。同一 Key 可跨会话和客户端复用，轮换凭据保留归属；同 workspace 的其他 Key 不可读取。部署管理员可检查。只有晋升为知识时才需要审核发布。

| 操作 | HTTP | MCP | Rust |
| --- | --- | --- | --- |
| 提交来源 | `POST /v1/memories/retain` | `context_memory_retain` | `Service::retain_long_term_memory` |
| 按问题统一召回 | `POST /v1/context` | `recall` | `Service::evidence_bundle` |
| 按身份查看事实 | `POST /v1/memories/long-term/lookup` | `context_memory_recall` 仅带 `identity` 和可选时间、版本 | `Service::recall_long_term_memory` |
| 按 ID 查看事实 | `GET /v1/memories/long-term/{id}` | — | `Service::recall_long_term_memory_by_id` |

## 写入

新 Agent 接入通过 Retain 显式提交选定来源。调用方使用工作区 Key，并提供 1–200 个 ASCII 字符作为 HTTP `Idempotency-Key` 或 MCP `idempotency_key`。以下请求体任选一项。同键同请求复用原作业，修改请求返回冲突。

- `{content}` 提交事实原文，最大 64 KiB。原文、归纳作业和 `{state:"accepted",source_event_id,job_id}` 回执在同一事务保存。
- `{experience:{statement,why,conditions,basis}}` 直接提交已选定的做法、理由和适用条件。依据可为 `{kind:"asset_version",asset_id,version,content_sha256}`，固定本工作区已发布的知识版本和摘要，也可为 `{kind:"human_confirmation"}`，由提交者声明人工确认。系统记录提交凭据身份及时间。直接提交经过既有知识入库作业，无需私有会话或归档问答。回执含 `learning_id`、`asset_id`、`source_event_id`、`job_id` 和 `status:"accepted"`。作业发布后才进入召回。
- `{experience:{session_id,improve:{improve_id,conditions,max_feedback?}}}` 引用当前逻辑 key 所有的私有会话及其反馈，并授权按 `conditions` 核验和发布经验。原始问答和反馈受私有会话权限约束。回执含 `improve_id` 和 `job_id`，可通过 `GET /v1/improvements/{id}` 查看发布进度。[经验核验与发布](learning.zh-CN.md)

归纳需要已配置的提取模型，以及管理员通过 `/admin/memory-properties` 登记的单值属性和必填条件。主体标识、适用条件值和事实值须出现在原文引文中。引文使用 UTF-8 字节半开区间。不合法的引文导致作业失败。

带日期的变更须标明生效起点，支持 `YYYY-MM-DD` 或 `YYYY年M月D日`，按 UTC 当日零点解释。缺少适用条件或检测到日期却漏报时，只保留来源。服务检查整份原文中的时限，包括引文之外的“至某日止”“执行到某日”和 `through` 加日期。识别到截止日或临时有效期时，这份来源不生成长期事实。例如“自 2026-12-01 起至 2026-12-31 生效”有明确起止日期，即使提取只给出起点也只保留来源。单独的“推迟到某日生效”仍按生效起点处理。时限识别只覆盖有限表达。

`GET /v1/jobs/{job_id}` 可查看事实作业的结果。完成时返回 `outcome=consolidated`，`result.memories` 列出已生成的事实 ID 和版本，可能为空。

## 控制台写入与会话提取

这些 HTTP 写入要求可写工作区 Key 和幂等键。每个入口核对自己的请求内容，同键改动返回冲突。精确更正继续使用完整身份及预期版本。

| 入口 | 来源与发布行为 |
| --- | --- |
| `POST /v1/memories/identified` | 以完整身份和预期版本更正已确认正文，保留固定条目 ID 和版本历史。 |
| `POST /v1/memories/semantic` | 提交经确认的语义事实，复核登记属性、原文引文和预期版本。 |
| `POST /v1/captures/semantic` | 控制台使用调用方提供的候选身份和预期版本。服务核对目录与条件，按陈述状态发布或单独保留证据。 |
| 会话后台提取（默认） | 归档后 `ArchiveExtract` 自动提取候选，返回 `outcome:awaiting_retain` 与 `result.candidates:[{candidate_id,content}]`，不创建长期记忆。原逻辑 Key 明确选择后，通过 Retain 的 `archive_candidate:{job_id,candidate_id}` 创建独立来源及保存作业，完成后才可召回。同条候选重复确认沿用一个作业；撤回后禁止重放，原始问答独立保留。 |

普通归档提取要求模型将主体、关系、取值和适用条件写在同一条 `content` 中。模型返回 `{"memories":[{"content":"西港仓库交接班时间为每天07:30。"}]}`，最多 20 条。候选含 `fact_key` 等额外字段时整次提取失败，原始问答保留，可重试原作业。服务按完整正文精确去重，确认后按所选正文独立保存，不分配规范化事实身份。格式校验无法判断语义是否完整，确认前须对照原文。

## 按成员批准私有偏好归纳

默认关闭。成员可允许已登记的、单值的低风险个人偏好从今后的私有归档中自动归纳。其他事实继续走原候选与显式 Retain 流程。不会自动发布知识、共享给其他成员或回填旧会话。当前结构增加授权表和事实归档引用，要求新库，不提供旧库迁移。

### 配置和停用

1. 工作区先通过 `POST /admin/memory-properties` 登记属性。例如 `{"predicate":"preference.report_format","cardinality":"single","required_context":[]}`。启用时宿主须已配置获准的抽取模型。
2. 本人用自己的工作区 Key 请求 `GET /v1/memories/private/preferences`。首次返回 `{"version":0,"preferences":[]}`。读写范围取自凭据对应的工作区和逻辑 Key。轮换凭据保留配置，不能在请求体指定其他成员。
3. 有写权限的本人向同一路径 POST 完整清单，携带 `Idempotency-Key`。例如要批准两种报告格式，可提交以下请求。

```json
{
  "expected_version": 0,
  "preferences": [{
    "identity": {
      "subject": {"kind": "user", "stable_id": "I"},
      "predicate": "preference.report_format",
      "context": {}
    },
    "label": "reports",
    "values": ["Markdown", "plain text"]
  }]
}
```

响应包含新 `version` 和完整 `preferences`。写入版本过期时返回 409，请重新读取后决定。用新幂等键提交 `{"expected_version":1,"preferences":[]}` 即可停用，即使模型已关也能停用。任何配置变更都会取消旧授权下尚未发布的任务资格，重新开启也不会补写。停用保留已写入的版本。配置变更和成功归纳均记录审计，审计中不复制问答原文。

- 最多批准 16 个不同身份。属性必须在 `preference.` 命名空间，主体仅接受第一人称 `user/我` 或 `user/I`。最多两个条件，键须精确匹配属性登记。每个身份需要一个原文属性名 `label` 和 2–16 个逐字允许的值。属性名、条件值和备选值各不超过 64 字节且互不重复。不要登记敏感属性或自由文本。
- 宿主须保证专用 Key 的 `question` 来自用户本人，回答和工具输出不得混入。服务核验私有会话所有权、提交人、原件摘要、原始事件和工作区权限。无法根据共享凭据鉴别背后的自然人。
- 只处理不超过 512 字节的中英文第一人称单句。属性名、条件值和值须在原文出现。例如 “I prefer Markdown for my reports.” 和 “I switched my reports from Markdown to plain text.”。带条件的属性可用 `preference.indent`、`{"language":"Python"}`、`缩进` 和 `["2 个空格","4 个空格"]`，如“我写 Python 时更喜欢用 2 个空格缩进。”。
- 归档提取会跳过包含隐私标记或常见凭据特征的问答并过滤敏感候选。此检查不能识别所有秘密，也不负责删除原件或阻止单独配置的归档向量化。敏感信息必须在提交归档前由宿主移除。

### 处理和查证

首次分配归档序号时固定请求摘要、授权版本、抽取配置和目标版本。只有唯一匹配且整个问题符合获准偏好的肯定或更正表达时，才进入专用提取。模型接收原问题、UTF-8 字节数和本项批准的目标、属性名与可选值，不接收回答。要求它逐字引用整个问题，返回唯一获准值或放弃。持久 Worker 独立核对唯一断言、全文 UTF-8 字节区间、第一人称、条件、原文值及有限的肯定或更正用语。未识别的表达、额外限定、推测、否定和转述不能自动写入。模型调用在事务外，发布前重新核对权限、授权和来源。已核验决定可在提交失败后重用。

不符合整句条件的问答走普通候选流程，敏感内容仍会跳过。例如 “I prefer Markdown for my reports and my office is in Osaka.” 可以保留办公室所在地候选，须显式选择才会写入。服务不会拆句自动写入其中的偏好。

通过归档回执的 `memory_job_id` 请求 `GET /v1/jobs/{id}`。

| 结果 | 含义 |
| --- | --- |
| `awaiting_retain` | 普通提取已完成，候选列表可以为空。有候选时按原有入口显式选择。 |
| `skipped` | 已识别的敏感问答，或目标由显式事实或撤回版本保留。 |
| `needs_confirmation` | 无法唯一核实陈述，或版本、更正前提不成立。核对原话后可显式保存。 |
| `consolidated` | 归纳成功。明确更正须提供匹配当前无冲突结论的旧值，追加版本和证据。无更正的异值保留为 `conflicting`。 |
| `state=failed`、`retry_wait` 或 `superseded` | 提取失败、等待恢复或授权失效。可重试的失败使用原作业的重试入口，不重新提交问答。 |

用 `POST /v1/context` 的 `routes:[{"route":"memory"}]` 单独查长期记忆。证据中的 `archive` 记录会话、轮次、原事件、序号、摘要、字段、授权版本与目标序号、更正目标版本（如有）。`GET /v1/memories/long-term/{id}?version=1` 可精确回读。使用证据外层的独立 `source_event_id` 调用 `DELETE /v1/events/{id}` 撤回记忆，原始问答独立保留。原作业重放不能恢复已撤回的事实。

同一身份的自动偏好每次归纳都有独立来源和版本。当前查询核验全部有效来源后，每个值只引用最近一条，异值仍显示冲突。撤回这条来源会根据剩余支持重新计算。指定版本可查该版全部来源。每个身份最多有 256 条活动事实，满额时普通新增作业为 `superseded`，原始问答保留。符合前提的明确更正在同一事务中结束旧证据的有效期后写入新值，不占用第 257 个名额。

同一身份首次手工保存或登记为语义资产时，已有自动证据的有效期在新版本结束，原件和旧版保留。撤回手工保存或再次显式 Retain 都不会重新激活这些旧证据。已显式 Retain 的来源独立保留。

## 统一召回

调用方用工作区 Key 调用统一的[证据包接口](evidence-bundle.zh-CN.md)。只查记忆和经验时可传 `{"query":"Atlas","routes":[{"route":"memory"},{"route":"learning"}]}`。
用 `memory_identity` 限定记忆身份。用 `as_of_ms` 选择归纳事实的业务时点（Unix 毫秒，默认当前时间）。
每条路由有自己的候选和字节上限，各路由共用总字节预算。

- `long_term_memory` 是归纳事实。提供完整身份可跳过归纳事实的词项查找。命中保留该时点的结论、版本、时间线和来源原文区间。
- `learning` 查当前可见的经验。结果保留结论、解释、条件和发布分块定位。直接提交的经验还携带 `publication`，包含选定依据和提交记录。调用方传入的 `applicability_context` 与全部原始条件逐字匹配时标记 `caller_context_exact_match`，否则标记 `unverified`。
- `memory` 也返回保存的原始记忆分块及本成员显式保存的当前私有记忆。已经返回归纳事实的同身份原始分块不重复交付。`authored_memory` 的 `memory_id` 和 `version` 用于[精确读取私有版本](../API.md#成员私有长期记忆)。显式指定 `as_of_ms` 时省略仅表示当前版本的私有记忆。

普通问句取前 32 个词项并去重。服务在当前逻辑 Key 的词项索引中，按单条有效引文或手工记忆与问题共有的不同词项数降序排列，同分按记忆 ID 排序。两类各取最多 512 条匹配记录，归纳事实再按主题合并。相关记录超过上限时可加上更有区分度的词，或传入完整身份。手工记忆的更正、撤回和事实证据的失效会在同一事务中更新索引。

最终授权快照复核归属、版本和来源有效性。`routes[].scanned` 汇总两类进入后续筛选的匹配记录数。任一类匹配超过 512 条时，`scan_exhausted` 为真。候选上限和字节预算也可能省略结果。带分块定位的证据可用于会话归档的 `used_evidence`。

## 事实详情和撤回

按身份查看时提交 `{identity,version?,as_of_ms?}`，其中 `identity` 包含主体、属性和适用条件。按 `memory_id` 查看时通过查询参数传 `version` 和 `as_of_ms`。详情返回 `{memory_id,version,identity,state,timeline,evidence}`，默认使用最新版本和当前时间。

例如，先后提交同一酒店报销规则「每晚 100 元」和「2026-12-01 起每晚 80 元」，即可按同一身份查询不同生效时点的结论。

- 按最近已生效的日期取值，未到生效日时使用无日期事实作为基线。同一日期或无日期基线内的值不一致时返回 `conflicting`，没有适用证据时返回 `unknown`。`current` 提供 `value`。
- 证据集合变化时新增版本，主题保留稳定 ID。`timeline` 保存结论变化及生效时间，`evidence` 提供来源事件、引文和生效时间。
- 撤回事实来源后基于剩余证据重新计算。没有可用证据或历史版本引用了已撤回来源时返回 404。主题收到新证据时继续沿用原 ID。撤回经验的支持来源会使该经验退出召回。
- 每个主题最多 256 条有效事实，每个工作区最多读取 128 个单值属性。超限时保留原文和失败回执。

[验证记录](../VALIDATION.md)
