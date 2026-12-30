# Origence · 当前进度

**简体中文** · [English](STATUS.en.md)

2026-12-30，[#290](https://github.com/TheLudlows/Origence/pull/290) 的验证基线为 `48365e71`，基于 main `884e0786`，固定 AnySeek 3.4.1 `8b535a7e`。**候选尚未放行生产。** 真实 Qwen3-4B 问答严格通过 3/12，精确引用和缺证拒答仍未达标。托管 CI 的 Linux 和 Windows 作业在获取固定依赖时认证失败。详见[验证范围](VALIDATION.md#candidate-290)和[路线图](ROADMAP.md)。

| 范围 | 当前能力 | 待验收 |
| --- | --- | --- |
| 记忆 | 显式保存与版本化更正、身份筛选、来源引用与撤回。普通归档候选须将主体和取值写在同一条正文中，确认前仍需对照原文。本人可按属性授权[自动归纳私有偏好](contracts/memory-consolidation.md#按成员批准私有偏好归纳)，默认关闭。统一 `recall` 可按问题召回当前私有记忆、已发布事实和同 Key 的归档问答，也可按精确版本回读。[记忆契约](contracts/memory.md) · [API](API.md) | 真实任务与归纳模型质量 |
| 知识 | 工作空间命名库、异步入库、固定版本与来源、评审和显式发布。[目录同步](API.md#手动同步目录)按批核对字节未变文件的发布记录。现行知识可按多维适用标签取证。Wiki 和图谱默认开启，按库、按类型配置，文档发布时排队构建。[API](API.md#工作空间知识库) · [派生生命周期](design/derived-knowledge.zh-CN.md) | 真实任务，Wiki 和图谱质量及灰度 |
| Skill | 可从固定知识或 Learning 版本起草。审核绑定选定依据与精确包。同空间其他成员可使用显式发布的方法，原经验仍私有。受管项目可安装、更新和回退。开启新会话前须显式刷新，在线复核来源。[候选 CLI](SKILL-CANDIDATE-CLI.zh-CN.md) · [Skill 契约](contracts/skills.zh-CN.md) | 未见题跨端复用与独立核验 |
| 会话与反馈 | Claude Code 和 Codex 的插件可显式配置私有问答归档。真客户端已在公开合成环境验证同逻辑 Key 互读。轮末先写本地队列，再由后台投递和补投。可显式反馈、Retain 或请求 Improve。[客户端](CLIENTS.md#自动归档会话) · [#87](https://github.com/TheLudlows/Origence/issues/87) | 正式双场景试点与独立业务签认 |
| 检索 | AnySeek 负责全文、向量和一跳图候选，Origence 复核权限、版本与来源。普通查询优先交付预算内的现行知识。中英文关键词问句可在知识零命中时限定补查，同版知识分块在融合后整组分配候选名额，达到上限时提示核对。记忆因预算整组省略时会提示所需字节。宿主可按实际使用回写精确分块、记忆版本和原轮次。[证据包契约](contracts/evidence-bundle.zh-CN.md) | 中文开发集仍漏召同义和范围问法。业务容量与延迟待验 |
| 控制台 | 成员与部署管理员均可检索已发布知识、浏览带原文引用的 Wiki 主题、查询一跳图谱并打开固定版本。知识页支持弹窗建库、按扩展名识别上传格式和建议可编辑标题。成员可配置上下文召回范围与各来源预算，查看冲突及对应证据，并对私有归档轮次或引用记录反馈。部署管理员可在选定工作区检查归档和反馈，并管理内容、评审、Skill 和 Key。[控制台说明](../ui/README.md) | [#91](https://github.com/TheLudlows/Origence/issues/91) 冻结任务中的端到端核对 |

## 接入和运行

- Claude Code、Codex 和 CodeAgent 均可通过 Streamable HTTP MCP 接入。CodeAgent 由安装器注册用户级连接，私有归档 Hook 由 Claude Code 和 Codex 插件提供。[安装说明](INSTALLER.md) · [客户端接入](CLIENTS.md)
- 本地默认使用嵌入式 AnySeek，独立模式连接单独部署的 AnySeek。日常从仓库根目录启动，重启复用同一 `OC_DATA_DIR`。[记忆词项索引](contracts/memory-consolidation.md#统一召回)需要当前结构的新库。启动会拒绝不兼容的库，不迁移已有数据。只有其余结构均符合当前要求时，缺少整套派生结构的库才可运行普通作业。派生功能须使用完整结构。[运维说明](OPERATIONS.md) · [Windows 开发](WINDOWS-DEV.md)
- 单 Worker 为普通和派生作业分别轮转就绪工作区。知识入库和普通归档提取在模型请求前复核任务、权限和来源。[多空间积压、超时与恢复](VALIDATION.md#worker-pressure)使用 Linux 回环模型夹具。
- 私有轮次预留序号后，换幂等键修改未提交的输入也会冲突。重试须沿用原请求。[Linux 队列与恢复验证](VALIDATION.md#archive-operations)使用合成样本。[两小时并发验证](VALIDATION.md#soak-289)仅覆盖父提交，当前候选未复跑，也未完成原生 Windows 验收。
- SQLite 保存权威元数据与持久任务，AnySeek 保存可检索正文与会话，Blob 保存原件。同版本恢复需要配套数据。验证状态见[配套恢复](VALIDATION.md#paired-backup-recovery)，操作步骤见[运维说明](OPERATIONS.md#私有问答归档与配套恢复)。
- 私有会话、记忆及候选按逻辑 Key 隔离，轮换保留归属。部署管理员可在选定空间检查；已发布内容仍受权限与有效来源约束。平台提供归档与查询，Skill 发布不授予工具执行权限。企业身份与细粒度文档 ACL 尚未实现。[权限与角色](API.md#角色)
- Run 专属接口已退役。问答留在私有会话；上下文走 HTTP 或 MCP。AML HTTP 入口已移除，消息批次继续由[通用 Rust 库](API.md#消息批次-rust-库接口)提供。[Run 退役范围](contracts/runs.zh-CN.md)

正式试点与独立签认见 [#91 试点入口](../evals/pilot/README.md)。
