# 证据包

**简体中文** · [English](evidence-bundle.md)

## 范围

本契约定义从记忆、知识、Learning 和有权读取的私有会话轮次只读组装上下文的规则。Skill 包遵循独立读取契约。`Service::evidence_bundle`、HTTP `POST /v1/context` 和 MCP `recall` 共用请求字段和响应结构。[普通 HTTP 和 Rust 请求](../API.md#evidencebundle统一上下文)省略 `routes` 时只查 memory、knowledge、learning。日常 MCP `recall` 默认加 session。指定相同路由、筛选条件和预算时，各入口共用同一决策。显式列表绝不补路由。非空 `applicability_labels` 只保留 knowledge，`knowledge_base_id` 单独使用时只限制该路。启用 session 须通过写权限预检，指定的 `session_id` 还须属于当前逻辑 Key。Search/resolve 保留独立契约。Guidance 仍属外部证据，无独立发布生命周期。按 AGENTS.md 的约束，当前面向新建数据库。

工程覆盖与 Agent 效果分别验收。夹具只验证测试框架行为。在运行环境、来源绑定和任何必要的供应商、数据或费用授权核实前，真实模型运行标为 **NOT_RUN**。

## 召回与权威校验

记忆、普通知识和 Learning 各用独立的当前分块候选池。在应用分路候选上限和原生向量 top-k 前，核对类型、作用域、精确身份与完整来源可见性。所有启用的内容检索路由共用一次查询向量化。关键词使用既有的查询全部词项匹配，混合使用确定性的 RRF60。每条路由每分支最多 100 个候选，显式返回候选数范围 1–100。原生内容检索使用原始分块。Search/resolve 的既有分支仍可用。

显式或默认请求 `keyword` 时，Context 知识路由原词零命中，或未指定记忆身份的 Search 原词零命中，才可在原授权、库、标签和预算下仅对知识补查一次。英文要求问号结尾，只去掉开头的 `what is`、`what are`（忽略 ASCII 大小写）。中文按分词去掉一处问法，例如“是什么”“是多少”“什么是”“吗”“什么”“哪些”“谁”“如何”“怎么”或“哪”加量词（个、类、种、项、位、条、些），可不带问号。剩余词项须非空且全部匹配。命中时 Context 的 `retrieval_routes` 标为 `keyword_question`，Search 和 Resolve 的 `warnings` 带 `keyword_question:`。不改写其他路由，不因预算省略或授权、存储错误补查。不能据此推断同义改写或任意问法均能找到。

可选精确记忆身份只约束记忆，包括具有有效来源的同身份冲突证据。历史内容条目版本不会成为当前检索候选。会话引用仍保留归档时实际使用的精确历史版本。

日常上下文的 memory 路由也召回已归纳的事实主题。普通问句复用[长期记忆词项召回](memory-consolidation.md#统一召回)，取最多 32 个查询词项并扫描工作区内最多 512 条事实，返回 `scanned` 和 `scan_exhausted`。提供 `memory_identity` 时按精确身份读取，跳过该扫描。归纳主题优先使用 memory 路由候选名额。省略 `as_of_ms` 时，剩余名额先供匹配词项的当前私有记忆，再供原始分块。
私有记忆在最终读取快照按逻辑 Key 和可选精确身份匹配，复用最多 512 项的私有记忆扫描，`scanned` 和 `scan_exhausted` 汇总两类扫描。已召回的归纳主题会排除同一完整身份的原始分块，冲突、未知或预算省略时也适用。其他身份仍可参与召回。词项查找独立于原生检索模式。最终授权快照读取各主题的最新版本，核对全部来源，并确认用于匹配的来源仍属于该版本。

[会话归档 API](../API.md#会话归档与幂等反馈) 定义私有检索、权限与覆盖范围。

向量化及原生 I/O 结束后，在新的已授权关系快照中复核主路径候选，提交再次核对实时角色。可选一跳分支另行核验，随后统一渲染。快照之前撤回的证据在异步清理前即不可见。快照可见性不代表事实为真，也不保证与快照之后提交的撤回线性一致。

## 类型化来源与适用性

内容引用包含分块、内容条目及版本、原始来源及其版本、版本根来源事件和不可变定位符。三类版本或来源概念各自独立。会话来源是带类型的真实 (session_id, turn_id, source_event_id) 元组，保留归档引用，不虚构分块。引用 ID 包含会话与轮次 ID。

`as_of_ms` 指定业务时点（Unix 毫秒，默认当前时间）。`long_term_memory` 来源包含 `memory_id`、`version`、`as_of_ms`、`effective_from_ms`、该时点的 `state`、记录结论变化的 `timeline` 和 `citations`。每条引用含 `source_event_id`、事实生效时点 `effective_at_ms`，以及含原文引文与 UTF-8 半开字节区间的 `statement`。无日期基线和 `unknown` 的 `effective_from_ms` 为 `null`。`current` 提供单值，`conflicting` 和 `unknown` 无选定值。无可见匹配主题时不返回归纳条目。词项命中标为 `unverified`，调用方提供精确身份时标为 `caller_identity_exact_match`。

控制台用工作区 Key 重新读取来源事件，核对原文引文与字节区间后高亮。每次打开均检查当前来源权限与可见性。
显式保存的私有记忆以 `authored_memory` 引用返回正文、`memory_id` 和 `version`。固定版本用
`GET /v1/memories/private/{id}?version=N` 回读，由服务端再次核验逻辑 Key 与撤回状态。

已发布的 Learning 提供结论、理由和精确适用条件。原始问答和私有支持记录只对所属逻辑 Key 开放。条件同时保留于正文、条目元数据和引用来源。按调用方上下文精确匹配每个字符串条件，`caller_context_exact_match` 只代表调用方提供了这些字符串。否则适用性明确为 `unverified`。模型不解释、扩大或推断适用条件。

在原有 `used_evidence` 中，分块、实体、关系仍提交实际支持条目及版本。私有证据的 `kind` 使用对应的来源类型。`authored_memory` 指定记忆 ID 和固定版本，`long_term_memory` 另须保留交付的 `as_of_ms`，`session_turn` 使用本人会话 ID 和原轮次 ID。服务端核验归属与当前可见性并生成定位，字段见[会话归档契约](../API.md#会话归档与幂等反馈)。引用原轮次不会自动登记原轮次使用过的其他引用。

Rust 宿主可用 `UsedEvidence::from_bundle(&bundle, &["chunk:…", "turn:…:…"])` 按实际使用顺序选出已交付的证据。直接构造时使用 `UsedEvidence::Asset(AssetReference { … })` 或 `UsedEvidence::Private(PrivateReference::…)`。引用缺失、重复、类型不支持或与来源不符时整组报错。按原轮次回读引用和定位，逐项核对精确来源。交付记录或答案中的引用字符串不能证明实际使用。无法完整观察时提交 `evidence_use:"unknown"` 和空列表，自动归档沿用此方式。

## 冲突与预算契约

仅合并类型和位置都相同的证据，保留关键词和向量来源。不同位置或版本即使正文相同，也不按相似度去重。只有精确的显式记忆身份，且属性登记为单值、语义值为 confirmed/conflict 时，才进入确定性冲突分组。不会推断多值事实、不同条件、否定、提议、歧义或非结构化文本的冲突。检查范围限于召回候选。普通记忆、文档和 Learning 文本矛盾标为 `not_assessed`，并未认证不存在冲突。

每组冲突是不可拆分的渲染单位，包含已召回的所有候选及警告。预算不足则整组省略并报告，不能在检测到冲突后只展示一方。
归纳事实按主题整块保留结论、时间线和本次选定的引用。当前查询核验所有有效来源后，[自动偏好](memory-consolidation.md#处理和查证)的每个值只引用最近一条支持。不同值各有引文，显式 Retain 的支持独立保留。需要全部支持时按主题 ID 或完整身份指定版本回读。业务时点冲突时，保留的主题列在 `conflicts`，因预算省略的主题计入 `omitted_conflict_groups`。其他时点的冲突随保留主题的时间线返回。

`budget` 和每条路由的 `max_bytes` 均按实际 UTF-8 字节计算。默认总计 4000 字节，每条启用路由 20 个候选和 4000 字节。按显式范围决定每轮首路。指定 `session_id` 时优先原轮次，其次是 `memory_identity` 或 `as_of_ms` 指定的记忆，其余查询先尝试现行知识。其余启用路由按记忆、知识、Learning、会话的顺序轮询。普通知识分块在分支融合后按首次命中的次序为整个版本预留候选名额。放不下的版本整组跳过，后续独立材料仍可放入。`candidates` 统计入选候选，`omitted_for_budget` 只统计入选后因字节不足省略的分块。同版入选分块和适用标签按字节预算整组交付或省略，未命中或原生分支之外的条款不在此保证内。标题、条件、来源、引用标记、冲突警告和分隔符均计费。保留完整块，不切断 Unicode 字符、不产生孤立引用、不省略所选块的警告。`rendered_context` 外的响应 JSON 不占上下文预算。

只查 memory 或提供 `memory_identity` 查询记忆时，若扫描未耗尽、没有候选在交付前失效且没有匹配，`warnings` 含 `memory_missing:`。这只表示本次未命中。只要记忆组因字节不足省略，即使混合查询仍返回其他来源，也会有 `memory_budget:`，说明最大被省略组自身需要的 UTF-8 字节数。其他组另占预算。可缩小范围或同时调整总量和记忆 `max_bytes`。单组超过 32000 字节时，警告会说明已超出上限。此时应核对原件，有完整身份的归纳事实可用 `context_memory_recall` 或 `POST /v1/memories/long-term/lookup` 回读。不能从历史轮次猜测现值，也不能只取冲突的一方。

查现行规则应仅选 knowledge 并指定适用范围。融合结果超过路由名额或任一原生知识分支达到 100 个候选时，`warnings` 含 `current_knowledge_limit:`。即使仍有交付，也应缩小范围或核对完整原文。没有命中时，`warnings` 含 `current_knowledge_missing:`。因字节上限省略依据时含 `current_knowledge_budget:`。混合查询中仍可交付其他独立材料，历史或个人偏好不能补作现行依据。查原话只选 session，查偏好只选 memory，冲突时请用户确认。未从自然语言猜测任务类型。日常 current 选择器只按所选知识库和环境筛选。交付和来源提示均保留完整审批标签，使用前须核对地区等其他维度，也可通过 HTTP 或 MCP 明确指定这些维度。

## 独立 Agent 效果证据

`evals/agent` 数据、`evals/agent/runner.py` 与 `evals/agent/local_chat.py` 使用独立编写的合成用例。四个分组共用模型、提示词、工具权限、模型调用和上下文预算，分别为无记忆、简化混合检索（关闭摘要和图）、EvidenceBundle 及明确不可部署的金标准诊断。有界模型/工具循环保存原始操作、观察、最终答案、引用、错误、分配任务分母、Token 用量与延迟。未知费用保留为未知。固定合成标签不会传给非金标准分组。

通用本地 JSON chat 处理独立实现，避免旧本地模型服务依赖图提取的专用 JSON 分发。确定性夹具只提供工程证据。单次真实回答模型试点或启发式字符串匹配不能证明可复现的 Agent 收益。须有配对重复结果、独立审阅的引用支持和明确成本/延迟证据。当前实现不意味着付费供应商调用、模型下载或私有数据传输。
