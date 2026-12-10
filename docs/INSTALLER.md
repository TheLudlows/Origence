# Origence 安装与本地部署

**简体中文** · [English](INSTALLER.en.md)

从源码检出或包含 `bin/`、`tools/`、`ui/` 和插件 Marketplace 的发行目录运行。两个脚本均需 Node.js 24（含 npm）。需要构建 Origence 时使用仓库指定的 Rust 工具链和系统编译环境，也可通过 `--origence <路径>` 复用已有二进制。首次获取依赖需要相应软件源可达。

| 目标 | 入口 | 所需输入 |
| --- | --- | --- |
| 让 Claude Code、Codex 或 CodeAgent 接入已有 Origence | `origence-setup` | Agent 类型、运行中的 API 地址、工作区 Key |
| 在本机运行 Origence API 和控制台 | `origence-deploy` | 全新本地部署可使用默认设置。连接已有 API 时提供地址及工作区 Key 或管理员凭据 |

在终端运行时，安装器显示当前步骤、安装结果和下一步操作。重定向标准输出时会得到逐行 JSON，也可用 `--json` 显式指定。两个命令都支持 `--help`。

## 接入 Agent

从仓库根目录运行，对应系统的入口可以直接带安装选项。

```powershell
.\bin\origence-setup.cmd install --agent claude
.\bin\origence-setup.cmd install --agent codex
.\bin\origence-setup.cmd install --agent codeagent
```

```sh
./bin/origence-setup install --agent claude
./bin/origence-setup install --agent codex
./bin/origence-setup install --agent codeagent
```

`--agent both` 用同一地址和 Key 一次接好 Claude Code 与 Codex，`--agent all` 接好全部客户端，逗号列表（如 `--agent claude,codeagent`）选择任意子集。省略 `--agent` 时安装 Claude Code。Claude Code 与 Codex 复用各自已安装的 CLI，或通过 npm 获取固定版本；CodeAgent 仅复用已有 CLI。若 CLI 不在 PATH，使用 `--claude`、`--codex` 或 `--codeagent` 指定路径。[客户端接入细节](CLIENTS.md)

本机 API 通常是 `http://127.0.0.1:8080`，远程地址使用 HTTPS，省略 `/mcp`。交互安装会验证已有工作区 Key，再询问是否沿用。按回车沿用，输入 `n` 更换。没有已有 Key、格式无效或 API 返回 401 时，安装器会提示输入 Key，输入不回显。可用 `--endpoint` 指定地址，用 `--token` 显式传入 Key。自动化优先通过启动环境传入 `OC_SERVER_URL` 和 `OC_API_KEY` 后加 `--from-env`，跳过交互，并避免 Key 进入命令行历史。MCP 检索和私有会话归档使用工作区 Key。Hook 使用插件自带的 Node.js 实现。CodeAgent 接入注册其用户级 HTTP MCP 服务器，存储的请求头保留 `${OC_API_KEY}` 引用，由 CodeAgent 在连接时从自身环境展开。

接入脚本核对 API、Key 所属工作区和 MCP 工具，再安装 Agent 插件，保存客户端与 Hook 所需的用户环境和 PATH。Codex 非默认地址通过官方 CLI 配置，已有冲突的 MCP 配置会报错并要求用户处理。CodeAgent 非默认地址同样通过官方 CLI 写入其 MCP 配置，已有同名但不同地址的条目会报错并要求用户处理。接入脚本只使用已有 API，负责把 Node.js 放进客户端的 PATH。

Windows 的 Agent 接入仅在用户环境变量 `OC_API_KEY` 中持久化工作区 Key。默认重装优先读取该用户变量，其次读取当前进程环境。更新接入配置时，安装器移除旧 Agent 安装记录中的 Key 原文，只保留用于识别已设置值的摘要。卸载清除安装器设置且仍匹配的 Key，保留安装前已有的相同值及后来手工更改的值。主动替换 Key 时会丢弃旧值。

使用可写 Key 接入时，`origence-setup` 默认[自动归档任意目录的新问答](CLIENTS.md#自动归档会话)。安装器优先沿用保存的选择，其次使用已有的 `OC_TURN_SYNC_PROJECT`。用 `--turn-sync-project <目录>` 限定归档范围，用 `--turn-sync-all-projects` 切回不限目录，或用 `--no-turn-sync` 暂停。不限目录模式会显示目标工作区名称，并检查或更新到支持它的插件版本。归档 Hook 由 Claude Code 与 Codex 插件提供，客户端共用该设置；仅选择 CodeAgent 接入时不保存归档范围。配置不限目录模式须选择所有已接入的客户端。

接入结果会列出已配置的客户端、API 地址、工作区和当前归档范围。完成后重开终端和客户端，运行 `/mcp` 检查连接，调用 `context_session` 核对工作区。在 Codex 的 `/hooks` 按客户端提示审阅和信任已安装的 Hook。所有客户端共用地址和 Key。已接入多个客户端时，用 `--agent all` 或逗号列表交互更换 Key，并确认更新全部客户端。更换 API 地址或非交互更换 Key 时，用 `--force` 并选择所有已接入的客户端。

卸载可在重开的终端运行 `origence-setup uninstall`，或从仓库中运行对应平台的入口加 `uninstall`。它撤销本次添加的插件、MCP 覆盖和用户环境修改。服务与控制台由部署入口管理。

## 本地部署 API 和控制台

本地安装会启动 API 和控制台。控制台默认使用 `127.0.0.1:3000`，可通过 `--ui-port` 修改。复用本地数据时用 `--data-dir` 或 `OC_DATA_DIR` 指定原目录。

```powershell
.\bin\origence-deploy.cmd install --endpoint http://127.0.0.1:8080 --ui-port 3001
```

```sh
./bin/origence-deploy install --endpoint http://127.0.0.1:8080 --ui-port 3001
```

控制台在安装时取得部署管理员凭据后启用账号密码登录。只提供工作区 Key 时，使用该 Key 登录控制台。

首次启动自动创建部署管理员。连接本机 HTTP API 的回环控制台使用 `admin` 和固定密码 `123`。连接远程 API 安装管理员控制台时，安装器生成随机密码。部署摘要列出控制台地址和登录方式，交互式终端摘要也会显示管理员密码。可用 `--credentials-file <路径>` 导出登录信息。要在输出中显示 API Key，或在 JSON 中显示密码，须显式使用 `--show-secrets`。用管理员账号创建工作空间，再用该空间的 Key 接入 Agent。已有服务可以用工作空间 Key 接入，也可以设置 `ORIGENCE_UI_DEPLOYMENT_ADMIN_KEY` 以管理员身份安装控制台。

从仓库运行 `./bin/origence-deploy uninstall` 或 `.\bin\origence-deploy.cmd uninstall`。它停止部署脚本管理的进程，清理其管理的账号配置，并保留数据库、备份、已导出的凭据文件和 Agent 插件。以前的一键安装记录会按所属范围读取，完整撤销旧安装时分别执行两个卸载命令。日志与私有状态位于 Windows 的 `%LOCALAPPDATA%\Origence\installer` 或 Unix 的 `~/.origence/installer`。

[部署与恢复](OPERATIONS.md) · [客户端接入](CLIENTS.md)
