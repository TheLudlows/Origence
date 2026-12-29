# #91 双场景试点验收

**简体中文** · [English](README.en.md)

数据库排障由 Claude Code 首做、Codex 复做。报销复核由 Codex 首做、Claude Code 复做。两个方向已完成公开合成演练，正式未见题试点及独立签认仍为 **NOT_RUN**。[Issue #91](https://github.com/TheLudlows/Origence/issues/91)

| 要做什么 | 入口 |
| --- | --- |
| 核对发布候选在两种后端的行为 | [工程检查和发布阻断条件](RUNBOOK.md#product-gate) |
| 核对现行知识、历史原话、撤回和私有隔离 | [联调卡 100-80-18](RUNBOOK.md#shared-card) · `CALIBRATION_ONLY` |
| 关联冻结观察行、实际交付、输出及独立判定原件 | [现行 P6 核验](RUNBOOK.md#case-evidence) · `pilot.py check-evidence` |
| 核对冻结缺项和历史合成预检 | [冻结准备记录](FREEZE-READINESS.md) |
| 生成开发题或封存未见题、填写和核对评分表 | [执行手册](RUNBOOK.md#题集与评分表) |
| 查看真实客户端的历史公开预检 | [历史版本](PREFLIGHT.md) |
| 冻结条件、执行 P1–P7、恢复和清理 | [执行手册](RUNBOOK.md) · [冻结表](freeze.template.json) · [签认表](signoff.template.json) |
| 核对 PRD v0.3 条款和正式指标分母 | [A1–A7 对照](PRD-MAPPING.md) |
| 查看逐次结果、失败尝试和覆盖范围 | [验证记录](VALIDATION.md) · [原生加载 JSON](native-skill.windows.json) · [跨客户端复做 JSON](public-handoff.windows.json) |

**历史入口**　[已退役的 Run 证据](P6-EVIDENCE.md)保留 `p6_check.py` 和 `p6_bind.py` 的旧流程。现行试点不执行这两个脚本。
