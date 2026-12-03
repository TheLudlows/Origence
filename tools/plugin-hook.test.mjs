import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdirSync, mkdtempSync, readdirSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { redact, syncArchive } from "../plugins/origence/hooks/archive.mjs";
import { observation, report } from "../plugins/origence/hooks/observations.mjs";
import { spool } from "../plugins/origence/hooks/spool.mjs";

const initial = () => ({ pending: [] });
const valid = state => Array.isArray(state?.pending);
const modulePath = new URL("../plugins/origence/hooks/spool.mjs", import.meta.url).href;

test("private spool serializes senders and recovers after a killed process", async () => {
  const data = mkdtempSync(join(tmpdir(), "origence node hook "));
  const queue = spool(data, "state.json", 1024, initial, valid);
  queue.update(state => state.pending.push("kept"));
  const child = spawn(process.execPath, ["--disable-warning=ExperimentalWarning", "--input-type=module", "-e", `
    import { spool } from ${JSON.stringify(modulePath)};
    const queue = spool(process.argv[1], "state.json", 1024, () => ({pending:[]}), x => Array.isArray(x?.pending));
    await queue.send(async () => {
      console.log("locked");
      await new Promise(resolve => setTimeout(resolve, 20000));
    });
  `, data], { stdio: ["ignore", "pipe", "inherit"] });
  const exited = once(child, "exit");
  try {
    const ready = await Promise.race([
      once(child.stdout, "data").then(([text]) => String(text)),
      exited.then(() => { throw new Error("sender exited before acquiring its lock"); }),
    ]);
    assert.equal(ready.trim(), "locked");
    let entered = false;
    await queue.send(() => { entered = true; });
    assert.equal(entered, false);
    queue.update(state => state.pending.push("while sending"));
    child.kill();
    await exited;
    await queue.send(() => { entered = true; });
    assert.equal(entered, true);
    assert.deepEqual(queue.read(), { pending: ["kept", "while sending"] });
  } finally {
    if (child.exitCode === null && child.signalCode === null) child.kill();
    await exited;
    rmSync(data, { recursive: true, force: true });
  }
});

test("legacy v1 observations produce bounded reports for both clients", () => {
  const base = {
    event_id: "2c971331-182f-8cda-a353-58a3e14a889d",
    observed_at_ms: 111,
  };
  const prompt = {
    hook_event_name: "PostToolUse",
    session_id: "session-1",
    turn_id: "turn-1",
    tool_use_id: "tool-1",
    tool_name: "mcp__plugin_origence_origence__context_search",
    tool_response: { isError: false, payload: "raw secret" },
  };
  const seen = observation(prompt, "codex").stored;
  const legacy = { client: "codex", observation: { kind: "tool_completed", tool: "context_search", is_error: false } };
  assert.deepEqual(seen, legacy);
  const result = report({ ...base, observation: legacy });
  assert.match(result.event.summary, /no tool error/);
  assert.equal(result.event.tool, "mcp__origence__context_search");
  const claude = observation({
    ...prompt, hook_event_name: "PostToolUseFailure", prompt_id: base.event_id,
    is_interrupt: true, duration_ms: 100,
  }, "claude-code");
  assert.match(report({ ...base, observation: claude.stored }).event.summary, /abort\. Tool duration: 100 ms\.$/);
  assert.equal(observation({ ...prompt, tool_name: "READ_PRIVATE_DATA" }, "codex"), null);
});

test("private spans, credentials and key blocks are redacted before persistence", () => {
  const plain = "你好 <PRIVATE note=\"x\">hide <private>nested</private> too</PRIVATE>\n"
    + "OPENAI_API_KEY = raw-key\nprofile sk-proj-abcdefghijklmnop\nAuthorization: Bearer abc\n"
    + "-----BEGIN OPENSSH PRIVATE KEY-----\nprivate-key-bytes\n-----END OPENSSH PRIVATE KEY-----\n"
    + "More context active-oc-secret";
  const filtered = redact(plain, "active-oc-secret");
  for (const secret of ["hide", "nested", "too", "raw-key", "abcdefghijklmnop", "Bearer abc", "private-key-bytes", "active-oc-secret"])
    assert.ok(!filtered.includes(secret), "credential material escaped the redactor");
  assert.match(filtered, /你好 \[redacted\]/);
  assert.match(filtered, /More context \[redacted\]/);
  assert.equal(redact("<private>unfinished", "token"), null);
  assert.equal(redact('{"password":"example"}', "token"), "[redacted]");
});

