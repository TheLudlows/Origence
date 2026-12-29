# Origence management UI

**English** · [简体中文](README.md)

Built with Node.js 24 and TypeScript, using native browser ES modules and DOM. Node's built-in HTTP server serves static files and forwards a limited API over the same origin, with no server-side npm runtime dependencies. The build packages the Markdown parser and sanitizer for same-origin browser loading. Origence's web API still provides business logic, permissions, persistence, and the Worker.

## Startup

Configure AnySeek and start Origence per the [operations guide](../docs/OPERATIONS.en.md#anyseek-full-text-and-vector-retrieval), then run the following.

```sh
cd ui
npm ci --ignore-scripts
npm run build
npm start
```

`npm start` and direct `node dist/server.js` startup both load the repository-root `.env` and reuse its `OC_DATA_DIR`. Existing process environment variables take precedence over `ui/.env`, then the root `.env`, then built-in defaults. Relative data paths are always resolved against the repository root. For external access, set the exact HTTPS `ORIGENCE_UI_ORIGIN` and have the reverse proxy preserve that Host. Only loopback Hosts are allowed by default. The proxy takes an HTTP(S) origin for the upstream and does not follow redirects.

### Sign-in and workspace access

Members use their workspace Key in the console and the Agent. The console shows the workspace bound to that Key. Members share published workspace content and keep their private archives separate. Rotate your Key from Workspace Overview, save the new credential, then use it to sign in again and update the Agent.

### Deployment administration

With the local API at `http://127.0.0.1:8080` and its data in the repository's `.data` directory, start the API and run `npm start`. The UI reads `deployment-admin.key` from that directory, and you can sign in as `admin` with password `123`. If the API uses a different data directory, set `OC_DATA_DIR` to the same absolute path or to a path relative to the repository root. For a different loopback API address or port, set both `ORIGENCE_API_BASE_URL` and `OC_DATA_DIR`.

The fixed password works only on a loopback console connected to a local HTTP API. Set `ORIGENCE_UI_DEPLOYMENT_ADMIN_KEY` to an empty string to disable automatic configuration and keep workspace Key sign-in available. If you use `origence-deploy install`, use the sign-in method provided by the installer.

The administrator can select any workspace, inspect its full content, and issue or revoke member credentials from **API Key**. Administrative views include original turns, feedback, private candidates, sources, attachments and Skill drafts. A plaintext credential is returned once on issuance or rotation.

The deployment administrator can review or withdraw pinned knowledge publications. Ordinary members can read an approved copy by publication ID within their workspace. Search, Resolve and Context Bundle also use the current workspace.

For a custom administrator password, run `node scripts/console-accounts.mjs set-password` from `ui` and supply a password of at least 15 characters on standard input. The database defaults to `.data/console-accounts.db` at the repository root. Use `ORIGENCE_UI_ACCOUNTS_DB` to select a different location.

Supply the API's deployment administrator key in the UI process environment as `ORIGENCE_UI_DEPLOYMENT_ADMIN_KEY`. This configuration takes precedence over the local default. Restart the UI after setting the account or rotating the key.

The browser uses an HttpOnly session cookie and must sign in again after a restart or credential revocation.

## Pages

- **Workspace overview** shows the workspace ID and service readiness, with links to search knowledge, preview context, read sessions, and manage memory.

- **Memory** searches loaded entries by title, text, subject or property. Type filters select standalone evidence or entries with an explicit identity. Loading another page keeps the filters. Standalone evidence with a default title displays its own text. Administrators can open the original archived question and answer from the source tab. Workspace key access also supports exact catalog filters, retrieval, explicit and semantic writes, text extraction, and fixed-version comparison.
- **Knowledge** offers Original Search, Wiki, and Graph to members and deployment administrators. Select a named library to browse model-generated Wiki topics with original citations or look up declared one-hop relations by entity name. Select an entity to explore its relations. All three views can filter by the approved environment labels on published versions and open the exact cited version. The unrestricted environment includes unlabeled documents. The page also supports Text/Markdown/PDF uploads, asynchronous publication, updates, job lookup, retry and cancellation, and authorized restore or withdrawal. Published Markdown opens in a formatted view with a source toggle. It does not execute embedded HTML or load images; version comparison, citation location, and downloads still use source content.
- **Knowledge review** is configured by the deployment administrator under Knowledge review in the selected workspace. Select a library, enable mandatory review and save. Clear the setting and save to return to optional review. Documents with current applicability labels still require review. If the library list fails to load, reload it before choosing an upload target. After approval, the author explicitly publishes and waits for job completion before checking the current version and source.
- **Restore historical content** by opening a pinned version and choosing Restore this version or Create restoration review draft. Mandatory review or current applicability labels require a new draft against the latest version. Select the scope again. Markdown retains its format. PDF defaults to readable plain text. Upload the original again to retain the PDF. On a version conflict, refresh the current version and check the differences again. Withdrawing the current source does not automatically restore an earlier version.
- **Context workbench** lets members select memory, knowledge, learning, and private turns for the current key. Advanced settings cover the knowledge library and environment, memory business date, learning conditions, and per-source limits. The preview shows the effective retrieval mode, candidate and retained counts, UTF-8 byte usage, and conflict groups linked to their evidence.
- **Sessions** lists Codex and Claude Code threads by latest archive time, newest first, with the client, turn count, and latest archive time. A client thread with a Q&A sync in the past three minutes is marked online until the window expires. Refresh the list to load new syncs and update the order. Select a thread to page through questions, answers, and turn timestamps, in light or dark mode and narrow layouts. Questions and answers render as Markdown with line breaks preserved within paragraphs. Embedded HTML displays as text and images show their alt text. Owners can record feedback on a whole turn or a single reference reported by the client. Administrators can inspect feedback and references. Owners and administrators can expand extraction status, memory text, and the receipt. Turns without a client thread are grouped by logical key.

Archiving automatically extracts candidates, possibly none. The originating key may confirm individual candidates and see them in the memory catalog after their saves complete. Other keys in the same workspace cannot read the memories; the same key can reuse them across sessions and clients, and rotation preserves ownership. Only promoting memories to knowledge requires disclosure, review, and publication. Deployment administrators retain cross-member inspection access.

The catalog shows saved memories and published knowledge authorized for the reader. It does not list withdrawn items or incomplete jobs. Knowledge search queries published knowledge on the server. The catalog title filter only matches rows already loaded in the browser. Historical views request an explicit version. After source withdrawal the server blocks access, and frontend caches cannot restore the content. Update semantic memory with a new semantic write. Generic restore does not apply. Members may read the authorized sources and attachments of published workspace content and manage their own contributions. The deployment administrator can inspect and manage content in the selected workspace.

## Code layout

```text
src/server.ts              固定上游、路径白名单、请求大小/超时、静态资源
src/client/api.ts          授权、取消、错误与身份失效
src/client/app.ts          应用框架、导航、登录与主题
src/client/assets.ts       记忆/知识目录与详情
src/client/knowledge-search.ts   Knowledge views, library and filters
src/client/knowledge-derived.ts  Wiki claims, graph relations and pinned citations
src/client/asset-editor.ts 写入与提取表单，保持重试幂等身份
src/client/jobs.ts         有界任务轮询与操作
src/client/context.ts      上下文预览
src/client/skill-draft.ts  固定知识版本上的 Skill 候选
src/client/source.ts       来源定位与固定版本差异
```

## Verification

```sh
npm run check
npm test
```

Tests cover actual HTTP forwarding, credential isolation, binary uploads, errors and timeouts, UTF-8 locators, and console DOM workflows. DOM tests do not verify browser layout. Run the real-backend test at the repository root. It uses no external model.

```sh
python3 tools/anyseek_smoke.py --anyseek-binary /path/to/anyseek_server \
  --run python3 tools/ui_smoke.py --binary target/debug/origence --ui-entry ui/dist/server.js
```

The command creates a temporary database and uses test credentials to verify the full Node UI → Origence → AnySeek HTTP path. See `docs/VALIDATION.md` for more results and unverified scope, and GitHub Issue #76 for the design.
