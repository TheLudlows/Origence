# Origence management UI

**English** · [简体中文](README.md)

Built with Node.js 24 and TypeScript, using native browser ES modules and DOM. There are no runtime npm dependencies. Node's built-in HTTP server serves static files and forwards a limited API over the same origin. Origence's web API still provides business logic, permissions, persistence, and the Worker.

## Startup

Configure AnySeek and start Origence per the [operations guide](../docs/OPERATIONS.en.md#anyseek-full-text-and-vector-retrieval), then run the following.

```sh
cd ui
npm ci --ignore-scripts
npm run build
npm start
```

`npm start` uses built-in defaults. To override them, use the `.env` in this directory or deployment environment variables. For external access, set the exact HTTPS `ORIGENCE_UI_ORIGIN` and have the reverse proxy preserve that Host. Only loopback Hosts are allowed by default. The proxy takes an HTTP(S) origin for the upstream and does not follow redirects.

### Sign-in and workspace access

Members use their workspace Key in the console and the Agent. The console shows the workspace bound to that Key. Members share published workspace content and keep their private archives separate. Rotate your Key from Workspace Overview, save the new credential, then use it to sign in again and update the Agent.

### Deployment administration

Sign in with the existing `admin` account. The administrator can select any workspace, inspect its full content, and issue or revoke member credentials from **API Key**. Administrative views include original turns, feedback, private candidates, sources, attachments and Skill drafts. A plaintext credential is returned once on issuance or rotation.

The deployment administrator can review or withdraw pinned knowledge publications. Ordinary members can read an approved copy by publication ID within their workspace. Search, Resolve and Context Bundle also use the current workspace.

The account database defaults to `.data/console-accounts.db`. Use `ORIGENCE_UI_ACCOUNTS_DB` to override its path. Set the administrator password with `node scripts/console-accounts.mjs set-password admin`, which reads the password from standard input. The browser uses an HttpOnly session cookie and must sign in again after a restart or credential revocation.

## Pages

- **Workspace overview** shows the workspace ID and service readiness.

- **Memory** searches loaded entries by title, text, subject or property. Type filters select standalone evidence or entries with an explicit identity. Loading another page keeps the filters. Standalone evidence with a default title displays its own text. Administrators can open the original archived question and answer from the source tab. Workspace key access also supports exact catalog filters, retrieval, explicit and semantic writes, text extraction, and fixed-version comparison.
- **Knowledge** supports Text/Markdown/PDF uploads, asynchronous publication, updates, job lookup, retry and cancellation, and authorized restore or withdrawal.
- **Context workbench** displays new query previews, source details, budgets, and omission counts. Budgets are always in UTF-8 bytes.
- **Sessions** lists archived Codex and Claude Code threads. Select a thread to page through its questions, answers, and archive times. Turns without a client thread are grouped by logical key.

The catalog shows only currently published assets visible to normal reads. It does not list withdrawn or unpublished material. Search preview displays the relevant asset type from the workspace hybrid hits. It does not perform in-document search or represent the complete catalog. Historical views request an explicit version. After source withdrawal the server blocks access, and frontend caches cannot restore the content. Update semantic memory with a new semantic write. Generic restore does not apply. Members may read the authorized sources and attachments of published workspace content and manage their own contributions. The deployment administrator can inspect and manage content in the selected workspace.

## Code layout

```text
src/server.ts              固定上游、路径白名单、请求大小/超时、静态资源
src/client/api.ts          授权、取消、错误与身份失效
src/client/app.ts          应用框架、导航、登录与主题
src/client/assets.ts       记忆/知识目录与详情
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
