# Origence · 文档入口

**简体中文** · [English](README.en.md)

Origence 为已有 Agent 提供可信上下文，让长期记忆、持续修订的知识和经过验证的方法能跨会话复用。全文、向量与一跳图检索由 AnySeek 提供，SQLite 保存权威元数据和持久记录，Blob 保存原始文件。

首版在企业内网面向研发与业务团队试点，首批客户端为 Claude Code 和 Codex。

## 从这里开始

| 要了解的内容 | 文档 |
| --- | --- |
| 构建与启动 | [项目 README](../README.zh-CN.md) |
| Node.js 管理界面 | [启动、配置与测试](../ui/README.md) |
| 产品定位、核心数据和阶段目标 | [产品路线图](ROADMAP.md) |
| 使用路径、目标架构与阶段验收 | [架构规划](design/agent-data-foundation.md) |
| 当前已实现什么、阻塞项与下一步 | [STATUS](STATUS.md) |
| 当前代码的组件、存储分工与一致性 | [实现架构](design/current-implementation.md) |
| HTTP、MCP 与公开库接口 | [API](API.md) |
| 配置、部署、故障处理与备份恢复 | [OPERATIONS](OPERATIONS.md) |
| 客户端接入（Claude Code / Codex / CodeAgent） | [CLIENTS](CLIENTS.md) |
| 近期验证结果与适用范围 | [VALIDATION](VALIDATION.md) |

目标架构描述要交付的产品，不作为能力已经实现的证明；当前进度只在 STATUS 维护，
近期验证结果统一在 VALIDATION 维护，领域契约不再复制阶段排期和历史测试数量。

## 实现时按需查阅

| 领域契约 | 负责的规则 |
| --- | --- |
| [知识管理与演进](design/derived-knowledge.zh-CN.md) | 来源增量同步、评审生效、Wiki 与一跳证据失效 |
| [长期记忆](contracts/memory-consolidation.md) | 显式 Retain、事实时点与自动私有归纳提案 |
| [记忆身份与语义](contracts/memory.md) | 身份、条件、版本、单值/多值与来源撤回 |
| [受控提取](contracts/semantic-capture.md) | 模型候选、明确授权、原文校验与持久计划 |
| [Improve / Learning](contracts/learning.zh-CN.md) | 显式反馈学习、适用条件与完整支持链 |
| [EvidenceBundle](contracts/evidence-bundle.zh-CN.md) | 分路召回、预算、冲突与引用 |
| [Skill](contracts/skills.zh-CN.md) | 私有候选、选定审阅包、批准、发布与分发 |
| [存储不变量](contracts/storage.md) | 身份占位、发布账本、原始证据与同版本恢复 |
| [消息批次](API.md#消息批次-rust-库接口) | 通用库接口、幂等和批次发布状态 |

[效果评估标准](Origence_%E6%95%88%E6%9E%9C%E8%AF%84%E4%BC%B0%E4%B8%8E%E5%AF%B9%E6%AF%94%E6%A0%87%E5%87%86.md)定义评估方法；可运行入口见
[evals](../evals/README.md)。它们不代表企业试点或竞品对照已经完成。

## 历史资料

[Run 退役记录](contracts/runs.zh-CN.md)说明当前替代入口，并链接历史盘点。

旧接入流水、已处理的架构审阅、字段盘点、依赖审计和逐阶段验收不再作为活动文档维护。
需要追溯时查看[清理前的固定版本](https://github.com/TheLudlows/Origence/tree/0a1a56c1da74e78be0118782b04a3f5a37251060/docs)。
带日期的原始验证工件可在[固定提交的归档](https://github.com/TheLudlows/Origence/tree/0a1a56c1da74e78be0118782b04a3f5a37251060/docs/evidence)中查阅。当前进度见 [STATUS](STATUS.md)。

根目录 [AGENTS.md](../AGENTS.md) 是单一项目执行规则，不维护翻译镜像。其余文档均有简体中文和英文版本，可使用页首链接切换。提交文档变更时同时更新两版，保持章节、表格、命令、参数、数值和验证结论逐项对应。代码示例和原始证据使用同一份内容。
