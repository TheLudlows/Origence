# Origence API 与库接口

**简体中文** · [English](API.en.md)

每个知识库默认启用 Wiki（`wiki-claims:v1`）和图谱（`declared-one-hop-v1`），部署管理员可以按库分别关闭。文档成功发布时为该库启用的能力排队。控制台及 HTTP 调用方可按库浏览 Wiki 主题、读取主题陈述和查询一跳图谱。要在 HTTP 或 MCP 的 Resolve、Context Bundle 中附带一跳关系，请传入 `knowledge_base_id`、`mode: "hybrid"` 和 `one_hop_graph: true`。实际生效的检索模式须为 hybrid。Bundle 还需启用 knowledge 路由、有可用字节预算，且不传 `as_of_ms`。省略这些选项沿用普通检索。每条返回的证明都复核现行来源的访问权限、版本与适用标签。详见[派生策略、状态和定向修复](design/derived-knowledge.zh-CN.md)。

适用本地宿主 SQLite 控制状态以及 AnySeek 正文、摘要、全文、向量与一跳图投影。本文负责 HTTP v1 与公开库接口契约；进度见 [STATUS](STATUS.md)，操作步骤见 [OPERATIONS](OPERATIONS.md)，精确版本验证见 [VALIDATION](VALIDATION.md)。

