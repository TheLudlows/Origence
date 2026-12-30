# Origence · 当前验证

更新于 2026-12-30。按主题保留最近一次有记录的验证。每项结果仅对应所列环境和基线。当前能力与验收缺口见 [STATUS](STATUS.md)，旧记录见[清理前的固定版本](https://github.com/TheLudlows/Origence/blob/f41e27a41c5bf57d39510e67f7a2ab98a1339c78/docs/VALIDATION.md)。

## 目录增量核对与知识演进

2026-12-29，Linux x86-64，Rust 1.98.0，Node.js 24.22.1，Chromium 156.0.8078.79，Playwright 1.62.1。以 #283 `b33a1c02cca679f3c9a1bf71963b4a0c68161c0c` 为基线，产品改动 `20b7926`，AnySeek 3.4.1 固定 `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`。隔离新库，未使用生产资料。按[手动目录同步](API.md#手动同步目录)实际读写 20 份文件，共 101,504 字节。样本含中文值班规程、同服务英文审计要求、归档说明、PDF 附件和 16 个不同子目录的同名中英交接手册。

修复前已做到原样复跑零写入，但会逐件回读远端正文。下表来自回环代理对一次未变目录复跑的计数，含身份与评审策略请求。字节只计 GET 响应体。两次调试构建有并行工作负载，耗时仅为单次观察。

| 后端 | 请求数 | 正文回读次数 | 响应体字节 | 耗时（秒） |
| --- | --- | --- | --- | --- |
| 嵌入式，基线 → 修复 | 22 → 3 | 20 → 0 | 110,744 → 3,884 | 1.306 → 0.632 |
| 独立服务，基线 → 修复 | 22 → 3 | 20 → 0 | 110,744 → 3,884 | 1.738 → 0.299 |

两种后端均检查了以下行为。复跑仍逐文件计算本地摘要，核对发布状态不代表已经巡检原文存储。修复后新导入首次读取发布回执共 32.742 / 34.119 秒，观测到的 Origence 进程峰值驻留集为 177,100 / 129,192 KiB（独立模式不含 AnySeek 服务端）。

- 首次 20 份原件各发布一次，40 个 Wiki 与图谱分片均为 ready。原样复跑无写入、提取调用或分片代次变化。只改 `LedgerBridge` 中文值班规程，从华东运行组 30 分钟改为结算支持组 12 分钟。两个进程争用同一状态文件，第二个被拒绝。丢弃第一次成功受理的 HTTP 回执后重放，沿用同一资产、原来源绑定和已受理事件，仅产生 v2。仅该文档 2 个分片代次变化，新增摘要 1 次、实体提取 1 次和 Wiki 编译 2 次。
- 损坏 PDF 更新失败，现行 v1 保留。重复提交相同坏文件仍报告原失败作业。纠正为 180 天保留期后同 ID 发布 v2，并核对下载原件字节。
- 通过 HTTP 校验 Wiki 与一跳关系的现行版本、来源事件和原文件 UTF-8 字节区间。构建后的控制台通过真实 Chromium 登录、核验两类高亮、打开 v2 并另行上传一份归档说明的新版本。撤回值班规程 v2 后仅剩同服务独立的英文审计要求和对应一跳关系。MCP `recall` 不交付失效规程，`context_get` 仍能读取明确指定的 v1。重启后结果保持。目录复跑将撤回和控制台另行改版的两项报告为错误，余下 18 项未变，无自动重发。
- 另用嵌入式导入 101 份不同网点文本，原样复跑仅两次目录核对，分别检查 100 和 1 项。向首批注入 HTTP 503，100 项报错，末批 1 项仍确认未变。用原状态重试后 101 项全为未变，两次均无写入，状态文件字节保持一致。

Rust 格式、全目标 Clippy（拒绝警告）、UI 构建通过。以下定向 Rust 回归通过 1 + 7 项，目录脚本两种后端均通过。20 份文件与 101 份文件的实测是上述工具之外的本地扩展检查。Wiki、摘要与提取只接入本地固定响应，图谱使用原文显式声明。外部模型调用费用为零。真实模型质量、Windows、长稳和生产容量未验证。

```sh
cargo test --locked --offline --test local catalog::catalog_pages_preserve_visibility_ownership_and_rotation
cargo test --locked --offline --test local -- knowledge_review::derived_lifecycle:: knowledge_review::wiki_derived:: knowledge_review::graph_257:: --test-threads=2
python3 tools/directory_sync_smoke.py --binary "$PWD/target/debug/origence"
python3 tools/anyseek_smoke.py --anyseek-binary "$PEER_TARGET/debug/anyseek_server" --run python3 tools/directory_sync_smoke.py --binary "$PWD/target/debug/origence"
```

## 日常客户端的完整证据交付

2026-12-29，Linux x86-64，基于 #283 `b33a1c02cca679f3c9a1bf71963b4a0c68161c0c`。复用该头 Release 宿主（SHA-256 `090c2be27f87b74d2a5aaa204b208b2bb3587fa82938f0efb61c7e2d5b6785b2`）和固定的 AnySeek 3.4.1 `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`。仅修改插件交付，使用新库和合成业务资料。先冻结场景、范围和预算，再用相同输入比较两种后端。

- 冷链交接的默认 HTTP Context 先给现行第 2 版和已更正的个人偏好，MCP Recall 另附历史原话。并发区分现行和原话，跨 Key 私有查询、失效凭据、跨空间、错误环境、缺证和撤回均未泄露原文。服务不可达时停止现行查询，恢复后重试成功。
- 单个业务词命中一份已审核规程。HTTP 和 MCP 中第 1 版一段需 3,162 字节，第 2 版主条款和例外两段需 4,058 字节。各少一字节均整组省略，候选上限为一时第 2 版提示候选受限。原插件固定 2,400 字节，缩短查询无效。
- 两个版本、两种客户端事件、两种后端共 8 次现行查询。设置 `OC_DAILY_EVIDENCE_BYTES=6400` 后，原插件完整交付 0/8，新插件 8/8。逐条核对原文、固定版本、来源事件、标签和字节位置。新插件耗时中位数 104 ms，最大 212 ms，含 Node 启动。另 8 次 `sources` 仅显示摘录及定位。默认预算仍全部拦截这些超限样本。
- 在隔离目录实际安装插件，Codex 0.172.0-alpha.2 和 Claude Code 2.1.358 各连接两种后端。仅标注环境的双段第 2 版在 4 次回环请求中均逐字包含完整证据 JSON（3,513 字节）。固定响应只验证客户端发送内容。无授权模型，向量、混合检索及答案、模型引用、拒答、真实 token 和推理费用均未测。未验证 Windows 或生产负载。

6 项既有 SDK、HTTP、MCP 定向测试在两种运行配置中均通过，覆盖指定时点的个人事实、Learning 适用条件、权限与分组交付。其中使用 `open_service` 的用例连接内部夹具，只有 `open_archive_service` 随配置切换真实后端。日常入口回归两端通过，Node 9 项、试点 Python 58 项、Rust 格式和全目标 Clippy 拒绝警告通过。以下命令复跑插件的字节边界及双后端日常入口回归，`peer` 指向固定版本的独立服务。

```sh
node --disable-warning=ExperimentalWarning --test tools/*.test.mjs
python3 -m unittest discover -s evals/pilot
python3 evals/pilot/daily_check.py --binary target/release/origence --backend embedded
python3 tools/anyseek_smoke.py --anyseek-binary "$peer" --run python3 evals/pilot/daily_check.py --binary target/release/origence --backend external
```

## 四线集成的中文问句复查

2026-12-29，Linux x86-64。#277 的 `1ff119d7` 依次集成 #278 `c1cc2ac`、#279 `2033f19`、#281 `bed2b74` 和 #280 `4f98fe7`。四线合并点 `6befb69`，AnySeek 固定 `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`。仅在新工作区发布 S1 v1 前三份合成文档，关闭模型。原始 `corpus.jsonl` 在 #277 和当前检出的 SHA-256 均为 `5a5787d8a97fa4cf6e10fbfda2e80334e9a9a219a872329a43c5ac006faa65aa`，与 v1 历史清单不一致。已核对前三条与 v2 逐字段相同。脚本固定 #277 文件摘要，不改原题、清单及标注。

两种调试后端（嵌入及独立 CI 夹具）在合并点均复现 HTTP Context 和 MCP Search 原问 0/6。分词后原始 AND 查询要求正文也含疑问词，且两个入口的补查范围不一致。统一受限问句处理后，两端均仅 `s1-001`、`s1-005` 召回，分别有 1 个知识候选、1 条实际交付和 1 条 Search 命中。两条均与 v1 原始事件、字节范围及逐字引文相符。两次对照词“审批”均能取完整条款和例外。撤回后 6 问和对照均无命中。跨月、否定、私有干扰和原词优先的 Rust 回归通过。

`s1-002`、`s1-004` 的改写和 `s1-003`、`s1-006` 的范围问法仍未取到证据。前者缺少可区分的共同词，后者含“部署”“例外”等正文未出现的限定词。未放宽为任意词匹配，未加入题目词典。此处仅记录开发集证据可得性，不计为答案正确或拒答通过。最终同头制品摘要、双后端与容器结果分列在 [#282](https://github.com/TheLudlows/Origence/pull/282)。

```sh
cargo test --locked --test local keyword_questions
python3 evals/retrieval/knowledge_smoke.py --binary target/release/origence
python3 tools/anyseek_smoke.py --anyseek-binary "$peer" --run python3 evals/retrieval/knowledge_smoke.py --binary target/release/origence
```

<a id="worker-pressure"></a>

## 单宿主多工作区与模型故障

### 普通归档取消与两类作业轮转

2026-12-29，Linux x86-64，Rust 1.98.0。以 #288 `67e946774c58450e05703e3b261454e9a2e518f8` 为基线，产品改动 `14ccb59`，AnySeek 3.4.1 固定 `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`。两项扩展回归均在基线失败。修复后下列 24 项定向测试通过，覆盖调用前取消、作业领取与重试、未完成作业恢复和原有权限检查。格式检查、全目标 Clippy（拒绝警告）和仅 SQLite 的库检查通过。

```sh
cargo test --locked --offline --test local -j 2 -- sqlite_store:: sqlite_ledger:: storage_recovery:: \
  workspace_archive_extracts_once invalidated_ingest_stops authority_changes_during_content_read \
  global_knowledge:: pre_derivation_instance_starts http_policy_and_worker_prioritize malformed_durable_jobs --test-threads=2
```

另用隔离新库进行以下本地检查。使用合成问答和回环固定模型响应，无外部模型费用。未验收真实模型、Windows 或连续两小时运行。

- 实际 `origence serve` 通过 HTTP 顺序提交三轮归档。首轮模型请求在途时取消。独立 AnySeek 用已有代理暂停第二轮原文响应，确认作业为 `processing`，调用 `POST /v1/jobs/{id}/cancel` 并读回 `cancelled` 后放行。第二轮模型请求由 1 次降到 0 次。嵌入式普通构建在第二轮排队时取消。另在隔离的嵌入式测试副本中只在 Origence 适配器收到真实 SDK 的 `read_groups` 结果后暂停返回，确认第二轮在 `processing` 时取消，放行后同样未收到该轮请求。暂停点未提交。两种模式前两项均取消且无结果，第三项正常进入 `awaiting_retain`。调用前复核与发包仍有竞争窗口。
- 用仓库的 `oc_jobs` 表、优先级索引和领取选择语句在 SQLite 3.53.1 复放交替到达的普通作业 A 和已就绪的派生作业 B、C。顺序从 `A0 B0 A1 B1 A2 B2 A3 B3 C0` 变为 `A0 B0 A1 C0 A2 B1 A3 B2 B3`。手工复核两种结构的查询，均为单表，仍在原事务领取。普通作业持续就绪时仍可阻塞派生作业。

### 原有入库与负载检查

2026-12-29，冻结 #283 `b33a1c02cca679f3c9a1bf71963b4a0c68161c0c`，复核代码和工具 `67c36bac1f85ee358b8cf863acf1c4fd2f30746d`。Linux x86-64 云测试机共享 4 核 CPU 配额、16 GiB 内存，进程文件描述符软限额 16384，Rust 1.98.0、Python 3.12。Origence 用 `cargo build --locked --offline --bin origence` 构建调试版，复编译 SHA-256 均为 `66f5440cb767ec55e87b45bd4f82181e9854a3fc6d535e320fc0adef01461e06`。AnySeek 3.4.1 固定 `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`，独立进程复用下文 SHA-256 为 `8bd055be…1131aa` 的本机构建。每端独立新库、单 Worker，HTTP 管理入口创建三个工作区，样本取 `evals/retrieval/corpus.jsonl` 的生产发布、回滚、备份三条合成规则，回环模型按控制信号延迟并返回固定内容。无外部模型请求。

- 暂停首个摘要，在 HTTP 请求取消作业或撤回来源得到确认后放行。两个后端原先每种操作均再发 8 次该文档的模型请求，修复后均为 0 次。作业已取消、资产读取 404、另一空间入库成功。该检查覆盖失效已可见时的后续请求，不保证复核与发包之间不存在竞争。
- 暂停 A 的第一项归档，排入 A 的另 8 项，再提交 B 入库、C 归档。放行前 1 项执行中、10 项待处理，A 每次模型调用延迟 350 毫秒。原先 A 的 8 项全在 B 和 C 之前，放行至 B/C 首次模型请求分别为嵌入 3.405/3.512 秒、独立 3.419/3.574 秒。修复后 B、C 都在 A 的下一项之前获处理，分别为 0.395/0.518、0.412/0.367 秒。
- 两端各注入一次模型 HTTP 503 和一次实际等满 45 秒的请求超时。任务均为 `failed / DEPENDENCY_UNAVAILABLE`，日志可分辨 HTTP 状态和超时，不含测试正文标记、地址和错误响应。故障时 ready 仍通过，已发布内容可检索，其他工作区不命中。排队作业在超时后完成，故障恢复后显式重试成功。在 1 项执行中、2 项待处理时强退 Origence，原库重启后 3 项都完成，重放两份归档回执不变，MCP 原文回读一致，其他工作区查作业 404。

两种模式在同机并行。每端 4 个客户端线程，24 批，每批每空间提交 1 轮归档、检索 1 次已发布规则，每 4 批每空间再入库 1 篇。无客户端重试。各端完成 72 次归档、72 次检索、18 次入库，初始三篇另计。逐批查询作业状态，最后检查三个空间最新知识和越界隔离。P95 按接口统计，单位毫秒，积压为轮询可见的未完成数，排空从全部请求返回后起算。

| 模式 | 归档 / 检索 / 入库 P95 | 提交窗口秒 | 最大积压 | 排空秒 | 结束时 RSS MiB / 打开文件数 |
| --- | --- | --- | --- | --- | --- |
| 嵌入 | 235 / 192 / 127 | 8.63 | 16 | 0.87 | 305 / 637 |
| 独立 | 269 / 169 / 118 | 8.26 | 14 | 0.79 | 宿主 129 / 26，AnySeek 165 / 629 |

另以同样方式跑 120 批，每端 360 次归档、360 次检索和 90 次入库，无意外失败。嵌入、独立提交分别用时 50.95、51.94 秒，最大观察积压 14、13 项。排空后嵌入进程的 RSS 393 MiB、文件描述符 2803 个，独立宿主 131 MiB、27 个，独立 AnySeek 267 MiB、2796 个。空闲 15 秒后三者句柄数未下降。仅重启 Origence，复查每端 450 项均为已完成，最新文档可查且范围隔离。嵌入进程句柄数降至 127，独立 AnySeek 仍有 2792 个。应监控持有索引的进程并预留句柄余量，本次短测无法判定长期变化。

轮转利用原有活动任务索引，数据库结构未变。领取时须检查当前优先级的活动行。单独用 Python SQLite 3.53.1 内存库、3 空间均分、每项 1 KiB 负载比较 11 次选取的中位数，在 1000、10000、30000 项就绪时分别约 0.22、2.72、25.73 毫秒，原全局 FIFO 约 0.003 毫秒。仅测选择语句，不能推算端到端处理能力。积压大时应先降低提交速率。

新增的取消和轮转测试在冻结版先失败，修复后以下 23 项通过。格式、全目标 Clippy（警告视为错误）及仅启用 SQLite 的库检查通过。手工复核两条单表选择和同事务领取更新，未新增跨表查询或外部 IO。

```sh
cargo test --locked --offline --test local -- sqlite_store:: sqlite_ledger:: storage_recovery:: \
  invalidated_ingest_stops local_host_http_mcp_models_and_recovery pre_derivation_instance_starts \
  http_policy_and_worker_prioritize malformed_durable_jobs archive_reservation_binds --test-threads=2
```

[归档耐久脚本](OPERATIONS.md#linux-私有归档耐久验证)用每批 4 轮、间隔 2 秒做短预检。请求 6 秒，嵌入和独立分别实测 7.971、7.749 秒。原目录 `--resume --seconds 2` 重新计时，分别 2.545、2.775 秒。四段均有强退恢复、排空及正常退出记录，均未达 2 小时。正式验收仍需最终集成精确版本双端各连续 7200 秒。旧版本时长不累计。未验证真实模型、生产容量、原生 Windows 或正式发布。

<a id="archive-operations"></a>
## Linux 归档预留、队列与恢复

2026-12-29，冻结候选 `1ff119d7a3160c5c589c0707ebe82e58db6b5fe8`，本轮代码和工具 `a2ff583`，AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`。Linux x86-64 云测试机，4 核 CPU 配额、16 GiB，Rust 1.98.0、Python 3.12、Node 24。全程使用隔离新库、合成问答与回环固定响应，未调用外部模型。

- 原版在嵌入式向量化失败、独立服务原生写入前失败时均返回 503。重启后，同键改正文 409，换键改正文却 200，作业被取代，原请求 409。修复后两种改写均 409，原样重试 200，原文保留，已授权的偏好归纳完成。无偏好计划时，在向量化中暂停并发改写，双后端均拒绝。单表查询仅读取现有请求摘要。
- 同机两个独立测试宿主进程共享同一 AnySeek，代理只同步首次建集合请求。冻结版与修复版各 5 轮，每轮各一端命中真实上游 `429 busy`，对外 503，另一端 200。保留轮次重试后两端各一条。另用 `--hook-recovery` 连续注入 429，Codex 的实际 Node Hook 在 599 ms 后带一条待投递返回。直接请求 503，后台首投和 5 次退避重试用尽，没有假回执。重启宿主后触发 SessionEnd，队列排空，HTTP 与 MCP 核对唯一原文。
- 两种模式的私有归档契约和 `--paired-backup --backup-parent /dev/shm` 均通过。备份和恢复逐文件比对 SHA-256。缺配套数据时启动被拒，完整恢复后核对原字节、两个版本、作业、来源、定位、跨空间拒绝、撤回和换钥。tmpfs 与工作区是两个文件系统，未模拟独立物理设备损坏。
- 默认 Rust 目标分两批执行，共 482 通过，11 项按声明忽略。独立服务另跑 `tools/anyseek_smoke.py --cargo-tests` 的 28 项全部通过，HTTP/MCP 读写、撤权、重开与诊断关联通过。格式、全目标 Clippy 拒绝警告、5 项插件与 4 项 Python 测试通过。

### 本轮 Linux 优化制品

校验时分支为 `8f91d83`，相对 `a2ff583` 只补充文档。Rust 1.98.0，`x86_64-unknown-linux-gnu`，Intel Xeon Platinum 8573C。按[构建步骤](OPERATIONS.md#固定-linux-制品)执行。Cargo 构建指纹显示独立 AnySeek 启用 `default,ordered-json,vb,zh` 和 `-C target-cpu=native`（本机为 `emeraldrapids`）。嵌入依赖的特征与额外 rustflags 为空。CI 独立夹具使用 Rust 1.99.1、无默认特征，未与该夹具对照，其他 CPU 及正式发放机器未验证。

| 本地制品 | SHA-256 |
| --- | --- |
| `origence`（含嵌入） | `ed17fb4f9bb5f9d80a65f3a5a188fa3d4c426002d60192bb5ecb7b4c66dd3b96` |
| `origence-skill` | `9ddb55029c124753f8c8a785d193d7d9e742958240aa2f0813e8ffc40e7deb62` |
| `anyseek_server` | `8bd055bed14eedd1946b1c2463dfa44ac200e910300882fbb0b46049011131aa` |

两种后端用以上制品复核 503、重启后换键拒绝、原样成功、授权归纳与配套恢复。独立服务的插件重开排空也通过。另用冻结版写入曾被接受的第二份正文，再用修复后的调试版打开原库，两种后端均允许已提交正文用原键或新键重放，回执不变，最早失败的输入仍为 409。

**中文问句未达标。** 各模式用独立新库发布 `evals/retrieval/corpus.jsonl` 的前三份文档，关闭模型，逐条将 `cases.jsonl` 的 `s1-001` 至 `s1-006` 原问送入 HTTP `/v1/context` 与 MCP `context_search`。每种模式两个入口均为 0/6，包含范围及例外问句。对照词“审批”均取到生产审批与测试例外所在原文。撤回 `release-policy` 后两入口均无该来源，对照词也无命中。仅覆盖上述输入，不能推断不同特征构建行为等价或不同。最终集成拟发包须复跑此切片。

### 容器与独立 TLS

冻结版干净构建 `build-inputs` 成功，完整构建因缺少 `examples/native_fixture.rs` 退出 101。补齐上下文后，干净输入阶段通过。云环境下载依赖时另遇代理证书错误。完整构建通过临时 BuildKit secret 挂载 CA 包。随后复用构建层，补入归档修复离线重编，核对 204 个输入文件与检出版本一致。未在无代理环境重建或发布。

| 构建对象 | SHA-256 |
| --- | --- |
| `rust:1.98.0-bookworm` | `82150a52ec202c1b14d7817e14516c392bb7f5cfebd88f1ed531cb37ebd39922` |
| `debian:bookworm-slim` | `8fc23199a66929a35c183c2592c022cd5a99f07fd512fc0e1b9cee4b7329fe2c` |
| 本地服务镜像 ID | `f415d6af83ba7d30edb38766d7ba461553c6ed17d395da77b21c0fe7c001072d` |
| 镜像内 `origence`（仅 host） | `1377a8ceafc395b0b94d3f94517e4021258674abea6e28b19c4125e3355460f6` |

冻结版仅 host 的宿主无法用 `SSL_CERT_FILE` 连接测试 CA 签发的模拟存活端点。修复后在 rootless Docker 隔离网络运行独立 AnySeek，通过反向代理分别终止对内和对外 TLS。未加载测试根时宿主拒绝启动。加载只读根证书后新卷就绪，停止并替换宿主、重启 AnySeek 后核对镜像内二进制摘要、文件、版本、撤回、轮换和 HTTP/MCP 原文。经 TLS 的中文切片同样 0/6，对照词及撤回通过。

### 合成负载下的边界

同机还有编译和测试。下表为调试宿主、每批 16 个并发写入、批间最短间隔 1 秒，每轮检查后台作业，每批 MCP 重放和读取一条。预先强制结束正在提取的宿主，重开核对原回执与作业。单次观测不代表生产容量。

| 后端 | 连续负载秒数 | HTTP 200 | 写入 p50 / p95 毫秒 | 观测待处理峰值 | 最慢排空秒数 | 索引进程采样最大句柄 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 嵌入 | 121.8 | 256/256 | 1419 / 4921 | 14 | 5.46 | 905 |
| 独立 | 124.3 | 256/256 | 1474 / 4404 | 13 | 5.81 | 1296 |

独立服务原库续跑新计时段 240.2 秒，624/624 返回 200。AnySeek 句柄曾从 2072 回落至 1538，宿主约 44。嵌入式另测软限额 1024，16 并发首批出现 503，低句柄数时也能发生，未判定原因。4 并发软限额 512 时，前 108 轮成功，随后一批 4 个 503。系统调用记录显示打开 AnySeek 原生 `.store` 时返回 `EMFILE`，批后只采到 383 个句柄。软限额调到 4096 后，在原库重启并开启新段，101.1 秒内 304 个新提交全部成功，采样峰值 1033。未据此推断上次失败的 4 个请求已自动投递。

2026-12-29 UTC，优化版嵌入和独立模式分别在 14:05:15 与 14:05:17 开始目标 259200 秒的持续负载。每种模式单工作区，每分钟 4 个并发写，逐批排空，本地固定提取响应延迟 200 ms。至 14:10:18，两者均连续采样约 301 秒，各 6 批 24/24 个 200，计时前的强杀与恢复均通过，未见作业终态失败。此时没有完成记录。云工作区不保证会话结束后进程继续运行。首段至第 5 批号（含，从 0 开始）的 JSONL 原始前缀 SHA-256 依次为 `c1d94f74f7fc45d7fbf4860a81e65cbbf3fb8e919be4c392632fe29062069a04`、`d994bfb32f92dfec2877c250a2dc3788628c3fef99dc323707191df13bde31f3`。

[操作、二进制核验与持续运行](OPERATIONS.md#linux-私有归档耐久验证)。中断后用同一目录续跑，单段计时从零开始。尚未验证连续 72 小时、原生 Windows、真实模型或业务试点。

## 普通归档候选的完整正文

2026-12-30，Linux x86-64、Rust 1.98.0、嵌入和独立 AnySeek `8b535a7`，使用隔离新库、合成问答和回环固定响应。以 #290 `f30844f7` 为基线，回放 `{"fact_key":"西港仓库交接班时间","content":"每天07:30"}`。HTTP、MCP 和 SQLite 作业结果均只剩时间。确认后按主体检索均为 0 条。同轮增加东港同一时间，两项误合为一条。

改为[完整正文契约](contracts/memory-consolidation.md#控制台写入与会话提取)后，分栏响应使提取作业失败，原问答保留。用两条完整正文重试原作业，两仓各一条候选。经 MCP 确认西港后，HTTP 重复确认复用作业，按西港主体查询两端各返回 1 条。其他 Key 不可读。重启后结果一致，撤回独立来源后不再返回该资产，原问答仍可读。

新增[定向回归](../tests/memory_consolidation/preferences.rs)在基线失败，在修复版验证了拒绝分栏、原作业重试和完整正文去重。19 项偏好与归档测试、2 项归档与记忆晋升测试和双后端[生命周期检查](../tools/lifecycle_smoke.py)均通过。仅含 `{"content":"每天07:30"}` 的响应仍可成为待确认候选，未自动保存。未运行真实模型，不能据此判断模型是否会完整提取或改善漏抽。

## 上下文与记忆组合验证

2026-12-29，Linux x86-64，Rust 1.98.0 调试构建，Python 3.12.14。从 #277 `1ff119d7` 合入 #278 `c1cc2ac0` 与 #279 `2033f191` 后，在组合提交 `77eb6d6f` 的隔离新库执行。两个后端使用同一 Origence 可执行文件，SHA-256 为 `592f8edc15a0e6d59f1b46b7a0ed09dd0bbc38d30da2ee1e04eb0c5295cb8e3d`。嵌入和独立 AnySeek 均为 `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`。结果仅覆盖这两条工作线。

[记忆回归](../evals/agent/context_memory.py)每轮归档本人明确批准的同一偏好。两端的 HTTP 与 MCP 结果一致。下表字节只计记忆组。默认混合 MCP 可能另有历史轮次。

| 重复支持数 | 仅查记忆及默认混合 MCP，字节 | 指定完整身份，字节 | 当前引用数 | 按版本核对的独立来源数 |
| --- | --- | --- | --- | --- |
| 6 | 1282 | 1299 | 1 | 6 |
| 7 | 1282 | 1299 | 1 | 7 |
| 62 | 1285 | 1302 | 1 | 62 |
| 256 | 1288 | 1305 | 1 | 256 |

- 当前引用指向最近的支持轮次及独立记忆来源。固定版本逐条核对原轮次、值和来源事件。先前 `54a7605` 的 62 条支持占 32447 字节，组合后可在默认 4000 字节内完整交付当前判断。预算比实际组大小少一字节时，单路与混合均整组省略并给出 `memory_budget:` 及所需字节。
- 同空间第二个 Key 首次查询只有 `memory_missing:`。写入 Markdown、plain text、plain text 后，当前保持两方及各自最新引文，固定 v3 有 3 条。两方共 1923 字节，1922 字节时整组省略并计 1 组冲突。按从新到旧的顺序撤回独立来源后，依次为冲突、Markdown、缺证，原问答均可读。
- [生命周期](../tools/lifecycle_smoke.py)两端各通过 7 轮会话、6 次 Retain、时点读取、并发重放、文档同 ID 修订、Wiki 和图谱引文、撤回及两次重开。每端 22 次回环固定响应。[冻结的 12 题](../evals/agent/README.zh-CN.md#独立上下文留出题-v1)各跑一轮，候选齐备下界及完整交付均为 8/10，17 条已交付引用均可核对，候选上限两题均提示。保留 `tight` 预期有误的记录。未运行真实模型，未计价本机算力，未验证 Windows、长稳、真实业务和正式试点。
- Rust 定向回归通过。证据包 15 项使用测试检索服务。偏好 18 项及混合引用清理 1 项另在嵌入和独立模式各执行一次，覆盖满额时拒绝普通新增、明确更正至 v257 及精确回读 v256。

复跑前切到待测提交并保持工作树干净，将 `PEER_TARGET` 指向固定版本的独立 AnySeek 构建目录。每次使用新的留出题输出目录。

```sh
set -eu
test -z "$(git status --porcelain)"
rev=$(git rev-parse HEAD)
cargo build --locked --offline --bin origence
bin="$PWD/target/debug/origence"
peer="$PEER_TARGET/debug/anyseek_server"
sha256sum "$bin" "$peer"
for script in evals/agent/context_memory.py tools/lifecycle_smoke.py; do
  python3 "$script" --binary "$bin"
  python3 tools/anyseek_smoke.py --anyseek-binary "$peer" --run python3 "$script" --binary "$bin"
done
python3 evals/agent/context_holdout.py --binary "$bin" --commit "$rev" --output "target/holdout-$rev-embedded"
python3 tools/anyseek_smoke.py --anyseek-binary "$peer" --run python3 evals/agent/context_holdout.py --binary "$bin" --commit "$rev" --output "target/holdout-$rev-peer"
export RUST_TEST_THREADS=1
cargo test --locked --offline --test local --test memory-consolidation -- evidence_bundle:: preferences:: automatic_preference_in_mixed_evidence
python3 tools/anyseek_smoke.py --anyseek-binary "$peer" --run cargo test --locked --offline --test memory-consolidation preferences::
python3 tools/anyseek_smoke.py --anyseek-binary "$peer" --run cargo test --locked --offline --test local automatic_preference_in_mixed_evidence
test "$(git rev-parse HEAD)" = "$rev"
```

## 私有纠偏、获批方法与受管安装

2026-12-29，Linux x86-64，Rust 1.98.0。基线 `1ff119d7a3160c5c589c0707ebe82e58db6b5fe8`，AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`，全程隔离新库和合成输入。修复前复现了以下问题。

- 原作者能下载私有 Learning 派生的获批包，同工作区其他成员得到 `NOT_FOUND`。无会话 Learning 详情还缺少所属逻辑 Key 检查。修复后验证新成员能取获批方法、不能读原经验或用它另存候选。作者轮换 Key 后保持原权限，撤回依据会阻断双方下载。
- 65 个不同 Learning 和轮次节点的支持链仍可完成发布。回归覆盖 64 个节点、不同路径共享同一轮次、65 个节点拒绝发布及读取、用存储夹具使共享轮次来源失效后隐藏原经验。
- 在 Linux 用 `prlimit` 限制独立 `origence-skill` 进程的文件大小，升级中断后固定记录仍指向 v1，旧文件却消失。分别在包文件和固定记录写入时触发 SIGXFSZ，检查旧版字节、离线停用、重新授权、升级与撤回。此检查未模拟断电。

`ce05a5d` 使用 Codex CLI 0.172.0-alpha.2 和 Claude Code 2.1.358。按[宿主交接](../evals/skill-handoff/README.md)运行，嵌入式和独立服务均通过。脚本记录两端实际输出，用 MCP 归档后提交反馈与保留请求。提议、核验和对话只使用回环固定响应，审批使用隔离的测试管理员。排障从 Claude Code 交给 Codex，报销从 Codex 交给 Claude Code。每个场景两臂的新任务题面摘要相等，无包时原生请求未携带指令，有包时观察到对应版本。Codex 完成只读 `context_get` 并将真实工具结果送入下一次请求，Claude Code 禁用工具。单独省略 Claude Code 的嵌入式复跑也通过，数据库交接明确为 `NOT_RUN`。

两端均通过原库重启、v2 → v1 → v2 新会话指令核对。离线刷新得到 `DEPENDENCY_UNAVAILABLE`。撤回 v2 后直接启动仍交付旧指令，受管刷新得到 `NOT_FOUND`，两种失败均未启动客户端。刷新后新会话不再加载该方法。v1 仍可发现但不会自动回退，撤回 Learning 事件后 v1 也拒绝下载。独立副本未变。两次回环 JSON 的 SHA-256 分别为 `524fc7a952cd7bca65ad90da4e40927fbf320c2b73c4743be4c080a3a23474fc` 和 `1cf68e93c2a60b38503559885e2d8054567cc363a181ca4fef00d0213c6fd8da`，重跑会生成新的会话与时间戳。

两项独立服务回归各通过 1 项，使用相同固定提交单独编译的 AnySeek 服务端（Rust 1.99.1）。`cargo fmt --all -- --check`、`cargo clippy --locked --offline --all-targets -- -D warnings`、`cargo check --locked --offline --no-default-features --features sqlite --lib` 均通过。

`RUST_TEST_THREADS=2 cargo test --locked --offline --all-targets -j 2` 通过 482 项，失败 0 项，默认忽略 11 项。另用该次输出中 `tests/anyseek.rs` 对应的默认特性测试程序（下方 `ANYSEEK_TEST`）串行补跑 8 项独立服务检查，全部通过。其余 3 项手工布局诊断、Windows、长稳和正式试点未运行。

```sh
python3 tools/anyseek_smoke.py --anyseek-binary "$PEER_TARGET/debug/anyseek_server" --run "$ANYSEEK_TEST" --ignored --test-threads=1
python3 tools/anyseek_smoke.py --anyseek-binary "$PEER_TARGET/debug/anyseek_server" --run cargo test --locked --offline --test local learning_counts_shared_and_nested_turns
python3 tools/anyseek_smoke.py --anyseek-binary "$PEER_TARGET/debug/anyseek_server" --run cargo test --locked --offline --test skill-workflow cli_pinned_asset_edit_review_publish_and_withdraw
```

[两臂对照](../evals/skill-handoff/README.md)复用试点的合成留出生成器，排除准备批次。本地预登记数据库排障和报销复核各 8 对，按题面批次摘要平衡顺序，预设每臂 32,768 上下文 token（含包）、1,024 输出 token、90 秒、最多两次模型请求和一次只读 `context_get`。没有独立保管人或获准的固定模型修订，授权外部模型预算为零。下列摘要仅标识本地工程预登记，正式试点须独立重新封存。

| SHA-256 对象 | 摘要 |
| --- | --- |
| 题面 | `d0b665b05a069dcc15def8f3794e9cfb2dfdced3bba2172185f07d537757eeab` |
| 答案承诺 | `d14b86b26bd6ca6e93512ccfc74df80ba9867e921c16c940383ca11876da189d` |
| 预登记记录（`BLOCKED`） | `52987d349d050e8c244c34504ace876a333b9eb6c0a84151a43a07e0d39133e6` |

`python3 -m unittest discover -s evals/skill-handoff` 通过 2 项，`python3 -m unittest discover -s evals/pilot` 通过 58 项。离线核对返回 `PLANNING_ONLY`，两类各 8 对均为 `NOT_RUN`。无真实模型调用或外部模型费用。实际业务成功率、重复纠正、退化、模型调用成本、人工耗时与独立签认均无结果。

## 集成候选的私有引用与宿主交接

2026-12-29，Linux x86-64，Rust 1.98.0，使用隔离新库和 AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`。在 `da6c9fd` 的回归中，本人授权自动归纳偏好，随后归档正式知识、私有事实和原轮次的混合引用。轮换 Key 后，无调用者清理在嵌入式及独立服务上均返回 `Forbidden`。修复后按同一已验证的逻辑所有者核对会话、原事件及请求摘要。首次修复复跑发现测试在写入反馈前就取得了历史快照。改为记录反馈后检查其 ID，再比较整轮历史。

`a1c2b42` 的下列两次测试各通过 1 项。Rust、HTTP 和 MCP 同范围、同一时点的证据一致。有效 Learning 经清理保留，异 Key 不可见。撤回事实后阻止新引用，历史与重试回执保留。归纳和 Learning 模型只使用本地固定响应。

```sh
cargo test --locked --offline --test local automatic_preference_in_mixed_evidence
python3 tools/anyseek_smoke.py --anyseek-binary "$PEER_TARGET/debug/anyseek_server" --run cargo test --locked --offline --test local automatic_preference_in_mixed_evidence
```

`6ab1a67` 的[真实客户端交接](../evals/skill-handoff/README.md)使用 Codex CLI 0.172.0-alpha.2 与 Claude Code 2.1.358。两种部署均观察到原生加载、重启后刷新、撤回后拒绝刷新和新会话中不再加载。Codex 完成只读调用，Claude Code 禁用工具。独立副本仍在。仅本地脚本响应，真实任务收益与正式签认未运行。[整合复跑和发布条件](../evals/pilot/RUNBOOK.md#product-gate)

在 `c87d187` 上，17 项偏好回归以两个测试线程共用同一独立 AnySeek 时，两次分别有 3 项、4 项在归档时返回暂时不可用。单线程逐库运行全部通过，测试内的并发更正仍执行。额外用两个真实 Origence 进程向同一服务并发首次归档，一方返回 200，另一方返回 503 后以相同请求重试得到 200。两方都只保存一份，重复提交的回执相同。此项验证有界恢复，不保证并发首写零失败。

在 `7365ef4` 提交的回归中，轮换 Key 后关闭并重开原库，两种部署均能精确读回混合引用和反馈并通过清理、撤回检查。使用上述两个原生客户端，服务离线时受管刷新返回 `DEPENDENCY_UNAVAILABLE`，重启后两端均加载。撤回后直接打开未刷新项目，两端仍将旧指令发送到回环端点。受管刷新返回 `NOT_FOUND` 并移除文件。两个失败分支都未启动客户端。撤回不清除已有上下文或离线副本。

## 上下文候选上限与问句补查

2026-12-29，Linux x86-64，5 个可见 CPU，Rust 1.98.0 调试构建，Python 3.12.14，Node 24.22.1。核对 #277 `1ff119d7a3160c5c589c0707ebe82e58db6b5fe8`，嵌入和独立 AnySeek 都用 `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`，独立服务用 Rust 1.99.1 构建。运行前在 `1f6e3ff` 冻结[合成题、预算和判据](../evals/agent/README.zh-CN.md#独立上下文留出题-v1)，数据 SHA-256 为 `a5089fe18808041b853b448dd17f01c968ec9eb1b14e1dad20b7adf24b085bd4`。每轮新建隔离库。HTTP 和 Streamable HTTP MCP 按题使用默认入口或指定单路，Rust SDK 另行回归。

| 每次 12 题，两种部署的计数相同 | 候选齐备下界 | 实际完整交付 | 已交付条目的精确定位核对 | 同版只交一部分 | 两题候选截断提示 |
| --- | --- | --- | --- | --- | --- |
| 基线 `1ff119d7` | 6/10 | 6/10 | 16/16 | 1 | 0/2 |
| 只改候选上限 `8017d1d` | 6/10 | 6/10 | 15/15 | 0 | 2/2 |
| 再加问句补查 `2ba67e2` | 8/10 | 8/10 | 17/17 | 0 | 2/2 |

- 齐备分母为需要具体来源的 10 题。另两题无依据或已撤回，均提示缺证。现行正文撤回后不再出现，个人记录和历史原话仍可单独读取。异 Key 私有访问、跨空间、空库和标签不匹配未见越界。引用逐条核对固定原文版本和字节、私有记忆版本或原轮次。候选齐备按同名额放宽字节后复查，未观测完整原生排名。
- 基线的中文整句只给个人偏好，英文整句无结果。补查后均能交付正式知识。余下两题只给一个候选名额。同一版主条款和例外均跳过，独立冲突文档仍可返回一份并警告受限。普通文本间的矛盾未自动判定。额外实跑两种后端的 Codex 提交 Hook，三份同环境合成发布文档超过两段上限时，两种 current 选择器均阻断并提示缩小范围，未启动真实客户端模型。
- 冻结的 `tight` 误判为超预算，实际整组 3857 字节可放入 4000 字节。保留原标签和失败记录。另用 3856 字节诊断，两端均整组省略并提示预算不足。未以该诊断替换原题。
- 基线与修复各跑两轮，交换顺序，中间版本各跑一轮。每种部署下基线和 `2ba67e2`各计 24 次主请求，排除建库和复查。嵌入式中位数从 38.7 到 44.1 ms，独立从 40.9 到 50.0 ms。两道补查题各部署共 4 次观察，知识全文请求由一次变两次，中位数分别从 27.4 到 58.6 ms、35.4 到 76.7 ms。小样本不作生产时延承诺。
- 加入记忆警告后，`54a7605` 在每种部署各复跑 12 题，计数与 `2ba67e2` 相同。单轮主请求中位数分别为 69.3 和 72.9 ms，未纳入前面的配对样本。
- 另用[重复支持和冲突回归](../evals/agent/context_memory.py)实跑私有偏好归档，使用固定抽取响应，不计入留出集。基线上同一成员 6 次报告偏好占 3832 字节，7 次占 4342 字节，默认记忆路由整组省略且无警告。62 次连 32000 字节也放不下。此时默认 MCP 仍交付 5 条历史轮次。`54a7605` 两端均在单路和混合查询提示 `memory_budget:`，62 次标明需要 32447 字节，按完整身份可回读。重复来源仍会占用上下文。另一 Key 最初只查记忆提示 `memory_missing:`，归档两条相反偏好后，1923 字节保留两方及引文，1922 字节整组省略并报告 1 组冲突。
- 两项 SDK 断言先在基线上失败，修复后通过。全目标 482 项通过，0 失败，11 忽略（8 项独立服务、3 项手动基准）。独立 AnySeek 契约另跑 28 项全过，MCP 冒烟两端通过。Python 45 项、Node 7 项、格式和 Clippy 通过。未下载模型或使用外部付费服务。仅离线验证回答适配器和计分。缺已批准的快照、回环服务和本地推理依赖。模型引用、最终任务、拒答、模型 token 与推理时延均未测，算力和总成本未知。未核验 Windows、长稳、真实业务和独立签认。

```sh
cargo fmt --all -- --check
cargo clippy --locked --offline --all-targets -- -D warnings
cargo test --locked --offline --all-targets -- --test-threads=2
python3 tools/anyseek_smoke.py --anyseek-binary "$PEER_TARGET/debug/anyseek_server" --cargo-tests
cargo build --locked --offline --bin origence
python3 tools/mcp_smoke.py --binary "$PWD/target/debug/origence" --local
python3 tools/anyseek_smoke.py --anyseek-binary "$PEER_TARGET/debug/anyseek_server" --run python3 tools/mcp_smoke.py --binary "$PWD/target/debug/origence"
python3 evals/agent/context_memory.py --binary "$PWD/target/debug/origence"
python3 tools/anyseek_smoke.py --anyseek-binary "$PEER_TARGET/debug/anyseek_server" --run python3 evals/agent/context_memory.py --binary "$PWD/target/debug/origence"
python3 -m unittest discover -s evals -p 'test_*.py'
node --test tools/daily_evidence.test.mjs tools/plugin-hook.test.mjs
```

## 控制台上下文与知识视图合并复验

2026-12-11，使用 Linux x86-64，将控制台 PR #269 的 `862f1b5` 与已含 Wiki 和图谱的 main `d8e6734` 合并复验。保留统一的 Wiki 和图谱入口。前端类型检查与 32 项 UI 测试通过，覆盖主题前缀、切库清理、固定版本、图谱与上下文冲突联动、会话反馈重试和角色隔离。7 项客户端归档与知识上传用例通过。Rust 源码和锁定依赖与 main 一致，Rust 1.98.0 格式检查通过。

```sh
npm --prefix ui run check
npm --prefix ui test
node --disable-warning=ExperimentalWarning --test tools/plugin-hook.test.mjs tools/knowledge-upload.test.mjs
cargo fmt --all -- --check
```

Chromium 156.0.8078.149 复跑 `ui/scripts/check-context-knowledge-browser.cjs` 和 `ui/scripts/check-console-session-browser.cjs`。使用合成回环 HTTP 验证原文 UTF-8 高亮、固定引用、角色内归档、导航和登录。

## 控制台上下文、Wiki 与会话反馈

2026-12-10，基于 main `b209f577c3fdf74330a858c219ee477339e21d9e`，Linux x86-64、Node.js 24.22.1、Rust 1.98.0。`npm --prefix ui run check` 和 `npm --prefix ui test` 通过，共 32 项 UI 测试，覆盖请求配置、冲突与证据联动、Wiki 库范围和固定版本、反馈转发权限与幂等重试。`cargo fmt --all -- --check`、`cargo clippy --locked --offline --all-targets -j 3 -- -D warnings` 通过。下列定向 Rust 回归通过 28 项。

```sh
cargo test --locked --offline --test local -j 3 -- evidence_bundle:: session_feedback:: wiki_derived:: --test-threads=1
```

Chromium 156.0.8078.79 和 Playwright 1.62.1 通过真实 Origence 与嵌入式 AnySeek，在 1440 和 390 像素宽度验证限定知识库和正式环境、混合检索降级、精确引文、Wiki 主题回读，以及回执丢失后只记录一次反馈。同工作区其他 Key 看不到该归档。部署管理员可回读反馈。Wiki 与记忆时点测试使用回环合成模型，另通过原文核验、撤回后重读、登录与导航、明暗主题和窄屏版本页浏览器回归。外部模型质量、生产数据和 Windows 控制台未在本轮验证。

## 长期记忆在 512 条后的词项召回

2026-12-29，Linux x86-64，Rust 1.98.0。核对 #283 `b33a1c02cca679f3c9a1bf71963b4a0c68161c0c`，嵌入和独立 AnySeek 均固定 3.4.1 `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`。使用隔离新库和自构业务数据，实际启动 Origence 调 HTTP 和 MCP。所有模型响应均为本机固定值或注入的 503。无外部调用费用，本机计算未计价。未验证真实模型、Windows、长稳或正式试点。

- 预先固定东仓交接清单。两个逻辑 Key 各自保存 540 个承运商的月台，分别用手工保存和 27 份 Retain 原文，每份 20 条。每次按返回的记忆 ID 升序，取第 1、128、256、511、512、513、514、530、540 位，用小写承运商代码查 memory 路由。两种后端上，`POST /v1/context` 与 MCP `recall` 一致。基线两类各命中 5/9，后四个探针均漏召。修复后各 9/9。附加完整身份始终各 9/9。第 540 位手工更正幂等重放仍是 v2，修复后普通查询能读到 42 号月台，v1 保留，撤回后当前值消失。其他工作区查不到。以上是边界探针，不能外推总体准确率。
- [库接口回归](../tests/memory_consolidation.rs)各写 513 条，检查唯一词、唯一词加公共词、更正、撤回和整份来源失效。唯一词计 1 条。公共词命中超过上限时计 512 条并提示截断。512 限制每类进入后续筛选的匹配记录数。宽泛查询可能访问更多索引项，另有写入与空间开销。复核展开后的单表查询、触发器及绑定参数。Python SQLite 3.53.1 对 1–32 个查询词的归纳、手工和手工限定身份三种形式共 96 个计划都使用 `oc_memory_term_lookup`。新宿主拒绝 #283 创建的嵌入测试库，退出码 1，两份 SQLite 文件摘要未变。未迁移。
- 两种后端重放[七轮月报和六条接驳费样本](../tools/lifecycle_smoke.py)。同键并发两次更正得到同一回执，停用授权后仍为 Excel v2。按四个时点读到 65、75、75、75 元。普通交接事实遇 503 后原问答可读，重启后重试原作业，显式选中候选后才召回。重放确认、再次重启换 MCP 客户端、同工作区其他 Key 隔离、撤回后原问答仍可读。以手册固定版本和摘要提交夜班经验，夜班标记精确匹配，白班标记 `unverified`，撤回后不再返回。每个后端该流程 17 次固定成功响应和 1 次 503。另测关闭模型，后台提取报 `DEPENDENCY_UNAVAILABLE`，手工记忆仍可保存、重启后召回及撤回。
- [偏好容量](../tests/memory_consolidation/preferences.rs)达到 256 条活动支持时，继续追加异值断言为 `superseded`，明确更正得到 v257，v256 仍能回读全部 256 条。保持既有授权、容量与冲突语义。

嵌入式 [context_memory](../evals/agent/context_memory.py) 的 41 次召回检查和 6 次版本证据核对通过。256 条同值支持在默认预算下使用 1288 字节，当前 1 条引用，固定版本 256 条引用。该次普通 MCP 召回耗时约 955 毫秒，调试构建与其他回归并行，不能代表生产延迟。异值冲突、少一字节整组省略和撤回后重算通过。

格式和全目标 Clippy（拒绝警告）通过。记忆归纳 26 项、初始化及证据和经验相关 21 项通过，独立服务另跑偏好子集 18 项通过。未重跑全套。下列命令使用上述版本的独立服务可执行文件 `$ANYSEEK_SERVER`。

```sh
cargo test --locked --offline -j 2 --test memory-consolidation
cargo test --locked --offline -j 2 --test local -- initialization:: evidence_bundle:: automatic_preference_in_mixed_evidence direct_experience_uses_workspace_basis
RUST_TEST_THREADS=1 python3 tools/anyseek_smoke.py --anyseek-binary "$ANYSEEK_SERVER" --run cargo test --locked --offline -j 2 --test memory-consolidation preferences::
python3 evals/agent/context_memory.py --binary target/debug/origence
```

<details>
<summary>获准提取模型的隔离复测入口</summary>

先用 `cargo build --locked --bin origence` 构建。仅在明确获准后配置环境变量 `OC_EXTRACTION_BASE_URL`、`OC_EXTRACTION_MODEL` 和端点需要的 `OC_EXTRACTION_API_KEY`。端点须支持 [JSON 输出](OPERATIONS.md)。以下命令在嵌入模式向该端点提交前述 7 轮问答与 6 份原文，可能产生费用。每项作业沿用夹具 20 秒等待上限，超时需与语义错误分开记录。本轮仅以回环固定响应跑通命令。

```sh
PYTHONPATH=tools python3 - <<'PY'
import os
from pathlib import Path
from lifecycle_smoke import Host, ReviewFixture, check_dates, fixture_directory, isolated_env, private_history

with fixture_directory("memory-check-") as root:
    env = isolated_env(str(root))
    env.update(OC_ENABLE_MODELS="true", OC_EXTRACTION_BASE_URL=os.environ["OC_EXTRACTION_BASE_URL"],
               OC_EXTRACTION_MODEL=os.environ["OC_EXTRACTION_MODEL"],
               OC_EXTRACTION_API_KEY=os.environ.get("OC_EXTRACTION_API_KEY", ""))
    with Host(Path("target/debug/origence").resolve(), env, "", [], ("--local",)) as host:
        f = ReviewFixture(host, (root / "deployment-admin.key").read_text().strip())
        private_history(f)
        check_dates(f)
        host.check_stderr()
PY
```

</details>

## 起止日期和混合问答的回归

2026-12-29，Linux x86-64，Rust 1.98.0，#282 `5cc1e872` 与修复版调试构建。两版均用隔离新库，经 HTTP 在嵌入及独立 AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba` 上复测。每版每种模式 15 次回环固定响应，两个后端结果一致。

- [限时来源](../tests/memory_consolidation.rs)以每晚 100 元为原标准，临时 80 元的全文引文只报起点 2026-12-01。截止日 2026-12-31 后接“止”“生效”“开始执行”，基线依次写入 0、1、1 条。修复后均为 0 条，原文可读，2027-01-15 的身份查询与 Context 均取到 100 元。“推迟到 2027-02-01 生效”的 90 元规则仍在当天从 100 元切换。
- [混合问答](../tests/memory_consolidation/preferences.rs)把报告偏好和大阪办公地分别用句号、分号、`and` 和破折号连接。基线开启偏好后只保留前两种的办公地候选。修复后开、关各 4/4 返回一条候选，均须显式 Retain。含糊输入未自动写，敏感问答未调用模型，单独的合法偏好生成 v1。
- 另回放[既有七轮会话](../tools/lifecycle_smoke.py)的 `private_history`，每种模式各 3 次偏好和 4 次普通固定响应。问句与否定回到普通候选，过期的更正前提仍需确认，最终为 Excel v2。

格式、全目标 Clippy（拒绝警告）通过。记忆归纳定向测试在默认模式和独立服务夹具下各 7 项通过。未重跑全量。仅用自构样本，无外部模型费用，本机计算未计价。未评估实际模型、Windows、长稳或试点。时限仍按有限表达判断。

```sh
cargo test --locked --offline --test memory-consolidation -j 2 -- insufficient_or_fabricated retain_replays_and_materializes approved_attributes_apply ordinary_extraction_cannot forged_assertions_incomplete sensitive_turns_bypass ordinary_candidates_before
```

## 归档更正、限时事实和手册修订

2026-12-29，Linux x86-64，Origence `1ff119d7` → `a788350` → `0fb29bf`，Rust 1.98.0 调试构建，隔离新库。AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba` 使用嵌入模式和独立回环服务，后者按[手册](../evals/pilot/check_product.sh)用 Rust 1.99.1 关闭默认特性构建。两种模式分别回放[同一批自构样本和预期](../tools/lifecycle_smoke.py)，重复请求不另计。误写指不应生成事实却写入，或值、条件、时效错误。漏记指应写却没有正确事实。

| 入口 | 每种模式的观察 |
| --- | --- |
| 授权后归档 7 轮北区月报问答，末轮先停用 | 本人偏好从 Markdown 更正到 Excel。2 轮应写，5 轮不应写，误写 0、漏记 0。否定、问句和旧值过期的更正均待确认。仅答复出现偏好、停用后归档均只留候选。并发重放返回同一回执。异 Key 不可见。 |
| 显式 Retain 6 条夜班接驳费来源，每条固定输出重复事实 | 2 条应写，4 条不应写。基线误写 3、漏记 0。模型只报起点时，含“起至”“执行到”和 `through` 的限时规则都被写入，过期后仍返回 99 元。修复后误写 0、漏记 0，原文保留。2027-03-31 取 65 元，4 月 1 日、4 月 30 日和 2028-01-01 取 75 元。另测“推迟到某日生效”，首版修复误拦，最终保留该起点。 |
| 上传 Markdown、评审、并发显式发布、同 ID 更新 | 审批前发布返回 409。批准待发布时仍读旧版。更新后 MCP 只交付乙组 15 分钟条款，Wiki 和一跳关系均引用 v2。两次重开同库分别在撤回前后，撤回后不再交付 v2，也不回退到甲组 30 分钟条款。独立备件手册的两个派生代未变。撤回私有更正来源后仍可读原问答与 v1。 |

对[私有偏好](../tests/memory_consolidation/preferences.rs)另做隔离 HTTP 复验。先提交 “I prefer Markdown for my reports. My office is in Osaka.”，再连续 62 轮提交第一句，最后手工保存 plain text、撤回并显式 Retain plain text。每次使用 64 个固定响应。

| 检查 | 冻结基线，嵌入模式 | 修复后，嵌入和独立模式 |
| --- | --- | --- |
| 混合问句 | `needs_confirmation` 且无候选 | `awaiting_retain` 保留大阪办公地候选，未写长期事实。 |
| `reports` 仅查记忆 | 第 6 轮 3,832 字节，第 7 轮 4,342 字节超出默认预算。第 61 轮 31,937 字节，第 62 轮超过 32,000 字节上限，交付为空。 | 第 7 轮 1,282 字节，第 62 轮 1,285 字节。当前值只引用最近支持，精确读取 v62 保留全部 62 条。 |
| 撤回手工记忆后显式 Retain | v63 旧值复现，63 条证据，结论冲突。 | v63 结束旧自动证据，v64 只有 plain text 和一条显式引文。重启后撤回该来源，当前为 404，v1 仍可查。 |

另用同一身份同时保留自动及显式事实。已登记属性使用普通写入接口返回 409，原冲突保持。经语义接口确认后，只结束自动证据。两种后端的目录 CLI 回放均通过，包括变更重放、并发版本冲突、解析失败、回滚和重开。逐项复核新增查询和更新，仅操作当前工作区、成员所属主题的单表事实，在现有事务内按版本结束自动证据。

会话与手册样本每次完整回放有 22 次本地固定响应，含 5 次偏好提取、2 次候选提取、6 次事实归纳及各 3 次摘要、图提取和 Wiki 编译。一跳关系使用原文声明。未调用外部模型，提供方费用为 0，本机计算未计价。未验证真实模型质量、Windows、长稳或正式试点，脚本中的审批仅用于测试。

[日常链路](../evals/pilot/daily_check.py)在中间构建并行负载下，嵌入模式首次冷查 1,701 ms 超时，重试才返回缺证。最终 `0fb29bf` 单独复测，撤回并异常重启后首次冷查分别为嵌入 1,266 ms、独立 1,228 ms，均返回 `MISSING`，没有重试或交付旧证据。两个宿主并发归档分别收到 HTTP 503 后重试 200、首次 200，各留一份原件，重放稳定。未消除并发首写重试或验证冷查时延上限。

`0fb29bf` 格式和 Clippy 检查通过，Rust 全量 482 项通过，0 失败，11 项按默认设置忽略（8 项独立后端专项与 3 项手工布局测量）。另在独立 AnySeek 串行跑偏好测试 18 项及混合证据清理 1 项，均通过。两种模式均验证到 256 条活动证据时仍可召回，普通新增被拒，明确更正可写成 v257，精确回读 v256 仍有 256 条。重复支持与异值共存时，撤回最新支持仍保留冲突，撤回该值的最后一条后恢复单值。

```sh
cargo fmt --all -- --check
cargo clippy --locked --offline --all-targets -j 2 -- -D warnings
cargo test --locked --offline --all-targets --no-fail-fast -j 2
cargo build --locked --offline --bin origence
python3 tools/lifecycle_smoke.py --binary target/debug/origence
python3 tools/anyseek_smoke.py --anyseek-binary "$PEER_TARGET/debug/anyseek_server" --run python3 tools/lifecycle_smoke.py --binary target/debug/origence
```

## 知识评审、历史版本和派生来源

2026-12-29，Linux x86-64，基于 main `884e078` 的 PR #274。Rust 1.98.0、Node.js 24.22.1、Chromium 156.0.8078.79、Playwright 1.62.1，嵌入式 AnySeek `8b535a7`。以下检查通过，包括 8 项库测试、10 项集成测试、32 项 UI 测试和 2 项客户端上传测试。浏览器使用已构建的控制台和真实 HTTP 服务，模拟策略回执丢失、策略读取失败与知识库列表加载失败后重试。目录同步在新库复验冲突、重放、回滚和重启。

```sh
cargo fmt --all -- --check
cargo clippy --locked --offline --all-targets -j 2 -- -D warnings
cargo test --locked --offline --lib --test local -- knowledge_review:: wiki_compile:: graph::
cargo build --locked --offline --bin origence
npm --prefix ui run check
npm --prefix ui test
node --disable-warning=ExperimentalWarning --test tools/knowledge-upload.test.mjs
python3 tools/knowledge_review_smoke.py --binary "$PWD/target/debug/origence"
CHROMIUM=/usr/bin/chromium python3 tools/knowledge_review_smoke.py --binary "$PWD/target/debug/origence" --browser
python3 tools/directory_sync_smoke.py --binary "$PWD/target/debug/origence"
```

合成新库覆盖已拒绝、准备失败和已批准后被替换的旧修订，固定历史版及原件，强制评审下恢复 Markdown，重复或竞争发布，作业恢复和来源撤回。暂停 Worker 后立即核对 Wiki 和一跳关系，失去依据的结论停止交付，独立支持的其他结论保留。Wiki 和向量排序使用回环确定性响应，图使用显式声明。未评价真实模型语义质量或业务收益，未在 Windows 本地复验。独立 AnySeek 部署及本次构建记录见 [PR #274](https://github.com/TheLudlows/Origence/pull/274)。

## 控制台 Wiki 和图谱

2026-12-10，以 main `b209f577c3fdf74330a858c219ee477339e21d9e` 为基线。Linux x86-64 使用 Node.js 24.22.3、Rust 1.98.0、嵌入式 AnySeek 和新建测试库。32 项 UI 测试及 8 项定向 Rust 集成测试通过。覆盖工作空间隔离、成员与部署管理员代理鉴权、Wiki 主题前缀、环境筛选、原文固定版本和来源撤回后立即停止返回相关结果。新 SQLite 查询只读当前库和策略修订的查找表，复用两次权威快照之间的 AnySeek 原文验证。

```sh
npm --prefix ui run check
npm --prefix ui test
cargo fmt --all -- --check
cargo clippy --locked --offline --all-targets -j 2 -- -D warnings
cargo test --locked --offline --test local -j 2 -- wiki_derived:: graph_257:: derived_lifecycle:: deployment_knowledge_search_is_knowledge_only_and_scoped --test-threads=2
```

Chromium 156.0.8078.129 通过回环 HTTP 夹具，在 390 像素成员页面与 1360 像素部署管理员页面操作 Wiki、切换适用环境、核对 UTF-8 引用、点击实体重查及打开固定历史版本。Windows、独立 AnySeek 部署和真实模型的主题质量未在本轮验证。

## 控制台知识检索

2026-12-10，基于 main `da727a8`，Linux x86-64、Node.js 24.22.1、Rust 1.98.0。`npm --prefix ui run check` 与 `npm --prefix ui test` 通过，31 项 UI 测试覆盖按库和适用环境构造请求、编辑条件后清除旧结果、错误与重试、固定版本及管理员转发权限。

`cargo test --locked --offline --test local -j 3 deployment_knowledge_search_is_knowledge_only_and_scoped -- --nocapture` 通过。使用新建 SQLite 和回环 AnySeek 夹具，覆盖知识路由、命名库命中、工作区隔离、成员拒绝和混合路由拒绝。`cargo fmt --all -- --check` 与 `cargo clippy --locked --offline --all-targets -j 3 -- -D warnings` 通过。

Chromium 156.0.8078.79 用回环 HTTP 夹具验证 1360 与 390 像素宽度上的检索、原文字节高亮和固定版本。另以真实 Origence 和嵌入式 AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba` 在两个合成工作区验证了成员和管理员的同库检索、原始引用及固定版本，模型关闭。Windows 和模型检索质量未在本轮验证。

## Wiki 和图谱默认开启

2026-12-10，以 `da727a8` 为基线，使用 Rust 1.98.0、嵌入式 AnySeek 和新建测试库。覆盖未配置的知识库在上传发布后分别排入 Wiki 和图谱任务、库内取证、显式关闭、重新开启后已有文档的入队边界、记忆晋升的发布路径及作业恢复。Wiki 使用本地模型夹具，真实模型质量和独立 AnySeek 部署未在本轮验证。

Windows x86-64 的格式检查、Clippy 和 `local` 集成测试通过。215 项通过，0 项失败或忽略。运行中的 API 占用主构建目录的可执行文件，测试使用独立产物目录。记忆晋升用例另行定向复验通过。

```powershell
cargo fmt --all -- --check
cargo clippy --locked --lib --bins --test local -j 4 -- -D warnings
$env:CARGO_BUILD_BUILD_DIR = Join-Path (Get-Location).Path 'target'
cargo test --locked --test local --target-dir target/derived-default-windows -j 4 -- --test-threads=4 --quiet
```

Linux x86-64 在 `rust:1.98.0-bookworm` 容器中定向复验通过，8 项通过、0 项失败或忽略、207 项未选中。使用只读的测试源码副本和 Cargo.lock 固定的 AnySeek 提交。

```sh
CARGO_TARGET_DIR=/tmp/origence-target CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0 \
  cargo test --locked --test local -j 4 -- derived_lifecycle:: wiki_derived:: graph_257:: memory_promotion::publication::reviewed_promotion --test-threads=2
```

合入基线 `69107d0` 后，Windows MSVC 的格式检查和 9 项定向集成测试通过，0 项失败或忽略，207 项未选中。复验同时覆盖管理员的知识检索。沿用上文的 Windows 独立产物目录。

```powershell
cargo test --locked --test local --target-dir target/derived-default-windows -j 4 -- derived_lifecycle:: wiki_derived:: graph_257:: memory_promotion::publication::reviewed_promotion deployment_knowledge_search_is_knowledge_only_and_scoped --test-threads=3
```

## 控制台知识上传与建库

2026-12-10，#266 基于 `f41e27a41c5bf57d39510e67f7a2ab98a1339c78` 在 Linux x86-64、Node.js 24.22.3 和 Rust 1.98.0 上验证。类型检查和 30 项 UI 测试通过，覆盖格式识别、文件名标题、建库后选中新库及成员和管理员入口。Chromium 156.0.8078.129 与 Playwright 1.62.1 通过回环夹具验收桌面和窄屏的建库、Markdown/PDF 上传、标题保留、非法扩展名拦截和入库失败重试。Key 管理浏览器脚本仅做语法检查，未接真实后端。[#266 的验证记录](https://github.com/TheLudlows/Origence/blob/a6314fea6a04923ec4eb133480cb95a22a20ccf6/docs/VALIDATION.md#2026-12-10--控制台知识上传与建库)

## 安装与客户端

- **2026-12-10，CodeAgent 安装**：Windows 11、Rust 1.98.0 debug 构建、嵌入式 AnySeek、Node.js 24.13.0。CodeAgentCLI 1.2615.02.06、Claude Code 2.1.332、Codex 0.165.0 的安装器冒烟通过。CodeAgent 验证用户级 HTTP MCP 连接、环境变量引用保留、重复安装、卸载、注册表还原及仅选 CodeAgent 时跳过私有归档。真实模型会话内工具调用、Linux 和生产网络未验。CI 未安装 CodeAgentCLI；该专项须显式传入已安装的客户端。见[安装说明](INSTALLER.md)。
- **2026-12-09，会话后台投递与并发**：Linux x86-64、Node.js 24.22.3、Rust 1.98.0，同步含 #260 的 `5c64bf7b7dd40cf5d7ed8cabda98c6f71745b2a2` 后复验。Node 检查 9 项、`turn_sync::` 真实 HTTP 回归 1 项通过，覆盖回执写入与下一轮并发、服务不可用、丢回执、幂等恢复、隔离及重开。该轮未验证原生客户端交互或生产负载。

```powershell
python -B tools/installer_smoke.py --binary target/debug/origence.exe --claude "C:\path\to\claude.exe" --codex "C:\path\to\codex.exe" --codeagent "C:\Program Files\CodeAgentCLI\codeagent.bat" --allow-windows-user-env
```

```sh
node --disable-warning=ExperimentalWarning --test tools/plugin-hook.test.mjs tools/knowledge-upload.test.mjs tools/daily_evidence.test.mjs
cargo test --locked --offline --test local -j 2 turn_sync:: -- --nocapture
```

## 统一召回与精确回读

2026-12-09，Linux x86-64、Rust 1.98.0，使用嵌入式 AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba` 和新建合成库。验证关联 #263，从 `be1db847a487a1b809914b0bdfebff2096538e34` 的旧入口盘点开始。真实 HTTP / Streamable HTTP MCP 覆盖统一召回、旧 POST 返回 405、Key 与工作区隔离、轮换与撤销、私有记忆更正及撤回、精确版本与身份回读，以及业务时点与冲突。定向 Rust 46 项、事实归纳 7 项、MCP schema 3 项通过，真实进程 MCP 和私有归档冒烟通过。Windows、独立 AnySeek 服务运行和原生模型客户端未在该轮验证。

```sh
cargo test --locked --offline --test local -j 2 -- mcp_http:: workspace_access:: learning_loop:: evidence_bundle:: local_app::local_host_http_mcp_models_and_recovery --test-threads=1
cargo test --locked --offline --test memory-consolidation -j 2 -- --test-threads=1
cargo build --locked --offline --bin origence -j 2
python3 tools/mcp_smoke.py --local --binary target/debug/origence
python3 tools/private_archive_smoke.py --binary target/debug/origence
PYTHONPATH=tools python3 -m unittest tools/test_mcp_schema.py
```

<a id="paired-backup-recovery"></a>
## 同版本配套恢复

2026-12-08，在 #253 的 `e1e57437e543f0ab9aed5c087d5341be998d45cc` 上通过 Linux 嵌入式与独立 AnySeek 两条同形态恢复冒烟。覆盖缺少配套数据拒绝启动、原管理员及备用 Key 的权限、固定版本、原件字节、来源定位、隔离与撤回。本轮 Clippy 在依赖检查时被环境 SIGKILL；[该提交的 CI](https://github.com/TheLudlows/Origence/actions/runs/47985198927) 通过。Windows 原生、生产、S3、在线快照、异地恢复和断电未验。命令和切回步骤见[运维说明](OPERATIONS.md#同版本演练)。
