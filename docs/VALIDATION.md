# Origence · 当前验证

更新于 2026-12-29。按主题保留最近一次有记录的验证。每项结果仅对应所列环境和基线。当前能力与验收缺口见 [STATUS](STATUS.md)，旧记录见[清理前的固定版本](https://github.com/TheLudlows/Origence/blob/f41e27a41c5bf57d39510e67f7a2ab98a1339c78/docs/VALIDATION.md)。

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
