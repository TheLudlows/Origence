# Origence · 当前验证

## 2026-12-10 · 控制台知识上传与建库

基于 `f41e27a41c5bf57d39510e67f7a2ab98a1339c78`，Linux x86-64、Node.js 24.22.3、Rust 1.98.0。

- `npm --prefix ui run check`、`npm --prefix ui test` 通过。30 项 UI 测试覆盖不支持的扩展名、从文件名生成标题、自动提交文件格式、创建知识库后切换列表，以及成员和管理员两种入口。
- Chromium 156.0.8078.129 与 Playwright 1.62.1 使用回环 HTTP 夹具。1360 和 390 像素视口下，建库弹窗宽度分别为 380 和 356 像素。实际走过 Markdown 和 PDF 上传，验证去扩展名标题、手动标题在换文件后保留、不支持的文件阻止提交、评审稿替换为 PDF 后保留标题。`CHROMIUM=<chromium> NODE_PATH=<Playwright node_modules> node ui/scripts/check-knowledge-job-browser.cjs` 通过入库错误重试与状态排序验证。这些浏览器验证使用合成后端。
- `cargo fmt --all -- --check`、`cargo-clippy clippy --locked --offline --all-targets -j 2 -- -D warnings`、`node --check ui/scripts/check-key-management-browser.cjs` 和 `git diff --check` 通过。依赖真实 Origence 后端的 Key 管理浏览器脚本只做语法检查。

## 2026-12-10 · 安装器 CodeAgent 接入

Windows 11、Rust 1.98.0 debug 构建（`target/debug/origence.exe`，嵌入式 AnySeek）、Node.js 24.13.0、CodeAgentCLI 1.2615.02.06（`codeagent.bat` 批处理启动器）、Claude Code 2.1.332（npm 原生 `claude.exe`）与 Codex 0.165.0（原生 `codex.exe`）。在本机真实 Windows 用户环境运行，安装器对注册表环境变量做快照并还原。

- `python -B tools/installer_smoke.py --binary target/debug/origence.exe --claude <原生 claude.exe> --codex <原生 codex.exe> --codeagent "C:\Program Files\CodeAgentCLI\codeagent.bat" --allow-windows-user-env` 通过（PASS）。新增 `check_codeagent` 段落验证：无冲突起点、安装并连接用户级 HTTP MCP（`mcp list` 显示 ✓ Connected）、`.cac.json` 存储的请求头保留 `${OC_API_KEY}` 引用而不落 Key 原文、重复安装不产生重复条目、仅选 CodeAgent 时报告 `turn-sync skipped` 且 `private_turn_sync` 为 false、卸载移除自有条目；其后 Claude/Codex 全部既有断言不变通过，注册表最终与快照一致。前两次运行失败于共享密钥确认提示文本更新后未同步交互测试的子串匹配，被杀进程残留的 `install.lock` 阻断 finally 卸载并遗留部署 API 进程；同步提示文本后通过。
- 真实安装器往返：`origence-setup install --agent claude,codeagent --from-env`（逗号列表）、`--agent codeagent` 的归档跳过路径、`--turn-sync-project` 恢复、卸载与重装均在运行中的本机 API 上通过；`codeagent mcp list`/`mcp get origence` 确认用户级条目与连接，卸载后条目移除且非安装器添加的 Claude 插件保留。
- Windows 批处理启动器经 PowerShell 5.1 包装传参时内嵌双引号被剥除，实测 JSON 参数到达目标进程时已损坏。`execute()` 对含引号参数改为写入私有临时批处理文件（按目标可执行文件的 C 运行时规则转义）经 `cmd.exe /d /c` 执行；无引号参数仍走原 PowerShell 包装路径，Claude、Codex 与 npm 的既有调用未变。
- `node --check tools/install.mjs tools/installer/agents.mjs tools/installer/platform.mjs tools/installer/command.mjs`、`python -B tools/installer_smoke.py --help` 与 `git diff --check` 均退出 0。

CodeAgent 无插件体系，接入仅注册用户级 HTTP MCP 用于检索，无私有归档 Hook；真实模型会话内的 `context_session` 工具调用未验证（本机默认模型受企业外部模型管控拦截），连接验证到 `mcp list` 协议层健康检查（含真实密钥展开）为止。CI 的 Windows 验收工作流未安装 CodeAgentCLI，`--codeagent` 段落须显式传入真实 CLI 才执行。Linux 端与生产网络未在本轮验证。

## 2026-12-09 · 客户端会话后台投递

基于主干 `edae199b85681cab6270cdaaf53a1c32489670e3`，Linux x86_64、Node.js 24.22.3、Rust 1.98.0、嵌入式 AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`。只使用合成问答和回环 HTTP。

- `node --disable-warning=ExperimentalWarning --test tools/plugin-hook.test.mjs tools/knowledge-upload.test.mjs` 通过 7 项。回环服务扣住回执时，Codex 和 Claude Code 的轮末 Hook 进程分别在 86 和 88 毫秒返回。该样本包含启动 Hook 进程的时间。故意丢失回执后，后台按原正文和幂等键重传。强杀正在等待回执的上传进程后，下一条提示恢复同一队列。两个工作区用同一组原生轮次标识分别投递，凭据、工作区头和正文对应各自队列。
- `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0 cargo test --locked --offline --test local -j 3 turn_sync:: -- --nocapture` 通过 1 项。真实 Origence HTTP 服务先模拟不可用，再丢弃一次已归档回执。恢复后后台自行补投，服务端两次返回的回执一致，只有一轮持久归档。测试继续验证隔离、脱敏、原文回读及重开。
- Rust 1.98.0 的 `cargo fmt --all -- --check`、`cargo clippy --locked --offline --all-targets -j 3 -- -D warnings`，以及 `python3 -B tools/installer_smoke.py --help` 和 `git diff --check` 均退出 0。Windows 原生客户端安装及退出、生产网络和端到端延迟分布尚待验证。

### 客户端本地回执写入与下一轮并发

同步含 #260 的主干 `5c64bf7b7dd40cf5d7ed8cabda98c6f71745b2a2` 后，在相同 Linux、Node 和 Rust 版本上复验。

- `node --disable-warning=ExperimentalWarning --test tools/plugin-hook.test.mjs tools/knowledge-upload.test.mjs tools/daily_evidence.test.mjs` 通过 9 项。测试在服务返回首轮回执后暂停上传进程的本地原子写入。旧头 `14bbb928a90401571fb1c537edd9079f076eff8b` 的两个 Hook 在该条件下分别无法记录下一轮。修正后，两端在解除暂停前已持久化下一轮完整问答，解除后两轮各归档一次，随后同范围的 `SessionEnd` 清理已确认的正文。同一入口保留仅查看来源时不暂存问答。
- `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0 cargo test --locked --offline --test local -j 2 turn_sync:: -- --nocapture` 通过 1 项。实际 HTTP 夹具验证两端归档、连续轮末、服务不可用、提交后丢回执、按原幂等键恢复、原文回读、工作区隔离及重开。`cargo fmt --all -- --check` 通过。原生客户机交互和生产负载未在此轮本地验证。

## 记忆按问题统一召回与精确回读

2026-12-09，在 #263 初始提交 `be1db847a487a1b809914b0bdfebff2096538e34` 上核对旧召回路径和 Rust 调用。仓库内命中为 HTTP/MCP 注册和实现、回归测试、`tools/mcp_smoke.py` 与文档。控制台使用 `/v1/context` 和按 ID 回读，Rust `HostClient` 只提供通用请求，插件没有调用旧路径。此次盘点未使用生产日志或仓库外集成。

用 Linux x86-64、Rust 1.98.0、嵌入式 AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba` 和新建合成库。真实 HTTP 与 Streamable HTTP MCP 验证了统一召回、两个旧 POST 返回 405、独立 Key 与工作区隔离、轮换和撤销、私有记忆更正及撤回，以及按私有记忆 ID/版本、事实 ID/版本和完整事实身份回读。业务时点与冲突测试显式用相同路由比较 HTTP/MCP，另验证 MCP 默认能同时交付有权读取的会话原文。HTTP 召回含 `Cache-Control: no-store`。

定向 `local` 测试 46/46，事实归纳测试 7/7，MCP schema 单测 3/3。真实进程 MCP 与私有归档两条冒烟通过。使用 `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0`，复跑命令如下。

```sh
cargo fmt --all -- --check
cargo test --locked --offline --test local -j 2 -- mcp_http:: workspace_access:: learning_loop:: evidence_bundle:: local_app::local_host_http_mcp_models_and_recovery --test-threads=1
cargo test --locked --offline --test memory-consolidation -j 2 -- --test-threads=1
cargo build --locked --offline --bin origence -j 2
python3 tools/mcp_smoke.py --local --binary target/debug/origence
python3 tools/private_archive_smoke.py --binary target/debug/origence
PYTHONPATH=tools python3 -m unittest tools/test_mcp_schema.py
cargo clippy --locked --offline --all-targets -j 2 -- -D warnings
cargo clippy --locked --offline --no-default-features --features host --bin origence -j 2 -- -D warnings
```

使用外置 `CARGO_TARGET_DIR` 时，将冒烟脚本的二进制参数指向该目录。Windows、独立 AnySeek 服务运行和原生模型客户端专项未跑。

## 日常 MCP recall 与显式保存的私有记忆

