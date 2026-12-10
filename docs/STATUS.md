# Origence · 当前进度

**简体中文** · [English](STATUS.en.md)

更新于 2026-12-08，本地实现基于 main `fc8ef00` 及当前修改。
Origence 是面向智能体的统一数据底座，涵盖记忆、知识和 Skill。首版目标见[产品路线图](ROADMAP.md)与[架构规划](design/agent-data-foundation.md)。

AML 评测协议的 HTTP 入口与启动开关已移除。消息批次通过[通用 Rust 库接口](API.md#消息批次-rust-库接口)继续提供。

Claude Code 与 Codex 已通过同 Key 会话互读。双向 Skill 复用已在公开合成题上跑通，正式未见题试点及独立业务签认待执行。[#87 双客户端接入](https://github.com/TheLudlows/Origence/issues/87) · [#91 试点及验证记录](../evals/pilot/README.md)

隔离实现已接入按库、按类型、默认关闭的派生框架，复用原文发布事务、持久 Worker 和原文权限复核。见[派生生命周期](design/derived-knowledge.zh-CN.md)。Wiki、图谱适配器质量和灰度另行验收。

| 范围 | 已实现 | 尚未完成 |
| --- | --- | --- |
| 记忆 | 显式写入与版本化更正、身份条件与精确筛选、受控提取、来源引用与撤回。已有单值的不同提取结果另存为证据，显式确认可更新已发布值。见[记忆契约](contracts/memory.md)。[长期记忆](contracts/memory-consolidation.md)统一接收事实和经验来源并一起召回。 | P0 真实任务验收、归纳的真实模型质量 |
| 成员私有记忆 | 通过专用 HTTP、Rust 和 MCP 入口显式保存和更正，统一 `recall` 提供按问题召回，HTTP 与 Rust 支持撤回。按稳定逻辑 Key 隔离，部署管理员可在选定空间分页检查与回读。此前 Windows 双端的显式更正与当前版本核验见 [#246](https://github.com/TheLudlows/Origence/issues/246)。 | 实际任务验收，见 [#218](https://github.com/TheLudlows/Origence/issues/218)。 |
| 知识 | 工作空间内建库、列库、定向入库及按库检索。Text、Markdown、PDF 沿用异步入库、版本、发布和撤回。Claude Code 与 Codex 共用[本地文件上传命令](CLIENTS.md#从客户端上传文件到知识库)。命名库可启用强制评审，Text、Markdown 和带文本层 PDF 共用私有修订、差异、精确审批与显式发布。评审可为每个版本签发多维适用标签，按标签从现行已发布知识取证。控制台支持从单条记忆成文。见[知识评审](API.md#知识评审)、[知识库 API](API.md#工作空间知识库)和[记忆晋升](API.md#记忆晋升) | [#218](https://github.com/TheLudlows/Origence/issues/218) 的实际 Agent 任务验收 |
| Skill | [从固定知识版本起草及提交审阅](SKILL-CANDIDATE-CLI.zh-CN.md#从固定知识版本起草)、[选定经历 CLI](SKILL-CANDIDATE-CLI.zh-CN.md)、选定审阅包、精确批准、不可变发布、在线下载。由部署管理员审核，批准后单独发布。历史 Windows 公开样例验证了两端原生加载及撤回来源后的访问限制。见[实测记录](../evals/pilot/native-skill.windows.json) | 两场景未见题跨端复用与独立核验、受管在线重载 |
| Run 退役 | 清除 Run 专属 HTTP、MCP、库、活动观测和数据库结构。[退役记录](contracts/runs.zh-CN.md) | 详见 #216 验收证据。 |
| 检索与上下文组装 | AnySeek 全文、向量、一跳图候选与权威复核。默认关键词检索要求查询词项全部出现。真实引擎本地回归通过。日常上下文按预算组装带业务日期、时间线和固定引用的归纳事实，控制台可核对原始来源。[证据包契约](contracts/evidence-bundle.zh-CN.md) | 当前后端的模型检索质量、容量与延迟验收 |
| 会话与反馈 | AnySeek 保存新轮次的正文和目录，按逻辑 Key 隔离。控制台「会话」按 Markdown 排版已保存的问答。支持按 ID 与序号读取、关键词与向量召回、显式反馈。工作空间保留原始会话。通过 Retain 提交经人工确认或有固定文档依据的经验，也可显式将会话反馈交给 Improve 作业核验。 | 在 P0 双场景任务中核对会话和反馈证据 |
| Node.js 管理界面 | 工作空间 Key 登录、部署管理员跨空间查看和全局知识审核，以及受限目录、异步入库、固定版本与来源。工作区概览显示 ID 和服务就绪状态。管理员通过账号进入实例管理。 [#76](https://github.com/TheLudlows/Origence/issues/76) 已结项。 | 冻结任务的端到端追溯由 [#91](https://github.com/TheLudlows/Origence/issues/91) 验收。 |

精确测试环境、提交和结果见 [VALIDATION](VALIDATION.md)。

管理员侧栏提供工作区切换及会话、记忆、知识、内容管理、知识评审、晋升审核、Skill 和 API Key 入口。内容管理中可查看来源记录、上传文件和 Skill 草稿；Skill 页面用于审核与发布，尚无独立的已发布 Skill 列表。只有一个工作区时，登录后直接打开其会话页。

工作区的「知识」页面用弹窗创建知识库，创建后自动选中新库。选择支持的文件后，上传表单识别格式并从文件名带出可编辑的标题。页面显示文件上传和入库阶段。直接入库被受理后，关闭上传窗口仍可在当前页的「知识入库进度」查看任务和最终状态。发布成功会刷新目录，并提供该次发布版本的入口。送审上传会显示评审稿状态，稿件发布后进入知识目录。

「会话」以卡片显示已归档的客户端线程、轮数和最近归档时间，选择后按轮次阅读问答，适配明暗主题和窄屏。会话自动提取候选，只有明确确认的条目才进入保存队列，完成后可由所属稳定 Key 召回。同工作区其他 Key 无法读取这些记忆，Key 轮换保留归属。会话页可展开提取状态和记忆正文，记忆目录可刷新查看保存结果。只有晋升为知识才需要审核发布。新存储结构仅面向新库，旧库不会自动转换。
管理员和工作区 Key 均可按正文及类型筛选可读取的记忆。管理员目录标明所属 Key，可在已确认的会话记忆详情核对来源问答，并撤回该记忆的独立来源。

## 发布与经验副本精简

无模型的常规发布在等待重试时只保存代次、操作纪元和摘要，从固定输入重建并核对同一批内容。模型任务保留精确待发布结果，发布成功后在同一 SQLite 事务清除大字段。消息批次保留精确回执元数据。Improve 完成后只保留提案计数及核验、子任务回执；经验来源正文从不可变候选生成。详见[发布和清理设计](design/current-implementation.md#storage-consistency)。

Skill 分发使用同一份经审阅批准的文件。

SQLite 保存不可变经验候选。私有会话正文从 AnySeek 读取。

嵌入式和独立模式使用同一固定 AnySeek 版本。集合准入校验查询候选限额，不依赖旧版 Record 数量上限。版本和新目录要求见 [部署说明](OPERATIONS.md#anyseek-全文与向量)。

搜索的摘要与正文评分共享候选预检。同请求的候选范围、发布代次和来源完全一致时，向量评分复用身份核验。具备精确发布身份的单分块可按已核验的记录 ID 读取。验收和后续实验见 [#202](https://github.com/TheLudlows/Origence/issues/202) 和 [VALIDATION](VALIDATION.md#anyseek-issue-202)。

启动校验和就绪探测各自对每个必需的 AnySeek 集合只查一次 Info。集合缺失、配置漂移或本地分区配置与 Catalog 不一致时，启动或就绪检查失败。Info 仍会打开冷集合。[就绪去重](VALIDATION.md#anyseek-readiness-p19) · [冷开配置校验](VALIDATION.md#anyseek-cold-config-p19)

私有会话单轮回读在同一 AnySeek 切点读取组版本、正文和投影。分页按目录顺序分批组读，每批最多 16 轮。多组请求超出引擎预算时拆分，游标按已检查的目录项推进。Origence 继续核对来源、摘要、授权和最后的权威状态。[P1.6 验证](VALIDATION.md#anyseek-private-page-group-read)

普通发布恢复和清理通过一次组读取得版本和成员。无归档的本地集合使用该版本原子撤回指定成员，保留其他记录的版本。归档和 S3 集合收到明确的未受理错误后，以原组版本原子替换保留成员。紧凑的当前状态证明仍待评估。[验证](VALIDATION.md#anyseek-native-group-withdrawal)[P1.7 验证](VALIDATION.md#anyseek-publication-group-cut) [P1 对照结果](VALIDATION.md#anyseek-202-p1-gains) · [组协议设计](design/current-implementation.md#anyseek-p1-group-protocol)

## 全局知识正文

独立全局版本的分块正文和关键词索引由 AnySeek 保存。SQLite 保存每次发布的来源和审核状态，以及校验固定分块所需的摘要和范围。共享发布目录只显示已批准且有效的版本。

## 工作空间成员 Key

一个工作区可以有多个成员 Key。每把 Key 只访问其工作空间，私有会话、反馈和候选按稳定逻辑 Key 区分。成员轮换时保留归档，管理员单独撤销成员不影响其他成员与已发布内容。唯一 admin 可以选择任一工作空间，回读全部内容，包括私有会话、候选、附件和 Skill 草稿。知识检索及显式发布读取均受普通 Key 的工作空间约束。见 [API](API.md#部署管理员)。

## Origence 本地与云上启动

直接启动 `origence` 会加载当前工作目录的 `.env`；命令参数与已有环境变量优先。日常从仓库根目录启动并固定复用 `OC_DATA_DIR`，UI 同时读取根目录配置，保留 `ui/.env` 和进程环境覆盖。配置读取错误会停止启动；旧库不自动迁移或替换。见[运维说明](OPERATIONS.md)和[验证记录](VALIDATION.md)。


默认构建包含完整宿主和嵌入式 SDK。云上镜像关闭默认特性并启用 `host`，单独使用 SQLite 权威适配器仍可选 `sqlite`。

`origence serve --local` 通过 Rust SDK 在同一进程打开 AnySeek 本地 Catalog，目录为 `OC_DATA_DIR/anyseek`。启动恢复、已发布集合核验及正常关闭由同一宿主管理。Windows 开发脚本调用此入口，再按需启动 Node UI。云上镜像使用 `origence serve` 连接独立部署的 AnySeek，地址与凭据由部署环境提供。[运维说明](OPERATIONS.md#anyseek-全文与向量)

`origence` 公开 `serve`。首次启动登记部署管理员。管理员通过控制台或 HTTP 创建工作空间。`origence-deploy` 管理本地 API 和控制台，`origence-setup` 使用工作区 Key 接入 Agent。交互安装可沿用或更换已有 Key，并在收到 401 时提示重新输入。两者独立卸载并保留数据。[安装说明](INSTALLER.md)

回环控制台可在直接启动时读取本机 API 数据目录的管理员 Key，以 `admin` / `123` 登录。远程 API 的安装生成随机密码。[直接启动](../ui/README.md#部署管理员) · [安装说明](INSTALLER.md#本地部署-api-和控制台)

## Streamable HTTP MCP

Claude Code 和 Codex 插件通过 Origence 服务端的 `/mcp` 检索和调用工具。检索无需安装本地 Origence。服务端按请求校验凭据和工作区权限，未指定工作区时使用凭据的默认工作区。
`recall` 省略 `routes` 时也查同一逻辑 Key 的原始会话。当前显式保存的私有记忆在 `memory` 路由按版本交付。
两个插件共用 Node.js Hook 执行可选的私有问答归档。启用项目级查证后，可显式请求私有历史或当前发布来源，选择只看来源时在模型生成前结束本轮。见[客户端接入](CLIENTS.md#直连-http-mcp)与[验证](VALIDATION.md)。


## 客户端会话归档

插件只归档主会话问答，不再自动上报 Run。Codex 用 `turn_id`、Claude Code 用 `prompt_id` 配对。首次安装默认[归档任意目录的新问答](CLIENTS.md#自动归档会话)，可限定项目或暂停。轮末先持久化本地队列，再由后台进程投递和重试。客户端重开后，下一条提示也可以恢复同一归档范围的待发问答。

## 工作区凭据

控制台管理员账号使用独立凭据。每把工作区 Key 固定在签发时的工作区，HTTP 和 MCP 的工作区参数用于一致性核对。部署管理员签发和撤销成员 Key，成员轮换自己的有效 Key。会话按工作区和逻辑 Key 隔离。见 [API](API.md#身份与密钥管理)。

## AnySeek 服务凭据与 workspace 集合

只配置 `OC_ANYSEEK_URL` 与 `OC_ANYSEEK_API_KEY`；已鉴权 tenant UUID 直接作为
AnySeek 命名空间，workspace UUID 对应 `ws_<无连字符 UUID>` 集合，无须另配租户或集合。
首次使用按固定 schema 自动初始化，并发及创建响应丢失后严格回读；已有发布的集合在
启动时检查，丢失/配置漂移不会静默建空。绑定 `origence-content-backend-v2` 固定正文格式、路由及模型配置，首次集合使用时
持久化分析摘要。AnySeek 不签发租户 Key；Origence 用户权限和私有会话保持原语义。
验证见 VALIDATION。

## AnySeek 正文与索引统一存储

正文、摘要文本及其 provenance 与全文/向量/图索引共用同一 chunk Record。SQLite 移除
版本/分块正文与摘要文本列；复核后进一步删除未被使用的分块词项及重复摘要模型版本，
简化候选读取为 ID 集合。SQLite 保留来源判断、发布指针、内容哈希和恢复状态。
摘要词项移到 AnySeek 同一 chunk Record 的独立字段，由混合检索的摘要分支查询。
历史读取和恢复使用远端不可变正文，缺失或被改写明确失败；不从原始事件静默重算。
读取期间不持有 SQL 事务，返回前重新检查权限、来源与全部原生排序参与者。
格式为 `origence-sqlite-v2` / `origence-content-sha256-v1`，仅新目录/集合；精确验证见 VALIDATION。

## SQLite 权威存储与最小元数据

进一步将 SQLite/文件锁依赖设为可选：无默认特性的核心库可独立使用，纯核心与
Blob/PDF 测试不加载元数据库；SQLite authority 单独通过 `--features sqlite` 验证。
服务端合并事务入口的重复权限查询，关键词路径复用授权/候选快照，空读集合及没有
候选的后续路径不访问额外元数据表。提交与返回前仍核验当前授权和发布身份。

本地关系数据和持久任务只使用 rusqlite + bundled SQLite；旧引擎实现、依赖与公开别名
已移除。关闭驱动默认 features，不引入 ORM/异步数据库库；锁文件净减少 112 个包。
保留账本复合主键幂等；正文迁出后恢复持久化版本哈希，并为 chunk 保存内容哈希，供跨存储核验。
授权、来源、版本历史、冻结发布计划与恢复状态仍是持久事实，详见[存储契约](contracts/storage.md)。
本次在 PR 的 Linux/Windows CI 验证真实 SQLite 的锁、WAL、事务取消与恢复；
精确本地结果、远端 CI 及未验收边界统一见 VALIDATION 和 PR。

## 历史记录 · #76 关联 Run

已同步 main `f62168b`（#81 SQLite）：内容详情可读取具体版本的当前 logical key 已记录 Run 引用。
有界索引与事件同事务写入，读取再次核验权威引用、内容条目、来源和所有权，不返回 Run 正文；
固定 v1 往返、另一管理员隔离、撤回、分页与重开已验证，见 [历史验证记录][validation-history]。
索引保留首条引用证明，不替代完整采集或 trace 可读性；新 schema fresh-only，旧库拒绝而不迁移。
本切片已合入 #83。随后 #99 实现 PDF 页内文本定位，#100 实现 Run 创建数与趋势。

## 检索模块拆分（已合入 PR #79）

已同步 main `3d474d9`（含 #77 UI、#78 诊断）。已核验分路的排序/融合位于
`retrieval::rank`，最终发布及返回复核由 SQLite 事务方法负责；Search 与 EvidenceBundle
保持各自召回、原有快照边界和外部 IO 顺序，同时保留主干诊断采集及 Run 重放保护。
合并后的验证与各历史提交的结果分别见 [历史验证记录][validation-history]。

## 检索配置与诊断

当前切片基于 main `44e06df`：核对分析配置与 embedding 空间并持久绑定摘要；
Search/Context 返回有界查询诊断，Run 准备路径保存成功与失败观察。
成功准备的重放在核验原权限和来源后读取私有快照，不再依赖模型或 AnySeek；
查询诊断 v2 逐次核对 embedding 空间摘要，阻断启动后的空间变化。
最近 128 次尝试和明确省略数不构成完整客户端采集或跨存储快照。字段见 [API](API.md#检索诊断)。
CI 保留 Node UI 构建、真实 UI 门禁和固定夹具缓存，缓存与检出共用诊断 v2 后端的精确 SHA。
最终检查与真实 AnySeek 联调结果统一记录到 VALIDATION，历史 CI 结果按原提交保留。

## 历史记录 · Run UI 验证

基于 `01d4f82` 的本地改动区分准备成功、服务端观察到准备失败与客户端上报。
真实 Chromium 已验证 Run → 固定 v1 → 来源撤回、旧引用再次点击及另一个 key 拒绝。
此处记录当时的本地验证。精确范围见 [历史验证记录][validation-history]。

## 下一步

P2 本地试验显示，原生 Hybrid 少一次引擎评分调用，当前负载的端到端 p95 未改善。1,000 条向量的 ANN 对照有召回损失，保留全簇扫描。事件时间和显式实体一跳通过了 HTTP 和 SDK 的引擎验证，应用接入需要可信投影及最终权威核对。[P2 实验结果](VALIDATION.md#anyseek-202-p2)

按 [#91](https://github.com/TheLudlows/Origence/issues/91) 冻结客户端、模型和任务材料，验证私有归档、Skill 复用和精确来源，并完成独立签认。

## 范围与证据

正常启动接纳当前 schema，以及恰好缺少整套派生表和索引的上一结构。上一结构沿用原库运行普通作业，派生 Wiki 和图谱不可用。同版本重启、重试和[配套备份恢复](OPERATIONS.md#私有问答归档与配套恢复)仍是要求。
原始会话和未发布候选按逻辑 key 私有隔离。
工作区可复用已发布的记忆、知识和 Skill，支持来源仍须有效。Skill 审核仅展示选定依据和获准披露的包文件，原始会话引用遵循[归档契约](API.md#会话归档与幂等反馈)。
企业身份与细粒度文档 ACL 尚未实现。
平台只提供归档/查询，不恢复客户端工作现场。Skill 发布不授予工具执行权限。

## 本地 Windows 开发联启入口

基于 main `c70a1aa`，新增 PowerShell 7.4+ 的 AnySeek → Origence → 可选 Node UI
前台联启脚本，使用已初始化目录及当前环境凭据；首次初始化独立说明。
Linux pwsh 的模拟进程回归和真实服务启动/停止/重开已验证，**真实 Windows 尚未实测**。
命令、readiness 与停止限制见 [Windows 开发说明](WINDOWS-DEV.md) 和 VALIDATION。
仅本地交付，不改变部署、生产恢复或现有 CI 范围。

[validation-history]: https://github.com/TheLudlows/Origence/blob/599e46d11a9df8045a151de0c5c85ac35845e99b/docs/VALIDATION.md
