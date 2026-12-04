import { createHash } from "node:crypto";
import { lstatSync, realpathSync, statSync } from "node:fs";
import { dirname, isAbsolute, join, relative, sep, toNamespacedPath } from "node:path";

const UUID = /^[a-f0-9]{8}-(?:[a-f0-9]{4}-){3}[a-f0-9]{12}$/i;
export const NIL = "00000000-0000-0000-0000-000000000000";
export const uuid = value => typeof value === "string" && UUID.test(value) && value !== NIL
  ? value.toLowerCase() : null;
export const clientId = value => typeof value === "string" && /^[a-zA-Z0-9_\-.:]{1,256}$/.test(value)
  ? value : null;
export const rawUuid = (value = NIL) => Buffer.from(value.replaceAll("-", ""), "hex");
export const pathBytes = path => Buffer.from(toNamespacedPath(path));

export function digest(domain, ...parts) {
  const hash = createHash("sha256").update(domain);
  const length = Buffer.alloc(8);
  for (const value of parts) {
    const bytes = Buffer.from(value);
    length.writeBigUInt64BE(BigInt(bytes.length));
    hash.update(length).update(bytes);
  }
  return hash.digest();
}

export function scopedId(domain, ...parts) {
  const bytes = digest(domain, ...parts).subarray(0, 16);
  bytes[6] = (bytes[6] & 15) | 128;
  bytes[8] = (bytes[8] & 63) | 128;
  const value = bytes.toString("hex");
  return [value.slice(0, 8), value.slice(8, 12), value.slice(12, 16),
    value.slice(16, 20), value.slice(20)].join("-");
}

export async function boundedJson(input, limit) {
  const chunks = [];
  let length = 0;
  for await (const chunk of input ?? []) {
    length += chunk.length;
    if (length > limit) throw new Error("input exceeded limit");
    chunks.push(chunk);
  }
  // Reject invalid UTF-8 instead of silently modifying the source text.
  return JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(Buffer.concat(chunks)));
}

export function origin(input) {
  const url = new URL(input);
  const loopback = ["localhost", "127.0.0.1", "[::1]"].includes(url.hostname);
  if (!(url.protocol === "https:" || loopback && url.protocol === "http:") ||
      url.username || url.password || url.pathname !== "/" || url.search || url.hash ||
      input.includes("?") || input.includes("#")) {
    throw new Error("invalid Origence origin");
  }
  return url.href;
}

export class HttpStatus extends Error {
  constructor(status) {
    super("host rejected request");
    this.status = status;
  }
}

export function host(base, token, workspace, signal) {
  return {
    withWorkspace: scope => host(base, token, scope, signal),
    async call(path, body, key) {
      const headers = { Authorization: "Bearer " + token };
      if (workspace) headers["X-Origence-Workspace"] = workspace;
      if (key) headers["Idempotency-Key"] = key;
      if (body !== undefined) headers["Content-Type"] = "application/json";
      const started = performance.now();
      let phase = "headers";
      let headerMs = 0;
      let status = 0;
      try {
        const response = await fetch(new URL(path, base), {
          headers, signal, redirect: "error", method: body === undefined ? "GET" : "POST",
          body: body === undefined ? undefined : JSON.stringify(body),
        });
        headerMs = Math.round(performance.now() - started);
        status = response.status;
        phase = "body";
        const result = await boundedJson(response.body, 8 * 1024 * 1024);
        phase = "status";
        if (!response.ok) throw new HttpStatus(response.status);
        return result;
      } catch (error) {
        if (path === "/v1/session") {
          const kind = ["TimeoutError", "AbortError", "SyntaxError", "TypeError",
            "UND_ERR_CONNECT_TIMEOUT", "ECONNREFUSED", "ECONNRESET", "ETIMEDOUT",
          ].find(value => value === error?.name || value === error?.cause?.code) ?? "other";
          const elapsed = Math.round(performance.now() - started);
          process.stderr.write(`Origence session diagnostic: ${phase} ${kind} status=${status} headers_ms=${headerMs} total_ms=${elapsed}\n`);
        }
        throw error;
      }
    },
  };
}

export async function identify(client, workspace) {
  const session = await client.call("/v1/session");
  const actual = uuid(session.workspace_id);
  const logicalKey = uuid(session.key_id);
  const tenant = uuid(session.tenant_id);
  const sessionId = uuid(session.session_id);
  if (!actual || !logicalKey || !tenant || !sessionId || workspace && workspace !== actual)
    {
      process.stderr.write(`Origence session diagnostic: scope valid_tenant=${!!tenant} valid_workspace=${!!actual} valid_key=${!!logicalKey} valid_session=${!!sessionId} requested_matches=${!workspace || workspace === actual}\n`);
      throw new Error("session scope changed");
    }
  return {
    host: client.withWorkspace(actual),
    target: { tenant, workspace: actual, logical_key: logicalKey, session: sessionId },
  };
}

export function under(parent, path) {
  const rest = relative(parent, path);
  return rest === "" || rest !== ".." && !rest.startsWith(".." + sep) && !isAbsolute(rest);
}

function gitMarker(path) {
  const git = join(path, ".git");
  return statSync(git, { throwIfNoEntry: false })?.isFile() ||
    statSync(join(git, "HEAD"), { throwIfNoEntry: false })?.isFile();
}

export function gitRoot(cwd) {
  for (let path = cwd; ; path = dirname(path)) {
    if (gitMarker(path)) return path;
    if (path === dirname(path)) return null;
  }
}

export function projectRoot(cwd) {
  return gitRoot(cwd) ?? cwd;
}

export function ownsDirectory(project, directory) {
  if (typeof directory !== "string" || !isAbsolute(directory)) return false;
  try {
    const actual = realpathSync.native(directory);
    if (!under(project, actual) || !statSync(actual).isDirectory()) return false;
    for (let path = actual; relative(project, path) !== ""; path = dirname(path)) {
      // Even an unrecognized nested .git marker is a boundary.
      if (lstatSync(join(path, ".git"), { throwIfNoEntry: false })) return false;
    }
    return true;
  } catch {
    return false;
  }
}
