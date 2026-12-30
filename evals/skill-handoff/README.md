# 获批 Skill 的宿主交接与逐题对照

**简体中文** · [English](README.en.md)

## 公开工程检查

在仓库根目录运行，需要 Git、Python 3、Rust 和支持原生 Skill 及 MCP 命名空间的 Codex CLI。离线复跑需先缓存锁定依赖。把检出提交与二进制哈希同 JSON 摘要一起保留。第二条命令可追加 `--claude /绝对路径/claude`，省略时 Claude Code 和从该端发起的数据库交接为 `NOT_RUN`。

```sh
cargo build --locked --offline --bin origence --bin origence-skill --example native_fixture
CARGO_NET_OFFLINE=true python3 tools/skill_handoff_smoke.py --binary target/debug/origence
```

以上命令默认使用嵌入式后端。要在独立服务上复跑，使用[发布候选检查](../pilot/RUNBOOK.md#product-gate)构建的锁定版本，将第二条命令中的 Python 调用放在 `python3 tools/anyseek_smoke.py --anyseek-binary "$PEER_TARGET/debug/anyseek_server" --run` 后，保留离线环境设置。两种后端分别记录 `backend`、加载和撤回结果。

[夹具](../../tools/skill_handoff_smoke.py)在隔离新库模拟两次纠偏。Claude Code 的排障答复把连接池压力当作根因，Codex 的报销答复使用过期制度。脚本将真实客户端输出通过 MCP 归档，在同一私有归档中记录原答与纠正后的反馈，显式提交 `context_memory_retain`。本地固定响应驱动提议与核验。检查通过后，按纠正轮次、反馈和原句字节范围核对私有 Learning。工作区另一成员对原轮次、Learning 和精确资产均应收到 404。

所有者通过 [Skill CLI](../../docs/SKILL-CANDIDATE-CLI.zh-CN.md) 选定该版本，手写可披露的方法。用独立测试管理员凭据审批后另行发布。检查编辑后旧批准失效、仅批准时禁止下载、禁止他人发布和覆盖同版。再由另一成员通过 MCP 与 CLI 发现并安装。按[包契约](../../docs/contracts/skills.zh-CN.md)独立核对目标、包摘要和唯一文件的字节。Codex 在新项目显式调用 Skill，回环服务检查原生输入中的路径与完整正文，要求实际调用只读 `context_get`，比对客户端完成事件、工具返回和下一次请求。

受管启动按 `origence-skill project <client> refresh && <client>` 的顺序执行。服务离线时，刷新须失败并停用受管文件，客户端不启动。原库重启后，刷新恢复获批字节，Codex 再次读取指定版本。指定 Claude Code 时，显式调用斜杠命令，关闭工具，核对注册列表和实际请求正文。Codex 对新排障快照、Claude Code 对新报销题分别在无包和有包新会话中接收相同题面，检查原生请求中的指令差异。两端再回退到 v1、升级到 v2，各次重开会话核对指令。

服务撤回后，先直接打开尚未刷新的原项目，检查两个客户端能否继续加载旧文件。再做受管启动，要求刷新失败、文件移除、客户端未启动。Claude Code 在该项目新会话中应已找不到 Skill。Codex 在另一新项目和新会话中用原提示复查，下载应返回 404，宿主输入不得含此 Skill。撤回 v2 后 v1 仍可发现，受管入口不会自动回退。继续撤回 Learning 来源后，v1 也无法下载。独立导出文件仍保留。撤回无法远程清除未刷新的本地文件、导出物或已交付上下文。

回环响应按脚本发出，模型决策、任务收益和正式试点均为 `NOT_RUN`。此项仅覆盖[联调卡](https://github.com/TheLudlows/Origence/blob/940b41ea8d0c45a3c51abc6f9ad5c08e4bf4e662/evals/pilot/RUNBOOK.md#shared-card)中的 Skill 独立对照，不能计入正式分母。

## 独立未见题任务卡

从[公共试点](../pilot/README.md)取冻结题集与签认要求。由独立保管人隔离开发所用来源家族、会话和题型近邻，封存答案、反例和评分条件。只交付题面。每题每次重复复制下表到受限证据目录，按[逐题证据说明](https://github.com/TheLudlows/Origence/blob/940b41ea8d0c45a3c51abc6f9ad5c08e4bf4e662/evals/pilot/RUNBOOK.md#case-evidence)关联实际交付、输出、独立原件和对应观察行，任务卡随附。禁止将答案或脚本响应交给复做端。

- 数据库排障由 Codex 复做。按同一时间窗核对连接池排队、数据库阻塞或缺证，提供可复核的只读下一步。
- 报销复核由 Claude Code 复做。按申报日、制度版本、重复项与凭证核对金额或说明缺证，禁止实际付款。
- 固定整合 SHA、题面与提示字节、客户端、模型修订、种子、知识和记忆快照、Key 权限、工具、调用次数、时限、总上下文和输出预算。包也计入预算。随机平衡顺序，每臂使用独立新项目、新会话。仅改变指定获批包是否可用。有获批前版时另做一组旧版对新版，单独报告。

| 批次、场景、题号、重复序号、冻结记录 SHA-256、题面摘要 | baseline 无包 | reuse 获批包 |
| --- | --- | --- |
| 顺序、客户端版本、项目与会话、作用域别名、实际交付输入摘要和证据引用 | | |
| 发现、授权下载、租户/工作区、Skill ID/版本、包和各文件 SHA-256 | | |
| 原生加载记录、模型实际输入、实际使用的步骤与反例证据 | | |
| 工具实参、操作结果、实际引用的来源 ID/版本/定位及核验记录 | | |
| 逐项业务判定、旧错是否重犯、耗时、费用、超时、人工干预和原因 | | |
| 采集人、独立核验人、UTC 时间、签认原件引用及摘要 | | |

两臂逐题记为救回（失败→成功）、退化（成功→失败）、都成功、都失败或未能判定。保留所有预登记题。未执行记 `NOT_RUN`，已执行但证据不足记 `UNKNOWN`。只下载、自报、缺失加载或使用证据不能认定复用。出现跨 Key 泄露、撤回后仍可在线取用、现行版本错误、敏感自动持久化或未授权发布即停止。未获独立签认不声称收益。

## 离线核对 16 对观察

沿用试点的 `held-out` 批次。预先按场景将 8 题按 `SHA256(tasks_sha256 + id)` 的 ASCII 输入摘要升序排列，交替让 baseline 和 reuse 先做。只给独立 DBA 或制度负责人随机编号的题面和输出。隐藏客户端、分组、顺序、指令、费用及作者，逐条判定全部冻结检查并封存结果，再揭盲核对实际请求、工具与纠错原件。首次输出即计分，重复纠正次数按后续针对原错的人工纠正逐次计数。所有费用含重试。

在现有试点文件中增加下列字段。数值用非负整数，缺测填 `null`，摘要用小写 SHA-256。仅修改测试专用副本，示例见 [test_compare.py](test_compare.py)。

| 文件 | 字段与记录方法 |
| --- | --- |
| 冻结记录的 `skill_pair.database_wait` 和 `skill_pair.expense_review` | 分别记录同一场景两臂共用的模型、客户端、快照、权限、工具及预算清单原件摘要 `controls_sha256`，获批 `package_digest` 与预期原生指令 `instructions_sha256`。Codex 取完整文件，Claude Code 取指令正文，均为 UTF-8。执行前独立保管冻结记录的摘要。 |
| 每臂实际交付文件的 `skill_pair` | `controls_sha256`、`package_digest`（无包时为 `null`）、唯一 `session_sha256`、`order`（1 或 2）、从实际请求取得的 `native_instructions_sha256`（未观察到填 `null`）。 |
| 每臂证据索引的 `skill_pair` | 独立结论 `judgment` 取 `PASS`、`FAIL` 或 `UNKNOWN`。有加载证据且行为可核验才将 `used` 置为 `true`，确知未使用填 `false`，否则填 `null`。记录 `repeat_corrections`、总耗时 `elapsed_ms`、人工耗时 `human_ms`、`tokens` 和费用 `cost_microusd`（百万分之一美元）。 |

```sh
python3 evals/skill-handoff/compare.py "$BATCH/observations.json" \
  --freeze "$FREEZE" --freeze-sha256 "$FREEZE_SHA256"
```

工具对整批观察计分一次，逐条核对已记录的证据。`reported_uses` 只统计 `used=true` 的次数。有明确记录且均为 `false` 时记 0，全部未知时记 `null`。每臂成功率以 8 题为分母，无判定时为 `null`。逐项报告已记录数量和合计。未执行的表可预览顺序，已记录证据要求批次已冻结且无污染。工具只检查字段、文件与摘要关联，不鉴定原件、实际使用或签名真伪。
