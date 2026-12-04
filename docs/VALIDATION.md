# Origence · 当前验证

**简体中文** · [English](VALIDATION.en.md)

最近一次本地核验为 2026-12-04，代码基线按各节所列提交。2026-11-17 的验证记录已同步至 main
[`92258fc`](https://github.com/TheLudlows/Origence/commit/92258fc578bbdb1c21ca949ddbbcfb1729a5813a)。
最新本地检查见首节；后续历史结果只适用于各自注明的提交，不代表本次 CI 状态。
当前能力和后续工作见 [STATUS](STATUS.md)，本文只登记证据与限制。

## 2026-12-04 · 本机控制台默认管理员登录

基线为 `ead454b`。Windows 上用 Node.js 24.15.0 执行 `npm --prefix ui run check` 和 `npm --prefix ui test`，全部 30 项测试通过。新增的进程测试覆盖直接启动时读取指定实例的 Key、用固定密码登录并保留无账号库的启动方式，以及显式关闭自动配置。既有测试覆盖通配监听、公开 origin 和远程 API 拒绝固定密码。

在 Windows 上直接启动重建的 UI，连接真实嵌入式 Origence，验证管理员登录、会话恢复和经 UI 转发的就绪检查。另在独立合成数据目录和隔离的安装器状态下，通过 `origence-deploy` 验证管理员与仅工作空间 Key 两种模式，随后卸载测试部署。Rust 1.98.0 MSVC 的 `cargo fmt --all -- --check` 和 `cargo clippy --locked --offline --all-targets -j 4 -- -D warnings` 均通过。本节验证未覆盖 Linux 或安装器的 Agent 流程。

在基线 `599e46d` 上重放后，Windows 上的 Rust 格式检查、全目标严格 Clippy、`npm run check` 和 30 项 UI 测试均再次通过。UI 检查在临时副本中执行。

## 2026-12-04 · 工作空间成员 Key 与部署管理员查看（#225）

基线 `ead454bcdffbd29b25eebd0eb1a3881cadc51598`。同一工作区的两个逻辑成员可并存。成员自己的 Key 轮换保留原档案和幂等身份，单独撤销不影响其他成员。共享知识和经 Retain 确认的记忆可由同空间成员读取，其他成员不能读取原始会话、反馈、私有候选或未发布附件。部署管理员可跨工作区查看原始会话、反馈、提取候选、附件和 Skill 草稿。已审批的固定知识发布也验证了普通 Key 无法跨工作空间直读。确定性模型暂停夹具验证撤销后无迟到交付或发布。

`cargo test --locked --offline --lib --test local -- --test-threads=4` 通过 211 项单元和 197 项集成。格式、默认及仅 SQLite 全目标严格 Clippy 通过。`npm --prefix ui test` 通过 29 项。Chromium 真实宿主脚本 `ui/scripts/check-key-management-browser.cjs` 通过，覆盖签发、选择性撤销、成员自行轮换、两个成员登录同一工作区查看共享知识和各自归档，以及管理员查看 Skill 草稿。控制台合成浏览器 5 个场景通过。

使用真实嵌入式及独立 HTTP AnySeek 的 `tools/mcp_smoke.py` 和 `tools/private_archive_smoke.py` 均通过。成对同版本恢复覆盖旧凭据失效、恢复后的同空间成员隔离和各自会话回读。`tools/anyseek_smoke.py --embedded` 通过。数据、模型和客户端输入均为合成，未执行部署数据迁移、真实客户端试点或本地 Windows 验证。

## 2026-12-04 · 知识库与普通检索按工作区隔离（#216 P2）

基线为 `535a7a9a47adbc263c00d157fceb34eec1226257`。同租户两个工作区使用各自的 Key。批准共享版本后，Search、Resolve 和 Context Bundle 仍只返回当前工作区的内容。列表与发布 ID 直读继续检查审核状态，已批准副本可通过固定发布 ID 读取。并发下架阻断正在回读的共享副本。损坏的共享正文拒绝直读，本工作区检索仍可用。

`cargo test --locked --offline --lib --test local -- --test-threads=4` 通过 211 项单元和 197 项集成。格式、默认及仅 SQLite 全目标严格 Clippy 通过。`npm --prefix ui test` 通过 29 项。Chromium 合成验收检查了工作区知识侧栏、共享链接、管理员审核和下架。嵌入式与独立 HTTP AnySeek 上的 `tools/mcp_smoke.py` 均通过，验证显式共享读取和三种普通检索的隔离。

在 `5597c81` 上扩充同一合成夹具，加入另一租户的空工作区。该工作区的 Key 通过 HTTP 显式读取已批准发布得到 200 和固定 v1，撤回后得到 404。发布仍有效时，Search、Resolve 和 Context Bundle 均无命中；原同租户验收继续验证有内容的工作区只命中本地条目。`cargo test --locked --offline --test local global_knowledge:: -- --test-threads=4` 通过 1 项。

## 2026-12-04 · 收口记忆写入入口（#216 P1）

基线为 `b507f7a633436afd4d637da049d190ae19d7c44c`。真实嵌入式与独立 HTTP AnySeek 的合成验收中，三个退役写入路由均返回 404。按身份写入、确认语义事实、语义提取从 HTTP 完成。Retain 从 MCP 完成。语义提取保留独立冲突证据，原事实仍为版本 1。Resolve 返回已发布条目的对应来源。

两种模式均生成 2 条私有归档候选，工作区命中在确认前、确认 1 条后、撤回发布来源后分别为 0 / 1 / 0。并发重试沿用唯一发布作业，原始会话可回读。既有归档 HTTP、恢复和还原烟测通过。模型响应与输入均为合成。

默认和仅 SQLite 的全目标严格 Clippy、格式检查、`cargo test --locked --offline --lib --test local -- --test-threads=4`（211 项单元、198 项集成）及 `npm --prefix ui test`（29 项）通过。独立 AnySeek 的 `tools/smoke.py` 和 `tools/mcp_smoke.py` 通过。

## 2026-12-04 · 私有会话候选与显式 Retain（#216 P1）

基线为 `9e3fa57e5f6634e24ff76988f0303d5d2141876d`。固定合成模型在真实嵌入式与独立 HTTP AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba` 上给同一轮生成 2 条候选。完成提取后，工作区命中 0 条。通过 MCP 确认一条后，另一会话的 Search 与 Context Bundle 找到 1 条，未选中的候选命中 0 条。并发 HTTP 重放沿用原确认回执，两轮归档始终有 2 个提取作业，显式发布只有 1 个作业。撤回发布来源后命中为 0，原始问答仍可读。

模拟提取服务失败时，原始问答可继续读取，第二次模型调用完成同一提取作业。另一工作区、不同逻辑 Key 及部署管理员均无法读候选。生产轮换沿用原逻辑 Key，所以成功回执不变。不同逻辑 Key 的核对使用离线合成库替换活动凭据，保持工作区唯一活动 Key 约束。所有数据和模型响应均为合成，真实模型质量与生产负载未测。

`cargo fmt --all -- --check`、默认及仅 SQLite 的全目标严格 Clippy、`cargo test --locked --offline --test local -- --test-threads=4`（198 项）、独立 AnySeek 的 `tools/mcp_smoke.py` 以及 `npm --prefix ui test`（29 项）通过。另用 `CHROMIUM=/usr/bin/chromium node ui/scripts/check-console-session-browser.cjs` 验证管理员回读原归档和撤回独立发布来源。

## 2026-12-04 · 用 Retain 提交会话经验（#216 P1）

基线为 `9e3fa57e5f6634e24ff76988f0303d5d2141876d`。HTTP 和 MCP 的显式 Retain 共用同一作业入口。原会话 Improve POST 返回 404，状态读取仍由 `GET /v1/improvements/{id}` 提供。

- `cargo fmt --all -- --check`、`cargo clippy --locked --offline --all-targets -j 2 -- -D warnings` 通过。`cargo test --locked --offline --test local learning_loop:: -- --test-threads=2` 通过 23 项，`cargo test --locked --offline --test local -- --test-threads=4` 通过全部 198 项。新入口覆盖 HTTP、MCP 和 Rust 库复用回执、改变负载冲突、冻结反馈、跨工作区隔离、作业恢复、发布、撤回和 Learning 作为 Skill 证据。
- 用真实 Origence 二进制分别接入嵌入 SDK 和独立 HTTP AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`，在新建合成库验证直接 Retain 的跨协议幂等、冲突、发布和召回，以及旧 POST、越权、未配置提取模型和原始归档回读。反馈提炼成功由固定模型夹具覆盖。实际模型质量和生产负载未测。
- 在两种真实 AnySeek 模式固定查询 `seedalpha`、混合检索、关闭摘要。夹具含一条高词频、向量接近查询的记忆，以及带一跳图、向量较远的知识。4,000 字节时，开关图的 Resolve 和 Context Bundle 都返回相同的两个分块与固定来源，但开启图后知识分块在 Resolve 升到首位。235 字节时，关闭图的 Resolve 只交付记忆（228 字节），开启图只交付知识（190 字节），已渲染正文中没有图引用，响应图侧带仍有 2 条关系。Context Bundle 在该预算不交付分块。撤回知识来源后两个入口均只保留记忆。此对照保留 Resolve 的独立调用价值。
- 在既有长期记忆夹具通过 MCP 回读三类引用。已发布 Learning 的 `chunk_id`、版本和 locator 可精确归档。归纳事实 ID 和私有会话轮次 ID 冒充 chunk 时均被拒绝。以 `evidence_use=unknown` 和空 `used_evidence` 归档后仍可提交反馈，随后 Improve 记为 `evidence_use_unknown` 跳过，该批次未额外调用提议模型。

## 2026-12-04 · Run 后端退役与会话归档（#216 P0）

基线为合入盘点的 `377a02663b9306f1198a06cb9a332d7ec4dedcee`，项目所有者确认无实际部署、外部 Run 调用或必须保留的 Run 证据。验证使用新建合成库及其副本。旧 Run schema 启动时会被拒绝，回归核对文件字节不变。

- `cargo fmt --all -- --check` 与默认、`--no-default-features --features sqlite` 的全目标严格 Clippy 通过。`cargo test --locked --offline --lib --test local --test skill-workflow --no-fail-fast -j 2` 通过 420 项，覆盖退役路由、固定 Skill 来源、版本审批和撤回、权限、备份和恢复。
- `tools/anyseek_smoke.py` 和 `tools/private_archive_smoke.py` 在真实嵌入式和独立 HTTP AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba` 通过。独立 HTTP 还通过 `tools/mcp_smoke.py` 和 `tools/ui_smoke.py`。原生排名期间撤回来源时，正在执行的 Context 请求返回 503，重查只保留仍有效的私有证据。HTTP PDF 测试使用入库后的原文、页号和字节定位核对 Context 引用。
- 两个插件正式清单里的 Hook 命令均通过合成输入。两种 AnySeek 模式都验证了使用固定模型响应的 MCP 上报、归档、一次提取、重开后由另一会话召回，以及提取失败时仍可读取原问答。Node Hook 四项、Python 工具六项、离线评测 44 项和 pilot 52 项通过。未验真实模型质量或部署负载。
- Windows 完整生命周期套件复现首条 Codex prompt 的身份请求超时。改用一次认证的 `/v1/session` 后，服务端完成处理用时 10 毫秒，客户端 `fetch` 在 2,113 毫秒后仍未读到响应头。Hook 使用 Node 原生 HTTP/TLS 请求，保留 2 秒预算、作用域检查、有限响应和禁用重定向。候选结果见 PR 常规 CI。[旧链路诊断](https://github.com/TheLudlows/Origence/actions/runs/47245766226/job/144748527038) · [响应阶段诊断](https://github.com/TheLudlows/Origence/actions/runs/47249512564/job/144761325985)

## 2026-12-03 · Run 退役前只读盘点（#216）

静态盘点基于 #217 的客户端与控制台调整，协议范围来自实际 Rust 路由和 SQLite schema。`python3 -B -m unittest discover -s tools -p 'test_*.py' -v` 通过。在合成备份验证当前与已过时的修订、按工作区计数、冻结的已发布来源、撤回区分及拒绝相邻 WAL；脚本未改写测试文件。盘点时尚无实际部署调用或 Skill 依赖的核验依据。查看[盘点与门槛](contracts/runs.zh-CN.md#run-retirement-inventory)。

<a id="anyseek-native-group-withdrawal"></a>
## 2026-12-03 · 原生组 CAS 部分撤回（#214）

Origence 基线 `a4f9e8ad410b8c4dfff42d870fa6c99200f79e72`。嵌入式 SDK 和独立服务夹具均固定 AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`，包含 [原生撤回](https://github.com/TheLudlows/anyseek/pull/299) 和 [未受理的后端错误码](https://github.com/TheLudlows/anyseek/pull/300)。Linux 新建合成库。清理从同一组读核对候选和版本，保护图锚。无归档的本地集合走原生撤回。只有明确的 `group_withdrawal_unsupported` 才以原组版本替换保留成员。

使用同一份 64 分块发布快照各撤回一条。独立 HTTP 走实际 Origence 清理，经回环代理记录请求正文，WAL 字节含物理帧头。无归档集合的清理使用 3 个集合请求，写入正文 305 字节，WAL 新增 759 字节并仅包含一个墓碑。实际启用归档的集合共用 4 个集合请求，先收到明确拒绝，再提交 340,244 字节的整组替换。该拒绝的请求正文为 305 字节，只有替换追加 WAL，共 355,019 字节。两种后端重开都能读取保留正文，重试清理未追加 WAL。数据来自一次合成快照对照。复跑代码和原始结果见外层 `origence-202-evidence/p214_origence_archive_probe.py`、`p214_archive_probe.rs` 与 `p214_origence_native_archive_ab.json`。

- Rust 1.98.0 下，`cargo test --locked --offline --lib -j 3` 通过 228 项。嵌入式清理覆盖旧 CAS、图锚、保留记录的完整回读及重开后重试。`tools/anyseek_smoke.py --embedded --binary <origence>` 也通过发布、重放和重启。默认和仅 `host` 的全目标严格 Clippy 及格式检查通过。
- `cargo test --locked --offline --no-default-features --features host --test anyseek -j 3` 通过 7 项。用 `tools/anyseek_smoke.py --anyseek-binary <anyseek_server> --cargo-tests` 通过 8 项独立 HTTP 的真实引擎契约。同一夹具的 HTTP 和 MCP 冒烟通过。回环代理在组读后提交竞争写入，旧 CAS 返回 409。代理也在真正提交撤回后丢掉回执，下一次清理发现成员已撤回且没有重写组。普通 `rejected` 不能触发替换。
- AnySeek 用 Rust 1.99.1 运行 `cargo test --locked --offline -p anyseek --lib --no-default-features -j 3 group -- --test-threads=2`，30 项通过、2 项原有忽略。实际归档分区和模拟远端对象后端均拒绝原生撤回写入。未测真实 S3、原生 Windows 或生产负载。

同一独立引擎的 `scripts/record_service_smoke.py --server <anyseek_server> --section base` 也通过，包含部分撤回后的备份恢复与原回执核对。

<a id="anyseek-publication-group-cut"></a>
## 2026-12-03 · 普通发布恢复与清理组读（#202 P1.7）

Origence 基线 `f20d1a329c66cc38545a79cb4b3219ea631e5353`，嵌入式与独立服务固定 AnySeek `76ee730a8b8be6cf179b3dbddb6b814ea81fa12f`。普通发布按保存的输入校验完整成员。组版本和这些成员来自同一个 `group/read`。清理保留发现查询，核对发现的记录仍为该组成员，并以快照版本原子替换保留成员。

在 Linux 新建合成库验证。真实 AnySeek HTTP 在首次写入提交后丢掉回执。用旧操作日期重试时只产生一次组读，未再次组写。清理走发现查询、一次组读、一次组替换。代理在组读和替换之间向真实引擎提交竞争写入，随后原清理因 CAS 过期返回 409。已发布记录仍可读，从新切点重试清理成功。服务重开恢复、部分撤回保留向量、正文及图校验和租户隔离也通过。

- `cargo test --locked --offline --no-default-features --features host --test anyseek -j 2` 通过 7 项协议测试。使用 `tools/anyseek_smoke.py --anyseek-binary <anyseek_server> --cargo-tests --binary <host>` 通过 8 项真实引擎契约和 HTTP/MCP 冒烟。
- 默认构建的 `cargo test --locked --offline --lib -j 2` 通过 228 项，包括嵌入式向量及图组写回归。`tools/anyseek_smoke.py --embedded --binary <origence>` 冒烟和两种模式的 `tools/private_archive_smoke.py` 均通过。格式检查和默认、仅 host、仅 SQLite、无默认特性的全目标严格 Clippy 均通过。
- `cargo test --locked --offline --test local -j 2` 通过 211 项。最初的 Linux CI 中，两个向量身份回归的夹具直接写入组版本后仍返回可见序号 0。夹具现使用独立的发布水位，覆盖直接写入和 HTTP 提交，保留测试的 HTTP 写入次数断言。两项原失败用例与 8 项生产存储回归均通过。
- 组读仍返回完整成员。缩减回读字节需要与组版本绑定的完整内容摘要。原生部分撤回需要带组 CAS 的删除协议。未测原生 Windows、真实 S3 或生产负载。

<a id="anyseek-private-page-group-read"></a>
## 2026-12-03 · 私有会话分页批读（#202 P1.6）

基于 Origence [#208](https://github.com/TheLudlows/Origence/pull/208) 的 `9c471b3c832ca952d704cbf0db00373a3398ea7e`，使用 AnySeek `6f2107797277a645767d66983f239763be0a0c19`。继续使用原目录顺序和分页游标。每批有独立切点，最多 16 个组，拒绝的多组批次按顺序二分。已拒绝的单组、损坏的返回数据和授权错误整页失败。目录读取后撤回的组不返回，游标仍按最后检查的目录项推进。

Linux 真实 `GET /v1/sessions/{session}/turns` 在嵌入式与独立服务模式验证了 17 轮小页面，以及由 11 轮合成正文组成的超 8 MiB 页面。独立服务复核捕获到 16 组请求及尾轮结果。超 8 MiB 组读先收到 400，随后以 5 组和 6 组成功读取。组响应乱序返回 503。目录读取后、组读前在合成集合提交真实组撤回，确认该轮省略且 `next_after` 保持一致。

在 #208 合入后的 `main@66d6d94` 上复验，`cargo fmt --all -- --check`、15 项会话回归及两种模式的私有归档冒烟均通过。复跑 `tools/private_archive_smoke.py --binary <origence>`，独立模式增加 `--anyseek-binary <anyseek_server>`。本地运行只使用合成目录，原生 Windows 和真实 S3 在本次范围之外。

<a id="anyseek-private-turn-group-read"></a>
## 2026-12-03 · 私有会话单轮组读（#202 P1.6）

Origence 基线 `34beaf0cd5ee1a3b1e2112be8aa53ddb63576d1e`。嵌入式 SDK 和独立 HTTP 服务均固定为 AnySeek [#296](https://github.com/TheLudlows/anyseek/pull/296) 的合入提交 `6f2107797277a645767d66983f239763be0a0c19`。`Cargo.lock` 只更新 AnySeek 源引用。`host` 特性构建的依赖树不含内嵌 SDK。

真实 `GET /v1/sessions/{session}/turns/{turn}` 每轮只发一次组读，取代两次组版本请求和一次正文查询。集合配置检查仍单独执行。正文与投影成员、来源、序号、摘要、租户授权及交付前的权威核验继续生效。分页仍沿用原目录顺序并逐轮回读。

Linux 用 Rust 1.98.0 构建 Origence，使用 Rust 1.99.1 从合入提交构建独立 AnySeek。通过 `cargo fmt --all -- --check`、默认及 `--no-default-features --features host` 的 `cargo clippy --locked --offline --all-targets -j 2 -- -D warnings`。定向 `session_feedback::`（15）、`mcp_runs::`（3）和 `native_archive_orders_and_recovers_groups`（1）均通过。

在新建合成目录中，`tools/private_archive_smoke.py --binary <origence>` 使用嵌入式 SDK 通过，加入 `--anyseek-binary <anyseek_server>` 的独立模式也通过。覆盖重开、同版本配套备份恢复，以及 HTTP 路径的错组、错切点、缺组或成员、正文损坏、丢响应恢复、工作区 Key 轮换和依赖撤回。普通 CI 运行这两种冒烟。此次本地验收未覆盖原生 Windows 和真实 S3。

<a id="anyseek-cold-config-p19"></a>
## 2026-12-03 · 本地冷集合配置校验（#202 P1.9）

Origence 基线 `66d6d948066ed1928f88215147ab67c803236f6b`。嵌入式 SDK 与独立 HTTP 夹具均使用 AnySeek [#298](https://github.com/TheLudlows/anyseek/pull/298) 的合入提交 `76ee730a8b8be6cf179b3dbddb6b814ea81fa12f`。`Cargo.lock` 仅更新 AnySeek 源引用。

Linux 回环使用独立新建的合成目录。通过 10 项独立 HTTP 与 5 项嵌入式探针。只更换磁盘分区、保留原 Catalog 时，独立模式的 Info、点查及 Origence 就绪均返回 503，嵌入式拒绝启动。恢复原分区后，就绪和已发布资产读取均恢复 200。独立模式继续拒绝缺失分区、缺失或损坏的提交 WAL，以及损坏的 checkpoint 和所选索引组件。未引用的无效段不影响就绪。探针 `p19_cold_authority.py --fixed` 与原始数据 `p19_cold_authority_merged.json` 存于外层 `origence-202-evidence/`。

Origence 使用 Rust 1.98.0，独立引擎使用 Rust 1.99.1。`cargo fmt --all -- --check` 通过。默认和 `--no-default-features --features host` 均通过 `cargo clippy --locked --offline --all-targets -j 2 -- -D warnings`，`host` 依赖树无嵌入式 SDK。`python3 -B tools/private_archive_smoke.py --binary <origence>` 在嵌入式通过，独立模式增加 `--anyseek-binary <anyseek_server>` 也通过。未在本地运行原生 Windows 或真实 S3，本轮未测启动性能。

<a id="anyseek-cold-open-phases-p19"></a>
### 冷开分段测量

Origence `a6f9cc0e2866ab26653a5b65d0eb70c91025ca63` 与 AnySeek `76ee730a8b8be6cf179b3dbddb6b814ea81fa12f`。Linux 回环中每工作区通过正式发布入口写入 3 条合成记忆并封存 checkpoint。每轮复制新目录并重启进程，保留操作系统页缓存。原版每种模式和档位各运行 4 次。独立服务已通过 Live 后才计时 Origence 启动。首次搜索指就绪后的第一个关键词查询。时间为中位数，单位为毫秒。

| 模式 | 工作区 | 首次就绪 | 宿主 / 引擎 RSS（MiB） | 首次 / 后续搜索 |
| --- | ---: | ---: | ---: | ---: |
| 独立 HTTP | 2 | 503 | 39.0 / 43.4 | 1013 / 46 |
| 独立 HTTP | 8 | 1834 | 38.5 / 45.3 | 984 / 45 |
| 嵌入式 | 2 | 447 | 67.3 / 同进程 | 1049 / 48 |
| 嵌入式 | 8 | 1503 | 69.0 / 同进程 | 937 / 37 |

独立模式在首次就绪前分别发出 6 和 24 次 Info，每个集合只冷开一次。另一轮 HTTP A–B–B–A 对照在两边使用相同的计时点，每边 4 次，唯一构建差异为 SHA-256 依赖的优化级别。8 个工作区选中包共 57,779,984 字节，其中 `metadata.bin` 占 57,671,680 字节。两边搜索命中签名一致。

| 8 个工作区 | 默认调试构建 | 仅优化 SHA-256 依赖 |
| --- | ---: | ---: |
| 选中包文件认证 | 1204.55 | 52.89 |
| 索引读取器打开 | 25.92 | 31.40 |
| 空尾段初始化 | 163.67 | 165.03 |
| Record 冷开合计 | 1510.56 | 321.62 |
| Origence 首次就绪 | 1785.06 | 567.85 |

该对照用于识别调试构建中的成本来源。Release 数据见下节。两种正式入口重跑 10 项独立 HTTP 和 5 项嵌入式故障与恢复探针，均通过。计时探针及仅优化 SHA-256 的独立服务也继续拒绝同长度损坏和配置错配。复跑脚本、计时补丁和 JSON 保存在外层 `origence-202-evidence/`。本轮未测物理冷缓存、真实 S3 或正式 NVMe。

#### Release 空尾段延后实验

源码基线同上。Origence 使用 Rust 1.98.0 的 `host` Release 构建，AnySeek 使用 Rust 1.99.1 的独立服务 Release 构建，均采用仓库默认 Release profile。A/B 使用同一个带计时点的 AnySeek 二进制，仅切换探针中的空尾段延后。探针仅在本地无归档、有已封存检查点且无待重放后缀、待恢复派生前缀或活跃 TTL 的集合生效。每档两批独立合成数据，每批每种模式按 A–B–B–A 顺序测 4 次，共 8 次。Linux 回环和页缓存条件与上节相同。

| 指标 | 2 个工作区，立即 → 延后 | 8 个工作区，立即 → 延后 |
| --- | ---: | ---: |
| Origence 进程启动至首次就绪（ms） | 114.24 → 77.26 | 360.19 → 232.77 |
| AnySeek 启动至 Live 加上宿主就绪（ms） | 124.19 → 86.22 | 368.70 → 252.73 |
| 累计 Record 冷开（ms） | 48.81 → 23.27 | 242.12 → 113.39 |
| 累计空尾段初始化（ms） | 26.39 → 0.00 | 123.63 → 0.00 |
| 宿主 / 引擎 RSS（MiB） | 20.61 / 18.25 → 20.34 / 17.63 | 20.69 / 19.03 → 20.62 / 18.47 |
| 首次 / 后续关键词搜索（ms） | 277.94 / 20.06 → 230.78 / 19.38 | 193.49 / 19.73 → 185.53 / 19.27 |

表中取中位数，后续搜索先计算每轮 5 次的中位数。8 工作区两批各自的宿主就绪中位数为 340.59 → 245.50 和 415.18 → 231.36 ms。计入引擎启动后分别为 348.33 → 360.61 和 424.27 → 239.70 ms，单批端到端结果有波动。同一批内各档命中签名、Info 请求数和认证字节数一致。2 与 8 工作区分别认证 14,444,996 和 57,779,982 字节。

真实 HTTP 功能复验通过冷读、显式 checkpoint 后首写、首次组替换和普通写、并发两种首写只安装一次尾段、带 WAL 后缀重开、同操作回执和同长度损坏拒绝。模拟首次建尾失败时 WAL 字节保持一致，恢复目录权限后用同一操作成功重试。只加计时点的基线 Release 也能重开探针写过的集合并返回同一回执。延后将初始化成本移到首写，两次功能复跑中，首次组写建尾分别耗时 14.1 和 35.5 ms，首次普通写分别耗时 7.9 和 12.6 ms。纯组写重放保留延后状态，纯普通写重放仍会建尾，虽然可见序号保持不变。

探针保存在外层 `origence-202-evidence/`，没有进入产品代码。生产实现需显式区分只读封存视图与可写尾段，在普通写判定为新写后建尾，并覆盖后台压实、回收、崩溃恢复和 Windows。嵌入式 Release、物理冷缓存、真实 S3 和正式 NVMe 未测。原始数据为 `p19_cold_phases_release_defer.json`、`p19_cold_phases_release_defer_repeat.json` 和 `p19_tail_first_write_release_full.json`。

<a id="anyseek-readiness-p19"></a>
## 2026-12-03 · 启动与就绪检查去重（#202 P1.9）

Origence 基线 `0067230c6ea6c7384bcedfa8793c1c0bd30b87b2`。独立 HTTP 与嵌入式 SDK 使用固定 AnySeek `032faa359cd557122e4f80d40697c5942bad8012`。启动与每次 `/health/ready` 分别从同一个 SQLite 快照读取必需集合和向量配置，释放事务后执行 AnySeek 校验。每次校验对必需集合和已准入集合的并集各取一次 Info。保留全局知识、缺失集合、配置漂移和底层服务检查。

Linux x86-64 回环 HTTP A–B–B–A，每轮重启，并使用同一合成夹具的新副本。8 个工作区各发布 3 条记录，保留操作系统页缓存。单位为毫秒，p95 和 p99 取最近秩。字节只计 AnySeek 响应正文。

| 重复就绪 | 基线 | 候选 |
| --- | ---: | ---: |
| 成功 / 请求 | 48 / 48 | 48 / 48 |
| 每次 Live / Info | 2 / 24 | 1 / 8 |
| 每次响应字节 | 77,942 | 25,983 |
| p50 / p95 / p99 | 115.701 / 155.581 / 204.483 | 60.882 / 101.694 / 108.430 |

两边均通过 16 次逐集合配置漂移检查，漂移时返回 503，恢复后返回 200。独立服务就绪后到宿主首次就绪的两轮累计调用从 6 Live、48 Info 降为 4 Live、24 Info。起至首次就绪耗时为 918–941 对 949–1,159 ms，首次搜索为 1,044–1,292 对 955–1,487 ms，后续搜索为 36–52 对 39–84 ms，查询命中完全相同。初始宿主 RSS 为 39.3 对 41.2–41.7 MiB，独立引擎为 104.6–110.7 对 104.8–110.4 MiB。两轮不足以确认启动、查询延迟或内存的变化。固定引擎的 Info 仍会打开冷集合。目录层替代需提供等价的缺失、损坏和配置漂移证据。

Rust 1.98.0 下通过 `cargo fmt --all -- --check`、`cargo clippy --locked --offline --all-targets -j 3 -- -D warnings` 及同命令增加 `--no-default-features --features host`。`cargo test --locked --offline -j 3 --test local` 的 `production_storage::`（8）和 `global_knowledge::`（2）通过，`host` 特性的 `production_storage::committed_`（2）通过。`tools/anyseek_smoke.py` 在两种真实模式均通过，覆盖发布、读取、重放、撤回及重开，嵌入式另验证缺失目录拒绝。宿主使用本次构建，合成工作区夹具使用同基线的预构建二进制。回环驱动 `p19_abba.py` 和原始数据 `p19_abba.json` 保存在外层 `origence-202-evidence/`。未执行原生 Windows、本地物理冷缓存、生产负载或可选全量 CI。

## 2026-12-02 · 客户端会话列表与问答详情

Windows x86-64、Rust 1.98.0、Node.js 24.15.0，基于 `668bcbf` 加本次改动。
`cargo +1.98.0 test --locked --offline -j 4 --test local turn_sync::` 通过 1 项。使用新库与嵌入式 AnySeek，覆盖两个 Codex 线程、Claude Code 线程、归档回执重试、列表和详情分页、部署管理员及工作区权限、重启读回。
`cargo +1.98.0 test --locked --offline -j 4 --lib` 通过 228 项，`cargo +1.98.0 test --locked --offline -j 4 --test local --quiet` 通过 211 项。
`cargo +1.98.0 clippy --locked --offline --all-targets -j 4 -- -D warnings` 和 `cargo +1.98.0 fmt --all -- --check` 通过。
`npm.cmd test` 在隔离的 UI 构建目录通过 35 项。进出详情、返回焦点和新接口转发均有断言。`node --disable-warning=ExperimentalWarning --test tools/plugin-hook.test.mjs` 通过 4 项。
手工复核新增 SQLite 查询，列表和详情目录分别单表读取，详情取回正文后的范围与来源复核保留。现有数据库未迁移，本轮未运行 Linux 或 Chromium 浏览器脚本。

2026-12-03，在主干 `a0f076f` 上复验 [#205](https://github.com/TheLudlows/Origence/pull/205)。Linux Rust 1.98.0 通过格式检查、默认及 host-only 严格 Clippy 和 `local` 的 211 项测试。真实嵌入式及独立 AnySeek 的 MCP 冒烟均通过，断言 `client_thread` 可选、字段类型和客户端枚举，并提交带线程的归档。Node.js 24.22.1 的 4 项 Hook 测试、35 项 UI 测试和 Chromium 合成会话流程通过。可控队列锁竞争确认重复 SessionEnd 仍可静默结束，后续重放使用同一归档且会清除未完成提示。此次本地未重跑原生 Windows。

<a id="anyseek-issue-202"></a>
## 2026-12-02 · AnySeek 检索后续优化（#202）

Origence 实验基线为 `a493f806cb919a958ad9d4ca43c67688093a5cc1`。嵌入式 SDK 与独立服务夹具均使用 AnySeek `032faa359cd557122e4f80d40697c5942bad8012`。检出和数据目录均为本次实验新建。

| 阶段 | 本地提交 | 范围 |
| --- | --- | --- |
| P0.1 | `2bc2416` | Search 的摘要和正文共用身份预检，候选完全一致时向量也可复用。向量元数据校验、独立排序和最终权威复核仍生效。EvidenceBundle 的原分块路由沿用现有候选读取。 |
| P0.2 | `16f476a`、`0dd397c` | 单个具备精确发布身份的排序命中或不可变全局发布分块使用原生 GET 或 SDK `get`。无代次的历史读取及多分块读取使用原批量路径。后续提交恢复嵌入式调用方的 30 秒等待上限。 |
| P0.3 | `afea5d2` | 评分只请求元数据，收到 `count_total:null`。完整性检查和分页保留计数。最终批量回读只请求正文载荷及校验字段。固定引擎在 `count:false` 时仍计算总数。 |

### 正确性验证

Windows x86-64 MSVC，Rust 1.98.0。独立服务在固定引擎检出中用 `cargo +1.98.0 build --locked --no-default-features --bin anyseek_server` 构建。

- `0dd397c` 通过 `cargo fmt --all -- --check` 和 `cargo clippy --locked --offline --all-targets -j 4 -- -D warnings`。`cargo test --locked --offline --lib -j 4` 通过 228 项，`cargo test --locked --offline --test anyseek -j 4` 通过 6 项并跳过 8 项需独立服务的契约。覆盖 SDK 点查成功和缺失，未注入持续 30 秒的 SDK 延迟。
- 仅启用 `host` 的 `local` 测试目标通过 `content_storage` 5 项、`global_knowledge` 2 项和 `retrieval_diagnostics` 3 项。定向验证还覆盖共享预检次数和字段、向量元数据错误的重复记录，以及正文读取期间授权变更。
- `0dd397c` 使用固定独立服务通过 `tools/anyseek_smoke.py` 全部 8 项真实 Rust 契约和 HTTP/MCP 冒烟，覆盖发布、多语言点查、错误代次、精确引用、历史、来源撤回、Run 重放及重启恢复。最终嵌入式 Search 冒烟在四轮新快照上也返回相同命中，并分别记录一次 `point`。本地未运行 Linux 测试。
- 私有归档冒烟在两种模式下都通过配套备份和恢复，Windows 快照复制使用扩展路径前缀。一次独立服务试跑中，受控并发的 Key 轮换检查收到 200，预期为 403。同一仅启用 `host` 的构建和最终默认构建均在新目录复跑通过，独立服务的基线也通过。该间歇结果原因尚未确定。物理备份介质及 S3 不属于本次验证。

### 本地配对对照

每种模式用固定回环模型在两个工作区发布一次合成数据，授权候选分别为 8 和 72。A–B–B–A 的每轮从新建数据的独立副本启动，重启宿主及独立 HTTP 服务，比较有序命中、分数及正文。启动和首查期间保留操作系统文件缓存。实测使用 P0.2 等待上限补丁之前的阶段提交，构建清单记录每个二进制的哈希。

记录全部尝试的请求结果和读写 p50、p95、p99。每次双记录组写成功后立即回读。记录峰值工作集、请求类型、索引水位样本及宿主搜索分段日志。适配层耗时包含传输和序列化。引擎查询耗时和查询后采样的索引水位分别记录。小样本 p99 只用于试验观察。

| 阶段 | 模式 | 72 候选的读取 A p50 / p95 / p99（毫秒） | B p50 / p95 / p99（毫秒） |
| --- | --- | --- | --- |
| P0.1 | SDK | 452–536 / 635–637 / 635–637 | 508–531 / 578–613 / 578–613 |
| P0.1 | HTTP | 521–666 / 845–860 / 845–860 | 474–514 / 655–794 / 655–794 |
| P0.2 | SDK | 441–449 / 611–648 / 611–648 | 418–433 / 482–712 / 482–712 |
| P0.2 | HTTP | 399–419 / 557–629 / 557–629 | 454–632 / 767–791 / 767–791 |
| P0.3 | SDK | 434–490 / 533–615 / 533–615 | 457–517 / 535–686 / 535–686 |
| P0.3 | HTTP | 527–536 / 622–645 / 622–645 | 485–582 / 677–816 / 677–816 |
| P0.4 试验 | SDK | 1369–1381 / 1482–1490 / 1540–1658 | 1340–1369 / 1439–1477 / 1489–1611 |
| P0.4 试验 | HTTP | 1368–1404 / 1452–1465 / 1573–1600 | 1361–1407 / 1442–1491 / 1537–1575 |

区间来自每种变体的两轮实测。P0.2 返回首条，其余返回前十。每个场景每轮暖读 P0.1 和 P0.2 各 12 次，P0.3 为 16 次，P0.4 为 64 次并设 16 路读和一路并发写。1,968 次实测请求均成功，包含首查、双记录组写和写后回读。客户端未观测到 Busy 或超时。配对对照的命中顺序、分数和正文一致。72 候选集合查询后采到的提交、词法和向量水位均为 72。

- P0.1 在两种模式均将 8 候选的混合查询由 7 次 AnySeek 读取降至 5 次，72 候选由 10 次降至 6 次。各评分分支独立运行。
- P0.2 将一次 browse 换成一次点查。72 候选首查中，适配层正文回读耗时在 SDK 从 2.456–2.659 降至 0.636–0.644 ms，在 HTTP 从 4.133–4.140 降至 3.036–3.572 ms。端到端结果有波动，本次样本的 HTTP 读取尾延迟上升。
- P0.3 在单独的 8 候选前十查询探针中，将 AnySeek HTTP 响应正文总计从 45,417 字节降至 38,602 字节。集成夹具核对了计数与分数。固定引擎仍执行计数，本次对照未显示稳定的端到端延迟下降。
- P0.4 只试验摘要和正文并发，继续使用串行评分。读尾延迟收益有波动，双记录组写 p99 在 SDK 从 509–526 升至 534–765 ms，在 HTTP 从 477–557 升至 563–713 ms。每轮写入和写后回读的 p50、p95、p99 见原始结果。独立引擎峰值工作集约从 58 MiB 到 61 MiB，嵌入式宿主从 136–139 MiB 到 139–141 MiB。这些数据来自合成负载与调试构建。

在外层工作区保有本次实验产物时，运行 `python .local/issue-202-run-ab.py --output .local/issue-202-recheck` 可复跑。字节探针使用 `issue-202-ab.py`、独立服务夹具和 P0.2、P0.3 二进制，参数为 `--candidates 8 --limits 10 --samples 1 --wire`。`.local/issue-202-results/` 保存每轮 JSON Lines、构建哈希和隔离的并发实验差异。回滚一个阶段时先逆序回滚依赖提交。撤销点查时一起回滚 P0.2 的两笔提交。

### 暂缓替换

| 项目 | 核对结果和处理 |
| --- | --- |
| P1.5 批量证据 | 保留合并去重、64 ID 分批、精确计数与冲突检查。固定 SDK 和 HTTP 有单条 GET，暂无精确 ID 批读接口，当前未证明批查是瓶颈。 |
| P1.6 私有会话 | 需要在同一读取切点返回成员和组版本的协议。保留组版本、正文、组版本复核及分页逐轮校验。 |
| P1.7 重试和撤回 | 完整原组请求可重放原回执。HTTP 操作查询覆盖普通写入，事后组版本无法证明原 CAS 和成员内容。保留整组核对与 CAS 替换，等待版本绑定成员摘要或组 CAS 删成员能力。 |
| P1.8 SDK 类型直传 | 先测 JSON 转换占比。现有转换实施 2 MiB 请求和 8 MiB 响应预算，并统一两种模式的浮点 JSON 表示以保障 Run 证据重放。 |
| P1.9 多工作区启动 | 固定引擎的 HTTP 集合 Info 会打开冷集合。Origence 在启动和就绪检查中校验已发布集合。嵌入式 Catalog 本身会打开活动集合。目录级检查须具备等价的缺失及不兼容证据才能替换。 |
| P2.10 原生 Hybrid | 等待排序和候选窗口实验。AnySeek 融合同一过滤候选流，Origence 按代次和分支排序并再次核对授权证据。 |
| P2.11 普通 ANN | 等待大候选集上的完整证据召回与尾延迟对照。当前普通向量检索继续使用 `all:true`。 |
| P2.12 时间与实体 | 需要可信事件时间、实体与边投影，先做单路验收。四路还要求本地无归档、单个正向分析词和精确向量。 |
| P2.13 保留和恢复 | 按部署或明确场景评估。TTL 用于保留策略，向量后补属于条件单记录写入，定点恢复需要对齐 Origence 与 AnySeek 切点并单独验收物理介质。 |

固定引擎的组替换、回执和写后即查改进已覆盖现有组写。符合条件的单条正文回读已接入原生点查。取消固定 Record 上限和查询候选准入属于基线。HTTP 响应交付与空闲集合回收属于独立运行时。纯新增发布、原生 Hybrid 过滤及普通写入回执均未用于替换 Origence 组写，不能据此推断组写容量。本地无归档与归档/S3 恢复分别核对，既有配套恢复验证见以下 #201 记录。

<a id="anyseek-202-p1"></a>
## 2026-12-02 · AnySeek P1 后续验证（#202）

基线为 `0067230c6ea6c7384bcedfa8793c1c0bd30b87b2`。Windows x86-64、Rust 1.98.0 和固定 AnySeek `032faa359cd557122e4f80d40697c5942bad8012`。探针复用 `0dd397c` 的 Origence 二进制，与基线的生产 Rust 文件和依赖一致。每个夹具新建数据目录。

### P1.5 · 批量证据回读

`python -B .local/issue-202-p1/p15/measure.py --repetitions 16` 在两个文本发布中创建 72 个各 2,400 字节的分块，并使用四种关键词 Search 返回数。两种模式的 128 次暖读全部成功，命中顺序、正文和分数一致。HTTP 字节数来自单独的非计时探针。原始结果见 `.local/issue-202-p1/p15/result.json`。

| 返回分块 | 回读请求数 | SDK 适配层 p50（毫秒） | HTTP 适配层 p50（毫秒） | HTTP 响应正文字节 |
| ---: | ---: | ---: | ---: | ---: |
| 8 | 1 | 5.478 | 8.543 | 27,223 |
| 32 | 1 | 20.724 | 14.953 | 106,557 |
| 64 | 1 | 31.973 | 25.879 | 212,346 |
| 72 | 2 | 40.835 | 32.342 | 239,564 |

返回 72 条时，逐请求回读耗时占端到端耗时的中位数为 SDK 14.064%、HTTP 14.679%。回读 p95 分别为 71.824 和 60.679 毫秒，均为 16 次样本的最大值。以上为合成数据和调试构建结果。保留带精确计数的作用域批查。精确 ID 批读需要两种模式的新有界接口和可信发布身份。无精确代次的逻辑分块引用仍需检查残留代次及其冲突。替换时须保留去重、缺失和重复检测、哈希和定位校验、图字段校验及最终授权复核。

### P1.6 和 P1.7 · 私有归档与组写恢复

运行 `python .local/issue-202-p1/group_probe.py --output .local/issue-202-p1/group-probe.json`。用 12 个合成私有轮次，每轮两个记录，通过回环代理记录私有集合的真实 HTTP 调用与响应正文字节。该探针用于核对请求形态。

| 操作 | 私有集合调用数 | 响应正文字节 |
| --- | ---: | ---: |
| 单轮 | 6 | 10,979 |
| 1 / 4 / 12 轮分页 | 8 / 15 / 38 | 14,543 / 23,451 / 64,224 |
| 来源定位 | 4 | 6,606 |
| 关键词上下文回读 4 轮 | 15 | 24,529 |
| 首次归档 / 原输入重试 | 7 / 8 | 7,349 / 9,702 |
| 提交后丢失响应 | 7 | 7,355 |

12 轮分页中有 24 次组版本查询和 12 次成员查询。原输入重试复用来源 ID，组替换次数为零。代理在引擎成功写入后返回 503 时，Origence 恢复了原轮次，组替换总计一次。固定独立服务的 8 项 Rust 契约通过，覆盖普通发布组的丢响应恢复与部分清理。[组协议设计](design/current-implementation.md#anyseek-p1-group-protocol)

### P1.8 · 嵌入式 SDK JSON 转换

`python -B .local/issue-202-p1/p18/run.py --samples 20` 使用带计时的实际 SDK 适配器本地构建。两个新工作区分别进行 20 次串行混合暖查，向量为 384 维。转换计时包括检查请求预算、类型解码、有界响应编码及解析。所有计时请求的命中顺序、分数和正文一致。以下为现有路径的观测成本。

| 候选 | 转换耗时 p50（毫秒） | 阻塞转换 p50（毫秒） | 引擎耗时 p50（毫秒） | Search p50（毫秒） | 逐请求转换占比中位数 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 8 | 7.624 | 5.766 | 16.632 | 127.439 | 6.09% |
| 72 | 59.176 | 55.158 | 83.676 | 614.253 | 8.73% |

72 个候选时，响应转换 p50 为 56.374 毫秒，请求转换 p50 为 3.039 毫秒。SDK 和真实独立 HTTP 写入 Run 证据的归档词法分数都为 `0.49191087`。直接扩宽原 `f32` 会得到 `0.4919108748435974`。重复请求及重启至原二进制后，2,668 字节的 Run 准备响应均逐字节重放一致。保留现有数值规范化和大小检查。类型直传须在发布构建中证明收益，并保留 2 MiB 请求预算、8 MiB 响应预算、诊断和错误语义、数值规范化、证据摘要及精确 Run 重放。计时和重放原始结果见 `.local/issue-202-p1/p18/results.json`。

### P1.9 · 多工作区启动与就绪

`python .local/issue-202-p1/p19/startup_probe.py --output .local/issue-202-p1/p19/results.json` 比较 8 个工作区各有 0 或 3 次发布。每条件每模式重启 3 次，每轮 6 次暖查。禁用模型，保留操作系统文件缓存。HTTP 的宿主启动至就绪计时从独立引擎就绪后开始。

| 模式与每工作区发布数 | 宿主就绪 p50（毫秒） | 就绪时宿主 / 引擎工作集（MiB） | 首查 / 暖查 p50（毫秒） |
| --- | ---: | ---: | ---: |
| SDK，0 | 159.44 | 25.67 / — | 1178.22 / 8.21 |
| SDK，3 | 1997.84 | 60.42 / — | 1185.08 / 71.48 |
| HTTP，0 | 172.17 | 23.81 / 16.88 | 1175.54 / 8.05 |
| HTTP，3 | 2137.69 | 24.75 / 51.90 | 1193.50 / 62.44 |

独立 HTTP 直连探针的冷、暖集合 Info 中位耗时分别为 250.61 和 6.71 毫秒。8 个集合完成 Info 后，独立引擎工作集从 17.89 上升到 52.26 MiB。两已发布工作区的请求追踪显示，首次就绪前共 8 次 Info，再次就绪共 4 次。空工作区的首查也约 1.18 秒，首查包含集合打开之外的宿主开销。

保留 Catalog 并移除活动物理分区后，两种模式均在监听前拒绝启动，未重建缺失代次。将 Info 响应改为不兼容时，就绪返回 503，恢复原响应后返回 200。现有 Info 和列表会打开物理分区。目录级替代需要提供经授权的当前代次、等价配置证明和物理数据可用性或恢复校验。嵌入式活动集合的预打开属于引擎生命周期。继续使用现有检查。

<a id="anyseek-202-p1-gains"></a>
### P1 变体收益对照

实验二进制与夹具保存在 `.local/issue-202-p1-gains/`。现有生产 Rust 代码和依赖对应 `0067230` 与固定 AnySeek 版本。以下结果来自 Windows 调试构建和合成负载。每格不足 100 次，按最近秩计算的 p99 即该格样本最大值。

#### P1.5 · 现有批查与有界并发精确 GET

`python -B .local/issue-202-p1-gains/p15/compare.py --repetitions 12` 使用两次发布、72 个各 2,400 字节的分块，分别对 SDK 和 HTTP 按 ABBA 顺序运行。变体仅在排名证据能唯一确定分块及来源版本、代次时使用原生 GET，一次 Search 最多并发 8 个点查。其他情况继续使用带计数的批查。

| 返回分块 | 回读调用数 | SDK Search p50 / p95（毫秒） | HTTP Search p50 / p95（毫秒） | HTTP 回读响应正文（字节） |
| ---: | ---: | ---: | ---: | ---: |
| 8 | 1 → 8 | 149.2 / 271.4 → 149.1 / 203.6 | 156.5 / 252.6 → 152.5 / 270.3 | 27,223 → 30,710 |
| 32 | 1 → 32 | 169.3 / 269.9 → 156.4 / 265.3 | 181.8 / 282.2 → 173.5 / 249.4 | 106,554–106,556 → 122,833 |
| 64 | 1 → 64 | 194.4 / 308.9 → 188.3 / 309.8 | 198.8 / 311.3 → 198.3 / 280.6 | 212,337–212,339 → 245,672 |
| 72 | 2 → 72 | 194.9 / 308.2 → 189.8 / 303.0 | 200.7 / 307.7 → 202.7 / 264.5 | 239,562–239,564 → 276,384 |

384 次计时 Search 和独立的 16 次线路探针全部成功。同一模式与分块数下的命中身份、顺序、正文和分数一致。每格每变体 24 次计时，尾延迟以原始样本为准。72 条时两轮中位数方向不一致，HTTP 回读正文增加约 15.4%，保留现有批查。这个变体只评估点查的并发开销，未提供多记录同切点、剩余代次冲突检查或一体化批读预算。原始结果及二进制和补丁哈希见 `.local/issue-202-p1-gains/p15/result.json`。

72 条时 SDK Search 的 p99 为 316.937 → 354.421 毫秒，HTTP 为 387.683 → 306.875 毫秒。

#### P1.6 和 P1.7 · 原子组读、紧凑证明与部分删除

`python .local/issue-202-p1-gains/group/probe.py --output .local/issue-202-p1-gains/group/results.json` 对基于固定 AnySeek 版本的实验独立引擎发出真实 HTTP 请求。用同一个二进制的现有端点和实验端点做 ABBA 对照。每个读路径每变体 16 次，每个部分删除路径每变体 6 次，组使用本地存储且无 TTL。P1.6 基线使用与 Origence 一致的九个归档投影字段，原子组读还携带实验数据的原始词项及向量。分页计时只覆盖已知组键的引擎访问。

| 操作 | 引擎 HTTP 调用数 | p50 / p95（毫秒） | 请求 / 响应正文中位数（字节） |
| --- | ---: | ---: | ---: |
| 两记录单轮，版本夹读 → 原子组读 | 3 → 1 | 5.858 / 8.108 → 1.893 / 4.513 | 194 / 11,459 → 45 / 10,441 |
| 12 轮分页，逐组读 → 一次原子批读 | 36 → 1 | 67.708 / 99.314 → 7.461 / 7.875 | 2,328 / 137,508 → 188 / 125,160 |
| 完整当前状态回读 → 规范摘要 | 3 → 1 | 5.245 / 13.865 → 2.819 / 5.357 | 115 / 11,562 → 44 / 149 |
| 完整回读 → 仅精确重放原回执 | 3 → 1 | 5.218 / 9.484 → 3.079 / 3.850 | 115 / 11,562 → 10,351 / 177 |
| 完整回读 → 原回执加当前摘要 | 3 → 2 | 5.591 / 8.583 → 5.707 / 11.201 | 115 / 11,562 → 10,395 / 326 |
| 客户端读回后替换 → 紧凑组 CAS 部分删除 | 4 → 1 | 29.932 / 30.667 → 22.147 / 24.531 | 17,648 / 20,657 → 140 / 180 |

变体区分缺失组和保留的空组，摘要绑定组版本及成员完整语义。成员、正文、向量、图及时间字段的改动均改变摘要。32 次并发写入期间的组快照均返回完整、版本一致的结果。过期 CAS、用同一操作 ID 提交不同内容以及删除组外成员均被拒绝。紧凑删除保留其余成员的完整语义，保留的向量仍可查询。两种写法在后续发布及重启后均返回原回执。旧回执只证明原操作，当前状态需要单独核对。组合路径的延迟没有改善。紧凑删除在引擎内仍重写保留成员，表中收益限于这一 HTTP 工作负载。实验未接入 Origence 或 SDK，未验证 S3、TTL、回执过期和 WAL 写入量。原始结果及二进制哈希见 `.local/issue-202-p1-gains/group/results.json`。

`python .local/issue-202-p1-gains/group/lost_ack_probe.py --output .local/issue-202-p1-gains/group/lost-ack-results.json` 为完整替换和紧凑删除各注入一次丢响应。代理在收到引擎 200 后丢弃整个回执，客户端观察到连接断开。重试前的原子摘要证明版本仅推进一次。精确重放匹配原回执，重启后也通过。更改同一操作或用新操作提交陈旧 CAS 均返回 409。该测试覆盖已提交后的传输故障，引擎内部崩溃窗口未测。

#### P1.8 · 嵌入式 SDK 类型化结果

`python -B .local/issue-202-p1-gains/p18/compare.py --samples 16` 用同一调试二进制和相同夹具副本，按 ABBA 跑了 128 次热混合 Search。每种路径、每个候选规模有 32 个样本。类型化变体解析响应元数据并由类型值生成命中，继续使用 8 MiB 有界响应编码、既有数值规范化和深度检查。2 MiB 请求转换路径照旧。

| 候选 | SDK 响应转换 p50 / p95（毫秒） | Search p50 / p95（毫秒） |
| ---: | ---: | ---: |
| 8 | 4.295 / 8.998 → 5.462 / 9.369 | 98.819 / 192.220 → 108.150 / 176.734 |
| 72 | 29.341 / 40.991 → 25.013 / 40.090 | 466.200 / 575.386 → 451.580 / 498.005 |

计时请求的有序命中一致。21 次实际后端结果的完整 JSON Value 和编码字节一致。用独立的原二进制做双向重启重放，两个私有 Run 分别保留 2,668 和 4,284 字节的原始响应，词法分数保持 `0.49191087`。两轮对照中，72 候选的响应转换中位数均下降，8 候选的中位数均上升。72 候选的引擎耗时 p50 同时从 35.471 变为 29.574 毫秒，因此端到端差值无法全部归因于转换。原始结果、重放哈希和二进制标识见 `.local/issue-202-p1-gains/p18/results.json`。

Search p99 在 8 候选时为 195.990 → 183.330 毫秒，在 72 候选时为 697.045 → 563.286 毫秒。该轮使用调试构建。后续 Release 对照见下节。

<a id="anyseek-p18-sdk-release"></a>
##### P1.8 · 嵌入式 SDK 响应转换的 Release 对照

在 Linux x86-64 使用 Rust 1.98.0，基线为 Origence `f20d1a329c66cc38545a79cb4b3219ea631e5353` 和嵌入 AnySeek `76ee730a8b8be6cf179b3dbddb6b814ea81fa12f`。使用仓库默认 Release profile 和同一个计时二进制。候选从类型化命中重建输出，跳过命中 JSON 的完整反序列化，保留 2 MiB 请求预算、8 MiB 有界响应编码、JSON 深度检查、分数归一化及诊断校验。

通过真实发布入口创建两个工作区，分别写入 8 和 72 条合成记忆，嵌入模型固定为 384 维。每轮复制同一个已发布目录、重启宿主并保留操作系统页缓存。两批 A–B–B–A，每档每变体共 64 次计时暖查。SDK 转换耗时为每次 Search 中各次响应转换的排队、编码与解码耗时之和。

| 合成记录 | SDK 转换 p50 / p95（ms），现有 → 原型 | Search p50 / p95（ms），现有 → 原型 |
| ---: | ---: | ---: |
| 8 | 0.515 / 0.807 → 0.528 / 0.767 | 22.532 / 29.035 → 22.390 / 28.599 |
| 72 | 1.672 / 2.275 → 1.821 / 3.385 | 117.576 / 146.196 → 120.139 / 154.256 |

两批中两档数据的 SDK 转换中位数均上升。8 条的端到端方向在两批间变化。该响应侧原型未证明 Release 收益，保留现有转换。256 次计时 Search 的命中身份、顺序、分数及正文签名均一致。另行比对的 44 份 SDK 响应的 JSON Value 和编码字节均相同。两档各做一次双向重启回放，共四组 Run 响应逐字节一致。

复跑使用外层工作区的 `p18_release_response_probe.patch`，应用后执行 `cargo build --release --locked --offline --bin origence -j 3`，再运行 `p18_release_abba.py <origence> <output> --samples 16 --batches 2`。实验补丁、原始 JSON `p18_sdk_release_abba.json` 和复跑环境说明保存在外层 `origence-202-evidence/`。未测原生 Windows、远端 HTTP 性能或生产负载。

#### P1.9 · 同一次就绪请求内合并重复集合校验

`python -B .local/issue-202-p1-gains/p19/compare.py --output .local/issue-202-p1-gains/p19/results.json` 按 ABBA 比较。每轮恢复同一份新数据的副本，含 8 个工作区，每区 3 次发布。变体将已准入和权威集合取并集并各查一次，保留严格的 Info 校验和活跃 embedding 配置校验。

| 模式 | 重复就绪 p50，基线 → 变体（毫秒） | 重复 p95（毫秒） | 宿主首次就绪两轮区间（毫秒） |
| --- | ---: | ---: | ---: |
| SDK | 59.570 → 56.325 | 83.832 → 97.709 | 2,044–2,067 → 1,701–2,208 |
| HTTP | 133.039 → 98.034 | 165.232 → 127.008 | 1,933–2,168 → 2,067–2,214 |

每模式每变体各有 48 次重复就绪样本。两集合 HTTP 探针记录重复就绪 Info 从 4 次降到 2 次，首次就绪前从 8 次降到 6 次。两个变体遇到配置不兼容均返回 503，恢复 Info 后返回 200。两种模式在物理分区缺失时均拒绝启动。试验显示独立 HTTP 的重复就绪耗时下降。冷启动和 SDK 尾延迟结果有波动，集合仍按现有时点打开。

重复就绪 p99 为 SDK 95.126 → 98.703 毫秒，HTTP 175.041 → 131.950 毫秒。

就绪时宿主工作集的两轮范围，SDK 为 60.18–60.43 → 59.85–60.75 MiB，HTTP 为 24.55–24.61 → 24.80–24.87 MiB。HTTP 引擎为 51.94–52.14 → 51.61–51.97 MiB。就绪后的首次 Search 耗时范围，SDK 为 1,200–1,210 → 1,190–1,219 毫秒，HTTP 为 1,194–1,228 → 1,194–1,223 毫秒。就绪已经打开相关集合。

`python -B .local/issue-202-p1-gains/p19/check_scope_guards.py` 同时检查已提交的向量集合、已准入但发布被拦截的集合。任一集合的 Info 漂移都会导致就绪失败，恢复后均正常。Info 从 5 次降到 2 次，Live 从 2 次降到 1 次。

主干通过 `cargo fmt --all -- --check`、`cargo +1.98.0 clippy --locked --offline --all-targets -j 4 -- -D warnings` 和 `git diff --check`。8 项独立服务契约通过 `python tools/anyseek_smoke.py --anyseek-binary target/issue-202-engine/debug/anyseek_server.exe --run target/issue-202/debug/deps/anyseek-eb149db7ddd1e3ad.exe --ignored --test-threads=1` 运行。实测范围为 Windows 调试构建和合成数据。

<a id="anyseek-202-p2"></a>
## 2026-12-02 · AnySeek P2 本地实验（#202）

生产代码基线为 `0067230c6ea6c7384bcedfa8793c1c0bd30b87b2`，固定 AnySeek `032faa359cd557122e4f80d40697c5942bad8012`。本轮使用 Windows x86-64、Rust 1.98.0 和新建合成数据。夹具和结果保存在 `.local/issue-202-p2/`。

### P2.10 · 全文加精确向量的原生 Hybrid

`python -B .local/issue-202-p2/hybrid/compare.py --repetitions 8` 用真实 Origence Search 分别在嵌入式 SDK 和独立 HTTP 下做 ABBA 对照。每一轮从相同的新夹具副本启动。变体要求单代次中正文和向量候选的 ID 与来源版本一致，并在同一请求中使用 `all:true`。两路各取至多 100 个候选，返回完整并集和原始分数交由 Origence 排序和核验。表中适配层时间只计被替换的正文及向量评分调用。

| 模式 | 候选 | 引擎调用数 | 正文和向量适配层 p50（毫秒） | Search p50 / p95（毫秒） |
| --- | ---: | ---: | ---: | ---: |
| SDK | 8 | 5 → 4 | 7.149 → 3.805 | 90.703 / 134.759 → 82.353 / 140.168 |
| SDK | 72 | 6 → 5 | 26.186 → 14.780 | 358.623 / 460.123 → 343.992 / 487.427 |
| SDK | 144 | 7 → 6 | 32.020 → 25.067 | 546.847 / 621.659 → 533.982 / 742.797 |
| HTTP | 8 | 5 → 4 | 10.396 → 6.360 | 108.998 / 160.174 → 120.678 / 191.419 |
| HTTP | 72 | 6 → 5 | 32.539 → 16.422 | 395.345 / 554.281 → 394.799 / 556.197 |
| HTTP | 144 | 7 → 6 | 40.334 → 34.138 | 630.669 / 939.001 → 891.622 / 1,222.967 |

192 次计时 Search 全部成功，命中顺序、分数、正文和引用一致。每格每变体 16 次，最近秩 p95 和 p99 均为样本最大值。影子比对还校验了原始分数、并列名次、全文无命中和各路前 100 条。144 个候选时，完整并集为 SDK 130 条和 HTTP 125 条。两种模式都立即排除了已撤回来源。清理期间的对照跨越切点 3 和 4，候选相同而正文分数有差异。清理完成后在切点 4 再次一致。调用减少且替换的适配层更快，端到端 p95 未见收益，保留现有评分路径。二进制和补丁哈希及全部样本见 `.local/issue-202-p2/hybrid/results.json`。

### P2.11 · 普通向量 ANN

`python -B .local/issue-202-p2/ann/probe.py inline-http --fixture .local/issue-202-p2/ann/repro-http --count 1000 --repetitions 1 --output .local/issue-202-p2/ann/repro-http.json` 在同一引擎进程分组写入后，等待提交、全文和向量水位均为 19。夹具包含 1,000 条 384 维向量，宽窄两组授权分别有 1,000 条和 112 条。观察到 7 个有向量的已封存组件，每个 128 条、22 个簇。12 种固定查询先按 `all:true`、1、4、16 探测顺序执行，再反向执行。每组每方案各 24 次，192 次真实 HTTP 调用全部成功。

| 扫描方式 | 宽范围 p50 / p95（毫秒） | 宽范围平均 recall@10 / @100 | 窄范围 p50 / p95（毫秒） | 窄范围平均 recall@10 / @100 |
| --- | ---: | ---: | ---: | ---: |
| `all:true` | 27.422 / 44.380 | 100% / 100% | 25.657 / 33.703 | 100% / 100% |
| `nprobe:1` | 21.580 / 35.840 | 71.67% / 37.92% | 9.140 / 14.364 | 55.00% / 16.92% |
| `nprobe:4` | 22.108 / 35.051 | 88.33% / 71.25% | 12.310 / 18.508 | 78.33% / 32.58% |
| `nprobe:16` | 26.111 / 41.529 | 100% / 95.08% | 27.465 / 31.585 | 97.50% / 81.92% |

各方案保留了所有预置的同向量证据锚点，错误代次、其他工作区、不在允许列表及已撤回记录均未返回。窄范围 `nprobe:1` 最少只返回 13 条候选。延迟包括 HTTP 和响应解析，不含 Origence 的按 64 条预检、融合或最终核验。原始样本、p99、进程峰值和水位见 `.local/issue-202-p2/ann/results-inline-http.json`。

先运行 `python -B .local/issue-202-p2/ann/build_sdk.py`，再把上面的阶段改为 `inline-sdk` 并使用新的夹具和结果路径，可复跑同进程 SDK。SDK 独立装载同一逻辑数据和分组，切点仍为 19。192 次 SDK 查询全部成功，两种接口的有序 ID 和原始分数一致。SDK 原生调用 p50 / p95 在宽范围从 19.711 / 63.217 降为 `nprobe:16` 的 19.637 / 50.546 毫秒，窄范围从 18.659 / 32.784 变为 15.396 / 40.862 毫秒。加上响应编码及数值规范化解析后，宽范围 p95 为 75.161 → 68.212 毫秒，窄范围为 51.642 → 58.483 毫秒。完整数据见 `.local/issue-202-p2/ann/results-inline-sdk.json`。

尝试装载 10,000 条时遇到索引积压和大量有界 Busy 重试，4,096 条追平时已记到 641 次重试，最后观察到的分组索引组件覆盖 4,608 条。测试副本冷打开的 8 次 Info 各返回 `503 outcome_unknown`，在 240 秒预算内未取得可查询水位。单独 1,000 条夹具的显式 checkpoint 也超过服务等待期限，故表中使用同进程已追平水位进行比较。没有 5,000 或 10,000 条的查询样本。较低探测量有明显的召回代价，本轮保留 `all:true`。装载记录见 `.local/issue-202-p2/ann/setup-observations.json`。

### P2.12 · 事件时间和实体一跳

`python -B .local/issue-202-p2/time/event_time.py` 用合成故障记录验证纯时间检索。31 次独立 HTTP 状态断言全部符合预期，其中 23 次成功和 8 次预期拒绝。只使用显式事件时间，验证 UTC 毫秒半开区间、同时间排序、无事件时间的记录、来源版本和代次过滤以及租户隔离。通过组 CAS 将一条移出区间、撤回一条并新增一条，刷新前即可在切点 8 看到正确结果，初始切点为 5。刷新和重启保留同一组命中。常规完整 checkpoint 使投影不可用，查询返回 `event_time_unavailable`，由管理员显式重建后恢复原切点和命中。原始状态和引擎哈希见 `.local/issue-202-p2/time/event-time-http.json`。

`python -B .local/issue-202-p2/entity/probe.py` 通过固定版独立 HTTP 引擎测试一个已知工单和明确依赖边。夹具将 Origence 的确定性实体 UUID 加上命名空间，分别写入种子、边声明和证据记录。未构建投影或访问超预算时查询拒绝返回数据。租户凭据不能构建投影，其他租户和同租户的另一工作区集合返回各自证据。六组检查通过，包括入边和出边、关系类型、证据版本、显式刷新、撤回和重启。更新将目标从 Payments 改为 Ledger，返回切点与三条证据版本从 1 前进至 2。撤回后切点为 3，重启后保持空结果。原始响应和引擎哈希见 `.local/issue-202-p2/entity/results.json`。

探针覆盖本地无归档集合的引擎语义。Origence 接入需要有可信来源的事件时间，并保留种子、关系声明及目标证据的来源版本、工作区授权和最终撤回复核。现有名称子串检索与这个显式实体入口服务不同题型。四路融合未纳入单路验证。

两个驱动也接受 `--sdk-binary`。关闭独立引擎后，以固定版 SDK 打开同一个测试目录。时间探针在切点 8 取得完全一致的 JSON 值，并用 SDK 重建了完整 checkpoint 后缺失的投影。实体探针在关系更新后的切点 2 和撤回重启后的切点 3 取得相同路径结果。组合验证见 `.local/issue-202-p2/time/event-time-http-sdk.json` 和 `.local/issue-202-p2/entity/results-http-sdk.json`。

### P2.13 · 部署前提

按固定引擎契约核对了三项部署能力。TTL 需要业务允许对应记录过期，并确定 Run 引用与备份的保存要求。引擎后台回收没有固定完成时间，未回收记录在重启且墙钟回退时可能重新可见。向量后补需要业务明确接受先全文后向量，再验证同一正文版本的条件更新、组发布与撤回。定点恢复需要给出恢复目标及可接受的数据损失和停机时间，恢复见证应绑定 SQLite、Blob 与各 AnySeek 集合的业务提交切点。全程需要使用新恢复路径和独立介质。此轮只核对前提，未执行部署或恢复实验。[配套备份恢复](OPERATIONS.md#私有问答归档与配套恢复)

Hybrid 试验目录通过了 `cargo +1.98.0 fmt --all -- --check` 和 `cargo +1.98.0 clippy --locked --offline --all-targets -j 4 -- -D warnings`。基线的八项独立引擎契约通过 `python tools/anyseek_smoke.py --anyseek-binary target/issue-202-engine/debug/anyseek_server.exe --run target/issue-202/debug/deps/anyseek-eb149db7ddd1e3ad.exe --ignored --test-threads=1`。计时适用于 Windows 调试构建和合成负载。

## 2026-12-02 · 新版 AnySeek 接入

Linux x86-64，Origence 基线 `40a72776` 加本次改动。嵌入式与独立模式都使用 AnySeek `032faa359cd557122e4f80d40697c5942bad8012`。Origence 用 Rust 1.98.0，独立 AnySeek 测试服务用 Rust 1.99.1 构建。

- 格式检查、锁定依赖的全目标编译检查和严格 Clippy 通过。默认构建的 AnySeek 测试目标通过 6 项；8 项需要真实服务的合同测试在远端模式单独通过。
- 现有 `tools/anyseek_smoke.py` 在嵌入式验证发布、检索、重启和 Catalog 缺失拒绝；远端验证真实 HTTP/MCP、发布和检索、撤回及重启。远端宿主的依赖树不包含 AnySeek SDK。
- `tools/private_archive_smoke.py` 在两种模式的新目录均通过，覆盖私有会话组替换、重试、隔离、校验和配套恢复。本次不验证旧版本、数据迁移、Windows 或组写容量，不把 AnySeek 普通新增的十万条测试当作 Origence 组写验收。

## 2026-12-01 · 记忆查找与归档来源

Windows，main `8c04bb2` 加本地改动。Rust 1.98.0 的格式检查、`cargo clippy --locked --all-targets -j 4 -- -D warnings`、`cargo build --locked --bin origence -j 4` 均通过。`cargo test --locked --test local workspace_access:: -j 2` 通过 5 项，包含归档提取记忆的精确轮次、跨空间隔离和归档撤回限制。未运行 Linux 测试。本次复用现有事务内的来源和序号查询。

Node.js 24.15.0 的 `npm --prefix ui test` 通过 35 项。Chrome 合成场景验证正文标题、搜索无结果、关键词和类型组合以及来源问答。重启本地 API 后，使用管理员账号在浏览器中核对三条已有记忆的标题、搜索、390 像素宽度和来源，分别打开了第 8、8、7 轮的原始问答。

## 2026-12-01 · 会话阅读与记忆目录

Windows，main `8c04bb2` 加本地 UI 改动，Node.js 24.15.0、Rust 1.98.0。

- `npm --prefix ui test` 构建成功，35 项通过。会话分页用例覆盖失败后重试同一游标，以及保留不连续的归档轮次编号。
- `ui/scripts/check-console-session-browser.cjs` 通过本机 Chrome 合成场景。另在运行中的控制台核对单会话直接打开、7 轮问答的角色标签、390 像素视口下问答宽度，以及刷新前后 3 条记忆和记忆详情正文。仅读取已有记录。
- `cargo fmt --all -- --check` 与 `cargo clippy --locked --all-targets -j 4 -- -D warnings` 均通过。本次仅修改控制台，未运行 Rust 测试或 Linux 浏览器验证。

## 2026-11-29 · 安装器终端提示与结果

基于 main `59e6ce7`，在 Linux 使用 Node.js 24.22.1、Rust 1.98.0 和隔离合成数据验证。

- `tools/installer_smoke.py` 通过部署、Claude Code 与 Codex 接入、会话归档、重装及卸载。使用合成终端验证部署摘要显示登录方式、双客户端摘要显示归档范围、缺少二进制时输出可操作的错误，以及 `--json` 在交互终端中保留逐行 JSON 并隐藏凭据。
- 16 项 Node Hook 和托管 Run 测试通过。两个 Unix 入口的缺少 Node.js 提示、帮助和 JSON 卸载输出已核对。Node、Python、Shell 语法、Rust 格式、严格 Clippy 和 diff 检查通过。Windows 原生验收待运行。

## 2026-11-28 · Agent 默认不限目录归档

基于 main `1a71dc7`，在 Windows 上使用 Rust 1.98.0 MSVC、Node.js 24.15.0 和 Python 3.13.11 验证。

- 7 次隔离安装器运行通过。通过合成 Origence API、Claude Code 桩和临时文件模拟的 Windows 用户环境，验证无参数首次安装报告目标工作区且保存不限目录，显式指定项目和暂停可覆盖默认值，重跑沿用保存的范围，首次运行接受已有的 `OC_TURN_SYNC_PROJECT`，显式不限目录可恢复归档。
- `node --disable-warning=ExperimentalWarning --test tools/managed-run/managed-run.test.mjs tools/plugin-hook.test.mjs` 通过 16 项。`cargo test --locked --offline -j 3 --test local turn_sync::` 通过 1 项。`cargo fmt --all -- --check`、`cargo clippy --locked --offline --all-targets -j 4 -- -D warnings`、`node --check tools/install.mjs`、`python -m py_compile tools/installer_smoke.py` 和 `git diff --check` 通过。本轮未运行完整原生安装验收或 Linux 验收。

## 2026-11-28 · Agent 不限目录归档

基于 `a02a62e` 的改动，在 Windows 上使用 Rust 1.98.0 MSVC、Node.js 24.15.0、Claude Code 2.1.332 和 Python 3.13.11 验证。

- 隔离的 Windows 安装验证使用模拟 Origence 和模型端点，并将用户环境写入临时文件。安装器报告目标工作区，将现有 Claude 插件从 0.4.0 升级至 0.4.1，并持久化不限目录设置。原生 Claude Code 在临时用户主目录发出一轮问答，归档端收到一条完整记录。另在临时配置中验证了 Codex 插件从 0.4.0 升级到 0.4.1。
- `node --disable-warning=ExperimentalWarning --test tools/managed-run/managed-run.test.mjs tools/plugin-hook.test.mjs` 通过 16 项，含按项目筛选、主目录归档和拒绝 Git 工作树内的队列。 `cargo test --locked --offline -j 3 --test local turn_sync::` 通过 1 项，覆盖两端配对和归档回执丢失后的重放。
- `cargo fmt --all -- --check`、`cargo clippy --locked --offline --all-targets -j 4 -- -D warnings`、安装器语法检查和 `git diff --check` 通过。本轮使用模拟模型，完整部署安装验收和 Linux 运行验收未执行。

## 2026-11-28 · Agent 安装器交互更换工作区 Key

基于 main `67b5db5` 的改动，在 Windows 上使用 Rust 1.98.0 MSVC、Node.js 24.15.0 和 Python 3.13.11 验证。

- 10 次隔离安装器命令通过。使用合成 HTTP API、终端输入、Windows 用户环境和客户端桩，覆盖首次输入、回车沿用、主动更换、401 后重输、共享 Key 审批、403 与 `--from-env` 的失败处理。验证了密钥不回显、取消后配置不变。
- `node --disable-warning=ExperimentalWarning --test tools/managed-run/managed-run.test.mjs tools/plugin-hook.test.mjs` 通过 15 项。两个改动的 Node.js 文件通过 `node --check`，`python -m py_compile tools/installer_smoke.py` 通过。
- `cargo test --locked --offline -j 3 --test local workspace_commands::` 通过 4 项，覆盖工作区身份隔离和 Key 撤销后的重试授权。
- `cargo fmt --all -- --check`、`cargo clippy --locked --offline --all-targets -j 4 -- -D warnings` 和 `git diff --check` 通过。原生 Claude Code 和 Codex 的完整安装验收未运行。

## 2026-11-28 · 本地管理员固定密码

基于 main `2602893` 的改动，在 Windows 上使用 Rust 1.98.0 MSVC 和 Node.js 24.15.0 验证。

- `npm --prefix ui test` 通过 34 项。回环控制台接受固定密码，通配地址监听、配置公开 origin 或连接远程 API 时拒绝。普通账号仍要求至少 15 个字符。
- 隔离的 Windows `origence-deploy` 首次安装、重复安装和强制重装均通过，固定密码均可登录。退出测试环境后，安装器卸载了临时服务。
- `cargo fmt --all -- --check`、`cargo clippy --locked --offline --all-targets -j 4 -- -D warnings` 和 `git diff --check` 均通过。验证范围为 Windows 部署和登录，未运行完整 Agent 安装验收。

## 2026-11-28 · 管理员运行总览与调用链路

基于 main `877c515` 的本地改动，在 Windows 上使用 Rust 1.98.0 MSVC 和 Node.js 24.15.0 验证。

- `cargo test --locked --offline -j 2 --test local catalog::` 通过 7 项。验证管理员所选工作区的统计、空工作区、无缓存响应、工作区 Key 拒绝及非法窗口。公开 Rust 服务接口与 HTTP 路径均已验证。
- `npm --prefix ui test` 通过 34 项。管理员总览复用趋势图和 Run 列表，详情复用只读时间线。测试核对了工作区作用域、代理授权和所属 Key 操作的可见性。
- Chrome 在隔离数据上验证了 24 小时和 7 天趋势、Run 时间线、返回列表和空工作区。重启后在本地 `dev` 工作区复测两个入口。
- `cargo fmt --all -- --check`、`cargo clippy --locked --offline --all-targets -j 4 -- -D warnings` 和 `git diff --check` 均通过。本轮验证在 Windows 完成。

## 2026-11-28 · 管理员入口位置

基于 main `877c515` 的本地改动，在 Windows 上使用 Rust 1.98.0 MSVC 和 Node.js 24.15.0 验证。

- `npm --prefix ui test` 通过 34 项，覆盖从工作区列表进入新建页、从顶栏进入审核页及当前入口高亮切换。
- Chrome 验证两个入口均可打开。检查 1440、375 和 320 像素宽的布局，320 像素的审核页顶栏完整显示，无横向溢出。
- `cargo fmt --all -- --check`、`cargo clippy --locked --offline --all-targets -j 4 -- -D warnings` 和 `git diff --check` 均通过。

## 2026-11-28 · 管理员工作区侧栏

基于 main `877c515` 的本地改动，在 Windows 上使用 Rust 1.98.0 MSVC 和 Node.js 24.15.0 验证。

- `npm --prefix ui test` 通过 34 项。管理员导航覆盖空列表、单工作区直接进入、多工作区选择及所选工作区的记忆查询。
- Chrome 连接本地控制台，验证管理员登录、选择 `dev`、侧栏切换及当前项高亮、全局知识审核入口和刷新。检查 1440 和 375 像素宽布局，窄屏无横向溢出。
- `cargo fmt --all -- --check`、`cargo clippy --locked --offline --all-targets -j 4 -- -D warnings` 和 `git diff --check` 均通过。本轮验证在 Windows 完成。

## 2026-11-28 · 工作台显示工作区名称

基于 main `877c515` 的本地改动，在 Windows 上使用 Rust 1.98.0 MSVC 和 Node.js 24.15.0 验证。

- `npm --prefix ui test` 通过 33 项，覆盖工作区登录、刷新、返回其他工作区身份时的拒绝和凭据撤销。
- Chrome 连接本地 API 和控制台，验证 Key 登录和刷新后侧栏显示 `dev`，顶部也显示该名称。工作区和管理员登录均通过。
- `cargo fmt --all -- --check`、`cargo clippy --locked --offline --all-targets -j 4 -- -D warnings` 和 `git diff --check` 均通过。未复跑 Linux 验证。

## 2026-11-28 · 安装器归档延迟重放

基于 main `772912e`，使用 Linux、Rust 1.98.0、Node.js 24.22.1 和新库合成数据。

- 限制 CPU 时复现首次归档超时，控制台已可见私有 Run，归档列表暂为空。安装器验收在 Hook 报告延迟且列表为空时，以新的 `SessionEnd` 进程重放一次待发送归档。
- 用回环代理延迟首次归档请求，验证两次请求的幂等键和载荷逐字节相同。服务最终返回一轮完整问答。持续不可用时，验收在一次重放后仍失败。
- `tools/installer_smoke.py` 通过 Linux 上的部署、Codex/Claude Code 接入、归档、重装和卸载。Node Hook 测试通过 3 项，`cargo test --offline --locked --test local -j 3` 通过 211 项。Rust 格式、严格 Clippy 和 diff 检查通过。Windows 原生验收待复跑。

## 2026-11-28 · 控制台按凭据启用登录方式

基于 main `4f69478`，使用 Linux、Rust 1.98.0、Node.js 24.22.1 和隔离合成数据。

- `npm --prefix ui test` 通过 33 项。真实控制台进程拒绝已删除的启动参数。Rust 格式、默认全目标严格 Clippy 和 diff 检查通过。
- 在独立安装状态下，用同一个 API 启动两个控制台。管理员控制台接受 `admin` 密码。仅持工作区 Key 的安装接受该 Key，即使继承了已有的账号数据库路径也拒绝管理员密码。卸载工作区控制台后，API 仍就绪。
- `tools/installer_smoke.py` 通过部署、两端接入、Run 与会话归档及卸载。本轮未验证 Windows 原生运行。

## 2026-11-28 · 清理冗余开发工具

基于 main `d8dd128`，使用 Linux、Rust 1.98.0、Node.js 24.22.1 和隔离合成数据。

- `cargo fmt --all -- --check`、`cargo clippy --locked --offline --all-targets -j 3 -- -D warnings`、`git diff --check` 和更新后的文档链接检查通过。Python `unittest discover` 在 `tools` 和 `evals/pilot` 分别通过 3 项与 58 项。
- `tools/anyseek_smoke.py --embedded --binary <origence>` 通过。用 CI 固定的独立 AnySeek `6a46fc7` 运行 `--cargo-tests --binary <origence> --run python3 tools/smoke.py --binary <origence>`，真实后端合同 8 项、HTTP/MCP、重启和撤回检查通过。已移除的选项返回参数错误。
- `tools/installer_smoke.py --binary <origence> --claude <claude> --codex <codex>` 通过部署、接入、重装和卸载。npm 注册表拒绝连接，控制台使用同一锁文件的既有依赖重新构建。未运行 Windows 原生或真实模型验收。

## 2026-11-28 · 移除旧 Key 列表和指定审阅者

在实现提交 `1282215c4151bafaafd4a215e1dc556ee8724750` 上使用隔离新库。管理员只能查询当前
工作区 Key。Skill 审核改由管理员完成，复测了候选修订、审批摘要、撤回来源和两类凭据轮换。
Linux 上 468 项 Rust 测试和 33 项 UI 测试通过。全特性、仅 `sqlite` 的严格全目标 Clippy 和
格式检查通过。Chromium 核验 Key 管理和 Skill 起草、审核、发布。CI 固定的独立 AnySeek
`6a46fc7` 上通过 UI、HTTP 和 MCP 冒烟，包括 Key 轮换、工作区隔离和同版本重开。
Windows 的未使用导入和插件夹具断言已修正，原生验收由 GitHub CI 复核。

## 2026-11-28 · 单 Key 工作区的 Skill 审核

验证实现提交 `9e32c9e67996501f6aca9b71c26d205d48669fd4`，main 基线
`496960f17f67682c994fb608d94518289bad6ea1`。使用 Linux、Rust 1.98.0、Node 24.22.1 和隔离新库。
CLI、HTTP 和公开 Rust 接口覆盖工作区 Key 提交、禁止自行审批、审核只披露选定依据和包文件、
同租户工作区隔离、分页、拒绝、摘要校验及重复审批审计。测试用包含私有会话引用的 Run 验证了审核，
并在轮换管理员凭据和工作区 Key 后读回原候选、继续发布同一批准包。

完整 Rust 测试通过 478 项，按配置忽略 8 项。格式、全特性和仅 `sqlite` 的全目标严格 Clippy 通过。
Chromium 156.0.8078.79 通过 `check-key-management-browser.cjs`。浏览器用工作区 Key 提交，
切换管理员账号，验证所选工作区的审核和发布，并确认发布前后的下载权限。33 项 UI 测试、类型检查
以及实际 Origence 进程的 HTTP MCP 冒烟通过。本轮使用合成数据。原生 Windows、真实客户端及 GitHub CI 待验收。

同步宿主特性变更后，在 `faaeb1494138e154a515acaeb80939476a02e8a7` 复测，main 基线为
`c716e0c4ed55f5fcae87fb5a54a466eee2fc64f4`。默认 Rust 测试通过 478 项，忽略 11 项。
仅启用 `host` 时两项 Skill CLI 回归也通过。Chromium 和 HTTP MCP 冒烟在重新构建的默认二进制上复测通过。
全特性、仅 `host`、仅 `sqlite` 的全目标严格 Clippy 及格式检查通过。

同步 #187 后，在 `09493a735a526ed6e2f51affaced8c2f5d657c68` 复测，main 基线为
`d8fd22da59b9f79fe11e779386f248ecd1d3c9fc`。Linux 上 469 项 Rust 测试通过，按配置忽略 11 项。
全特性与仅 `sqlite` 的全目标严格 Clippy、格式、33 项 UI 测试、15 项 Agent 协议夹具及 HTTP MCP
冒烟通过。Chromium 验证工作区隔离、Skill 审核和发布、内容历史恢复、按日期引用原文及撤回。隔离安装器验证启动时
登记管理员、创建工作区、重装时复用管理员以及在指定工作区写读合成 Run，最后卸载。未运行真实客户端。

## 2026-11-28 · 工作区凭据隔离与管理员账号

验证提交 `4cbdc4960b07f5ce674afa599a31a424b1a3f381`，main 基线
`340aa501d101f7d0beebc6aa3b32a67b65ebc015`，使用 Linux、Rust 1.98.0、Node 24.22.1 和隔离新库。
HTTP、MCP 和 Rust 库回归确认同租户工作区也要求各自的凭据，工作区请求头不能扩大访问范围。
在模型 I/O 期间轮换 Key 后，旧身份无法完成读写，后台任务使用有效 Key 重试并保留原提交者。
完整 Rust 测试通过 476 项，按配置忽略 8 项。格式、全特性与仅 `sqlite` 的全目标严格 Clippy、HTTP MCP 冒烟通过。

33 项 UI 测试及类型检查通过。Chromium 验证管理员账号、单工作区 Key 登录、导航焦点、内容标签页和工作区 Key 轮换。
隔离部署实测初始化、重装、提供既有管理员凭据、合成 Run 写入读回及卸载。双客户端安装验收脚本已更新为各工作区使用自己的 Key，
本轮完成语法检查。原生客户端、原生 Windows 和 GitHub CI 待验收。

## 2026-11-28 · 管理员恢复版本及撤回来源

验证提交 `0de6327ac945bddd07bd7ab01d7772bcbea6df8f`，main 基线
`340aa501d101f7d0beebc6aa3b32a67b65ebc015`，使用 Linux、Rust 1.98.0、Node 24.22.1 和隔离新库。
定向 HTTP 与 Rust 库测试确认 v1 恢复为 v3，恢复与撤回记录管理员身份。撤回 v1 的来源后，v1 和 v3 阻断读取，
使用独立来源的 v2 仍可读取，排队中的恢复取消，新的恢复请求被拒绝。测试也核对了来源正文保留、请求重放、
过期版本条件、跨工作区拒绝，以及私有问答来源仍受原有保留规则保护。

完整 Rust 测试通过 487 项，按配置忽略 8 项。Rust 格式、全特性与仅 `sqlite` 的全目标严格 Clippy、34 项 UI 测试、
类型检查及 HTTP MCP 冒烟通过。Chromium 156.0.8078.79 经真实回环服务验证管理员读取固定版本、恢复、
查看和撤回来源。控制台会话及内容标签页回归使用合成夹具。原生 Windows 和 GitHub CI 待验收。

## 2026-11-28 · 移除旧版控制台 Key 和子工作区入口

验证提交 `3eb7daf8b220430406c5300781c697002c28c97f`，main 基线为
`340aa501d101f7d0beebc6aa3b32a67b65ebc015`，使用 Linux、Rust 1.98.0、Node 24.22.1 和隔离新库。
HTTP 测试覆盖已移除的管理员多 Key 操作和子工作区列表、保留的单 Key 轮换，以及旧凭据仍有效。
默认特性的完整 Rust 测试通过 486 项，按配置忽略 8 项。
格式检查及全目标严格 Clippy 通过，涵盖全特性、仅 `sqlite` 和无默认特性。HTTP MCP 冒烟通过。

34 项 UI 测试和类型检查通过。Chromium 156.0.8078.79 使用合成数据通过 `check-key-management-browser.cjs`、
`check-console-session-browser.cjs` 和 `check-navigation-focus-browser.cjs`。覆盖账号登录后轮换所选工作区 Key、
普通 Key 无法调用轮换、其他工作区凭据仍然有效、界面不再自动列出子工作区，以及移除菜单后的导航焦点和 Tab 顺序。
原生 Windows 和 GitHub CI 待验收。

## 2026-11-28 · 管理员在所选工作区管理记忆和知识

代码和浏览器验证提交 `b534ee9bf521e8e9e15830e06368a1e0ab68bcbd`，合入 main
`340aa501d101f7d0beebc6aa3b32a67b65ebc015` 后在 Linux、Rust 1.98.0、Node 24.22.1 和隔离新库复测。
工作区访问的 6 项用例通过。回环 HTTP 验证管理员创建记忆，创建和更新知识，上传附件，取消和重试任务，读取指定历史版本，执行幂等删除，以及轮换管理员凭据后旧权限失效。
同租户另一工作区不能读取任务或引用附件，不能更新或删除目标内容。审计记录选定工作区和管理员凭据的内部身份。
默认特性的完整 Rust 测试通过 486 项，按配置忽略 8 项。格式检查及全目标严格 Clippy 通过，涵盖全特性、仅 `sqlite` 和无默认特性。

34 项 UI 测试、类型检查和 HTTP MCP 冒烟通过。Chromium 156.0.8078.79 通过
`check-key-management-browser.cjs` 和 `check-console-session-browser.cjs`。浏览器用管理员账号在回环服务中完成
创建、更新、删除知识，也验证普通账号被拒绝、工作区 Key 轮换和全局审核入口。
本轮使用合成数据。原生 Windows 与 GitHub CI 待验收。

## 2026-11-28 · 管理员命名与单 Key 作业轮换

基于 main `92759833a943d8f5529e2938e77d0c10b636cd75`，Linux、Rust 1.98.0 和 Node 24.22.1。
`cargo test --locked --offline --test local workspace_access::` 通过 5 项。新 Key 通过 HTTP、MCP 和公开库接口
读回原会话及来源、Run、记忆和知识，旧 Key 的 HTTP 及 MCP 请求返回 401。待处理的知识任务发布新版，
取消的记忆任务经新 Key 重试完成。原任务保留提交者，另一个工作区的 Key 继续有效，且无法读取该知识。
默认特性的 `cargo test --locked --offline --no-fail-fast --quiet -j 3` 通过 486 项，忽略 8 项。
格式检查、全特性全目标严格 Clippy 和本地 HTTP MCP 冒烟通过。MCP 检查覆盖协议协商、工具契约及撤权。

`npm --prefix ui run check` 与 34 项 UI 测试通过。Chromium 156.0.8078.79 通过
`check-console-session-browser.cjs` 和 `check-key-management-browser.cjs`，覆盖新管理员名称、登录、
平级工作区创建、密钥轮换和全局知识审核。浏览器使用回环服务和合成数据。原生 Windows 待运行。

## 2026-11-28 · 删除旧的 `api` 启动命令

基于 main `c716e0c` 与 #187 的客户端模块清理提交 `4877b20`。Linux、Rust 1.98.0，使用合成测试材料。

- `cargo fmt --all -- --check` 与 `cargo clippy --offline --locked --all-targets -j 3 -- -D warnings` 通过。严格 Clippy 同时通过 `--no-default-features --features host` 和 `--no-default-features --features sqlite`。
- `cargo test --offline --locked --test local -j 3 local_app::` 通过 12 项。旧命令返回参数错误，`serve` 重开后仍能通过 HTTP 查询。实际 Node Hook 和双端私有归档的两项定向回归同样通过。- `cargo test --offline --locked --no-default-features --features host --test anyseek -j 3` 通过 7 项，需真实 AnySeek 的 8 项保持忽略。用 `tools/plugin_smoke.py --bind 127.0.0.1:0` 在客户端 PATH 无 Origence 二进制时验证 Codex 0.171.0 和 Claude Code 2.1.330，两端均通过。Windows 未在本地运行。


## 2026-11-28 · 移除 Rust 客户端模块

基于 Origence main `496960f` 与 #187 的共享 Hook 提交 `f314875`。环境为 Linux、Rust 1.98.0、Node.js 24.22.1。客户端输入和模型响应均为合成材料。

- `cargo fmt --all -- --check` 和 `cargo clippy --offline --locked --all-targets -j 3 -- -D warnings` 通过。严格 Clippy 也在 `--no-default-features --features local-storage` 和 `--no-default-features --features sqlite` 两种组合通过。
- `cargo test --offline --locked --test local` 的定向过滤 `agent_hooks::`（1 项）、`turn_sync::`（1 项）、`mcp_runs::`（3 项）、`foundation_http::`（3 项）和 `local_app::cli_exposes_only_serve`（1 项）通过。覆盖安装入口、队列重试、私有归档、MCP 复用 Run 身份及授权 Skill 包下载。`cargo test --offline --locked --test skill-workflow -j 3` 通过独立的起草、审批、发布和撤回回归（1 项）。
- `node --disable-warning=ExperimentalWarning --test tools/plugin-hook.test.mjs` 通过 3 项，`python3 -m unittest discover -s evals/pilot -p 'test_*.py'` 通过 58 项。独立合成夹具检查把下载的 Markdown 与文本引用写到两种测试项目布局，并核对收到 HTTP 404 时未创建目标目录。
- `python3 tools/plugin_smoke.py --binary <origence> --claude <claude> --codex <codex> --bind 127.0.0.1:0` 用 Codex 0.171.0 和 Claude Code 2.1.330 验证通过。本地未验证 Windows 或真实模型的 Skill 加载。

## 2026-11-28 · 共享 Node.js Agent Hook

基于 #187 的 `8b051a9`，Linux、Rust 1.98.0、Node.js 24.22.1。Codex 0.171.0 和 Claude Code 2.1.330 使用合成 HTTP 及模型响应。

- `node --disable-warning=ExperimentalWarning --test tools/plugin-hook.test.mjs` 通过 3 项，覆盖进程锁互斥及异常退出后的恢复、事件适配和归档脱敏。
- Rust 集成测试过滤 `local_app::cli_exposes_only_serve`、`client_hooks::` 与 `turn_sync::`，通过 1、6、1 项。验证 Rust 主程序入口、真实 Run 和归档接口、权限隔离和回执丢失重试。
- `python3 tools/plugin_smoke.py --binary <origence> --claude <claude> --codex <codex> --bind 127.0.0.1:0` 和 `python3 tools/installer_smoke.py --binary <origence> --claude <claude> --codex <codex>` 通过。两端安装同一包并在客户端 PATH 无 Origence 二进制时上报。
- 用旧 Rust Hook 生成失败待重试的 Run 和私有问答队列。退出旧进程后，Node.js 从原 v1 文件重试。两端均保持原作用域、事件 ID 和 JSON 内容。Windows 和真实模型未在本地运行。

## 2026-11-28 · 精简 CLI 与启动登记管理员

基于 main `340aa50`。Linux、Rust 1.98.0、Node 24，全部使用合成数据和临时目录。

- `cargo fmt --all -- --check` 通过。默认构建和独立 AnySeek 宿主构建均通过 `cargo clippy --offline --locked --all-targets -j 3 -- -D warnings`，后者加 `--no-default-features --features local-storage`。
- `cargo test --offline --locked --test local -j 3` 分别按 `local_app::`、`client_hooks::` 和 `workspace_access::` 过滤，12、6、5 项通过。验证二进制命令面、兼容别名、存量管理员不被更换、在线创建工作空间和实际 Hook。
- `python3 tools/anyseek_smoke.py --embedded --binary <origence>`、`python3 tools/mcp_smoke.py --local --binary <origence>`、`python3 tools/private_archive_smoke.py --binary <origence>` 及 `npm test --prefix ui` 通过。真实本地安装器和控制台验证普通安装、拒绝 `--init`、重装以及卸载保留数据。
- 未在 Windows 或 Docker 上执行本改动的验证，也未启动真实模型或原生 Claude Code / Codex 联调。
## 2026-11-28 · 宿主构建特性简化

基于 main `496960f`，Linux 和 Rust 1.98.0。默认构建、仅 `host` 和仅 `sqlite` 三种构建的
`cargo clippy --locked --offline --all-targets -- -D warnings` 均通过。后两种使用
`--no-default-features --features host` 或 `--no-default-features --features sqlite`。
格式和差异检查通过。`cargo tree` 确认默认构建包含 AnySeek SDK 和 SQLite，仅 `host` 包含 SQLite，
关闭全部默认特性的核心构建不依赖 SQLite。

- `cargo test --locked --offline --no-default-features --features host --test anyseek` 7 项通过，8 项跳过。
  验证远端宿主拒绝缺失的远端配置与 `--local`。
- `cargo test --locked --offline --test anyseek` 6 项通过，8 项跳过。
  `python3 tools/anyseek_smoke.py --embedded --binary <origence>` 通过，覆盖嵌入式 AnySeek
  发布、诊断、重放、重启和拒绝重建丢失的 Catalog。
- `cargo test --locked --offline --no-default-features --features sqlite --test identity-layout`
  默认跳过 3 项。追加 `identity_layout_before_after -- --ignored --exact` 后，指定诊断通过。

未在本轮运行独立 AnySeek 服务、Docker 镜像或 Windows 原生构建。

## 2026-11-28 · 全局知识检索审查

基于 `14278f4`，Linux 和 Rust 1.98.0。真实 HTTP 协议夹具通过 257 个已批准分块的跨批次检索和
合并排名，另在全局正文读取期间下架，确认最终响应只保留仍可见的工作区结果。原回执丢失、
固定版本、来源删除和下架后 Run 重放拒绝等断言同时通过。

## 2026-11-28 · 全局知识正文迁入 AnySeek

基于 main `340aa50`，Linux 和 Rust 1.98.0。库测试 232 项、本地集成测试 225 项通过。
全局知识回归复跑覆盖写入回执丢失后的续跑、待审隔离、跨租户读取、固定版本、私有来源删除、
篡改正文拒绝返回，以及下架后拒绝 Run 回放。全功能和仅 `sqlite` 的全目标严格 Clippy、
Rust 格式检查、`git diff --check` 通过。

使用独立 AnySeek `6a46fc7` 运行 `tools/anyseek_smoke.py --anyseek-binary <anyseek_server> --run python tools/mcp_smoke.py --binary <origence>`，
验证 HTTP/MCP 全局读取与重启。未运行原生 Windows 或 GitHub CI。

## 2026-11-28 · PR #186 构建与远端发布回归

基于 `24d847b`，在 Linux 和 Rust 1.98.0 下复现无特性构建的未使用代码错误。
修复后，无默认特性与仅 `sqlite` 的严格 Clippy 和完整测试通过。
使用 CI 固定的独立 AnySeek `6a46fc7` 运行 `tools/anyseek_smoke.py --cargo-tests --binary <origence> --anyseek-binary <anyseek_server>`，
8 项真实后端契约及 HTTP/MCP 重启冒烟通过。回执丢失测试核对实际发布和续写的操作纪元相同，
并检查完成后移除 SQLite 的重试记录。

## 2026-11-28 · 发布重试、证据和检索存储清理

基于 `ca40c0c`（main `9275983`），Linux、Rust 1.98.0、Node 24.22.1，使用隔离的新库。
`cargo test --locked --offline --lib --test local` 通过 232 项库测试和 225 项集成测试。
回归核对无模型发布在提交回执丢失后的重启恢复、篡改摘要时拒绝重写、Run 重放不存拼接文本且
在检索后端离线时仍可重放普通证据、外部核验引用的幂等与权限、Skill 批准包的精确读取，
以及 Improve 完成后的计数和子任务回执。控制台类型检查及 34 项测试通过，覆盖外部引用的展示和失效后的清除。

`python tools/anyseek_smoke.py --embedded --binary <origence>` 通过真实嵌入式引擎的发布、
诊断、重放和重启。另用回环合成模型通过三份中文知识文档核对摘要单块 AND、独立排序贡献、
原文关键词分支隔离，以及重启后结果一致。格式、全功能与仅 `sqlite` 的全目标严格 Clippy、
`git diff --check` 通过。未运行原生 Windows、独立远程 AnySeek、真实模型或 GitHub CI。

## 2026-11-28 · 发布与经验副本精简

基于 main `9275983`，Linux、Rust 1.98.0 和隔离 SQLite 数据库。运行
`cargo test --locked --offline --lib --test local`，234 项库测试及 224 项集成测试通过。
格式检查、全功能及仅 `sqlite` 的全目标严格 Clippy、“git diff --check”均通过。
消息批次在完成时只保留精确回执元数据，既有故障重启测试核对原分块标识及模型调用次数。
经验通过公开接口核对来源事件不再重复存正文，已发布版本与原始来源返回相同文本。
使用 `tools/anyseek_smoke.py --embedded` 和隔离 HTTP 冒烟验证了真实嵌入式 AnySeek
的发布与重启，另核验中文经验、SQLite 副本清理与撤回。未运行原生 Windows 或远端 CI。

## 2026-11-28 · 部署管理员与平级工作区

基于 main `dc1f040`，在 Linux 上使用 Rust 1.98.0、Node 24.22.1 和隔离 SQLite 数据库。
`cargo test --locked --offline --lib --test local` 通过 234 项库测试和 224 项本地集成测试。测试覆盖工作区 Key
不能创建平级空间、创建重试不再返回明文 Key、轮换保留逻辑身份、成员授权和跨工作区隔离。
Rust 格式检查、全功能与仅 `sqlite` 的全目标严格 Clippy、Node 与 Python 语法检查、
`npm --prefix ui run check`、34 项 UI 测试和 `git diff --check` 均通过。

Chromium 156.0.8078.79 的 `check-key-management-browser.cjs` 对真实回环服务验证了部署管理员账号登录、
创建平级工作区、轮换后旧 Key 返回 401 及全局知识审核。`check-console-session-browser.cjs` 对合成回环服务
复核了普通账号的工作区列表隔离、Key 登录和部署管理员的查看入口。隔离本地安装验证了 `origence-deploy install --init`
创建管理员及密码登录、`--verify-write` 写入并读取合成 Run、重装复用及卸载保留数据库。使用已有工作区 Key 的安装在显式提供
部署管理员 Key 后可启用部署管理员账号登录，保留原工作区，后续运行复用该配置。未运行原生 Windows 或远端 CI。

## 2026-11-28 · 控制台会话命名

基于 main `41a0ae2`，Linux 上的 Node 24.22.1 通过类型检查和 34 项 UI 测试，包括按原范围重试清空会话记录。
Chromium 156.0.8078.79 使用回环合成服务通过控制台会话、导航焦点和窄屏模拟触控检查。
覆盖新旧书签、单 Key 工作空间的只读会话、部署管理员查看会话以及明暗主题下的导航焦点。
同步核对四个更新后的中英文文档锚点。未运行 Windows 或实体触控验证。

## 2026-11-28 · Windows Agent 接入的 Key 存储

基于 main `eb37e8f8fd401f1f24d7ef3db55238568dd8e7c9`。Linux、Node 24.22.1 和回环 HTTP/MCP
夹具运行安装入口。模拟 Windows 用户环境覆盖无参数重装、旧记录原文清理、换 Key 的确认规则、
卸载清除安装器设置的值及保留用户设置的值。Linux 的接入、重装和卸载也通过合成夹具。
Rust 1.98.0 格式和全目标严格 Clippy、Node 和 Python 语法检查、`git diff --check` 通过。
原生 Windows 安装器冒烟已补充对应断言，待在 Windows 运行。

## 2026-11-28 · 控制台登录切换与浅色样式

基于 main `91479ea`，Linux 上的 Node 24.22.1 通过 `npm --prefix ui run check` 和 34 项 UI 测试。
Chromium 156.0.8078.79 对回环合成服务通过 `check-console-session-browser.cjs`、`check-navigation-focus-browser.cjs`、
`check-narrow-touch-browser.cjs` 和 `check-asset-tabs-browser.cjs`。
验证账号与 Key 的单表单切换、键盘焦点、凭据清除、两种部署的登录，以及 320–1440px 的导航与页面布局。
375px 下「用 Key 登录」的文字对比度为浅色 7.55:1、深色 10.45:1，模拟触控目标至少 44×44 CSS px。
触控为浏览器模拟，未运行 Windows 或真实部署。

PR #180 的 `6781757` 之后调整总览层级和配色，并在同一环境复跑上述类型检查、34 项 UI 测试及四组 Chromium 回归，全部通过。
新版 375px 登录链接实测对比度为浅色 7.49:1、深色 10.66:1，模拟触控目标仍至少 44×44 CSS px。

## 2026-11-28 · 安装器默认启用项目私有问答归档

基于 main `493e38b` 的独立工作树，使用 Windows、Rust 1.98.0、Node 24.15.0 及新建测试库。
`cargo fmt --all -- --check`、`cargo clippy --locked --all-targets -- -D warnings`、
`node --check tools/install.mjs`、安装冒烟脚本的 Python 语法解析及 `git diff --check` 通过。
`cargo test --locked --test local -- turn_sync::` 通过 1 项，覆盖双客户端 Hook、空配置暂停、项目隔离和轮次重试。
`cargo test --locked --test local -- client_hooks::` 通过 6 项。

## 2026-11-27 · 单 Key 部署与全局知识清理

基于 PR #178 的 `ec3aebc` 和后续清理，使用 Windows、本地嵌入式 AnySeek 与 Rust 1.98.0。
`cargo fmt --all -- --check` 和 `cargo clippy --locked --all-targets -- -D warnings` 通过。
`cargo test --locked --test local` 分别以 `global_knowledge`、`workspace_access` 和 `mcp_runs` 为过滤条件运行，合计通过 9 项。
手工检查了批准时读取正文的 SQL。仍在同一事务按发布 ID 读取单表、按字节起点排序，并验证内容哈希。
补齐 Agent 连接权限后，`cargo test --locked --test local -- mcp_http` 通过 4 项。真实 MCP 握手产生的活动
可用本空间 Key 读取，指定同租户的另一个空间返回 403。控制台也验证了本空间连接列表和跨空间拒绝。
更新原有权限断言后，`cargo test --locked --all-targets` 完整复跑，485 项通过、8 项按配置跳过。

Node 24.15.0 的 `npm --prefix ui test` 通过 34 项。`node ui/scripts/check-console-session-browser.cjs`
通过本机 Chromium 合成服务验收，包括审核分页重试、按检索范围打开固定版本、成员账号登录和单 Key 登录。
Windows 公共部署入口在临时目录中验证了两个模式的控制台登录和 Run 读取。新部署还验证了管理员 Key 登录，
并确认外部配置指向不存在的账号库时也能启动，且部署未创建账号库。成员授权模式按原流程创建并使用账号库。
上述本地检查未重跑 Linux 或完整原生 Agent 安装套件。

## 2026-11-27 · MCP 与客户端 CI 契约修复

基于 PR #178 的 `37129e8` 和后续修复，在 Windows 使用 Rust 1.98.0、隔离新库和嵌入式 AnySeek。
`cargo fmt --all -- --check`、严格 Clippy、Python 与 Node 语法检查，以及 `git diff --check` 通过。
原 Linux CI 在 MCP 输入字段核对处失败。Windows 本机重新运行 `tools/mcp_smoke.py --local`
通过四种协议版本的结构校验、固定版本全局知识读取、审核前与下架后的拒绝、错误保护及服务重开。

Windows 原生客户端验收固定使用 Codex 0.171.0 与 Claude Code 2.1.330。修复前，Codex 已返回五个启用的 Hook，
旧断言仍要求四个。更新后，`tools/plugin_smoke.py --bind 127.0.0.1:0` 对两端通过真实安装、
默认与选定工作空间、历史版本读取、Run Hook 和卸载。本机 8080 端口已被占用，验收使用临时回环端口。
安装器验收增加了离线轮换后重新连接的用例。HTTP 与 MCP 核对相同的逻辑 Key 和会话。

## 2026-11-27 · 全局知识与部署 Key 初始化

基于 `55c0ece` 的 Windows 工作树，使用 Rust 1.98.0、Node 24.15.0 和新数据库。
`cargo fmt --all -- --check`、`cargo clippy --locked --all-targets -- -D warnings`、`git diff --check` 通过。
`cargo test --locked --lib --quiet` 通过 233 项。隔离构建的 `cargo test --locked --target-dir
target/run-admin-check --test local --` 筛选全局知识、工作空间、会话、证据包、目录、语义提取、
HTTP/MCP、Run 和检索用例，62 项通过。新增用例覆盖跨租户权限、固定版本、驳回、重开后审核、
联合召回，以及下架后禁止重放相关 Run 上下文。校准了一项仍预期本区管理员不可读同区 Run 的旧断言。

隔离副本的 `npm test` 通过 34 项。本机 Chrome 的 `check-console-session-browser.cjs`
验证工作空间提交、部署管理员审核、已发布目录和下架，并回归登录与只读查看。
使用真实本机 SQLite 和嵌入式 AnySeek 的隔离部署验证了 `origence-deploy --init` 签发两把 Key、
控制台登录、发布和联合召回、下架、重复安装、强制重建时保留备份及卸载保留数据库。部署脚本与浏览器安装验证脚本通过
Node 语法检查，完整客户端安装烟测脚本通过 Python 语法检查。Linux 环境不可用，现有 dev 未切换。

## 2026-11-27 · 单 Key 会话自动提取

基于 `55c0ece` 的 Windows 工作树，使用 Rust 1.98.0 与新建测试数据库。
`cargo fmt --all -- --check`、`cargo clippy --locked --all-targets -- -D warnings` 和 `git diff --check` 通过。
`cargo test --locked --lib --quiet` 通过 233 项。默认目标目录的在线服务占用了 `origence.exe`。
用 `cargo test --locked --target-dir target/run-admin-check --test local --` 筛选工作空间、会话、语义提取、
目录、HTTP/MCP、Run 和检索用例，48 项集成测试通过。隔离构建的 CLI 在新库上通过单 Key 工作空间创建、
工作空间 Key 轮换和部署管理员 Key 签发。
同一隔离目录的 `local_app::local_host_api_cli_mcp_models_and_recovery` 额外通过 1 项，回归旧提取、HTTP、MCP 和恢复流程。
真实 SQLite、合成 AnySeek 和模型端点验证了归档回执、服务重开、Key 轮换、提取记忆的检索与空间隔离，
以及删除后的重放保持原任务和原问答。真实模型提取质量和 Linux 未验证。

## 2026-11-27 · 部署管理员只读查看

基于 `55c0ece` 的 Windows 工作树，使用 Rust 1.98.0、Node 24.15.0 和新建测试数据库。
`cargo fmt --all -- --check`、`cargo clippy --locked --all-targets -- -D warnings` 和
`git diff --check` 通过。库测试通过 233 项。`cargo test --locked --test local --no-run`
因在线服务占用 `origence.exe` 返回 1。直接运行本轮生成的 `local` 测试程序，22 项集成测试通过。
测试使用真实 SQLite 与合成 AnySeek 归档，覆盖跨租户查看会话、Run 和已发布内容，拒绝混用不同空间的 ID，
拒绝工作空间 Key 访问管理接口、拒绝管理员 Key 写入业务数据、禁止响应缓存与旧管理员凭据失效。

隔离副本的 `npm test` 通过 34 项。合成 API 上的本机 Chrome 测试
`check-console-session-browser.cjs` 覆盖管理员 Key 登录、切换工作空间、查看原始问答、Run 事件与记忆，
并回归工作空间 Key 和现有账号的登录。Linux 环境不可用，运行中的 dev 服务继续使用现有版本。

## 2026-11-27 · 单 Key 工作空间与控制台登录

基于 `55c0ece` 的 Windows 工作树，使用 Rust 1.98.0、Node 24.15.0 和新建测试目录。
`cargo fmt --all -- --check`、`cargo clippy --locked --all-targets -- -D warnings`、`git diff --check` 与
`node --check tools/installer/protocol.mjs` 通过。`cargo test --locked --lib --quiet` 通过 233 项。
`cargo test --locked --test local --no-run` 因在线服务占用 `origence.exe` 返回 1，仍生成本轮 `local` 集成测试程序。
直接执行该程序的工作空间 Key、目录、HTTP/MCP、Run 与检索相关过滤项，21 项通过。覆盖单空间授权、拒绝多发凭据、
轮换保留会话、删除记忆，以及通过会话或来源接口删除原始问答均返回 403。集成测试使用真实本地 SQLite 和合成 AnySeek 夹具。

隔离副本的 `npm test` 通过 34 项。`check-console-session-browser.cjs` 在本机 Chrome 下通过 Key 登录、
单空间显示、会话只读浏览、刷新和现有账号入口回归。本机 WSL 仅有 Docker Desktop 内部发行版，Docker 引擎未运行，
本轮未执行 Linux 验证。在线服务继续使用原数据库和构建产物。

## 2026-11-27 · 工作区管理员只读查看 Run 链路

基于 `eef2134`，使用 Windows、Rust 1.98.0、Node 24.15.0 和新建的测试数据库。
`cargo fmt --all -- --check` 与 `cargo clippy --locked --all-targets -- -D warnings` 通过，
`cargo test --locked --lib` 通过 233 项。`cargo test --locked --test local --no-run` 在更新被在线服务占用的 `origence.exe` 时退出 1。
直接执行该轮生成的 `local` 测试二进制，20 项相关集成测试通过。
公共库、HTTP 和 MCP 验证了本区管理员可以读取他人已记录的事件正文，其他角色和其他工作区管理员受到隔离。
回归覆盖分页、固定前缀和写入限制、原始私有来源读取拒绝，以及撤回后保留事件位置和不可用数量。

`npm.cmd --prefix ui test` 通过 33 项，本机 Chrome 的 `check-navigation-focus-browser.cjs` 通过。
页面测试覆盖管理员打开其他 Key 的详情时显示可用的只读操作，以及旧 API 响应中的入口回退。
在线 UI 已返回读取后端授权的前端资源。本轮未执行 Linux 验证或切换在线 API。

## 2026-11-27 · 移除运行总览的计量卡片

基于 `eef2134` 的 Windows 工作树，使用 Node 24.15.0 和 Rust 1.98.0。
`npm.cmd --prefix ui test` 通过 32 项，覆盖接口返回有值或空计量时的趋势展示、时间范围切换和重试。
`node ui/scripts/check-navigation-focus-browser.cjs` 在 Chrome 158.0.8127.88 通过，
覆盖 1440、1024 和 320 像素下的图表宽度、键盘操作、悬停和触摸。
`cargo fmt --all -- --check`、`cargo clippy --locked --all-targets -- -D warnings` 和 `git diff --check` 通过。
本地运行中的控制台返回了更新后的前端资源。

## 2026-11-27 · 独立 AnySeek 集合限额兼容

在 Linux x86-64、Rust 1.98.0 和合成新库上，使用独立 AnySeek Release
`74d48d92db27d4fa155ce38004ac079f3bf92835` 对照 Origence `d34804c` 与本次修复。
基线进程在普通知识发布时收到不含 `max_records` 的集合 Info 后退出。修复后的同一 HTTP
路径完成入库、发布及原文搜索。两版均通过私有归档配套恢复前后的 `directory_sha256`
比对，以及恢复后的轮次列表、回读和撤回。[AnySeek #229](https://github.com/TheLudlows/anyseek/issues/229)

- `cargo fmt --all -- --check` 和 `cargo clippy --locked --all-targets --all-features -- -D warnings` 通过。
- `cargo test --locked --test anyseek` 通过 6 项。集合检查覆盖缺省、正整数以及非法的已声明上限，并继续校验 `max_candidates`。
- `python3 tools/anyseek_smoke.py --anyseek-binary <固定 Release> --binary target/debug/origence --test-executable <上步测试程序>` 通过 8 项真实后端契约，并验证 HTTP、MCP、服务重开和撤回。
- 旧集合 Info 形状使用契约夹具校验。本轮联调使用上述 Linux 固定二进制。

## 2026-11-27 · 移除运行总览的时段明细

基于 `3a341e4`，使用 Windows、Node 24.15.0 和 Rust 1.98.0。`npm --prefix ui test` 通过 32 项，
覆盖运行总览移除折叠表格后仍能显示柱状图与计量。`node ui/scripts/check-navigation-focus-browser.cjs`
使用本机 Chrome 通过，覆盖不同视口下的柱状图布局、键盘操作、悬停和触摸。

`cargo fmt --all -- --check` 和 `cargo clippy --locked --all-targets -- -D warnings` 通过。
`cargo test --locked --test local catalog::` 在更新被运行中服务占用的 `origence.exe` 时退出 1。
直接执行本轮构建生成的集成测试二进制，`catalog::` 过滤下 7 项和 `foundation_http::` 下 3 项全部通过，
包括管理员可列出其他 Key 的 Run、但无法读取其链路的回归。在线 UI 返回了更新后的前端资源。
运行中的 API 使用旧版角色约束，未切换到新版二进制。

## 2026-11-27 · 运行总览显示工作区 ID

Windows 上验证 `3f86479`（基于 `d72a71a`）。Node.js 24.15.0 下，`ui` 的 `npm test`
通过全部 32 项测试，覆盖运行总览显示当前工作区 ID 和侧栏不显示该字段。
Rust 1.98.0 下，`cargo fmt --check` 与 `cargo clippy --locked --all-targets -- -D warnings`
通过。`git diff origin/main --check` 通过。未运行真实浏览器检查或 Rust 测试套件。

## 2026-11-27 · 写入权限包含审阅与发布

基于主干 `d34804c`，使用 Linux、新建合成库及 Rust 1.98.0。Skill 回归使用独立 writer 凭据提交、批准和发布，
并覆盖 reader 无法受任审阅或发布、候选与 Run 的私有隔离、旧批准失效及来源撤回。
工作区回归覆盖权限变更、旧 reviewer 角色拒绝、writer 版本恢复及任务重试、管理员专属清理。

234 项 Rust 库测试、220 项本地集成测试及 1 项 Skill CLI 测试通过。
Node 类型检查、32 项 UI 测试和 12 项受管 Run 测试通过。真实 Chromium 通过 API Key 三角色选择、
工作区授权与轮换，以及 Skill 的提交、批准和发布链路。全特性、仅 SQLite 及无默认特性的严格
Clippy 与格式检查通过。Windows 和既有数据库升级未验证。

基于 `88bb7a0` 的后续清理统一了角色校验，并删除任务重试中已无用途的通用权限参数。
Linux 上复跑上述 455 项 Rust 测试、32 项 UI 测试、Node 类型检查和严格 Clippy，
格式及更新文档的相对链接检查通过。本轮未复跑 Chromium 或 Windows。

## 2026-11-27 · 控制台登录与内容排版

基于主干 `d34804c52560936e0c654ef40a0440fba3a23ca8`。Node.js 24.22.1 类型检查与 32 项 UI
测试通过。Rust 1.98.0 格式检查与全目标严格 Clippy 通过。
Linux Chromium 156.0.8078.79 通过回环合成数据检查单列登录、错误提示后重试、工作区切换、
退出、键盘焦点、触控区、运行图表及知识目录与正文。检查覆盖 320 至 1440px 和明暗主题。
知识详情另测了原始来源页签、固定版本和比较，所测文本对比度为 6.52:1 至 9.63:1。

同步到主干 `3a341e4` 后，32 项 UI 测试、类型检查和上述 Chromium 回归再次通过。
同步到主干 `493e38b` 后，34 项 UI 测试和类型检查通过。Chromium 复跑了成员账号、工作空间 Key 与部署管理员 Key
登录、全局知识提交与审核、导航焦点、触控、正文和版本比较，以及精简后的运行趋势。

## 2026-11-27 · 私有归档直接删除

基于主干 `7b362c6d6aeed56fb4d438df00a2c08e356c7830`，使用 Linux 和新建的合成数据库。
`tools/private_archive_smoke.py` 在内嵌及独立 AnySeek（`6a46fc7`）均通过。
覆盖单轮删除、多批次清空与原范围重试、后续新增轮次保留、迟到写入无法复活、
删除前失败、删除后响应丢失、Run 事件保留及重放阻断，以及停机配套恢复。

Rust 1.98.0 下，234 项库测试、220 项本地集成测试及 7 项长期记忆测试通过。
格式检查、全特性全目标与仅 SQLite 的严格 Clippy 均通过。

Node 类型检查和 32 项 UI 测试通过。Chromium 使用真实控制台代理和回环 API 验证丢失删除响应后的
重试、截止序号后的新问答保留和 360px 布局。既有导航焦点回归在 1440、1024、320、736、375px
通过，其中 736/375px 覆盖明暗主题。使用合成数据，未运行 Windows 或生产数据迁移。

## 2026-11-27 · 项目改动后清理技能

基于 main `241374ed0f960a4aff67acb3e62a4c09ff5cea0f`，本次仅修改项目指令、技能及文档引用。

- 核对中英文技能的 5 节、27 条规则及 YAML 前置元数据、界面配置和自动匹配开关；`git diff --check`、`git diff --cached --check` 与 Python 3 / PyYAML 检查通过。
- 根 `AGENTS.md` 仅维护一份。删除翻译镜像前确认其没有独有约束；审查提交 `845aeab839716c6a32dc7741cfa727ad13019ed7` 的全部 80 篇 Markdown 及 120 个脚本、工作流和配置文件，修复现行导航与 SQL 约束锚点，并在双语文档约定中写明例外。未发现依赖镜像的双语检查脚本。
- 本次引用和锚点检查通过，其他历史验证条目完整保留。未修改运行时代码、未新增测试，未运行 Rust 或 Node.js 构建和测试套件；本次检查不代表运行时或 CI 验证结果。


## 2026-11-27 · 新建库的私有问答存储

基于 `c385544f8723f30f51654ac79d1c64143ff47716`，Linux x86_64、Rust 1.98.0。
独立 AnySeek 使用 CI 固定版本 `6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a`。

- `cargo test --locked` 通过 481 项。另运行 8 项固定版真实 AnySeek 合约。
  SQLite-only 和全特性的全目标 Clippy 均通过 `-D warnings`。格式、文档链接和 diff 检查通过。
- `tools/private_archive_smoke.py` 用实际 CLI、HTTP、MCP 验证了嵌入和独立后端。
  覆盖私有检索与共享隔离、按序读回、权限轮换、提交失败与丢回执、撤回竞态、
  Run 重放、SQLite 拒绝存入问答正文和 `archive-verify` 配套恢复。
- 用前 #168、#168 和 #170 前一提交生成的三个合成库验证拒绝旧 schema。
  `serve` 和 `archive-verify` 均拒绝打开，SQLite 文件 SHA-256 保持一致。
  本地验证限 Linux 和停机副本。

## 2026-11-27 · 原生私有轮次目录与直接发布经验

基于 main `a542ff0af5cd6ac8a315d6fe8d4a6c5f99734f57`，Linux x86_64，
Rust 1.98.0。独立 AnySeek 使用 CI 固定版本 `6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a`。

- 默认 Rust 回归通过 482 项，另通过 8 项真实 AnySeek 合约。SQLite-only 与全特性的全目标 Clippy 均以
  `-D warnings` 通过，格式和链接检查通过。
- 对实际 CLI、HTTP 和 MCP 复跑私有归档，嵌入与独立后端均通过。覆盖普通轮次无
  SQLite 目录行、按 ID 和序号读回、跨 key 与 workspace 隔离、丢失回执后查回、
  迟到写入与撤回竞态、混合 Run 的来源复核、以及成对停机备份恢复。
- 隔离库验证了前代 SQLite 正文的 `copy / verify / purge` 和 #168 库的显式切换。
  比对旧库原件、原标识、撤回和混合分页序号。五个并发首次提交在新集合返回同一回执。
- 关闭模型后，经真实 HTTP 与 MCP 分别用人工确认和固定文档版本发布经验，无需先归档
  私有问答。两种后端均可召回，并在文档撤回后隐藏依赖它的经验。原 Improve 与
  按业务时点的事实记忆走各自既有路径。

上述检查只使用一次性合成目录。Windows、真实数据迁移和在线备份恢复未在本轮验证。

以 `97d0bc6e264250c8cc939d3c66a294f22a4c19c7` 为基线复核。已用实际 CLI、
HTTP 和 MCP 复跑嵌入及独立 AnySeek。已知归档组缺失时，来源、单轮和检索返回 503。
按来源 ID 撤回未被引用的轮次不会补写 SQLite 证据。恢复清单随撤回标记变化，
后台物理清理已撤回记录时保持同一摘要。并发 Run 回归确认落败请求重放已保存结果，
且只为采用的轮次持久化证据。直接发布与 Improve 的 Learning 回归均通过。
本轮默认 Rust 套件通过 482 项，真实 AnySeek 合约通过 8 项。SQLite-only 与全特性的严格 Clippy、格式和链接检查通过。

## 2026-11-27 · AnySeek 私有问答归档（本地）

基线为 Origence `af9030310bd5d313e23d9ac42373fa0b1e7d38a7`。嵌入 SDK 维持
`5626dadfd5414b294a3cf0f6b845f5261760f68b`。独立 AnySeek 从 CI 固定的
`6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a` 用 Rust 1.99.1 构建。Origence
本地验证用 Linux x86_64 与 Rust 1.98.0。仅使用临时 SQLite、AnySeek 和合成问答。

- `cargo fmt --package origence -- --check`、`cargo clippy --locked --all-targets -j 2 -- -D warnings`、
  `cargo test --locked -j 2 --no-fail-fast`（484 项通过）和 `git diff --check` 均通过。
  `python3 tools/anyseek_smoke.py --anyseek-binary <CI 固定版本> --cargo-tests` 在仅
  `local-storage` 特性下另通过 8 项真实后端合约。无默认特性、`sqlite` 和 `local-storage` 的编译检查通过。
- `python3 tools/private_archive_smoke.py --binary <origence> --legacy-binary <af90303-binary>`
  通过实际 CLI、HTTP 和 Streamable HTTP MCP 的嵌入 AnySeek 测试。加
  `--anyseek-binary <CI 固定版本>` 通过独立 AnySeek 测试。两种拓扑均覆盖单轮精确读回、按序分页、
  多语言和 65,536 字节边界、关键词、合成 embedding 向量与混合召回、scope 隔离、轮换、共享内容无泄漏、
  Run 重放和旧前缀核验、分批迁移、未完成时拒绝清除和启动、显式清除与重复执行。停机成对备份恢复后比对目录摘要、
  SQLite 确认水位、AnySeek 版本和查询可见水位，复查顺序、关键词、向量和隔离。嵌入环境也验证缺少
  AnySeek 的 SQLite 单独副本无法通过核验。
- 独立 AnySeek 另覆盖提交前故障、未写入 pending 的过期 epoch 重试、写入后丢回执与重启按 ID 恢复、
  缺失组成员、正文哈希不符、撤回抢在迟到写入之前及读回途中撤权。迁移进程在 AnySeek 已提交而 SQLite
  尚未确认时被强制终止，重跑回读恢复同一轮次。SQLite 和 Origence 文件扫描核对测试正文未落入
  权威库、Blob 或 Run 重放副本。Rust Improve 回归核对冻结输入不含正文且持久化引文为哈希。
- 本地验证范围是 Linux、停机的文件目录备份及合成模型。Windows、真实 embedding 质量、
  对象存储或在线异步 AnySeek 快照、跨版本与真实会话迁移仍未验证。

提交 PR 前重新对齐 main `8d6605ff6dcb4ceaa60c72cd5a9106dcd2525461`。再跑嵌入和 CI
固定版独立 AnySeek 的私有归档冒烟及 8 项真实后端合约，并通过完整的真实 HTTP MCP 冒烟。
混合上下文复查了 #165 生效日前后的不同值、固定来源和 reader 拒绝访问私有路由。新增实测让
Run 重放暂停在私有正文读取，撤回同一快照的共享引用后释放请求，确认重放返回 404 而原私有轮次
仍可读。清理后的合成 SQLite 目录通过正文检查，未修改的切换前备份仍能读到原文。
验证针对活动文件和逻辑可见性。SQLite 页面、历史 WAL 和备份的物理擦除未验收。

#168 精简复核以 `4bfab721e981348024b14a7053d6e4568443e720` 为起点。
SQLite-only 与全特性的全目标 Clippy 均以 `-D warnings` 通过，默认 Rust 回归通过 478 项。
移除只覆盖旧 SQLite 正文扫描的 7 项内部测试。Context、Run 重放和 Improve 的现行入口继续
验证权限与引用。嵌入和固定版本独立 AnySeek 冒烟均检查无效复制参数不修改 schema、缺少目录的
旧来源阻止清除、错误类型的来源不能读回或召回。独立服务另将私有检索暂停在正文读回时，
撤回后恢复请求，验证 Context 在最终复核时剔除该轮次。清除操作未改动切换前的合成备份。

## 2026-11-27 · 日常上下文召回带日期的报销上限

基于 main `1a8544b647613864582354bc9f5942e69426b463`，Linux x86_64，Rust 1.98.0，
Node.js 24.22.1，Chromium 156.0.8078.79。合成报销规则通过实际 HTTP `/v1/context` 和
MCP `context_bundle` 验证中文问句召回、生效日前后、同日冲突、缺证据、字节预算、同租户跨工作区隔离和撤回后的重算。
Chromium 经实际控制台、HTTP 宿主和后台 worker 验证固定原文的 UTF-8 高亮、reader 的固定版本引文及撤回后重新打开失败。

- `cargo test --locked --no-fail-fast --quiet` 通过 485 项，保留默认忽略的 8 项 AnySeek 测试。
- `cargo fmt --package origence -- --check`、`cargo clippy --locked --all-features --all-targets -- -D warnings` 及 diff 检查通过。
- `npm --prefix ui test` 通过 31 项。设置 `NODE_PATH` 和 `CHROMIUM` 后，运行 `ui/scripts/check-context-policy-browser.cjs`
  和既有 `ui/scripts/check-context-knowledge-browser.cjs` 均通过。
- `python3 tools/mcp_smoke.py --binary target/debug/origence --local` 和 3 项 `tools/test_mcp_schema.py` 测试通过。

提取响应来自合成夹具。Windows、真实模型、原生 Agent 客户端和正式试点未验证。

PR #165 复核加入同工作区、同完整身份的已确认显式值。修复前，HTTP 历史查询同时返回该显式值和归纳历史值。
修复后，HTTP/MCP 返回的归纳主题在应用预算前排除同身份显式值，覆盖历史、当前、未知、同日冲突和预算省略。
另验证额外条件形成独立身份，以及未来冲突仅在选定时点冲突时才进入响应的冲突字段。

同步 main `af9030310bd5d313e23d9ac42373fa0b1e7d38a7` 后，HTTP 和 MCP Run 准备先检查写权限和归属，
再对 `as_of_ms` 返回 `INVALID_ARGUMENT`。两次拒绝均未写事件，同一事件 ID 去掉日期后可正常准备。
独立 HTTP/MCP 的日期召回及身份、预算回归在更新后的主干上通过。

## 2026-11-27 · 从 Run 详情起草 Skill 候选

基于 main `1a8544b647613864582354bc9f5942e69426b463`。Linux x86_64、Rust 1.98.0、
Node.js 24.22.1、Chromium 156.0.8078.79。用临时目录、回环服务和合成数据启动真实控制台及
Origence。通过账号登录和调用链路验证精确事件前缀、显式披露、保存回执丢失后幂等重试、
重新打开候选、仅改依据即使旧批准失效，以及窄屏布局。通过同一个宿主验证指定审阅者隔离、
发布权限、分发包内容、跨工作区拒绝和来源撤回。正式试点和原生客户端加载未执行。

```sh
cargo fmt --package origence -- --check
cargo build --locked --bin origence --bin origence-skill
cargo clippy --locked --all-features --all-targets -- -D warnings
cargo test --locked --no-default-features --features local-storage --lib --test skill-workflow
npm --prefix ui run check
npm --prefix ui test
python3 tools/ui_skill_smoke.py --binary target/debug/origence
node ui/scripts/check-run-coverage-browser.cjs
node ui/scripts/check-run-verification-browser.mjs
```

## 2026-11-27 · 恢复 AnySeek 默认关键词 AND

在 main `0c1f815bf579c8c653e47e2cc8ea254bc7e182b7` 上复现缺词误命中，原有真实后端合约为 7 项通过、1 项失败。
修复基于 main `1a8544b647613864582354bc9f5942e69426b463`，在 Linux x86_64 使用 Rust 1.98.0。
独立 AnySeek 使用 CI 固定的 `6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a` 和 Rust 1.99.1 从源码构建。

`python3 tools/anyseek_smoke.py --anyseek-binary <anyseek_server> --cargo-tests --binary <origence>`
通过全部 8 项真实后端合约。公开 Rust 库、HTTP 和 Streamable HTTP MCP 的默认关键词查询均覆盖全词命中、
部分缺词及全部缺词，并验证跨工作区隔离、密钥撤销、来源撤回、引用定位、发布与 Run 重放及重启。
默认特性 Rust 套件 484 项通过、8 项真实后端合约另行执行。格式检查、全目标严格 Clippy、
嵌入式 AnySeek 启动与重启，以及独立 HTTP、MCP 和 Node UI 冒烟通过。
24 题合成关键词种子评估完成，查询错误为 0。
本轮使用合成数据，无模型调用。Windows、真实模型检索质量和正式试点仍待验收。

## 2026-11-27 · 运行总览与路线图清理

基于 main `1a8544b647613864582354bc9f5942e69426b463`，Linux x86_64、Node.js 24.22.1、Chromium 156.0.8078.79、Rust 1.98.0。
`npm --prefix ui run check` 和 `npm --prefix ui test` 通过（31 项）。Chromium 的 `check-navigation-focus-browser.cjs` 和
`check-console-session-browser.cjs` 通过，覆盖趋势、计量、响应式导航、重试焦点和账号会话。
使用本地 Origence、Node 控制台及新建 SQLite，从浏览器登录，核对 26 条合成 Run 的 24 小时及 7 天趋势、
已上报的耗时、Token 与费用，以及由调用链路加载第 26 条 Run。总览仍显示服务就绪状态，已移除本页运行数。
同一幂等键和旧字段重放返回相同回执，单独改变 `publish_if_authorized` 得到 HTTP 409。
`cargo fmt --all -- --check` 和 `cargo clippy --locked --offline --all-features --all-targets -- -D warnings` 通过。
`cargo test --locked --offline --no-default-features --features local-storage --lib --test local --test memory-consolidation --quiet`
通过 239 项库测试、218 项本地集成测试和 6 项长期记忆测试，覆盖 Run 统计和计量、两个旧提取入口和受控提取。
未验证私有集成，也未启动正式试点。

## 2026-11-27 · 统一长期记忆写入和召回（本地）

基于 main `0c1f815bf579c8c653e47e2cc8ea254bc7e182b7`，Linux x86_64，Rust 1.98.0。
合成夹具通过 Rust、HTTP 和 MCP 写入事实和经验并共同召回。覆盖跨入口幂等、同键不同类型冲突、
私有会话所有权、跨工作区隔离、事实生效时点、经验条件、公开引用重新归档和两类来源撤回。

- 默认特性 `cargo test --locked --offline -j 3 --no-fail-fast --quiet` 通过 484 项，忽略 8 项。
- 仅 SQLite 的相同 Rust 回归通过 246 项，忽略 5 项。全特性、无默认特性核心和仅 SQLite 的
  全目标 Clippy 均以警告视为错误通过。格式和 diff 检查通过。
- `python3 tools/mcp_smoke.py --binary <origence> --local` 通过实际宿主的 MCP 协议、参数和
  凭据撤销检查。Python 工具套件通过 11 项，跳过 5 项。

模型调用使用合成协议夹具。Windows、真实模型语义质量和真实客户端验收待执行。

基于功能提交 `e9fdbc0ccc7f03983d23745492e8daba8864bbcf` 清理后，在同一 Linux 环境复跑默认
Rust 回归，484 项通过、8 项忽略。新增夹具验证同一经验的多个可搜索分块只返回一条结论和一个可归档引用。
全目标全特性严格 Clippy、格式检查、MCP 本地冒烟和 3 项 MCP schema 测试通过。

## 2026-11-27 · 简化独立证据的录入和显示

基于本地提取改动 `0d84a6c99ad6271af8c74f4274c0b3489e2f043d`。本地 HTTP 回归验证只提交目标身份时，
服务端保存受理时的发布版本。同一请求幂等重放，显式旧版本仍被拒绝，两个并发首次提取仍受版本校验。
旧提取独立证据可按固定版本读取，与使用事实键的已发布记忆区分。使用合成模型响应。

239 项库测试、217 项本地集成测试、6 项长期记忆测试、格式检查和全特性全目标严格 Clippy 通过。
Node 类型检查及 31 项 UI 测试通过，覆盖表单、独立证据详情和固定引用。Chromium 的资产页签与版本比较回归在
320、375、736、1024px 的明暗主题及 reader/writer 角色通过。测试环境为 Linux。

基于 `a989e7f2fcb4bb5f642ee28590f6ddd914b82e8c` 精简两个旧提取入口的共用发布流程，合并资产读取中的
身份查询。Linux 上复跑上述 Rust、Node 和 Chromium 检查，覆盖授权、精确版本读取、撤回和重放。

## 2026-11-27 · 模型提取追加证据

基于 main `c1ab0d5a82b5e098f699288c78dcb6b1f99f0cf2`。Linux x86_64、Rust 1.98.0。
通过 239 项库测试、217 项本地集成测试及 6 项长期记忆归纳专项测试。全目标全特性严格 Clippy、
格式检查、Node 类型检查及 30 项 UI 测试通过。

真实本地 HTTP 和模型夹具核对了受控提取的冲突证据、旧 `allow_update` 请求拒绝、人工确认后的版本发布、
保存计划后的重试和撤回。两个旧提取入口均验证了已有条目保持原版本、后续证据可单独检索。
长期记忆测试覆盖按生效日期查询、同日冲突和撤回后重算。模型响应来自合成夹具。

```sh
cargo test --locked --no-default-features --features local-storage --lib --test local --test memory-consolidation
cargo clippy --locked --all-features --all-targets -- -D warnings
npm --prefix ui run check
npm --prefix ui test
```

## 2026-11-26 · Codex 与 Claude Code 私有问答增量归档

基于 main `a5fbcd230795e2132362b6d5ae9a0240a8b36e53`，Linux x86_64、Rust 1.98.0。
跨进程合成 Hook 与真实 Origence HTTP 核对配对、脱敏、离线队列、回执丢失后逐字节重试、并发、内容冲突、
Key 和工作区隔离、来源撤回及未知证据的召回和 Improve 跳过。格式检查、全特性严格 Clippy、239 项库测试、
216 项本地集成测试和 3 项 Python MCP schema 测试通过。内嵌和 CI 固定的独立 AnySeek
`6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a` 的 HTTP MCP 冒烟均通过。独立夹具用 Rust 1.99.1 构建。
原生客户端、真实模型和 Windows/macOS 路径待验证。

2026-11-27 同步 main `224e1897ffe9fd886b706adb3d007a7e1e24e694` 后复核队列清理。格式检查、全特性严格
Clippy、239 项库测试、216 项本地集成测试、3 项 Python MCP schema 测试和独立 AnySeek HTTP MCP 冒烟通过。
独立 AnySeek 合约测试为 7 项通过、1 项失败。`tests/anyseek.rs:145` 的缺词检索断言在未改动的同一主干上复现。

## 2026-11-26 · 管理控制台视觉更新

基于 main `a5fbcd230795e2132362b6d5ae9a0240a8b36e53`，Node.js 24.22.1 类型检查和
30 项 UI 测试通过。Rust 1.98.0 格式检查与严格 Clippy 通过。
Chromium 156.0.8078.79 使用回环合成数据验证了 1440px 的趋势与计量并排、1024px 和
320px 的堆叠、736px 和 375px 的明暗主题导航，以及登录、工作区切换、键盘焦点和重试。
知识详情量测项的文字对比度为 6.0259:1 至 8.1043:1。320px、375px 和 736px 使用模拟粗糙指针
检查退出、弹窗和折叠控件的目标尺寸。

```sh
npm --prefix ui run check
npm --prefix ui test
for script in check-navigation-focus-browser check-asset-tabs-browser \
  check-console-session-browser check-narrow-touch-browser; do
  NODE_PATH=/path/to/playwright/node_modules CHROMIUM=/path/to/chromium \
    node "ui/scripts/${script}.cjs"
done
```

## 2026-11-26 · 运行创建趋势柱状图

基于 main `78f08ab95494eb9cca9944e3a87fa0181374e1ef`，Node.js 24.22.1 类型检查和 30 项 UI
测试通过。Chromium 156.0.8078.79 使用回环合成数据，在 1024px 浅色和 320px 深色窗口中验证 24
小时与 7 天时段、零基线与柱高、浏览器本地时间和毫秒边界、键盘和悬停、模拟触点、默认折叠明细
及请求失败后的重试焦点。736px 和 375px 的明暗主题导航回归通过。Rust 1.98.0 格式检查、
严格 Clippy 与创建统计、运行计量两项本地集成测试通过。

```sh
npm --prefix ui run check
npm --prefix ui test
NODE_PATH=/path/to/playwright/node_modules CHROMIUM=/path/to/chromium \
  node ui/scripts/check-navigation-focus-browser.cjs
cargo test --locked --no-default-features --features local-storage --test local catalog::run_
```

## 2026-11-26 · #149 中文检索质量回归

主干 `6201881` 的 S1 v2 三模式共完成 900 次 search 和 900 次 resolve，错误为 0。
试验门槛下，两种语义模式的留出误召回仍各为 4/4，原文覆盖降至 98.96%。
44 项 Python 评估测试、Rust 格式与严格 Clippy、逐题复算、权限和来源撤回验证通过。
[复跑报告与证据](../evals/retrieval/results/local-6201881-v2/README.md)

## 2026-11-26 · Agent 接入与本地部署拆分

基于 main `13e2a4cb7bea7e97f67525d138453b6f9a0fdba1` 在 Linux 上复跑原生 Claude Code、Codex
与 Chromium。部署先启动 API 和控制台，两端随后通过 Agent 入口接入，Codex 使用非默认 API 端口。
核对了旧安装记录升级、重复安装、无效 Key、Hook Run 读回、各自卸载、用户修改的 Codex MCP
条目保留和重建备份。Node 类型检查和 30 项 UI 测试、Rust 格式和严格 Clippy 通过。
Windows 原生验收已纳入这条测试，拆分后尚未在 Windows 或 macOS 运行。[复跑说明](INSTALLER.md)

命令为 `python3 tools/installer_smoke.py --binary target/debug/origence --claude /path/to/claude --codex /path/to/codex`。
加 `--browser` 并设置 `NODE_PATH` 与 `CHROMIUM` 可复跑浏览器。

## 2026-11-26 · Origence 本地安装器

基于 main `b4e8879fa952b5afd729fd5b89a630c6d5705696`，Linux x86_64、Rust 1.98.0、
Node.js 24.22.1、原生 Claude Code 2.1.330、Chromium 156.0.8078.79。
安装器用非默认端口、带空格的可执行文件与数据路径启动真实本地服务和控制台。通过 MCP
`initialize`、11 个工具和 `context_session` 核对身份，Claude Code 自己报告插件连接成功。
Chromium 用生成的账号密码登录，读到了真实 Hook 入口接收合成事件后写下的 Run。
Bash 和 Zsh 新进程验证持久化环境与 PATH。重复运行复用服务和 Run 探针，Reader 跳过写入，
错误 Key 返回 401，重建保留原库，卸载恢复原 shell 配置并保留随后独立添加的内容。
测试还用新配置接入已运行的 API，卸载保留该服务。在无 UI 构建产物与 Claude Code 的临时发行目录，
安装器构建了控制台并通过 npm 安装了固定客户端。215 项 Rust 本地集成测试、严格 Clippy、
Node 类型检查和 29 项 UI 测试通过。已有原生双客户端插件合成验收也在非默认端口通过。

```sh
python3 tools/installer_smoke.py --binary target/debug/origence --claude /path/to/claude
NODE_PATH=/path/to/playwright/node_modules CHROMIUM=/path/to/chromium \
  python3 tools/installer_smoke.py --binary target/debug/origence --claude /path/to/claude --browser
```

合成记录通过回环发送。本轮未使用真实模型，Windows 用户注册表和新进程继承由原生 Windows
验收工作流覆盖，当前未实际运行该安装器的 Windows 或 macOS 验收。[安装说明](INSTALLER.md)

在安装器提交 `6f8bf7a` 上复跑 Linux 原生 Claude Code 和 Chromium 验收。新版 `origence uninstall`
可在仓库外卸载，恢复 shell 和 PATH，保留数据库与备份。重复卸载返回跳过，旧安装状态提示使用脚本入口。
Rust 格式检查与严格 Clippy 通过。

基于 main `2c8a7147a7b4f2c6fadd447a256a726d65ba3abc`，独立 `origence-setup install`
和 `origence-setup uninstall` 在 Linux 上通过原生 Claude Code 与 Chromium 联调。
从仓库外调用安装入口，重新开 Bash 和 Zsh 核对 PATH，再从仓库外卸载。重复卸载跳过，
用户设置恢复，数据库和备份保留。后端帮助无安装子命令，Rust 格式与严格 Clippy、
Node 类型检查及 30 项 UI 测试通过。Windows .cmd 入口接入原生验收，尚未运行。

基于 main `620188115c89b20bc1411f5ec1e48b93f68548eb`，修复提交
`4e3d95fc3ea495e6beaf7138d4cec6c52a894dc6` 在 Windows Server 2025（10.0.26100）、
Node.js 24 和原生 Claude Code 2.1.330 上通过安装器验收。
缺少 `origence.exe` 时提示检查 `--origence`，未创建工作区数据。通过 `.cmd` 首次安装后，
Claude Code 连接同一工作区的 MCP，控制台登录和 Hook Run 回读成功。新进程加载了用户注册表中的
凭据和 PATH。重复安装复用服务及测试 Run，错误 Key 返回 401，强制重装保留原数据库备份。
从检出目录外卸载后，用户注册表的值与类型恢复，Claude Code 插件移除，数据库及备份保留，重复卸载跳过。
同一提交在 Linux 上通过原生 Claude Code 与 Chromium 验收、Rust 格式检查与严格 Clippy。
Windows 与 Linux 使用回环服务和合成数据，未调用真实模型。[Windows 验收](https://github.com/TheLudlows/Origence/actions/runs/45813998221)

## 2026-11-26 · Codex 命令与 Claude SDK 取消

在 main `b4e8879fa952b5afd729fd5b89a630c6d5705696` 上验证
`2396dfa3ffd303c0cbfbd63068930fb36926ab8b`。Linux x86_64、Rust 1.98.0、Node.js 24。
格式检查、严格 local-storage Clippy、236 项库测试、215 项本地集成测试、Node 类型检查和
30 项界面测试通过。12 项受管 Run 夹具通过，覆盖命令关联、缺字段、零值、逐字节重试、安全白名单、
取消回执与结果乱序、其他提示、旧回执、超时及取消与正常完成竞态。已安装锁定的 SDK 并验证 `query` 导出。

用临时 SQLite、实际 Origence HTTP、Node 转发与 Chromium 串联验证。合成 Codex 命令通知通过
命令入口上报并重放，SDK 夹具通过应用取消信号上报三阶段。浏览器核对退出码、耗时、未知值、取消回执和
确认中断分别显示。私有输入未进入 Run，业务状态保持未知。本轮使用合成协议事件，
尚未用原生客户端和真实模型执行受管任务。

## 2026-11-26 · #89 报销 Run 端到端追溯预检

基于 main `3984085ca5872dc68ea44b062e2d0791f92102a3`，Linux x86_64、Rust 1.98.0、
Codex 0.171.0 和 Chromium 156.0.8078.79。用临时 SQLite 和进程内 AnySeek，原生 Codex app-server
通过 HTTP MCP 创建 Run、准备制度 v2 并提交合成的完成上报（120 元）和模型使用缺口。
夹具按 v2 的 80 元上限生成失败转录，绑定前两条事件，验证相同请求重放和不同结论的 409。

构建版控制台经 Node 同源代理和真实账号会话读回同一 Run。Chromium 核对准备、客户端自报、
Owner 转录失败及模型使用未知分别可见。v3 发布后，Run 引用仍打开 v2；另一 Key 无权查看私有 Run。
撤回 v2 来源后，Run 和固定 v2 读取被拒，v3 仍可读。此为合成工程预检，模型未参与生成，
独立 DBA 或制度负责人未签认，正式 #91 仍为 `NOT_RUN`。[复跑方法](../evals/pilot/P6-EVIDENCE.md#端到端追溯预检)

同基线通过 214 项 Rust 本地集成测试、28 项 UI 测试、58 项试点工具测试和现有 Chromium 核验展示检查。
同步 main `39d8075e90914e0c51f2416e9309847b3679b419` 后，重新构建 Origence 与控制台，
通过端到端追溯预检、现有 Chromium 核验展示检查、215 项 Rust 本地集成测试、Node 类型检查、
29 项界面测试和 58 项试点工具测试。

## 2026-11-26 · 管理员 Agent 连接

在 main `3984085ca5872dc68ea44b062e2d0791f92102a3` 上验证
`fd7209dadcde3559e5271d4b8a1c269e202bf943`。Linux x86_64，Rust 1.98.0。
格式检查、`--no-default-features --features local-storage --all-targets` Clippy（警告视为错误）、
236 项库测试与 215 项本地集成测试通过。MCP 与管理接口回归覆盖凭据合并、空列表、管理员限制、
跨租户、移除工作区授权、凭据轮换和进程重建。单位测试核对并发请求数和空闲过期。

Node 类型检查和 29 项界面测试通过。Chromium 在 320、375、736、1024px 检查侧栏键盘导航。
另用实际 Origence HTTP 宿主、Node 转发和临时 SQLite 控制台账号做回环联调，
以合成 MCP 握手核对客户端分组、切换到只读工作区后隐藏入口及直接访问时拒绝展示。
本次运行使用合成握手与数据。

## 2026-11-26 · #76 整轮运行计量

在 main `c6e0b8437f2b4c983deb24e565b403deaccb271d` 上验证
`abff834cf610d2dcc5c453e34893f32b5c55e5cb`。Linux x86_64，Rust 1.98.0。
格式检查、`--no-default-features --features local-storage --all-targets` Clippy（警告视为错误）和
214 项 `--test local` 集成测试通过。真实 SQLite/回环 HTTP 和 Streamable HTTP MCP 覆盖了
P95 的最近秩、窗口边界、精确微单位汇总、零值和缺报、权限隔离、Key 轮换、重复上报及旧库拒绝。
人工核对应用 SQL：投影写入、分组与排名查询分别访问单表。

Node.js 类型检查及 28 项测试通过。Chromium 用回环合成数据验证总览显示、切换窗口、请求失败清理旧统计及重试。
整轮计量由执行方上报。本次验证使用测试计量数据，未使用真实模型或账单。

## 2026-11-26 · Windows 原生插件与试点准备

产品基线为 main `318e17178a8c4a24d3000bc3caa6d3250019eb10`，验收脚本提交
`7116d909df38d3248de9914fc47c3f713d63ba60`。GitHub 原生 Windows Server 2025 x64
（NT 10.0.26100.0）用 Rust 1.98.0 构建并运行 `tools/plugin_smoke.py`。Claude Code 2.1.330 和
Codex 0.171.0 均从本地 Marketplace 安装，在默认 8080 端口与非默认回环端口通过。
两端以同一 reader Key 分别检索默认和选定工作区，搜索命中 v2 时仍能精确读回历史 v1，且检索不需要
客户端 PATH 中的 Origence。writer Hook 只在选定工作区留下私有 Run。验证了 reader 不留 Run、卸载、
无效和缺失凭据诊断。CI 日志含三个原生二进制的 SHA-256。
[Windows 运行](https://github.com/TheLudlows/Origence/actions/runs/45778860377)

Linux 对同一夹具复跑，两种端口通过。客户端执行使用合成数据、隔离设置与回环脚本模型。
#89 的 HTTP 回归与 Chromium 检查通过，覆盖准备 v2、精确前缀、外部核验转录、撤回和越权。
#76 的 Chromium 触控模拟、键盘焦点、无障碍状态和 28 项 UI 测试通过。实际读屏与实体触屏仍是待验收项。
#91 完成 58 项 Python 试点测试和公开准备表复跑，正式冻结因材料、模型授权和独立角色缺失标记为
`BLOCKED`。正式双场景试点及独立签认为 `NOT_RUN`。 [冻结准备记录](../evals/pilot/FREEZE-READINESS.md)

## 2026-11-26 · 客户端插件切换到 HTTP MCP

基于 PR #139 的 `3d99e7e1c6220a2e7810e4b2921a707730cff6e4`。Linux x86_64，Rust 1.98.0。
全特性、SQLite 和云端构建通过全目标 Clippy，警告视为错误。默认 Rust 套件通过 469 项，
8 项既有真实 AnySeek 契约在默认套件中保持忽略。移除了模拟旧宿主忽略工作区选择的 stdio 启动测试。
实际 HTTP 测试继续覆盖默认工作区、显式范围、无权选择、撤销，以及插件省略工作区时发送的空请求头。

- `python3 tools/mcp_smoke.py --binary target/debug/origence --local` 验证协议协商、全部工具 schema、安全错误、
  私有归档、凭据撤销与宿主重启后的读取。
- `python3 tools/plugin_smoke.py --binary target/debug/origence` 用 Claude Code 2.1.330 与 Codex 0.171.0
  验证安装、无本机 Origence 的检索、指定版本读取及卸载。加入本机二进制后，用合成 writer Key 验证默认 Run Hook。
  以 `--bind 127.0.0.1:0` 复跑，验证 Claude Code 地址变量和 Codex 同名地址覆盖。客户端使用隔离设置目录与脚本化回环模型，
  未运行 Windows 客户端、外部 HTTPS 代理或真实模型。
- 本机旧版独立 AnySeek `6614bbf` 在资料发布阶段返回依赖不可用，未进入 MCP 测试。CI 固定的 `6a46fc7` 待在 GitHub 验证。

## 2026-11-26 · Streamable HTTP MCP

基于 main `85d6264ab720437d8620d3cdb5289ace85a5942c`，Linux x86_64，Rust 1.98.0。
格式检查通过。全特性与云端构建（`--no-default-features --features local-storage`）均通过了全目标 Clippy，警告视为错误。
`cargo test --locked --offline` 通过 470 项，8 项既有真实 AnySeek 契约保持忽略。
新增两项真 HTTP 回归覆盖协议协商、Host 和 Origin、请求大小限制、凭据撤销、多工作区隔离、reader
写入拒绝、私有归档与通过公开库重放 Run 准备回执。

- 原生 Claude Code 2.1.330 和 Codex CLI 0.171.0 使用[直连命令](CLIENTS.md#直连-http-mcp)。两端用临时设置目录、非默认端口以及仅通过 `OC_API_KEY` 传递的合成 reader Key，客户端 `PATH` 无 `origence`。两端均实际调用 `context_session`、`context_search` 和 `context_get`，返回正确工作区与命中的指定发布版本。Claude Code 使用回环的脚本化模型响应，Codex 通过 app-server 直接发起工具调用。
- 本轮未在 Windows、外部 HTTPS 代理或真实模型上验收，未重跑插件 Hook。HTTPS origin 与非默认端口匹配由本地 HTTP 协议测试覆盖。

PR #139 首次 `fast-check` 与主干 `85d6264` 均在仅启用 `sqlite` 的 Clippy 步骤报 `Administrator` 分支未使用。
修复使管理员工作区路径及其专用查询与入口一起由 `local-storage` 编译特性控制。Linux 上仅启用 `sqlite` 时，
全目标 Clippy 以警告为错误通过，测试通过 245 项，另有 5 项既有测试保持忽略。
[PR 首次失败日志](https://github.com/TheLudlows/Origence/actions/runs/45771086287/job/139743624086) · [主干失败日志](https://github.com/TheLudlows/Origence/actions/runs/45642868907/job/139305927994)

## 2026-11-25 · 工作区管理员查看 Run 状态与统计

基于 `607bcdb7b03b9299a9741b4b24014ae9e5b43245` 和同工作区中的子工作区权限改动。Windows 原生使用 Rust 1.98.0 和 Node.js 24.15.0。

- `cargo fmt --all --check`、`cargo clippy --locked --offline --no-default-features --features local-storage --all-targets -- -D warnings` 和 `git diff --check` 通过。
- `cargo test --locked --offline --target-dir target/run-admin-check --test local --quiet` 通过 212 项测试。公开 Rust 库和真实 HTTP/SQLite 覆盖管理员 UUID 分页、其他所有者最新上报状态、摘要隐藏、详情 404、非管理员范围、工作区及租户隔离，以及 24 小时和 7 天窗口。手工核对了新增 SQL，每条只访问一个关系，列表、状态与趋势在各自的授权读事务中处理。数据库结构未变。
- `npm.cmd run check` 与 `npm.cmd test` 通过，后者通过 28 项测试。DOM 测试验证管理员可见他人的上报状态及所属 Key，且该行没有详情入口。
- 本地开发 API 以同一数据目录优雅重启。真实 Node 控制台 `admin` 登录后返回工作区列表范围，直接 API 验证 `writer` 返回个人范围。两个服务均就绪。本次未运行 Linux 或 Chromium 验收。

## 2026-11-25 · 根工作区管理员创建子工作区

基于 `607bcdb7b03b9299a9741b4b24014ae9e5b43245`。Windows 原生环境使用 Rust 1.98.0 和 Node.js 24.15.0。

- `cargo fmt --all --check` 与 `cargo clippy --locked --offline --no-default-features --features local-storage --all-targets -- -D warnings` 通过。
- `cargo test --locked --offline --no-default-features --features local-storage --test local --quiet` 通过 212 项测试。真实 SQLite 和 HTTP 覆盖普通及显式授权的根管理员创建、同 UUID 重试、子工作区 writer 授权、已有子工作区隔离，以及 writer 和子工作区管理员创建被拒绝。公开库的所属工作区回归继续覆盖显式能力。
- `npm.cmd run check` 与 `npm.cmd test` 通过，后者通过 28 项测试。控制台代理用 HTTP 夹具核验根管理员创建、子工作区角色和错误作用域拒绝。
- 手工核对变更的 SQLite 执行语句，每条只访问一个关系，列表和创建都使用原事务。未运行本次 Chromium 验收。WSL 仅安装 Docker Desktop 的内部发行版，Linux 容器引擎不可用，本次未运行 Linux 回归。

## 2026-11-25 · 控制台 API Key 管理

基于 main `b8dc33b77f474f5fc453061c755b9c710c0576ea`。Linux 下，Rust 1.98.0 格式检查、
全目标全特性 Clippy（`-D warnings`）、212 项本地测试、Node 类型检查和 28 项 UI 测试通过。
公开库与 HTTP 回归覆盖分页、管理员权限、工作区及租户隔离、轮换与已撤销授权状态。

Chromium 156 通过 `node ui/scripts/check-key-management-browser.cjs <ORIGENCE_BINARY>` 连接真实 Node
控制台和临时 Origence `serve --local`。验证登录后创建、复制、调整权限、恢复本区授权、轮换、撤销、
跨工作区授权及移除、reader 拒绝和明文清除。旧 token 的失效由上游实测，浏览器存储及宿主日志
未含夹具 token。账号切换、导航焦点和窄屏脚本通过。均使用合成数据，Windows 原生未运行。

## 2026-11-25 · 插件默认安装 Run Hook

基于 main `b7ce2679ddadda045f35fb108b63cc822a68029c`，Linux 与 Rust 1.98.0。
`cargo fmt --all -- --check`、全目标全特性 Clippy（`-D warnings`）和 211 项本地测试通过，
其中包含六项 Hook 回归。
CLI 夹具覆盖显式和默认工作区、拒绝不匹配的工作区、reader、关闭开关、回执丢失后重试原始事件，
以及过滤原始提示文本。

从本地 Marketplace 在新项目安装真实 Claude Code 2.1.330 和 Codex 0.171.0。执行
`python3 tools/plugin_smoke.py --binary target/debug/origence --claude <CLI> --codex <CLI>`，
两个客户端均通过 reader 检索已发布版本、writer 上报 prompt 与 Stop 元数据、项目无手写配置、
卸载和启动诊断。Claude Code 另捕获插件自身的搜索和读取事件。Codex 先验证四个默认开启的 Hook
处于待信任状态，再仅为隔离夹具轮次允许执行。模型响应来自本地合成端点，未使用真实模型或生产数据。
Windows 原生安装、远端 Marketplace 和完整生命周期覆盖待验收。

## 2026-11-25 · 登录后直接显示工作区

基于 main `cadce521a09a65e9c59f8feb50c192f5b7649c41`。Linux、Node 24.22.1 下
`npm run check`、27 项 UI 测试和差异检查通过。Chromium 156 用合成账号验证登录后直接显示
全部授权项，包括已有子工作区，另一个账号只看到自己的单个工作区。键盘切换、移动端触控模拟、
子工作区创建重试、刷新后保留当前项和退出通过。导航焦点及窄屏脚本通过。

## 2026-11-25 · 控制台默认账号登录

基于 main `c3a28a851b06e4831eae16ff1cff630316f3d3bc`。Linux、Node 24.22.1 下
`npm run check`、27 项 UI 测试和差异检查通过。测试覆盖未指定账号库时的首次启动状态、
拒绝 API key 登录、默认数据库创建及账号验证。另用临时安装和合成 HTTP 上游启动实际
Node 服务。Chromium 156 下验证无账号配置时的首次启动提示、直接用脚本创建首账号并授权、
重启后登录、刷新和退出。另复跑账号工作区、资产页签、知识来源、知识任务、窄屏、
导航焦点和 Run 采集声明七个 Chromium 脚本。未使用生产账号或数据。

## 2026-11-24 · #132 同步主干与修复 CI

同步 main `9924ec3f31eccacc2c164129be01640923f61547`。原分支的 SQLite-only 全目标
Clippy 可复现两个宿主专用方法触发的 `dead_code`。为方法加上 `local-storage` 条件后，
`cargo clippy --locked --no-default-features --features sqlite --all-targets -- -D warnings`
通过，SQLite-only 套件 245 项通过，5 项外部 AnySeek 测试按原配置跳过。
完整宿主的 `cargo test --locked --no-default-features --features local-storage --test local`
通过 210 项，严格 Clippy 和格式检查均通过。
合并后的 HTTP 回归验证同一子工作区可用受信根凭据派生 writer，也可给普通 key 显式授予
reader。未获授权的普通 key 和跨租户根凭据均被拒绝。
Node 类型检查、26 项 UI 测试以及 Chromium 156 下的创建、重试、切换、刷新和退出通过。

## 2026-11-24 · 多 workspace API 授权

基于 main `8226b4c1492c2a8f480977f10fbddc7379aaca18`。Linux、Rust 1.98.0，临时新库。
`cargo test --locked --offline --no-default-features --features local-storage --lib --test local`
通过 235 项库测试和 209 项集成测试。新增回归用真实 SQLite、Origence HTTP、stdio MCP
进程及 AnySeek 协议夹具。验证同一 key 切换查询范围、同关键词只命中当前工作区、不同角色、
跨租户拒绝、会话隔离、撤销不回退、轮换保留授权及会话。默认特性构建后另用内嵌 AnySeek
和停用模型的临时库实测 CLI 同租户创建工作区，及两条 stdio 连接的会话、检索和指定版本读取。格式、严格 Clippy
（`local-storage` 全目标）及 SQLite-only 库检查通过。原生 Claude Code/Codex
会话内切换和 Windows 双客户端安装不在这一轮的实测范围内。

检视 #134 时，用回环夹具模拟忽略 `X-Origence-Workspace` 的旧宿主。原提交中 MCP
成功启动后读取了默认工作区。修复后，实际 CLI 会在公开 stdio 工具前拒绝该响应，
回归还核对了错误输出未包含测试凭据。

## 2026-11-23 · 控制台新建子工作区

基线 `8226b4c1492c2a8f480977f10fbddc7379aaca18`。Linux、Rust 1.98.0 下通过格式检查、`local-storage` 全目标严格 Clippy 和 `cargo test --locked --no-default-features --features local-storage --test local`（208 项）。真实 SQLite 与 HTTP 测试覆盖管理员能力、受限分页、同 UUID 重试、跨租户拒绝、子工作区角色、私有 Run 隔离和凭据撤销。新增 SQL 仅查询按租户及父工作区限定的 `oc_workspaces`，创建复用现有事务和审计。

Node 24.22.1 下通过类型检查和 26 项 UI 测试。Chromium 156 模拟回执丢失后以同一 UUID 重试，验证创建、自动切换、刷新和未授权工作区隐藏入口。另用临时 SQLite 控制台账号和真实 Origence HTTP 复核未授权创建拒绝、重试和子工作区目录读取。联测停用模型。

## 2026-11-23 · 控制台账号 SQLite 配置表

基线账号提交 `6a47e21edb2965418e9dbcd65089c3fb8aea145b`。Linux、Node 24.22.1 下通过 `npm run check`、`npm test`（26 项）和 `git diff --check`。SQLite 测试覆盖重开后读取、改密保留授权、撤销、账号删除、重复凭据和错误工作区绑定。Chromium 156 通过登录、切换、刷新及退出。通过实际 CLI 初始化临时配置库，再以真实 Origence HTTP、两个临时工作区和停用模型的配置验证登录及分别读取两个授权工作区的 `whoami`。

## 2026-11-23 · 控制台本地账号与工作区切换

基线 `b182b84ca4d1e73b32b931713280671f13cac974`。Linux、Node 24.22.1 下通过 `npm run check`、`npm test`（25 项）和 `git diff --check`。Chromium 156 通过 7 组检查，覆盖账号登录、手机宽度切换、刷新保留工作区、退出、导航、来源、知识入库和 Run 读取。HTTP 夹具验证未授权工作区、撤销凭据、旧标签页会话以及不同账号的 key 隔离。

用本地真实 Origence HTTP、Node 控制台和两个临时工作区验证账号文件登录、两个授权工作区的 `whoami`、会话恢复和退出。未使用模型。完整 `tools/ui_smoke.py` 在读取发布任务时遇到 502，相同后端和本地 AnySeek `6614bbf` 下，主分支 UI 在同一步失败。Rust 1.98.0 的格式检查与 `local-storage` 严格 Clippy 通过。

将账号改动接到改名提交 `dfb2b2dbb59164cbe0f0cbc23bd515188e9ca329` 后，重新构建并复跑类型检查和 25 项测试。Chromium 验证账号登录及切换工作区后刷新均显示「已发布知识」。检查了控制台源码与分发目录中的可见文案。

## 2026-11-23 · 记忆、知识和技能的名称

基线 `b182b84ca4d1e73b32b931713280671f13cac974`。Linux、Node 24.22.1 下通过 `npm run check` 和 `npm test`（22 项）。Chromium 156 通过知识入库失败与重试、键盘导航与焦点、窄屏触控模拟三组回归。目录、任务回执和固定版本详情使用合成 HTTP 响应验证。

Rust 1.98.0 下通过 `cargo fmt --all -- --check`、`cargo clippy --locked --no-default-features --features local-storage --all-targets -- -D warnings` 和 `cargo test --locked --no-default-features --features local-storage --test local mcp`（3 项），包括 MCP `context_get` 以 `asset_id` 读回记忆。核对了中英文 Run 契约链接和现有 HTTP 路径示例。

## 2026-11-23 · 本地与云上 AnySeek 构建

Linux / Rust 1.98.0。默认构建通过 459 项 Rust 测试和嵌入式 CLI 发布、Run 回放及重启验证。云上构建使用 `--no-default-features --features local-storage`。Cargo 依赖树中未链接 AnySeek SDK，6 项常规 AnySeek 测试通过，包含缺少远端配置时拒绝启动和拒绝 `--local`。8 项独立 AnySeek 合同测试通过，真实服务的 HTTP 与 MCP 联验覆盖发布、固定版本读回和重启。

检查了 Dockerfile 的构建配置与 Compose 的默认入口。当前环境无 Docker 引擎，验证使用与 Dockerfile 相同构建特性的宿主二进制。

## 2026-11-23 · AnySeek Rust SDK 嵌入式存储

Linux / Rust 1.98.0，AnySeek SDK 固定为 `5626dad`。Origence 默认套件 459 项通过，16 项 Python 工具回归通过，其中 5 项使用 PowerShell 7.4.13。独立 HTTP 模式通过 8 项真实 AnySeek 合同测试，以及 HTTP/stdio MCP、固定版本检索与重启验证。SDK 的公开 Rust 用例覆盖独占打开、租户隔离、原子替换幂等、关闭和重开。[AnySeek SDK PR](https://github.com/TheLudlows/anyseek/pull/218)

嵌入式模式以空 `PATH` 启动真实 Origence。验证了发布与更新、关键词检索、Run 诊断无 HTTP 状态、精确回放、退出重开后保留当前和历史正文，以及持久绑定的 Catalog 丢失时拒绝重建。补充 Rust 用例覆盖同一条记录的向量召回、图一跳、正文读取与删除。AnySeek 的五项快照与恢复专项通过，覆盖跨帧快照、原始字段顺序、写入回执以及向量与深层 JSON 数据重开。真实 Windows Terminal 退出操作未在本地测试。

## 2026-11-23 · Origence 管理本地 AnySeek

基线 `a01fc9c`。Linux 本地 Rust 1.98.0 格式检查和 `git diff --check` 通过。PowerShell 7.4.13 下 16 项 Python 工具回归通过，其中 5 项覆盖 Windows 开发脚本参数转发、空格路径、UI 就绪顺序和失败处理。

`3a9e58d` 的 Linux CI 严格 Clippy、默认 Rust 测试与真实 AnySeek `6a46fc7` 联调通过。`serve --local` 通过首次初始化、端口冲突、全文写入与更新、SIGTERM 退出、同目录重启后的当前与历史正文及检索、已绑定 Catalog 缺失时拒绝重建。原独立 AnySeek 的 HTTP、MCP 和 UI 烟测也通过。[CI #482](https://github.com/TheLudlows/Origence/actions/runs/45109060442)

Windows CI 的原生构建、Clippy 和本地生命周期测试通过。Windows 前台 Ctrl+C 和真实 AnySeek 子进程重开尚未在 Windows 终端实测。

## 2026-11-21 · #91 冻结题与 P6 回执离线关联

基线 `1f25c9912bdc7341892aca77b906f66a23b9c14b`（#121）。纯合成用例验证：由独立提供的冻结摘要追到题集原始字节、留出观察行、实际交付记录和精确 Run 前缀；再核对保存的签认原件及 owner 回执。详见 [P6 证据说明](../evals/pilot/P6-EVIDENCE.md)。
Linux Python 3.12.14：54 项试点离线测试通过（新增 18 项），42 项评估适配测试通过；工具套件 11 项通过、7 项跳过。公开索引 CLI 和 `git diff --check` 通过。
结构匹配不是签名验证、线上撤回核对或业务通过；未跑真实客户端、模型、正式试点或独立签认。

## 2026-11-21 · #91 离线评分与 P6 索引预检

基线 `ddf7fc99ed3c64011592d14406dc6dcdd889865b`。旧评分器可将 `reviewer: true`、
`evidence: [null]` 的合成填表行计作成功。修复后拒绝不合规的评审人和证据引用，保留预登记分母，
并将组指标标记为 `OBSERVATION_SHEET_ONLY`。P6 检查器核对 Run 前缀字段与索引、文件原始字节，
见 [P6 证据说明](../evals/pilot/P6-EVIDENCE.md)。公开样例仍为 `NOT_RUN`。

Linux Python 3.12.14：试点 36 项、评估适配 42 项通过；工具套件 11 项通过、7 项跳过。
公开样例 CLI 与 `git diff --check` 通过。未执行真实客户端、模型、正式试点或独立签认。
索引预检不核验冻结题、证据真实性、签认原件或 owner 回执。

## 2026-11-19 · #92 与主干 #108 整合

整合主干 `2094f81c990aaf7d69d4ff09295c1a2a837c4ba1`。24 项离线试点测试与公开合成评分 CLI 冒烟通过。重复评分结果逐字节一致，评分拒绝同 split 错批、准备批、空冻结模板和公开演练记录。两种评分模式均为四组，每组 8 个任务、32 个核验项。

#108 的四项 CI 在 `96fb05052ae70eca63ae5b8ad1fba72abef84b7f` 通过。整合后的 #92 以其自身提交的 CI 为准。真实客户端、模型、正式试点及独立签认仍待验证。[#108 CI](https://github.com/TheLudlows/Origence/actions/runs/44439456768)

## 2026-11-19 · #92 与主干 #106 整合

整合主干 `533658b4f378228f888c1c9b27b5d9b119e19c6b`。24 项离线试点测试与公开合成 CLI smoke 通过。
复跑核对独立冻结摘要、相同输入的逐字节一致输出、错批和公开演练记录拒绝，以及原分母。
#106 的 Hook 夹具证据、#87 的 Windows 接入证据和 #91 的公开演练各自保留原覆盖范围。
本轮未启动产品客户端或模型，真实 Hook 采集、正式试点和独立签认仍待验证。

## 2026-11-18 · #105 Codex 与 Claude Code Hook 离线验证

Linux x86_64（6.18.57），Rust 1.98.0，主干基线 `e024b78eb2ecbf1aa1851783c89be8238ca819a1`。
`cargo fmt --all -- --check`、`cargo clippy --offline --locked --all-targets -j 2 -- -D warnings` 和
`cargo test --offline --locked -j 2` 通过。Rust 共 455 项通过、8 项需要真实 AnySeek 的现有用例忽略。
MCP schema 的 3 项 Python 回归通过，三份接入示例和两份脱敏夹具通过 JSON 解析检查。

- 五项 Hook 夹具覆盖默认关闭时零队列、零 HTTP，项目和客户端边界，身份缺失、乱序、去重、
  队列并发与容量、连接拒绝后的持久恢复、回执缺失时逐字节重放以及配置与凭据变化时的出队隔离。
- Codex 夹具核对停止检查、主线程中断、MCP 工具结构化错误和 Bash 的未知状态。
  Claude Code 夹具核对同提示 ID 的开始与停止、工具成功和失败、可选耗时、工具 abort、API 错误和明确关联的子代理。
  两端都检查敏感占位内容不会进入队列和 HTTP 负载。
- 合成 stdio MCP 客户端通过真实本地 Origence HTTP 和 SQLite 验证两端显式复用，覆盖 MCP 先建与 Hook 先建、
  其他 key 读取拒绝、reader 写入拒绝、轮换撤销后旧记录滞留和新事件仍使用原逻辑 key 的 Run。
  现有 MCP、Run、PDF 来源定位和回归用例一并通过。

草稿 PR #106 的首轮 CI 在 Windows Clippy 上因 `unused_mut` 失败。创建队列目录的可变
构建器只在 Unix 的权限分支中使用。修复后 Unix 显式创建 `0700` 目录，Windows 使用
继承私有父目录 ACL 的常规目录创建调用。Linux 重新运行格式、全目标 Clippy、五项 Hook、
两项 MCP/Run 定向测试及上述聚合回归，结果均通过。
[首轮 Windows CI 日志](https://github.com/TheLudlows/Origence/actions/runs/44326867155/job/134880390115)

2026-11-19，基于主干 `e663c3a723262450b639680752a1e10ed69a43f8`，修正并发夹具对队列锁的断言。
#92 的 Windows CI 中，八个线程同时提交同一事件，四个线程在 75 毫秒的等待预算内未拿到锁，
触发 `hook queue busy`。夹具现在要求恰好一条入队，锁忙的提交在竞争结束后必须去重，
且主动持锁时另一条事件不会修改队列。原有发送器锁隔离与队列容量断言继续执行。
Linux Rust 1.98.0 的格式检查、全目标 Clippy、5 项 Hook 和 2 项 MCP/Run 定向回归通过。
`cargo test --offline --locked -j 2` 共 455 项通过，8 项需要真实 AnySeek 的既有用例忽略。
[原 Windows CI 日志](https://github.com/TheLudlows/Origence/actions/runs/44436948640/job/135268079885)

当前证据来自本地夹具。真实 Codex 和 Claude Code 的 Hook 加载、实际事件及标识覆盖、Windows 文件行为、
真实模型和正式试点仍待验收。Claude Code 缺少可靠的整轮用户中断信号，无关联 ID 的事件会跳过。
显式 MCP 关联需要调用方已持有准确标识，自动会话正文归档留在后续规划。
[客户端接入与覆盖说明](CLIENTS.md#按项目启用私有-run-hook)

## 2026-11-18 · #91 离线题集与评分表

Windows，基于 #92 的 `2f29c8c`。用两组公开种子复验跨集排重、整表错配、逐行混入及题目文件被替换。试点测试 22 项通过；原评估测试发现 42 项，40 项通过、2 项跳过。Rust 1.98.0 的 `cargo fmt --all -- --check` 和 `cargo clippy --offline --locked --all-targets -j 2 -- -D warnings` 通过。[复跑步骤](../evals/pilot/RUNBOOK.md#题集与评分表)

## 2026-11-18 · #91 公开双场景跨客户端复做

Windows 公开演练完成数据库排障与报销复核的双向交接。[逐次结果、失败尝试和权限检查](../evals/pilot/VALIDATION.md#公开双场景跨客户端复做2026-11-18)

## 2026-11-18 · #91 双客户端加载同一版 Skill

两端原生加载成功。来源撤回后新导出返回资源不存在，已有本地文件仍匹配发布摘要。[逐端证据与限制](../evals/pilot/VALIDATION.md#双客户端原生-skill-加载2026-11-18)

## 2026-11-18 · #87 双客户端归档互读与独立 Run

Windows，main [`4160fd5`](https://github.com/TheLudlows/Origence/commit/4160fd5a7cbd7e21af54903a9471fcda15f5f08c)，AnySeek `6a46fc7`。新建 workspace，仅向两端提供同一个临时 writer key。Claude Code 2.1.327 报告模型 `glm-5.3`，Codex CLI 0.170.0 指定 `gpt-6.2-sol`，其事件未报告精确模型修订。整轮耗时 62.26 秒。

- Claude Code 显式归档含随机答案的问答，并创建和准备第一个 Run。Codex 凭 turn ID 读回答案，反向归档另一份问答，创建和准备第二个 Run。全新 Claude Code 会话按第二个 turn ID 读回。两个读取提示均未提供目标答案，两端最终输出都包含对方的随机答案；服务端按 ID 核对了问答正文和两份准备回执。
- 用相同凭据通过 HTTP 重放准备请求，回执和事件列表保持一致。重用事件 ID 改变查询返回 409。缺少 embedding 的 vector 准备返回 503，Run 新增一条服务端观察到的准备失败事件。
- 同 workspace 的另一管理员读取归档和 Run 均返回 404。轮换后旧凭据返回 401，新凭据保留原会话、归档和准备回执。撤销后，读取及重放均返回 401。

本轮覆盖 [#87](https://github.com/TheLudlows/Origence/issues/87) 的接入验收。业务答案、原生 Skill 加载和独立业务核验属于 [#91](https://github.com/TheLudlows/Origence/issues/91) 的双场景试点。

仓库内的[复跑脚本](../tools/live_archive_smoke.py)在 Windows 上使用上述主干构建和 AnySeek 完成同一组检查，耗时 67.68 秒。两次跨客户端读取均返回正确的随机答案，准备回执、冲突、失败事件与凭据隔离检查全部通过。整理脚本时，一次旧二进制在启动客户端前因缺少会话接口返回 404，另一次未能从 Codex 的最终答复核对对端答案。最终复跑显式读取 Codex 的最终消息文件。此脚本的 Linux 实机运行待验证。

Rust 1.98.0 的 `cargo fmt --all -- --check`、`cargo clippy --offline --locked --all-targets -j 2 -- -D warnings` 通过。Python 脚本编译检查通过，`test_mcp_schema.py` 的 3 项测试通过。运行方式见[双客户端归档验收](CLIENTS.md#复跑双客户端归档验收)。

## 2026-11-18 · Codex 非交互检索与版本读取

在 Windows 上用 main [`4160fd5`](https://github.com/TheLudlows/Origence/commit/4160fd5a7cbd7e21af54903a9471fcda15f5f08c)、
本地 AnySeek 和 Codex CLI 0.170.0 运行合成报销题。两轮都指定 `gpt-6.2-sol`，
使用相同任务提示、只读沙箱和 `approval_policy = "never"`。每轮使用新 workspace、
独立 reader key 和相同的 v1、v2 规则。各轮的直接 MCP 对照均能读取 v2。

- 第一轮耗时 31.09 秒。Codex 发现了两个工具，两次调用 `context_search` 均因客户端审批失败，Origence 未收到工具调用。
- 第二轮耗时 34.62 秒。为 `context_search` 和 `context_get` 分别配置 `approval_mode = "approve"` 后，
  搜索返回 v2，随后按命中的资产 ID 和版本读到 v2 正文。客户端返回的资产 ID、版本和金额 100 TEST 单位均与预期相符。

该结果覆盖一题合成预检。P0 真实任务与独立签认仍待执行。配置方法见[客户端接入](CLIENTS.md#用-codex-非交互验证只读检索)。

## 2026-11-17：#88 独立 Skill 候选入口（本地切片）

基于 `293e2bf6af3b180d43c8050731047b552ac07519` 的独立 CLI、选定依据绑定修订、
合成权限/撤回回归与未验收边界见 [#88 验证记录](https://github.com/TheLudlows/Origence/blob/a56246406a0688f646a45a85cc2954fb14a8d28a/docs/validation/issue-88-skill.md)。
未发布，不改变下方历史证据，也不代表五路 P0 联合验收。

## 2026-11-17：#90 控制台事实与知识治理（本地）

基线 main `293e2bf6af3b180d43c8050731047b552ac07519`，独立分支
`feat/console-governance-p0`。选取旧本地 `be3474b` 的目录过滤和 `e9dc434` 的任务/
409 反馈，重新适配当前 SQLite/AnySeek 正文存储，不搬旧 schema、STATUS 或其它功能。
不改 Run UI、来源核验接口、共享导航/DTO、CI、存储格式或权限。

记忆目录通过 `memory_filter` 与 `Service::list_memories` 精确匹配持久身份：主体、
属性和完整条件集合；未知身份不推断。每次按 scope 主键 seek 最多 100 个候选，另取
1 个 lookahead；在同一读事务筛选、复核正常资产来源/语义可见性，再返回最多 limit 条。
候选游标允许空页续翻，不返回总数，不无限扫描。目录无正文，身份定义及写入不变。
人工审查新增 SQL：单表 `oc_assets`，绑定 tenant/workspace/after；无 JOIN、子查询、
新表/索引、迁移、事务内原生 IO 或中间提交。EXPLAIN 回归确认 SEARCH/INDEX，无 SCAN
或 TEMP B-TREE。此证据不等于生产规模性能验收。

知识编辑的 409 显式保留草稿及原 expected_version，用户可重读当前版本比较；失败、
取消或 superseded 的已知资产任务可重新读取当前已发布元数据，不把任务失败等同资产丢失。
重试/取消仍调用原接口与权限，完成或撤回状态不能由 UI 绕过。

### 自动化结果

Linux，Node 24.22.1 与 Rust 1.98.0：

- `npm --prefix ui run check`、`npm --prefix ui test`：构建、19 项通过。
  复用同一 pages fixture，保留 Run/PDF/关联等既有断言；新增筛选续翻与任务/409 子用例。
- `cargo test --locked --test local catalog::`：5 项通过，包含目录 HTTP/Service、
  精确过滤、生产/staging、未知身份、撤回、轮换、跨 workspace、limit 1 翻页、
  101 个未发布候选的空页续翻、非法过滤/上限及既有精确 Run 反查。
- `cargo test --locked --lib memory_identity::` 与加 `--no-default-features`：各 9 项通过。
- `cargo test --locked --test local racing_expected_versions_supersede_the_loser`：1 项通过。
- `cargo test --locked --no-default-features --features sqlite --test local catalog::`：
  3 项 semantic_catalog 通过；HTTP/原生目录测试由 local-storage cfg 排除，不能算复跑。
- `cargo build --locked`、`cargo fmt --all -- --check`、`git diff --check` 通过。
  default / `--no-default-features` / `--no-default-features --features sqlite` 三组
  `cargo clippy --locked --all-targets -- -D warnings` 通过。

### 本地真实浏览器范围

使用当前 main 钉住的 AnySeek `6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a`
（Rust 1.99.1 重建），本分支 Origence/Node UI，Chromium 156.0.8078.79 headless。
当前 `tools/anyseek_smoke.py --anyseek-binary <pin binary> --run python3 <fixture>`
包裹三组复用的 Playwright 脚本；各自 fresh SQLite v2/AnySeek 目录、一次性测试 key、
合成文档，无 API 拦截，无付费模型/生产数据。原脚本因记忆正文标签、响应等待条件以及不适用的普通 chunk 高亮假设失败；
修正选择器/精确请求等待，并改用真实 source_span 语义事实后重跑。属性由后台 API
预置（UI 代理不开放管理属性路径），不修改代理白名单，不将普通 chunk 偏移冒充
来源区间；以上失败不作为产品通过证据。

记忆流程通过：reader 目录以真实过滤请求得到 production 25+1 条，已撤回条目不返回；
主体/属性/完整条件、staging、未知身份、空条件与筛选重置均核验；撤回 staging 后重筛为空。
浏览器编辑 production 时身份字段锁定，提交 v2 后同主体 staging 仍为原正文/v1。
另用后台登记属性与真实语义写入产生带非零 source_span 的中文、emoji、组合字符引用：
浏览器点击核验后的 mark 等于权威来源 UTF-8 字节切片，reader 直接读原始来源为 403。
正常显式事实不因本次验证获得额外高亮能力；PDF 页内文本仍独立未完成。

知识流程通过：真实损坏 PDF 更新/重试均失败，v1 仍可读与关键词检索；浏览器旧表单
遭遇真实 expected_version 409，保留草稿并重读 v2；reader 无更新按钮且写入/任务访问拒绝，
writer 不能撤回来源，已完成任务 retry/cancel 为 409，撤回失败来源后不能重试。
Run 只复验不改动：320px 旧 Run 引用在当前 v2 时仍打开固定 v1；撤回清正文、旧引用
再点击/固定 URL 刷新/重开 Run 拒绝旧正文；另一 key 被拒绝及真实事件来源标签，共 7 项通过。

未推送、无新 CI；真实 Windows、实体设备/辅助技术、全部语义状态、PDF 页内高亮、
完整 #76 与外部双客户端/企业任务均未在本路完成。截图、临时数据和凭据不提交。

## 2026-11-17：#82 同步 #85 后解决文档冲突（当前）

从 PR #82 HEAD `74de4655d5c251970be716ad873f8cfdb1ee0a3a` 普通 merge main
`92258fc578bbdb1c21ca949ddbbcfb1729a5813a`（已合入 #85）。冲突只有 STATUS 与本文；
合并保留窄屏/PDF 验证、#85 workspace 自动路由和各批次历史证据。相对该 main，
Rust、API、SQL、Cargo/Node 依赖与 CI 无改动；UI 改动范围仍是 CSS、来源提示和 DOM 回归。

本次 Linux / Node 24.19.0、Rust 1.98.0：

- `npm --prefix ui run check`、`npm --prefix ui test` 通过，**17 项**；使用与锁文件一致的既有依赖。
- `cargo fmt --all -- --check`、默认特性 `cargo clippy --locked --all-targets -- -D warnings`
  与 `git diff --check` 通过。没有重跑完整 Rust 测试集；main 的 435 项结果按其原提交保留。
- 真实 localhost Node UI → Origence → AnySeek **通过**：身份、上传/发布、目录、历史、
  检索、上下文、私有 Run 隔离和来源撤回。后端使用与 main 相同 Rust 源码的生产二进制、
  固定 AnySeek `6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a`、独立 fresh 数据目录、
  自动 workspace collection 和一次性服务凭据，不调用真实模型、不拦截或模拟 API。
- Chromium **154.0.8037.57** headless：五页 × 1440/1024/736/375/320 × 浅/深色，
  **50 个布局组合**无整页横向溢出且退出可见；另 **10 个 Run 详情布局**通过。
  320px 触屏模拟中主题切换、调用链路导航、可见按钮高度 ≥44px 和退出后回到登录通过。
- 375px 页面调用真实 PDF source 的来源预览：页码 2 提示、不可核验页内文本说明、
  不生成高亮与授权下载通过；下载 SHA-256 与上传的两页 PDF 原字节一致。
  本轮没有增加真正的 PDF 页内文本展示或高亮，也没有重复历史的全部键盘/撤回复验。

浏览器脚本与一次性数据仅留在临时目录，不提交 token/截图或测试产物。真实 Windows、
实体触屏与屏幕阅读器未执行；本次不宣称 #76 完整验收。远端 CI 以此合并提交为准。

## 2026-11-17：#82 同步最新 main 后的限定复验

原 PR HEAD `6978745ff33fb16dce472f403818ca1db3fa29d3`，普通 merge main
`739be8cc8cf62ba80d8ea598504327e1fd63e24e`。解决 STATUS、本文和 pages fixture
冲突：保留主干 SQLite、固定版本关联 Run、Windows 启动器与 AnySeek 正文存储；
合并 PDF 来源与资产关联两个 fixture 分支及断言。相对 main 无 Rust/API/SQL/CI 改动。
下方历史证据中的缺口分类只适用于各节基线，关联 Run 已由 #83 补齐。

- Node 24.22.1：`npm --prefix ui run check`、`npm --prefix ui test` 通过，17 项。
  npm 首次安装因默认 home cache 不可写失败，改用临时 cache 后 `npm ci` 成功。
- Rust 1.98.0：`cargo build --locked`、`cargo fmt --all -- --check`、default /
  `--no-default-features` / `--no-default-features --features sqlite` 三组
  `cargo clippy --locked --all-targets -- -D warnings` 通过；`git diff --check` 通过。
- `cargo test --locked --test local catalog::` 5 项通过（包含 semantic_catalog），
  `cargo test --locked --test local content_storage::` 4 项通过；覆盖精确版本关联、
  key 隔离/撤回、重开、正文损坏及读取期间权限变化。没有重跑完整 Rust suite。
- 使用合并后重建的 Origence/Node UI、从精确 pin
  `d813b915b7f12e7139ca316adc15699688493196` 重建的真实 AnySeek，独立 fresh
  SQLite v2 目录/collection、合成数据和一次性 key，未调用外部模型。
  复用原 Playwright 脚本，使用当前 `tools/anyseek_smoke.py --anyseek-binary … --run
  python3 …` 分别执行布局、撤回、PDF 三组；无 API 拦截或响应模拟。
- Chromium 156.0.8078.79 headless：五页 × 1440/1024/736/375/320 × 浅/深色，
  50 个布局组合无整页横向溢出、退出可见；小屏触屏模拟按钮 ≥44px，导航 tap 通过。
  桌面键盘导航及 10 个 Run 失败事件键盘选择/焦点组合通过。
- 320px 固定 v1（当前已 v2）、来源撤回、旧 Run 再点击、固定 URL 刷新登录、
  重开 Run 拒绝旧正文、另一 key 拒绝和事件来源标签共 7 项通过。
  375px 真实两页 PDF：第二页定位、不可核验页内文本提示、无假高亮、授权下载
  SHA-256 与原始字节一致，全部通过。

脚本/截图/临时 key 留在本地且不提交；未运行真实 Windows、实体触屏或屏幕阅读器。
本节不宣称 #76 完整验收。远端 CI 以此次 merge 提交的实际 run 为准，不能沿用旧 HEAD 结果。

## 2026-11-17：#85 同步 main 与冲突整合（当前）

将 main `739be8c`（含 #84 Windows 联启与 #86 AnySeek 正文存储）合入 #85。保留
`origence-content-sha256-v1` payload schema、不可变历史内容/来源核验和 workspace 自动路由。
新增正文读取接口向每次查询传递已鉴权 Scope；路由回归用相同 chunk/source ID 在三个
租户/workspace 组合保存不同正文，并核对各自返回值。后端绑定改为
`origence-content-backend-v2`，同时固定正文格式和自动路由；旧绑定拒绝、不转换或覆盖。

Windows 启动器不再要求或转发 `OC_ANYSEEK_COLLECTION`，改用携带服务凭据的
`/api/v1/live` 验证版本与服务凭据；Origence 继续检查已发布集合。初始化文档移除旧
租户注册/Key 签发/手工建集合请求。测试断言正确探测路径、服务凭据、进程环境隔离、
退出清理和失败传播；未放宽端口、目录、输出抑制和进程所有权约束。

Linux / Rust 1.98.0；AnySeek 正常生产构建固定 `6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a`
（Rust 1.99.1）；不使用真实用户数据或模型服务。

| 检查 | 结果 |
| --- | --- |
| 默认完整回归 | PASS：222 lib + 5 协议 + 14 core + 194 local = 435 项；8 项真实契约另执行 |
| 核心库 / 独立 SQLite authority | PASS：87 / 233 项；5 项真实契约 ignored 不计入通过 |
| Clippy | PASS：default、no-default、no-default + sqlite 三组 all-targets，均 `-D warnings` |
| 格式/补丁 | PASS：`cargo fmt --check`、`git diff --check` |
| 真实 AnySeek | PASS：8 项契约，HTTP/stdio MCP、历史版本/Run 重放与 AnySeek 进程重启后正文/索引一致 |
| 真实 HTTP / Node UI | PASS：两套 smoke，包含上传、发布、检索、上下文、历史、私有 Run 和来源撤回 |
| Linux PowerShell 7.4.13 | PASS：7 项模拟子服务/进程合同回归；官方 release SHA-256 核验后运行 |

本次冲突处理没有新增 SQL 或依赖；保留 main 的单表事务、异步 IO 边界与权限/来源复核。
新增当前记录，以下各批次证据保留原范围。Linux PowerShell 不等于真实 Windows 控制台
信号/原生 MSVC 验收；Windows/Linux 远端 CI 以本次合并提交记录为准。

## 2026-11-17：workspace 自动映射（同步 main 前）

`AnySeekConfig::new(base, service_key)` 只接收连接与服务凭据。移除租户和集合配置；
已鉴权 Scope 的 tenant UUID 直接作为命名空间，workspace 对应 `ws_<无连字符 UUID>`。
服务启动无占位集合；首次使用创建固定 schema，已发布集合在启动时严格核验，丢失不补建。
绑定 v6 保存 endpoint/路由规则/模型及首次使用时持久化的分析摘要，不保存凭据。

Linux / Rust 1.98.0；真实引擎为 AnySeek
[`6a46fc7`](https://github.com/TheLudlows/anyseek/commit/6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a)
正常生产构建（Rust 1.99.1，无 fault-injection）。CI 夹具固定同一提交。

| 检查 | 结果 |
| --- | --- |
| `cargo test --locked --no-fail-fast` | PASS：431 项，另 8 项真实引擎契约 ignored 后单独执行 |
| `cargo test --locked --no-default-features` | PASS：87 项，另 5 项真实引擎契约 ignored，不计通过 |
| 默认与无默认特性 Clippy | PASS：`cargo clippy --locked [--no-default-features] --all-targets -- -D warnings` |
| 格式与补丁 | PASS：`cargo fmt --check`、`git diff --check` |
| 真实 AnySeek 契约 | PASS：8 项；全文/向量/图、发布重试、响应丢失恢复与 public Service 重开 |
| HTTP / stdio MCP | PASS：搜索、读取、引用、更新、历史、用户 key 撤销、Run 诊断与进程重开 |
| `tools/smoke.py` 经真实 AnySeek | PASS：公开 HTTP、身份范围、发布、检索与重开 |
| Node UI → Origence → 真实 AnySeek | PASS：上传、发布、目录、历史、检索、上下文、私有 Run 隔离和来源撤回 |

协议回归覆盖数字开头 tenant UUID、同租户不同 workspace、不同租户复用 workspace UUID、
并发初始化、创建响应丢失后严格回读、已发布集合丢失后不重建、分析摘要漂移与凭据不落盘。
夹具按命名空间/集合限制数据，真实验收不再预创建集合。AnySeek 未知 scoped ID 返回 403；
客户端仅在带服务凭据的命名空间列表确认缺失后创建，不把任意权限错误当作缺失。

新增的已发布 workspace 枚举复用原有有界单表读取与同事务来源核验，没有新增 SQL 语句、
JOIN 或表；事务结束后再访问远端集合。此前一次离线 CLI 夹具直接注入投影、绕过首次绑定，
现先通过公开发布路径初始化；完整回归及真实验收均在修正后重跑。
本轮只验证独立新库及同版本重启/恢复；未执行 Windows 本地构建、真实云 S3 或真实模型质量验收。
以下保留此前提交的验证记录，其显式 namespace/collection 配置已由本节自动路由替代。

## 2026-11-17：AnySeek 服务凭据与显式租户命名空间

基线 main `c70a1aa`。`AnySeekConfig::new` 显式接收服务凭据、命名空间和 collection；
环境新增必填 `OC_ANYSEEK_TENANT`。请求统一发送 `apikey` 与 `X-AnySeek-Tenant`，
命名空间与集合名均验证为 AnySeek 的小写路径组成部分，服务凭据仍标记为敏感且不持久化。
后端绑定 v5 固定命名空间，改命名空间在远端 IO 前拒绝且保留原绑定；同一后端的服务
凭据轮换不改变绑定。Origence 的业务 UUID scope、用户逻辑 key、私有会话和权限复核不变。

Linux / Rust 1.98.0，匹配 AnySeek Catalog 7 正常生产构建（Rust 1.99.1，无 fault-injection），
最终 pin [`800e3f1`](https://github.com/TheLudlows/anyseek/commit/800e3f1c2862c72d7de6afecde1ab921cef24671)。
全部 real-engine 夹具使用 localhost、独立临时数据根/命名空间/collection 和一次性服务凭据，
不调用真实模型，不访问外部 S3 或用户服务。

| 检查 | 结果 |
| --- | --- |
| `cargo test --locked --no-fail-fast` | PASS：431 项；另有 8 项真实引擎契约显式 ignored，随后单独执行 |
| `cargo test --locked --no-default-features` | PASS：88 项；另有 5 项真实引擎契约 ignored，不计通过 |
| 真实 AnySeek 契约 | PASS：8 项，含全文/向量/图、丢失响应、发布核验、恢复及 public Service |
| 真实 HTTP / stdio MCP | PASS：搜索、读取、引用、更新、历史、Origence 用户 key 撤销、重开及 Run 诊断重放 |
| `tools/smoke.py` 经真实 AnySeek | PASS：公开 HTTP 路径与进程重开 |
| Node UI → Origence → 真实 AnySeek | PASS：身份、上传、发布、目录、历史、搜索、上下文、私有 Run 隔离和来源撤回 |
| 默认及无默认特性 Clippy | PASS：`cargo clippy --locked [--no-default-features] --all-targets -- -D warnings` |
| `cargo fmt --check`、all-targets check、正常服务构建、`git diff --check` | PASS |
| Node 24 UI | PASS：`npm --prefix ui run check`、`npm --prefix ui test`（16 项） |

协议夹具也强制服务凭据和命名空间，防止 mock 忽略新增请求头。新增回归验证命名空间
格式、后端绑定隔离、绑定文件保持原样，以及服务凭据不进入绑定。没有新增 SQL 或查询
执行入口；变更仅在 HTTP 适配、配置、已有绑定和验收夹具内，原 JOIN-free 约束保持。

首次后续库测试构建因编译缓存耗尽 workspace 磁盘失败；保留失败记录后仅清理可重建的
Cargo incremental 缓存，设置 `CARGO_INCREMENTAL=0`，以上各检查均在重跑后通过。
未改写数据目录。未执行 Windows、真实外部 Agent/模型、生产容量、跨主机或断电验收。
Node UI HTTP smoke 不等同于完整真实浏览器/无障碍验收；已有历史浏览器证据仍按各自提交解释。

## 2026-11-17：#86 检视后删除无用元数据与分词回退

从 PR #86 的 `70c7281` 继续，已合并 main `8fe01a5`（#84 Windows 开发启动器）。
人工核对全部调用链后删除 `oc_chunks.search_terms`：候选读取只消费 ID，旧实现仅传递词项
再丢弃；删除 `oc_summaries.model_revision`：没有 SQL 读取方，模型来源已保存在 AnySeek payload。
同步删除对应写入参数、SELECT/解码、候选 tuple 字段，以及目录对不存在 content 字段的删除。

所有发布类型改为一次性在事务外 blocking 任务中冻结正文/摘要词项；移除可空分块词项、
按类型分流和恢复时重新分词的回退，摘要分词也不再发生在发布事务中。摘要召回词项、
原始来源、locator、owner/index/ledger 和完整恢复计划仍有实际消费者，保持原有校验。
既有历史验证记录不改写；schema 仍按该 PR 的 fresh-only 范围开发，不自动转换旧布局。

本地 Linux / Rust 1.98.0：default **433 passed**（221 lib + 4 协议 + 14 core + 194 local）；
pure-core **87 passed**；独立 sqlite authority **233 passed**。三组 Clippy 均 warnings denied
通过，fmt/diff 检查通过。新增损坏冻结词项后的重试拒绝回归，证明不会重新分词或发布；
列缺失断言覆盖新增删除项，既有来源、历史、跨 scope、取消、重试与 private Run/Skill 测试通过。

真实 AnySeek d813b91 的 **8 项契约通过**；真实 HTTP/stdio MCP、历史读取、Run 诊断、
重开以及 AnySeek 进程重启后当前/历史正文和索引检查通过。最新 Windows/Linux CI 以 PR #86
的当前提交运行记录为准；生产性能、模型质量、浏览器布局等范围未由本轮增加验收。

## 2026-11-17：正文与索引共用 AnySeek collection

基线 main `c70a1aa`，分支 `refactor/anyseek-content`，Rust 1.98.0，Linux；AnySeek
固定为 `d813b915b7f12e7139ca316adc15699688493196`（已有 Rust 1.99.1 夹具二进制）。
本节记录该分支的本地工作树，后续 Windows/Linux 精确提交 CI 状态以 PR 为准。
只使用合成数据、临时目录/集合与一次性凭据；没有迁移或改写既有用户数据。

- `cargo fmt --check`、`git diff --check` 与 default / pure-core / sqlite 三组
  `cargo clippy --locked --all-targets -- -D warnings`（后两组分别加对应 feature 参数）通过。
- `cargo test --locked --no-fail-fast`：221 lib + 4 AnySeek 协议 + 14 core + 193 local
  = **432 passed**；8 项真实引擎契约默认忽略、在下一项单独执行。无 doctest。
- `cargo test --locked --no-default-features`：71 lib + 2 协议 + 14 core = **87 passed**。
  `cargo test --locked --no-default-features --features sqlite`：138 lib + 2 协议 + 14 core
  + 79 local = **233 passed**；纯核心不引入 SQLite，Cargo.toml/Cargo.lock 未新增依赖。
- `tools/anyseek_smoke.py --cargo-tests --binary target/debug/origence`：**8 项真实 AnySeek
  契约通过**。新增原始 UTF-8、CRLF、摘要/模型版本、locator 随 payload 保存与读取断言。
  正常 HTTP/stdio MCP 的查询、版本更新、历史读取、撤销 key、Run 诊断与重开检查通过。
- 同脚本 `--binary` 新增真实 AnySeek 进程正常停机/重启，再启动 Origence 读取当前/历史正文
  并检索，**通过**。不宣称任意断电或跨存储在线一致快照。
- 真实 AnySeek 包裹 `tools/smoke.py` 与 `tools/ui_smoke.py`：HTTP 与 Node UI → Origence
  → AnySeek 全链路通过，包含上传、搜索、Context、版本历史、私有 Run 和来源撤回。
  `ui/npm run build` 与 `ui/npm test`：**16 passed**；未新增浏览器布局/无障碍验收。

新增 `content_storage` 回归证明：正文与索引属于同一 Record，三处旧正文/摘要列已移除，
固定历史版本与恢复在 Origence 重开后保留原字节；缺失/篡改 payload 明确失败；GET、Search、
Context 在读取期间撤销 key 或撤回来源均拒绝返回。既有 PDF、语义集合、Learning、Skill、
私有 Run、幂等、丢响应恢复、跨 scope 与 SQL 事务/取消回归继续通过。

人工逐条审查新增/改动执行 SQL（含 fixture、DDL 与 format 展开）：只读单表或原有关联适配器，
无 JOIN/关联子查询，无事务内远端 IO、无中间提交。SQL 仍保存原始来源、locator、冻结召回词项、
完整恢复计划及私有快照；只移出已发布正文/摘要文本，不宣称清除所有文本副本。
格式 `origence-sqlite-v2` / `origence-content-sha256-v1` 面向 fresh 数据；旧格式拒绝，不自动转换。
生产相关性、容量、延迟、模型质量与在线备份恢复不由上述回归证明。

## 2026-11-17：#76 精确版本关联 Run（独立本地切片）

基线 main `593e8fa71d7c354587cffdd1aae7c4b2e2d2a554`；独立分支，不包含第一批
`fix/issue76-browser-coverage` 的改动。新增只读 `GET /v1/assets/{id}/runs?version=N`，
限制当前逻辑 key、精确版本及 1–100 候选，UUID 游标。新表只是首条已记录引用的定位投影，
引用事件仍为权威：客户端上报和服务端准备在原事务内更新，同快照读取资产、来源、owner
并重新核验事件中的精确引用；不扫描所有 Run，不返回私有正文。不可读 proof 保守省略，
不宣称完整关联/采集，具体边界见 Run 合同。所有新增 SQL 已逐条审查，均为单表操作，无 JOIN。

真实 localhost Node UI → Origence → AnySeek，fresh v4 合成数据/一次性 key、无模型。
AnySeek pin `d813b915b7f12e7139ca316adc15699688493196`；Chromium 156.0.8078.79，
1440×1000 headless，Playwright 实点无响应拦截：Run → 固定 v1 → 已记录关联 → 原 Run；
当前 v2 关联为空；同 workspace 另一管理员关联为空且直接 Run 被拒绝；来源撤回后重新读取
关联会清除正文和旧链接；旧引用重点击、刷新登录和重新打开 Run 均拒绝旧证据。
共 10 项真实浏览器断言通过。此切片没有重复五页响应式验收，也未运行真实外部客户端。

本地 Node 24.22.1 `npm --prefix ui run check`、`npm --prefix ui test` PASS（构建/16 项），
现有 DOM fixture 仅增加精确版本关联往返子用例。Rust 1.98.0：
- `cargo test --test local catalog::` PASS（5 项，含既有 semantic_catalog 3 项）；
  新用例验证 v1/v2、同 workspace 另一管理员隔离、轮换、幂等去重、游标/上限、跨 workspace、
  重开及来源撤回。增加权威引用缺失的空页游标断言后，精确重跑该用例 PASS。
- `cargo test --test local workspace_schema_rejection::` PASS（5 项）；
  `cargo test --no-default-features --test local workspace_schema_rejection::` PASS（5 项）。
  缺失新表时打开被拒绝且数据库字节不变。
- `cargo test --test local retrieval_diagnostics::run_diagnostics_are_private_durable_and_replay_original_evidence` PASS（1 项）。
- `cargo fmt --check`、默认/no-default `cargo clippy --all-targets -- -D warnings`、
  `git diff --check` PASS。Windows 未跑；没有新 CI（未推送）。
不推送、不创建 PR、不关闭 #76；生产计量、告警、PDF 页内文本及完整外部验收仍缺。

## 2026-11-17：#76 第一批响应式与 PDF 来源验收（本地 checkpoint）

基线 main `593e8fa71d7c354587cffdd1aae7c4b2e2d2a554`（#80 已合入）。
修复真实浏览器复现的 panel grid 最小内容宽度：320px Run 目录原为 350px、
320/375px 知识目录原为 430px；现在表格在容器内滚动，不撑开整页。
小屏保留账户退出入口；粗指针（包括混合输入设备）链接与主题按钮达到 44px 高度。
PDF 来源展示明确区分页码/页内字节范围、缺失的可核验页内文本、原始文件下载，
不展示来源事件的空正文或将其伪装成页内高亮。没有修改 API、权限或存储。

本地 Node 24.22.1 `npm --prefix ui run check`、`npm --prefix ui test` PASS（构建与 16 项）。
唯一新增 DOM 子用例验证 PDF 页码、缺失文本说明、下载入口及不生成错误高亮。
Rust 1.98.0 `cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、
`cargo clippy --all-targets --no-default-features -- -D warnings`、`git diff --check` PASS。

真实 localhost Node UI → Origence → AnySeek，fresh v4 合成数据、一次性 key、模型禁用；
引擎 pin `d813b915b7f12e7139ca316adc15699688493196`。Playwright 驱动系统
Chromium 156.0.8078.79（headless），不拦截 API。50 个五页布局组合：
1440/1024/736/375/320 × 1000、浅/深色；各页 document.scrollWidth 等于 viewport，
退出入口可见。736/375/320 使用触屏上下文与真实 tap；每页通过 CDP 重申触屏模拟，
断言 any-pointer:coarse 为真后测量所有可见按钮高度 ≥44px（初版脚本中浏览器会重置
输入模拟，不能把该次鼠标状态算作触屏结果）。桌面导航可用键盘 Enter；10 个 Run
详情组合可用键盘选择真实准备失败事件且焦点 outline=solid，显示 server-observed/not-prepared。
这不是物理触屏、屏幕阅读器或所有控件键盘顺序的完整验收。

另一次独立 fresh v4 流程上传带真实 xref 的两页合成 PDF，等待真实入库完成；375px
浏览器关键词检索第二页并点击核验：locator page=2、parser=pdf-oxide-0.3.78-v1，
显示页内文本不可用，无 mark；点击授权下载，SHA-256 与上传 PDF 原始字节一致。
截图留在本地验证产物，没有纳入仓库。实际来源事件 API 不返回提取后的页内文本，
故页内文本高亮仍未完成；不能对拼接后的整份资产正文套用页内偏移。

Checkpoint `78d39f57017860c0ceccb53b38b4f72cfe958def` 后另跑真实 320×1000 浏览器：
Run 引用在当前资产 v2 时仍打开固定 v1；撤回来源立即清除正文；预先打开的旧 Run
再次点击、固定 v1 URL 刷新后重新登录、重新打开原 Run 均拒绝旧内容；另一 logical key
读取 Run 被拒绝。真实失败标签与客户端上报标签同时通过。所有 7 个断言通过。

### #76 未勾选条目的证据分类

| 条目 | 当前状态与边界 |
| --- | --- |
| 对象/列表/聚合/告警合同 | 部分：资产目录和当前 logical key Run 目录存在；聚合、告警与反查合同缺失 |
| Memory 身份及状态查询 | 部分：现有目录/检索/显式身份入口和语义状态守卫；完整筛选与真实状态矩阵未验收 |
| Knowledge 上传/旧版保留/来源/恢复 | 部分：当前真实 PDF 上传、任务发布、来源下载已验；全部格式与更新失败/恢复矩阵未重跑 |
| expected_version/409/重复/任务/角色 | 部分：既有 DOM 覆盖重试身份，服务端合同存在；全角色真实浏览器并发/任务矩阵未验收 |
| 固定版本/PDF/UTF-8 | 部分：上节已有真实固定 v1/撤回证据，本批 PDF 第二页与原始下载通过；UTF-8 中日韩/emoji 边界 UT 通过，PDF 可核验页内文本 API 缺失 |
| 真实预算/Token/成本 | 部分：实际 UTF-8 字节预算已显示；没有可信 Token/价格合同，不推算费用 |
| key/角色/撤回/过期引用 | 部分：上节真实另一 key 拒绝、固定引用撤回已验；全部角色/过期组合未完成 |
| 键盘/触屏/主题/尺寸 | 部分：本批 50 布局、触屏按钮/导航和 10 Run 键盘组合通过；完整焦点顺序、辅助技术、实体设备未验收 |
| 冻结真实客户端/企业任务 | 外部验收：未运行真实 Claude Code/Codex 客户端或企业任务 |

下一批后端合同的源码核对：单次准备诊断最多记录 128 次查询观察并带省略数，不能
当完整 Run 成功率/P95；没有可信生命周期、Token、价格、聚合窗口及告警状态合同。
资产→Run 没有反向接口/索引，不能用跨 key 枚举或前端缓存补齐；需按 owner key 有界查询、
精确版本与同快照来源复核，返回覆盖/游标。PDF 可核验页内文本需按不可变版本读取并
验证页内 chunks 的连续 UTF-8 范围、parser 和来源权限，不能用当前解析器重解释旧偏移。
这些合同未在本批臆造实现，#76 仍未完成。

## 2026-11-19 — #76 窄屏触控靶区与交互（Chromium 模拟）

基于 main `2ad69260522676ecf70f9cd86fc3e3e47d453c8a`。在 Chromium 的粗指针触屏模拟中，
320 / 375 / 736 CSS px 下的「退出」原为 38×44 px，上下文来源展开控件只有约 24 px 高。
修复仅在粗指针条件下生效：按钮最小 44×44 px，原生来源展开控件最小高度 44 px，
保留原有展开标记。私有会话选框虽小，包裹它的 47 px 整行标签可点按，未修改。

Linux、Node 24.22.3、Playwright 1.57.0 / Chromium 153.0.8010.0。构建后的 UI 经真实
Node relay 对接 loopback 合成 HTTP。三种宽度（浅 / 深 / 浅色）原尺寸断言均失败、修复后
通过。使用浏览器 tap 验证新增知识对话框 Close 后焦点归还、重新打开不保留草稿；
私有会话整行边缘可反复切换，提交时如实带上 session；来源可从目标边缘展开/收起，
固定 v1 链接和路由焦点正确；最后点按退出清空私有界面。检查页面无整页横向溢出。
既有导航键盘/焦点与上下文知识原文 Chromium 回归、UI 类型检查及 21 项 Node 测试通过。

```sh
npm --prefix ui run build
NODE_PATH="$browser_deps/node_modules" CHROMIUM=/usr/bin/chromium \
  node ui/scripts/check-narrow-touch-browser.cjs
```

这不是实体触屏、真实屏幕阅读器或完整 #76 验收。未运行真实客户端、模型、试点或部署。

## 2026-11-17：Run 事件来源标签与真实浏览器定向验收（本地）

基线 main `01d4f82b20c986278b077e8660f9bbc0538e8d6c`。仅修改 UI 事件标签及详情：
`server_prepared` 显示服务端准备成功，明确不证明收到/使用；`server_observed` 的
`context_preparation_failed` 显示服务端观察到准备失败/未准备上下文；`reported/client`
显示客户端上报，其他或未知来源不推定为客户端。API、权限与后端语义不变。
现有 pages fixture 扩充失败/客户端/未知来源，校验时间线和详情，没有新增重复测试套件。

本地 Node 24.22.1：`cd ui && npm run check && npm test` PASS（构建及 15 项）。
Origence Rust 1.98.0 `cargo build --locked`、`cargo fmt --package origence -- --check`、
`cargo clippy --locked --all-targets -- -D warnings` 和 `git diff --check` PASS。

真实浏览器：Playwright 驱动系统 Chromium **156.0.8078.79**，headless、1440×1000，
直接访问 localhost 上的真实 Node UI → Origence → AnySeek。AnySeek 固定当前 main pin
`d813b915b7f12e7139ca316adc15699688493196`；fresh v4 临时目录、一次性 key、无外部模型。
API 只预置资产/Run/客户端事件：先发布 v1 并准备 Run，再发布同一资产 v2；用禁用模型的
vector 准备请求产生真实 503 和服务端失败事件。未拦截或伪造浏览器响应。

| 浏览器操作 | 观察结果 |
| --- | --- |
| 打开 Run，逐条点击成功、失败及客户端事件 | 来源 badge 正确；失败详情含 server / not_prepared，成功明确未确认收到或使用 |
| 另一个 key 打开该 Run | 拒绝读取，未出现原正文 |
| 当前资产已为 v2，点击 Run 中 v1 引用 | URL 带 `?version=1`；标题/正文为 v1，不含 v2 的独立标记 |
| 在 v1 详情点击“撤回来源”并确认 | 显示“内容已阻断”，旧正文清除 |
| 撤回后在预先打开的 Run 标签页再次点击旧 v1 引用 | 显示“暂时无法读取”及 resource not found，不返回旧正文 |
| 刷新固定 v1 地址并重新登录；再次打开原 Run | 拒绝读取，不再显示旧正文 |

复核可在新建 workspace 中按上表重复：先准备 v1 的 Run、更新至 v2，再在浏览器
点击引用并撤回来源，分别检查已打开标签页、刷新后页面与另一 key 的访问。
截图及本地驱动脚本不纳入 PR；测试凭据不保存，结束时服务关闭、临时数据删除。

这些是单次指定路径的真实浏览器结果，不是纯 HTTP 或 happy-dom 替代验收；
未覆盖移动端、全站可访问性、所有浏览器、真实客户端采集、计量/告警或反向关联，
不表示 issue #76 完整完成；本节仅记录本地验证，不代表 CI、合并或部署。

## 2026-11-17：#79 合并最新 main

将 main `3d474d9b4efe2edb0cf0c6a4aca9c0d1c3cba3fe` 普通合并到 #79 的
`04eb4b6774e5c9f6a8346b05b95d10754d58557a`，未重写分支。实际文本冲突仅在
STATUS/VALIDATION：现状采用主干 UI/诊断/Run 内容，双方历史验证按原提交保留。
代码自动合并后另核对 Search/Context/publication_tests：主干诊断 capture、route 标签、
bundle 观察和新 fixture 元数据全部保留，最终所有 native 排名参与者仍由 Turso 批量复核。
Run/API、AnySeek、UI、CI 与主干相同；主干已有 fixture feature gate，移除本分支重复 gate。
没有改变 SQL、错误优先级、Run 重放/失败/撤回合同，也没有恢复旧 CI/UT。

本轮真实后端固定为当前 CI 的 `d813b915b7f12e7139ca316adc15699688493196`，
在独立干净 worktree 构建；不再以早期 `6614bbf` 的结果代表当前协议。
本地 Origence Rust 1.98.0、AnySeek Rust 1.99.1、Node 24.22.1；临时数据与凭据。

| 合并后检查 | 结果 |
| --- | --- |
| `cargo test --locked --lib` | PASS：216 项；含离线 rank、publication 最终复核/栈约束、诊断隔离及 Run 存储合同 |
| `cargo test --locked --test local` | PASS：202 项；含 EvidenceBundle、生产存储、诊断配置、Run 成功/失败/重放/来源撤回与重开 |
| `npm ci --ignore-scripts --cache /tmp/pr79-npm-cache`、`npm test` | PASS：UI 构建与 15 项；初次默认缓存目录不可写，改用临时缓存后通过 |
| Python tools / evals | PASS：11 / 42 项 |
| `cargo test --locked --no-default-features --lib` | PASS：136 项 |
| 默认/no-default `cargo clippy --locked --all-targets -- -D warnings` | PASS；无默认命令另带 `--no-default-features` |
| `cargo fmt --package origence -- --check`、`git diff --check` | PASS |
| `cargo build --locked` | PASS |
| 最新固定 AnySeek 下 `anyseek_smoke.py --cargo-tests --binary … --run python3 tools/mcp_smoke.py --binary …` | PASS：8 项真实引擎合同、完整 MCP 转发/离线、HTTP/stdio、Run 诊断关联/重试/重开 |
| 最新固定 AnySeek 下 `anyseek_smoke.py --run python3 tools/ui_smoke.py --binary … --ui-entry ui/dist/server.js` | PASS：UI 到后端入库/目录/历史/检索/上下文、Run 隔离及来源撤回 |

本轮未重跑 no-default 完整集成套件、Windows、真实浏览器布局、生产性能或真实模型/客户端任务。
不把合并前的 CI 或本地通过写成新 HEAD 的远端 CI 通过。

## 2026-11-17：#79 CI 故障修复与检查审计

失败运行 [44036124032](https://github.com/TheLudlows/Origence/actions/runs/44036124032)
对应 #79 `5ce7f4c`。读取实际 job 日志后，本地精确复现 MCP 的失败调用链：
`protocols → check_tools → schema_object` 在第 299 行访问空参数 schema 缺省的
`properties`，抛出 `KeyError`。前一节通过的 `anyseek_smoke.py --binary` 是较小的
合同入口，不等同于 CI 的 `--run python3 tools/mcp_smoke.py` 完整检查。
fast-check 的实际失败为 `graph_evidence_for_publication` 在 no-default 下 dead_code。

修复提交 `b6b0bf0af39f67d8cf5ed3fe49058fa90e0471c8`：图方法仅在其唯一调用方所在的
`local-storage` 下编译；同一 feature 控制 Service 测试夹具；空 schema
返回缺省空属性集合，字段集合、required、类型和 additionalProperties 检查不变。
后续将夹具 gate 从 `tests/local.rs` 的声明移到 `tests/support/mod.rs` 文件级，
保持同一 feature 行为，避免与新 main 在模块入口新增 catalog 测试产生文本冲突。
移动后重跑两种 feature 全目标 Clippy 和 no-default 完整套件。
没有全局 lint allow，也没有删掉失败检查。开始本轮时 main 已前进到 `44e06df`
（#77 合并），这三处最小修复与该主干一致；本分支未合入 UI 或 #78 诊断功能。

Linux / Rust 1.98.0 本地结果（后续仅补文档）：

| 检查 | 结果 |
| --- | --- |
| `cargo clippy --locked --no-default-features --all-targets -j 2 -- -D warnings` | PASS |
| `cargo clippy --locked --all-targets -j 2 -- -D warnings` | PASS |
| `cargo test --locked --no-default-features -j 2 --no-fail-fast` | PASS：135 lib + 2 协议 + 92 local；5 个真实后端用例保持 ignored |
| `cargo test --locked --lib retrieval` | PASS：14 项，含 rank/publication/身份/返回合同 |
| `cargo test --locked --test local graph` | PASS：4 项；图发布恢复、一跳/撤回、证据精确身份、workspace 隔离 |
| `cargo build --locked -j 2` | PASS；新产物用于下述 MCP 验证 |
| 固定真实 AnySeek 下 `tools/anyseek_smoke.py --anyseek-binary /workspace/anyseek-fixture/target/debug/anyseek_server --run python3 tools/mcp_smoke.py --binary /workspace/Origence/target/debug/origence` | PASS：与失败 CI 同一完整入口；host-forwarding 和 offline 两路径均通过 |
| `python3 -m unittest discover -s tools -p 'test_*.py' -v` | PASS：8 项 |
| main `44e06df` 已有的 `tools/test_mcp_schema.py` | 原样取到临时目录运行，3 PASS；空对象、缺失非空字段、未知字段拒绝，无新增重复 UT |
| `cargo fmt --package origence -- --check`、`git diff --check` | PASS |

CI/UT 审计：本次删除 **0** 项，工作流保持不变。

- 旧 linux-native 的 no-default `memory_identity` 子集与 fast-check 完整 no-default 套件
  使用同一 Rust/Ubuntu、feature、push/PR 触发范围；新 main 已移除该重复步骤，无需在 #79 再做清理。
- 保留默认/no-default 完整套件、MCP 完整离线/转发检查、HTTP smoke 和固定真实 AnySeek
  ignored 合同：它们的 feature、入口及 fixture 不等价，不能相互替代。
- 保留 publication/EvidenceBundle/来源撤回/隔离用例；旧库拒绝、旧 key 冲突和遗留 graph.db
  不被覆盖的检查仍对应当前只读拒绝与数据保留合同，名称中的 legacy 不表示测试失效。
- 保留 syscall fault UT：`.lance` 只是合成文件名，测试仍检查 C 注入器的 sentinel/path
  限制、计数、writev、暂停/终止行为，不能据扩展名判断废弃。
- `manual-diagnostics` 布局诊断为显式 feature + ignored，普通 CI 本来不执行；其进一步去留
  不影响这次门禁，不扩大为历史工具清理。

本地未重跑全量默认集成、Windows 或真实模型/生产性能；远端新 CI 需独立看结果。

## 2026-11-17：独立检索排序与权威复核拆分

基线 main `dcde761ba11b34d88ce5da5f9025a22076571dfa`；实现及本地 checkpoint
`552989e3dc251a97dd75174348342d36084e80e8`。以下为该代码树的 Linux / Rust 1.98.0
结果（后续提交只补本节和 STATUS）。独立分支未包含 #77、#78。

| 命令 / 检查 | 结果 |
| --- | --- |
| `cargo test --locked --offline --lib retrieval::rank` | PASS：2 项；无 AnySeek、模型或数据库 IO，覆盖分路去重/上限、分数/UUID 并列顺序、原始分数与 RRF60 |
| `cargo test --locked --lib retrieval::publication_tests` | PASS：现有 6 项；迟到撤回、pending/orphan/精确发布身份、正文变更、返回停止点/隐藏候选、语义错误和公开 future 栈大小 |
| `cargo test --locked --test local evidence_bundle` | PASS：13 项（含 Learning bundle 回归）；独立路由 top-k、历史/撤回/权限/预算/冲突与外部 IO 后复核 |
| `cargo test --locked --test local production_storage` | PASS：8 项；重放单次投票、冲突 generation、错误来源候选、投影失败/丢失和撤回 |
| `cargo clippy --locked --all-targets -- -D warnings` | PASS |
| `cargo test --locked --no-default-features --lib` | PASS：135 项；有既有图方法 dead_code 警告 |
| `cargo fmt --package origence -- --check`、`git diff --check` | PASS |

无默认特性严格 Clippy **FAIL**：
`cargo clippy --locked --no-default-features --all-targets -- -D warnings` 与
`cargo clippy --locked --no-default-features --lib -- -D warnings` 均止于
`src/storage/sqlite/app.rs:288` 的 `graph_evidence_for_publication` dead_code。
在未修改的 main `dcde761` 工作树重跑后一条命令，复现同一错误；本分支没有修改该方法。
未运行无默认特性完整集成套件，不把库测试通过写成完整门禁通过。

真实 AnySeek checkout 干净且固定为 `6614bbf29bad0041c65738831bc1a16da4c69660`，
沿用既有 `tools/anyseek_smoke.py` 独立临时目录、collection 和测试凭据：

```sh
python3 tools/anyseek_smoke.py \
  --anyseek-binary /workspace/anyseek-fixture/target/debug/anyseek_server \
  --cargo-tests --binary /workspace/Origence/target/debug/origence
```

PASS：8 项真实引擎合同，以及真实 AnySeek → Origence HTTP/stdio MCP 的检索、读取、
引用、更新、历史、撤权及重开。使用本次代码构建的 Origence；没有修改或放宽 fixture。
EvidenceBundle/production_storage 定向集成测试仍使用仓库的协议 fixture，
不将其计为真实 AnySeek 或真实模型质量验收。

手工检查：迁移方法仍调用相同批量 authority 读方法，未新增或修改 SQL、动态 SQL 或执行入口；
排序与复核函数体除 receiver/格式外保持等价。最终所有 native 排名参与者仍先完整复核，
再按原响应停止点核验返回命中；快照开闭、外部 IO 顺序、图种子过滤和错误顺序不变。
新增 Turso 模块沿用 `local-storage` cfg，不引入 Service 或排序模块依赖。
未运行 Windows、本次全量默认集成套件、生产性能或真实客户端/模型任务。

## 2026-11-17：PR #78 同步 main 与冲突处理

将 main `44e06df`（含 PR #77 管理界面）合入检索诊断分支 `0bf9748`。
解决 CI、STATUS 和测试入口三处冲突；保留 Node UI 构建、真实 UI 门禁及固定夹具缓存，
缓存 key 与检出共用 AnySeek `d813b915b7f12e7139ca316adc15699688493196`。
同时保留目录测试与检索诊断测试、Run 列表接口与私有准备重放逻辑。

| 检查 | 结果 |
| --- | --- |
| Rust 默认全套测试 | PASS：lib 214、协议 4、集成 202 |
| Rust 无默认特性全套测试 | PASS：lib 136、协议 2、集成 92 |
| 两种特性集严格 Clippy、格式及默认构建 | PASS：Rust 1.98.0，all-targets / -D warnings |
| Node UI `npm ci --ignore-scripts`、`npm test` | PASS：Node 24.19.0，构建及 15 项测试 |
| Python tools / evals | PASS：11 / 42 项 |
| 真实 Node UI → Origence → AnySeek | PASS：入库、目录、历史、检索、上下文、私有 Run 隔离和来源撤回 |
| 真实 AnySeek 合同及 HTTP/stdio MCP | PASS：8 项合同，Run 诊断、原结果重试、语料更新及重开 |

全部使用隔离临时数据，Node 仅通过 HTTP 访问服务。未修改主干 UI 源码、原始 evidence、
依赖锁文件或冻结评估结果。本地 Linux 检查不代表真实浏览器布局、Windows、生产容量或模型效果验收。

## 2026-11-17：重试与 embedding 空间复核修复

基于 Origence `3d74879`，后端为 AnySeek
[`d813b91`](https://github.com/TheLudlows/anyseek/commit/d813b915b7f12e7139ca316adc15699688493196)。
Linux；Origence Rust 1.98.0，AnySeek Rust 1.99.1。

- 成功准备保存私有 bundle 快照，在检索前核对事件和请求摘要；重放及并发提交复核当前
  key/归属、精确历史引用和传递依赖。Run 读取/前缀同步补齐普通资产的完整来源核验，
  避免只核验 Learning 依赖。分页 trace 不复制内部快照。
- 查询诊断 v2 逐次核对当前 embedding 空间 SHA256；相同维度和分析摘要不能替代该校验。
- 真实隔离复现：首次 200，后端 query 改为 503 后，同 ID 重放仍为 200、响应完全相同，
  Run 只有一条事件且重放未访问后端；替换为不同空间集合后，向量查询从原来的 200 变为 503。

| 检查 | 结果 |
| --- | --- |
| 默认全套 `cargo test --locked -j 2 --no-fail-fast` | PASS：lib 214、协议 4、集成 201 |
| 无默认特性全套测试 | PASS：lib 136、协议 2、集成 92；命令另带 --no-default-features |
| 两种特性集严格 Clippy、默认构建与格式 | PASS：all-targets / -D warnings，Rust 1.98.0 |
| 定向 HTTP/存储回归 | PASS：后端故障时重放、重开、不同请求冲突、并发先成功后失败、跨 key/撤销隔离、资产撤回阻断重放/trace/前缀、空间变化拒绝 |
| 真实 AnySeek 合同与 HTTP/stdio MCP | PASS：8 项合同及更新语料/重开后原上下文和回执不变 |
| Python tools / evals | PASS：8 / 42 项 |

新增 SQL 均为带 scope/run/event 条件的单表查询；引用关联复用现有存储适配器，
来源检查与重放处于同一事务，无模型或 AnySeek IO。历史 evidence、依赖及冻结评估工件保持不变。
本轮不声明 Windows、生产性能、真实模型效果、真实 S3 或断电验收；此前 CI 结果仅属于各自 SHA。

## 2026-11-17：检索配置、诊断与私有 Run 初次验证

基于 main `dcde761`，真实引擎为 AnySeek
[`88ab7c1`](https://github.com/TheLudlows/anyseek/commit/88ab7c154d1345c646b02a56b4dcc82e73995d0d)。
本地 Linux，Origence 使用 Rust 1.98.0，AnySeek 使用 Rust 1.99.1。

| 检查 | 结果 |
| --- | --- |
| 默认测试 `cargo test --locked --no-fail-fast` | PASS：lib 214、协议 4、集成 201；8 项真实后端测试单独运行 |
| 无默认特性全套测试 | PASS：lib 136、协议 2、集成 92；5 项真实后端测试按该特性集忽略 |
| 默认 / 无默认 `cargo clippy --locked --all-targets -- -D warnings` | PASS；无默认命令另带 --no-default-features |
| 真实 AnySeek 合同 | PASS：8 项，包含全文/向量/图、重放、未知写入、清理及恢复 |
| 真实 HTTP/stdio MCP、Run | PASS：配置核对、请求关联、准备记录、幂等回执、重开后诊断不变 |
| MCP 完整冒烟 | PASS：宿主转发/离线协议、schema、安全错误、撤权、EOF 和重开 |
| Python tools / evals | PASS：8 / 42 项 |

新增定向回归覆盖：相同维度不同 embedding 空间拒绝、分析摘要重开核对且不覆盖绑定、
并发请求隔离与 128 条上限、成功/失败 Run 诊断、同 ID 重放保留原观察、畸形诊断丢弃、
私有读取隔离及同版本重开。旧上下文确定性断言只排除本次新增的请求标识/耗时，
其余内容、引用、冲突和预算仍完整比较。

本次修正测试辅助模块的特性门控、仅本地使用的图核验方法门控，以及 MCP 空 object
schema 的 properties 缺省读取；未为绕过测试放宽权限、来源、索引或发布校验。
绑定格式 v4 仅面向新目录，旧绑定明确拒绝，不自动转换已有数据。

服务端进度在查询后另采样；诊断不证明跨系统事务、已交付或模型已使用。
真实引擎合同使用隔离测试数据，不代表真实 embedding 质量、Claude Code/Codex 任务收益、
Windows、生产容量、真实 S3 或断电验收。历史段落按各自提交保留。

## 2026-11-17：移除独立 Turso 图存储

基于一跳适配的本地 `42c6e8f`（与 [PR #74](https://github.com/TheLudlows/Origence/pull/74) 的 `e281142` 同树）。
本地 Linux / Rust 1.98.0，代码头 `f0caae4c75df01c9e8e98f2c515caccbab0d032f`。全量构建中发现的无用测试 re-export 已移除，最终严格 Clippy 通过。

- `cargo test --locked --no-fail-fast`：213 库测试、199 集成测试和 4 协议测试通过；旧图存储独有测试移除。
- 应用回归：新库不创建 `graph.db`；旧文件未读取或修改；远端已写、权威未提交的冻结图发布可在重启后清理和重放。共享边撤回一份来源后保留另一份，未发布与撤回证据均不泄露。
- 真实本地 AnySeek `6614bbf`：一跳方向/来源/替换、BM25 排序和分数对照、HTTP/stdio MCP 烟测通过。
- 格式、`git diff --check`、`cargo clippy --locked --all-targets -- -D warnings` 通过。
- 不修改 `context.db` schema、AnySeek 代码或协议；未运行 GitHub Actions、Windows 和生产验收，不提供旧库迁移。

## 2026-11-17：AnySeek 一跳候选与原文排序

基线为 [PR #73](https://github.com/TheLudlows/Origence/pull/73) 的 `0a1a56c`，
验证版本 `1094887725fe903fe1eaf0019e9e4ebf8b153842`。本地 Linux，Rust 1.98.0，真实 AnySeek `6614bbf` 使用独立临时目录。

| 检查 | 本轮结果 |
| --- | --- |
| `cargo test --locked --no-fail-fast` | 222 库测试、212 本地集成和 4 协议测试通过；默认忽略的真实后端用例在下行单独记录 |
| 真实后端图用例 | 通过：同一来源 13 条一跳邻边、入边/出边、Unicode 子串、scope/version/generation、清理重放；相同 chunk 加图前、加图后、清除图后，相关性排序和分数位一致 |
| 真实 AnySeek + Origence HTTP/stdio MCP 烟测 | 通过：检索、读取、引用、更新、历史、密钥撤销与重开；该通用烟测不等同于原生客户端验收 |
| 格式、Clippy（`--all-targets -- -D warnings`）与差异检查 | 通过 |
| Python 工具及评估辅助 UT | 8 + 42 通过 |

独立引擎对照：固定 24 个 chunk 和同一查询，加入 40 个无全文字段的独立图 Record 会改变 BM25 排序；
改为只更新已有 Record 的图元数据，24 个命中的排序及分数完全相同。这是有限样本的回归证据，不是容量或生产性能验收。
公共检索的图候选仍需 Turso 的精确发布证明，来源更新后人工残留的旧索引和撤回事件在清理前后均不可见。
未运行 GitHub Actions、Windows、生产规模或真实客户端任务；部署仅覆盖新建库及 v3 collection。

## #73 基线的本地运行结果

| 检查 | 结果 | 范围 |
| --- | --- | --- |
| `cargo test --locked --no-fail-fast` | PASS | lib 218、AnySeek 协议 4、集成 211；共 433 项，默认忽略的 7 项另行运行 |
| 真实 AnySeek 合同测试 | PASS | 7 项，覆盖向量、作用域、响应丢失、重放、清理及公开 Service 重开 |
| 真实 AnySeek → HTTP / stdio MCP 合同 | PASS | 搜索、读取、引用、版本更新/历史、凭据撤销与重开 |
| `cargo fmt --package origence -- --check` | PASS | 当前 Rust 包 |
| `python -m unittest discover -s tools -p 'test_*.py'` | PASS | 8 项 |
| `python -m unittest discover -s evals -p 'test_*.py'` | PASS | 42 项 |
| `cargo clippy --locked --no-default-features --all-targets -j 2 -- -D warnings` | FAIL | 测试辅助模块无条件导入受 local-storage 控制的 Service |
| `tools/mcp_smoke.py` 对真实 AnySeek | FAIL | 空参数 schema 缺少 properties，检查脚本触发 KeyError |

真实 AnySeek 固定为
[`6614bbf29bad0041c65738831bc1a16da4c69660`](https://github.com/TheLudlows/anyseek/tree/6614bbf29bad0041c65738831bc1a16da4c69660)，
使用隔离的新建 collection。向量为合同夹具，不是实际 embedding 模型的语义质量结果。
可按当前工具入口复核（binary 路径按环境替换）：

```sh
cargo build --locked
python3 tools/anyseek_smoke.py --anyseek-binary PATH_TO_ANYSEEK --cargo-tests --binary target/debug/origence
python3 tools/anyseek_smoke.py --anyseek-binary PATH_TO_ANYSEEK --run python3 tools/mcp_smoke.py --binary target/debug/origence
```

MCP 失败位置为 [schema_object](../tools/mcp_smoke.py#L299)。诊断运行只在内存中
将空 object schema 缺失的 properties 视为空对象，随后宿主转发与离线 MCP 检查通过。
**该诊断未修改仓库脚本，不计为原始冒烟通过，也不证明真实 Claude Code/Codex 任务已验收。**
无默认特性失败位置为 [Service 导入](../tests/support/mod.rs#L12)；本地与 CI 一致。

## 历史 main CI（0a1a56c）

[Origence CI · run 43998026090](https://github.com/TheLudlows/Origence/actions/runs/43998026090)
对应上述精确 main 提交，总体 **FAIL**。

| Job | 结果 | 失败位置或边界 |
| --- | --- | --- |
| fast-check | FAIL | Authority-only Clippy，未进入后续无默认特性全套检查 |
| linux-native | FAIL | 默认 Clippy/测试、构建及 HTTP smoke 通过；MCP smoke 报 KeyError，后续真实 AnySeek 全套和检索评估未运行 |
| windows | PASS | 仅该提交、该 workflow 已执行的 Windows 检查 |

## 尚未形成的验收结论

- Claude Code / Codex 真实客户端同 key 归档查询、Skill 选择/加载、工具采集与完整任务追溯。
- 从记忆/执行经验生成候选的产品流程、用户实际审阅与研发/业务收益。
- 实际模型的检索/事实质量、生产容量与延迟、生产备份恢复及断电行为。
- 当前 Cargo.lock 的新一轮安全审计；旧依赖审计不能推定现在的结果。

## 历史证据

逐阶段验收、旧实现状态与依赖处置记录从活动页面移出；原文、失败、提交号与工件可从
[清理前 VALIDATION](https://github.com/TheLudlows/Origence/blob/0a1a56c1da74e78be0118782b04a3f5a37251060/docs/VALIDATION.md)、
[历史依赖审计](https://github.com/TheLudlows/Origence/blob/0a1a56c1da74e78be0118782b04a3f5a37251060/docs/DEPENDENCY_AUDIT.md)
和[原始工件](https://github.com/TheLudlows/Origence/tree/0a1a56c1da74e78be0118782b04a3f5a37251060/docs/evidence)查阅。
历史结果以链接中的原始工件及其标明的提交和后端为准。当前进度见 [STATUS](STATUS.md)。

## 历史文档整理检查（PR #75）

仅修改 Markdown；实现源码、配置、依赖、原始 evidence 与冻结评估结果保持不变。
历史文章通过上述固定 Git 版本保留，不改写其原始验证事实。

| 检查 | 结果 |
| --- | --- |
| 全仓 Markdown 的本地目标、锚点、UTF-8 与围栏 | PASS：24 篇，138 个本地链接，30 个片段锚点 |
| `git diff --check`、文档变更范围检查 | PASS |
| 旧 implementation/reviews 目录及失效活动链接 | 已移除，现行领域契约可从文档入口访问 |
| Rust / Python 运行检查 | 本次文档整理未重跑；前文为同一代码基线已执行的结果 |

## 2026-11-17：Node.js 管理界面合并前验证（Issue #76）

本节对应 `3fc320ef9983aa844ae517e5a661c5045a758cac`，是合并新 main 前的证据。
合并后复验另列，不把不同代码头的数量混用。

实现基线 `0a1a56c1da74e78be0118782b04a3f5a37251060`，测试在本变更工作树运行；
精确发布提交随 PR 记录。环境为 Linux、Rust 1.98.0、Node.js 24.22.1、npm 11.9.0；
真实 AnySeek 测试依赖固定为 `6614bbf29bad0041c65738831bc1a16da4c69660`。
所有行为测试使用新建临时库和测试凭据，不调用外部模型，不接触已有用户数据。

已通过：

- `cd ui && npm test`：12 项（含 6 个页面流程子测试）通过。覆盖同源 HTTP 转发、
  并发用户凭据隔离、原始二进制上传、409 保留、路径/Origin/重定向拒绝、超时、
  中文/emoji/组合字符的 UTF-8 定位、固定版本差异、表单幂等重试、五页导航和 401 清理。
  TypeScript strict 编译随该命令执行；happy-dom 只验证 DOM/请求合同，不是浏览器布局验收。
- `cargo test --locked -j 2 --no-fail-fast`：218 库、4 AnySeek 本地协议、212 本地集成通过；
  7 项单独配置的真实 AnySeek 合同测试在此命令中保持 ignored，没有改写为通过。
- `cargo test --locked --no-default-features -j 2 --no-fail-fast`：141 库、2 AnySeek 本地协议、
  105 本地集成通过，4 项真实后端测试保持 ignored。
- `cargo test --locked --test local catalog::catalog_pages -j 2`：目录专项 1 项通过。
  包含分页、失效来源被过滤后的游标推进、元数据不返回正文、workspace 隔离、
  其他管理员不能读取私有 Run、获授权轮换延续逻辑归属及旧凭据拒绝。
- 默认与 `--no-default-features` 的 `cargo clippy --locked --all-targets -j 2 -- -D warnings`、
  `cargo fmt --all -- --check` 通过。
- `python3 tools/anyseek_smoke.py --anyseek-binary /workspace/anyseek-fixture/target/debug/anyseek_server --run python3 tools/ui_smoke.py --binary target/debug/origence --ui-entry ui/dist/server.js`
  通过真实 Node UI → Origence → AnySeek HTTP 链路：认证、文件上传、异步发布、两类目录、
  固定版本、关键词检索、上下文字节预算、准备回执、跨 key Run 拒绝和来源撤回。
  这项真实引擎验收没有调用真实模型，不证明检索质量或 Agent 任务收益。
- `python3 -m py_compile tools/ui_smoke.py`、`git diff --check` 通过。

核验中修正：新建知识请求的 expected_version 必须为空而非 0；幂等删除测试需传请求键。
无默认 feature 全目标检查暴露原有 `tests/local.rs` 无条件加载 Service 夹具的问题；
已仅对该夹具模块增加与其调用者一致的 feature gate，没有删除任何无默认 feature 测试。

SQL 手工审视：新增仅两个参数化单表 SELECT，分别读取 scoped 资产候选与当前逻辑 key 的 Run。
关联/可见性复用原存储适配器，在同一授权只读事务完成；没有 JOIN、跨表子查询、
额外提交、模型/文件/AnySeek I/O、schema 变更或迁移。资产目录每页最多扫描 100 个候选，
Run 不返回事件或扩大私有读取范围。Windows 行为尚未在本环境验证。

未完成：真实浏览器的布局、键盘/触屏与无障碍验收。管理预览在识别标准 host/port 参数后
启动到 relay 阶段，但 `sites-preview` 报 `relay could not open browser port 4173`；
共享 Chrome 对对应地址返回连接拒绝，没有用 DOM 测试冒称浏览器验证通过。
线上部署、生产计量/告警、真实模型与 Claude Code/Codex 任务也未验收；缺失计量仍显示未知。

## 2026-11-17：Node UI 同步 main 后复验（PR #77）

集成主干 `dcde761ba11b34d88ce5da5f9025a22076571dfa`，保留 #74 图投影实现与 #75
文档收敛，仅在当前文档上合并 UI 记录，未恢复旧图存储或删除的历史长文。
精确最终提交由 PR #77 head 标识；以下数量仅属于此次集成后的代码树。

- `cd ui && npm test`：12 项通过；知识页额外覆盖文件选择、原始 Blob 上传、格式选择和
  file_id 入库请求，仍在同一个页面流程子测试内，不虚增测试计数。
- `cargo test --locked -j 2 --no-fail-fast`：213 库 + 4 协议 + 200 集成，共 417 项通过；
  8 项真实后端合同保持 ignored。与前节数量不同来自上游图实现及测试收敛，未删除 UI 回归。
- `cargo test --locked --no-default-features -j 2 --no-fail-fast`：135 库 + 2 协议 + 92 集成，
  共 229 项通过；5 项保持 ignored。
- 默认及无默认特性严格 Clippy、Rust 格式检查与 `git diff --check` 通过。
- 固定真实 AnySeek `6614bbf` 上重跑 Node UI → Origence HTTP 全链路 smoke，通过。
- 同一真实引擎上运行原始 `tools/mcp_smoke.py`，host-forwarding 和 offline 两条完整路径通过，
  覆盖版本协商、schema、工具、受控错误、活跃撤销、EOF/重开；不是先前的内存诊断替代。
- `python3 -m unittest discover -s tools -p 'test_*.py' -v`：11 项通过。

本次对空参数 schema 仅将返回的可选 properties 缺省为空对象；仍拒绝字段缺失、
字段变化和 additionalProperties 放宽。新增 3 项单测保留这些断言。
图的内部读取辅助方法只在其调用者所属 local-storage 特性下编译，不使用 allow(dead_code)
压制检查，也不改变默认图查询行为。此前历史 FAIL 不被改写。

Windows、真实浏览器和生产/客户端验收边界与前节相同，仍未验证；新的 GitHub CI 结果
另见 PR，不将本地通过冒称远端 CI 已全部通过。

## 2026-11-17：UI 代码复核与 CI 去重（PR #77）

复核基线为 `bb0e6d9876ac1d5e5c303e55368e016ee1e0bf27`。
该基线的 [GitHub Actions #360](https://github.com/TheLudlows/Origence/actions/runs/44013075805)
已完成：`node-ui`、`fast-check`、`linux-native` 成功；`windows` 按既有 main-only 策略跳过。
以下修改及本地验证属于其后的工作树，精确提交和修改后的远端结果见 PR #77。

代码复核修正三处异步界面行为：凭据/路由取消后，仍在解码的响应不能再返回；
旧检索不能覆盖新查询；取消上下文预览后退出等待状态，并允许再次预览。
先用两个 API 回归复现解码期取消失效（均因未拒绝响应而失败），修正后运行：

- `cd ui && npm test`：15 项全部通过，包含 strict TypeScript 编译、两个解码期取消回归、
  乱序检索和取消后重新预览，以及原有 HTTP/页面合同。
- 将 `ui/dist/` 单独复制到临时目录，以该目录的 `server.js` 启动
  `tools/ui_smoke.py`，通过真实 Node → Origence → 固定 AnySeek `6614bbf` 链路。
  这验证集成 job 只需 UI 构建产物，无需安装 npm 依赖或再次编译 UI。
- 官方 `actionlint 1.7.7 .github/workflows/ci.yml`、`git diff --check` 通过。
  actionlint 二进制按官方发布的 SHA-256 校验；未增加项目依赖。

CI 调整基于上述 #360 日志，而非减少独立验收：

- 移除 Ubuntu 原生工具安装（约 7.5 秒，日志为 0 newly installed）、工具链版本重复断言，
  以及已被 `fast-check` 完整无默认特性测试覆盖的 `memory_identity` 子集（约 12.8 秒）。
- 共享 Rust debug/incremental 配置；四个 job 名称不变。保留默认/无默认特性的完整测试、
  严格 Clippy、依赖树检查、原始完整 MCP、真实后端合同、评估证据及 Windows 策略。
- 保留 `cargo build --locked -j 2`：测试启用 dev-dependency 的 Turso 特性，
  不能用测试产物替代正常服务构建。
- AnySeek 二进制使用精确源码、Rust 版本、Ubuntu/架构和构建配置的独立缓存键，
  不使用宽松回退键。#360 每次重编译夹具约 58.6 秒，另有约 6 秒工具链准备；
  缓存仅包含可执行文件，所有行为验收仍使用新建临时数据。缓存命中后的实测另见 PR。
- `node-ui` 上传一次编译的产物，`linux-native` 复用并新增真实 UI HTTP 合同门禁；
  原先该真实链路只有本地证据。未把 DOM 测试当作浏览器布局验收。

本次未更改 Rust 源码、schema 或 SQL；未为本次 TypeScript/工作流变更重复本地 Rust 全套。
远端工作流仍执行上述完整 Rust 检查。Windows、真实浏览器及生产验收边界保持前述记录。
## 2026-11-17：SQLite 全面替换与元数据精简

基线 main `01d4f82b20c986278b077e8660f9bbc0538e8d6c`，验证在 SQLite 替换工作树执行；
精确提交与远端结果由本次 PR head 标识。Linux、Rust 1.98.0、rusqlite 0.43.0，
bundled SQLite 3.54.1；真实 AnySeek 固定 `d813b915b7f12e7139ca316adc15699688493196`
（夹具使用其要求的 Rust 1.99.1）。所有行为验证使用新建临时库及测试凭据，无外部模型调用。

替换范围包括全部关系/队列适配器、Service/CLI/错误边界、测试和手工诊断、Cargo 锁文件、
CI、容器与当前文档。删除旧引擎模块和别名；历史证据与此前真实失败记录保持原样。
Cargo 生成的新锁文件从 482 个包变为 370 个：删除 116、加入 4，净减少 112；
原有保留包的版本未改变。rusqlite 关闭默认特性，仅启用 bundled；不增加 ORM、
异步数据库或第三方连接池。全特性的 production dependency tree 排除所有退休存储引擎。
另移除未使用的直接 `futures` 声明；它仍由 rmcp 传递引入。移除前后全部已解析包和
features 完全一致，最后的 `cargo check --all-features --all-targets -j 2` 通过。

元数据删除 `oc_versions.content_hash` 和 `oc_artifact_ledger.idempotency_key`，
同时移除调用方的冗余字段/参数及字符串辅助函数。内容摘要由所读不可变正文计算，
账本使用已有完整主键的 ON CONFLICT 幂等；外部冻结计划和 operation epoch 保持原义。
命令幂等、Run/Skill 快照摘要、授权、来源、版本、owner/index/ledger 的独立状态仍被验证。

已通过：

- `cargo clippy --locked --all-features --all-targets -j 2 -- -D warnings` 与
  `cargo clippy --locked --no-default-features --all-targets -j 2 -- -D warnings`。
  前者同时编译手工诊断目标；不将其诊断执行当作生产验收。
- `cargo test --locked -j 2 --no-fail-fast`：218 lib + 4 协议 + 202 local，
  **424 项通过**；8 项单独运行的真实后端合同仍在常规命令中 ignored。
- `cargo test --locked --no-default-features -j 2 --no-fail-fast`：138 lib + 2 协议 +
  92 local，**232 项通过**；5 项真实后端测试保持 ignored。
- `cargo build --locked -j 2`、fmt、`git diff --check`、actionlint 1.7.7、
  Cargo metadata 与全特性退休引擎依赖检查通过。正常服务二进制只包含新 SQLite 格式标记，
  Linux `ldd` 无动态 SQLite 或 libgomp 依赖。
- `npm --prefix ui test`：15 项通过；Python tools 11 项、eval adapter 42 项通过。
- 在上述正常服务二进制及固定真实 AnySeek 上分别运行 `tools/smoke.py`、
  `tools/ui_smoke.py`、原始完整 `tools/mcp_smoke.py`，HTTP、UI 与
  host-forwarding/offline MCP 两路径通过。
- `tools/anyseek_smoke.py --cargo-tests`：**8 项真实引擎合同通过**，并通过其后
  HTTP/stdio MCP、引用、版本更新、撤销、重开及 Run 诊断关联/重试/持久化检查。
- `evals/run.py`：24 个 keyword 用例，errors=0、resolve_errors=0；document recall/MRR/NDCG
  均约 0.63636。此合成工程检查不证明模型或真实 Agent 任务收益。

新回归验证每条连接的 WAL、FULL、外键与 busy timeout、五租约上限、真实文件上的
取消/FIFO 回滚、RETURNING 排空、错误后拒绝继续提交、读快照、跨池释放、宿主锁生命周期，
以及直接 SQLite integrity/foreign-key 检查、元数据列消失、中文原始字节摘要与同版本重开。
只读测试分别覆盖非空已提交 WAL（必须可读）和 checkpoint 后带中文/空格/URI 特殊字符
的路径（不创建 sidecar）；没有用 immutable 忽略待恢复的 WAL。

早期回归暴露旧引擎假设：SQLite 将大 JSON 整数转换为 REAL、每连接有独立 DDL 缓存，
SHM read mark 也会被只读访问更新。测试改以 SQLite 原生结果为 oracle，保留无效身份、
解码顺序、授权和证据预算断言；没有为退休引擎添加兼容分支。损坏 schema 夹具重开其
有意改变的 DDL；活跃库比较数据库和 WAL，不将 SHM 的瞬时协调位当作持久业务字节。

手工 SQL 审视：两个元数据列及相应绑定/读取被移除，版本摘要在同一授权读事务中计算；
没有 JOIN、跨表子查询、额外业务提交或事务内模型/文件/AnySeek IO。数据库 IO 在专属
blocking 连接 FIFO 中；取消不硬停 SQL，已发出 COMMIT 的未知结果仍需按原幂等键核对。
只面向新库，不迁移、重写或自动转换既有文件；旧格式在可写打开之前只读拒绝。

本次 CI 将 Windows 检查扩展至 PR，远端结果另见 PR，不将 Linux 结果外推到 Windows。
标准 Docker 构建的首次尝试在下载 registry/config.json 时因本环境自签名 CA 链失败；
同一 Dockerfile 仅用临时构建期 CA secret 补充受信链后继续构建，未关闭 TLS 校验。
容器最终结果另见 PR。浏览器布局、真实模型/双客户端任务及生产性能不属于本次验收。

## 2026-11-17：核心库无元数据库与按需访问（PR #81）

在 SQLite 替换基线 `01c0d4c` 上同步 main `593e8fa`，保留 #80 的 Run 来源界面修正。
以下为本轮工作树结果，精确提交和新的 Windows/Linux CI 由 PR head/运行链接标识；
不把上一轮 #372 的成功或容器镜像外推为本轮结果。

本轮减少实际依赖和访问：

- `rusqlite` / `fs2` 只由可选 `sqlite` feature 启用。关闭默认特性的核心库不包含 SQLite
  实现或错误类型；完整宿主 `local-storage` 自动启用 SQLite，单独 authority 显式启用它。
- 分离始终可运行的 Blob/PDF 核心集成测试，PDF 字节夹具由核心与宿主共用；
  原有测试没有删除或同时重复执行。手工诊断按其实际调用者依赖 `sqlite`。
- 服务入口复用同一事务中的身份读取完成权限判断；提交仍重新检查权限。关键词候选与
  入口授权共用快照，外部 IO 前关闭它；向量/混合模式保留模型前后的独立授权快照。
- 空 read set、关联、空摘要查询不准备无关表；Learning 缺失或前置条件已否定、父任务
  已取消时停止无关查询。必需数据与非空证据的失败仍拒绝操作，完整 schema 在开库和
  显式健康检查执行。更新的是空操作的消费边界，没有压制必需查询的错误。
- 纯向量请求不调用词法流程；其他查询的分词在 blocking 池、事务外执行。

Linux Rust 1.98.0 已通过：

| 配置 / 命令 | 结果 |
| --- | --- |
| `cargo test --locked --no-default-features -j 2 --no-fail-fast` | 71 lib + 2 协议 + 14 core = **87 项**；5 项真实引擎检查按原设置 ignored |
| `cargo test --locked --no-default-features --features sqlite -j 2 --no-fail-fast` | 138 lib + 2 协议 + 14 core + 78 local = **232 项**；5 项 ignored |
| `cargo test --locked -j 2 --no-fail-fast` | 221 lib + 4 协议 + 14 core + 188 local = **427 项**；8 项 ignored |
| 三种配置 all-targets Clippy（完整配置含 all-features） | warnings denied，全部通过 |
| 正常服务 build、fmt、diff、actionlint 1.7.7、Cargo metadata | 通过 |
| `cargo tree --locked --no-default-features --edges normal,build --prefix none` | 无 rusqlite、libsqlite3-sys、fs2；CI 增加相同门禁 |
| Node UI | 15 项通过，包含合入 #80 后的来源区分断言 |

新增资源回归使用各测试库独立、仅编入单测的计数，不记录生产元数据，不使用耗时阈值：
空读取集合在没有业务表的库上产生 **0 次客户端 driver 调用**；真正请求证据仍报存储错误。
关键词空语料请求只需 **3 个授权读事务**（此前 4 个），client driver 调用上限 20；
此路径无需索引/Summary 表或可访问的 AnySeek，但显式 `check` 仍拒绝不完整 schema。
事务入口只需 BEGIN 和 key/workspace 两次读取（3 次 driver 调用），没有重复身份查询；
同事务撤销自身 key 后提交被拒绝并回滚，外部撤销后旧授权对象也不能开启新事务。

固定真实 AnySeek `d813b915` 上，正常服务二进制通过 HTTP、Node UI、完整 MCP
host-forwarding/offline smoke；另跑 8 项真实后端合同及其 HTTP/stdio、撤销、重开与
Run 诊断持久化验收，通过。全部新建临时数据，不调用外部模型。

手工 SQL 复核：非空查询的参数化单表 SQL 保持不变；关联仍在同一适配器事务中完成。
仅减少空批次、已确定结果的分支和入口重复授权读取，不增加 JOIN、额外提交、
跨请求权限缓存、事务内模型/文件/AnySeek IO 或业务元数据。DDL/格式未改变。
本轮未重复容器 release 构建；既有 SQLite 容器互操作证据按原提交保留。远端结果见 PR。

## 2026-11-17 · PR #83 与合并后的 SQLite #81 同步。

将 main `f62168b4cbedfbe6a3a97dbb3161f9e6375fb2df` 合并到现有的 #83 head `537fdbd982740c1283f3ef0e01dc47ef6a651347` 中，无需重写历史记录。协调了 Run 存储与 SqliteTx/sqlite_db/sqlite_err 的关系，并更新了测试中的旧驱动路径。客户端事件和服务器准备的事件都保留了反向投影插入操作。仅针对新模式的准入、首次引用覆盖以及当前逻辑键/来源保护保持不变。

将范围较窄的诊断功能提升为现有目录的回归功能：注入的投影插入失败会导致客户端事件和服务器准备的事件回滚，但重新尝试相同的服务器事件 ID 后，仍然可以成功获得精确的 v2 关联。撤销独立的 v1 后，该 v2 关联仍然可见。这证明了普通的事务处理方式，而不是由于断电导致的持久性问题。

在实际同步的工作树上进行测试，操作系统为 Linux / Rust 1.98.0 / Node 24.22.1：

- `cargo test --locked --test local asset_run_references_are_exact_bounded_private_and_withdrawal_gated`：通过 1 次，过滤 189 次（修复了版本问题、其他管理员/密钥/工作区隔离、轮换、分页/限制、权威证明重新检查、重新开放、撤销、客户端/准备性投影回滚以及成功的重试）。
- `cargo test --locked --test local workspace_schema_rejection`：通过 5 次，过滤 185 次。
- `cargo test --locked --no-default-features --features sqlite --test local workspace_schema_rejection`：通过 5 次，过滤 74 次；包括缺失的反向表和旧布局的拒绝情况，但没有修复。这些集成测试使用了现有的协议对等性，并不是真正的引擎排名验收测试。
- `cargo build --locked`：通过。
- `cargo clippy --locked --all-targets -- -D warnings`：通过。
- `cargo clippy --locked --no-default-features --features sqlite --all-targets -- -D warnings`: 已通过。
- `cargo clippy --locked --no-default-features --all-targets -- -D warnings`: 已通过。
- `cargo fmt --all -- --check`, `git diff --check`: 已通过。
- `npm --prefix ui run check`; `npm --prefix ui test`: 已通过，共进行了16次UI测试。

真实的AnySeek密钥为`d813b915b7f12e7139ca316adc15699688493196`。禁用模型，使用新的临时v4数据，使用一次性密钥，重新构建同步的Origence二进制文件。

- `python3 tools/anyseek_smoke.py --anyseek-binary "$ANYSEEK_BINARY" --run python3 tools/mcp_smoke.py --binary "$ORIGENCE_BINARY"`: 同时通过了主机转发和离线MCP（协议/模式/工具，安全错误，有效/无效/撤销的凭证，EOF和重新打开）。
- 使用相同的AnySeek启动器重新使用了真实的Chromium测试环境。Chromium 156.0.8078.79通过了运行->修复v1->发布v2->记录关联->再次运行；v2和另一个相同工作空间的管理员无法枚举v1拥有的关联。浏览器源代码撤回，关联刷新，过时的引用重新点击，URL重新加载和运行重新打开都会拒绝旧的内容；服务器准备失败仍然被服务器观察到/未准备好。没有路由拦截，生产数据，付费模型，截图或凭证被添加到这个提交中。

Windows和完整的合并CI没有在本地运行。GitHub的结果必须在新的推送的HEAD上进行检查；旧的单独PR绿色运行，以及之前的临时组合树并不能证明这个新的HEAD通过了远程CI。没有完整的
#76/native Claude Code/Codex任务或生产验收被声称。

## 2026-11-17 · Windows原生开发启动器（本地）

独立的分支基于主 `c70a1aaa0b3cb75872109406dc17b1b461d1f771` 分支（包含 SQLite #81 和反向引用 #83）；没有更早的特性分支被包含进来。`tools/start-dev.ps1` 针对的是 PowerShell 7.4 及以上版本，并且需要预先构建好的本地可执行文件。该脚本要求已经预先配置好了数据目录、普通的租户密钥和收集机制；不需要进行启动配置、迁移、目录创建、覆盖、远程写入、秘密参数或持久性日志等操作。仅限 Loopback 模型使用。AnySeek 可以读取授权的收集元数据；Origence 自己的完整后端准入和 /health/ready 机制可以处理可选的 UI。启动/HTTP/grace 等待时间是有限的。只有被拥有的进程会被停止；不会通过进程名/端口来终止进程。

命令和结果：

- PowerShell 7.4.6 的 Linux 解析器检查通过，检查目标为 start-dev.ps1。pwsh 首次启动时无法在只读主目录内创建默认缓存。验证使用临时的 XDG_CACHE_HOME、XDG_CONFIG_HOME 和 XDG_DATA_HOME。
- `ORIGENCE_TEST_PWSH=/path/to/pwsh python3 -m unittest discover -s tools -p test_start_dev.py -v`：在 Linux pwsh 上通过了 7 个测试用例。假的 HTTP 子进程用于验证 API/UI 的顺序、提前退出、未准备好的超时、认证拒绝、重定向拒绝、缺少数据拒绝、占用端口不干扰、拥有的进程清理、参数路径分隔、凭据分离以及故意隐藏秘密的子输出。这些都是进程/HTTP 的测试夹具，而不是真实的后端或 Windows 的结果。
- `python3 -m unittest discover -s tools -p 'test_*.py'`：通过了 11 个测试用例，其中 7 个是在没有使用 ORIGENCE_TEST_PWSH 的情况下进行的。没有更改 CI 范围/配置。
- `cargo build --locked`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo fmt --all -- --check`, `git diff --check`：在 Rust 1.98.0 环境下通过了测试。
- `npm ci --ignore-scripts --prefix ui` (一次性使用缓存), `npm --prefix ui run build`: 使用 Node 24.22.1 执行。

实际的本地验证是在 Linux 上使用 pwsh 7.4.6 进行的。实际的 AnySeek 构建是在 `d813b915b7f12e7139ca316adc15699688493196` 中完成的。原始代码是从这个工作树重建的，而构建的 Node UI 也是从这个工作树重建的。一个单独的测试环境专门创建了一个临时的租户、普通密钥/集合和离线工作区，然后停止了 AnySeek 的启动过程，接着调用了未修改的启动器，并使用了包含空格的路径。两次都检查了所有准备就绪的条件，认证了 /v1/whoami，保持相同的工作区，UI 返回了 HTTP 200 响应，组信号中断关闭了程序，没有发出强制关闭的警告，关闭了端口并保留了 context.db 文件。第二次启动时使用了第一次的数据。捕获的父输出被检查了，以确保不包含 master secret、master key、ordinary key 或 workspace token。没有使用任何生产数据、付费模型/提供商调用、Windows 仿真或 WSL。本地真实服务环境是外部仓库之外的；可复现的手动设置/命令和 Windows 检查清单保存在 WINDOWS-DEV.md 文件中。

验证发现并修复了一个 PowerShell 中的不区分大小写的变量冲突问题，该问题导致组件显示名称被环境变量名称替代了。实际的启动环境最初还创建了一个空的 AnySeek 目录：固定的引擎将这一行为解释为恢复操作并退出。文档现在使用了一个不存在的路径来进行第一次初始化，而启动器则需要一个已初始化的非空目录。没有添加自动修复功能。

未执行原生 Windows/MSVC/Windows Terminal Ctrl+C、Windows 就绪阶段中断或进程复用竞态、生产恢复或断电测试。共享控制台 Ctrl+C 尚待实测，当前按尽力交付处理。信号无法送达或宽限期超时时，终止所拥有的进程明确属于强制停止。关闭或杀死父终端可能绕过 finally 并留下子进程。启动器不作为生产服务监管器。未发起远程 PR、推送或部署。

## 2026-11-17 — #87 最小 MCP Run 宿主适配器（仅本地）

基线和只读核对的最新 main 均为 `293e2bf6af3b180d43c8050731047b552ac07519`。独立分支 `p0/mcp-host-adapter`，工作树 `/workspace/origence-mcp`。阅读了仓库 AGENTS.md、当前状态和设计、Run 契约及客户端/API 实现。仓库内无 `.agents/skills`，工作区 `.agents` 为空。接口和双宿主观察范围冻结于[宿主契约示例](https://github.com/TheLudlows/Origence/blob/377a02663b9306f1198a06cb9a332d7ec4dedcee/examples/run-host-contract.zh-CN.md)。

四个 MCP 工具用有类型的 HostClient 方法调用现有 Run HTTP 路由。共享 DTO、Run 存储、认证、SQL、导航、CI 和 STATUS 均未改动。手动审查执行输入确认未新增 SQL 或存储调用。权威、来源、版本和重放决策仍通过现有 HTTP 链路。嵌入式本地 MCP 明确拒绝这些新 Run 操作并要求提供服务地址，已验证文档所述的远端 CLI/MCP 路径。

Linux，Rust `1.98.0 (88d9e12ae 2026-08-18)`，rmcp `1.8.0`。禁用模型，使用独立的新建临时 SQLite 库、合成数据与 loopback AnySeek 协议夹具：

- `cargo fmt --all -- --check`：通过。
- `cargo clippy --all-targets --all-features -- -D warnings`：通过。
- `cargo test --test local mcp_runs -- --nocapture`：1 项通过。
- `cargo test --test local foundation_http -- --nocapture`：1 项通过。
- `cargo test --test local retrieval_diagnostics -- --nocapture`：2 项通过。
- `git diff --check`：通过。

新用例启动两个真实 Origence stdio 进程，核对工具列表、同一逻辑 Key 归档与轮次读回、独立 Run ID、其他 writer 或管理员被拒、未变请求重试与载荷变更冲突、全部七种既有报告、明确未知状态、拒绝伪造服务端事件、HTTP 准备成功/重放/失败、来源撤回、凭据轮换，以及已打开 MCP 连接感知新凭据撤销。首次失败来自夹具错误，轮换后撤销了旧的凭据 ID。修正为撤销返回的新凭据 ID，未改变服务端 Key 语义。最终复跑通过。

合成协议对端不能作为 Claude Code 或 Codex 任务证据。此环境没有安装 Claude Code，未调用真实宿主或模型任务。真实双宿主、冻结版本的任务观察、原生 Windows 和企业任务结果仍未验收。未使用生产凭据或数据、付费模型，也未执行迁移、推送、提 PR、更新 Issue、合入或部署。

### #87 发布跟进 — 显式 HTTP 反馈与 Improve 以及 MCP 校验

延续本地实现 `3877322753ff8bd2b921f5fe1a43e6a33352b108`。已阅读 #87 和 #89。四个 Run 工具不替代显式轮次归档、会话或证据反馈、Improve，也未增加独立核验。[可执行的合成 HTTP 命令](https://github.com/TheLudlows/Origence/blob/377a02663b9306f1198a06cb9a332d7ec4dedcee/examples/run-host-contract.zh-CN.md#通过既有-http-显式归档--反馈--improve)使用同一逻辑 Key 会话，保留显式同意 Improve。Run 反馈仍属于报告，有用反馈不代表任务成功经独立验证。服务 API、持久化、通用 DTO、CI、导航和 STATUS 均未改动。

新协议覆盖 MCP 归档 → HostClient HTTP 反馈 → 读回，反馈幂等和载荷变更冲突，其他 writer 或管理员被拒，以及禁用模型时显式 Improve 返回不可用且不产生已接受的改进。现有 20 个本地合成模型 Learning 回归覆盖 Improve 的 HTTP 接受、处理、精确引用、恢复及来源撤回。未调用真实供应商或付费模型。

将原来的精确七工具检查更新为精确十一工具契约，包括必填字段及嵌套上下文模式。适配器模式明确将 Report 定义为对象，仍按现有严格 Run DTO 解码。第一次完整冒烟发现另一处旧假设，撤销后的调用默认用检索 `{query}` 参数。现在用每个 Run 工具的合法参数验证同样严格的未认证错误，未放宽错误断言。

最终本地结果（Linux，Origence 所声明的 Rust 1.98.0）：

- `cargo test --test local mcp_runs -- --nocapture`：1 项通过。
- `cargo test --test local local_host_api_cli_mcp_models_and_recovery -- --nocapture`：1 项通过。
- `cargo test --test local learning_loop -- --nocapture`：20 项通过（本地合成模型夹具）。
- `cargo clippy --all-targets --all-features -- -D warnings`：通过。
- `cargo build --locked`、`cargo fmt --all -- --check`、`git diff --check`：通过。
- `PYTHONPATH=tools python3 -m unittest discover -s tools -p test_mcp_schema.py`：3 项通过。
- 真实 stdio 十一工具模式检查通过，使用临时合成认证桩。
- `python3 tools/anyseek_smoke.py --anyseek-binary /workspace/anyseek-fixture/target/debug/anyseek_server --run python3 tools/mcp_smoke.py --binary target/debug/origence`：宿主转发、离线模式、全部协议协商、精确模式和工具列表、脱敏错误、存量连接凭据撤销、EOF 与重开均通过。

冒烟使用干净检出的 CI 固定 AnySeek 真实源码 `6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a`，以 Rust 1.99.1 和 `--locked --no-default-features --bin anyseek_server -j 2` 重新构建。二进制 SHA256 为 `8e9eb15edd86fb38b4a837476ed219bc6c7bc85a89d9f7460bb4c18316a57beb`。保留上游构建警告。数据库、集合、内容与凭据均为一次性合成夹具。覆盖实际服务和协议，真实 Claude Code/Codex 任务及独立业务结果另需验收。

发布前立即确认远端 main 仍为 `293e2bf6af3b180d43c8050731047b552ac07519`，没有与本分支匹配的 PR。不需要 rebase 或强制推送。用户当时已授权正常推送并开独立草稿 PR（Refs #87），前面的仅本地记录仍作为历史保留。发布的精确 HEAD 及 CI 状态记录于 PR 和交接说明。真实双宿主、版本冻结任务及 Windows 仍未验收。该次跟进未授权更新 Issue、合入或部署。

## 2026-11-17 — #89 Run 外部核验记录（本地 P0 切片）

- 已 fetch 核实 main/base：`293e2bf6af3b180d43c8050731047b552ac07519`。
  实现与下列测试对应提交：`5965f50848a17a6206c91110ffee8d2636efd32c`；
  独立分支 `p0/run-verification`，工作树 `/workspace/Origence-run-verification`。
- 合同见 [run-verification](contracts/run-verification.zh-CN.md)。仅 owner 转录外部结论，
  不将 `reporter=user/test`、外部核验者标签、自报成功或 prepared 状态解释为认证角色/平台验真。
  前缀摘要、记录凭据、服务端时间、声称核验者/时间、结论、依据序号/摘要和可撤销状态分别保存。
  版本未知不填 latest；核验者角色不授予 Run 正文权。MCP/接入工具接口未改变。
- 环境：Linux，Rust `1.98.0 (88d9e12ae 2026-08-18)`，Node `v24.22.1`。
  `CARGO_HOME=/workspace/.cargo RUSTUP_HOME=/workspace/.rustup CARGO_TARGET_DIR=/workspace/target-run-verification`。
  只使用 tempdir 新库、合成文本/身份、Models::disabled 和 loopback AnySeek 协议夹具；无生产凭据、真实任务或付费模型调用。
- `cargo test --lib run --features sqlite`：8 passed。含严格 DTO 拒绝角色伪造、
  准确前缀冲突、失败结论与自报成功共存、未知/确切声明版本、重试/冲突、撤销、分页、
  同 schema 重开、跨管理员 Key 拒绝和凭据撤销后读写/重放拒绝。
- `cargo test --test local run_verification --features sqlite`：2 passed。
  公共 Service + HTTP 验证 prepared 资产 v2、自报成功、owner 转录失败、实际 Skill 使用版本未知；
  后续 Run append 不改变核验前缀；来源撤回阻断核验读取、重放和撤销调用。
  精确 schema 缺表拒绝且原数据库文件字节未变，不迁移、不回填。
- `npm --prefix ui test`：17 passed（含 tsc/build）。验证独立核验显示、撤销、未知版本、
  不可信文字不生成 HTML、刷新失败清除旧核验内容及恢复、精确 GET relay 凭据转发。
  relay 仅新增 `/v1/runs/{UUID}/verifications` GET 白名单；未改共享导航、通用 DTO、CI 或 STATUS。
- `cargo fmt --check` 与 `git diff --check`：通过。
- `cargo clippy --all-targets --all-features -- -D warnings`：通过；首轮发现新 DTO 中一处
  `collapsible_if`，已按建议合并等价条件并在最终实现提交重新验证。
- SQL 人工检查：核验模块所有 SELECT/COUNT/INSERT/UPDATE、测试建库与撤权语句均为单表；
  无 JOIN、逗号 FROM、跨表子查询或 CTE。关联前缀/来源/逻辑 owner 在原授权事务内复核，
  提交前沿用实时权限复核；无外部 IO 或中间提交。
- 未验收：Windows 行为、真实浏览器/无障碍、双客户端与企业任务、真实模型效果、独立核验者签认。
  当前 UI 只读展示/刷新；写入与撤销通过独立 HTTP/Service API。此切片不代表 #89 全部通过，
  也不提供 tracing/成本/生产告警。需接入与试点方按独立合同对接；联合合同确认后再安排发布。
- 本路仅本地提交，未推送、未开 PR、未更新 Issue、未合入、未部署。

## 2026-11-17 — #89 草稿发布前定向复验

- 续接本地 `87b284c8fa3b9c324db2aa039af69a026b2c1dd5`；重新 fetch 后 main 仍为
  `293e2bf6af3b180d43c8050731047b552ac07519`。本轮测试/合同提交：
  `ddca4c52b3d71b2650f0ad13ce1e613089a42858`。
- 对照 #87 已发布 Issue 的采集合同：显式归档/Run prepare 与核验分离，`src/run.rs`、
  MCP 接入接口没有本路变更；未发现 #87 可供联合运行的公开实现 PR，故不声明联合验收。
  本路只对应 PRD 的“Run 所有者记录外部签认依据”，不生成独立签认、平台核验通过状态或
  业务通过率。用户不能用 owner 转录将自己提升为认证核验者；#89 不关闭。
- 再跑 `cargo test --lib run --features sqlite`：8 passed；
  `cargo test --test local run_verification --features sqlite`：2 passed。
  加强真实 Service/HTTP readback 断言：prepared、自报 success、转录 failed、
  `platform_verification:not_performed`、`verifier_authentication:unverified_claim` 分离；
  非 owner reviewer 无权撤销，来源撤回后核验与 Run 正文均返回 NotFound/Forbidden。
- `npm --prefix ui test`：17 passed；`cargo fmt --check`、`git diff --check`、
  `cargo clippy --all-targets --all-features -- -D warnings` 均通过。
- Chromium `156.0.8078.79`：`npm --prefix ui run build` 后运行
  `node ui/scripts/check-run-verification-browser.mjs` 通过。真实 Chromium DOM、已构建 UI
  和 relay，合成 HTTP 响应；覆盖准备/上报/外部三种结论分别显示、未知使用版本、撤销、
  不可信文字转义、来源不可用后刷新清除旧核验内容，以及另一 Key 拒绝后的正文/核验不显示。
  该浏览器夹具不替代上述真实 SQLite/Service 授权验证，也不代表真实双客户端/生产任务验收。
- schema 差异仅新增 `oc_run_verifications`，沿用精确 fresh-only admission；本轮再次通过
  缺表拒绝且数据库字节不变测试。应用 SQL 仍单表，跨表关联与授权/来源复核留在原事务。
- 允许正常推送本分支并创建针对 main 的草稿 PR（Refs #89）。不改 Issue、不合入、不部署。
  Windows、完整无障碍、真实双客户端/业务任务和外部独立签认仍未验收。

## 2026-11-17：#88 Learning 来源专项补验（草稿 #94）

`a709dfe2702efcb223d7765fc9ae0b7a71a838c9` 只增加确定性测试：同空间另一 writer
经真实 CLI/HTTP 选择已发布 Learning 精确 v1，私有支持读取拒绝；撤回原归档支持后，
待发布候选与已发布包均返回 NOT_FOUND，清理仍 pending。21 项 Learning 回归、
原 Run CLI 回归及格式/Clippy 通过。详见 [#88 追加记录](https://github.com/TheLudlows/Origence/blob/a56246406a0688f646a45a85cc2954fb14a8d28a/docs/validation/issue-88-skill.md#learning-source-follow-up-2026-11-17-draft-pr-94)。
未变更产品代码，不代表真实客户端或业务验收。

## 2026-11-18 — #93/#94 之后的 #95 联合整合

将 main `a56246406a0688f646a45a85cc2954fb14a8d28a` 正常合入原 #95 `dfbaade8eb8848d6085cf5b9f61f986f2c8b9428`。冲突仅发生于此验证历史，保留两份记录。模块和 UI 测试的自动合并保留来源、精确前缀、逻辑 Key 和仅新建库的模式契约，无需改动实现。Linux Rust 1.98.0 下格式与 diff 检查、`cargo test --locked --lib run_verification`（2 项）、`cargo test --locked --test local run_verification`（2 项）、`cargo test --locked --test local workspace_schema_rejection`（6 项）及 `cargo clippy --locked --all-targets --all-features -- -D warnings` 均通过。Node UI 构建和测试通过 19 项。所有数据库夹具均为新建临时库，未转换旧库。未使用外部模型或生产资料。合入前仍需新精确 HEAD 的 CI，完整试点仍为 NOT_RUN。

## 2026-11-18 — #93–#95 之后的 #96 联合整合

将 main `e78b6ba5f3d6fcb4730789981a092c85cdc4c12a` 正常合入原 #96 `07ddb1640c652bdd82c8ba168fe86bac9563cfa9`。冲突仅发生于此验证历史，保留全部记录。解决冲突未改变 MCP/HTTP、存储、DTO 或 CI 行为。Linux Rust 1.98.0 下格式和 diff 检查、`cargo test --locked --test local mcp_runs::`（1 项）、`cargo test --locked --test local foundation_http::`（2 项）、全特性全目标严格 Clippy、`cargo build --locked --bins` 均通过。`PYTHONPATH=tools python3 -m unittest discover -s tools -p test_mcp_schema.py` 通过 3 项。数据库和协议或模型夹具均为新建合成实例。真实原生客户端或业务结果需另行验收。合入前新精确 HEAD 的 CI 必须通过，最终实际 main 需独立复测。

## 2026-11-18 — #76 路由焦点与编辑对话框名称（本地）

基于 main `48cfa7c643b8c077ad33c55981def51979afde05`。切页时将焦点放在新主区域，
无效地址或版本则聚焦错误内容，目标不进入 Tab 顺序。焦点在页面替换时移动一次，后续
请求完成后保留用户已经选中的控件。共享编辑与提取对话框由现有标题提供可访问名称，
关闭行为沿用原生 dialog。界面布局、路由结构和 API 保持原行为。

- Linux、Node 24.22.1。 `npm --prefix ui run check` 与 `npm --prefix ui test`
  通过，19 项。复用页面 DOM 流程断言主区域焦点与对话框的标题关联。
- Chromium 156.0.8078.79。使用已构建的 UI、真实 Node 转发及 loopback 合成 HTTP
  响应。1024px 和 320px 均通过键盘切页、重复导航、浏览器前进后退、无效路径、
  延迟目录响应保留输入焦点和文本、编辑及提取对话框在可访问性树中的名称、
  Escape 和关闭按钮返回原控件，以及对话框打开时无整页横向溢出。
  浏览器回归脚本 `ui/scripts/check-navigation-focus-browser.cjs` 单独运行，使用
  Node 24、Playwright 1.62.1 和 Chromium。从仓库根目录执行以下命令，按本机调整
  Chromium 路径。Playwright 装在临时目录。

  ```sh
  browser_deps=$(mktemp -d)
  npm install --prefix "$browser_deps" --ignore-scripts playwright@1.62.1
  npm --prefix ui ci --ignore-scripts
  npm --prefix ui run build
  NODE_PATH="$browser_deps/node_modules" CHROMIUM=/usr/bin/chromium \
    node ui/scripts/check-navigation-focus-browser.cjs
  ```
- `node ui/scripts/check-run-verification-browser.mjs` 通过。
  `cargo fmt --all -- --check`、
  `cargo clippy --locked --all-targets --all-features -- -D warnings` 和
  `git diff --check` 通过。

本轮范围限于上述 UI 回归。屏幕阅读器、实体触屏、其他浏览器、完整 #76 及真实产品
客户端任务仍待验收。记录和实现均为本地提交。

## 2026-11-18 — #76 私有 Run 的固定版本 PDF 页内定位

- 最新 main 核对为 `48cfa7c643b8c077ad33c55981def51979afde05`。独立本地
  分支 `fix/issue76-pdf-page`。本地对象库未找到候选 `56989af`，未将其当作交付依据。
  查阅仓库 AGENTS.md 和来源/Run 合同，仓库及工作区无适用的 `.agents/skills`。
- Linux x86_64，Rust/Cargo 1.98.0、Node 24.22.1、Chromium 156.0.8078.79。
  测试只使用合成 PDF、新临时 SQLite、动态 loopback 端口和 AnySeek 协议夹具，
  模型禁用。Codex/Claude Code 产品客户端测试保持暂停。
- `cargo test --locked --offline --test local run_pdf_source`：1 passed。
  通过已授权原件与发布片段哈希验证 v1 第 2 页，在 v2 发布后仍返回 v1 原件字节；
  相同文本重复时返回页码和无 span，原件仍可授权打开。跨 Key、reader、无关证据 ID、
  请求指定版本、来源撤回后的重复获取均按合同拒绝。覆盖公共 Service、上传/发布/搜索
  管道和真实 HTTP 请求。
- `cargo test --locked --offline --lib pdf_page_span`：1 passed。覆盖 UTF-8 多字节边界、
  片段哈希、未知解析器、重复匹配和纯栅格页无高亮。首轮非 ASCII 夹具未声明字库编码，
  修正夹具 WinAnsi 编码后复跑通过。现有
  `cargo test --locked --offline --no-default-features --test core pdf_`：9 passed，
  含多语言、分页、损坏、操作符截断、文件/页数/总文本限制和拒绝部分发布。
- `npm --prefix ui test`：19 passed。随后从仓库根目录执行
  `node ui/scripts/check-run-pdf-browser.mjs`：通过。真实 Chromium 和构建后的 UI/relay
  使用合成 HTTP 响应，验证 v1 页内文本 mark、原件字节、第 2 页和第 3 页的实际新标签
  Blob URL、回退不高亮以及撤回后拒绝新开；没有回退到 asset 最新版或裸文件 URL。
  首轮浏览器行为断言通过后有配置目录清理竞争，改用正常关闭并重试清理后整条通过。
  `node ui/scripts/check-run-verification-browser.mjs`：既有 Run 核验浏览器回归通过。
- `cargo fmt --all -- --check`、`cargo clippy --locked --offline --all-targets --all-features -- -D warnings`
  与 `git diff --check` 通过。复用已有单表存储查询，未新增 SQL、依赖、权限、schema 或迁移。
  撤回后的新响应要求重新获得权限和来源检查，已经打开的原件遵循现有下载语义。
- 局限：高亮位于核对后的页内提取文本，浏览器原件在对应页打开。未加坐标覆盖或 OCR。
  浏览器与真实 HTTP 后端分别验证，Windows 和完整 #76 验收未跑。本切片仅在独立分支
  本地提交，未推送、未发 PR。

### #76 PDF 真实服务与 Chromium 联验

同步 main `8cdf88f709d708b75689768e6caada45fde56155` 后，在
`47b73234de9d57bb3b996b1a244421a06276e4f2` 复验。原 PDF 提交
`a95b931642372211575f7a11c57668208ffe43c1` 至该合并提交的 Rust、Cargo、
测试工具和 CI 无差异，UI 则重新构建以覆盖主干 #98 的页面变化。以下补记仅改变验证文档。

真实 AnySeek 使用 CI 固定源码提交 `6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a`，
Rust 1.99.1 从源构建。AnySeek 二进制 SHA256
`ef581925d9afa44ce7be3694144ef010354925304e63ca737fc7b33d1687cc3a`，
Origence 1.98.0 工具链编译的测试二进制 SHA256
`e05e5f930d94bd003fa337d0ba8fe01c24375f504d8e61810496ce6eaf678f52`。
两者在联验前后分别校验一致。使用 Node 24.22.1、Chromium 156.0.8078.79、
动态 loopback 端口及临时合成数据，模型关闭。

- 同一 Run `a1d2cca4-f58b-4bac-a378-cf036fa218db` 在真实 AnySeek 上固定 v1
  引用，再发布 v2。正常工作空间登录后，构建的 UI 经 relay 从真实纳入授权的 HTTP
  接口读取 v1 第 2 页，页面提取文本高亮 `NeedleUnique historical fixed PDF page`。
  浏览器收到的原件在原生查看器打开第 2/2 页，SHA256 为
  `0604486708bf7f3959dcdd53b5af8d4817b32cd1b738beb06d9fb8461bc69fc7`，
  与 v1 字节相符。原生 PDF 页面无像素覆盖层。
- 重复片段回退到页 1 与授权原件，文本无高亮。纯栅格 PDF 按现有规则拒绝发布，
  其原件沿用已有授权下载。缺证据 ID 为 404，reader 读原件为 403，另一 admin
  读取私有 Run/来源为 404。
- 撤回 v1 时浏览器保留旧按钮。再次点击收到真实 404 后移除按钮和高亮，
  v2 仍为当前版本。联验保留了浏览器原件哈希、原生查看器截图和 HTTP 状态记录。
- 本地格式、Clippy、PDF 单元 1 项、Service/HTTP 1 项、无默认特性的 PDF 核心
  9 项及 UI 19 项均通过。合成 Chromium 回归和上述真实服务联验均通过。

## 2026-11-18 — #76 Run 创建量与趋势（本地）

基于 main `3c66b5b06fbf40cc22641b373f892da1b617aff0`。总览以一个服务端
截止时间和一个授权读快照计算当前逻辑 key 的创建记录。UTC 半开滚动窗口返回
24 个一小时桶或 7 个 24 小时桶，空桶为 0。Run 目录仍按 UUID 分页。重复创建
请求及证据撤回不改变创建计数，业务结果无法从创建记录推断。

SQLite 新增单个 tenant/workspace/owner/created_at 覆盖索引。使用现有精确
schema admission，缺索引的旧目录在写入前拒绝，不建索引、不迁移。测试中的
实际 EXPLAIN 为 `SEARCH oc_runs USING COVERING INDEX oc_runs_owner_created_at
(tenant_id=? AND workspace_id=? AND owner_key_id=? AND created_at>? AND created_at<?)`。
每个桶执行一个单表标量计数，最多 24 个互不重叠的范围查询，不提取 Run 或事件正文。

- Linux / Rust 1.98.0。 `cargo test --locked --no-fail-fast` 通过，450 项通过、
  8 项默认忽略的引擎专项未计入。 `cargo test --locked --test local run_creation_ -- --nocapture`
  复跑覆盖查询计划、固定时刻的桶边界与总和、幂等、跨 scope/逻辑 key、读权限、轮换、
  无效窗口与范围参数、超过首屏和空计数。现有 Run 核验/证据撤回测试另确认详情拒绝而
  该 Run 仍保留在目录和创建量中。
- `cargo fmt --all -- --check` 及默认全特性、authority-only、core-only 的
  `cargo clippy --locked --all-targets -- -D warnings` 均通过。authority-only 使用
  `cargo test --locked --no-default-features --features sqlite --test local
  missing_run_creation_index_is_rejected_without_repair` 验证旧文件原样保留。
- Node 24.22.1。 `npm --prefix ui run check`、`npm --prefix ui test` 通过，19 项，
  覆盖两时间窗口、列表独立、错误与重试。既有 Chromium 路由焦点回归通过。
- Chromium 156.0.8078.79、实际 Node relay、实际 Origence/SQLite 与固定 AnySeek
  `6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a`。合成临时数据中两窗口均正确
  显示 30 个 Run，而目录首屏为 25。另一管理员及 reader 均为 0，窗内空桶、
  桶合计、UTC 边界与 320px 布局均通过。浏览器使用
  `tools/anyseek_smoke.py` 启动隔离的引擎。

业务成功率、端到端 P95、Token 和成本仍未采集。本切片不提供告警、生产容量验收、
Windows 运行证据或真实客户端验证。仅本地提交。

草稿发布前补验了两个方向的 schema 拒绝。用基线 `3c66b5b` 和含索引的
`a43c270` 分别构建 Origence，通过 `--offline workspace-create` 各建一个临时库，
再用另一版本运行同一打开操作。新版拒绝缺索引的库，旧版拒绝含新索引的库。
两次打开均返回 incompatible schema，SQLite 文件与打开前逐字节一致。
实现与测试代码自 `a43c270` 保持一致，草稿准备提交仅补全兼容边界说明。

## 2026-11-18 — #76 资产详情页签键盘操作（本地）

基于 `origin/main` 的 `3c66b5b`。方向键及 Home/End 移动页签焦点，Enter、空格或点击
激活页签。Tab 从页签组进入当前面板，继续 Tab 可达版本比较。reader 直接查看正文，仍可
比较版本。原始来源仅在激活时请求；离开来源页签或当前资产路由时取消待完成的原文请求。
版本比较在独立区域显示，重新比较时只保留最新请求。沿用现有 API 和角色边界。

- Linux、Node 24.22.1：`npm --prefix ui run check` 及 `npm --prefix ui test`（19 项）通过。
- Chromium 156.0.8078.79（headless）、Playwright 1.62.1、已构建的 UI 和真实 Node 转发，
  上游为 loopback 合成 HTTP 夹具。1024/736/375/320 px × 浅/深色 × writer/reader
  共 16 组通过。验证 Tab/Shift+Tab、左右方向键环绕、焦点轮廓、激活键和点击、可访问性树
  的页签与面板关系，以及页面无横向溢出。reader 发出 0 个原文请求。故意延迟原文与历史
  版本响应，验证切回正文、快速重新比较和切到另一固定版本时旧请求已取消；原文与比较
  交错返回时各自显示，比较仍保留固定版本和增删内容。
- #98 的路由焦点和对话框浏览器回归（1024/320 px）、现有 Run 独立核验与 PDF 来源脚本均通过。
- Rust 1.98.0 的 `cargo fmt --all -- --check`、
  `cargo clippy --locked --offline --all-targets --all-features -- -D warnings` 及
  `git diff --check` 通过。

从仓库根目录复跑。Playwright 装在临时目录，按本机调整 Chromium 路径。

```sh
browser_deps=$(mktemp -d)
npm install --prefix "$browser_deps" --cache "$browser_deps/npm-cache" --ignore-scripts playwright@1.62.1
npm --prefix ui ci --cache "$browser_deps/npm-cache" --ignore-scripts
npm --prefix ui run check
npm --prefix ui test
NODE_PATH="$browser_deps/node_modules" CHROMIUM=/usr/bin/chromium \
  node ui/scripts/check-asset-tabs-browser.cjs
```

浏览器证据覆盖键盘、鼠标和 Chromium 可访问性树。屏幕阅读器、实体触屏、真实业务账号
与 Codex/Claude Code 产品客户端任务未执行。#76 保持开放。

### 合入前复验

同步已包含 #100 的主干 `63bdcdf4691c9ba761e4581b4aa62e94c89e94f1`，保留上方两份
验证记录。原有资产页与脚本改动保持一致。复跑 UI 类型检查、19 项测试、16 组资产页签
Chromium 检查、#98 的两个宽度及现有 Run 核验和 PDF 来源浏览器脚本，全部通过。
Rust 1.98.0 格式检查、离线全目标全特性 Clippy（warnings denied）及差异检查通过。

## 2026-11-18 — #76 资产版本比较状态与文字对比度（本地）

基于 `origin/main` 的 `6dcd03336c1d0605032a9083e9a4a2a02a972f1c`。版本比较区预置
`role=status`、`aria-atomic=true` 的常驻节点。加载和完成提示放在同一个 polite 状态区，
差异正文独立显示。当前请求失败时清空加载文字，在结果区显示错误警报。比较请求被
替换或离开详情时取消，过期成功和错误均不会更新状态或差异区。

Chromium 156.0.8078.79 用元素计算样式合成前景、背景，再按 sRGB 相对亮度计算对比度。
阈值按未舍入值核对。浅色仅将下列三个资产详情元素的文本前景从 `#137f6d` 调为
`#106f60`。暗色对应值与基线一致，主题色和背景定义保持原样。

| 元素 | 浅色背景 | 浅色修复前 | 浅色修复后 | 深色 |
| --- | --- | ---: | ---: | ---: |
| 选中的正文 / 原始来源页签 | `#f1f5f6` | 4.4656:1 | 5.5219:1 | 7.0595:1 |
| 新增差异文字 | `#eef6f5` | 4.4666:1 | 5.5232:1 | 7.2363:1 |
| 版本区肯定状态徽标 | `#eaf3f2` | 4.3417:1 | 5.3687:1 | 6.9543:1 |

浅色加载、完成和差异摘要为 4.7429:1，错误和删除文字为 5.0615:1。Node 24.22.1 和
Playwright 1.62.1，按上方命令复跑同一 loopback 合成 HTTP 夹具，16 组全部通过。验证
状态节点在请求前已存在、加载和完成内容在同一 Chromium AX 节点、完成提示与差异分开、
延迟 503 和重试、重复同版本、切到另一版本后过期响应及比较按钮焦点。writer 页签键盘
和原文请求行为通过，reader 原文请求仍为 0。

UI 类型检查、19 项测试、#98 的两个宽度、Run 核验和 PDF 来源浏览器回归、Rust 1.98.0
格式检查及离线全目标全特性 Clippy 均通过。Chromium 结果覆盖无障碍语义与焦点。
本轮缺少可观察实际播报的屏幕阅读器和获准测试的实体触屏，两项仍待验收。#76 保持开放。

## 2026-11-18 · 统一数据底座文档校准

以 main `4160fd5` 为代码基线，按记忆、知识、Skill 和 Trace 交叉核对产品文档、公开接口与当前实现。改动范围为文档和 Cargo 包描述。

- Windows / Rust 1.98.0 的 `cargo +1.98.0 fmt --all -- --check` 和
  `cargo +1.98.0 clippy --locked --offline --all-targets --all-features -- -D warnings` 均通过。
- `cargo +1.98.0 test --locked --offline --no-fail-fast --target-dir target/doc-positioning-check --quiet`
  通过，449 项通过、0 项失败，8 项需要隔离真实 AnySeek 的测试默认忽略。
  首次使用默认构建目录时，正在运行的 `origence.exe` 锁住目标文件，构建以 Windows 错误 5 退出。改用独立构建目录后完成复跑。
- 检查了 12 份活动 Markdown 的 125 个本地链接及目标锚点，未发现指向已移除锚点的仓库内链接。`git diff --check` 通过。

本轮覆盖文档一致性和 Rust 默认测试集。真实客户端双场景试点及独立签认仍按 [#91](https://github.com/TheLudlows/Origence/issues/91) 追踪。

## 2026-11-18 · 移除 AML 协议适配

基于 `4160fd5`，移除协议模块、HTTP 路由、启动开关及仅供协议派生 ID 使用的 UUIDv5 和 `sha1_smol`。消息批次、所属 workspace 和原始来源定位继续使用通用接口。SQLite 使用既有完整 schema 核对拒绝额外对象。核查了实际执行的单表目录查询与测试 DDL/DML，未新增关联查询。现有数据库拒绝测试覆盖检查和重开，并比对拒绝前后的文件字节。

- Windows / Rust 1.98.0 的 `cargo +1.98.0 fmt --all -- --check` 和 `cargo +1.98.0 clippy --locked --offline --all-targets --all-features -- -D warnings` 通过。
- `cargo +1.98.0 test --locked --offline --no-fail-fast --target-dir target/doc-positioning-check --quiet` 通过，448 项通过，8 项真实 AnySeek 测试默认忽略。
- `cargo +1.98.0 test --locked --offline --no-default-features --target-dir target/doc-positioning-check --quiet` 通过，90 项通过，默认忽略 5 项。
- `cargo +1.98.0 test --locked --offline --no-default-features --features sqlite --test local --target-dir target/doc-positioning-check --quiet workspace_schema_rejection` 通过 6 项。
- 在新的临时目录用固定 AnySeek `6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a` 运行 `tools/anyseek_smoke.py --test-executable`，8 项真实引擎测试全部通过。真实 HTTP 宿主验证旧路由均返回 404，CLI 拒绝旧开关，正常发布与全文检索通过。
- `docker compose --env-file .env.example config --quiet` 通过。当前机器只有 Docker Desktop 所用的 WSL 发行版，Linux Docker 引擎不可用，本轮未运行 Linux 测试。现有 CI 工作流仍可覆盖 Linux 与 Windows。

## 2026-11-18 · CI 去重

四个作业及原有测试、Clippy 和真实引擎联验命令均保留。`fast-check` 负责统一格式检查，Windows CI 跳过重复格式检查，Windows 本地 `Validate` 默认仍检查格式。`linux-native` 复用默认特性集成测试生成的宿主二进制，进入冒烟测试前检查它可执行。

- Windows / Rust 1.98.0 的 `cargo +1.98.0 fmt --all -- --check` 通过。
- 在全新的 `target/ci-binary-check` 目录设置 `CARGO_PROFILE_DEV_DEBUG=0`、`CARGO_PROFILE_TEST_DEBUG=0`、`CARGO_INCREMENTAL=0`，执行 `cargo +1.98.0 test --locked --offline -j 2 --no-fail-fast --quiet`。448 项通过，8 项真实 AnySeek 测试默认忽略。未额外执行 `cargo build`，集成测试生成的 `debug/origence.exe` 已通过 `serve --help` 验证。
- 本机 Windows PowerShell 5.1 运行 `powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File tools/build.ps1 -Action Validate -Jobs 1 -SkipFormatCheck` 通过。Clippy 通过，默认测试 448 项通过，8 项默认忽略。工作流的 Linux 和 GitHub runner 实测仍待 CI。

## 2026-11-18 — #76 运行创建趋势重试焦点（本地）

基线 `origin/main` 为 `e024b78eb2ecbf1aa1851783c89be8238ca819a1`，已包含 #98–102。
修复前，在 1024 px 的真实 Chromium 中，首次 503 后可用 Tab 从「统计范围」进入重试按钮。
按 Enter 后按钮立即离开 DOM，焦点落到 `body`。再次 503 后显示另一个按钮，焦点仍在
`body`。重新聚焦按钮并按空格成功后，焦点也落到 `body`。

修复后，首次失败仍显示错误和重试按钮。请求等待期间同一按钮保留焦点与可见轮廓，
`aria-disabled` 表示暂不可再次触发。失败时同一按钮恢复可用。成功后隐藏按钮，只有该按钮
仍持有焦点时，才把焦点移到同一区域的「统计范围」。已用 Shift+Tab 移开的焦点保持原处。

- Linux、Node 24.22.1、Playwright 1.62.1、Chromium 156.0.8078.79。1024/320 px 的
  `ui/scripts/check-navigation-focus-browser.cjs` 通过。已构建 UI 与 Node 转发使用合成
  loopback HTTP 夹具，控制响应顺序并检查首次失败、键盘重试、等待期重复按键、再次失败、
  成功时两种焦点路径，以及 #98 既有路由和对话框焦点。16 组资产页签浏览器回归均通过。
- `npm --prefix ui run check`、`npm --prefix ui test`（19 项）、`git diff --check`、
  Rust 1.98.0 的 `cargo fmt --all -- --check` 和
  `cargo clippy --locked --offline --all-targets --all-features -- -D warnings` 通过。

使用上方相同的 UI 构建和 Playwright 安装方式，从仓库根目录复跑。

```sh
NODE_PATH="$browser_deps/node_modules" CHROMIUM=/usr/bin/chromium \
  node ui/scripts/check-navigation-focus-browser.cjs
```

### 实际读屏和实体触屏待验收

从仓库根目录启动同一夹具的手动模式，用命令输出的本地地址和合成 key `synthetic-key`。
服务仅监听 loopback。每次验收前重新启动夹具。手动模式的五次响应已通过 HTTP 验证，
依次为 503、503、200、503、200，每次延迟约 1.2 秒。

```sh
npm --prefix ui run build
ORIGENCE_FIXTURE_PORT=43176 node ui/scripts/check-navigation-focus-browser.cjs --serve
```

1. 在能记录实际播报的读屏会话中连接夹具。记录首次失败播报，Tab 到「重试读取创建量」并按
   Enter，记录加载、重复失败及按钮焦点。再次用空格重试，记录成功播报，确认焦点移到
   「统计范围」。然后切到「最近 7 天」，在下次重试未完成时移开焦点，确认成功后焦点仍在
   原处。记录设备、读屏、浏览器版本和实际播报。
2. 用一台获准且通过既有本地连接可访问夹具的实体触屏重跑失败、重试、再次失败和恢复。
   实际点按，检查响应等待期间的状态可读、连续点按不会重复触发、恢复后结果可达且滚动
   可用。记录设备、浏览器、视口和手势结果。

本轮未运行实际屏幕阅读器和实体触屏。正式试点、真实模型及产品端 Codex/Claude Code 测试
保持暂停，#76 保持开放。

## 2026-11-18 — #76 Run 详情采集声明（本地）

基于 `origin/main` 的 `e024b78eb2ecbf1aa1851783c89be8238ca819a1`。基线仅在所选事件的
原始 JSON 中展示 `coverage`。Run 详情现用已有 Trace 分页里的结构化事件，按证据顺序显示
事件序号、组件、声明状态和上报来源。同一组件的后续声明保留前序缺口。声明未经独立
核验，整轮采集范围仍未知。有后续事件时明确限定在已加载范围。无声明的成功读回显示
「已加载事件中未见采集声明，覆盖未知」。

沿用现有路由、授权和原始事件详情。403 等读取失败清除旧声明并显示原错误，重试从首批
事件开始。切换 Run 和 401 登出复用既有路由及凭据生命周期清除私有视图。

- Linux、Node 24.22.1，`npm --prefix ui run check` 与 `npm --prefix ui test`（20 项）通过。
  合成 HTTP 回归覆盖重复组件的顺序、四种声明状态、不可信文本转义、分页范围、403 清除
  与重试、等待另一 Run 期间清旧数据，以及 401 清除私有视图。
- Chromium 156.0.8078.79、Playwright 1.62.1。通过已构建的 UI 和真实 Node 转发，用
  隔离的 loopback 夹具，在 1024 和 320 px 实际走登录、分页、403、重试、切换 Run 和
  401 登出。#98 路由焦点回归和 16 组资产页签回归通过。旧 Run 核验 CDP 脚本偶发
  `ERR_ABORTED`，用主干原脚本也可复现。本轮用下方独立 Playwright 检查确认声明行为。
- Rust 1.98.0 的 `cargo fmt --all -- --check`、
  `cargo clippy --locked --offline --all-targets --all-features -- -D warnings` 及
  `git diff --check` 均通过。

用上文相同的 UI 构建和 Playwright 安装方式，从仓库根目录复跑。

```sh
NODE_PATH="$browser_deps/node_modules" CHROMIUM=/usr/bin/chromium \
  node ui/scripts/check-run-coverage-browser.cjs
```

本轮使用合成数据进行 Chromium 和 DOM 验证。实际读屏和实体触屏仍待验收，真实客户端、
模型和正式试点保持暂停，#76 保持开放。

### #76 所选事件与固定 Run 前缀摘要（Chromium）

基于 main `56682df8613f8cd19c91ef2f7751eee931600f14`。主干在读取事件 1 的固定
前缀后切到事件 2，迟到的事件 1 摘要会显示在事件 2 的详情。修复后摘要请求绑定当前
所选事件，切换事件时取消；响应须匹配 Run ID、事件序号与 SHA-256 摘要格式。重新读
取时清除上次结果，权限拒绝或不匹配不会继续显示旧摘要。此改动不改变服务端归属、
权限检查、固定前缀摘要算法或对客户端上报的解释。

- 扩展既有 Run Chromium 脚本，以真实 UI/代理访问 loopback 合成 HTTP。基线复现迟到
  的错误归属；Chromium 153.0.8010.0 下 1024/320 px 均通过。覆盖旧选择成功/403、
  重新读取中的旧值清除、活动 403、返回错误序号、保留按钮焦点、去重与正确结果重试。
- Node 24.22.3 类型检查与 21 项 UI 测试、既有固定版本 PDF Chromium 和
  `git diff --check` 通过。未运行真实 Agent 客户端、读屏语音、实体触摸、模型或试点。

### #76 Run 事件分页与外部核验恢复

基于 main `2fcde29eabdf5a5ed67c56ad5fd7a5d0baf31501`。基线加载第三页会把
第二页选择重置为事件 1，403 后有权重试也不会重新读取外部核验。修复后追加事件
而不重建已选详情，保留固定前缀和现有焦点；末页仅在焦点仍位于「加载后续事件」
时移到新事件。分页失败仍清除旧证据并取消在途核验；有权重试从第一页重取。
服务端权限、摘要规则和外部核验的证据边界不变。

- Node 24.22.3 的 `npm test`（21 项）和 Chromium 153.0.8010.0 的
  `ui/scripts/check-run-coverage-browser.cjs`（1024/320 px）通过。用相同新增回归
  在基线上分别复现重试未恢复核验和第三页导致选中事件跳回。
- 夹具覆盖 403 清除、旧核验请求取消（晚到 401 不会注销重试后的会话）、当前 401
  退出、焦点及固定前缀保留。均为合成验证，未运行真实客户端、读屏、触屏或试点。

## 2026-11-19 — #76 中间宽度主导航键盘回归

基于 `origin/main` 的 `5c3a423f013fec0141fb8278612fa305e3805612`。此前 736/375 px 的
历史布局验证和资产详情页签已有证据。可复跑的主导航及焦点脚本此前使用 1024/320 px。
在原脚本中增加 736/375 px × 浅/深色的四个自动化场景。

- 从「运行总览」经 Shift+Tab 与 Tab 双向穿越五个主导航入口及相邻的退出、主题控件。
  核对焦点顺序、`focus-visible`、轮廓和控件位于视口内。用 Enter 激活「上下文工作台」，
  验证主区域接收焦点、唯一 `aria-current` 更新，下一次 Tab 进入「任务与查询」。
- 在总览和工作台读取真实元素位置。736 px 主导航在工作区侧面，375 px 主导航在工作区
  上方，两页均无整页横向溢出。
- Linux，Node 24.22.1，Playwright 1.62.1 驱动真实 Chromium 156.0.8078.79 headless。
  使用已构建 UI 与 Node relay，数据来自 loopback 合成 HTTP 夹具。四个新增场景连续
  两轮通过，原 1024/320 px 路由、对话框及总览重试焦点回归同轮通过。
- UI 类型检查、20 项 UI 测试、Rust 1.98.0 格式检查、严格全目标全特性 Clippy 和
  `git diff --check` 通过。该基线的[主干 CI](https://github.com/TheLudlows/Origence/actions/runs/44441569348)
  四项通过。Chromium 脚本按下方命令单独运行。

用上文相同的 UI 构建和 Playwright 安装方式，从仓库根目录复跑。

```sh
NODE_PATH="$browser_deps/node_modules" CHROMIUM=/usr/bin/chromium \
  node ui/scripts/check-navigation-focus-browser.cjs
```

本轮验证键盘输入和浏览器布局。实际读屏与实体触屏仍待验收。真实客户端、模型及正式试点
未运行，#76 保持开放。

复审 #110 时加强了两个可渲染断言：在每个宽度比较两种方案下工作台的计算背景色，
并核对每次键盘聚焦时轮廓宽度大于零且轮廓位于视口内。延迟知识目录夹具沿用 4 秒请求
时限，未捕获请求时明确失败。旧脚本在临时强制浅色并移除焦点轮廓时仍通过；新版脚本
分别识别这两种退化与缺失的知识目录请求。无注入的真实 Chromium 四组场景和原
1024/320 px 回归连续两轮通过，UI 类型检查及 20 项 UI 测试通过。

GitHub CI 的 `node-ui` 运行 `npm test`，包括构建及 Node 测试。Chromium 焦点脚本按
上述命令在本地单独执行；`node-ui` 的结果只涵盖其实际运行的构建及 Node 测试。

## 2026-11-19 — #76 上下文知识的固定版本与原文字节核验

基于 main `1c5e00297b5074a420acfcf70a84db103ab38a86`。基线 Chromium 可以从上下文工作台
打开携带版本号的资产链接，但不能高亮普通 Text/Markdown 知识证据的原文。核验时沿用
来源事件与原始文件的既有 HTTP 权限，只在 `source-ranges-v1` 的 UTF-8 字节切片与证据
文字一致时高亮。区间切断字符或引文不一致时显示提示。资产链接继续读取引用中的版本号。

- Linux，Node 24.22.1，Playwright 1.62.1 和 Chromium 156.0.8078.79 headless。
  构建后的 UI 经 Node relay 访问 loopback 合成 HTTP 夹具。主干在等待内联文档高亮时失败，
  修复后两轮通过。测试在当前版已有 v2 时打开 v1，并检查内联与上传来源的非零字节范围、
  中文、emoji、组合字符、UTF-8 BOM、两种拒绝高亮情形及 reader 不请求原文。
- UI 类型检查、20 项 UI 测试、严格全目标全特性 Clippy、Rust 格式检查通过。
  既有资产页签与私有 Run PDF 的合成 Chromium 回归通过。此次知识来源核验只覆盖
  Text/Markdown，PDF 页内定位仍以原 Run 验证记录为准。
- 另外用上述版本 Chromium、构建后的 Node UI、Rust 1.98.0 构建的同一代码和 CI
  钉住的 AnySeek `6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a`（Rust 1.99.1）联验通过。
  内联 Text 与上传 Markdown 分别使用 fresh SQLite/AnySeek、临时 workspace 和合成文档。
  浏览器预览 v1 后通过真实 API 发布 v2；v1 证据来自实际 `/v1/context`，其非零范围从
  字节 2400 开始。核验高亮精确匹配中文、emoji 和组合字符；点击证据后读取 v1，正文
  无 v2 内容。未拦截 HTTP。角色和异常区间的断言来自上面的合成 HTTP 回归。

使用上文相同的 UI 构建和 Playwright 安装方式，从仓库根目录复跑浏览器验证。

```sh
NODE_PATH="$browser_deps/node_modules" CHROMIUM=/usr/bin/chromium \
  node ui/scripts/check-context-knowledge-browser.cjs
```

实际读屏、实体触屏未执行。真实产品客户端、模型及正式试点保持暂停。

### #76 原始引用核验的状态和焦点（Chromium）

基于 main `2ad69260522676ecf70f9cd86fc3e3e47d453c8a`。文字来源核验的读取、定位、
无法高亮和失败结果进入已挂载的简短状态区域；原始文档和定位细节仍是普通内容。
重取时清除旧结果；过时的响应不替换此次结果，焦点留在核验按钮。

- Chromium 153.0.8010.0，真实构建 UI 和同源转发，loopback 合成来源。既有上下文知识
  脚本扩展后，在基线无法找到激活前的状态区域；修复后通过。通过 Chromium AX tree 核对
  `status` 节点、`polite`、`atomic`、激活后同一节点的状态更新、403 后重试和焦点。
  下载时的新授权拒绝清除旧的原始预览，两种不可核验的 UTF-8 情况仍不高亮，
  reader 不发起原文请求。
- Node 24.22.3 类型检查和 21 项测试通过。资产详情页签/对比度和私有 Run PDF 构建浏览器
  回归通过。此次不改固定版本、权限或 PDF 页内核验合同。
- 这是浏览器无障碍树证据，不是读屏软件或实际语音播报证据。云端没有 Orca/语音调度
  程序，D-Bus 的本地套接字也无法在测试环境中开启。实体触屏和实际读屏仍待验收。

## 2026-11-19 — #76 入库任务状态刷新与重试（本地）

基于 main `df330cf`。手动刷新会取消尚未完成的旧状态查询；过时响应不更新页面，
也不决定轮询何时停止。失败后的显式重试会继续轮询同一任务，重复触发不会在同一次
操作进行中再发出重试。当前版本仍由服务端决定，关闭对话框不取消后台任务。

- Node 24.22.3：`npm --prefix ui run check`、`npm --prefix ui test`（21 项）、
  `git diff --check` 通过。
- Chromium 153.0.8010.0：构建后运行
  `CHROMIUM=<浏览器路径> node ui/scripts/check-knowledge-job-browser.cjs`（需提供 Playwright）。
  真实 UI relay 对接 loopback HTTP 夹具：失败时仍显示 v1；一次重试后由自动轮询
  显示发布完成并打开 v2；人为延迟的旧 processing 请求被取消，不覆盖已完成状态；
  Escape 返回触发器焦点，前进/后退不恢复旧对话框。主干未修版本两项基线回归均失败。

这些是本地合成 HTTP/浏览器结果；不替代前文真实服务检查，也不代表生产、
真实客户端、实体触屏或读屏验收。未改动服务端接口、存储、权限或部署。

## 2026-11-19 — #76 上下文查询向量的可追溯输入 Token

基于 main `df330cfdf389eaefec463d745e0aeca779eaf4fe`。在已有的上下文准备检索诊断中记录
模型端上报的查询向量输入 Token 和配置摘要；没有新增模型调用、存储表或计价逻辑。
只显示单个准备事件，成功重放保留原回执和固定前缀。独立预览不写入 Run。

- Rust 1.98.0：检索诊断集成 3 项、诊断单测 2 项、格式和严格全目标全特性 Clippy 通过。
  loopback 模型协议夹具及真实本地 SQLite 验证归属和伪造防护、单次共享调用、重放不发请求、
  拒绝或失败的正确归因、未产生 Run 的预览、明确返回 0 / 缺报 / 无效计数及旧证据序列化。
- Node 24.22.3：类型检查和 20 项 UI 测试通过。DOM 验证服务端事件中的 0、缺失/空值保留
  未知，以及客户端自报不显示为模型服务回执。既有 Run 采集和主导航回归在 Chromium
  153.0.8010.0 使用构建后的 UI 和 loopback 夹具通过，覆盖 1024/320px 及导航的 736/375px。
- 未运行真实模型或产品客户端，也未验收整轮/Agent Token、成本、业务成功率、端到端 P95、
  告警或正式试点。不使用这里的计数计算费用或填充总览。

## 2026-11-22 — #76 客户端已归档引用的固定版本入口

基于 main `66a1720624af64ff939a958a7e893cbcaee09a94`。客户端上报
`context_reported` 的非 PDF 引用先前只展示 JSON；现在从通过 Run 读取返回的归档引用
打开固定版本。未归档的客户端声明不生成链接；按原有资产读取接口重新鉴权，不回退到
当前版本，也不增加原始来源读取入口。「客户端上报；未经独立验证」及 PDF 核验行为不变。

Node 24.22.3。新增的 DOM 回归在未修代码中因缺少固定版本链接失败，修复后
`npm --prefix ui run check`、`npm --prefix ui test`（22 项）及 `git diff --check` 通过。
夹具覆盖当前已为 v2 仍打开 v1、未归档无链接、来源撤回后拒绝 v1 且不显示新旧正文。
这是合成 HTTP/DOM 校验，未运行真实客户端、模型、正式试点或生产部署。

## 2026-11-23 — #91 公开报销样例的上下文重放

基于 main `41cb852b468d1eba2574f27e6f355687043c9a70`，使用本地 Origence 新库和固定
AnySeek `6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a`。未修复版本首次准备有效，多次用
同一事件 ID 重放复现 HTTP 503。按原快照字节解码，检索分数
`1.9766286611557007` 被读成 `1.976628661155701`，造成序列化摘要不一致。启用
`serde_json` 的浮点往返解析，按现有摘要规则验证；新增回归覆盖这个分数在快照中的写读。

- 公开种子生成 16 题和 32 条观测行。8 道报销题的题面与政策及答案分离。
- 通过真实 AnySeek / HTTP / MCP 发布 8 份政策的 16 个版本，逐题检索 v2、读取精确 v1/v2、
  核对 Run 引用和相同请求重放，并检查另一逻辑 Key 读取 Run 被拒。
  撤回 v1 后 v2 仍可读，撤回 v2 后对应版本和原准备回执均拒绝读取。
- Rust 1.98.0 下 231 项库测试及格式检查通过。仓库的真实 AnySeek HTTP/MCP 冒烟与重启检查通过。
  Python 3.12.14 下 58 项试点测试、42 项评测测试通过，公开 P6 证据索引检查为
  `INDEX_LINKAGE_ONLY`。

本轮为公开合成工程预检。未调用真实客户端或模型，正式试点及独立签认仍为 `NOT_RUN`。

## 2026-11-23 — Origence MCP 插件安装与检索

基于 main `8226b4c1492c2a8f480977f10fbddc7379aaca18`。在 Linux 上使用真正的
Claude Code **2.1.330** 和 Codex CLI **0.171.0**，从本地检出的 Marketplace 安装。
Codex CLI **0.167.0-alpha.4** 也通过同一流程。Origence 用 Rust 1.98.0 构建，
在临时工作区用内嵌 AnySeek 发布合成资料，再签发 `reader` key。

- Claude Code 用 `claude plugin install origence --marketplace <REPO>` 安装，
  Codex 用 `codex plugin marketplace add <REPO>` 和
  `codex plugin add origence@origence-tools` 安装。两端使用新项目和独立配置，
  由插件注册 MCP。二进制目录包含空格，宿主使用动态 loopback 端口。
- 两端均调用 `context_session`、`context_search` 和 `context_get`。会话与真实
  reader key 绑定匹配，并用 `/v1/whoami` 核对 workspace。搜索命中已发布的 v1，
  按命中的资产和版本读取正文。Codex 使用真实 app-server 工具调用，Claude Code
  使用本地合成 Messages 响应驱动真实工具调用，无厂商模型请求。卸载与移除目录均通过。
- 默认包不含 Hook 文件或声明，试验后私有 Run 为空。缺少二进制时 PATH 查询不到；
  直接启动 MCP 分别复现空 key、无效 key、API 不可达的已知诊断，检查输出未包含测试 key。
- `cargo build --locked --offline --bin origence`、`cargo fmt --all -- --check`、
  严格全目标全特性 Clippy 和 `git diff --check` 通过。

复跑使用仓库根目录下的 `tools/plugin_smoke.py`。在 Windows 原生 PowerShell 中，
构建 Origence 并安装桌面 CLI 对应的可执行文件后执行：

```powershell
cargo build --locked --bin origence
python tools/plugin_smoke.py --binary .\target\debug\origence.exe --claude (Get-Command claude.exe).Source --codex (Get-Command codex.exe).Source
```

**Windows 原生双客户端未执行。** 当前执行器仅有 Linux。远端 Marketplace 拉取和桌面 GUI
未验证，CLI 上使用的是本地 Marketplace。以上是合成检索验收，未动生产数据或正式试点。

## 2026-11-23 — Embedding 与提取模型独立配置

基于 main `9cc1e929bc0c657f8b9e7408461eda25374ac2e6`。两条模型请求链路可分别配置地址和
Key。沿用共享地址时保留旧配置语义，专用地址只接收本链路的 Key。Embedding profile
仍取原 Embedding 地址、模型名和维度，提取任务的配置指纹取所选提取端点。

- Linux，Rust 1.98.0。全特性 `cargo check`、格式、严格全目标全特性 Clippy 与 `git diff --check`
  通过。`models::tests` 4 项通过，使用两个 loopback HTTP 夹具核对实际请求和凭据；旧配置
  的 profile 原样保留，只切换提取地址时 Embedding profile 保持不变。
- `semantic_capture::` 8 项、`learning_loop::` 21 项、`local_host_api_cli_mcp_models_and_recovery`
  1 项通过。最后一项在父进程注入无效的专用地址和合成 Key，子进程仍使用自带的旧式测试配置。
- Docker Compose v2.40.3 使用测试 `.env` 执行 `config`，确认两个专用地址和 Key 均传入
  host 服务。模型调用仅使用本地合成协议夹具；未连接真实模型服务或部署容器。

## 2026-11-26 — 长期记忆归纳（本地）

基于 main `a5fbcd230795e2132362b6d5ae9a0240a8b36e53`，Linux x86_64，Rust 1.98.0。
通过 HTTP、MCP 和公开 Rust API 验证[长期记忆归纳契约](contracts/memory-consolidation.md)。
提取模型由 loopback HTTP 夹具替代。

- `cargo test --locked --offline -j 3 --no-fail-fast --quiet` 通过 479 项，既有 AnySeek
  用例忽略 8 项。包括 HTTP 与 MCP 写入、按身份和 ID 读取、版本与生效时间、同日冲突、
  工作区隔离、来源撤回和权限撤销。
- `cargo test --locked --offline --no-default-features --features local-storage
  --test memory-consolidation -j 3 --quiet` 通过 6 项。覆盖无日期旧通知与新生效日期、
  迟到通知、漏报日期、临时政策、截断金额引文、模型错误重试和重开后复用已保存的提取计划。
- `cargo clippy --locked --offline --all-targets --all-features -j 3 -- -D warnings` 与
  核心、仅 SQLite 两种无默认特性配置的全目标 Clippy 均通过，警告视为错误。
  `cargo fmt --all -- --check` 与 `git diff --check` 通过。
- `python3 tools/mcp_smoke.py --binary target/debug/origence --local` 通过实际 Origence 子进程
  的协议协商、工具参数、撤权和重开检查。Python 工具套件运行 16 项，11 项通过、5 项跳过。

真实提取模型的语义质量、Windows 和真实客户端验收待执行。

PR #160 清理后在 Linux / Rust 1.98.0 复跑 `local-storage` 的 `local` 和
`memory-consolidation` 测试目标，共 222 项通过。默认特性的 `jobs::tests` 6 项通过。
全目标全特性 Clippy、格式检查与 `git diff --check` 通过。

## 2026-11-28 — 移除旧工作区 Key 管理入口（本地）

基于 main `d8dd128f2dcc5a7551f439a464318ff1ae40d270`，实现提交
`ab99049f3c8de4ad303f9f15a91a293f25dbd981`。Linux x86_64、Rust 1.98.0，使用全新数据库和合成数据。

- `cargo test --locked --offline --no-fail-fast -j 3` 通过 468 项，忽略 11 项。旧 `/admin/keys`
  入口返回 404。管理员轮换后旧 Key 无法再访问 HTTP 和 MCP，新 Key 沿用会话和 Run 的逻辑归属。
- 全特性和仅 SQLite 配置的全目标严格 Clippy、格式检查和 `git diff --check` 通过。
  仅 SQLite 配置的归档隔离和轮换单元测试通过。
- `npm --prefix ui run check` 和 33 项 UI 测试通过。Chromium 使用真实本地服务验证工作区创建、
  Key 轮换、管理员审核、历史版本恢复、原文引用与来源撤回。
- `tools/mcp_smoke.py --local` 通过。`tools/private_archive_smoke.py` 在内嵌和独立 AnySeek 上均通过，
  覆盖旧凭据隔离、原文完整性、重放、恢复与还原。Python 工具测试 11 项通过、5 项跳过。

旧角色仍存在于 SQLite 及权限判断。Windows、真实产品客户端与真实模型不在本次本地验证范围内。

提交 PR 前变基到 main `4f69478b0cb68211adef40920f7926641a565777`，实现提交为
`98b9c6cde3068d64e887f539231e84e40b71de6e`。`git range-diff` 确认实现补丁不变。
主干已删除两套旧 Python 测试，变基后剩余 3 项 Python 测试均通过。

## 2026-11-28 — 管理员凭据轮换后的已受理作业

基于 main `4f69478b0cb68211adef40920f7926641a565777`，实现提交
`9895f4e8636c18c28e6063610dc2dcbf75c2d196`。Linux、Rust 1.98.0，使用新库和合成数据。
HTTP 回归验证待执行作业自动完成，并可用新凭据重试此前取消的作业。旧凭据请求仍被拒绝，
作业的原提交者保留，结果仅在原工作区可见。格式、全目标全特性严格 Clippy 与完整 Rust 回归通过
（468 项通过、11 项忽略）。Windows 未执行。

## 2026-11-28 — 仅保留管理员与工作区 Key（本地）

基于 main `dc17b783e3afb9ee3a52577d20b29aad57254b32`，验证代码提交
`86c1eecec5bb0c751ae84c7ec370bffc0864d8e5`。Linux x86_64、Rust 1.98.0，使用新库和合成数据。

- 全量 Rust 测试 468 项通过、11 项忽略。全特性及仅 SQLite 的全目标严格 Clippy、格式和 `git diff --check` 通过。
- 验证数据库拒绝同一工作区的第二把有效 Key。HTTP 和 MCP 轮换后旧 Key 失效，新 Key 仍可读原有会话、Run、记忆和知识。
- 验证管理员凭据轮换后，已受理作业在原工作区完成，新凭据可重试，作业记录保留原提交者。
- UI 类型检查、33 项 UI 测试、15 项 Node 工具测试、3 项 Python 测试及 Chromium 工作区轮换和原文核验通过。HTTP MCP 与内嵌及独立 AnySeek 的归档恢复均通过。

现有归档支持读取和追加，旧删除接口已移除。Windows 与真实客户端未在本地执行。

## 2026-11-28 — 修复安装器保存归档项目

基于 main `877c515cb94e2c4f3e447d1764d63c5472ed886c`，实现 `ce184192c9e2e92bf17036bf35058a9d0bfe6b10`。PR #195 的 Windows 插件工作流中，Codex 与 Claude Code 插件通过，安装器在写入状态时因 `turnSync` 未定义而失败。

Linux 隔离目录中用合成 HTTP MCP 和客户端夹具执行安装器。默认项目、显式项目路径、暂停归档和卸载通过。核对持久化项目和安装回执一致。`node --check tools/install.mjs`、15 项 Node 工具测试和差异检查通过。修复后的 Windows 原生安装器待复验。