test("all-directory archiving accepts private plugin data under the home directory and rejects Git storage", async t => {
  const home = realpathSync.native(mkdtempSync(join(tmpdir(), "origence archive home ")));
  const project = join(home, "work");
  const data = join(home, ".claude", "plugins", "data", "origence");
  const repoData = join(project, "plugin data");
  const workspace = "e32b3270-155d-4e09-bf00-288601fe1516";
  const session = "ccbf6f29-3baa-417f-be31-cd22cf3cdb8d";
  const key = "6018ceee-51e1-4d40-8740-e9289f2a9258";
  const tenant = "c683dc0c-b5a3-4f0f-b6f9-2b0e3e012546";
  const saved = [];
  let loseReceipt = false;
  let requests = 0;
  const server = createServer(async (req, res) => {
    requests++;
    res.setHeader("Content-Type", "application/json");
    if (req.url === "/v1/whoami") {
      res.end(JSON.stringify({ workspace_id: workspace, tenant_id: tenant, role: "workspace" }));
    } else if (req.url === "/v1/session") {
      res.end(JSON.stringify({ workspace_id: workspace, key_id: key, session_id: session }));
    } else if (req.method === "POST" && req.url === `/v1/sessions/${session}/turns`) {
      let body = "";
      for await (const bytes of req) body += bytes.toString("utf8");
      const turn = JSON.parse(body);
      saved.push(turn);
      if (loseReceipt) {
        res.writeHead(503);
        res.end("{}");
        return;
      }
      res.end(JSON.stringify({ state: "archived", session_id: session, turn_id: turn.turn_id, source_event_id: key }));
    } else {
      res.writeHead(404);
      res.end("{}");
    }
  });
  t.after(async () => {
    await new Promise(resolve => server.close(resolve));
    rmSync(home, { recursive: true, force: true });
  });
  mkdirSync(join(project, ".git"), { recursive: true });
  writeFileSync(join(project, ".git", "HEAD"), "ref: refs/heads/main\n");
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const context = { client: "claude-code", token: "archive-fixture", workspace, project: home, data,
    base: `http://127.0.0.1:${server.address().port}` };
  const turn = { session_id: "archive-session", prompt_id: "prompt-in-home" };
  const prompt = { ...turn, hook_event_name: "UserPromptSubmit", prompt: "Question from home" };
  const stop = { ...turn, hook_event_name: "Stop", last_assistant_message: "Answer from home" };

  await syncArchive(context, prompt, project);
  assert.equal(requests, 0);
  await assert.rejects(syncArchive({ ...context, data: repoData }, prompt, "*"), /storage inside project/);
  assert.equal(requests, 0);

  assert.equal(await syncArchive(context, prompt, "*"), undefined);
  assert.equal(await syncArchive(context, stop, "*"), undefined);
  assert.equal(saved.length, 1);
  assert.equal(saved[0].question, "Question from home");
  assert.equal(saved[0].answer, "Answer from home");

  const retry = { ...turn, prompt_id: "prompt-to-retry" };
  await syncArchive(context, { ...prompt, ...retry }, "*");
  loseReceipt = true;
  assert.equal(await syncArchive(context, { ...stop, ...retry }, "*"), "delivery deferred");
  loseReceipt = false;
  const queues = readdirSync(data);
  assert.equal(queues.length, 1);
  const queue = spool(join(data, queues[0]), "turns-v1.json", 16 * 1024 * 1024, initial, valid);
  const end = { ...turn, hook_event_name: "SessionEnd" };
  let duplicate;
  await queue.send(async () => {
    queue.update(() => {
      duplicate = syncArchive(context, end, "*");
    });
    assert.equal(await duplicate, undefined);
  });
  assert.equal(saved.length, 2);
  assert.equal(await syncArchive(context, end, "*"), undefined);
  assert.equal(saved.length, 3);
  assert.deepEqual(saved[1], saved[2]);

  await syncArchive(context, { ...prompt, prompt_id: "unfinished" }, "*");
  assert.equal(queue.read().prompts.length, 1);
  assert.equal(await syncArchive(context, end, "*"), undefined);
  assert.equal(queue.read().prompts.length, 0);
});
