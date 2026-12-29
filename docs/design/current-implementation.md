# Origence · 当前平台设计

**简体中文** · [English](current-implementation.en.md)

产品与存储边界复核基线为 [main `884e078`](https://github.com/TheLudlows/Origence/tree/884e0786ee980ccc33dccf5c38368669b2626ecb)（2026-12-29 复核）。接口见 [API](../API.md)，运行与恢复见
[OPERATIONS](../OPERATIONS.md)，进度见 [STATUS](../STATUS.md)，验收见 [VALIDATION](../VALIDATION.md)。
A1–A6 编号与显式锚点保留，供代码中的设计引用使用；旧方案可从 Git 历史查阅。
首版目标与验收合同见[架构规划](agent-data-foundation.md)。

## 1. 产品边界

Origence 是面向智能体的统一数据底座，涵盖记忆、知识、Skill 和私有会话。当前提供记忆与知识的写入和检索、Skill 候选与审批发布，以及上下文组装和显式会话学习。

- Origence 负责保存、授权交付和追溯数据。Claude Code 与 Codex 负责推理、编排、加载 Skill 及执行工具。Origence 可为数据处理调用配置好的模型，并记录显式提交的会话轮次。客户端管理原生聊天、工具进程和工作现场。Skill 发布后，工具调用仍由执行端鉴权。
- 新部署可用同一把工作空间 Key 登录控制台和连接 Agent。问答、反馈、记忆与经验按稳定逻辑 Key 隔离，轮换后保留归属；同 Key 可跨客户端复用，其他 Key 即使属于同一工作区也不可读取。部署管理员保留检查权限。成员与管理员的读写授权见 [API](../API.md#角色)。
- 会话归档后，持久 Worker 自动提取候选；该 Key 明确确认后才保存为私有记忆。记忆目录、精确回读、Search 和 Context Bundle 检查同一归属；结构化记忆的身份槽也按 Key 分开。内部索引提交不代表工作区共享。只有从选定记忆晋升为知识时，才经过披露确认、草稿审阅和显式发布，发布后的知识供工作区复用。全局知识仍使用独立审核发布。
- 首版试点使用 Claude Code 和 Codex。Origence 提供私有会话归档、精确引用与来源核对。真实任务效果与独立签认按试点验收。[STATUS](../STATUS.md) · [P0 试点 #91](https://github.com/TheLudlows/Origence/issues/91)

## 2. 当前架构

```mermaid
flowchart TD
    C[Claude Code / Codex] --> M[Streamable HTTP MCP]
    M --> H[Origence HTTP host]
    H --> S[Service authentication, scope, use cases, and evidence]
    S --> A[SQLite authority, jobs, and publication ledger]
    S --> K[Skill candidates, selected review packages, approval, and publication]
    K --> A
    K --> E[Explicit package export]
    E --> C
    W[Single Worker] --> A
    W --> B[Blob original files]
    W --> R[RetrievalStore]
    S --> R
    R --> F[AnySeek shared text, private turn bodies, and retrieval]
    W --> P[Configured models and parsers]
```

HTTP 与单 Worker 共享一个 `StorageEngine`。SQLite 持有数据目录的独占 OS 锁。客户端 MCP 直连宿主的 `/mcp`，Node.js 管理界面通过 HTTP 访问服务，离线 CLI 要求独占打开。Origence 可用 Rust SDK 在进程内打开 AnySeek，也可通过 HTTP 连接独立服务。独立服务的凭据由 Origence 持有。[运行与部署](../OPERATIONS.md#anyseek-全文与向量)

<a id="a1-资产来源与发布"></a>
## A1. 内容、来源与发布

Source event/原始 Blob、内容条目及其版本、chunk、summary、图对象、SessionTurn 和 Learning
分别管理生命周期。原始输入、历史版本、不可变 locator 与 parser 标记保留；索引不是来源权威。
业务版本、来源版本、索引 generation 与 AnySeek Record/group 技术版本分开处理。
显式输入与受控提取复用同一发布路径；重复命令幂等，未知结果不能靠新 ID 猜测补写。

<a id="storage-design"></a>
## A2. 存储、隔离与一致性

### A2.1 存储归属

| 组件 | 当前职责 | 实现 |
| --- | --- | --- |
| SQLite | 权限、来源、版本与发布账本、持久任务、版本化长期事实、会话序号分配与请求幂等、反馈实际引用的证据、Skill 记录和包 | `context.db` |
| AnySeek 共享集合 | 已发布的分块正文、摘要及全文、向量和一跳图索引 | 按租户与 workspace 路由 |
| AnySeek 全局集合 | 全局发布的固定版本、分块和关键词索引 | 保留给全局发布的独立作用域 |
| AnySeek 私有集合 | 完整原始问答、轮次顺序、来源引用和哈希，以及关键词和向量投影 | 按租户、workspace 和逻辑 key 路由 |
| BlobStore | 上传原件的字节 | 以 scope/hash 定位的本地目录 |

Origence 负责判定权限、来源和可见状态。AnySeek 同时持久化正文并提供候选，归档与发布正文的恢复需要配套 AnySeek 数据。

<a id="storage-interfaces"></a>
### A2.2 接口边界

关闭默认特性后，核心库不依赖 SQLite。纯数据契约、解析、模型、Blob 与 AnySeek 远端客户端可独立使用。`sqlite` 提供权威事务适配器，`host` 提供完整宿主。关闭默认特性后只启用 `host`，宿主连接独立 AnySeek。默认 `embedded-anyseek` 在宿主构建中增加本地 SDK。服务端仍必须持久化并核验权限、正文/版本、来源、幂等和恢复状态。空读集合不触碰不参与本次判断的表，初始化与显式检查负责验证完整结构。

`StorageEngine` 是组装结构，持有 `RelationalStore`、`JobQueue`、`VectorStore`、
和 `BlobStore`。当前 `Service` 仍具体绑定 `LocalEngine`/SQLite 事务，
并非任意数据库的通用运行时。`VectorStore` 暂同时承载全文接口，`RetrievalStore` 完成委派。
存储 SQL 留在适配器；所有业务事务携带 scope。模型、文件与远端索引 IO 在事务外执行。
业务、幂等、审计和入队同事务提交，JobQueue 消费者不在另一连接补登记任务。
不存在旧设计中的存储 capability flags；`KeyCapabilities` 是授权能力，含义不同。

<a id="storage-initialization"></a>
### A2.3 初始化生命周期

启动顺序为独占打开并核验 SQLite、检查后端绑定、在本地打开 AnySeek Catalog 或验证远端服务凭据、持久化路由绑定、装配并检查投影和 Blob、检查已提交 workspace 集合、恢复作业并清理孤儿，随后开放服务。正常启动要求兼容结构，不自动升级、转换数据或重建丢失的集合。私有归档的停机验证见[配套备份恢复](../OPERATIONS.md#私有问答归档与配套恢复)。

AnySeek 首次选择仅允许无已发布全文且未绑定的目录。成功初始化后，在
`full-text-backend.json` 的 `origence-content-backend-v2` 格式保存格式、endpoint、tenant/workspace 路由规则和模型 profile/维度，排除 API key。
首次使用集合时先持久化分析摘要，再允许发布；无已发布全文时才允许摘要尚未初始化。
在 authority 独占锁下有界读取，暂存文件同步后原子发布；Unix 额外同步父目录。
后续目标或模型配置不匹配、绑定损坏均在远端 IO 前拒绝。
同 endpoint/路由/模型下轮换服务凭据不修改绑定。数据请求从已鉴权 Scope 派生 tenant UUID 命名空间
与 `ws_<workspace UUID 无连字符>` 集合；首次使用自动创建固定 schema，重开严格检查已有发布的集合，丢失不重建。
普通进程重开与任意断电保证分别验收，暂存残片不作为有效绑定。

<a id="storage-scope"></a>
### A2.4 作用域与检索可见性

scope 来自认证，不接受模型指定。完整身份/当前版本/来源/owner 先限定候选，
原生检索在 top-k 前过滤；返回前在新的授权事务内复核，提交再次检查权限。
Origence 在 AnySeek 的租户命名空间和元数据过滤之外，继续复核 Key、会话、权限与工作空间范围。
已撤回来源和墓碑在权威提交后退出后续读取，不等待投影物理清理；历史读取仍检查来源。

命名知识库和文档的固定归属由 SQLite 按工作空间保存。限定库的请求先检查库归属，
再由权威适配器筛出候选 ID，沿用原工作空间 AnySeek 集合进行评分。返回前在最终授权事务中复核库归属。
Search 和 Resolve 的限定库请求关闭工作空间级图扩展。Context Bundle 仅限定知识路由。[工作空间知识库 API](../API.md#工作空间知识库)

Origence 对 AnySeek 中的全部授权候选分批核对缺失、重复、来源和发布代次。一次搜索的摘要和正文评分共用候选预检。工作区、发布代次、候选 ID 和来源版本完全一致时，向量评分可共用同一身份核验，向量 profile 和维度仍单独校验。各评分分支独立运行。
元数据或存储错误明确失败。单个排序命中已核验发布身份时，以及不可变全局发布只有一个分块时，可按 AnySeek 记录 ID 读取。多分块和没有精确代次的引用使用作用域内的批量读取。Origence 核验正文哈希和定位，AnySeek I/O 后再复核授权和可见性。

<a id="storage-queue"></a>
### A2.5 单 Worker 与恢复

领取任务携带 creator、scope、generation、run_token。模型/解析/外部索引后，最终事务
复核 creator 权限、取消、来源、当前内容条目版本与运行身份。显式取消阻断迟到发布，
不保证立即停止 blocking 解析或已发出的远端写入。
原队列管理有上限的持久重试；数据库/内部故障及显式临时依赖错误可重试，
模型与配置错误保持原分类。源码中的 `spawn_blocking` 不构成第二个业务 Worker。

<a id="storage-consistency"></a>
### A2.6 跨存储发布与清理

1. 权威事务保存发布计划、pending 账本；AnySeek 计划保存原 operation epoch。
2. 在事务外向同一 AnySeek collection 写入正文、摘要、全文、向量和图投影，使用确定性完整身份。
3. 权威事务再次核对运行/来源/权限/版本，提交版本元数据/内容哈希、owner、ready 索引及作业完成。
4. 失败或撤回后按权威清理规划删除孤儿；图关系的有效来源保留自己的 owner 和独立投影。

AnySeek 用一组 Record 原子写入一次不可变发布的所有 chunk，其中一个可附带图元数据。各业务版本使用独立组。
这不是 Origence 与 AnySeek 的共同事务。响应丢失先核对完整当前组；原计划恢复复用 epoch。
清理以当前 group 版本 CAS 保留其他成员，启动清理后仍有效的作业可在原计划下重建。
超出原操作窗口且无法确认完整提交时保留失败状态，不换身份猜测写入。

发布事务完成作业时同时清除 SQLite 中用于重试的分块正文、摘要、向量和提取计划。消息批次保留原目标版本、代次、模型标识及分块回执，用于复核当前索引可见性。无模型的常规发布只保存代次、操作纪元和原计划摘要，重试时从固定输入重建，核对原摘要后恢复同一批写入。模型产物继续保留精确待发布计划，避免重试改变已生成内容。

新私有问答用一个 AnySeek 原子组提交正文、目录及检索投影。稳定轮次 ID 与请求哈希用于确认提交和重试。删除由 AnySeek 按组确认。SQLite 沿用普通来源撤回规则保护已有依赖证明。[归档 API](../API.md#会话归档与幂等反馈)

控制台的线程目录使用最终归档证明事务写入的分组 ID、客户端类型和归档序号。详情读取在事务外加载 AnySeek 正文，交付前复核私有归档范围、分组、序号及来源证明。

<a id="anyseek-p1-group-protocol"></a>
#### 当前锁定版的 AnySeek 组协议

固定版本的 SDK 和 HTTP 提供组替换、版本查询和同切点组读。Origence 的私有会话使用单轮和分页组读。常规发布恢复和清理也从同一切点取得组版本与完整成员。恢复按保存的原计划比对成员。清理核对先前发现的候选仍属于该组，并保护图锚。部分撤回使用读取的组版本作为 CAS，提交待撤回的精确 Record ID。后端明确返回 `group_withdrawal_unsupported` 时，以原组版本原子替换保留成员。整组清空继续使用组替换。拒绝、冲突或结果未知时沿用原有处理语义。

- **同一切点读取版本和成员。** SDK 与 HTTP 从同一切点读取组版本和成员，并区分组不存在、带版本见证的空组和集合不可用。AnySeek 在交付前核对集合代次、发布屏障和到期时间。Origence 继续核对唯一正文与检索成员、序号、摘要、目录或检索命中，并在 SQLite 最终核验权限、归档范围和来源证明。
- **分页批读。** 组读协议按请求顺序返回结果，并限制组数和编码字节。分页批读接入须保留游标和撤回规则，明确传递组缺失和错误。目录和组读各自选择切点，多个批次可有不同切点。
- **区分原回执与当前内容证明。** 在重试窗口内，用原操作 ID 和完整原请求可重放原回执。原回执只能证明当时的提交。压缩的当前状态证明需要绑定集合代次、组 ID、组版本、记录数，以及覆盖全部成员身份和已存语义的版本化规范摘要，其中包括正文、向量、图字段及时间元数据。Origence 发布前按冻结输入复核该证明。重放使用原 CAS。回执过期或缺失时保留未知结果，原计划和作业仍有效且当前为空组时，才允许用当前 CAS 重建。
- **原子删除部分成员。** 绑定操作 ID、预期组版本和精确成员 ID。删除、新组版本和回执必须一并提交，保留其他记录和图锚规则。相同请求重试返回原回执。CAS 过期、成员属于其他组或同一操作 ID 被用于不同参数时，在修改前失败。

验收覆盖并发撤回、成员缺失或重复、组或集合代次错配、响应丢失与重启、原回执重放和过期 CAS。SDK 与 HTTP 均在新数据目录中走归档、来源定位、证据组装、发布和清理的常规入口。[历史 P1 验证](https://github.com/TheLudlows/Origence/blob/f41e27a41c5bf57d39510e67f7a2ab98a1339c78/docs/VALIDATION.md#anyseek-202-p1)

<a id="storage-configuration"></a>
### A2.7 配置与失败边界

宿主须选择本地嵌入式或远端 AnySeek。远端模式的库调用方使用 `Service::open_with_anyseek(dir, models, config)`。未知后端、缺少远端配置和存储错误不静默降级。只有请求允许的模型失败可按原契约降为 keyword。

Origence 对分词结果逐词做 SHA-256 编码后交给 AnySeek，保留 AND 与词频。BM25 排序在实际后端和任务集上独立评估。
发布、候选、响应、超时、分析配置和解析限制见 [API](../API.md#anyseek-统一检索) 与
[OPERATIONS](../OPERATIONS.md#anyseek-全文与向量)。全库相关性、容量和延迟未验收。

<a id="storage-acceptance"></a>
### A2.8 验收

工程回归、真实引擎/Streamable HTTP MCP、真实 Claude Code 客户端、真实任务效果分别记录。
旧版本通过不外推到当前 head。治理隔离和来源有效性不能由平均质量分抵消。
验收入口与精确结果统一在 [VALIDATION](../VALIDATION.md)，当前缺口统一在 STATUS。

## A3. 身份、会话与条件经验

显式记忆身份由 scope + subject + predicate + 规范 context 决定，语义相似不授予覆盖权。
单值/多值、冲突证据和整快照来源撤回见 [身份规格](../contracts/memory.md)。
SessionTurn 显式归档实际使用的证据。原始会话按逻辑成员保留，归档后由持久 Worker 自动提取候选，明确确认后才保存为所属 Key 的私有记忆；部署管理员保留检查权限。删除提取记忆后，同一来源重放仍保留删除状态。Feedback 幂等且保持原有授权。
Improve 显式提案、核验并经普通知识发布 Learning，保留适用条件和完整支持闭包。
它不等于自动学习所有交互，也没有独立 Guidance 生命周期。
工作区 writer 也可用人工确认或固定知识版本直接发布经验，走同一发布通道。
新经验的来源事件保存标识和可见性，Worker 入库与原始来源读取共用不可变候选生成同一份文本。Improve 完成时清除提案内容，保留计数、核验决定和子任务回执。

归纳事实在 SQLite 保留版本、来源和生效时间，普通 Context 可按业务时点求值。经验召回使用[当前逻辑 Key 可见](../../src/storage/sqlite/private_session.rs)且支持仍有效的 Learning。带 `as_of_ms` 的查询走普通 Context 或长期记忆接口。[长期记忆](../contracts/memory-consolidation.md)

EvidenceBundle 对 memory、knowledge、Learning 分配独立召回与 UTF-8 字节预算。省略 `routes` 时 HTTP/Rust 启用这三路，MCP `recall` 另启用 session，仅当前 Key 有写权限时可读。非空 `applicability_labels` 限定为知识路由。仅识别明确单值身份冲突，不推断一般文本矛盾。
会话引用不能伪造为现有 chunk/entity/relation 归档引用。具体规则见[记忆](../contracts/memory.md)、[学习](../contracts/learning.zh-CN.md)和[上下文](../contracts/evidence-bundle.zh-CN.md)契约。

## A4. Skill

Skill 候选由调用方提交。选定经历 CLI 可根据调用方提供的方法与一个精确依据预填候选，
例如已发布的知识或 Learning 版本。候选/修订与备注私有，所有者选定
审阅包交付部署管理员，批准绑定精确包与目标。发布版本引用已批准的包摘要和审阅记录，不可变，分发时重新核验来源，
显式导出两种客户端目录格式；原生加载与离线副本回收不属于导出证明。
细节见 [Skill 契约](../contracts/skills.zh-CN.md)和[选定经历 CLI](../SKILL-CANDIDATE-CLI.zh-CN.md)。


## A5. 数据模型与约束来源

物理 schema 以 DDL 为准，身份占位、独立生命周期与恢复要求见[存储不变量](../contracts/storage.md)。
所有新查询遵守 [AGENTS](../../AGENTS.md) 的无 JOIN、事务和来源约束。
原文保留、同版本备份恢复、持久化与重试仍是要求。

## A6. 协议边界

HTTP 与库 DTO 见 [API](../API.md)。MCP 提供记忆、知识和 Learning 的检索和显式私有会话归档。Skill 下载和客户端原生加载各自记录，
显式导出的副本不会由服务端追回。见[双客户端接入](../CLIENTS.md)。
