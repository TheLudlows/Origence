import { realpathSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { boundedJson, origin, projectRoot, uuid } from "./protocol.mjs";
import { syncArchive } from "./archive.mjs";

export async function run(client) {
  let stage = "entry";
  const diagnose = (where, error) => {
    const { name, code, errcode } = error ?? {};
    const kind = [
      "TimeoutError", "AbortError", "TypeError", "SyntaxError",
      "EACCES", "EPERM", "ENOENT", "EBUSY", "ENAMETOOLONG", "EEXIST", "ENOSPC",
      "ERR_SQLITE_ERROR", "UND_ERR_CONNECT_TIMEOUT",
      "ECONNREFUSED", "ECONNRESET", "ETIMEDOUT",
    ].find(value => value === code || value === name || value === error?.cause?.code) ?? "other";
    const sqlite = Number.isSafeInteger(errcode) && errcode >= 0 && errcode <= 65535 ? errcode : "none";
    process.stderr.write(`Origence fixture diagnostic: ${where} ${kind} sqlite=${sqlite}\n`);
  };
  try {
    if (!["codex", "claude-code"].includes(client)) throw new Error("invalid agent client");
    const env = process.env;
    const archive = env.OC_TURN_SYNC_PROJECT;
    if (!archive) return;
    const token = env.OC_API_KEY;
    if (!token || !/^[\x21-\x7e]{1,1024}$/.test(token)) return;
    const data = env[client === "codex" ? "PLUGIN_DATA" : "CLAUDE_PLUGIN_DATA"];
    if (!data) throw new Error("plugin has no storage");
    const workspace = env.OC_WORKSPACE_ID === undefined ? undefined : uuid(env.OC_WORKSPACE_ID);
    if (workspace === null) throw new Error("invalid workspace selector");
    const base = origin(env.OC_SERVER_URL || "http://127.0.0.1:8080");
    stage = "resolve-project";
    const project = projectRoot(realpathSync.native(process.cwd()));
    stage = "decode-hook-input";
    const input = await boundedJson(process.stdin, 1024 * 1024);
    if (!input || typeof input.hook_event_name !== "string") return;
    const context = { client, token, workspace, data, base, project };
    const notice = await syncArchive(context, input, archive, diagnose, value => { stage = value; });
    if (notice) process.stderr.write("Origence turn sync: " + notice + "\n");
  } catch (error) {
    diagnose(stage, error);
    process.stderr.write("Origence turn sync: synchronization could not finish\n");
  } finally {
    process.stdout.write("{}\n");
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) void run(process.argv[2]);
