# 获批 Skill 的宿主交接与逐题对照

**简体中文** · [English](README.en.md)

## 公开工程检查

在仓库根目录运行，需要 Git、Python 3、Rust 和支持原生 Skill 及 MCP 命名空间的 Codex CLI。离线复跑需先缓存锁定依赖。把检出提交与二进制哈希同 JSON 摘要一起保留。第二条命令可追加 `--claude /绝对路径/claude`，省略时 Claude Code 为 `NOT_RUN`。

```sh
cargo build --locked --offline --bin origence --bin origence-skill --example native_fixture
CARGO_NET_OFFLINE=true python3 tools/skill_handoff_smoke.py --binary target/debug/origence
```

以上命令默认使用嵌入式后端。要在独立服务上复跑，使用[发布候选检查](../pilot/RUNBOOK.md#product-gate)构建的锁定版本，将第二条命令中的 Python 调用放在 `python3 tools/anyseek_smoke.py --anyseek-binary "$PEER_TARGET/debug/anyseek_server" --run` 后，保留离线环境设置。两种后端分别记录 `backend`、加载和撤回结果。

[夹具](../../tools/skill_handoff_smoke.py)仅在临时新库使用合成 Key 和人工编写的知识、步骤与审批样例。它核对来源哈希，检查编辑后旧批准和覆盖已发布版本都被拒绝，再由另一成员通过 MCP 和 [Skill CLI](../../docs/SKILL-CANDIDATE-CLI.zh-CN.md) 发现、在线下载并安装。按[包契约](../../docs/contracts/skills.zh-CN.md)独立核对目标、包摘要和唯一文件的字节。Codex 在新项目显式调用 Skill，回环服务检查原生输入中的路径与完整正文，要求实际调用只读 `context_get`，比对客户端完成事件、工具返回和下一次请求。

受管启动按 `origence-skill project <client> refresh && <client>` 的顺序执行。服务离线时，刷新须失败并停用受管文件，客户端不启动。原库重启后，刷新恢复获批字节，Codex 再次读取指定版本。指定 Claude Code 时，显式调用斜杠命令，关闭工具，核对注册列表和实际请求正文。

服务撤回后，先直接打开尚未刷新的原项目，检查两个客户端能否继续加载旧文件。再做受管启动，要求刷新失败、文件移除、客户端未启动。Claude Code 在该项目新会话中应已找不到 Skill。Codex 在另一新项目和新会话中用原提示复查，下载应返回 404，宿主输入不得含此 Skill。独立导出文件仍保留。撤回无法远程清除未刷新的本地文件、导出物或已交付上下文。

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
