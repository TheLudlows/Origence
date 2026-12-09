import { spawn } from "node:child_process";
import { once } from "node:events";
import { realpathSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { boundedJson, origin, projectRoot, uuid } from "./protocol.mjs";
import { syncArchive, uploadArchive } from "./archive.mjs";

const entry = fileURLToPath(import.meta.url);

async function wakeUploader(client) {
  // The worker must be able to finish after the agent exits. Inherit the
  // credential through the environment and leave the agent's stdio closed.
  const child = spawn(process.execPath,
    ["--disable-warning=ExperimentalWarning", entry, client, "--upload"], {
      detached: true, stdio: "ignore", windowsHide: true,
    });
  await once(child, "spawn");
  child.unref();
}

export async function run(client, upload = false) {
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
    const project = projectRoot(realpathSync.native(process.cwd()));
    const context = { client, token, workspace, data, base, project };
    if (upload) return await uploadArchive(context, archive);
    const input = await boundedJson(process.stdin, 1024 * 1024);
    if (!input || typeof input.hook_event_name !== "string") return;
    const notice = await syncArchive(context, input, archive, () => wakeUploader(client));
    if (notice) process.stderr.write("Origence turn sync: " + notice + "\n");
  } catch {
    if (!upload) process.stderr.write("Origence turn sync: synchronization could not finish\n");
  } finally {
    if (!upload) process.stdout.write("{}\n");
  }
}

if (process.argv[1] && resolve(process.argv[1]) === entry)
  void run(process.argv[2], process.argv[3] === "--upload");
