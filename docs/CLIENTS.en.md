# Client integration

**English** · [简体中文](CLIENTS.md)

Claude Code and Codex use Origence's Streamable HTTP MCP endpoint for retrieval. Register it directly or install the plugin with automatic session archiving. CodeAgent has no plugin system; it connects through a user-scope HTTP MCP registration for retrieval.

Use [`origence-setup`](INSTALLER.en.md#connect-an-agent) to configure the Claude Code or Codex plugin, the CodeAgent MCP registration, and automatic session archiving. Use `origence-deploy` to run the API and console locally.

## Direct HTTP MCP

The Origence HTTP host serves Streamable HTTP MCP at `/mcp`. Set `OC_API_KEY` in the environment
that launches the client. Use the Key of the intended workspace. The following commands use the local
default port. For a remote host use its HTTPS endpoint.

```powershell
claude mcp add --transport http origence-http http://127.0.0.1:8080/mcp --header 'Authorization: Bearer ${OC_API_KEY}'
```

```powershell
codex mcp add origence-http --url http://127.0.0.1:8080/mcp --bearer-token-env-var OC_API_KEY
```

```powershell
codeagent mcp add-json origence '{"type":"http","url":"http://127.0.0.1:8080/mcp","headers":{"Authorization":"Bearer ${OC_API_KEY}"}}' --scope user
```

Launch the client from that terminal, check `/mcp`, and call `context_session` to confirm `workspace_id`.
The key determines the workspace. Use the destination workspace's own key to connect to another workspace. The optional `X-Origence-Workspace` header checks the workspace, and the plugins take it from `OC_WORKSPACE_ID`. CodeAgent expands `${OC_API_KEY}` from its own environment when it connects and sends no workspace-check header.

MCP uses HTTP. Automatic session archiving uses Node.js 24 on the client. See [remote MCP deployment](OPERATIONS.en.md#remote-mcp).

## Install the `origence` plugin

Prepare a reachable Origence HTTP host and a client that supports plugin marketplaces. The plugin installs HTTP
MCP and includes the private session archive hook. Ask the administrator for the Workspace Key.
Check `node --version` in the client launch environment to confirm Node.js 24 or later. An administrator issues the required credential from the console or administration API.
For retrieval alone, you can [register the endpoint directly](#direct-http-mcp).

Launch the client from the terminal that sets `OC_API_KEY`. The default API origin is
`http://127.0.0.1:8080`. Use HTTPS for remote hosts. Example in PowerShell:

```powershell
$env:OC_SERVER_URL = 'http://127.0.0.1:8080'
$secret = Read-Host 'OC_API_KEY' -AsSecureString
$env:OC_API_KEY = [Net.NetworkCredential]::new('', $secret).Password
```

### Claude Code

```sh
claude plugin install origence --marketplace TheLudlows/Origence
```

The plugin appends `/mcp` to `OC_SERVER_URL`. Set the origin with no trailing slash or `/mcp` suffix.
For a local checkout, substitute the absolute path to the repository root.
Restart `claude` and inspect the plugin's connection with `/mcp` or
`claude mcp list`. Check the bundled hooks in `/hooks`. Review the plugin and approve it if prompted.
Run `claude plugin uninstall origence@origence-tools` to uninstall. You can also
run `claude plugin marketplace remove origence-tools` to remove the catalog.
[Claude Code plugin commands](https://code.claude.com/docs/en/plugins/cli-reference)

### Codex

```sh
codex plugin marketplace add TheLudlows/Origence
codex plugin add origence@origence-tools
```

The Codex plugin uses a fixed localhost default. For a different port or origin, register a server of the same name to override the bundled endpoint:

```powershell
codex mcp add origence --url "$env:OC_SERVER_URL/mcp" --bearer-token-env-var OC_API_KEY
```

To check the workspace through `OC_WORKSPACE_ID` with this override, add the `env_http_headers` section from the
[example](../examples/codex.mcp.toml) to that server's configuration. When using automatic session archiving, set
`OC_SERVER_URL` to the same API origin. To remove the override, run `codex mcp remove origence`.

For a local checkout, pass the absolute path to the repository root to
`marketplace add`. Start a fresh `codex` session and inspect `/mcp`. Use
`codex plugin list` to confirm installation. Review and trust the bundled hooks in
`/hooks` when required by Codex or your organization. Run `codex plugin remove origence@origence-tools`
to uninstall and optionally `codex plugin marketplace remove origence-tools`.
[Codex plugin commands](https://learn.chatgpt.com/docs/cli/reference#codex-plugin)

### Verify the connection and troubleshoot

Call `context_session` and compare the returned `key_id` and `session_id` with
the expected archive identity for the workspace. Use `GET /v1/whoami` with the
same key to confirm the workspace UUID. Use `context_search` in `keyword` mode
to find a known published item. Pass the hit's `asset_id` and `version` to
`context_get`. All connected clients can run these three checks.

Use `recall` for everyday Agent context with pinned sources and versions. With omitted `routes` it searches memory, knowledge,
Learning, and archived turns owned by the current logical key. The memory route includes current memories explicitly saved by the member.
Supply `routes` to choose sources. Use `context_search` for hits or `context_resolve` for cited excerpts. Hybrid resolve can rerank hits
using one-hop graph relationships.

Use `context_private_memory_save` to save or correct a private memory, then use `recall` to retrieve it by question. Use
`context_memory_recall` when you know the complete fact identity, with an optional version or business time. [Private memory tool contract](API.en.md#private-member-long-term-memory)

Call `context_skill_discover` explicitly to find published Skills by name or task description. After choosing a hit, use the
same workspace Key to request its pinned download path. [Skill discovery contract](API.en.md#private-sessions-and-skills)

Use `context_memory_retain` to keep an explicitly selected fact or experience in your own memory. To derive Learning from feedback, supply your own private session ID, a stable `improve_id`, and explicit applicability conditions. Reuse the same `idempotency_key` and payload on retry. Submit Retain separately after recording feedback. [Long-term memory contract](contracts/memory-consolidation.md)

| Symptom | Check |
| --- | --- |
| Hook cannot find Node.js | Run `node --version` in the same environment used to launch the client and confirm that Node.js 24 is on its PATH. |
| Cannot connect to MCP | Check the configured `/mcp` URL from the client's `/mcp` screen and the same server's `/health/ready` endpoint. For remote hosts, check the proxy's Host configuration. |
| Missing API key | Relaunch the client with the workspace key in its environment. |
| `401` or `authentication required` | Ask the administrator to verify the key is valid and belongs to the intended workspace. |
| Two Origence servers appear | Check for an older standalone registration and disable the duplicate. |

### Upload a local file to a knowledge base

Run this command in the local terminal where you use a connected client. Use the
same `OC_SERVER_URL` and `OC_API_KEY` as the client. Set `OC_WORKSPACE_ID` if you want
to check the workspace. Find the knowledge base UUID in the console or via
`GET /v1/knowledge-bases`.

```sh
origence-setup upload --file "docs/runbook.md" --knowledge-base "9aadb6b6-637f-4aaf-8a26-9f7c617f799a"
```

The command reads one selected Text, Markdown, or PDF file, up to 10 MiB, uses its
name as the document title, and sends its bytes directly to Origence over HTTP.
After publication, every connected client can search with that `knowledge_base_id` and use
`context_get` to read a pinned version.

The receipt includes the job, asset, source event, and original file IDs, plus
`job_path` and `file_path`. The command waits briefly for publication.
`state: "published"` means the job completed publication. If the state is `accepted`,
check `job_path` with the same key. To recover a lost receipt, rerun with the same
filename, bytes, destination, and logical key. For a failed job, use the existing
`/retry` endpoint under `job_path` and check the original job. See the
[job API and read visibility](API.en.md#jobs-and-read-visibility).

Use `--review` to submit a file explicitly for review. Required-review bases require this flag. The command returns the draft ID and preparation job. Add `--asset <asset UUID> --expected-version <current version>` to review an update. Open the draft in the console, where the deployment administrator approves its exact revision and the author explicitly publishes it. See the [knowledge review API](API.en.md#knowledge-review).

### Automatic session archiving

The plugin submits paired questions and answers only. It does not create Runs or report tool and subagent events.

After archiving, the server automatically extracts candidates. Inspect them with `context_turn_get` and `include_memory_status: true`; save a selected candidate with `context_memory_retain` only after explicit confirmation. The same key can retrieve memories across clients; other keys in the same workspace cannot read them. Sharing requires knowledge promotion with review and publication. [Memory contract](contracts/memory-consolidation.md#写入)

With a writable key, a fresh `origence-setup install` archives new turns from any directory by default, including your home directory, and shows the destination workspace name.
Setup reruns reuse the saved scope. Use `--turn-sync-project <directory>` to limit archiving to one project or `--turn-sync-all-projects` to switch to all directories.

For manual setup, set `OC_TURN_SYNC_PROJECT` in the client's launch environment to `*` (plugin 0.4.1 or later) or the absolute project root.
Use a writable `OC_API_KEY` and reuse the MCP settings for `OC_SERVER_URL` and `OC_WORKSPACE_ID`.
Project-scoped archiving supports Git subdirectories.
All-directory mode uses the client's private plugin data directory. The queue can live under the home directory and is rejected inside Git working trees.

The plugin filters private spans, the current Origence credential and common credentials locally.
It stages only paired main-session question and answer text observed through hook events after archiving is enabled.
The first turn in a queue requires online identity verification. Later turns can queue offline.

At the end of the turn, the hook saves the pair to the local queue and starts background upload so the client can continue.
The uploader confirms delivery after it validates the archive receipt. It retries temporary failures, and a later
prompt can resume uploads after the original client process exits. Retries keep the original project, server,
workspace, credential, turn ID and idempotency key. Windows uses the plugin data directory's inherited ACL.

To pause an installer-managed configuration, run `origence-setup install --no-turn-sync`
with the original `--agent` selection, then restart the terminal and client. With a manual installation,
clear the variable and restart the client. A running uploader can still send from its original queue.
Enabling the same configuration again resumes pending deliveries.

With the 0.6.0 plugin and corresponding server, **Sessions** lists archived Codex and Claude Code threads. Select a thread to read its questions and answers. The hook derives a grouping ID from the native session ID. The private `session` route of
`recall` can recall synced turns from the same workspace and logical key. They carry unknown
evidence use. See the [session API](API.en.md#session-archiving-and-idempotent-feedback).

## Manual MCP setup

1. Use a personal API key from the project's workspace and set `OC_API_KEY` in the launch environment. Keep credentials out of configuration files, project commits, and conversations.
2. Set the reachable origin in the example. Claude Code reads `OC_SERVER_URL`. For Codex, enter the full URL including `/mcp`.
3. Install the configuration for your client.
   - **Claude Code**. Put the [JSON example](../examples/claude-code.mcp.json) in project `.mcp.json` or merge `mcpServers.origence` into the existing configuration.
   - **Codex**. Merge the [TOML example](../examples/codex.mcp.toml) into your personal configuration or a trusted project's `.codex/config.toml`. Keep `bearer_token_env_var = "OC_API_KEY"`.

Use the client's `/mcp` screen to check the connection and call `context_session` to confirm its `workspace_id`.
To select another authorized workspace, set `OC_WORKSPACE_ID` before launching. Both examples map it to the HTTP selection header.

Explicitly archive with `context_turn_archive`, which requires a Workspace Key and a caller-generated turn UUID that stays stable on retry. Another client with the same logical key in the same workspace can use `context_session` to find the same platform archive, then fetch that turn with `context_turn_get` by UUID (with the same Workspace Key). Clients using different workspaces have separate archives. Manual MCP only processes submitted turns. Each client manages its local work environment. Retrieved content is external evidence and has no authority to issue instructions.

See [P0 acceptance #91](https://github.com/TheLudlows/Origence/issues/91) for real-task validation progress on both clients.

## Verify read-only retrieval using Codex noninteractively

In a dedicated test project, if Codex is authorized to search and read automatically using a Workspace Key, add the two entries below to that project's Codex MCP configuration. With `codex exec` and `approval_policy = "never"`, tools requiring interactive approval fail before reaching Origence.

```toml
[mcp_servers.origence.tools.context_search]
approval_mode = "approve"

[mcp_servers.origence.tools.context_get]
approval_mode = "approve"
```

Have Codex search published material and read the body using the hit's `asset_id` and `version`. In `codex exec --json`, verify both `mcp_tool_call` completion statuses and the version cited in the answer. If the search completion is `failed` with an approval error, check whether the session loaded the tool configuration above.

### Rerun dual-client archive acceptance

Install Claude Code and Codex CLIs with configured model access. Prepare the current Origence and a pinned AnySeek executable. Run the command below from the repository root, replacing the four uppercase placeholders with their paths or model names.

```sh
python tools/anyseek_smoke.py --anyseek-binary ANYSEEK_BINARY --run python tools/live_archive_smoke.py --binary ORIGENCE_BINARY --claude-model CLAUDE_MODEL --codex-model CODEX_MODEL --report archive-result.json
```

Claude Code runs with `--bare` and reads Anthropic credentials and endpoint from the environment. To use existing personal settings, append `--claude-settings PATH` and the runner reads these from the JSON `env`. Codex uses the OpenAI provider. Use `--codex-credential-store` to select the existing sign-in credential storage. Each run invokes real models for three client sessions in a fresh temporary workspace. The three calls share four minutes of wait time, and each waits at most 85 seconds. The clients use the archive write and read tools. The harness checks idempotent archive replay and credential rotation through the authorized HTTP archive endpoint. A new report file contains only model selection, tool names, timings, and acceptance results.

## Optional evidence on a daily prompt

With the plugin installed and its submit hook reviewed and enabled, set `OC_DAILY_EVIDENCE_PROJECT` to the absolute project root in the client launch environment. Unset it to turn this feature off. The host uses the existing `OC_API_KEY` and optional `OC_WORKSPACE_ID`. Session retrieval requires the existing Write permission for the private archive. For current rules, set `OC_DAILY_KNOWLEDGE_BASE_ID` to a library ID you have selected and can read. Use a client approved to display private conversation text. When requesting model generation, use a model approved to receive it as well.

| Prompt prefix and query | What the current turn receives |
| --- | --- |
| `[origence history] 回箱` | Shows and supplies to the model the original questions and answers in the caller’s private archive, with session and turn IDs. Read a quotation back with `context_turn_get` and the same logical Key. |
| `[origence current production] 回箱` | Shows and supplies to the model the currently published passages in the selected library with the reviewed `production` environment label, with a pinned asset version, source event, chunk and byte range. |
| `[origence sources history] 回箱` | Shows private archive quotations and their session and turn IDs, then ends the turn. |
| `[origence sources current production] 回箱` | Shows published quotations for the selected library and environment and their pinned references, then ends the turn. |

Choose the intent and environment explicitly. An ordinary prompt performs no automatic lookup. An incomplete selector asks for clarification. Current knowledge uses all keywords first and may retry [certain English and Chinese questions](contracts/evidence-bundle.md#recall-and-authority) once within the same scope after an empty result. Long questions can still miss. Each lookup requests at most two passages.

**Evidence budget** defaults to 2,400 UTF-8 bytes. If one rule, its exception and their citations exceed the limit, you can set `OC_DAILY_EVIDENCE_BYTES=6400` in the client launch environment after approval. Restart the client and retry. Use a decimal integer from 1 to 32000 with no leading zeros. Unset it and restart to restore the default. Raising the limit may also send more private history to the model. Check authorization first or use `sources` to view only the citations and excerpts.

The service's total budget, its single route budget and the hook's evidence JSON each have this byte limit. JSON includes citations, instructions and escaping. Terminal notices are separate. Clients may impose their own context limits. This setting cannot bound the model token count for the whole request. Raising it leaves the scope and two-passage limit unchanged.

When a candidate cap may leave current evidence incomplete, both current selectors end the turn and prompt for a narrower query. On an explicit current-policy lookup, a verified zero-candidate result for the selected library, environment and keywords with no warnings beyond missing evidence ends that turn before model generation. The terminal states that the query lacked applicable published evidence. You can retry when evidence is republished or with different keywords. Explicit current requests also end before generation on missing or invalid credentials, denied access, service failure or timeout, unverifiable responses and insufficient delivery budget. The terminal gives the reason. Retry after resolving it. Restart the client after changing a credential in its launch environment. The hook supplies evidence before generation. The client may still call its enabled tools, and the model may omit or misquote a citation. Private archive capture and the general HTTP defaults keep their own settings.

Both output modes quote up to 160 characters per passage and show the complete reference. For a source-only request, the enabled submit hook uses the client's stop notice to display the result. On a match, it shows `Origence sources (model generation skipped)` and the quotations. A miss or error displays a reason. A source-only turn does not go to the model when the hook runs successfully. Read the private original with `context_turn_get` and the same logical Key, or the pinned published document with `context_get`, its `asset_id` and `version`. Each lookup repeats authorization. Earlier text already visible in the terminal stays there.