2026-12-09，基于主干 `edae199b85681cab6270cdaaf53a1c32489670e3`，用 Linux x86-64、Rust 1.98.0 和嵌入式 AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba` 的新建合成库验证。实际 Streamable HTTP MCP 的工具列表及默认路由通过，同一 `recall` 请求返回归档问答、已发布记忆和成员显式保存的私有记忆。覆盖同空间其他 Key、跨空间、Key 轮换与撤销、私有记忆更正和撤回、固定版本 HTTP 回读、知识和业务时点限定、预算，以及公用 Rust 接口。

使用 `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0`。下列命令通过。

```sh
cargo build --locked --offline --bin origence -j 2
python3 tools/mcp_smoke.py --local --binary target/debug/origence
python3 tools/private_archive_smoke.py --binary target/debug/origence
cargo test --locked --offline --test local mcp_http:: -j 2 -- --test-threads=1
cargo test --locked --offline --test local evidence_bundle:: -j 2 -- --test-threads=1
cargo clippy --locked --offline --bin origence -j 2 -- -D warnings
cargo clippy --locked --offline --no-default-features --features host --bin origence -j 2 -- -D warnings
cargo fmt --all -- --check
node --check tools/installer/protocol.mjs
```

定向 Rust 检查为 MCP 4/4、证据包 12/12。若设置了 `CARGO_TARGET_DIR`，使用该目录下构建出的二进制复跑两条 Python 命令。独立 AnySeek 仅通过 host 编译检查，独立服务运行、Windows 和原生 Agent 模型未验证。

## 会话问答 Markdown 排版

2026-12-08，在 Windows、Node.js 24.15.0 和本机 Chrome 上验证。`npm --prefix ui test` 通过 30 项，覆盖会话里的加粗、段内换行、标题、列表、代码块，以及内嵌 HTML 作为文本且图片不加载。设置 `CHROMIUM` 为本机 Chrome、`NODE_PATH` 为 Playwright 所在的 `node_modules` 后，`node ui/scripts/check-console-session-browser.cjs` 和 `node ui/scripts/check-asset-tabs-browser.cjs` 使用合成 HTTP 夹具通过，覆盖 375 像素视口下的会话排版和知识详情的 Markdown／原文切换。运行中的控制台已返回新版 JavaScript 和 CSS，代理就绪接口仍返回 HTTP 200。`cargo +1.98.0 fmt --all -- --check` 与 `cargo +1.98.0 clippy --locked --all-targets -- -D warnings` 均通过。

## 派生功能引入前的实例启动

2026-12-08，基于 `fc8ef00` 的本地修改，在 Windows 和 Rust 1.98.0 上验证。运行 `cargo +1.98.0 fmt --all -- --check`、`cargo +1.98.0 clippy --locked --all-targets -- -D warnings` 和 `git diff --check`，均退出 0。

```powershell
cargo +1.98.0 test --locked --test local -- pre_derivation_instance_starts_without_schema_changes workspace_schema_rejection knowledge_review::derived_lifecycle local_transactions_versions_retraction_and_idempotency cli_loads_dotenv_and_preserves_data_directory_precedence_on_restart --test-threads=1
cargo +1.98.0 test --locked --test local -- knowledge_review::wiki_derived knowledge_review::graph_257 --test-threads=1
```

两次测试分别通过 12 项和 2 项。隔离旧库夹具通过库接口、CLI 就绪检查、既有原文召回、HTTP 上传入库、检索和撤回。部分派生结构及其他不兼容结构仍被拒绝。随后按仓库 `.env` 启动现有实例，API 就绪、控制台首页和代理后的就绪接口均返回 HTTP 200。对现有 SQLite 的 `sqlite_master` 做启动前后只读对比，所有应用对象定义一致。Linux 未复验，本机没有可用于此构建的 Linux 环境。

## #257 隔离派生底座

主干基线 `d8c5e99f7edda91b627490ef9f5c4f62b919a015`。隔离候选 `e720ac317664220ac53729c9a671c298df8b3b03` 在 Linux 嵌入式与独立 AnySeek 各通过 5 项。独立服务版本为 `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`。使用真实原文发布、队列、SQLite、AnySeek 和回环 HTTP，编译器使用合成确定性输入。

| 专项 | 可观察结果 |
|---|---|
| 原文与派生独立 | 两路独立开启，无编译器或引文摘要错误的派生作业未激活，原文保持已发布。停队撤回一条来源后，必要证据不齐的结论消失，替代支持组和无关证据可读。 |
| 切换与故障 | 指针写入处注入事务故障，清单和索引均无残留，正常重试仅切换一次。放弃 processing claim 后同库重开，以同一作业恢复。破坏索引后的重开显示 degraded，原文仍可检索；显式重建以新代恢复。 |
| 权限、策略及竞态 | 成员不能修改库策略，跨空间及撤销 Key 被拒。HTTP 幂等策略更新、旧任务被新原文抢先并作废、已审多维标签、编译取原文后并发关闭策略均通过。 |

```sh
cargo test --locked --offline --test local -j 2 derived_lifecycle
RUST_TEST_THREADS=1 python3 tools/anyseek_smoke.py --anyseek-binary "$ANYSEEK" --run cargo test --locked --offline --no-default-features --features host --test anyseek -j 2 derived_lifecycle
cargo clippy --locked --offline --all-targets -j 2 -- -D warnings
```

独立部署沿用仓库的单服务串行夹具。让三个用例并发共享同一个服务时，早期基线有两项遇到可重试的依赖错误，该轮不计通过。以上范围不含 Windows 专项、进程强杀、正式容量、真实模型、Wiki/图谱质量门槛或生产灰度。


本页收录 2026-12-01 起的验证。各节所列提交为对应的验证基线。
较早的结果见[历史验证记录](https://github.com/TheLudlows/Origence/blob/599e46d11a9df8045a151de0c5c85ac35845e99b/docs/VALIDATION.md)。当前能力与后续工作见 [STATUS](STATUS.md)。

## #251 显式只看来源（本地候选）

2026-12-08，Linux，基于 `f08de24e08c0f10a26cb7dff6c544c15541856c5`。真实 Origence HTTP 使用独立 AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`。Claude Code 2.1.330 和 Codex 0.171.0 各提交六次只看来源请求。共六次命中，终端分别显示私有历史的 18 分钟、冲突时正式文档的 44 分钟，以及重新发布的 52 分钟和固定引用。另一逻辑 Key 的历史查询为空，跨空间请求为 403，正式来源撤回后本轮无现行依据且旧固定资产回读为 404。12 次提交的本地模型 HTTP 入站为 0。

用同身份通过 MCP 回读了屏幕上的历史轮次和重新发布的固定版本，并比较来源文件原文字节。44 分钟摘录与原审批夹具的正文摘要一致，撤回前的主动回读未完成。随后两端在原会话共完成六次生成对照，普通聊天在两端均没有检索且其模型请求中没有先前只看来源的引用。旧历史与现行写法仍把对应出处交给本地模型。这里只验调用和来源交付。本轮未重跑嵌入式矩阵或 Windows。用 `node --test tools/daily_evidence.test.mjs` 检查显式范围、停轮、拒绝及未入待归档队列。

同步到 `fc8ef00dedec98c8812c3f0fa71d0c1ca7de960c` 后，使用该主干构建的 Origence 和实际独立 AnySeek，从两个客户端共用的提交钩子入口执行六项定向检查。普通输入、私有历史、现行原文、既有模型交付、跨空间拒绝和撤回均通过。同身份回读核对了实际轮次和已发布文件，另一 Key 读同一轮次被拒，旧固定资产撤回后返回 404。

## #251 显式现行查询的失败处理（本地候选）

2026-12-08，Linux，基于 `2d299f098bda1f2497f43e658045ce1c9d92e972`。用 Claude Code 2.1.330 和 Codex 0.171.0 的真实交互终端执行 `[origence current production] 回箱`。两个终端各自显示并阻断了缺少凭据、无效凭据 401、跨空间拒绝 403、服务 503、超时、无法核验的 200 响应、撤回后的授权空结果和连接被拒绝。模型端在拒绝窗口收到零个推理请求。401、403、撤回与重新发布使用嵌入式 Origence 的真实 HTTP。503、延迟和不完整响应使用仅监听回环的受控传输夹具，连接拒绝通过停止该监听产生。

资料重新批准并发布后，两原会话均显示新资产、版本和 52 分钟原文，并向本地模型发送此来源。停止并恢复监听后，两原会话再次恢复取证。缺少启动凭据使用单独进程测试。模型答案未作正确性验收。普通提示和历史查询的定向控制见 `node --test tools/daily_evidence.test.mjs`。本轮未在 Windows 或独立 AnySeek 部署重跑原生终端。

## #251 显式现行查询的零候选门禁（本地候选）

2026-12-08，Linux，基于 `83879777bd0d3d104a11b24224c5e80bc44b0381`。在已信任的原生 Claude Code 2.1.330 和 Codex 0.171.0 交互终端，各用同一会话两次查询撤回的正式规定。两个客户端各自两次显示“缺少现行依据”，从首次提问到重新发布后的首次提问，本地模型 HTTP 入站计数保持不变。随后在原知识库经审批重新发布 52 分钟的正文，两个会话用同一问题均显示新资产和版本来源，恢复模型调用。模型为离线 Qwen2.5-0.5B-Instruct，模型回答质量另计。

嵌入式与独立 AnySeek 的真实 HTTP 检查分别覆盖普通问答、历史未命中、现行依据撤回和重新发布、无效凭据 401、其他工作空间凭据 403、服务不可达。启用私有归档时，被门禁拦下的提示没有进入待配对队列。在嵌入式终端另见成员凭据轮换后的拒绝及服务停止后的不可用提示，这两种情况没有触发零候选门禁。客户端路由与限额回归可用 `node --test tools/daily_evidence.test.mjs` 复跑。独立服务未重复原生屏幕测试，Windows 未测。

## #251 在真实终端单独显示来源（本地候选）

Linux，基线 `187e383f35964e8302d3873be993232c5b9b3979`。使用真实 Claude Code 2.1.330 和 Codex 0.171.0 的交互式 PTY 录屏文字，在嵌入式服务上分别看到历史聊天的 18 分钟与正式规则的 44 分钟。两个终端都在模型回答前独立显示了原文和完整定位，也都显示了撤回后的缺口。新 Codex 会话甚至在来源行写明未证实时回答“当前政策已验证。”；该答案没有来源支持。Codex 以只读沙箱启动，在原生界面只信任已审阅的提交问题钩子；Claude Code 信任独立的空合成目录，使用回环模型。模型为离线 Qwen2.5-0.5B-Instruct。

两种 AnySeek 部署各通过 11 个终端钩子到真实 HTTP 服务的检查，分别回读 5 个命中。另一个同空间 Key 无法回读已知轮次。撤回后原资产固定版本读返回 404；增加可读问答后重新执行先前的空查询可见新轮次。超过交付预算时没有显示正文。独立 AnySeek 未重跑两端的交互屏幕。本轮未验 Windows。

## #251 日常提问的历史与现行依据（本地候选）

