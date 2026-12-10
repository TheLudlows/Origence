# Origence Agent setup and local deployment

**English** · [简体中文](INSTALLER.md)

Run from a checkout or distribution containing `bin/`, `tools/`, `ui/`, and the plugin marketplaces. Both commands need Node.js 24 with npm. Building Origence requires the repository's Rust toolchain and native build tools. Use `--origence <path>` to reuse an existing executable. First-time dependency fetching requires access to the relevant registries.

| Task | Command | Inputs |
| --- | --- | --- |
| Connect Claude Code, Codex, or CodeAgent to Origence | `origence-setup` | Client selection, running API URL, workspace key |
| Run Origence and its console locally | `origence-deploy` | Defaults for a fresh local install. For an existing API, provide its URL and a workspace key or administrator credential. |

In a terminal, both commands show progress, a result summary, and next steps. Redirecting stdout produces JSON Lines. Pass `--json` to request that format explicitly. Both commands support `--help`.

## Connect an Agent

Run the appropriate launcher from the checkout root.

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

Use `--agent both` to connect Claude Code and Codex with one endpoint and key, `--agent all` for every client, or a comma-separated list such as `--agent claude,codeagent` for any subset. Claude Code is the default. Setup reuses each available Claude Code or Codex CLI or installs its pinned version through npm; CodeAgent only reuses an existing CLI. Use `--claude`, `--codex`, or `--codeagent` for an executable outside PATH. [Client integration](CLIENTS.en.md)

The default API URL is `http://127.0.0.1:8080`. Use HTTPS for remote APIs and omit the `/mcp` suffix. Interactive setup verifies a saved workspace key and asks whether to reuse it. Press Enter to reuse it or type `n` to replace it. When the key is missing, malformed, or rejected with HTTP 401, setup prompts for a key and hides it while you type. Use `--endpoint` to specify the API URL and `--token` to supply a key explicitly. For automation, supply `OC_SERVER_URL` and `OC_API_KEY` with `--from-env` to skip prompts and keep the key out of command history. MCP retrieval and private session archiving use the workspace key. The hook uses the plugin’s Node.js implementation. CodeAgent setup registers its user-scope HTTP MCP server; the stored header keeps the `${OC_API_KEY}` reference, which CodeAgent expands from its own environment when it connects.

Setup verifies the workspace and tools served over HTTP MCP, installs the plugin, and saves the user environment and PATH for the clients and hooks. It checks the registered entry in Codex and uses the vendor CLI for non-default URLs. Conflicting existing MCP entries are reported for the user to resolve; the CodeAgent setup writes its MCP configuration through the vendor CLI and reports an existing entry with a different URL the same way. Agent setup uses a running API and makes Node.js available to the client.

On Windows, Agent setup persists the workspace key only in the `OC_API_KEY` user environment variable. A default rerun reads that variable first, followed by the process environment. Updating setup removes key strings from old Agent installation records and retains a fingerprint of the configured value. Uninstall removes a key written by setup if it still matches and preserves a matching value the user had already set or a later user change. Replacing a key discards the previous value.

With a writable key, `origence-setup` enables [automatic session archiving](CLIENTS.en.md#automatic-session-archiving) for new turns from all directories by default. A saved selection takes precedence, followed by an existing `OC_TURN_SYNC_PROJECT`. Use `--turn-sync-project <directory>` to limit archiving to one project, `--turn-sync-all-projects` to switch back to all directories, or `--no-turn-sync` to pause. All-directory mode displays the destination workspace name and checks for or updates to a compatible plugin version. The archiving hook comes from the Claude Code and Codex plugins, and the clients share the setting; selecting only CodeAgent saves no archive scope. Configuring all-directory mode requires selecting every installed client.

The setup summary lists the configured clients, API URL, workspace, and current archive scope. Restart the terminal and clients, then use `/mcp` to check the connection and `context_session` to confirm the workspace. Follow Codex's trust flow in `/hooks` for the installed hooks. All clients share the endpoint and key. With several clients connected, use `--agent all` or a comma-separated list to change the key interactively and confirm the update for every installed client. When changing the endpoint or replacing a key non-interactively, use `--force` and select all connected clients.

Run `origence-setup uninstall` from a restarted terminal, or use the platform launcher above with `uninstall`. This rolls back the Agent plugins, MCP overrides, and environment changes it owns. The deployment command manages services and the console.

## Deploy the local API and console

A local installation starts the API and console. The console defaults to `127.0.0.1:3000`; use `--ui-port` to change it. Select existing local data with `--data-dir` or `OC_DATA_DIR`.

```powershell
.\bin\origence-deploy.cmd install --endpoint http://127.0.0.1:8080 --ui-port 3001
```

```sh
./bin/origence-deploy install --endpoint http://127.0.0.1:8080 --ui-port 3001
```

The installer enables account and password sign-in when it obtains a deployment administrator credential. If you supply only a workspace Key to connect to an existing service, use that Key to sign in.

First startup creates the deployment administrator. A loopback console connected to a local HTTP API uses `admin` with the fixed password `123`. The installer generates a random administrator password when connecting to a remote API. The deployment summary shows the console URL and sign-in method. The interactive terminal summary also shows the administrator password. Use `--credentials-file <path>` to export sign-in details. Printing API keys in any output, or the password in JSON, requires explicit `--show-secrets`. Create a workspace as the administrator, then use its key to connect an Agent. For an existing server, supply a workspace key or set `ORIGENCE_UI_DEPLOYMENT_ADMIN_KEY` to install the console for an administrator.

Run `./bin/origence-deploy uninstall` or `.\bin\origence-deploy.cmd uninstall` from the checkout. It stops deployment-managed processes and removes account configuration that it owns. Databases, backups, exported credentials, and Agent plugins are retained. Existing all-in-one journals are read by ownership. To roll back a former all-in-one install completely, run both uninstall commands. Private state and service logs are under `%LOCALAPPDATA%\Origence\installer` on Windows or `~/.origence/installer` on Unix.

[Operations and recovery](OPERATIONS.en.md) · [Client integration](CLIENTS.en.md)