按需阅读：[库接口](#rust-库接口) · [接口表](#接口) · [任务与可见性](#任务与读取可见性) · [检索](#检索) · [显式身份](#显式记忆身份)。

所有 `/v1/*` 请求需 `Authorization: Bearer TOKEN`。每把 Key 属于签发时的工作区。可用 `X-Origence-Workspace: <UUID>` 核对工作区，传入其他工作区返回 403，格式错误返回 422。`GET /v1/workspaces` 返回该 Key 所属的工作区。

原有命令式修改接口需 1–200 个 ASCII 字符的 `Idempotency-Key`；Skill 使用下文的稳定 ID、修订号与摘要；幂等范围为 workspace + key 主体 + 操作/目标 + 幂等键。同请求复用结果，同键不同内容返回 409。幂等响应只包含标识/状态，删除后重放不会再次写入或返回已删正文。

## 私有会话与 Skill

`GET /v1/session` 返回 `{tenant_id,workspace_id,key_id,session_id}`，均从认证推导，首次可创建会话绑定。
轮次、反馈和 Improve 接口使用当前工作区和逻辑 Key 的归档。发布后的 Learning 正文、条件和支持指针仍归所属逻辑 Key 私有。其他成员可使用单独审核并显式发布的方法包。成员通过
`POST /v1/key/rotate` 轮换自己的凭据。新凭据延续原逻辑 Key 和工作区归属，同时撤销旧凭据。客户端通过
[`context_session` / `context_turn_archive` / `context_turn_get`](CLIENTS.md) 使用同一边界。

| Skill 接口 | 输入与结果 |
| --- | --- |
| `PUT /v1/skill-candidates/{id}` | `{expected_revision,candidate}`；0 创建，修改产生新修订。`candidate` 接受 `SkillCandidateInput` 或[选定经历输入](SKILL-CANDIDATE-CLI.zh-CN.md#使用-cli-选择依据并编辑)，后者须明确确认披露。 |
| `GET /v1/skill-candidates/{id}` | 仅创建者读取候选、私有备注和精确依据 |
| `POST /v1/skill-candidates/{id}/reviews/{review}` | 向管理员提交修订、目标和脱敏依据。 |
| `GET /v1/skill-reviews/{review}` | 选定审阅包、决定和 `published` 状态 |
| `POST /v1/skill-reviews/{review}/publish` | 候选所有者用 `{digest}` 发布获管理员批准的包。 |
| `POST /v1/skills/discover` | 用 `{query,limit?}` 按名称或任务描述查找当前可下载的已发布 Skill。 |
| `GET /v1/skills/{id}/versions/{version}/package` | 核对作用域、版本和来源后返回仅包含获准工件的包 |
| `DELETE /v1/skills/{id}/versions/{version}` | 使用工作区 Key 撤回已发布 Skill 版本，阻断后续包下载 |

候选修订、审阅包内容或发布目标变化需要新的批准。原始会话和审阅依据不随包分发。
调用方提交候选，也可用选定经历 CLI 将手工填写的方法绑定到一个精确依据。包格式和边界见
[Skill 契约](contracts/skills.zh-CN.md)和[选定经历 CLI](SKILL-CANDIDATE-CLI.zh-CN.md)。

发现需要有工作区读取权限，`query` 为 1–1024 字节的非空文本，`limit` 默认 10，取值 1–20。
每次先取当前工作区按 Skill ID、再按版本降序排列的前 64 条未撤回发布记录。同一 Skill 的多个版本分别占用此扫描额度。
若存在第 65 条，`scan_exhausted` 为 `true`，即使返回不足 `limit` 条或没有命中，仍有记录位于扫描范围之外。
每个 Skill 只评估扫描范围内最新未撤回版本，且复用固定版本下载的授权和来源校验。
名称忽略 ASCII 大小写的精确匹配优先，其次按命中的查询词数、名称和 ID 排序。最多使用前 24 个查询词。
`hits` 返回 `skill_id`、`version`、`name`、`description`、`exact_name`、`matched_terms` 和固定版本的
`download_path`。撤回最新版本后，仍有效的旧版本可以被发现。最新未撤回版本的来源失效时，该 Skill 从发现结果移除。
下载时重新核对所请求版本及其来源。

MCP 的只读工具 `context_skill_discover` 接受同样的 `{query,limit?}`，并返回同一发现结果。
客户端用同一工作区 Key 请求命中项的 `download_path`，可下载响应指定的固定版本。

## 检索诊断

Search、Resolve 与 EvidenceBundle 返回 `retrieval:{requests,omitted_requests}`。
每条记录一次 AnySeek 读取请求，包含 Origence 和可获得的后端请求标识、路由、
实际模式（browse/lexical/vector/hybrid/point）、调用耗时、安全错误码、返回候选数量及可获得的后端诊断。
独立服务请求记录 HTTP 状态。嵌入式 SDK 请求的 `http_status` 为 null，SDK 调用失败时记录 `sdk_error`。
browse 包括候选预检。point 按已核验的身份读取单条记录，查询诊断和 `visible_seq` 为 null。嵌入式点查等待超时记录为 `sdk_timeout`。

后端诊断格式为 v2，含服务版本、分析配置摘要、embedding 空间 SHA256（未配置为 null）、
查询耗时与 `visible_seq`，以及查询后另行采样的
committed/lexical/vector 进度、失败与恢复标志。配置还记录核对过的容量限制和 embedding
空间摘要。候选预算 `max_candidates` 必须为正整数。每次查询均比较返回的分析与空间摘要，拒绝启动后发生的空间变化。
序号属于 AnySeek collection，不是 workspace 序号、SQLite 版本或跨存储快照。
客户端往返和服务端耗时边界不同，均不证明客户端消费或模型实际使用。

每次调用只保留最近 128 次尝试，较早省略数量显式返回。诊断不保存查询原文、向量、
过滤值、正文、URL、密钥或原始后端错误；未知/未收到字段保持 null。畸形或关联不符的
后端诊断拒绝使用。上下文内容与引用的确定性不包含各次调用变化的标识和耗时。

EvidenceBundle 的 `retrieval` 可选带 `context_query_embedding`，仅记录该次 Origence
上下文查询向量化的输入用量。字段含 `model_config_sha256`（已配置 embedding profile 的摘要）
与 `provider_reported_prompt_tokens`（模型端响应 `usage.prompt_tokens` 的无符号 32 位整数）。
模型端明确返回 0 时保留 0；缺失、无效或无可用响应时为 null，不能用 `total_tokens`、
输出 Token 或 UTF-8 字节补算。字段不存在表示没有这条观察，例如纯关键词查询。
总览、Agent 整轮用量和成本不以该数据推算。

诊断随当前响应返回。带业务时点的记忆查询使用 `POST /v1/context` 或 MCP `recall`。

## AnySeek 统一检索

每个 workspace 的全文、向量和一跳图候选使用同一 AnySeek collection。适配器将 Origence 预分词
编码为固定 SHA-256 词项并保留 AND 语义；向量由 Origence 生成，模型 profile 与维度
由目录绑定固定。AnySeek 保存发布后的分块正文和摘要，SQLite 保存权限、内容版本记录、来源和内容哈希，Blob 保存原始文件。返回前，Origence 核验正文、权限、版本与来源。

发布在外部 IO 前保存原 operation epoch。每个不可变发布至多 64 个 chunk Record，编码后请求至多 2 MiB；
图元数据附在其中一个确定的 chunk 上，不新增 Record。同一发布通过一个组提交，新业务版本使用独立组。网络结果未知时检查完整组，
作业重用持久计划，撤回后不因残留索引而复活。查询按作用域、完整来源身份和已授权
chunk IDs 筛选，返回前再复核权威状态。向量候选核对额外包含模型 profile 和维度。
依赖故障返回不可用，不转换为空召回。

部署及目录绑定见 [OPERATIONS](OPERATIONS.md#anyseek-全文与向量)，验证结果见 [VALIDATION](VALIDATION.md)。

## Rust 库接口

- 无元数据库核心：`default-features = false`，提供类型、解析、模型、Blob 与 AnySeek 接口。
- SQLite 权威适配器：`default-features = false, features = ["sqlite"]`。
- 完整 HTTP/MCP 宿主默认启用 `embedded-anyseek`，包含 `host` 和 `sqlite`。云上远端宿主关闭默认特性并启用 `host`。

核心独立检查用 `cargo test --no-default-features`；原 authority-only 检查现在显式使用
`cargo test --no-default-features --features sqlite`，仍运行其完整授权/队列/恢复回归。

本地嵌入式宿主通过 `Service::open_embedded(dir, models)` 组装服务。远端 AnySeek 宿主使用 `Service::open_with_anyseek(dir, models, config)`。通用调用方使用公开 Service/DTO，事务与关联查询留在存储适配器。完整签名以 [lib.rs](../src/lib.rs) 导出的模块和源码为准。

旧的独立图存储接口和图遍历已移除；
`StorageEngine::new` 不再接收图存储，`SqliteStore::cleanup_plan` 只返回待清理的 chunk ID。
现有 HTTP/MCP 图检索契约不变。

- `SqliteStore::check_memory_identity(path)` 对已有路径执行只读、独占锁下的完整同版本
  schema 检查，不创建或修复表。
- 命令幂等、作业执行和 artifact owner/index/ledger 各有独立职责，见[存储不变量](contracts/storage.md)。
- 消息批次接口见下文；外部协议字段不能进入通用存储或授权判断。

## 角色

每个工作区可以签发多个成员 Key。每个逻辑成员仅有一把有效凭据。认证的 `role` 为 `workspace`。Key 可读自己的记忆与本空间已发布知识，可创建内容及更正自己创建的知识和记忆。归档、反馈、记忆与经验按逻辑成员隔离。唯一部署管理员可选择任一工作区检查和撤回内容，但没有无归属的新建记忆入口；同身份存在多个所有者时，应按精确记忆 ID 检查。通过来源接口撤回原始会话仍会被拒绝。

## 接口

本节的「内容条目」指可单独读取和版本化的记忆或知识，通过 `asset_id` 标识。已发布 Skill 使用独立接口。

### 部署管理员

`origence serve` 首次启动时登记部署管理员凭据。部署管理接口接受该 Bearer Key。控制台初始化的管理员账号在服务端使用部署凭据。

| GET 路径 | 数据 |
| --- | --- |
| `/admin/deployment/me` | 当前部署管理员身份 |
| `/admin/deployment/workspaces` | 部署中所有工作空间，按工作空间 ID 分页 |
| `/admin/deployment/workspaces/{id}/sessions` | 所选工作空间的会话 ID |
| `/admin/deployment/workspaces/{id}/sessions/{session}/turns` | 原始问答及引用，按会话序号分页 |
| `/admin/deployment/workspaces/{id}/session-threads` | 所选工作区的客户端会话列表 |
| `/admin/deployment/workspaces/{id}/sessions/{session}/threads/{thread}/turns` | 该线程的归档问答 |
| `/admin/deployment/workspaces/{id}/skill-reviews` | 提交给管理员的 Skill 审核列表，按 ID 分页 |
| `/admin/deployment/workspaces/{id}/skill-reviews/{review}` | 选定审阅包、决定和发布状态 |
| `/admin/deployment/workspaces/{id}/assets?kind=memory\|knowledge` 和 `/admin/deployment/workspaces/{id}/assets/{asset}?version=N` | 已发布内容目录与指定版本正文 |
| `/admin/deployment/workspaces/{id}/keys` | 生效的成员 Key，分页返回 `items` 和 `next_after`。条目包含稳定的 `member_id`、当前 `key_id` 和签发时间 |
| `/admin/deployment/workspaces/{id}/content/{kind}` | 按 `sources`、`files` 或 `skills` 分页浏览内容来源、附件和 Skill 草稿 |
| `/admin/deployment/workspaces/{id}/files/{file}`、`/admin/deployment/workspaces/{id}/skill-candidates/{id}` | 下载附件，或查看 Skill 草稿。Skill 草稿可提供 `revision` |
| `/admin/deployment/workspaces/{id}/jobs/{job}` | 管理员可查看所选工作区内的任务和私有候选结果 |

管理员使用 `POST /admin/deployment/workspaces/{id}/knowledge-search` 检索所选工作区的已发布知识。请求及响应沿用 `/v1/context`，其中 `routes` 必须且只能包含一条 `knowledge` 路由；支持 `knowledge_base_id` 和适用标签。结果按现有可见性规则返回固定版本和来源。

管理员读取归档时可查看问答、反馈和 `memory_extraction`。经 Retain 确认的记忆在管理端返回精确的 `source_turn`，普通成员仍只持有获准的发布引用。

部署管理员用 `PUT /admin/deployment/workspaces/{id}` 提交 `{name}` 创建工作区，首次同时签发 `key:{key_id,token}`。同 ID 同名重试返回 `created:false`。用 `POST /admin/deployment/workspaces/{id}/keys` 签发独立成员 Key。用 `DELETE /admin/deployment/workspaces/{id}/keys/{member}` 按稳定成员 ID 撤销当前凭据，其他成员不受影响。重复撤销返回 `revoked:false`。成员通过 `POST /v1/key/rotate` 轮换自己的有效 Key，保留稳定身份与归档。密钥明文只随签发或轮换响应返回。

以下路径相对于 `/admin/deployment/workspaces/{id}`。目标工作区由路径中的 `{id}` 决定。内容和任务写入使用 `Idempotency-Key`，Skill 使用审核 ID 和包摘要重试。审计记录管理员凭据对应的内部标识，该标识在管理员凭据轮换时更新。

管理员凭据轮换后，已受理的作业仍在原工作区执行，原提交者记录保留。旧凭据无法发起新请求。作业取消、来源撤回和版本复核继续生效。

| 方法与路径 | 操作 |
| --- | --- |
| `POST /files`、`POST /knowledge` | 上传知识文件，创建知识或提交新版 |
| `DELETE /assets/{asset}` | 删除本区的记忆或知识条目 |
| `POST /assets/{asset}/restore` | 将来源仍有效的历史版本恢复为新版本，提交目标版本、预期当前版本和恢复原因 |
| `GET /events/{event}`、`DELETE /events/{event}` | 查看和撤回内容来源。依赖被撤回来源的版本和引用停止读取，源记录保留 |
| `GET /jobs/{job}`、`POST /jobs/{job}/{action}` | 查看本区任务，按现有任务规则执行 `retry` 或 `cancel` |
| `POST /skill-reviews/{review}/decision`、`POST /skill-reviews/{review}/publish` | 用 `{digest,approve}` 记录决定，用 `{digest}` 单独发布获准包 |

恢复和撤回复用工作区的版本与来源规则。语义记忆通过显式语义写入更新。分页接口使用 `after` 和 `limit`。目录最多 100 项，问答页最多 32 轮。响应禁止缓存。管理员可在选定工作区读取已保存的原始问答。原始问答沿用会话保留规则。普通工作区接口继续使用工作区 Key。

### 工作空间知识库

可写成员可在自己的工作空间建库，部署管理员可在选定工作空间内建库。库名去除首尾空白后须为 1 至 256 个 UTF-8 字节，禁止控制字符。同空间库名按精确文本唯一，重名返回 409。

| 方法与路径 | 请求与结果 |
| --- | --- |
| `POST /v1/knowledge-bases` | 使用 `Idempotency-Key` 提交 `{name}`，返回 `{knowledge_base_id,name}`。重试同一命令返回原 ID |
| `GET /v1/knowledge-bases` | 按 ID 列出本空间的 `{items,next_after}`，支持 `limit`（1–100，默认 50）和 `after` |
| `GET` 或 `POST /admin/deployment/workspaces/{id}/knowledge-bases` | 部署管理员在所选空间列库或建库，使用相同请求与结果 |
| `GET /v1/assets?kind=knowledge&knowledge_base_id=<UUID>` | 只列指定库的已发布知识。管理员目录也支持该参数 |

`POST /v1/knowledge` 可携带 `knowledge_base_id` 将新文档送入指定库，上传文件仍使用 `/v1/files`。省略或传 null 时，新文档进入工作空间的未分库目录，更新继承文档原归属。同一文档各版本归属固定，更新显式指定同空间其他库返回 409。知识入库回执、详情和目录返回 `knowledge_base_id`，未分库为 null。

`POST /v1/search`、`/v1/resolve` 和对应的 MCP 工具接受可选的 `knowledge_base_id`，仅召回指定库的知识。该参数与 `memory_identity` 互斥。限定库时，正文、向量和摘要候选按库筛选，工作空间级图扩展关闭。`POST /v1/context` 和 MCP `recall` 仅在请求包含知识路由时接受该参数，其余路由保留各自的授权范围。库限定在排序前生效，返回前再次核验，未知或跨空间库 ID 返回 404。省略库限定时正常检索整个工作空间。

### 知识评审

命名库默认允许直接入库，也可以显式送审。部署管理员可把某个库设为写入须送审。强制策略同时约束普通入库、更新、历史恢复和正在排队的直写作业。恢复旧正文时，读取获准的固定旧版原文，在当前已发布版本上创建更新稿。撤回沿用现有权限并立即生效。已有精确审批的记忆晋升使用其审批证明进入同一个发布守卫。

命名库要求评审或现行知识版本带适用标签时，控制台从固定历史版带入标题及可读正文，以现行版本为基线创建恢复评审稿。作者重新选择标签，经批准并显式发布后生成新版本。恢复稿不会自动继承历史标签。需要填写控制台环境选择以外的维度时，使用评审 API 提交完整标签。

| 入口 | 请求与回执 |
| --- | --- |
| `GET /v1/knowledge-bases/{id}/review-policy` | 当前可用库返回 `{required,version}`。默认值为 `{required:false,version:1}`。 |
| `POST /v1/knowledge-review-files?name=…&format=…` | 原字节，最大 10 MiB。返回 `{attachment_id,size,format}`。附件仅用于评审，不可通过 `/v1/files` 读取。 |
| `POST /v1/knowledge-reviews` | `{knowledge_base_id,asset_id?,expected_version?,document:{title,format,content或attachment_id}}`。首次入库省略文档及预期版本，更新同时传入两者。PDF 必须使用有文本层的附件。响应含稿件 ID、修订号和状态。 |
| `GET /v1/knowledge-reviews/{id}?revision=…&after=…` | 默认当前修订。`parts` 每页最多 8 个带定位的片段，用 `next_after` 继续。差异与同库提示标示预览/检查范围、固定来源和是否发生失效。 |
| `GET /v1/knowledge-reviews/{id}/original?revision=…` | 下载该修订的原始字节。 |
| `PUT /v1/knowledge-reviews/{id}` | `{expected_revision,document}`。保存不可变的新修订，旧修订及评审留痕，旧批准失效。 |
| `POST /v1/knowledge-reviews/{id}/action` | `{expected_revision,action}`。`submit` 给原作业队列登记准备任务，`cancel` 作废稿件的活动修订，`publish` 为当前获批稿绑定唯一正式发布作业。 |

稿件的 `revision` 与已发布资产的 `version` 分别计数。读取修订时按以下规则判断归属。

- 同一稿件保存新修订后，旧修订返回 `state=superseded`。保留它自己的原件、准备作业、摘要、决定和理由，未产生的字段为空。该修订没有发布作业和发布来源。即使旧修订曾获批准，也不能用它批准或发布新正文。
- `can_edit` 仅在作者读取尚未绑定发布作业的当前修订时为真。绑定后用新请求修改该稿返回 409。作者在 `preparing` 或 `queued` 阶段可按 `can_manage_job` 进入作业管理，取消和重试还须满足作业状态及权限检查。`publish_job_id` 只表示已受理，发布成功后才有 `published_asset_id`、`published_source_event_id` 及可选的 `published_file_id`。
- 更新已发布文档应另建评审稿，传原 `asset_id` 与现行 `expected_version`。后续版本发布后，原稿仍为 `published`，保留自己的审批和发布回执。查现行正文用 `GET /v1/assets/{id}`，查固定版加 `?version=…`。二者均按当前授权和来源状态校验。撤回唯一现行来源后，现行读取返回 404，不会自动回到旧版。

部署管理员在 `/admin/deployment/workspaces/{workspace}` 使用等价的选定空间路径。`GET /knowledge-reviews?after=…&limit=…` 分页列出提交后的稿件。`PUT /knowledge-bases/{id}/review-policy` 接受 `{required,expected_version}`。`POST /knowledge-reviews/{id}/decision` 接受 `{expected_revision,digest,approve,reason}`，`digest` 来自该修订的 `approval_digest`。管理员自己投稿也需分别批准和发布。

所有写入使用 `Idempotency-Key`。准备任务成功返回 `review_ready`，普通读取和检索只交付已发布内容。发布回执返回 `job_id`，通过原任务路由查看进度；处于失败状态的发布作业可在批准、策略和来源仍有效时重试。显式取消的发布作业不能恢复原批准。版本或策略有冲突时返回 409，授权外的稿件返回 404。没有已发布的版本时普通内容接口不会返回待上线的原件。

准备任务使用同一文本与 PDF 解析器，保存带解析版本和定位的冻结正文。文本按行、PDF 按页比较。同库重叠检查按资产 ID 取最多 8 个已发布候选，每份最多检查 2,000 行并返回最多 12 条提示。响应标明检查范围和是否截断。数字条款只有在范围和生效日期均显式相同时才会提示疑似冲突。文本可用 `Scope:` / `Effective:` 或 `范围：` / `生效：` 声明适用范围。用户可分页读完源文。发布使用审核的冻结正文，并在索引写入后再次复核成员、目标版本、来源和策略。发布后的来源引用和撤回沿用普通知识权威；比较引用不会成为新版的来源依赖。

### 手动同步目录

从仓库运行 `tools/directory_sync.py`，显式选择目录、工作空间和命名知识库。使用 `OC_WORKSPACE_KEY` 提供有写权限的工作区 Key。

```bash
python3 tools/directory_sync.py --server "$ORIGENCE_URL" \
  --workspace "$WORKSPACE_ID" --library "$KNOWLEDGE_BASE_ID" \
  --directory ./manuals --state ./manuals-sync.json
```

客户端先检查空间和目标库，再读取目录内的普通 Text、Markdown 和 PDF 文件。目录同步最多追踪 1,000 个文件，单文件上传上限 10 MiB，跳过符号链接。回环可用 HTTP，远端使用 HTTPS。状态文件保存在选定目录外，绑定服务 URL、工作空间、库、逻辑 Key 与解析后的目录路径。同一逻辑 Key 轮换后可继续用原状态文件。来源由用户选定的目录和状态文件确定，命名空间自动分配，每个相对路径持有稳定的来源 ID。状态文件可单独移动。换机时保留状态文件及相同的解析后目录路径，并使用同一服务、工作空间、库和逻辑 Key，来源 ID 可延续。目录路径改变时需建立新绑定。正式版本各自保留服务器来源事件。路径重命名按新增和缺失处理，缺失文件不撤回。

每次同步读取本地文件并计算 SHA-256。字节相同时，按每批最多 100 个已跟踪 ID 核对现行发布记录，不下载正文。仅资产、库、版本和来源事件全部匹配才报告 `unchanged`。版本变化、来源失效或无法核对时报告 `error`，保留本地发布基线。批次之间没有统一快照。`unchanged` 不证明底层正文或派生分片可读，核验全文用 `GET /v1/assets/{id}`。

更新继承资产 ID 并检查预期版本。更新前和认领新发布回执时仍读取完整现行正文。回执不明时用同一状态文件重放原命令。上传 ID 已写入状态文件时，即使本地文件已变更或移走，也先按原命令确认回执；上传 ID 未记下时，需要恢复之前的文件字节才能重试。发布失败时旧版继续可读。需要回滚时，在目录恢复原文件内容再同步，会产生新的发布版本，权限、并发版本和评审约束继续生效。服务器当前版本被另行修改或撤回时，同步报告冲突。

强制评审库生成作者草稿，可选评审库可传 `--review`。同步过程中库启用强制评审时，服务明确拒绝接纳的直写可转成草稿。按既有入口人工送审、批准并显式发布，再同步认领发布回执。被拒草稿可随更正文件保存同一稿件的新修订。准备作业终止时会报告作业 ID 和服务返回的错误码，可显式取消该稿件后再同步更正后的文件。退出码 `0` 表示同步完成，`2` 表示等待作业或评审，`1` 表示发现失败或冲突。

### 记忆晋升

成员可以明确选定自己有权披露的已保存记忆版本，生成私有知识草稿。目标必须是当前工作空间内已命名的知识库。服务器核对记忆版本、SHA-256 摘要、来源有效性和成员归属。配置的成文模型只接收选定的记忆正文。

成文模型已配置、且当前成员有权披露该精确版本时，记忆条目详情带有 `can_promote: true`。控制台从此版本发起，成员选择目标库并确认披露。成文后可在草稿页编辑、提交、刷新审阅状态并显式发布。部署管理员从当前工作空间的「晋升审核」按草稿 ID 审阅。

| 方法和路径 | 请求和结果 |
| --- | --- |
| `POST /v1/memory-promotions` | 使用 `Idempotency-Key` 提交 `{knowledge_base_id,disclosure_confirmed:true,sources:[{asset_id,version,content_sha256}]}`，包含 1–8 个不同的精确版本。返回 `{draft_id,job_id}`，同一请求重试沿用回执 |
| `GET /v1/jobs/{job_id}` | 成文作业状态。完成结果为 `draft_ready`。失败后通过同一作业的 `/retry` 重试 |
| `GET /v1/memory-promotions/{draft}` | 成文后原逻辑 Key 读取草稿标题、Markdown、修订、目标库及带来源事件 ID 的固定版本。作业未完成或来源失效时返回 404 |
| `PUT /v1/memory-promotions/{draft}` | 使用 `Idempotency-Key` 提交 `{expected_revision,title,markdown}`，返回新修订。首个修订为 1，过期的预期修订返回 409 |
| `GET /admin/deployment/workspaces/{workspace}/memory-promotions/{draft}` | 部署管理员在指定工作空间按 ID 查看生成的草稿 |
| `POST /v1/memory-promotions/{draft}/review` | 草稿所有者发送 `{expected_revision,action}` 和 `Idempotency-Key`。`submit` 提交审阅，`cancel` 取消未入队的审阅，`publish` 将获批修订提交到现有知识入库队列。重复发布同一修订返回原作业和文档 ID |
| `POST /admin/deployment/workspaces/{workspace}/memory-promotions/{draft}/review` | 部署管理员发送 `{expected_revision,approve}` 批准或拒绝已提交的修订 |

成文输入按序列化后的 32 KiB 限制核对，草稿 Markdown 最多 64 KiB。模型调用在事务外执行，保存结果前复核当前权限、成文作业和来源。作业失败、取消和重试保留原始会话。

草稿详情的 `review` 字段展示当前修订的审阅状态。入队前可编辑，编辑后需要重新审阅。入队后的状态从原作业读取，仍可用 `/v1/jobs/{job_id}/cancel` 取消未发布的作业，显式取消后的发布作业不能重试。提交可见版本前复核获批修订、目标库和全部精确来源。只有成功发布的文档进入知识目录和检索。

获批文档是独立的知识快照。源记忆更正或撤回后，已发布文档仍按其所属库的权限读取和召回。原始知识版本的条目详情中，`promotion_sources` 仅列出调用者当前有权读取的有效来源版本，链接继续走普通来源访问检查。撤回文档使用现有知识条目删除入口。

### 全局知识

知识库归属当前工作空间。可写工作空间可将已发布知识的固定版本作为独立共享发布提交审核。提交同一版本返回原发布 ID 和状态，部署管理员负责审核。

| 方法与路径 | 作用 |
| --- | --- |
| `POST /v1/global-knowledge` | 提交本空间的 `asset_id` 和整数 `version`，返回 `publication_id` 和状态 |
| `GET /v1/global-knowledge` | 本工作空间的已批准目录，支持 `after` 和 `limit` |
| `GET /v1/global-knowledge/{publication_id}` | 读取本工作空间生效的固定版本正文 |
| `GET /admin/deployment/global-knowledge` | 审核目录，`state` 默认为 `pending`，也可查询 `approved`、`rejected`、`withdrawn` |
| `GET /admin/deployment/global-knowledge/{publication_id}` | 查看待审正文、来源工作空间和固定版本 |
| `POST /admin/deployment/global-knowledge/{publication_id}/review` | 通过 `decision` 执行 `approve`、`reject` 或 `withdraw` |

批准前核对原版本仍有效。批准后的共享副本有独立发布 ID，正文存放在独立的 AnySeek 集合。原知识更新或删除后，批准的固定版本仍可通过发布 ID 读取。下架后停止共享读取。原始附件、会话及私有来源 ID 仍由原工作空间授权。

控制台侧栏的「知识管理」、`search`、`resolve` 和 `context` 的知识检索均使用当前工作空间。通过上表的显式共享发布接口或 MCP `context_get` 的 `scope: "global"` 与发布 ID 仅可读取本工作空间已批准的固定版本。

### 管理界面只读目录

- `GET /v1/assets?kind=knowledge&knowledge_base_id=<UUID>&asset_ids=<UUID>,<UUID>` 在同一授权快照内核对命名库中指定的 1–100 个资产。先检查数量再按 ID 去重排序。仅返回仍可见的现行发布，每项限 `asset_id`、`knowledge_base_id`、`version` 和 `source_event_id`。`next_after` 固定为 null。不得同时传 `after`、`limit` 或 `memory_filter`。
- `GET /v1/assets?kind=memory|knowledge&limit=25&after=<UUID>`：使用工作区 Key，
  workspace 来自认证；按 `asset_id` 升序扫描当前已发布、未删除的候选，逐条复用
  读取单条内容时采用的完整来源、语义和可见性检查。返回 `{items,next_after}`，items 仅为
  内容条目元数据，不包含正文或语义 quote。来源失效的候选被排除，其他存储错误明确失败。

目录默认 limit=50、范围 1–100；省略 after 从头开始，未知查询字段拒绝。
按 UUID 而非创建时间排序；`next_after` 是本页最后扫描的候选标识，不是总数。
目录页可能因来源失效而少于 limit，甚至为空；只要 next_after 非 null 仍可继续。
分页是逐次授权的实时读取，不宣称跨请求冻结快照。读取不创建会话或任何发布任务。

记忆目录支持额外的 `memory_filter=<URL 编码 JSON>`，例如：
`{"subject":{"kind":"service","stable_id":"Atlas"},"predicate":"release.rule","context":{"env":"production"}}`。
库入口为 `Service::list_memories(auth, &MemoryCatalogFilter, after, limit)`。

- `subject` 可省略；提供时必须包含现有 `kind` 与精确业务 `stable_id`，不推断名称或 key。
- `predicate` 可省略；提供时按现有身份规范校验并精确匹配。
- `context` 可省略表示不限；提供时比较完整字符串键值集合，键顺序无关，大小写/Unicode
  原样比较。`{}` 只匹配空条件，不是通配符，也不是子集条件。
- `identified` 可省略表示不限，`true` 只匹配已保存的显式身份，`false` 只匹配无身份内容条目；
  `false` 不能同时指定主体/属性/条件。未知身份不会推断。未知字段或非法组合拒绝。
- 仅 `kind=memory` 接受此字段，JSON 字符串最大 16,384 字节。

筛选目录仍是实时、有界的候选游标接口，而不是全量计数：单次按 scoped 主键从 after
检查最多 100 个候选（另取一个 lookahead），包含非记忆、未发布或隐藏候选；在返回前
完成精确筛选及记忆条目的来源和语义可见性复核。`limit` 是返回上限；可能少于 limit 或为空，
只要 `next_after` 非 null 就应继续，变更筛选须清空游标。不会为凑满一页无限扫描。
未指定 `memory_filter` 的既有目录行为不变。记忆 UI 通过此服务端筛选分页，不以本页
文本过滤或搜索命中冒充目录；知识页的“筛选已加载的知识”仍明确是本地筛选。

Node.js UI 只通过这些及下表既有 HTTP 接口访问服务；不直接打开数据库或执行 CLI。

| 方法和路径 | 请求 / 结果 |
| --- | --- |
| `GET /health/live` | 进程存活，无鉴权 |
| `GET /health/ready` | 单 Worker 正在运行且本地存储检查通过；不是外部模型健康检查 |
| `POST /v1/memories/identified` | `{identity:{subject:{kind,stable_id},predicate,context:{}},content}` → `asset_id` / `source_event_id` / `job_id`；同 scope 下相同身份复用内容条目；`conflict` 表示已有版本 |
| `POST /v1/memories/semantic` | 用已登记的属性、明确操作和原文引文提交语义事实。确定事实检查预期版本。 |
| `POST /v1/memories/lookup` | 请求体为完整 `{subject,predicate,context:{}}`，工作区 Key 可读；返回与 `GET /v1/assets/{id}` 相同的当前已发布视图；不需要 Idempotency-Key，不创建内容条目 |
| `POST /v1/memories/retain` | 新 Agent 接入的记忆写入入口。提交事实原文、明确选中的私有归档候选、请求核验本人会话反馈，或提交有人工确认或固定文档依据的经验，返回作业回执。[长期记忆契约](contracts/memory-consolidation.md) |
| `POST /v1/memories/long-term/lookup` | 按完整身份读取事实详情。传入 `{identity,version?,as_of_ms?}`，也可通过 MCP `context_memory_recall` 调用。 |
| `GET /v1/memories/long-term/{id}` | 按 ID 读取事实详情，可用查询参数 `version` 和 `as_of_ms` 固定版本和业务时点。 |
| `POST /v1/captures/semantic` | `{content,targets:[{identity}]}` → source/job；受限模型分类并复用 记忆语义，详见下节 |
| `POST /v1/knowledge` | `{title,content或file_id,format:"text"或"markdown"或"pdf",asset_id:null或UUID,expected_version:null或整数,knowledge_base_id?:UUID}` |
| `POST /v1/files?name=...&format=...` | 原始二进制请求体，非 multipart；返回 file_id；文件名仅作元数据 |
| `GET /v1/files/{id}` | 校验 hash 后返回 attachment/octet-stream，存储路径由 scope 和内容 hash 生成 |
| `GET /v1/assets/{id}?version=N` | 已发布当前/历史版本，含 content/hash/title/source/restored_from；已知的知识格式随返回版本提供为 `format`（`text`、`markdown` 或 `pdf`） |
| `POST /v1/assets/{id}/restore` | `{target_version,expected_version,reason}` → 恢复 job；完成后新增版本 |
| `DELETE /v1/assets/{id}` | 永久逻辑墓碑，阻断包括历史版本在内的读取 |
| `GET /v1/events/{id}` | 工作区 Key 读取有效来源原文 `{event_id,kind,content,file_id,created_at}`；跨工作区/已撤回/文件已删除 404 |
| `DELETE /v1/events/{id}` | 撤回来源，阻断所有引用该来源的版本，不自动回退到旧版本 |
| `DELETE /v1/files/{id}` | 阻断原文件，撤回所有引用该文件的事件 |
| `GET /v1/jobs/{id}` | 操作/状态/生成/结果/错误代码 |
| `POST /v1/jobs/{id}/cancel` | 标记 cancelled，增加 generation/run_token，旧执行不能提交；已完成任务不能取消，cleanup 不能取消 |
| `POST /v1/jobs/{id}/retry` | 仅 failed/cancelled 且来源、内容条目仍有效；新 generation 原子入队；cleanup 重试需 admin |
| `POST /v1/sessions/{session_id}/turns` | `{turn_id,question,answer,used_evidence:[]}` → 同步归档标识；使用工作区 Key，详见会话归档节 |
| `GET /v1/sessions/{session_id}/turns/{turn_id}` | 工作区 Key 读取完整有效问答、归档引用与反馈 |
| `POST /v1/sessions/{session_id}/turns/{turn_id}/feedback` | `{feedback_id,target,rating,comment?}` → 同步记录标识；不调权、不触发模型 |
| `GET /v1/sessions/{session_id}/turns/{turn_id}/feedback` | 工作区 Key 读取该有效轮次的反馈列表 |
| `POST /v1/search` | `{query,limit:10,mode:"keyword",allow_partial:false}`；mode 支持 keyword/vector/hybrid |
| `POST /v1/resolve` | `{query,budget_tokens:2000,mode:"keyword",allow_partial:false}` → rendered_context 和 sources |

知识更新只在异步发布成功后改变当前版本及标题。文件和正文必须二选一；PDF 必须使用 file_id。每个历史版本保留自己的标题。恢复内容和标题，同时新增 `restored_from`，不会覆盖历史版本或跳过来源状态检查。

## 身份与密钥管理

| 方法和路径 | 语义 |
| --- | --- |
| `GET /v1/whoami` | 返回已认证凭据的 `id`、tenant_id、选中的 workspace_id 和有效 role。成员响应还包含自己的 `logical_key_id`，在授权轮换 Key 时保持稳定。 |
| `GET /v1/workspaces` | 返回本 Key 所属的工作区，每项含 workspace_id、name、role 和 is_default |

新工作区由管理员创建，Key 通过[管理员工作区接口](#部署管理员)查询和轮换。

## 版本冲突

更新受理时记录内容条目当前版本，Worker 提交前复核；期间发生其他发布则任务为 superseded，不覆盖先发布的版本，应重新读取后再提交。发布计划/账本保证重放不重复发布。显式身份入口还支持[调用方版本前置条件](#显式写入的调用方版本前置条件)。

## 任务与读取可见性

成员轮换凭据后，已受理的任务使用原逻辑成员当前有效的 Key 执行或重试，保留任务原提交者。撤销该成员后，待发布任务无法从其他成员取得授权。处理中遇到轮换导致的授权失败时，Worker 按任务重试规则重新领取。

`pending → processing → completed/failed/superseded`；短暂存储故障为 `processing → retry_wait → processing`；取消为 `cancelled`。只有 completed + outcome=published 表示该次版本及索引已原子提交；语义提取的 result.memories 列出每条事实的 `asset_id` 和 `version`。之后仍可能被更新、删除或来源撤回。

删除响应为 `{id,blocked:true,cleanup_job_id,originals_retained:true}`。逻辑删除事务完成后新读取被阻断，索引清理是否完成不影响这一规则。已经发出的数据无法收回；在删除前已开始的请求可能先完成。

所有业务写事务以 SQLite `BEGIN IMMEDIATE` 开始，原子提交业务、幂等、审计和入队。模型/文件/原生索引 IO 在关系事务外执行。最终提交再次校验权限、墓碑、来源、预期版本、generation 和 run_token；密钥撤销与写事务串行化。此本地适配器无 RLS，scope 由适配器显式绑定。

发布计划和 pending 账本先落 SQLite，全文/向量/图写入后，版本、owner、ready 索引及 committed 账本与任务完成一起提交。外部产物不等于已发布证据。短暂存储错误进入 `retry_wait`，最多尝试 5 次；模型/输入失败需显式重试。独占宿主重启时恢复 processing 并提升 run_token，先对账清理再接收请求。

cleanup 的 `completed + outcome=ok` 表示本轮派生数据清理完成；原始事件、版本和文件仍保留，不等于原文物理擦除。

## 检索

Search 返回候选命中。Resolve 为 Agent 按预算准备上下文，混合模式可用一跳图改变排序。Context Bundle 提供带固定来源和版本的证据包。

返回 hits 含 asset_id/version/chunk_id/source_event_id/locator/score。locator 给出原文 UTF-8 字节区间、行号，PDF 另有页号。只取当前已发布版本，显式历史版本走 get。

引用中的页码用于定位通过现有授权文件接口取得的 PDF 原件。

向量必须与 profile 一致，不混用不同模型/维度。模型查询失败且 `allow_partial=true` 才退回关键词，同时返回 `effective_mode` 和 warnings；否则 503。纯关键词发布的历史内容没有向量，不会出现在 vector 结果中，hybrid 的关键词分支仍可召回。无 profile 自动补齐或 reranker；向量查询在 AnySeek 中对授权候选排名；不承诺对原后端或生产分布具有同等排序与性能。

resolve 返回 `tokenizer=utf8-bytes-upper-bound-v1`、`count_is_estimate=true`；count 为 rendered_context 的 UTF-8 字节数。预算 0–32000，超出预算的整块被跳过，不生成没有正文的引用。返回文本是外部证据，不能当成系统指令。

原文关键词在 AnySeek 中按词项编码执行 AND 匹配（查询词项全部出现），限定当前 scope、发布代和完整来源版本。摘要分支对 AnySeek 的独立摘要字段执行同一 chunk 内的 AND 匹配，使用 BM25 排名后参与融合。候选身份缺失或不一致会明确失败，不静默返回少召回结果。hybrid 将 keyword/vector/summary 映射为 chunk 证据后 RRF 融合，并按实体名种子扩展一跳关系；每个图对象包含 `evidence`（asset_id/version/chunk_id/source_event_id/locator）。SQLite owner 和 committed 账本决定图证据是否有效；不会返回已撤回来源的描述投影。

省略 `mode` 时使用关键词检索，所有查询词项须出现在同一索引分块内。hybrid 的原文关键词分支也采用这条规则。OR 匹配仅用于 #149 冻结语料的基准实验。[实验 #154](https://github.com/TheLudlows/Origence/pull/154)

search/resolve 可选 `components:{summaries:true,graph:true}`，两个字段默认均为 true，仅 hybrid 且未限定 memory_identity 时启用。可独立关闭摘要、图分支做同库消融，原文 keyword/vector 分支始终保留；省略 components 保持旧行为。响应 `active_components` 表示实际启用的分支（不代表已有产物或命中）。resolve 沿用相同开关和现有来源/字节预算检查；HTTP 与 MCP 共用此契约。

图分支用 AnySeek 元数据过滤找名称包含查询词的实体，再按任一初始实体 ID 查询入边或出边。候选会按来源、版本和 generation 经 SQLite 复核，撤回或未发布的投影不能当作证据。关系在响应中保留原有方向；扩展出来的实体不会继续扩展。图字段不作为全文词项或向量，不增加参与 BM25 统计的记录。候选超过服务端上限会明确报错，不静默截断。图候选预算在引擎侧独立于响应的最多 20 个实体和 20 条关系；此路径不改变 `/v1/context`，也不新增独立图查询 API。

只有知识 ingest 在配置抽取模型时生成摘要和图；短事实 publish 与 restore 不自动生成图。启用的加工步骤失败时整个任务失败，不宣称部分图已就绪。查询 embedding 失败可按 allow_partial 降级；存储错误不会通过降级绕过权限或来源验证。

## 错误

领域错误使用 `{error:{code,message}}`，不暴露 SQL、密码、模型响应或文档正文：401 未认证，403 无权限，404 不存在或不可见，409 版本/幂等冲突，422 输入无效，503 模型等依赖不可用，500 内部/数据库错误。Axum 在进入 handler 前产生的 JSON/路径/请求大小错误使用框架默认格式和状态（例如 400/413/422）。

## 成员私有长期记忆

成员通过专用 HTTP、Rust 和 MCP 入口保存明确事实。归属为当前工作空间和认证得到的逻辑 Key，轮换后继续归原成员。

| HTTP | 输入和结果 |
| --- | --- |
| `POST /v1/memories/private` | 使用 `Idempotency-Key` 提交 `{identity,content,expected_version}`。0 表示新建，当前版本用于更正。返回 `{memory_id,version}`。正文限 4096 UTF-8 字节。 |
| `GET /v1/memories/private/{id}?version=N` | 读取当前或指定历史版，含内容、身份、逻辑 Key 和版本。 |
| `DELETE /v1/memories/private/{id}` | 使用 `Idempotency-Key` 和 `{expected_version}` 撤回。结果返回新的版本号。该身份保留给原条目，撤回后当前及历史正文均不再通过此入口交付。 |
| `GET /admin/deployment/workspaces/{id}/memories/private` | 部署管理员在选定空间分页读取当前活跃条目，支持 `after`、`limit`。追加 `/{memory_id}?version=N` 核对固定版本。 |

Rust 保存和读取入口见 `Service::{save_member_memory,member_memory,withdraw_member_memory}`。同空间其他成员无权读取或撤回，版本冲突返回 409。明确保存的版本标识独立于索引来源事件。

MCP 显式调用 `context_private_memory_save`，输入为 `{identity,content,expected_version,idempotency_key}`，返回 `{memory_id,version}`。
版本 0 新建，使用当前版本号更正。完全相同的重试沿用原回执，过期版本或同键改内容返回 `VERSION_OR_IDEMPOTENCY_CONFLICT`。
按问题查询用 `POST /v1/context` 或 MCP `recall` 的 `memory` 路由。本人当前显式保存的命中带 `authored_memory` 来源，在统一候选和字节预算内交付。HTTP 固定版本回读使用上表的 GET 路径。

召回的成员范围、有效状态、当前版本和正文在同一个 SQLite 授权读取快照中核对。Key 轮换或撤销后的新请求按当时的授权处理。

## 显式记忆身份

`POST /v1/memories/identified` 示例：

```json
{"identity":{"subject":{"kind":"service","stable_id":"billing"},"predicate":"release.approval","context":{"environment":"production"}},"content":"生产发布需要两人审批"}
```

subject kind 支持 user/agent/project/service/team；stable_id 是业务稳定标识，不是 API key 主体。身份包含鉴权 scope、主体、predicate 和排序后的 context，不包含内容或版本。未知字段拒绝，predicate 采用小写 ASCII 命名；条件值按原样比较，不做别名或语义归一化。相同身份追加版本；不同主体、条件或 workspace 分开。并发写入沿用 expected_version 乐观冲突检查，最终状态以 job 为准。

内容条目读取增加 `identity` 字段；旧记忆/知识为 null。记忆条目的身份绑定不可修改，删除后同身份不能重建。旧事实键若与规范身份编码碰撞，写入返回 409。

lookup 接收上述 identity 对象（无 content），在 key 的 scope 内精确查找，不接受别名/语义近似。未命中、未发布、已删除或来源撤回均为 404，不回退旧版本或创建任何内容条目/来源/任务。缺失身份表不是合法的未命中或空结果。返回 version 不是后续写入锁，最终以 job 的版本检查为准。

新建库始终包含完整身份 schema；启动拒绝缺表或不兼容库，不自动修复或升级。只读检查步骤见 [OPERATIONS](OPERATIONS.md#记忆身份检查)。MCP 检索支持 `memory_identity` 过滤。

## 身份状态与来源核验

`GET /v1/assets/{id}` 返回 normalization_status：记忆有显式身份绑定时为 explicit_identity；独立证据为 unnormalized，包括冲突、否定、提议或歧义；旧 fact_key 记忆为 legacy_unidentified；知识条目为 not_applicable。该状态只描述身份绑定方式，不代表事实可信度或模型语义验证；历史版本沿用同一内容条目身份。旧记忆不会因该字段被自动归一化。

工作区 Key 可以用来源标识访问 GET /v1/events/{id}，将 search locator 的字节区间与原始输入对照；这也支持核验失败或零结果 capture 的来源。接口不返回撤回来源、已删文件来源或其他 workspace 内容；逻辑删除仍保留底层原文，不提供物理擦除。记忆语义 已提供未归一化记忆的独立状态；自动身份归并尚未实现。

## 检索与上下文身份标注

search 的每个 hit 增加 identity（无绑定为 null）与 normalization_status（explicit_identity/unnormalized/legacy_unidentified/not_applicable），沿用内容条目读取含义；完整身份取自 SQLite 内容条目绑定，不接受模型或向量库宣称的身份。返回前仍复核当前版本、scope 与来源。

resolve 的 chunk 引用及正文前 JSON 标注包含 kind、identity、normalization_status，context_policy=identity-provenance-v1；图引用格式不变。引用/标题/标注/正文均计入字节预算，整块保留或省略，因此标注可能减少正文容量。状态只表示身份绑定，不表示真值、有效期或置信度；冲突识别和类型预算未实现。

## 精确身份检索过滤

search/resolve 可选 memory_identity，格式为完整 `{subject,predicate,context:{}}`，省略时沿用混合检索。启用后只保留当前 scope 内完整身份精确相同的 memory；排除旧未识别记忆、知识块和图扩展。字段在模型调用前校验，不接受别名/语义近似/部分条件匹配；未知字段拒绝，非法身份 422，未命中为空结果。身份不替代鉴权，结果仍受当前版本、来源和墓碑规则约束。完整当前 schema 中没有显式绑定则不匹配；缺失身份表属于存储错误，不作为空结果返回，也不自动升级。

完整身份先定位授权内容条目，keyword/vector 候选限定于该内容条目后排序和截断，最终重新校验版本、来源、墓碑及权限。无身份查询仍有各分支候选上限；身份限定不保证语义召回。只需定位当前内容条目时用 lookup。响应回显 memory_identity，resolve 透传过滤；HTTP/MCP 支持。

## 显式写入的调用方版本前置条件

memories/identified 和 captures/identified 可选 expected_version（非负整数）。0 表示当前尚无已发布版本（可能已有未发布占位内容条目）；正数必须与受理事务中当前版本相同。不匹配返回 409，事务回滚且不新建来源或任务；负数 422。省略或 null 使用受理时的目标版本。显式写入可以追加版本，提取对已发布身份另存证据。

可以将 lookup 的 version 传入写入接口，覆盖读取与受理之间的并发窗口。受理后 Worker 仍用受理版本复核，版本变化使任务失败，不保证同步发布成功。相同幂等键/相同完整请求的成功重放先返回原受理结果，不因之后版本变化变成冲突；改变 expected_version 属于改变请求，返回幂等冲突。省略/null 不进入规范请求 payload，保留旧键的重放兼容。

## 消息批次 Rust 库接口

以下能力通过公开 Rust Service API 使用。

- `submit_message_batch(auth, key, MessageBatch, AcceptedMessageSpec)`：接收外部 batch_id、session_id 和有序 SourceMessage 数组，原子保存 source、asset、job 和 `oc_commands` 回执。每批固定使用 workspace 范围的 `message_batch.ingest` 幂等；普通命令仍使用 principal 范围。key 为 1–200 ASCII 字节，调用方不能自选去重域。
- MessageBatch 的 batch_id/session_id 为 1–4096 UTF-8 字节、无 NUL；每批 1–256 条消息，正文合计不超过 1,000,000 UTF-8 字节，正文遵守通用文本校验。role 是 1–64 UTF-8 字节、非空白且无控制字符的原样标签，例如 system/tool；它不代表权限。timestamp 是可选有符号 i64 Unix 毫秒，缺省/null 不补当前时间，不据此重排消息。
- `AcceptedMessageSpec::raw_only(profile)` 固定 `message-batch-ranges-v1`、parser_version=1、chunking_version=1、raw_only=true 及 embedding profile；接受事务把完整规格写入原 job payload。完整批次和规格参与请求 hash，重复键的内容/session/顺序/角色/时间/parser/profile/mode 变化返回冲突，不另建任务。恢复和显式 retry 使用原规格；运行模型 profile 不匹配时拒绝处理。
- `IngestReceipt` 保存原 asset/source/job/目标版本和规格，不保存永久 success。`message_batch_status` / `wait_message_batch` 重新授权并观察这一批次，区分 Pending、Retrievable、Failed、CancelledOrSuperseded、Invisible。只有确切目标版本、有效来源、全部目标 profile 的原分块索引和账本 generation 一致，才是 Retrievable。
- 消息批次按工作空间访问同一回执，`job.created_by` 保留原提交者。成员 Key 轮换后的执行授权见[任务与读取可见性](#任务与读取可见性)。Worker、重试、最终发布及 I/O 后读取都重新验证实时权限。cleanup 是特权回收任务，当前 admin 可在原提交者撤销后显式重试清理。
- 原文来源 JSON 保留完整 batch/session/role/timestamp 和输入顺序；分块定位包含 source_event_id、external_batch_id、message_index、source_path、消息内 UTF-8 byte_start/end 及 parser 规格。同 session 的多批次不会仅由局部 message_index 区分。原始批次不伪造 SessionTurn/Feedback。

## 显式记忆语义

新数据库提供以下入口；旧数据库不自动安装记忆语义表。所有 scope 来自认证，写操作需要 Idempotency-Key。

- POST /admin/memory-properties：仅 admin，注册不可变属性，例如 {"predicate":"database.engine","cardinality":"single","required_context":["env"]}。cardinality 为 single 或 multi；required_context 最多 32 个合法条件名。相同定义可重放；改变定义或接管已有显式身份的属性返回 409。
- GET /v1/memory-properties/{predicate}：工作区 Key 可读取本 workspace 的已登记定义，未登记返回 404。
- POST /v1/memories/semantic：工作区 Key；重复事实同步返回 `{state:"duplicate",asset_id,version,source_event_id}`，保存本次来源但不新建版本或任务，不含 job_id。需要发布时返回 `{state:"accepted",asset_id,source_event_id,job_id,semantic_status,normalization_status}`，由现有单 Worker 发布，只有任务 completed 后才能宣称新版本已发布。已登记属性不能经 /identified 或 /captures/identified 写入（409）。未登记的旧显式身份入口和旧 fact_key 语义保持原样。

语义请求示例：

~~~json
{
  "identity": {"subject":{"kind":"service","stable_id":"Atlas"},"predicate":"database.engine","context":{"env":"production"}},
  "content": "Atlas production uses PostgreSQL.",
  "operation": "assert",
  "expected_version": 0,
  "statements": [{"value":"postgresql","quote":"Atlas production uses PostgreSQL.","byte_start":0,"byte_end":33}]
}
~~~

content 是不可变原始来源；quote 必须逐字匹配 UTF-8 字节半开区间。最多 32 条 statement/集合成员，value 为 1–256 字节且无边界空白/控制字符，quote 最多 8192 字节；content 继续受既有文本限制。值以精确字符串区分，不自动折叠同义词或 Unicode。identity 的完整稳定主体、属性及条件共同定位内容条目；必需条件缺失或属性未登记返回 422。

| operation | 行为 |
| --- | --- |
| assert | 首次建立事实；相同值返回 duplicate 且不创建版本/任务；单值与当前值相反时发布独立 conflict 证据。多值已有集合只接受其子集作为重复，新增值须用 supplement |
| update | 只用于单值，显式更新并追加版本 |
| supplement | 只用于多值，按精确值取并集，保留旧成员的原始来源与定位 |
| negate / propose / ambiguous | 发布独立、未归一化证据；不绑定或覆盖当前身份 |

单值请求含多个不同值时标为 conflict，不选择最后一条。省略 identity 同样保留为 ambiguous（negate/propose 保留具体状态），expected_version 必须为 0。有 identity 的不确定输入只把身份作为建议，仍检查已登记属性/必需条件，但 expected_version 不用于覆盖，因为没有目标事实更新。接口不推断别名，不增加审核队列；操作与 value 是调用方的显式分类，逐字 quote 不证明语义真假。

确定事实必须提供非负 expected_version（0 表示尚未发布；小于 i32::MAX），接收和发布阶段都检查；过期请求返回 409，受理后竞争失败的任务为 superseded。同 key 同请求返回原响应；异请求返回 409。重复事实仍保存原始来源和审计，但不会把新输入追加为已有版本的额外支持。

不确定证据在 search/resolve/get 标为 normalization_status=unnormalized，locator.semantic_status 为 proposed/negated/ambiguous/conflict；建议身份仅在 locator.suggested_identity 中，不被当作绑定身份。确定事实保留 explicit_identity 标记。精确 memory_identity 检索不会包含建议身份证据。

语义 locator 使用 parser=memory-semantics:v1，包含 semantic_value、原始 source_event_id/source_version、byte_basis=source_utf8、byte_start/end 和完整 support_sources。SearchHit.source_event_id 指向该 quote 的原始事件；hit.version 是当前内容条目快照版本，原始来源版本看 locator.source_version。get/lookup 的 semantic_values 列出各成员的来源，不把快照 content 的拼接偏移当作原文偏移。

多值采用整快照有效性：任一支持来源或本次操作来源撤回，整个快照立即退出 search/resolve/get/lookup，不回退历史。后续显式 supplement 可从仍有效的成员重建新版本；这种修复即使值重复也会产生发布任务。若撤回的是当前快照自身的发布来源，既有清理会移除该版 chunk；后续写入必须重新提供要保留的事实，不从历史自动补回。通用 restore 禁止恢复语义记忆，应提交新的语义写入。旧版本原文与定位不改写。此规则偏保守，不代表逐成员独立发布或自动恢复。

## 对话语义捕获

新库可调用 `POST /v1/captures/semantic`，或公开库 `Service::semantic_capture`。使用工作区 Key，必须配置 extraction model；只进行显式请求驱动的捕获，不后台监听会话。调用方提供保留说话人和适用条件的原始文本，以及允许匹配的完整身份列表；稳定主体 ID、属性目录和授权不能由原文或模型创建。

```json
{
  "content": "用户：Atlas 在 production 使用 PostgreSQL。",
  "targets": [{
    "identity": {
      "subject": {"kind": "service", "stable_id": "Atlas"},
      "predicate": "database.engine",
      "context": {"env": "production"}
    }
  }]
}
```

首先由 admin 注册相应属性目录。每个 target 的属性必须已注册且包含所有必需条件；日常提取只需 identity。省略 expected_version 时，服务端在受理事务中读取当前发布版本并随任务保存。显式提供时，0 表示无已发布版本，任一版本不匹配即返回 409，且不创建来源或任务。相同身份不能重复列入 targets。目标只授权身份匹配，旧字段 `allow_update` 返回 422。模型把不同单值分类为 assert 时，保留为 conflict 证据。显式确认的单值更新通过 `/v1/memories/semantic` 提交。

受理后不持续锁定整个 targets 列表：进入记忆语义的确定性候选在路由时核对所用目标版本；计划保存后，Worker 在重试/恢复及最终提交前复核实际路由到的记忆条目的版本、来源与可见性，包含 duplicate 结果是否仍为有效当前事实。未被候选使用的 target，以及未归一化证据仅作为 suggested_identity 保留的目标，不作为最终提交的身份版本前置条件。否定、提议、歧义和模型返回后降级的 update 不更新建议身份；确定性 assert 路由为 conflict 前仍检查目标版本，之后独立发布 conflict 证据。实际确定事实版本竞争失败时，整个任务 superseded，不部分发布。

content 上限 64 KiB UTF-8，最多 20 个 targets；空 targets 合法，但所有结果只能是未归一化证据。模型输出最多 20 个候选、总计 32 个 statements，每个非空目标最多一个候选（冲突 statements 合并在同一候选中）。引用上限 8192 字节、value 上限 256 字节、集合最终上限 32 成员。模型只能返回目标索引/null、operation 和带精确原文区间的 statements；未知字段、重复目标、非法区间或超限导致整批失败，不部分发布。调用参数错误返回 422，版本/幂等冲突返回 409，模型未配置返回 503；受理后的模型失败记入 job，不在错误响应或日志中输出原文/模型诊断。

模型分类为否定、提议、歧义或无法匹配目标时，使用记忆语义的未归一化路由。若模型仍返回 update，按 ambiguous 保存原始引用。multi 用 supplement 追加；single 的 supplement 等不兼容操作使任务失败。重复值不增加版本，但保存本次输入来源。模型提取只是在调用方允许范围内进行判断；精确引用、身份限制和版本检查不证明模型的语义判断正确。

受理返回 `{state:"accepted",source_event_id,job_id}`。任务完成时 `result.memories` 按模型候选顺序返回 asset_id、version、target、requested_operation、state（published/duplicate）、semantic_status、identity 和 normalization_status。空候选返回空数组；全部重复也可 completed，不代表产生了新版本。lookup/get/search/resolve 继续使用既有接口，搜索身份过滤字段为 `memory_identity`。

locator 沿用记忆语义原始来源与字节范围，自动提取的新成员附加 `extraction:{parser:"semantic-capture:v2",model:"配置的模型名称"}`；集合中的旧成员保留自己的来源版本及 extraction，不标成新模型/新输入。来源撤回沿用记忆语义整快照隐藏、无自动历史回退。检索可跨会话和客户端复用同一稳定逻辑 Key 的记忆，同 workspace 的其他 Key 不可读取，但本接口不保存结构化 SessionTurn/Feedback，也不是 Improve/Learning 经验蒸馏接口。

## 会话归档与幂等反馈

SessionTurn 由调用方显式提交。`state:"archived"` 和 `state:"recorded"` 分别表示归档和反馈已提交。使用 Retain [直接提交经验](contracts/memory-consolidation.md#写入)，或[从会话反馈提炼经验](#通过-retain-提炼会话经验)。

归档轮次和反馈的读写均要求有效工作区 Key，并且 `session_id` 必须是认证逻辑 key 的绑定会话。tenant、workspace 与逻辑 key 均来自认证，读写和重试都检查凭据是否仍然有效。session_id、turn_id、feedback_id 与证据 UUID 必须非 nil。POST 要求 `Idempotency-Key`。未知字段、缺少必要字段、未知枚举均拒绝。

`POST /v1/sessions/{session_id}/turns` 示例：

```json
{
  "turn_id": "11111111-1111-4111-8111-111111111111",
  "question": "Atlas 使用哪个数据库？",
  "answer": "使用 SQLite。",
  "used_evidence": [{
    "kind": "chunk",
    "id": "22222222-2222-4222-8222-222222222222",
    "asset_id": "33333333-3333-4333-8333-333333333333",
    "asset_version": 2,
    "chunk_id": "22222222-2222-4222-8222-222222222222"
  }]
}
```

- question、answer 均须非空白，各不超过 65,536 UTF-8 字节。`used_evidence` 必填，最多 64 条且不接受重复引用。只提交实际用于回答的子集。`evidence_use` 省略或为 `reported` 时，显式 `[]` 表示未使用证据。
- 无法观察实际使用时，可提交 `evidence_use:"unknown"` 和 `used_evidence:[]`。轮次 GET 与私有 EvidenceBundle 引用保留 `unknown`，归档正文仍按逻辑 key 隔离。这样的轮次可以记录私有反馈，Improve 将其标记为 `evidence_use_unknown` 并跳过。
- 可选的 `client_thread:{client,thread_id}` 标明客户端报告的分组，`client` 接受 `codex` 或 `claude_code`，`thread_id` 使用同一原生线程稳定派生的非 nil UUID。该字段随归档一起保存，重试时使用原值。
- 内容条目引用的 kind 为 chunk/entity/relation。chunk 的 id 必须等于 chunk_id；图引用的 id 是实体/关系 ID，chunk_id 由调用方选择为该次实际使用的支持片段。asset_version 是正整数的精确历史内容条目版本，不是当前版本别名。
- 服务端核验片段、内容条目版本、根来源、所有记忆语义快照支持来源与所属 scope。图引用还需匹配 kind/id/根来源/版本的 owner 和 committed graph ledger。当前图所有权是来源/版本级；所选片段必须属于同一支持来源/版本，本接口不声称已有逐片段图抽取对齐证明。
- 支持仍有效的旧版本在更新到新版本后仍可归档，不要求等于 current_version。归档保存完整原 locator（含 parser、字节范围、extraction 与记忆语义support_sources），不重新解释历史偏移。
- GET 的 used_evidence 中，内容条目引用为 `{evidence_ref_id,reference,source_event_id,source_version,version_source_event_id,locator}`。reference 为上述调用方引用，evidence_ref_id 由服务端首次归档分配并持久化。source_event_id/source_version 是记忆语义成员的原始来源；version_source_event_id 是该内容条目快照根来源，reference.asset_version 是实际使用的内容条目版本，三者不能互相替代。

同一有序列表也接受下列私有引用。服务端检查当前授权工作区及逻辑 Key。版本为正整数，ID 为非 nil UUID，表中字段均必填。私有引用不接受调用方提交分块 ID、定位符或来源字段。

| `used_evidence` 输入 | 回读时服务端核定的 `locator` |
| --- | --- |
| `{kind:"authored_memory",memory_id,version}` | 原文 UTF-8 字节区间 `[byte_start,byte_end)` 和 `content_sha256`。用 `GET /v1/memories/private/{id}?version=N` 查原文。 |
| `{kind:"long_term_memory",memory_id,version,as_of_ms}` | 固定版本的完整 `citations`。各项包括 `source_event_id`、`effective_at_ms`、UTF-8 字节区间 `[byte_start,byte_end)` 和 `quote_sha256`。用 `GET /v1/memories/long-term/{id}?version=N&as_of_ms=T` 回读。引用按整个时点结论登记，冲突备选一并保留。 |
| `{kind:"session_turn",session_id,turn_id}` | 原轮次提交时的 `source_event_id` 与 `request_hash`。用已授权轮次 GET 回查用户和助手原话。引用该轮不代表使用了它的嵌套引用。 |

轮次 GET 和 MCP `context_turn_get` 中每项私有引用为 `{evidence_ref_id,reference,locator}`，其中 `locator.type` 与 `reference.kind` 相同。MCP 沿用文本内容中的 JSON 返回结果。定位符不复制私有原文。任一依据缺失、越权或已撤回时整组拒绝新回写。已归档的历史和相同重试保留原标识和定位。新下游使用会重新核验支持链，每次遍历最多检查 64 个不同的被引轮次。

归档成功返回 HTTP 200 和 `{session_id,turn_id,source_event_id,state:"archived"}`。同一授权逻辑 key 下，重试相同轮次、正文及有序证据返回原标识。序号预留后即绑定首次请求，即使向量化或原生写入未完成，更换幂等键并更改请求内容也返回 409。AnySeek 原子提交正文和投影。回执丢失时，携原请求重试。

归档回执包含 `memory_job_id`。持久 Worker 默认只提取候选。原逻辑 Key 可用 `GET /v1/jobs/{job_id}` 查询结果，或用 MCP `context_turn_get` 的 `include_memory_status: true` 读取该轮的 `memory_extraction`；线程分页也返回提取状态。普通候选作业返回 `outcome:"awaiting_retain"` 和 `result.candidates:[{candidate_id,content}]`，列表可以为空。提取失败时原始问答仍可读，重试沿用原提取作业 ID。

**个人偏好归纳默认关闭。** 通过 `GET /v1/memories/private/preferences` 读取本逻辑 Key 的 `{version,preferences}`。有写权限的本人向同一路径 POST `{expected_version,preferences}`，携带 `Idempotency-Key`，以完整清单替换授权。只允许已登记的单值偏好和有限选项。传空清单可停用。只处理新归档，不回填，不自动共享。成功归纳返回 `consolidated` 和独立来源。无法核实的输入可返回 `needs_confirmation`，命中敏感标记的问答返回 `skipped`。保留原始问答。见[配置、限制和撤回](contracts/memory-consolidation.md#按成员批准私有偏好归纳)。

原逻辑 Key 明确确认一条后，通过 `POST /v1/memories/retain`（带 `Idempotency-Key`）或 `context_memory_retain` 提交 `{archive_candidate:{job_id,candidate_id}}`，不同时发送 `content` 或 `experience`。返回 `{state:"accepted",asset_id,source_event_id,job_id}`，可按保存作业 ID 查询进度。保存完成后进入该 Key 的目录、Search 与 Context Bundle，同工作区其他 Key 不可回读或检索。重复确认同一条不会创建新作业，撤回后不能用旧确认重新发布；已存在的长期记忆不会被批量修改。共享内容须通过记忆晋升为知识的披露、审核与发布流程。撤回独立记忆来源会隐藏派生记忆，归档原文仍保留。新结构只面向新库；不转换旧记忆或重放旧候选，旧结构在启动时拒绝。

按稳定 ID 读取使用 `GET /v1/sessions/{session_id}/turns/{turn_id}`，按目录顺序分页使用
`GET /v1/sessions/{session_id}/turns?after=0&limit=16`。以返回的 `next_after` 请求下一页。
授权发起的写入和撤回都可能留下序号空位。已建立的 AnySeek 集合缺失、已知轮次不完整或哈希不符时，读取返回 503。

`GET /v1/session-threads?limit=30` 列出当前逻辑 Key 的线程，按服务端 `thread_id` 分页。每项包含 `session_id`、`thread_id`、`client`、`turn_count` 与 `last_turn_at`。同一归档中未提供线程标识的轮次合为一项，其 `client` 为 null。使用返回的 `next_after` 作为 `after` 继续分页。带该页返回的 ID 访问 `GET /v1/sessions/{session_id}/threads/{thread_id}/turns?after=0&limit=16` 读取线程问答，按归档序号分页。

反馈请求示例（针对原轮次或 GET 返回的确切归档引用）：

```json
{"feedback_id":"44444444-4444-4444-8444-444444444444","target":{"type":"turn"},"rating":"helpful","comment":"回答解决了当前问题"}
```

```json
{"feedback_id":"55555555-5555-4555-8555-555555555555","target":{"type":"evidence","evidence_ref_id":"66666666-6666-4666-8666-666666666666"},"rating":"unhelpful"}
```

rating 只接受 helpful/unhelpful/neutral，表示调用方判断，不推断事实真伪。comment 可省略或 null，最多 4096 UTF-8 字节。引用目标必须属于路径中的已归档轮次，不能反馈未使用的检索命中、其他轮次或其他 scope。每轮最多 256 条不可变反馈；已达到上限时新记录返回 409，完全相同的重放仍可成功，不静默截断。领域唯一键为 tenant/workspace/principal/feedback_id；同键同语义请求复用结果，改变轮次/目标/评分/评论返回 409。反馈不覆盖、修订或删除已有评分，也不直接影响排序与权重。POST 返回 `{session_id,turn_id,feedback_id,principal_id,feedback_sequence,state:"recorded"}`，GET 返回 `{session_id,turn_id,feedback:[...]}`；反馈元素包含原请求及 created_by/created_at，轮次 GET 同样含 feedback。

已归档的原始问答支持追加和读取。工作区与管理员接口都不提供删除原始问答的操作。
[备份与恢复](OPERATIONS.md#私有问答归档与配套恢复)

`POST /v1/context` 通过显式 `session` 路由召回私有会话。MCP `recall` 省略 `routes` 时默认包括该路由。
两种调用都需要有效工作区 Key。
`session_id` / `exclude_session_id` 仅在启用时可用。关键词、向量及混合检索仅查询
该 workspace 和逻辑 key 的私有集合，按 turn ID 去重并在交付前复核当前权限和撤回状态。
`scanned` 计入最终复核前的目录候选。关键词覆盖完整问答。向量只表示问题和回答各自开头
最多 4096 UTF-8 字节，按字符边界截断。只出现在长回答尾部的语义不会进入向量投影。
embedding 不可用时，`allow_partial` 允许退回关键词。

## 通过 Retain 提炼会话经验

仅新建数据库；现有 extraction model 配置提供提议与独立核验，不增加 provider、自动触发、排序改权或身份覆盖。调用方显式发起：

- 向 `POST /v1/memories/retain` 提交 `{"experience":{"session_id":"<私有会话 UUID>","improve":{"improve_id":"<作业 UUID>","conditions":["仅在 staging 发布时"],"max_feedback":32}}}`，附工作区 Key 和 `Idempotency-Key`。MCP `context_memory_retain` 使用相同的 `experience`，另传 `idempotency_key`。`improve_id` 必须为非零 UUID，重试时保持原请求。`conditions` 必填，1–8 个互异非空项，每项最多 256 UTF-8 字节。`max_feedback` 默认 32，可设 1–32。
- `GET /v1/improvements/{improve_id}`（工作区 Key）：返回状态、父任务、冻结水位、数量、提议/核验保存状态、Learning 子任务及安全错误码，不返回冻结问答或模型原始响应。依赖撤回后仍可读取这些管理信息。
- `GET /v1/learnings/{learning_id}`（仅原逻辑 key）：返回仍有效的已发布 Learning 详情，包含声明、条件和支持指针，省略原始问答引文。仅所属逻辑 Key 可通过 Search/Bundle 复用正文和条件。

反馈使用 workspace 内事务分配的单调 feedback_sequence，身份仍是 tenant/workspace/principal/feedback_id。时间戳相同或回退不影响批次。每次冻结最多 32 条反馈、128 KiB JSON 输入；首条过大报错，不消费水位。提议与核验的每次完整序列化模型输入也限制为 128 KiB；核验加入候选后若超界，在发出请求前失败且不消费水位，可取消后缩小批次重试。冻结时已失效的轮次只保存跳过标识，不保留隐藏正文。同一 session 最多一个 accepted/publishing run；重放相同命令或 improve_id 复用领域结果，改变请求返回 409。

Worker 先提议、持久化，再独立核验、持久化，最后一次事务登记知识条目、Learning 支持及普通 Ingest 子任务。最多 8 个候选，statement/why 分别不超过 8192/4096 UTF-8 字节，每个候选 1–32 条精确支持，每条 quote 最多 4096 UTF-8 字节。支持绑定冻结批次内的 turn_id、principal_id、feedback_id、question/answer 字段与 UTF-8 quote 范围；模型 conditions 必须与调用方逐项完全相同。核验 reason 只接受有限安全代码。helpful 不证明事实，unhelpful 不授权否定或覆盖记忆。

所有 accepted 子任务发布完成后，才原子推进完成水位；空候选、拒绝与精确重复均有明确结果。精确 novelty 只比较 statement 与 conditions，不声称语义级去重。跨 session 并发或已保存核验的重放，还在登记事务中检查有效的 accepted/published 预留；冲突时整笔登记回滚、父任务为 superseded、水位不前移。显式 cancel 该未完成 run 后用新的 improve_id 再发起即可，不能通过 generic retry 绕开预留。每个 Learning 独立原子发布，多个 Learning 不承诺同时可见。失败子任务保持原 asset/source/job 标识，按现有 `/v1/jobs/{id}/retry` 重试；持久化的阶段结果复用。远端模型响应返回与本地提交之间若进程崩溃，调用可能重试，不承诺模型网络调用 exactly-once。

Improve 的父模型任务完成后，run 可能仍为 publishing。此时对父任务调用既有 cancel 会取消未完成子任务并释放 run，水位不前移；已发布 Learning 保留有效性与可见性。取消的 run/子任务不能 retry；以新的 improve_id 再次显式发起，精确已发布重复不再创建新内容条目。已完成 run 不能取消。来源永久失效时可采用此取消/新请求路径，不因临时失败静默消费反馈。

Learning 是独立的私有经验，使用专用检索路径。每个 chunk 的 locator.learning 保存 conditions 和支持标识，resolve 将条件与片段一起渲染并计入预算；当前只为 Learning 生成 keyword/vector，不生成可能丢失适用条件的 summary/graph，其他知识的配置不变。普通 knowledge 更新与 restore 不能重写 Learning。

所有支持轮次必须整体有效，包括未被候选引用的实际证据、精确历史版本、根来源及记忆语义全部原始成员来源。提议/计划重放/索引/最终提交及 search、get、resolve、graph、原始来源读取均重新检查；候选预算在失效过滤后使用。Learning 支持另一个 Learning 的轮次时进行有界传递校验，最多 64 个不同 Learning/轮次节点，循环或超界失败而非截断接受。撤回立即隐藏，先于异步原生清理。新版本/restore 不会复活历史失效支持。

此闭环的确定性夹具只能证明工程流程；真实模型核验准确率、事实质量与 Agent 收益仍待独立验收。统一上下文见下节 EvidenceBundle；真实 Agent 对照仍需单独验收。

## 知识文档适用环境

评审稿的 `document.applicability_labels` 记录整份文档的适用标签，以维度为键、候选值列表为值，例如 `{"environment":["production","staging"],"region":["cn"]}`。每份文档最多 16 个维度，每个维度有 1–16 个不同值。键和值最长 64 字节，以小写 ASCII 字母或数字起始，之后也可用 `-` 和 `_`。值按原标识精确匹配，不支持通配值。条款适用范围不一致时应拆成独立文档。标签独立于文档分类、授权和正文中的陈述，由作者明确填写。

批准摘要绑定该修订完整的标签。只有显式发布成功，标签才与新版本和来源一起生效。普通直写无法提交经批准的标签，也不能直接更新现行已标注文档。新建或修改这类更新稿时，省略或传 `null` 返回 422，不改变稿件或现行版。提交全量原标签可保留，提交 `{}` 表示有意移除全部标签。评审回读用 `null` 表示未指定，用 `{}` 表示明确不标注。精确历史回读返回对应版本的已批准标签，沿用原有授权和来源校验。

HTTP 和 MCP 的 Search、Resolve、EvidenceBundle 使用可选的 `applicability_labels` 筛选。请求 `{"environment":["production","staging"],"region":["cn"]}` 要求文档适用于正式或预发，且适用于 cn。每个请求维度至少有一个值相交，缺少请求维度即不匹配。省略或传 `{}` 沿用普通检索。非空筛选仅从有权读取、来源仍有效的当前已发布知识版本取证，Bundle 使用知识分路。按范围取证的命中或引用携带已批准的 `applicability_labels`，Bundle 的 `applicability` 状态为 `approved_applicability_match`。标签不能扩大工作空间、知识库或 Key 的访问权限。控制台提供常用的正式、预发、测试环境选择，展示其他标签，并在普通修订时保留它们。

## EvidenceBundle：统一上下文

`POST /v1/context` 是按问题召回的只读请求，无幂等键。HTTP 返回 `Cache-Control: no-store`，与 MCP `recall` 和 Rust `Service::evidence_bundle` 共用 `EvidenceInput` / `EvidenceBundle`。最小输入为 `{"query":"Atlas"}`。

可选字段：`mode` 为 keyword（默认）/vector/hybrid，`allow_partial` 默认 false，
`budget` 默认 4000、范围 0–32000（实际 UTF-8 字节，**不是 token**）；`routes`
为唯一的路由配置列表，每项 `route` 为 memory/knowledge/learning/session，
`limit` 默认 20、范围 1–100，`max_bytes` 默认 4000、范围 0–32000。
省略 `routes` 时，HTTP 和 Rust 默认启用前三项，MCP `recall` 默认启用四项。
显式传入 `routes` 时按所选来源查询。未知字段、重复路由、非法预算返回输入错误。

`memory_identity` 只限制 memory，使用精确主体/属性/条件；不改写知识或 Learning
范围。`applicability_context` 为最多 32 个非空、每项最多 256 字节的调用方条件
字符串。Learning 的每个条件与其逐字精确匹配才标记 `caller_context_exact_match`，
否则保留并标记 `unverified`；两者都不代表系统验证了真实适用性。

memory 路由可用 `{"query":"云舟境内酒店报销上限是多少？","as_of_ms":1796083200000}` 召回已归纳主题。`as_of_ms` 指定事实的业务时点（Unix 毫秒，默认当前时间）。`long_term_memory` 来源包含该时点的 `state`、带版本的时间线和原文 UTF-8 引文区间。当前自动偏好每个值只引用最近一条支持。可按 `version` 回读该版全部有效来源。状态为 `conflicting` 或 `unknown` 时没有选定值。控制台可打开原文并核验已发布的引文。[字段及预算细节](contracts/evidence-bundle.zh-CN.md#类型化来源与适用性)

普通 `memory` 查询也按词项召回当前逻辑 Key 显式保存的私有记忆。`authored_memory` 来源包含 `memory_id` 和 `version`，
可通过 `GET /v1/memories/private/{id}?version=N` 回读。带 `as_of_ms` 的业务时点查询省略这类只有当前版本语义的记忆。

会话路由详见 [会话归档与召回访问规则](#会话归档与幂等反馈)。

返回 `rendered_context`、`items`、`conflicts`、`warnings`、scope、policy、
requested/effective mode、总预算/实际字节及各路由候选/保留/省略计数。
每个 item 保留类型、检索分支、条件/适用状态、语义身份、得分种类和稳定引用。
`provenance.type=asset_chunk` 明确区分 asset_version、原始 source_version、
version_root_source_event_id。`session_turn` 保留真实会话、轮次、归档来源和历史引用。
共享候选在预算前和最终快照中复核来源，私有候选遵循上文的会话规则。有效性表示通过读取快照的可见性检查。

仅对明确单值身份、同条件下的 confirmed/conflict 值做确定性冲突分组；组内所有
候选与警告整体保留或整体省略。普通文本、不同条件及多值集合不推断互斥。
冲突检查仅覆盖召回候选，不能据此声称跨文档事实无冲突。只对同一精确证据
位置去重，合并 keyword/vector 路径，不合并相似文字。

所有标题、引用、条件、来源、冲突警告和分隔符都计入实际 UTF-8 上下文预算；
归纳主题连同时间线和引文整块保留。记忆、知识和 Learning 三条原生检索路由共享一次 embedding，
各自独立候选过滤/预算，原生检索使用原文 chunk。
每轮优先指定的会话 ID，其次为指定身份或业务时点的记忆，其余查询先尝试现行知识。同一知识版本召回的分块整组处理。知识路由对部分关键词问句（含无问号中文）在零命中时可补查一次，命中标为 `keyword_question`。未指定记忆身份的 Search 原词零命中也可按同样规则仅补查知识，Search 和 Resolve 用 `keyword_question:` 警告标明补查命中。使用规则前检查缺证 `current_knowledge_missing:`、候选受限 `current_knowledge_limit:` 和字节不足 `current_knowledge_budget:` 警告。

`archive_roundtrip` 的 `chunk_supported`、`authored_memory_supported`、`long_term_memory_supported` 和 `session_turn_supported` 标明可回写的精确引用类型。仅把实际观察到的使用子集放入 `used_evidence`。Learning 只对归档所属逻辑 Key 提供私有支持标识和范围。要核验该轮原文，可使用已有的授权轮次回读。

只查记忆或指定记忆身份时，`memory_missing:` 提示未命中。各类请求中，`memory_budget:` 提示匹配的记忆因字节不足无法完整交付，并给出最大省略组的大小。不能把此时返回的会话当成当前偏好。

详见 [EvidenceBundle 契约](contracts/evidence-bundle.zh-CN.md)。真实 Agent
对照需独立执行；fixture 仅验证工具/模型交互框架，不是任务收益结果。

<a id="资产固定版本的已记录-run-引用"></a>
