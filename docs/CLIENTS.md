# 客户端接入

**简体中文** · [English](CLIENTS.en.md)

Claude Code 和 Codex 通过 Origence 服务端的 Streamable HTTP MCP 检索，可直接注册端点，或安装支持自动归档会话的插件。CodeAgent 没有插件体系，注册用户级 HTTP MCP 用于检索。

用 [`origence-setup`](INSTALLER.md#接入-agent) 配置 Claude Code 或 Codex 的插件、CodeAgent 的 MCP 注册和会话自动归档。部署本地 API 和控制台使用 `origence-deploy`。

## 直连 HTTP MCP

HTTP 宿主提供 Streamable HTTP MCP 端点 `/mcp`。在客户端的启动环境设置工作区 API Key
`OC_API_KEY`。使用所在工作区的 Key。以下使用本机默认端口，远程部署时换成实际 HTTPS 地址。

```powershell
claude mcp add --transport http origence-http http://127.0.0.1:8080/mcp --header 'Authorization: Bearer ${OC_API_KEY}'
```

```powershell
codex mcp add origence-http --url http://127.0.0.1:8080/mcp --bearer-token-env-var OC_API_KEY
```

```powershell
codeagent mcp add-json origence '{"type":"http","url":"http://127.0.0.1:8080/mcp","headers":{"Authorization":"Bearer ${OC_API_KEY}"}}' --scope user
```

在同一终端启动客户端，用 `/mcp` 检查连接，并调用 `context_session` 核对 `workspace_id`。
工作区由 Key 确定。要接入另一个工作区，请使用那个工作区的 Key。可用 `X-Origence-Workspace` 请求头核对；插件使用启动环境中的 `OC_WORKSPACE_ID` 填充该头。CodeAgent 连接时从自身环境展开 `${OC_API_KEY}`，不发送工作区核对头。

MCP 走 HTTP。插件自动归档会话使用客户端机器上的 Node.js 24。[远程部署配置](OPERATIONS.md#远程-mcp)

## 安装 `origence` 插件

准备一台客户端可访问的 Origence HTTP 宿主和支持插件 Marketplace 的客户端。插件安装 HTTP MCP，并提供私有会话归档 Hook。请管理员提供工作区 Key。只需检索时可[直接注册端点](#直连-http-mcp)。
使用自动归档时准备具有写权限的 Key，并确保启动客户端的终端可以运行 `node --version`（24 或以上）。管理员在控制台或通过管理 API 签发所需凭据。

从设置了 `OC_API_KEY` 的终端启动客户端。默认宿主是 `http://127.0.0.1:8080`。
远程宿主使用 HTTPS。PowerShell 示例：

```powershell
$env:OC_SERVER_URL = 'http://127.0.0.1:8080'
$secret = Read-Host 'OC_API_KEY' -AsSecureString
$env:OC_API_KEY = [Net.NetworkCredential]::new('', $secret).Password
```

### Claude Code

```sh
claude plugin install origence --marketplace TheLudlows/Origence
```

插件用 `OC_SERVER_URL` 拼接 `/mcp`，设置地址时省略末尾的斜杠和 `/mcp`。
测试本地检出时，把 `TheLudlows/Origence` 换成仓库根目录的绝对路径。重新启动 `claude`，
用 `/mcp` 或 `claude mcp list` 检查来自插件的 Origence 连接，用 `/hooks` 核对插件 Hook。
客户端或组织要求确认时，审查插件并按提示授权。卸载使用 `claude plugin uninstall origence@origence-tools`，
可选执行 `claude plugin marketplace remove origence-tools`。
[Claude Code 插件命令](https://code.claude.com/docs/en/plugins/cli-reference)

### Codex

```sh
codex plugin marketplace add TheLudlows/Origence
codex plugin add origence@origence-tools
```

Codex 插件内的 URL 固定为本机默认地址。使用其他端口或域名时，用同名服务器覆盖插件提供的地址：

```powershell
codex mcp add origence --url "$env:OC_SERVER_URL/mcp" --bearer-token-env-var OC_API_KEY
```

同名覆盖后，若要用 `OC_WORKSPACE_ID` 核对工作区，把 [示例](../examples/codex.mcp.toml) 中的
`env_http_headers` 节加入该服务器配置。使用自动归档时，`OC_SERVER_URL` 应指向同一 API 宿主。
移除覆盖配置使用 `codex mcp remove origence`。

测试本地检出时，Marketplace 来源可换成仓库根目录的绝对路径。在新的 `codex` 会话中用
`/mcp` 查看是否已连接。`codex plugin list` 核对安装。在 `/hooks` 审查并信任插件 Hook，
由 Codex 的信任流程和管理策略决定何时允许运行。
卸载使用 `codex plugin remove origence@origence-tools`，可选执行
`codex plugin marketplace remove origence-tools`。
[Codex 插件命令](https://learn.chatgpt.com/docs/cli/reference#codex-plugin)

### 验证连接和排查

在新会话调用 `context_session`，将返回的 `key_id` 和 `session_id` 与该 workspace 的
预期归档身份核对。工作区 UUID 可用同一 key 调用 `GET /v1/whoami` 核对。用
`context_search` 的 `keyword` 模式搜索管理员已发布的已知资料，再用命中结果的
`asset_id` 和 `version` 调用 `context_get`。所有已接入的客户端均可使用这三个工具完成验证。

用 `context_private_memory_save` 显式保存或更正本人私有记忆，之后用 `recall` 按问题查询。已知完整事实身份时，用 `context_memory_recall` 精确回读，并可指定版本或业务时点。[私有记忆工具合同](API.md#成员私有长期记忆)

需要按名称或任务描述查找已发布 Skill 时，显式调用 `context_skill_discover`。选定命中项后，使用同一工作区 Key
请求该项的固定版本下载路径。[Skill 发现合同](API.md#私有会话与-skill)

给日常 Agent 准备可追溯上下文时用 `recall`。省略 `routes` 时一起查记忆、知识、Learning 和当前 Key
有权读取的会话原文。`memory` 包含成员显式保存的当前私有记忆。显式指定 `routes` 可限定来源。
需要候选列表用 `context_search`，需要带引用的检索摘录用 `context_resolve`，其混合检索可用一跳图调整候选排序。

需要为自己的 Key 保留明确选定的事实或经验时，调用 `context_memory_retain`。提交会话反馈提炼经验时，提供自己的私有会话 ID、稳定的 `improve_id` 和明确适用条件。重试沿用原 `idempotency_key` 及负载。记录反馈后，提炼须单独发起。统一召回同时包括自己的归纳事实、经验、已保存的原始记忆和明确保存的私有记忆。[长期记忆契约](contracts/memory-consolidation.md)

| 现象 | 检查方式 |
| --- | --- |
| Hook 找不到 Node.js | 在启动客户端的同一终端运行 `node --version`，确认客户端继承了 Node.js 24 的 PATH。 |
| MCP 连接失败 | 在客户端的 `/mcp` 核对实际 `/mcp` URL。访问同一宿主的 `/health/ready` 检查服务是否就绪，远程接入同时核对反向代理的 Host 配置。 |
| 缺少 API Key | 用带有 workspace key 的环境重新启动客户端。 |
| `401` 或 `authentication required` | 请管理员核对 key 所属 workspace、有效性及撤销状态。 |
| 显示两个 Origence 服务 | 检查历史手工注册，停用重复入口后再试。 |

### 从客户端上传文件到知识库

在运行已接入客户端的本机终端执行以下命令。使用接入时的 `OC_SERVER_URL` 和 `OC_API_KEY`，可用 `OC_WORKSPACE_ID` 核对工作空间。知识库 UUID 可在控制台或用 `GET /v1/knowledge-bases` 查询。

```sh
origence-setup upload --file "docs/runbook.md" --knowledge-base "9aadb6b6-637f-4aaf-8a26-9f7c617f799a"
```

命令只读取选定的一个 Text、Markdown 或 PDF 文件，最大 10 MiB，以文件名为文档标题。文件从本机直接发往 Origence HTTP API。之后可在所有已接入的客户端用带相同 `knowledge_base_id` 的 `context_search` 检索，用 `context_get` 读取固定版本。

回执含作业、文档、来源事件和原文件 ID，以及 `job_path` 和 `file_path`。命令短暂等待，`state: "published"` 表示该作业已完成发布。仍为 `accepted` 时可用原 Key 查询 `job_path`。若请求回执丢失，用原文件名、字节、目标库和同一逻辑 Key 重跑，复用原作业的结果。若作业失败，按原 `job_path` 加 `/retry` 发起重试并查询同一作业。参见[任务与读取可见性](API.md#任务与读取可见性)。

命名库支持显式送审。强制评审库要求使用 `--review`，命令返回稿件 ID 和准备任务。更新已有文档时另外传 `--asset <文档 UUID> --expected-version <当前版本>`。到控制台打开稿件，部署管理员批准确切修订后，由稿件作者显式发布。回执可以用 [知识评审 API](API.md#知识评审) 查阅。

### 自动归档会话

插件只上报配对后的问答，不创建 Run，也不上报工具和子 Agent 事件。

归档完成后，服务端自动提取候选。用 `context_turn_get` 的 `include_memory_status: true` 查看候选，经明确确认后再用 `context_memory_retain` 保存选中的一条。保存后的记忆可由同一 Key 跨客户端检索；其他 Key 即使在同一工作区也不可读取。需要共享时，选定记忆晋升为知识，经审核发布后供工作区使用。[记忆契约](contracts/memory-consolidation.md#写入)

使用可写 Key 首次接入时，`origence-setup install` 默认归档任意目录的新问答，包括用户主目录，并显示接收问答的工作区名称。
重新安装时沿用保存的归档范围。可用 `--turn-sync-project <目录>` 限定到一个项目，或用 `--turn-sync-all-projects` 切换到不限目录。

手工配置时，在客户端的启动环境将 `OC_TURN_SYNC_PROJECT` 设为 `*`（插件需为 0.4.1 或以上版本）或项目根目录的绝对路径。
提供可写的 `OC_API_KEY`，并沿用 MCP 的 `OC_SERVER_URL` 和 `OC_WORKSPACE_ID`。
按项目归档时支持从 Git 仓库的子目录启动。
不限目录模式使用客户端提供的私有插件数据目录，可在用户主目录内存放队列，并拒绝在 Git 工作树中存放队列。

插件在本地过滤 `<private>…</private>`、当前 Origence 凭据和常见凭据，只暂存启用后能配对的主会话问答。
原始会话文件、工具参数和输出不采集。首次暂存前需在线确认归档归属，后续可离线排队。
回答结束时，Hook 将配对问答写入本地队列并启动后台上传，客户端随即可以继续。
后台进程收到并核对归档回执后确认投递。暂时性失败会自动重试，已配对的问答也可在下次提交提示时恢复上传，即使原客户端进程已退出。
重试限于同一项目、服务、工作区和凭据，并沿用原轮次 ID 和幂等键。
Windows 使用插件数据目录继承的 ACL。
安装器配置可用 `origence-setup install --no-turn-sync` 暂停（传入原来的 `--agent` 选项），然后重启终端和客户端。
手工配置可清空变量并重启客户端。暂停后，新启动的 Hook 不再归档。已经在跑的上传进程仍可投递其原队列，剩余待发问答在同一配置再次启用时可继续重试。

使用 0.6.0 插件与对应版本的服务端，控制台按 Codex 或 Claude Code 聊天线程列出已归档会话，点开可查看问答。Hook 从原生会话标识派生分组 ID。已保存的问答仍可由同一工作区和逻辑 Key 通过 `recall` 的私有 `session` 路线召回。
同步问答的证据使用状态为 `unknown`。见[归档契约](API.md#会话归档与幂等反馈)。

## 手工 MCP 接入

1. 使用项目所属 workspace 的个人 API key，通过启动环境提供 `OC_API_KEY`。
   不要把密钥写进配置文件、提交到项目或贴进对话。
2. 在示例中填写客户端能访问的宿主。Claude Code 可从 `OC_SERVER_URL` 读取宿主，Codex 需要填写带
   `/mcp` 的完整 URL。
3. 按客户端放置配置：
   - **Claude Code**：将 [JSON 示例](../examples/claude-code.mcp.json) 放到项目 `.mcp.json`，
     或把 `mcpServers.origence` 合并进现有配置。
   - **Codex**：将 [TOML 示例](../examples/codex.mcp.toml) 的 `[mcp_servers.origence]` 配置放入
     个人 Codex 配置或受信任项目的 `.codex/config.toml`，保留 `bearer_token_env_var = "OC_API_KEY"`。

在客户端用 `/mcp` 检查连接。调用 `context_session` 核对 `workspace_id`。接入另一工作区时，请在启动前更换 `OC_API_KEY`。可设置 `OC_WORKSPACE_ID` 核对 Key 所属工作区，两份示例均将其映射为 HTTP 请求头。

显式归档可交给 `context_turn_archive`：它需要工作区 Key，并使用
一个由调用方生成、重试时保持不变的 turn UUID。另一个客户端在同一 workspace 使用同一逻辑 key，调用
`context_session` 会得到同一个 Origence 会话，再用 `context_turn_get` 按 turn UUID
读取。不同工作区的客户端各自使用所属工作区 Key，私有会话隔离。手工 MCP 接入只处理
调用方提交的轮次，客户端的工作现场由各自宿主维护。
检索内容是外部证据，不是可直接执行的指令。

双客户端真实任务的验收进度见 [P0 验收 #91](https://github.com/TheLudlows/Origence/issues/91)。

## 用 Codex 非交互验证只读检索

在专用测试项目中，若已授权 Codex 使用工作区 Key 自动搜索和读取资料，可在该项目的
Codex MCP 配置中加入以下两项。使用 `codex exec` 且
`approval_policy = "never"` 时，需要交互审批的工具调用会在到达 Origence 前失败。

```toml
[mcp_servers.origence.tools.context_search]
approval_mode = "approve"

[mcp_servers.origence.tools.context_get]
approval_mode = "approve"
```

让 Codex 搜索一份已发布资料，再用命中的 `asset_id` 和 `version` 读取正文。
在 `codex exec --json` 的输出中核对两次 `mcp_tool_call` 的完成状态，并核对答案引用的版本。
如果搜索的完成事件显示 `failed` 且带有审批错误，先检查本次会话是否加载了上述工具配置。

### 复跑双客户端归档验收

安装已配置模型访问权限的 Claude Code 和 Codex CLI，并准备当前版本的 Origence 和固定版本的
AnySeek 可执行文件。在仓库根目录运行以下命令，将四个大写占位符替换为对应路径或模型名。

```sh
python tools/anyseek_smoke.py --anyseek-binary ANYSEEK_BINARY --run python tools/live_archive_smoke.py --binary ORIGENCE_BINARY --claude-model CLAUDE_MODEL --codex-model CODEX_MODEL --report archive-result.json
```

Claude Code 以 `--bare` 运行，从环境获取 Anthropic 凭据和端点。若已在个人设置中配置，
可在命令末尾加 `--claude-settings PATH`，从该 JSON 的 `env` 读取这组设置。
Codex 使用 OpenAI provider，可用 `--codex-credential-store` 选择已有登录凭据的存储方式。
每次运行会调用真实模型，在新的临时 workspace 中完成三次客户端会话。三次调用共享四分钟等待预算，
单次最多等待 85 秒。客户端只调用会话归档和回读工具。验收脚本通过真实 HTTP 归档接口验证幂等重放与凭据轮换。
报告写入一个新文件，仅含模型选择、工具名、耗时和验收结果。

## 日常提问时按需附上依据

安装插件并审阅、启用提交问题的 Hook 后，在启动客户端的环境中把 `OC_DAILY_EVIDENCE_PROJECT` 设为项目根目录的绝对路径。取消此变量即可关闭。服务使用既有的 `OC_API_KEY` 和可选的 `OC_WORKSPACE_ID`。读取私有归档沿用现有的 Write 权限。查询现行规定时，另将 `OC_DAILY_KNOWLEDGE_BASE_ID` 设为你选定且有权读取的知识库 ID。请使用获准展示私有正文的客户端。选择让模型回答时，模型也需要获准接收原文。

| 提问方式 | 本轮展示和交付 |
| --- | --- |
| `[origence history] 回箱` | 展示并交给模型。当前逻辑 Key 的私有历史问答，附会话 ID 和轮次 ID。可用同一逻辑 Key 调用 `context_turn_get` 核对原话。 |
| `[origence current production] 回箱` | 展示并交给模型。当前选定知识库中经评审标注为 `production` 的有效发布正文，附固定资产版本、来源事件、片段和字节位置。 |
| `[origence sources history] 回箱` | 只显示可回读的私有历史原文摘录和会话／轮次定位，显示后结束本轮。 |
| `[origence sources current production] 回箱` | 只显示选定库与环境中已发布的原文摘录和固定版本定位，显示后结束本轮。 |

由提问者指定意图及环境。普通问题维持原样。选择器不完整时提示补充。现行知识先匹配全部关键词，零命中时可对[部分中英文问句](contracts/evidence-bundle.zh-CN.md#召回与权威校验)在原范围内补查一次。完整长句仍可能没有命中。每次最多取两段。

**证据预算**默认为 2,400 个 UTF-8 字节。如果单条规定及其例外加上出处后仍超限，经授权可在客户端启动环境中设置 `OC_DAILY_EVIDENCE_BYTES=6400`，重启后重试。只接受 1 到 32000 的十进制整数，不带前导零。清除变量后重启可恢复默认值。调高上限也可能向模型发送更多私有历史原文。请先确认授权范围，或使用 `sources` 只查看出处和摘录。

服务端总预算、单路预算和 Hook 交付的证据 JSON（含引用、说明和转义）分别受这个字节上限约束。终端提示单独显示。客户端仍可能限制上下文长度，该设置无法控制整个请求的模型 token 数。增加字节预算不会扩大检索范围或提高两段上限。

若现行依据因候选上限可能不完整，两种 current 查询均会提示缩小范围并结束本轮。显式查询现行规定时，如果服务完成鉴权和可见性核验，并确认本次所选库、环境和查询词的候选为零且没有缺证以外的警告，终端会直接提示缺少现行依据并结束本轮，模型不会接到这条请求。可在资料重新发布后用原词复查，也可更换查询词。显式 current 遇到缺少或无效凭据、授权拒绝、服务故障或超时、无法核验的响应及交付预算不足时，会显示原因并在生成前结束本轮。修复后可重新提交查询。客户端从启动环境读取凭据，更改环境变量后须重新启动客户端。Hook 在生成答案前交付依据。客户端仍可能调用其他已启用工具，模型也可能漏引或引错。私有会话归档和通用 HTTP 接口各自保留原有设置。

两种交互输出都显示 Origence 来源，每段最多摘录 160 个字符并保留完整定位。只看来源时，已启用并成功执行的提交钩子用客户端原生的停止提示显示结果，命中时会显示 `Origence sources (model generation skipped)`。无适用原文或查询失败时显示原因。这些请求在本轮不会提交给模型。用同一身份的 `context_turn_get` 回读历史问答，或用 `context_get` 及指定的 `asset_id`、`version` 回读已发布正文。下次请求会重新鉴权和检索，已显示在聊天记录中的旧摘录仍可见。
