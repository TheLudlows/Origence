import { realpathSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { boundedJson, HttpStatus, origin, projectRoot, uuid } from "./protocol.mjs";
import { block, dailyContext, dailyOutput, dailySelector } from "./daily.mjs";
import { syncArchive } from "./archive.mjs";

function evidenceFailure(error) {
  if (error instanceof HttpStatus) {
    if (error.status === 401) return "Origence：凭据无效或已失效。请更新凭据后重试。";
    if ([403, 404].includes(error.status)) return "Origence：当前授权无法完成此查询。请检查授权后重试。";
    if (error.status >= 500) return "Origence：证据服务暂不可用。请稍后重试。";
  }
  if (error?.code === "ABORT_ERR" || error?.name === "TimeoutError") return "Origence：证据查询超时。请稍后重试。";
  if (["ECONNREFUSED", "ECONNRESET", "EHOSTUNREACH", "ENETUNREACH", "ENOTFOUND", "EAI_AGAIN"].includes(error?.code))
    return "Origence：证据服务暂不可用。请稍后重试。";
  return "Origence：无法验证查询的响应。请检查服务后重试。";
}

export async function run(client) {
  let output = {};
  try {
    if (!["codex", "claude-code"].includes(client)) throw new Error("invalid agent client");
    const env = process.env;
    const archive = env.OC_TURN_SYNC_PROJECT;
    const directory = env.OC_DAILY_EVIDENCE_PROJECT;
    if (!archive && !directory) return;
    const input = await boundedJson(process.stdin, 1024 * 1024);
    if (!input || typeof input.hook_event_name !== "string") return;
    const project = projectRoot(realpathSync.native(process.cwd()));
    const selector = directory && dailySelector(input, directory, project);
    const stopOnFailure = selector === "current" || selector === "sources";
    const token = env.OC_API_KEY;
    if (!token || !/^[\x21-\x7e]{1,1024}$/.test(token)) {
      if (stopOnFailure) output = block("Origence：缺少可用凭据。请配置凭据后重试。");
      return;
    }
    const data = env[client === "codex" ? "PLUGIN_DATA" : "CLAUDE_PLUGIN_DATA"];
    const workspace = env.OC_WORKSPACE_ID === undefined ? undefined : uuid(env.OC_WORKSPACE_ID);
    let base;
    try {
      if (workspace === null) throw new Error("invalid workspace selector");
      base = origin(env.OC_SERVER_URL || "http://127.0.0.1:8080");
    } catch (error) {
      if (!stopOnFailure) throw error;
      output = block("Origence：无法使用当前查询配置。请检查服务地址和工作空间设置。");
      return;
    }
    const context = { client, token, workspace, data, base, project };
    if (selector) {
      try {
        const result = await dailyContext(context, input, directory, env.OC_DAILY_KNOWLEDGE_BASE_ID, selector);
        if (result) output = result.decision === "block" ? result : dailyOutput(result, selector === "sources");
        // A blocked submission has no assistant turn to archive.
        if (output.decision === "block") return;
      } catch (error) {
        if (stopOnFailure) {
          output = block(evidenceFailure(error));
          return;
        }
        const denied = error instanceof HttpStatus && [401, 403].includes(error.status);
        output = dailyOutput(denied ? "Origence: access denied; the lookup was not authorized."
          : "Origence: evidence unavailable; the lookup could not be verified.");
      }
    }
    if (archive) {
      if (!data) throw new Error("plugin has no storage");
      const notice = await syncArchive(context, input, archive);
      if (notice) process.stderr.write("Origence turn sync: " + notice + "\n");
    }
  } catch {
    process.stderr.write("Origence turn sync: synchronization could not finish\n");
  } finally {
    process.stdout.write(JSON.stringify(output) + "\n");
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) void run(process.argv[2]);
