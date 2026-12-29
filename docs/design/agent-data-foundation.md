# Origence · 智能体统一数据底座架构规划

**简体中文** · [English](agent-data-foundation.en.md)

**让已有 Agent 跨会话找到可信依据，核对出处，并在下一次任务中用好经过验证的更正。**

这是目标设计。以 [2026-12-11 的 main](https://github.com/TheLudlows/Origence/tree/884e0786ee980ccc33dccf5c38368669b2626ecb) 为实现基线。下文的自动归纳、路由策略、引用扩展、受管加载和评估方案均待实现或验收。当前行为以[实现架构](current-implementation.md)、[API](../API.md) 与领域契约为准。[进度](../STATUS.md) · [验证记录](../VALIDATION.md) · [路线图](../ROADMAP.md)

## 1. 谁决定什么

Origence 为企业内网的 Claude Code、Codex 等宿主提供有来源、可撤回的数据。宿主决定如何推理、编排任务、加载 Skill 和执行工具，继续执行用户确认和业务授权。Origence 可调用配置的模型处理数据。它不恢复客户端现场，不接管任务，也不重建[已退役的 Run/Trace](../contracts/runs.zh-CN.md) 或检索内核。

| 领域 | 权威边界 | 目标与缺口 |
| --- | --- | --- |
| 统一上下文引擎 | 在已授权范围内选择证据，交付 `EvidenceBundle`。Skill 发现和下载另走专用接口。 | [查询与交付](../contracts/evidence-bundle.zh-CN.md#context-plan)区分检索命中、预算内交付和实际使用。 |
| 长期记忆 | 个人事实、偏好、更正和条件经验 Learning 按 Key 隔离。内部发布仅使其可读。 | [私有归纳](../contracts/memory-consolidation.md#private-consolidation)从逐项确认扩展到可信事实默认自动保存。 |
| 知识管理与演进 | 原件、正式版本、适用条件与派生证明相互关联。 | [同一文档更新](derived-knowledge.zh-CN.md)后独立任务引用新条款，撤回立即阻断失效证明。 |
| 经验与 Skill 复用 | 候选私有。审阅只披露选定内容，发布只分发获准工件。 | [人工选定已核验的经验](../contracts/skills.zh-CN.md#skill-evolution)，验证真实加载与任务收益后再考虑自动起草。 |

会话保留原问答与反馈。认证的 tenant、workspace、稳定逻辑 Key 绑定归档，线程只作分组。轮换延续归属，新 Key 不继承。同一逻辑 Key 可跨客户端使用同一归档。工作区可签发多个成员 Key，成员之间不共享私有记录。部署管理员仅按管理接口在选定空间检查。撤销凭据阻断访问，来源撤回和数据删除按各自生命周期处理。模型、文档内容和客户端传来的 ID 都不能授予权限。

## 2. 数据怎样流动

```mermaid
flowchart LR
    H[Existing agent] --> C[Authorized context]
    O[Source document] --> K[Published knowledge]
    K --> C
    M[Private memory and Learning] --> C
    C --> E[Evidence and citations]
    E --> H
    H --> Q[Private turns and corrections]
    Q --> M
    M --> D[Selected evidence and review]
    K --> D
    D --> K
    D --> S[Approved Skill]
    S --> H
    Q --> C
```

箭头表示数据或调用依赖。所有分支都受服务端鉴权。SQLite 裁定归属、可见版本、来源、支持链、审阅、发布账本与持久作业。AnySeek 保存发布正文、私有问答和检索投影，执行全文、向量及现有图候选检索。Blob 保存上传原件。只恢复 SQLite 无法找回全部正文。后端替换先满足[适配与恢复门槛](../contracts/storage.md#adapter-gate)，本阶段保持锁定依赖。

### 从个人记录到正式知识

选定私有记忆后，所有者确认披露范围，经[晋升](../API.md#记忆晋升)、审阅、显式发布生成独立知识版本。不得把整段会话、私有指针或未选材料随正文共享。跨空间另按[全局知识](../API.md#全局知识)审核和下架。普通检索不能因本库缺证自动越界。查询正式规则、个人选择和历史原话时分别标出权威来源，三者不能相互改写。

### 一道问题的验收路径

合成示例中，某人归档过“上次按 100 报销”，现行境内制度 v2 的上限为 80。问“这次能报多少”时先确认日期与适用范围，引用 v2 条款。问“上次怎么说”时可核对该成员原轮次及当时引用的 v1。查旧版须有精确定位且来源现在仍有效。若 v2 已撤回且无替代依据，不能用旧对话补成现行规定。记忆可保存“我通常选无早餐房”，Skill 可教“先查适用制度，再核日期和票据”，二者都不能规定上限。若曾误用旧标准，核验这次更正后，在未见票据上检查是否真的改用了现行条款。

## 3. 交付顺序与停止条件

| 阶段 | 依赖与交付 | 放行证据 |
| --- | --- | --- |
| P0.1 · 固定边界 | 在新库固定后端、授权矩阵、同 ID 知识修订与撤回事件及[小批独立留出题](../Origence_效果评估与对比标准.md#versioned-evaluation)。先验证当前显式路径。 | 两种后端模式在断点恢复后得到相同可见版本。跨 Key 或跨库泄露、撤回残留、重复发布或未知结果误报成功均阻断。 |
| P0.2 · 证据与记忆 | 依赖 P0.1。复用原文、分路预算与已有分块回写，补足私有事实引用。自动归纳在隔离副本与显式 Retain 对照。 | 逐题核对缺证弃答、冲突整组、更正与精确历史回读。误写和漏记达到预先冻结的门槛才启用默认私有写入，停用后保留显式路径。 |
| P0.3 · 真实复用 | 依赖 P0.2。先用人工选定依据和已批准版本。数据库排障由 Claude Code 首做、Codex 复做，报销复核反向进行。 | 同一构建、未见任务、真实加载证据、操作结果、撤回与配套恢复。DBA 与制度负责人独立签认。缺项保持未验收。 |
| P1 · 逐项扩展 | 只有 P0 反复出现缺证、误用过期事实、人工起草负担或撤回后重载问题时，才单独验证对应改进。新后端另过适配门槛。 | 每项先消融再联合验证。通过安全门槛且收益、延迟与成本满足冻结条件才扩大使用。退化时停用该策略，保留版本、失败样本和原件。 |

每一步都在实际调用入口检验撤权、来源失效和迟到重试。正式试点沿用 [#91 的场景](https://github.com/TheLudlows/Origence/issues/91)，该议题已关闭，[冻结与独立签认](../../evals/pilot/README.md)仍为 `NOT_RUN`。旧脚本涉及 Run 的部分只作历史证据。

**冻结前的决定。** 业务负责人需划定允许自动保存的属性与敏感信息排除项，确定两个场景的独立保管人、签认人、误写容忍度与任务收益、时延及成本门槛。未批准的属性继续逐项确认。没有冻结门槛时只报告观察值。

## 4. 设计依据与取舍

核对日期为 2026-12-29。滚动文档按该日查阅，论文和规范另列版本。这些机制供设计比较，不能证明本项目的效果。

| 一手资料 | 借鉴与限制 |
| --- | --- |
| [Mem0 v1，2025-04-28](https://arxiv.org/html/2504.19413v1) · [Zep / Graphiti v1，2025-01-20](https://arxiv.org/html/2501.13956v1) | 分离事实提取与更新，区分业务有效时间与记录时间。相似候选不具有覆盖权，保留精确身份和原始证据，无需另建时态图库。 |
| [Elastic RRF](https://www.elastic.co/docs/reference/elasticsearch/rest-apis/reciprocal-rank-fusion) · [Azure 混合排序](https://learn.microsoft.com/en-us/azure/search/hybrid-search-ranking) | 以名次融合异构信号，融合后的重排单独记分。沿用 AnySeek，排名不能代替授权或权威判断。 |
| [etcd v3.6 Txn](https://etcd.io/docs/v3.6/learning/api/) | 借鉴条件比较与原子多项变更。单存储修订号不能证明跨存储发布，不增加协调服务。 |
| [Anthropic，2025-10-16](https://www.anthropic.com/research/equipping-agents-for-the-real-world-with-agent-skills) · [Agent Skills 规范](https://agentskills.io/specification) · [MCP Tools，2025-11-25](https://modelcontextprotocol.io/specification/2025-11-25/server/tools) | 分层发现、加载正文和按需取参考，保留用户拒绝工具调用的能力。为约束分发风险，包格式排除脚本与工具预授权。 |
| [LongMemEval v2，2025-03-04](https://arxiv.org/abs/2410.10813v2) · [LangSmith 数据版本](https://docs.langchain.com/langsmith/manage-datasets)与[逐题比较](https://docs.langchain.com/langsmith/compare-experiment-results) | 采用时间更新和弃答切片、冻结数据版本和逐题退化分析。企业权限和任务结果另验，复用仓库评估器，不上传私有样本。 |
