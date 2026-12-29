# Origence · 当前进度

**简体中文** · [English](STATUS.en.md)

2026-12-29 复核 [main `884e078`](https://github.com/TheLudlows/Origence/tree/884e0786ee980ccc33dccf5c38368669b2626ecb)。产品目标见[路线图](ROADMAP.md)，近期测试结果与验证边界见 [VALIDATION](VALIDATION.md)。

| 范围 | 当前能力 | 待验收 |
| --- | --- | --- |
| 记忆 | 显式保存与版本化更正、受控提取、身份筛选、来源引用与撤回。统一 `recall` 可按问题召回当前私有记忆、已发布事实和同 Key 的归档问答，也可按精确版本回读。[记忆契约](contracts/memory.md) · [API](API.md) | `ArchiveExtract` 仅生成候选，需显式 Retain。[私有自动归纳](contracts/memory-consolidation.md#private-consolidation)尚未实现，真实质量待验证 |
| 知识 | 工作空间命名库、异步入库、固定版本与来源、评审和显式发布。现行知识可按多维适用标签取证。Wiki 和图谱默认开启，按库、按类型配置，文档发布时排队构建。[API](API.md#工作空间知识库) · [派生生命周期](design/derived-knowledge.zh-CN.md) | 同 ID 更新后未见题引用新条款、撤回后派生失效的端到端验证及真实质量 |
| Skill | 可从固定知识或 Learning 版本起草。审核绑定选定依据与精确包，发布后在线下载时重新核验来源。[候选 CLI](SKILL-CANDIDATE-CLI.zh-CN.md) · [Skill 契约](contracts/skills.zh-CN.md) | 未见题跨端加载与收益待独立核验。自动起草与受管重载按需评估 |
| 会话与反馈 | Claude Code 和 Codex 的插件可显式配置私有问答归档。真客户端已在公开合成环境验证同逻辑 Key 互读。轮末先写本地队列，再由后台投递和补投。可显式反馈、Retain 或请求 Improve。[客户端](CLIENTS.md#自动归档会话) · [#87](https://github.com/TheLudlows/Origence/issues/87) | 正式双场景试点与独立业务签认 |
| 检索 | AnySeek 负责全文、向量和一跳图候选，Origence 复核权限、版本与来源。上下文按预算返回带固定引用的证据。[证据包契约](contracts/evidence-bundle.zh-CN.md) | 多版本下的召回、实际交付、引用与任务收益。私有事实引用回写尚未支持。当前后端质量、容量与延迟待验 |
| 控制台 | 成员与部署管理员均可检索已发布知识、浏览带原文引用的 Wiki 主题、查询一跳图谱并打开固定版本。知识页支持弹窗建库、按扩展名识别上传格式和建议可编辑标题。成员可配置上下文召回范围与各来源预算，查看冲突及对应证据，并对私有归档轮次或引用记录反馈。部署管理员可在选定工作区检查归档和反馈，并管理内容、评审、Skill 和 Key。[控制台说明](../ui/README.md) | [#91](https://github.com/TheLudlows/Origence/issues/91) 冻结任务中的端到端核对 |

## 接入和运行

- Claude Code、Codex 和 CodeAgent 均可通过 Streamable HTTP MCP 接入。CodeAgent 由安装器注册用户级连接，私有归档 Hook 由 Claude Code 和 Codex 插件提供。[安装说明](INSTALLER.md) · [客户端接入](CLIENTS.md)
- 本地默认使用嵌入式 AnySeek，独立模式连接单独部署的 AnySeek。日常从仓库根目录启动，重启复用同一 `OC_DATA_DIR`。启动会拒绝不兼容的库。已验证范围内，恰好缺少整套派生结构的上一版数据库可继续运行普通作业，派生功能须使用完整结构。[运维说明](OPERATIONS.md) · [Windows 开发](WINDOWS-DEV.md)
- SQLite 保存权威元数据与持久任务，AnySeek 保存可检索正文与会话，Blob 保存原件。同版本恢复需要配套数据。验证状态见[配套恢复](VALIDATION.md#paired-backup-recovery)，操作步骤见[运维说明](OPERATIONS.md#私有问答归档与配套恢复)。
- 私有会话、记忆及候选按逻辑 Key 隔离，轮换保留归属。部署管理员可在选定空间检查；已发布内容仍受权限与有效来源约束。平台提供归档与查询，Skill 发布不授予工具执行权限。企业身份与细粒度文档 ACL 尚未实现。[权限与角色](API.md#角色)
- Run 专属接口已退役。问答留在私有会话；上下文走 HTTP 或 MCP。AML HTTP 入口已移除，消息批次继续由[通用 Rust 库](API.md#消息批次-rust-库接口)提供。[Run 退役范围](contracts/runs.zh-CN.md)

[#91](https://github.com/TheLudlows/Origence/issues/91) 已关闭。[正式双场景试点与独立签认](../evals/pilot/README.md)仍为 `NOT_RUN`。[架构规划](design/agent-data-foundation.md)中的新增策略未随文档上线。
