import {
  createServer,
  type IncomingMessage,
  type ServerResponse,
} from "node:http";
import { readFile } from "node:fs/promises";
import { fileURLToPath, pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import { loadConfiguredConsoleAdmin, loadLocalConsoleAdmin, type ConsoleAdmin } from "./console-accounts.js";
import { checkedConsoleIdentity, consoleSessionPath, ConsoleSessions, loopbackHosts } from "./console-session.js";
import { HttpError } from "./http-error.js";

const MAX_BODY = 10 * 1024 * 1024;
const defaultApiBaseUrl = "http://127.0.0.1:8080";
const loopbackAddresses = new Set(["127.0.0.1", "::1", "::ffff:127.0.0.1"]);
const uuid = "[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}";
const deploymentWorkspacePath = new RegExp(`^/admin/deployment/workspaces/${uuid}$`);
const deploymentKeys = new RegExp(`^/admin/deployment/workspaces/${uuid}/keys$`);
const deploymentKey = new RegExp(`^/admin/deployment/workspaces/${uuid}/keys/${uuid}$`);
const deploymentPath = new RegExp(`^/admin/deployment/workspaces(?:/${uuid}/(?:session-threads|sessions(?:/${uuid}/(?:threads/${uuid}/)?turns)?|assets|knowledge-bases|skill-reviews(?:/${uuid})?))?$`);
const derivedReadPath = `knowledge-bases/${uuid}/(?:wiki/(?:topics|topic)|graph/one-hop)`;
const deploymentContentPost = new RegExp(`^/admin/deployment/workspaces/${uuid}/(?:knowledge|knowledge-bases|knowledge-search|${derivedReadPath}|files|assets/${uuid}/restore|jobs/${uuid}/(?:retry|cancel)|skill-reviews/${uuid}/(?:decision|publish)|memory-promotions/${uuid}/review)$`);
const deploymentContentItem = new RegExp(`^/admin/deployment/workspaces/${uuid}/(?:assets|events)/${uuid}$`);
const deploymentInspection = new RegExp(`^/admin/deployment/workspaces/${uuid}/(?:(?:files|skill-candidates|memory-promotions)/${uuid}|content/(?:sources|files|skills))$`);
const deploymentJob = new RegExp(`^/admin/deployment/workspaces/${uuid}/jobs/${uuid}$`);
const globalReviewRead = new RegExp(`^/admin/deployment/global-knowledge(?:/${uuid})?$`);
const globalReviewWrite = new RegExp(`^/admin/deployment/global-knowledge/${uuid}/review$`);
const promotionDraft = new RegExp(`^/v1/memory-promotions/${uuid}$`);
function knowledgeReviewRules(prefix: string, admin = false): [string, RegExp][] {
  const draft = `knowledge-reviews/${uuid}`;
  const policy = `knowledge-bases/${uuid}/review-policy`;
  const path = (tail: string) => new RegExp(`^${prefix}/${tail}$`);
  const shared: [string, RegExp][] = [
    ["GET", path(`(?:${draft}(?:/original)?|${policy})`)],
    ["POST", path(`(?:knowledge-review-files|knowledge-reviews|${draft}/action)`)],
    ["PUT", path(draft)],
  ];
  if (admin) shared.push(["GET", path("knowledge-reviews")], ["POST", path(`${draft}/decision`)], ["PUT", path(policy)]);
  return shared;
}
const deploymentReviewRules = knowledgeReviewRules(`/admin/deployment/workspaces/${uuid}`, true);
const rules: [string, RegExp][] = [
  ...knowledgeReviewRules("/v1"),
  ["GET", /^\/health\/(live|ready)$/],
  ["GET", /^\/v1\/(whoami|session|session-threads|assets|knowledge-bases)$/],
  ["POST", new RegExp(`^/v1/${derivedReadPath}$`)],
  ["POST", /^\/v1\/key\/rotate$/],
  ["GET", new RegExp(`^/v1/global-knowledge(?:/${uuid})?$`)],
  ["POST", /^\/v1\/global-knowledge$/],
  ["POST", /^\/v1\/memory-promotions$/],
  ["GET", promotionDraft],
  ["PUT", promotionDraft],
  ["POST", new RegExp(`^/v1/memory-promotions/${uuid}/review$`)],
  ["GET", new RegExp(`^/v1/sessions/${uuid}/(?:threads/${uuid}/)?turns$`)],
  ["POST", new RegExp(`^/v1/sessions/${uuid}/turns/${uuid}/feedback$`)],
  ["DELETE", new RegExp(`^/v1/sessions/${uuid}(?:/turns/${uuid})?$`)],
  [
    "POST",
    /^\/v1\/(search|context|knowledge|knowledge-bases|files|memories\/(identified|semantic|lookup|retain)|captures\/(identified|semantic))$/,
  ],
  ["GET", new RegExp(`^/v1/(assets|events|jobs|files)/${uuid}$`)],
  ["GET", new RegExp(`^/v1/memories/long-term/${uuid}$`)],
  ["DELETE", new RegExp(`^/v1/(assets|events|files)/${uuid}$`)],
  ["POST", new RegExp(`^/v1/assets/${uuid}/restore$`)],
  ["POST", new RegExp(`^/v1/jobs/${uuid}/(retry|cancel)$`)],
  ["GET", new RegExp(`^/v1/skill-candidates/${uuid}$`)],
  ["PUT", new RegExp(`^/v1/skill-candidates/${uuid}$`)],
  ["POST", new RegExp(`^/v1/skill-candidates/${uuid}/reviews/${uuid}$`)],
  ["GET", /^\/v1\/memory-properties\/[a-z0-9_.-]+$/],
];
const security = {
  "Cache-Control": "no-store",
  "X-Content-Type-Options": "nosniff",
  "Referrer-Policy": "no-referrer",
  "Content-Security-Policy":
    "default-src 'self'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self' data:; frame-ancestors 'none'; base-uri 'none'; form-action 'self'",
};

export interface ServerOptions {
  apiBaseUrl: string;
  publicOrigin?: string;
  timeoutMs?: number;
  administrator?: ConsoleAdmin;
}

async function body(req: IncomingMessage): Promise<Buffer | undefined> {
  if (req.method === "GET" || req.method === "HEAD") return;
  if (Number(req.headers["content-length"]) > MAX_BODY)
    throw new HttpError(413, "请求超过 10 MiB");
  const chunks: Buffer[] = [];
  let size = 0;
  for await (const chunk of req) {
    size += chunk.length;
    if (size > MAX_BODY) throw new HttpError(413, "请求超过 10 MiB");
    chunks.push(Buffer.from(chunk));
  }
  return Buffer.concat(chunks);
}

function json(res: ServerResponse, status: number, message: string) {
  res.writeHead(status, {
    ...security,
    "Content-Type": "application/json; charset=utf-8",
  });
  res.end(JSON.stringify({ error: { code: status, message } }));
}

function isLocalAdminUpstream(upstream: URL, publicOrigin?: string) {
  return !publicOrigin && upstream.protocol === "http:" && loopbackHosts.has(upstream.hostname);
}

export function createUiServer(options: ServerOptions) {
  const upstream = new URL(options.apiBaseUrl);
  if (
    !["http:", "https:"].includes(upstream.protocol) ||
    upstream.username ||
    upstream.password ||
    upstream.pathname !== "/" ||
    upstream.search ||
    upstream.hash
  ) {
    throw new Error(
      "ORIGENCE_API_BASE_URL must be an HTTP(S) origin without credentials",
    );
  }
  const publicOrigin = options.publicOrigin
    ? new URL(options.publicOrigin).origin
    : undefined;
  const localAdmin = isLocalAdminUpstream(upstream, publicOrigin);
  const sessions = new ConsoleSessions(options.administrator, async (authorization, signal) => {
    const request = { headers: { authorization }, redirect: "manual" as const, signal };
    const [identity, access] = await Promise.all([
      fetch(new URL("/v1/whoami", upstream), request),
      fetch(new URL("/v1/workspaces", upstream), request),
    ]);
    if ([identity, access].some(({ status }) => status === 401 || status === 403)) return null;
    if (!identity.ok || !access.ok) throw new HttpError(502, "暂时无法核验工作区权限");
    return checkedConsoleIdentity(await identity.json(), await access.json());
  }, async (authorization, signal) => {
    const response = await fetch(new URL("/admin/deployment/me", upstream), {
      headers: { authorization }, redirect: "manual", signal,
    });
    if ([401, 403, 404].includes(response.status)) return false;
    if (!response.ok) throw new HttpError(502, "暂时无法核验管理员权限");
    return (await response.json())?.role === "deployment_admin";
  }, (req) => {
    const address = server.address();
    return localAdmin && address !== null && typeof address === "object" && loopbackAddresses.has(address.address) &&
      loopbackAddresses.has(req.socket.remoteAddress ?? "");
  });
  const server = createServer(async (req, res) => {
    try {
      const host = req.headers.host ?? "";
      const localOrigin = `http://${host}`;
      const origin = publicOrigin ?? localOrigin;
      const expectedHost = new URL(origin).host;
      if (
        host !== expectedHost ||
        (!publicOrigin && !loopbackHosts.has(new URL(origin).hostname))
      ) {
        throw new HttpError(403, "Host 不被允许");
      }
      if (req.headers.origin && req.headers.origin !== origin)
        throw new HttpError(403, "跨源请求不被允许");
      const target = new URL(req.url ?? "/", origin);
      if (target.origin !== origin) throw new HttpError(400, "无效请求地址");
      if (target.pathname.startsWith("/api/")) {
        const abort = new AbortController();
        res.on("close", () => {
          if (!res.writableFinished) abort.abort();
        });
        const signal = AbortSignal.any([
          abort.signal,
          AbortSignal.timeout(options.timeoutMs ?? 30_000),
        ]);
        if (target.pathname === consoleSessionPath) {
          const session = await sessions.handle(req, res, new URL(origin), signal);
          res.writeHead(200, { ...security, "Content-Type": "application/json; charset=utf-8" });
          res.end(JSON.stringify(session));
          return;
        }
        const path = target.pathname.slice(4);
        const deploymentOperation = deploymentReviewRules.some(([method, pattern]) => method === req.method && pattern.test(path))
          || req.method === "GET" && (deploymentPath.test(path) || deploymentContentItem.test(path) || deploymentInspection.test(path) || deploymentKeys.test(path) || deploymentJob.test(path) || globalReviewRead.test(path))
          || req.method === "PUT" && deploymentWorkspacePath.test(path)
          || req.method === "POST" && (deploymentContentPost.test(path) || globalReviewWrite.test(path) || deploymentKeys.test(path))
          || req.method === "DELETE" && (deploymentContentItem.test(path) || deploymentKey.test(path));
        if (
          !deploymentOperation &&
          !rules.some(
            ([method, pattern]) => method === req.method && pattern.test(path),
          )
        )
          throw new HttpError(404, "接口不被允许");
        const headers = new Headers();
        const authorization = req.headers.authorization;
        if (deploymentOperation) headers.set("authorization", sessions.deploymentAuthorization(req, new URL(origin)));
        else if (authorization?.startsWith("Bearer ")) headers.set("authorization", authorization);
        else if (!path.startsWith("/health/")) {
          const workspace = sessions.authorization(req, new URL(origin));
          headers.set("authorization", workspace.authorization);
        }
        const payload = await body(req);
        for (const name of ["content-type", "idempotency-key"]) {
          const value = req.headers[name];
          if (typeof value === "string") headers.set(name, value);
        }
        const response = await fetch(new URL(path + target.search, upstream), {
          method: req.method,
          headers,
          body: payload ? new Uint8Array(payload) : undefined,
          redirect: "manual",
          signal,
        });
        if (response.status >= 300 && response.status < 400)
          throw new HttpError(502, "上游返回了不支持的重定向");
        const bytes = new Uint8Array(await response.arrayBuffer());
        res.writeHead(response.status, {
          ...security,
          "Content-Type":
            response.headers.get("content-type") ?? "application/octet-stream",
          ...(response.headers.has("content-disposition")
            ? {
                "Content-Disposition": response.headers.get(
                  "content-disposition",
                )!,
              }
            : {}),
        });
        res.end(bytes);
        return;
      }
      if (req.method !== "GET" && req.method !== "HEAD")
        throw new HttpError(405, "方法不被允许");
      const path = target.pathname === "/" ? "/index.html" : target.pathname;
      if (!/^\/(index\.html|styles\.css|client\/[a-z-]+\.js)$/.test(path))
        throw new HttpError(404, "页面不存在");
      const type = path.endsWith(".js")
        ? "text/javascript"
        : path.endsWith(".css")
          ? "text/css"
          : "text/html";
      let bytes: Buffer;
      try {
        bytes = await readFile(new URL(`./public${path}`, import.meta.url));
      } catch {
        throw new HttpError(404, "页面不存在");
      }
      res.writeHead(200, {
        ...security,
        "Content-Type": `${type}; charset=utf-8`,
      });
      res.end(req.method === "HEAD" ? undefined : bytes);
    } catch (error) {
      if (res.destroyed || res.headersSent) return;
      if (error instanceof HttpError) json(res, error.status, error.message);
      else
        json(
          res,
          error instanceof Error && error.name === "TimeoutError" ? 504 : 502,
          "Origence 暂不可用，请检查连接后重试",
        );
    }
  });
  return server;
}

if (
  process.argv[1] &&
  import.meta.url === pathToFileURL(process.argv[1]).href
) {
  // Process environment wins; UI overrides precede the shared repository config.
  for (const relative of ["../.env", "../../.env"]) {
    try {
      process.loadEnvFile(fileURLToPath(new URL(relative, import.meta.url)));
    } catch (error) {
      if (!(error instanceof Error && "code" in error && error.code === "ENOENT"))
        throw new Error("Cannot load console environment configuration");
    }
  }
  const { values } = parseArgs({
    options: {
      host: { type: "string" },
      port: { type: "string" },
      strictPort: { type: "boolean" },
    },
  });
  const port = Number(
    values.port ?? process.env.ORIGENCE_UI_PORT ?? process.env.PORT ?? 3000,
  );
  if (!Number.isInteger(port) || port < 1 || port > 65535)
    throw new Error("Invalid ORIGENCE_UI_PORT");
  const env = process.env;
  const apiBaseUrl = env.ORIGENCE_API_BASE_URL ?? defaultApiBaseUrl;
  const upstream = new URL(apiBaseUrl);
  const publicOrigin = env.ORIGENCE_UI_ORIGIN;
  const host = values.host ?? env.ORIGENCE_UI_HOST ?? "127.0.0.1";
  let administrator = loadConfiguredConsoleAdmin(env);
  if (
    env.ORIGENCE_UI_DEPLOYMENT_ADMIN_KEY === undefined &&
    !env.ORIGENCE_UI_ACCOUNTS_DB &&
    isLocalAdminUpstream(upstream, publicOrigin) &&
    (loopbackAddresses.has(host) || host === "localhost") &&
    (upstream.origin === defaultApiBaseUrl || env.OC_DATA_DIR)
  ) {
    administrator = await loadLocalConsoleAdmin(env.OC_DATA_DIR);
  }
  const server = createUiServer({ apiBaseUrl, publicOrigin, administrator });
  server.listen(port, host, () => console.log(`Origence UI: http://127.0.0.1:${port}`));
  for (const signal of ["SIGTERM", "SIGINT"] as const)
    process.on(signal, () => server.close());
}