2026-12-08，Linux 主干 `9fab35d2049e8a374bcb5c4caa2a76ed7c2b8e64`，AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`，Node.js 24.22.1。在两种部署各用全新合成库核对 19 个服务场景，包括 16 次真实 MCP Bundle 请求和 3 次无请求的安全回退。各有 10 个返回项通过同身份的原文回读。两种部署的客户端钩子各完成 17 个场景 × 2 种客户端事件入口。生产环境现行正文为 44 分钟，同 Key 较新私聊为 18 分钟，撤回生产资料后当前依据为空。完整长问句仍可零命中。

嵌入式服务上的真实 Claude Code 2.1.330 和 Codex 0.171.0 各完成一个历史和一个现行场景。Codex 在隔离配置中逐项审阅并信任该提交问题的钩子。四次模型 HTTP 输入都带有实际原文和固定引用。离线 Qwen2.5-0.5B-Instruct 的四次原生回答均未给出有出处的正确答案。另用两种部署的固定交付各做六次阅读：八个有正文的回答都读对数值，都漏了完整引用；四个缺依据的回答均为“无”。未验 Windows、真实用户或未标注意图的自主识别。保持实验默认关闭。

可运行 `node --test tools/daily_evidence.test.mjs` 复核客户端的限额、鉴权传递、路由及拒绝合同。Rust 1.98.0 的 `cargo fmt --all -- --check`、`cargo clippy --offline --locked --bin origence -j 2 -- -D warnings` 和共享插件清单检查通过。

## #251 第 12 项同版本配套备份恢复

2026-12-08，Linux x86-64，Origence 主干 `522e19e84b40aede774d6e0c09e37b425771991a`，AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`，Rust 1.98.0，Python 3.12.16。使用隔离合成库，只通过回环发请求，关闭模型。构建设置 `CARGO_PROFILE_DEV_DEBUG=0`、`CARGO_INCREMENTAL=0`。

| Linux 恢复形态 | 实际入口 | 结果 |
| --- | --- | --- |
| 嵌入式 | `origence serve --local`，正常退出后复制完整 `OC_DATA_DIR` | 通过 |
| 独立 AnySeek | `origence serve` 停止后复制 Origence 目录，使用 AnySeek `POST /api/v1/service-backups` 和 `POST /api/v1/service-restores` 新建服务根，再用原绑定地址启动 | 通过，Origence 使用默认特性构建并选择独立后端 |

缺少配套 AnySeek 数据时，两条路径均在开始监听前拒绝启动。完整副本通过 SQLite 完整性及外键检查、ready、v1/v2 固定读、发布作业状态、带 CRLF 的原文件逐字节对比，以及检索分块 ID、来源事件、定位和 UTF-8 字节片段复核。恢复后，轮换前的 Key 返回 401，其他工作区的精确读取返回 404 且 Search 无命中，已撤回来源及其文档版本返回 404 且 Search 无命中。

```sh
cargo build --offline --locked --bin origence -j 2
cargo build --offline --locked --manifest-path /path/to/pinned/anyseek/Cargo.toml \
  --no-default-features --bin anyseek_server -j 2
python3 tools/private_archive_smoke.py --paired-backup --binary target/debug/origence
python3 tools/private_archive_smoke.py --paired-backup --binary target/debug/origence \
  --anyseek-binary /path/to/pinned/anyseek/target/debug/anyseek_server
```

`cargo fmt --all -- --check`、`cargo clippy --offline --locked --no-default-features --features host --bin origence -j 1 -- -D warnings`、Python 语法检查及 `git diff --check` 通过。额外的 `cargo build --offline --locked --no-default-features --features host --bin origence -j 1` 在编译 `pdf_oxide` 时被环境 SIGKILL，未取得仅启用 `host` 的二进制运行证据。

结果限于同形态、同版本和合成样本。跨部署形态缺少导入与重绑定协调流程。Windows、生产、S3、在线跨库快照和断电恢复未验。手工复验和切回步骤见[运维说明](OPERATIONS.md#同版本演练)。

### #253 恢复校验复核

2026-12-08，在 PR head `e1e57437e543f0ab9aed5c087d5341be998d45cc` 的独立工作树复跑两条 Linux x86-64 同形态路径。使用同版 Rust 1.98.0、Python 3.12.16、默认特性 Origence 和固定 AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`。

- 嵌入式副本缺少 Catalog 时退出码为 1，且报已有绑定缺少本地 AnySeek 数据目录。独立模式用有效服务 Key 核对已发布集合在空根中缺失、在恢复根中存在，并断言缺配启动退出码为 1、错误为 `local storage unavailable`。完整副本用相同恢复配置作就绪正对照。
- 两种恢复都换用不同的 `OC_DEPLOYMENT_ADMIN_KEY` 启动。原管理员请求 `/admin/deployment/me` 返回 200，备用启动 Key 和可读业务数据的工作区 Key 均返回 401。独立 AnySeek 额外用新服务 Key 启动，旧服务 Key 返回 401。两模式仍通过 v1/v2、原件字节、固定来源和定位、跨工作区拒绝与撤回验证。
- 就绪只反映依赖状态。验收使用已配套的 SQLite、原件与 AnySeek 数据，并逐项复验样本。独立场景的原服务根仍保留供恢复 API 使用，源根丢失后从异地备份恢复、跨形态、Windows 原生、生产、S3 和断电场景均未执行。

```sh
cargo --config 'profile.dev.package.origence.codegen-units=256' build --offline --locked --bin origence -j 1
cargo build --offline --locked --manifest-path /path/to/pinned/anyseek/Cargo.toml \
  --no-default-features --bin anyseek_server -j 1
python3 tools/private_archive_smoke.py --paired-backup --binary target/debug/origence
python3 tools/private_archive_smoke.py --paired-backup --binary target/debug/origence \
  --anyseek-binary /path/to/pinned/anyseek/target/debug/anyseek_server
```

两条冒烟、`cargo fmt --all -- --check`、Python 语法与中英文 PowerShell 操作块一致性检查、`git diff --check` 通过。运行 `cargo --config 'profile.dev.package.origence.codegen-units=256' clippy --offline --locked --bin origence -j 1 -- -D warnings` 时，环境在检查 `read-fonts` 依赖时以 SIGKILL 终止编译。Rust 源码、依赖和工作流与复核起点相同，该 head 的 [Origence CI](https://github.com/TheLudlows/Origence/actions/runs/47985198927) 已通过。

## 2026-12-07 · 知识文档上传进度

基线 `be9faf51f823db0b8a807f617963b121312cde9f`。在 Linux 使用 Rust 1.98.0、Node.js 24.22.1、Chromium 和隔离合成工作区。

- `ui/scripts/check-key-management-browser.cjs` 在真实 Origence 和嵌入式 AnySeek 上通过。成员上传 Markdown 和有文本层的 PDF 到不同知识库，关闭弹窗后读到各自的发布版本并按库检索。损坏的 PDF 显示处理失败且未进入目录。管理员上传 Text，随后验证更新、历史恢复与原始文件逐字节读回。
- `tools/knowledge_review_smoke.py --browser` 验证文件送审、草稿状态、审批和显式发布。`ui/scripts/check-knowledge-job-browser.cjs` 在合成 HTTP 夹具上验证原任务重试、固定版本链接与乱序状态响应。
- `npm --prefix ui test` 的 30 项测试通过，覆盖上传、入队、关闭弹窗后继续跟踪、发布刷新和失败、取消、替代终态。Rust 格式、严格全目标 Clippy 和 diff 检查通过。本地验证使用 Linux。

## 2026-12-08 · 文档多维适用标签（#237）

基线为 #250 的 `8917e78e9c56d0a5c31aee596b3651f2577416b9`。本次使用 Linux、Rust 1.98.0、Node 24.22.1、Chromium 156.0.8078.79、全新合成库及本机向量模型替身。独立模式以 `--no-default-features --features host` 构建 Origence 并接入固定的 AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`。

- `tools/knowledge_review_smoke.py` 在两种部署都通过真实 HTTP 与 MCP。覆盖 `environment` 和 `region`、同维度 OR 与跨维度 AND、缺维度、空对象、错误标识、同工作区不同 Key、跨工作区拒绝、精确历史版本、撤回和重开。向量与混合检索验证筛选先于原生 Top 100 及路由 Top 1。
- `tools/mcp_smoke.py` 在两种部署都通过实时工具目录、严格参数 schema、错误处理和重开。
- 两种部署追加 `--browser` 都通过现有真实控制台旅程。由 API 设置的 `region` 在控制台修改环境时保留，恢复稿仍须重新选择。
- `cargo test --locked --offline --test local -j 1 knowledge_review::` 通过 3 项，覆盖拒绝省略、明确保留和清除、发布失败后恢复。格式、严格全目标 Clippy 和 UI 30 项测试通过。
- 独立模式按 #252 `290cebd3203a3ffacadfc3fb831b339033242956` 执行组合专项。默认直写 409，显式送审和强制评审省略标签均为 422。两条送审路径都保留 v1，显式选择并批准发布后才更新 v2。组合范围是目录同步文件处理与真实知识 HTTP 接口。Windows、真实外部模型和生产未运行。

## 2026-12-08 · 知识文档适用环境（#237 历史候选）

基线 `3441f13ef2b6ba97f30395756e342d1b71d2b247`。本节保留早期环境专用候选的实测记录。

- Linux Rust 1.98.0 的锁定开发构建。两种模式用同一 Origence 二进制，分别启用嵌入式 AnySeek 和固定版本的独立 HTTP 进程。构建独立服务使用 AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba` 的 `cargo build --locked --offline --no-default-features --bin anyseek_server`。
- `python3 tools/knowledge_review_smoke.py --binary "$ORIGENCE_BIN"` 与 `python3 tools/anyseek_smoke.py --anyseek-binary "$ANYSEEK_BIN" --run python3 tools/knowledge_review_smoke.py --binary "$ORIGENCE_BIN"` 均通过。合成用例覆盖标注授权、批准未发布、范围切换、竞争稿失败、历史回读、撤回、普通直写拒绝、恢复不继承旧范围及同库重开。独立模式断言 AnySeek 的词法查询经过真实 HTTP。
- 两种模式在相同冒烟命令追加 `--browser` 均通过。真实 Chromium 覆盖作者标注、审核人确认、显式发布、切换适用范围和读者检索；控制台 `npm test` 为 30 项通过。嵌入式 `tools/mcp_smoke.py --local --binary "$ORIGENCE_BIN"` 校验兼容与枚举 schema。
- `cargo test --locked --offline --test local knowledge_review:: -j 2` 为 2 项通过。真实嵌入式索引关闭后失败的范围更新保留 v1 条件，重启重试成功后才对 v2 生效。`cargo fmt --all -- --check` 和 `cargo clippy --locked --offline --all-targets -j 2 -- -D warnings` 通过。未运行 Windows 或外部模型对照。

## 2026-12-07 · 知识正文 Markdown 预览

基于 GitHub 主干 `be9faf51f823db0b8a807f617963b121312cde9f`。Linux x86_64、Node 24.22.3、Rust 1.98.0、嵌入式 AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`。文档详情只读出已授权版本的原始成功入库格式；恢复复用原来源，格式未知时不推断。不改原文、写入、索引、引用定位和下载。

- `npm --prefix ui run check`、`npm --prefix ui test`（30 项）、`cargo fmt --all -- --check`、`cargo clippy --locked --offline --lib --bins --test local -- -D warnings` 通过。新增的格式查询只访问 `oc_jobs`，沿用同一授权回读事务，不新增表、索引或跨表查询。
- 用 `node ui/scripts/check-asset-tabs-browser.cjs` 验证 320/375/736/1024px 明暗两种主题。在应用与回环合成上游间覆盖标题、列表、表格、代码和链接、无图片请求、原文 CRLF 与 Unicode 字符串相同、Text/PDF 不渲染、原始来源和键盘交互。
- `python3 tools/knowledge_review_smoke.py --browser --binary <origence>` 在真实新建嵌入式宿主覆盖作者/管理员/阅读者流程，发布后当前版本 80、固定旧版 100 均渲染，原文与提交逐字相等，撤回后不再命中。无 `--browser` 的同一脚本核对三种格式及会员、管理员读取。 `python3 tools/ui_smoke.py --binary <origence> --ui-entry ui/dist/server.js` 验证上传 Markdown v1 → Text v2 → 恢复为 Markdown v3，v1/v3 的原字节、哈希与来源一致，异空间历史读取 404。已审记忆晋升的既有 `reviewed_promotion_publishes_an_independent_knowledge_version` 回归通过。

实际浏览器及后端验收限于 Linux 和嵌入式宿主，未运行真实独立 AnySeek、Windows 原生浏览器或远端 CI。本轮未使用真实用户数据。

## 2026-12-07 · #246 会话记忆候选与显式更正

基线 `98edfa43cee6f706a181aeb102e55e18f980ea04`。Windows 10.0.22631、Rust 1.98.0、嵌入式 AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`。每组使用独立合成新库。

在固定主干上，Claude Code 2.1.337 通过 `mcp_call` 调用 `context_private_memory_save`，同一身份从 41/v1 更正为 27/v2。新开 Claude Code 和 Codex CLI 0.174.0 会话，分别通过 `mcp_call` 和 `mcpServer/tool/call` 调用 `context_private_memory_recall`。同一逻辑 Key 下，两端实际工具结果都只返回同一 ID 的 v2，正文逐字相同。召回只发送主题词，不带新旧值。直接调用客户端的原生工具接口，未运行生成模型。脱敏结果 SHA-256 `9d7f6029b65422708fdbc3e2f567594899a132ae1c78605f0fe659f97f4ae249`。

候选对照使用本机 Qwen3-1.7B Q8_0，温度 0，权重 SHA-256 `061b54daade076b5d3362dac252678d17da8c68f07560be70818cace6590cb1a`，归档向量使用回环 `bge-m3`。先固定 16 条合成问答，再用 8 条新问答复核。两份输入 SHA-256 分别为 `97fef3a8979016f5038d46197567f63a0b80a3cadbb8aab232bbec3135f594a4` 和 `ee55d3936a30c2cb712f0ef28400847c0f496d7df70dbfe64b8a08584142b30c`。更严格的提示词曾丢失简短决定或其适用条件。最终改动只增加问候、寒暄和应答语的排除要求。

| 真实归档提取结果 | 基线 | 改版 |
| --- | ---: | ---: |
| 问候误提 | 5/6 | 0/6 |
| 一次性指令误提 | 4/6 | 3/6 |
| 一句话长期决定完整保留 | 6/6 | 6/6 |
| 混合问答保留决定且无附加误提 | 4/6 | 4/6 |

两版各 24 条问答均能逐字回读，确认前 Search 和 Recall 均为空。显式确认同一条合成决定后，两入口只返回对应记忆，原问答仍完整。两版均保留了所有 6 条混合问答中的长期决定，其中 2 条仍额外误提。实际 HTTP/MCP 结果 SHA-256 分别为 `909a5c18e1e1b62583f58d1e321a4ee2d964b22e867685d6d57e591eaf18d9fe` 和 `28d939d101226a48e05d0dbefa3b1bf4496934ecc66652fc04506b260ced7f60`。

- `cargo +1.98.0 build --locked --offline --bin origence -j 4`、`cargo +1.98.0 clippy --locked --offline --lib --bins --test local -j 4 -- -D warnings`、`cargo +1.98.0 fmt --all -- --check` 和 `git diff --check` 均退出 0。构建和检查使用隔离输出目录。
- `cargo +1.98.0 test --locked --offline --test local -j 4 -- workspace_archive_extracts_once_across_restart_and_rotation private_memory_tools_use_only_the_authenticated_member_and_current_version selected_memory_draft_is_private_editable_and_retries_without_publishing --test-threads=1` 退出 0，3 项通过，203 项过滤。本机只测试了 Windows 嵌入式模式、这组冻结问答和这一提取模型。

## 2026-12-06 · #241 客户端归档补投与冷态计时

基于 `ea7ac14ec4c7c72489db3b32b0cab0acd3d22cce`。Windows 10.0.22631、Rust 1.98.0、Node 24.15.0、嵌入式 AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`。Claude Code 2.1.336 和 Codex 0.174.0 使用回环 Qwen3-1.7B Q8_0 完成实际对话，`bge-m3` 生成归档向量。每个场景使用独立合成新库。

- 原版 Claude Code 冷态直连生成了完整答案，退出后未读到服务端归档。改版两个客户端分别在各自新库直连，首轮归档各一条，读回的问答与客户端逐字一致。最终样本的服务端归档耗时分别为 1433 ms 和 1403 ms。
- 在回环转发层丢弃一次服务端成功回执，并在首个 Claude Code 进程退出前保持该轮回执不可达。重新打开客户端后，下一条用户提示在向模型发送请求前补投旧轮次。原幂等键、完整回执、归档 ID、来源 ID 和提取作业 ID 均一致，原问答只出现一次。
- 试测中较慢的首次归档样本耗时 5976 ms，其中向量计算 4527 ms、词项计算 1226 ms、集合准备 174 ms。最终 Hook 外层上限采用 10 秒，`Stop` 与待发提示补投中的 HTTP 请求共用 8 秒，`SessionEnd` HTTP 预算为 2 秒。模型驻留状态未强制统一，样本用于定位阶段与调整测试预算。
- `cargo +1.98.0 build --locked --offline --bin origence -j 4`、`cargo +1.98.0 clippy --locked --offline --lib --bins --test local -j 4 -- -D warnings` 和 `cargo +1.98.0 fmt --all -- --check` 均退出 0。`cargo +1.98.0 test --locked --offline --test local -j 4 turn_sync:: -- --test-threads=1` 与定向 `session_feedback::session_turn_and_feedback_replays_are_immutable_and_side_effect_free` 各 1 项通过。
- `node --disable-warning=ExperimentalWarning --test tools/plugin-hook.test.mjs tools/knowledge-upload.test.mjs` 6 项通过。插件清单检查、回环共享截止时间探针与 `git diff --check` 通过。本轮验证限于 Windows 嵌入式宿主及合成新库。

## 2026-12-06 · #241 会话记忆确认入库

基于主干 `0b79442`，Linux x86_64、Rust 1.98.0、Node 24.22.3。归档与模型提取照常运行，未确认候选不创建记忆或保存作业。选中的候选由同一逻辑 Key 通过 Retain 确认，复用既有持久发布；不修改已有记忆或原始会话。唯一修改的业务查询按同一工作区读取 `oc_jobs` 中完成的提取作业，保留既有源引用；未增加 JOIN 或跨表子查询。

- `cargo test --locked --offline --test local -j 2 -- workspace_access::`：6 项通过，包含重启、Key 轮换、提交前不可召回、并发确认去重、异 Key 隔离及撤回不复活。
- `cargo test --locked --offline --test local -j 2 -- selected_memory_draft_is_private_editable_and_retries_without_publishing`：1 项通过，真实嵌入式 AnySeek、合成模型端点和实际 HTTP 确认入口，保留单独的知识晋升路径。
- `python -B tools/mcp_smoke.py --local --binary <binary>`、`npm --prefix ui test`（30 项）、`cargo clippy --locked --offline --lib --bins --test local -j 2 -- -D warnings` 与格式、差异检查通过。控制台由成员确认，部署管理员仍只检查会话候选。
- 本地结果不替代 Windows、独立 AnySeek、真实模型或双原生客户端的验收。

## 2026-12-06 · 启动自动读取配置与固定数据目录

基于主干 `4c4e062` 及当前修改，Windows、Rust 1.98.0、MSVC x64。`origence` 在线程启动前加载当前工作目录的 `.env`，保留命令参数和已有环境变量优先级；UI 直接启动与 npm 启动共用配置加载，移除 npm 脚本的重复加载参数。未修改 SQL、存储格式、Worker、取消或关闭语义。

- `cargo test --locked --offline --test local local_app::cli_ -j4` 退出 0：3 项通过、203 项过滤。真实嵌入式宿主在新临时库上覆盖 `.env`、环境变量、命令参数三层目录选择，每种方式启动两次并核对同一管理员凭据；目录含中文和空格。另验证缺少 `.env` 的 CLI 行为以及错误配置不泄露内容、不创建默认库。
- `cargo clippy --locked --offline --lib --bins --test local --test anyseek -j4 -- -D warnings`、`cargo fmt --all -- --check`、`git diff --check` 均通过。`cargo update -p origence --offline` 更新锁文件，新增仅供 host 使用的 `dotenvy`。
- `npm.cmd --prefix ui test` 退出 0，TypeScript 构建与 30 项测试通过。扩展现有直接启动测试，验证共享根目录配置、UI 配置覆盖、环境覆盖和禁用管理员登录；首次运行发现 Windows 临时目录清理先于子进程退出，修正清理顺序后定向测试及完整 UI 测试均通过。
- 用当前构建直接运行 `origence serve --local` 和 `node dist/server.js`，未向子进程传入 `OC_DATA_DIR` 或 `--data-dir`，由程序读取根目录 `.env` 指定的现有目录。API 就绪、UI 页面、管理员登录与工作空间列表接口均返回 200；旧实例数据未迁移、删除或覆盖。

本次未运行 Linux、完整 Rust 测试集或真实模型验收。历史验证保持原样。

## 2026-12-05 · PR #240 检视与主干集成

实现提交 `bfe681d`，基于主干 `f458ee7`；`5fb0704` 更新归档冒烟断言。检视发现未绑定资产的 `consolidate_memory` 和 `semantic_extract` 作业结果缺少同工作区 Key 隔离。扩展已有事实归纳和语义提取测试，修复前分别复现失败；现按创建凭据解析稳定逻辑 Key，在原存储事务内校验，保留轮换访问。经验回归同时核对另一个 Key 可读共享知识、不可读私有经验、来源、作业和召回结果。未新增生产依赖或 Worker。

Windows、Rust 1.98.0、Visual Studio 2026 x64，沿用下节的 `CARGO_HOME` 和 `CARGO_TARGET_DIR`。`cargo +1.98.0 test --quiet --locked --offline --lib --test local --test memory-consolidation -j 2 -- --test-threads=2` 退出 0：211 项单元、204 项 local、7 项归纳测试全部通过。主干新增的两项 local 测试一并通过。`npm.cmd --prefix ui test` 通过 30 项及 TypeScript 构建。默认和 `--no-default-features --features host` 两种模式的 `cargo +1.98.0 clippy --quiet --locked --offline --all-targets -j 2 -- -D warnings` 均退出 0；格式检查、`git diff --check` 和二进制构建通过。

使用 Python 3.11.17、`CARGO_NET_OFFLINE=true` 与嵌入式真实引擎执行 `python -B tools/mcp_smoke.py --local --binary .local/issue-218-target/debug/origence.exe`，退出 0，覆盖真实 HTTP/MCP schema、统一记忆召回、知识库及评审、CLI、撤销凭据和重启。移除旧 `archive_candidate` 与 `include_memory_candidates` 断言，校验新状态字段和召回证据引用。`python -B tools/private_archive_smoke.py --binary .local/issue-218-target/debug/origence.exe` 退出 0，覆盖归档隔离、完整性、恢复与配套还原。首次运行在系统临时目录遇到 Windows 路径长度错误；将 `TEMP`、`TMP` 设为 `\\?\D:\code\Origence\.local\t` 后原脚本完整通过。

首次 [Linux CI](https://github.com/TheLudlows/Origence/actions/runs/47536410332) 的严格 Clippy、默认功能测试及嵌入式启动/重启通过；归档冒烟失败于列表新增 `memory_extraction` 后与单条详情的旧全对象相等断言。`5fb0704` 保留完整问答比较并单独核对提取作业 ID。修复后的完整 Linux/Windows CI 结果以 PR 检查为准，不能把首次运行后续跳过的独立引擎步骤记为通过。

手工复核新增 SQL：分别读取 `oc_jobs` 和 `oc_api_keys`，在同一事务组合，无 JOIN 或跨表相关子查询。保留部署管理员检查例外、知识晋升审核与显式发布、私有原始来源隔离。没有切换运行实例、迁移数据库或提交本地数据目录。

## 2026-12-05 · 按 Key 独享记忆与自动保存

基于 `a20e58e` 及本地修改，纠正此前 UI 说明所依据的共享记忆边界：记忆及经验归稳定逻辑 Key，知识库在工作区共享。会话提取自动登记独立来源、记忆与保存作业，不再等待候选确认；移除 Retain 的 `archive_candidate` 分支，MCP 使用 `include_memory_status`。目录、精确回读、搜索、上下文、作业及原始记忆来源检查归属；结构化身份槽按 Key 区分，经验去重也只比较同一 Key。统一召回补齐 `evidence` 与 `authored`，精确身份在候选上限前过滤，最终事务复核版本与权限。管理员保留检查及撤回，移除无归属的新建记忆入口。晋升后的知识仍可由工作区成员读取，原始私有记忆及来源引用不因此开放。

Windows、Rust `1.98.0`、Visual Studio 2026 x64、Node.js `v24.15.0`。在开发环境中设置 `CARGO_HOME=D:\code\Origence\.local\issue-202-cargo`、`CARGO_TARGET_DIR=D:\code\Origence\.local\issue-218-target`，执行 `cargo +1.98.0 test --quiet --locked --offline --lib --test local --test memory-consolidation -j 2 -- --test-threads=2`，退出 0：211 项单元测试、202 项本地集成测试及 7 项记忆归纳测试全部通过。覆盖公开 Service 调用、HTTP、MCP、自动保存、重启及轮换、同 workspace 不同 Key 的读取/检索隔离、身份独立占位、撤回保留问答、知识晋升与共享后的来源隔离。沿用并更新现有回归，不保留旧的候选确认共享断言；补充旧共享索引拒绝和 authored 精确筛选的回归。

`npm.cmd --prefix ui test` 退出 0，含 TypeScript 构建及 30 项 UI 测试；本地 Playwright/Chrome 夹具在 1440px 亮色和 375px 暗色检查卡片、自动保存说明、记忆正文、安全文本、长文本换行、无横向溢出、返回焦点和无未处理浏览器错误，均通过。`cargo +1.98.0 fmt --all -- --check`、`git diff --check` 通过。严格检查 `cargo +1.98.0 clippy --quiet --locked --offline --all-targets -j 2 -- -D warnings` 及追加 `--no-default-features --features host` 的同一检查均退出 0；最后的工具描述及无用参数清理再次执行相同检查。未新增依赖、独立 Worker 或模型重试循环，取消与关闭保证未改动。

已人工展开检查新增及修改的 SQL、include 的 schema 与批量读取列片段：查询逐个读取 `oc_assets`、`oc_api_keys`、`oc_long_term_memories`、`oc_long_term_memory_facts`、`oc_versions` 或 `oc_jobs`，在同一适配器事务中关联，没有 JOIN、跨表相关子查询或中间提交。新库 schema 使用所有者身份索引；旧结构被严格拒绝，不自动改表、转换数据或重放旧候选。现有 `.data`、`.data2`、运行实例和凭据未切换。

限制：行为测试使用 Windows 和嵌入式真实 AnySeek；独立宿主模式完成全目标静态检查，未在本轮运行独立 AnySeek 行为测试。WSL 仅有 `docker-desktop` 发行版，实查无 `cargo`、`rustc` 或 `cc`；Docker daemon 未提供 Windows 管道，因此本轮没有 Linux 行为测试。没有对现有数据库执行迁移或自动发布其历史候选。

## 2026-12-05 · 会话阅读与记忆候选说明

基于 `a20e58e` 的本地 UI 变更。会话列表改为客户端卡片，详情区分轮次、提问、回答与归档时间；管理员的记忆提取回执改为状态摘要、可展开候选正文与保留的原始回执。已发布记忆的空状态解释候选确认与发布步骤。同步中英文 UI README 和 STATUS。不新增依赖、SQL、API 或发布权限，不自动确认私有候选。

Windows、Node.js `v24.15.0`、Rust `1.98.0`：`npm.cmd --prefix ui test` 退出 0，TypeScript 构建及 30 项测试全部通过。扩展现有会话测试验证候选正文、未发布说明、提取失败与不可信文本的安全展示，保留分页失败重试和返回焦点断言，未新增重复测试。`cargo +1.98.0 fmt --all -- --check` 和 `git diff --check` 退出 0。在 Visual Studio 2026 x64 开发环境中，设置 `CARGO_HOME=D:\code\Origence\.local\issue-202-cargo`、`CARGO_TARGET_DIR=D:\code\Origence\.local\issue-218-target` 后，`cargo +1.98.0 clippy --locked --offline --lib --bins -j 2 -- -D warnings` 退出 0。

使用现有本地 Playwright 与 Chrome，通过真实 UI 代理和回环合成 HTTP 夹具检查 1440px 亮色、375px 暗色布局：卡片打开、候选展开、长标识及多语言文本换行、无横向溢出、返回焦点和浏览器无未处理错误均通过，并检查页面截图。候选载荷使用合成夹具；未进行真实候选确认发布，也未运行 Linux 浏览器检查或新增 Rust 行为测试（本次仅修改前端展示）。本机当前工作区只读排查确认：两轮归档均有已完成、`outcome=awaiting_retain` 的提取作业，已发布记忆目录为空。此次检查未修改这些归档、候选或记忆。

## 2026-12-05 · 控制台入口名称

基于 `47da003241e6e79ac02468aa94da21c46e701c3c` 的本地 UI 文案变更：管理员入口改为「内容管理」和「Skill」，内容标签为「来源记录」「上传文件」「Skill 草稿」，Skill 页面标题明确为「Skill 审核与发布」。同步草稿提示及中英文 STATUS；不新增已发布 Skill 列表或更改 API、权限、发布行为。

Windows x64、Node.js 24.15.0、Rust 1.98.0。`npm --prefix ui test` 退出 0，含 TypeScript 构建及 30 项现有测试，全部通过；仅更新现有导航测试的旧称呼，未新增文案镜像测试。`cargo +1.98.0 fmt --all -- --check`、`cargo +1.98.0 clippy --locked --offline --lib --bins -j 2 -- -D warnings` 和 `git diff --check` 均退出 0。Clippy 使用 MSVC 开发环境及隔离依赖缓存；未追加 Rust 行为测试，未新增 SQL。UI 构建已由当前本机控制台提供，本次没有另跑浏览器自动化。

## 2026-12-05 · 知识评审（#237 P0）

Linux、Rust 1.98.0、Node.js 24、全新合成工作空间。真实独立 AnySeek 固定 `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`。验证按现有工作空间权限、知识库策略、SQLite 权威作业和 AnySeek 发布执行。已发布的旧版保留其原来源权限。Linux Chromium 验证作者提交、管理方按库设置策略与审核、作者显式发布，以及另一成员看到 100→80 的当前版本、读取固定旧版、撤回后在新检索中排除。该浏览器流程分别通过了嵌入式和独立模式，并在服务提交策略后丢弃一次 HTTP 回执。重试使用原幂等键和同一策略版本。

- `python3 tools/knowledge_review_smoke.py --binary <embedded>` 或 `python3 tools/anyseek_smoke.py --anyseek-binary <pinned-anyseek_server> --run python3 tools/knowledge_review_smoke.py --binary <host-only>`。HTTP、上传 CLI 和真实 MCP 覆盖 Text、Markdown、带文本层 PDF 的首次入库和更新，强制策略、跨空间和同空间其他成员隔离、旧批准失效、原始附件、同范围同日期的疑似冲突以及发布与撤回。
- 用上述宿主分别运行 `CHROMIUM=<chromium> NODE_PATH=<Playwright node_modules> python3 tools/knowledge_review_smoke.py --browser --binary <origence>`。独立模式沿用同一 AnySeek 夹具与命令。
- `cargo test --locked --offline --test local knowledge_review::` 和独立模式的 `cargo test --locked --offline --no-default-features --features host --test anyseek knowledge_review:: -- --include-ignored --test-threads=1` 使用实际 AnySeek 复验抢占、丢回执、取消作业和重启。嵌入式模式关闭真实索引再重开，同一作业恢复并只创建一个新版本。独立模式用现有代理在写入失败及原生写入后变更策略时断言保持旧版。Windows 浏览器专项、真实模型质量和企业目标环境单列。
- Linux 双模式的 6 个新文档合成观察中，批准响应到首次按库命中为 178–221 ms，紧接着的显式发布请求到命中为 163–198 ms，撤回请求到新检索无命中为 26–88 ms。批准后立即发起显式发布，发布测量包含约 120 ms 作业轮询。这些回环观察没有性能基线或 SLO。

## 2026-12-05 · 客户端本地文件上传（#218 B2）

服务基线 `414f44130a903427d0d861fe65cf67d96439c728`，独立 AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`。Linux、Node.js 24.22.1、Claude Code 2.1.330 与 Codex 0.171.0。在两种运行模式下分别用新的合成工作空间和回环 HTTP，执行 `./bin/origence-setup upload --file <合成 Markdown> --knowledge-base <目标库 UUID>`。同请求复用原文件、来源、文档和作业 ID。指定异空间库、无效 Key 或不匹配的工作空间时，命令在本机读文件前返回。损坏 PDF 的作业失败，文档没有可见版本。

同空间另一成员用两个原生客户端的 MCP 按库检索并回读该命令上传的固定版本。通过回执的原文件路径回读的字节与源文件一致。相同文件上传到另一库获得独立来源，撤回原文件只移除目标库中的对应文档。客户端模型使用本机替身。Windows 上传命令和真实模型任务待验。

`node --disable-warning=ExperimentalWarning --test tools/plugin-hook.test.mjs tools/knowledge-upload.test.mjs` 共 6 项通过，包括丢失提交响应后复用幂等键、无权限时不发送文件，以及失败作业不返回发布回执。两个 Origence 服务构建分别使用 `cargo build --locked --offline --bin origence -j 4` 和 `cargo build --locked --offline --no-default-features --features host --bin origence -j 4`。

## 2026-12-08 · 手动目录增量同步（#251 接入）

基线 Origence `522e19e84b40aede774d6e0c09e37b425771991a`，AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`，Linux Rust 1.98.0。运行同一 Origence 构建，分别连接其嵌入式引擎和新建的独立 AnySeek HTTP 服务。使用合成文件和工作空间。

```bash
python3 tools/directory_sync_smoke.py --binary "$ORIGENCE_BIN"
python3 tools/anyseek_smoke.py --anyseek-binary "$ANYSEEK_BIN" --run \
  python3 tools/directory_sync_smoke.py --binary "$ORIGENCE_BIN"
```

双模式通过。覆盖目录首次、重复无写入、同资产增量、新增、回执在 v2 发布后重放、损坏 PDF 维持旧版、旧字节回滚成新版本、符号链接跳过、源缺失不撤回、异工作空间拒绝、同空间不同凭据拒绝复用状态、可选及强制评审、同一被拒稿件更正、同库重开。状态文件与逻辑 Key 绑定。Windows 未验，Key 轮换见下项。

SaaS 候选为 GitHub Issues 的单个显式仓库。合成上游以仓库 ID 和 issue ID 标识来源，排除混入列表的 PR，验证第二页限流后从同一游标重试、改标题后沿用 Origence 资产，及第二页权限拒绝后不交付部分快照。下游使用真实 Origence。已发布副本继续遵守 Origence 的权限与来源规则，测试中源端拒绝阻止新入库，随后由原作者显式撤回才隐藏旧副本。真正的 SaaS 连接及源权限丢失要否自动撤回已有副本仍待独立决定。仅核对公开契约。[Issues 端点](https://docs.github.com/en/rest/issues/issues#list-repository-issues) · [分页](https://docs.github.com/en/rest/using-the-rest-api/using-pagination-in-the-rest-api)

### 目录同步的 Key 轮换补验

候选 `bc5e975484509f8a7deeb59e82875b06cf52b7a2` 的实际结果是在首次发布后轮换 Key，旧 token 返回 401，新 token 可读原资产，但同步拒绝新的物理凭据 ID。修复复用了服务端授权的逻辑 Key 和原有幂等范围。`/v1/whoami` 保留物理凭据 `id`，另返回当前成员自己的稳定 `logical_key_id`。

以上两条 Linux 冒烟命令复跑通过。新 token 对相同文件不发写请求，内容变化沿用原来源 ID、资产和目标库。已发布但写入回执丢失后再次轮换，重放仍返回原 v2。不同逻辑 Key 拒绝复用状态。预览状态只在旧 ID 等于当前凭据 ID 或逻辑 Key ID 时自动升级，后者对应首次签发的凭据。实际移动了状态文件，来源 ID 保持；改目录路径后旧状态被拒绝。跨机器复制未实测。

Windows 待验的最小命令使用已有 MSVC 构建环境和 Python 3。

```powershell
cargo +1.98.0-x86_64-pc-windows-msvc build --locked --bin origence
py -3 .\tools\directory_sync_smoke.py --binary .\target\debug\origence.exe
```

GitHub Issues 源撤权的两个产品选择是暂停接入并保留已有发布，或把持续源授权作为可见性的前提。前者符合现有合成验证。后者可复用显式来源撤回和下游可见性校验，仍需真实连接器明确判定撤权并关联对应的发布来源。当前系统没有自动进行源端撤权传播。此次补验没有连接真实 SaaS。

## 2026-12-04 · 晋升文档的发布后复查（#218 D4）

基于 [#235](https://github.com/TheLudlows/Origence/pull/235) 的 `1e1bb578c8a86cbe63c4a92df5cff6c235689e45`。原控制台转发没有放行晋升请求，成员与管理员回归均复现 404。加入明确的方法和路径后，`npm --prefix ui test` 的 30 项测试通过，成员 Cookie 仍不能调用管理员审阅。

在 Linux 用真实控制台代理、Origence HTTP、临时库和本机模型替身分别验证嵌入式和独立 AnySeek。A 成文并提交修订，管理员登录后审批，A 发布。B 在发布后重新登录并按库查询，Search 和 Context Bundle 返回相同的文档版本、分块、来源事件和定位信息。源更正、撤回后 B 仍可复查文档，失效原引用被排除。文档单独撤回后，两条检索及固定版本读取均排除结果。原 C2 集成夹具补验两条召回结果的引用一致性，保留原审核、撤回竞态和幂等断言。嵌入式 C2 定向和固定版本独立 AnySeek 的 17 项 host smoke 通过。格式检查和两种模式对应测试目标的严格 Clippy 通过。

转发补丁 `b82fd9f` 的证据仅覆盖控制台会话和 HTTP。后续 Chromium 验收使用现有页面和合成模型。成员 A 从固定版本选库、确认披露、编辑并提交修订 2。管理员在另一工作空间查不到该草稿，切到正确空间后审核修订 2。A 刷新后显式发布。成员 B 新登录后按库打开固定文档版本和获准的原记忆引用，但共享读权限不显示晋升入口。源撤回后文档保持可查，原记忆引用消失，单独撤回文档后新检索无命中。

- 本机安装 Playwright 和 Chromium 后，`npm --prefix ui test` 构建控制台并运行 30 项 UI 测试。通过 `CHROMIUM=<chromium> NODE_PATH=<含 Playwright 的 node_modules> python3 tools/promotion_browser_smoke.py --binary <origence>` 运行嵌入式 Chromium 旅程。
- 用 `python3 tools/anyseek_smoke.py --anyseek-binary <pinned-anyseek_server> --cargo-tests --run python3 tools/promotion_browser_smoke.py --binary <host-only-origence>` 运行独立 AnySeek 的 host suite 与相同 Chromium 旅程，17 项 host 测试和浏览器旅程均通过。复用相同的 `CHROMIUM` 和 `NODE_PATH`。
- `cargo test --locked --offline --lib --test local -j 2 -- --test-threads=4` 通过 211 项单元测试和 200 项集成测试。默认和仅 SQLite 全目标严格 Clippy 通过。

真实 Agent、真实模型和 D4 中其余发布后召回组合仍待验收。

## 2026-12-04 · 记忆晋升审核与发布（#218 C2）

基于 [#233](https://github.com/TheLudlows/Origence/pull/233) 的 `21bd915d60d69b67d809a25f62a5dadec9db1000`。Linux、Rust 1.98.0、新数据库、真实回环 HTTP 和本机模型替身。

- `cargo test --locked --offline --lib --test local -j 2 -- --test-threads=4` 通过 211 项单元测试和 200 项集成测试。通过 HTTP 与 Rust 服务入口并发提交确认复用同一发布作业，覆盖拒绝、取消、旧审核修订、未经授权审核、目标库归属、普通入库拒绝接管未发布的晋升条目，以及发布、源更正与撤回、独立文档撤回和私有来源隔离。
- `python3 tools/anyseek_smoke.py --anyseek-binary <anyseek_server> --cargo-tests` 对独立 AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba` 通过 17 项测试。C2 用例覆盖相同流程，并暂停在 AnySeek 确认索引写入之后、SQLite 可见版本提交之前。此时与撤回来源后，另一个成员都无法读取或召回暂存文档。
- `cargo fmt --all -- --check`、默认全目标、仅 `host` 的 `anyseek` 目标及仅 SQLite 全目标严格 Clippy 通过。

C2 为叠加在 C1 上的草稿，常规 CI 仅对目标为 main 的 PR 触发。Windows C2、控制台、真实客户端及真实模型专项待验。

## 2026-12-04 · 记忆晋升草稿（#218 C1）

基线 `57cc76d78096c3de2ef3865dce97bffd44723bb1`。Linux、Rust 1.98.0、合成新库、真实回环 HTTP 和本机模型替身。嵌入式与独立 AnySeek 共用同一套 C1 HTTP 断言。

- 嵌入式 `cargo test --locked --offline --test local -j 2 memory_promotion::selected_memory_draft_is_private_editable_and_retries_without_publishing -- --exact` 通过。
- 独立 AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`。以现有冒烟夹具启动独立进程，`python3 tools/anyseek_smoke.py --anyseek-binary <anyseek_server> --run bash -c 'cargo test --locked --offline --no-default-features --features host --test anyseek -j 2 memory_promotion::real_anyseek_memory_promotion -- --ignored --exact'` 通过。现有 host smoke 也会执行该用例。
- 两种模式均验证了真实归档与 Retain、成员与目标库隔离、显式披露、精确来源版本及错误正文哈希、模型仅收到选定记忆、失败后按原作业重试、编辑幂等和修订冲突。模型调用期间撤回来源时拒绝落稿，撤回后拒绝成员读取、编辑和重新成文。原始归档仍可读取，草稿不进入知识目录、Search 或 Context Bundle。
- `cargo fmt --all -- --check`、默认 `local` 和仅 `host` 的 `anyseek` 测试目标严格 Clippy 通过。实现提交 `b10b690` 上，`cargo test --locked --offline --lib --test local -j 2 -- --test-threads=4` 通过 211 项库单元测试和 199 项集成测试，默认和仅 SQLite 全目标严格 Clippy 通过。
- 主干的 MCP 冒烟脚本仍有 #229 引入的 schema 字段不一致。将 [#231](https://github.com/TheLudlows/Origence/pull/231) 的 `45810bf` 脚本复制到临时目录，通过 `PYTHONPATH=tools python3 <脚本> --binary <C1 Origence> --local` 对 C1 的真实宿主复验，通过。

C1 专项验证限 Linux 成员与管理员 HTTP 入口和草稿阶段。Windows C1 专项、控制台接入、实际 Agent、真实模型及 C2 审核发布待验收。

## 2026-12-04 · 成员私有长期记忆（#218 D2）

基线 `57cc76d78096c3de2ef3865dce97bffd44723bb1`，Linux Rust 1.98.0 和全新合成库。成员私有条目复用长期记忆主题、版本表和有界词项选择。管理员通过既有部署鉴权分页检查选定工作空间。普通工作区召回、已发布的 Retain 和工作区 Identified 继续使用原有范围。

- `cargo test --locked --offline --no-default-features --features host --test local workspace_access::member_long_term_memory_is_versioned_and_scoped_through_http -- --exact` 通过。现有 `workspace_access::workspace_archive_extracts_once_across_restart_and_rotation` 和 `learning_loop::unified_long_term_memory_reuses_evidence_permissions_and_recall` 各一项通过。
- `cargo fmt --all -- --check`、`cargo clippy --locked --offline --no-default-features --features host --lib --bin origence --test local -j 3 -- -D warnings` 和仅 `sqlite` 的库 Clippy 通过。
- 独立 AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba` 的环回 HTTP 合成复验通过。两个成员分别写同一事实身份，另一成员及外空间读取返回 404，已发布召回零命中。部署管理员分页取得两条，仅持成员 Key 访问管理员目录返回 401。轮换后原 Key 返回 401，新 Key 保有归属。更正到 v2、指定版本读取和同版本宿主重开通过。旧版本写入返回 409。撤回生成 v3，历史读取返回 404，另一成员的条目仍可召回。
- 同一候选重放 [D2 基线夹具](https://github.com/TheLudlows/Origence/issues/218#issuecomment-7416785014)，七条结果保持一致，覆盖工作区 Retain、私有问答/反馈及公开更正。现有 MCP 启动检查在基线和候选都因 #229 的知识库参数未进入旧夹具字段清单而失败。该轮 D2 交付为新库的 HTTP/Rust 接口。
- D2 生产代码快照 `9c4056e0ed1839dff7addd7a9f5487406727a1f1`，Linux Rust 1.98.0。以默认特性构建 `cargo build --locked --offline --bin origence --example native_fixture`，用真实 `origence serve --local` 在新目录创建嵌入式 Catalog。HTTP 私有生命周期 5 组、[Retain 基线夹具](https://github.com/TheLudlows/Origence/issues/218#issuecomment-7416785014) 7 组通过。保留宿主重开、相同逻辑 Key、公开召回和撤回对照。
- 扩展既有定向用例 `workspace_access::member_long_term_memory_is_versioned_and_scoped_through_http`，覆盖他人高分候选在返回限额前排除、同幂等键改变有效写入请求被拒、同一预期版本的两次更正恰有一次成功并读回胜者、管理员撤销后成员请求 401、其他成员与已授权的管理员读取不受影响。Search、Resolve、普通记忆 Bundle 和工作区长期召回均无私有内容。用 `cargo test --locked --offline --test local <用例名> -- --exact` 在默认配置使用真实嵌入式 Catalog，另以 `--no-default-features --features host` 走独立引擎合成替身，两种配置均通过。
- 原 #232 [Linux CI](https://github.com/TheLudlows/Origence/actions/runs/47374140591/job/145184845659) 在旧 MCP schema 清单处失败。将 #231 精确头 `45810bf5a47f76c21c931f438c3184f746cdcdc0` 的检查脚本放在工作树外，用同一 D2 嵌入式二进制执行其 `--local` 检查，通过。该精确头尚未提供私有记忆 MCP 工具。

### Streamable HTTP MCP 显式私有保存与召回

在 D2 历史头 `61f97a05bd802a7eb45cdadc8dbaa2f395444aa7` 之后，Linux Rust 1.98.0、默认嵌入式 AnySeek 和新合成库上，`cargo test --locked --offline --test local -j 2 mcp_http::` 通过四项。新增用例经真实环回 HTTP 检查工具名单、字段和必填项、未知字段拒绝、同空间两成员及跨空间隔离、写后读、轮换后的同键回执、过期版本冲突和正确更正。撤销凭据后原成员返回 401，另一成员仍能召回自己的版本。普通 Search、Resolve、Bundle 和工作区长期召回均未命中私有内容。

单独复制 [#231 精确脚本](https://github.com/TheLudlows/Origence/blob/45810bf5a47f76c21c931f438c3184f746cdcdc0/tools/mcp_smoke.py) 到工作树外运行。精确脚本因固定工具名单报 `MCP exposed unexpected tool names`；在本地副本增加两工具的字段、必填规则、私有保存的身份校验和召回可选限额校验后，嵌入式真实宿主的组合复验通过。这个结果基于两个提交和临时 schema 断言，单头 CI 仍依赖共享脚本协调。真实 Claude Code/Codex 客户端未运行。

## 2026-12-04 · 已发布 Skill 发现边界（#218 D3）

基于 [#234 初版](https://github.com/TheLudlows/Origence/commit/c4f006fab12ff18296d0b1b87cfa914b19d4572c)，Linux Rust 1.98.0。`cargo test --locked --offline --no-default-features --features host --test skill-workflow -j 2` 两项通过。真实环回 HTTP 用例通过候选、审阅和发布接口建立两个 Skill 的多版本记录。未撤回行数为 64、65、66 时，`scan_exhausted` 分别为 `false`、`true`、`true`。逐档核对稳定顺序、固定版本及扫描外排除。撤回两条记录后恢复为 `false`。同空间成员使用发现返回的地址读取固定版本，其他工作区读取同一地址返回 404。撤回包和撤回来源后仍按各自的状态校验。

`cargo test --locked --offline --test skill-workflow -j 2` 的默认特性在同一 HTTP 用例中打开真实嵌入式 AnySeek。MCP Skill 发现与两端真实客户端验收另行验证。

### Skill 的显式只读 MCP 发现

基于 #234 的 HTTP 头 `3b438c3a5200f1cb8cd8392026a277b25cd5ef34`，Linux Rust 1.98.0。只读工具 `context_skill_discover` 复用相同发现请求、服务和响应。定向 `cargo test --locked --offline --no-default-features --features host --test skill-workflow -j 2` 两项通过。既有真实 TCP 回归验证 HTTP 与 MCP 按名称和任务命中同一固定版本、用同密钥下载，排除草稿、外空间、未授权字段、越界限额，复验 package 撤回和来源撤回。

独立 AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba` 的真实宿主合成复验通过，固定版本下载、跨空间排除和两种撤回结果与 HTTP 一致。普通 MCP 搜索仍只执行既有检索。共享脚本只新增该只读工具自己的名单和 schema 断言。单独运行在旧知识库字段清单处失败，工作树外将此增量应用到 [#231 精确脚本](https://github.com/TheLudlows/Origence/blob/45810bf5a47f76c21c931f438c3184f746cdcdc0/tools/mcp_smoke.py) 后，完整 MCP 冒烟通过。另确认该脚本增量可在已应用 #232 schema 增量的临时副本上正常应用。真实客户端加载与实际任务验收仍待执行。

## 2026-12-04 · Windows CI 精简

基线 `7b09e9a24a262b6148b1c29d182d35dd7b56c16c`。Windows 作业以合并提交第一父提交核对 PR 基线。差异仅涉及 `docs/` 下的 Markdown 或根目录的 `README.md`、`README.zh-CN.md` 时跳过重型步骤。主干推送、代码或配置改动、基线无法确认和空差异走完整验证。构建脚本由选中的 Cargo 构建或测试命令生成所需的库，移除单独的库预构建。

- 解析工作流 YAML 和 PowerShell，核对四个现有作业及 Windows 步骤条件。用实际 Git 合并提交复验 10 种分类，包括中文文档、文档与代码混合、代码移动到文档目录、空差异、主干推送、基线不符，以及两个浅克隆深度。全部符合预期。
- Windows PowerShell 5.1 和 Rust 1.98.0 MSVC，使用独立构建目录与离线依赖，`cargo fmt --all -- --check` 通过。`tools/build.ps1 -Action Validate -Jobs 2 -SkipFormatCheck` 的严格 Clippy 和默认测试套件通过，其中库单元测试 211 项、`local` 集成测试 197 项。`cargo check --locked --no-default-features --features sqlite --lib -j 1` 通过。
- 在同一构建目录运行插件工作流共用的 `tools/build.ps1 -Action Build -Jobs 2`，构建成功，产出的 `origence.exe --help` 正常退出。

GitHub runner 的耗时待该分支触发工作流后测量。

## 2026-12-04 · 插件和 AnySeek CI 去重

基线 `03d812f`。Windows 只运行一轮完整的 Codex 和 Claude Code 插件验收。随后以 `127.0.0.1:0` 启动 Origence，验证系统分配端口和带鉴权的 MCP 会话读取。安装器验收仍覆盖显式配置的非默认端口。Linux 在固定 AnySeek 服务就绪后，用一次 `cargo test --locked --no-default-features --features host --test anyseek -j 2 -- --include-ignored --nocapture --test-threads=1` 执行普通和真实引擎用例，并将产出的 host 二进制交给后续远程冒烟步骤。

原生 Windows 插件验收现在由有权限的操作员从 Actions 手动运行。以 `dce5f64` 为基线解析 YAML，确认事件只剩 `workflow_dispatch`，作业和步骤配置一致。本次触发配置核验未派发 Windows 验收。

- 工作流 YAML 结构、Python 语法、6 项工具测试和 host 依赖树检查通过。核对了原有作业、安装器入口和远程冒烟的执行顺序。
- Windows Rust 1.98.0 MSVC 的 `cargo fmt --all -- --check` 和 `cargo clippy --locked --offline --all-targets -j 2 -- -D warnings` 通过。
- Windows 本地 `tools/plugin_smoke.py --binary <origence> --codex <codex> --claude <claude>` 通过完整插件验收和动态端口 MCP 探针。由于 8080 已被占用，在隔离副本中把固定端口和插件配置一起换成 53680。使用本机 Codex 0.174.0 和 Claude Code 2.1.336。此次本地验证未运行写入 Windows 用户环境的安装器验收。
- Linux 容器使用 Rust 1.98.0，从固定提交 `8b535a7e8d305b1b6c3fbe81070b7c4589690eba` 构建 AnySeek 服务。`tools/anyseek_smoke.py --anyseek-binary <anyseek_server> --cargo-tests --binary <host>` 一次通过 15 项测试，0 项忽略，HTTP/MCP 检索、历史版本、撤回和真实服务重启检查通过。GitHub runner 使用 Rust 1.99.1 构建独立服务。

同一 PR 移除独立的 `fast-check` 作业。无默认特性和仅 SQLite 的全套测试、旧存储依赖禁用检查、Rust 格式检查及 Python 工具与评测单元测试随该作业退出自动运行。Windows 作业仍编译仅 SQLite 的库，Linux 和 Windows 原生作业仍执行严格 Clippy 和默认特性测试。[删除前的 GitHub Actions 作业](https://github.com/TheLudlows/Origence/actions/runs/47362146425/job/145142251955) 通过，耗时约 3 分 20 秒，包含并行于其他作业的运行时间。

## 2026-12-04 · 原生 CI 目标精简

基线 `a93cf3a`。主 Windows 作业移除 Node 安装。Windows Clippy 只检查库、两个 CLI 和实际执行的 `local`、`core`、`anyseek`、`memory-consolidation`、`skill-workflow` 测试目标，手动基准与夹具 example 的 lint 由 Linux 全目标 Clippy 覆盖。Linux 默认特性测试显式选择其余目标，移除重复的 `anyseek` 执行，后续 host 测试仍一次执行 15 项用例。当前库没有可执行的文档测试。本轮按要求未在本机运行构建或测试，验证结果以 PR #230 的 GitHub Actions 为准。

## 2026-12-04 · Windows local 测试范围

基线 `997e137`。Windows CI 通过 `tools/build.ps1 -Action Validate -Jobs 2 -SkipFormatCheck -LocalTestFilter` 筛选 `local` 的 11 项原生回归，覆盖 SQLite 锁与释放、失败恢复与幂等、备份重开、宿主启动与关闭，以及不兼容数据库拒绝。Linux 继续执行完整 `local` 目标。Windows 仍编译完整测试目标，筛选只影响执行。本次变更按要求未在本机运行构建或测试。[GitHub Actions 检查](https://github.com/TheLudlows/Origence/pull/230/checks)

## 2026-12-04 · 本机控制台默认管理员登录

基线为 `ead454b`。Windows 上用 Node.js 24.15.0 执行 `npm --prefix ui run check` 和 `npm --prefix ui test`，全部 30 项测试通过。新增的进程测试覆盖直接启动时读取指定实例的 Key、用固定密码登录并保留无账号库的启动方式，以及显式关闭自动配置。既有测试覆盖通配监听、公开 origin 和远程 API 拒绝固定密码。

在 Windows 上直接启动重建的 UI，连接真实嵌入式 Origence，验证管理员登录、会话恢复和经 UI 转发的就绪检查。另在独立合成数据目录和隔离的安装器状态下，通过 `origence-deploy` 验证管理员与仅工作空间 Key 两种模式，随后卸载测试部署。Rust 1.98.0 MSVC 的 `cargo fmt --all -- --check` 和 `cargo clippy --locked --offline --all-targets -j 4 -- -D warnings` 均通过。本节验证未覆盖 Linux 或安装器的 Agent 流程。

在基线 `599e46d` 上重放后，Windows 上的 Rust 格式检查、全目标严格 Clippy、`npm run check` 和 30 项 UI 测试均再次通过。UI 检查在临时副本中执行。

将主干 `ebed0f5` 合并到 PR #227 的分支后，Linux 上的 `npm --prefix ui run check`、30 项 UI 测试和 Rust 格式检查通过。用重新构建的 UI、已有的本地 Origence 二进制及独立合成数据目录验证了 Chromium 管理员登录、刷新后回读会话、经 UI 转发的就绪检查，以及显式关闭后的仅工作空间 Key 模式。

## 2026-12-04 · 多知识库 MCP 合同复验（#218 B1）

基线为合入 #229 后的主干 `57cc76d78096c3de2ef3865dce97bffd44723bb1`。Linux、Rust 1.98.0、独立合成数据目录。基线脚本在实际宿主上复现 `MCP input schema fields changed`，原因是 Search、Resolve 和 Context Bundle 都新增了可空的 `knowledge_base_id`，冒烟测试仍精确匹配旧字段集合。

- 嵌入式使用 `cargo build --locked --offline --bin origence --example native_fixture -j 2`，然后执行 `python3 tools/mcp_smoke.py --binary <Origence> --local`，通过。
- 独立服务使用 `cargo build --locked --offline --no-default-features --features host --bin origence -j 2`，然后执行 `python3 tools/anyseek_smoke.py --anyseek-binary <AnySeek> --run python3 tools/mcp_smoke.py --binary <Origence>`，通过。独立 AnySeek 对应固定提交 `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`。
- 工作流 Python 工具测试 `python3 -m unittest discover -s tools -p 'test_*.py' -v` 通过 6 项。`cargo fmt --all -- --check` 和 `cargo clippy --locked --offline --bin origence --example native_fixture -j 2 -- -D warnings` 通过。

两种模式均在真实 Streamable HTTP MCP 上验证三项工具的精确 schema、两个同空间知识库的同名文档定向召回、Bundle 保留记忆路由、跨工作空间拒绝，以及现有历史版本、撤权与重开回归。

## 2026-12-04 · 工作空间命名知识库（#218 B1）

本地基线 `599e46d11a9df8045a151de0c5c85ac35845e99b`，测试实际工作树和新建合成数据库。沿用固定的 AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`。复核了当前 schema、建库和列库、文档归属、排名候选以及最终归属核验的执行 SQL。每条查询只读取一个关系，按工作空间绑定参数，候选关联与来源复核留在原授权事务内。

Windows 上 Rust 1.98.0 MSVC 的 `cargo fmt --all -- --check`、`cargo clippy --locked --offline --all-targets -j 4 -- -D warnings` 和 `cargo clippy --locked --offline --no-default-features --features sqlite --all-targets -j 4 -- -D warnings` 通过。`cargo test --locked --offline --lib --test local -j 4 -- --test-threads=4` 通过 211 项单元和 198 项集成。使用工作区离线 Cargo 缓存和独立构建目录。

新增集成用例 `workspace_isolation::knowledge_bases_scope_upload_catalog_and_recall_before_ranking` 运行实际 SQLite、嵌入式 AnySeek 和回环 HTTP，通过固定合成向量构造异库分数更高的候选。覆盖建库幂等和重名、游标列库、同空间第二把 Key、跨空间库 ID 拒绝、Markdown 文件入库、待发布隔离、单库目录、按库 Search/Context Bundle/Resolve、默认空间范围、更新继承和删除后排除。`npm --prefix ui test` 通过 29 项。

Windows Chromium 158.0.8127.89 使用 `PYTHONUTF8=1`、`node ui/scripts/check-key-management-browser.cjs <origence.exe>` 通过真实宿主回归。普通成员用 Key 登录，创建「运维手册」和「发布说明」，分别上传同名 Markdown 文件，切换知识库检索并核对各自正文。既有管理员和成员权限、版本更新、恢复及来源撤回场景一同通过。

Linux x86-64 使用无网络的 Debian Bookworm 容器和 Rust 1.98.0。使用锁定版本的离线依赖，执行 `cargo test --locked --offline --test local -j 4 workspace_isolation::knowledge_bases_scope_upload_catalog_and_recall_before_ranking -- --exact`，1 项通过，197 项按筛选跳过。本轮覆盖嵌入式 AnySeek 与合成数据。独立 AnySeek 的分库验收、实际 Agent 任务和双产品实测待完成。

在 GitHub 主干 `7b09e9a24a262b6148b1c29d182d35dd7b56c16c` 上整理提交后，Rust 源码、测试和依赖与上述实测版本一致。复跑 Windows 格式检查、默认和仅 SQLite 严格 Clippy，均通过。`npm --prefix ui test` 通过 30 项。重新构建合并后的控制台并连接同一真实宿主二进制，Chromium 成员 Key 和分库场景再次通过。

## 2026-12-04 · 工作空间成员 Key 与部署管理员查看（#225）

基线 `ead454bcdffbd29b25eebd0eb1a3881cadc51598`。同一工作区的两个逻辑成员可并存。成员自己的 Key 轮换保留原档案和幂等身份，单独撤销不影响其他成员。共享知识和经 Retain 确认的记忆可由同空间成员读取，其他成员不能读取原始会话、反馈、私有候选或未发布附件。部署管理员可跨工作区查看原始会话、反馈、提取候选、附件和 Skill 草稿。已审批的固定知识发布也验证了普通 Key 无法跨工作空间直读。确定性模型暂停夹具验证撤销后无迟到交付或发布。

`cargo test --locked --offline --lib --test local -- --test-threads=4` 通过 211 项单元和 197 项集成。格式、默认及仅 SQLite 全目标严格 Clippy 通过。`npm --prefix ui test` 通过 29 项。Chromium 真实宿主脚本 `ui/scripts/check-key-management-browser.cjs` 通过，覆盖签发、选择性撤销、成员自行轮换、两个成员登录同一工作区查看共享知识和各自归档，以及管理员查看 Skill 草稿。控制台合成浏览器 5 个场景通过。

使用真实嵌入式及独立 HTTP AnySeek 的 `tools/mcp_smoke.py` 和 `tools/private_archive_smoke.py` 均通过。成对同版本恢复覆盖旧凭据失效、恢复后的同空间成员隔离和各自会话回读。`tools/anyseek_smoke.py --embedded` 通过。数据、模型和客户端输入均为合成，未执行部署数据迁移、真实客户端试点或本地 Windows 验证。

控制台清理复验以主干 `599e46d` 为基线。移除模拟普通账号后，`npm --prefix ui test` 的 29 项通过。真实 Origence 的成员 Key 浏览器验收通过，合成 Chromium 的会话、文档页签、上下文来源、知识任务、触屏及导航焦点六套脚本通过。独立 HTTP AnySeek 上的 `tools/ui_smoke.py` 通过。格式及默认、仅 SQLite 的严格 Clippy 复验通过。本地验证了密码更新、账号库重开及安装器管理凭据的回滚，Windows 安装器由候选 CI 验证。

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
