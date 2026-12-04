import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdirSync, mkdtempSync, readdirSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { redact, syncArchive } from "../plugins/origence/hooks/archive.mjs";
import { host, HttpStatus } from "../plugins/origence/hooks/protocol.mjs";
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

test("Hook transport refuses redirects and aborts an incomplete response", { timeout: 5000 }, async t => {
  const visits = [];
  let started, closed;
  const receiving = new Promise(resolve => { started = resolve; });
  const disconnected = new Promise(resolve => { closed = resolve; });
  const server = createServer((req, res) => {
    visits.push(req.url);
    if (req.url === "/redirect") {
      res.writeHead(307, { Location: "/unexpected", "Content-Type": "application/json" }).end("{}");
    } else if (req.url === "/partial") {
      res.once("close", closed);
      res.writeHead(200, { "Content-Type": "application/json" }).write("{");
      started();
    } else {
      res.end("{}");
    }
  });
  t.after(async () => {
    server.closeAllConnections();
    await new Promise(resolve => server.close(resolve));
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const controller = new AbortController();
  const base = `http://127.0.0.1:${server.address().port}`;
  const client = host(base, "fixture-key", undefined, controller.signal);
  await assert.rejects(client.call("/redirect"), error => error instanceof HttpStatus && error.status === 307);
  const result = assert.rejects(client.call("/partial"));
  await receiving;
  controller.abort();
  await result;
  await disconnected;
  assert.deepEqual(visits, ["/redirect", "/partial"]);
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
  const nonArchiveRequests = [];
  let loseReceipt = false;
  let requests = 0;
  const server = createServer(async (req, res) => {
    requests++;
    res.setHeader("Content-Type", "application/json");
    if (req.url === "/v1/session") {
      res.end(JSON.stringify({ tenant_id: tenant, workspace_id: workspace, key_id: key, session_id: session }));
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
      nonArchiveRequests.push(req.url);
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
  assert.equal(requests, 1);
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

  for (const client of ["codex", "claude-code"]) {
    const native = {
      session_id: "entry-session",
      [client === "codex" ? "turn_id" : "prompt_id"]: "entry-turn",
    };
    const entry = new URL("../plugins/origence/hooks/entry.mjs", import.meta.url);
    const before = requests;
    async function invoke(event, enabled = true) {
      const env = { ...process.env, OC_API_KEY: "archive-fixture", OC_SERVER_URL: context.base,
        OC_WORKSPACE_ID: workspace, PLUGIN_DATA: data, CLAUDE_PLUGIN_DATA: data };
      delete env.OC_TURN_SYNC_PROJECT;
      if (enabled) env.OC_TURN_SYNC_PROJECT = "*";
      const child = spawn(process.execPath, [fileURLToPath(entry), client], {
        cwd: home, env, stdio: ["pipe", "pipe", "inherit"],
      });
      let response = "";
      child.stdout.setEncoding("utf8").on("data", chunk => { response += chunk; });
      const closed = once(child, "close");
      child.stdin.end(JSON.stringify({ ...native, ...event }));
      assert.equal((await closed)[0], 0);
      assert.equal(response, "{}\n");
    }
    await invoke({ hook_event_name: "UserPromptSubmit", prompt: "Not enabled" }, false);
    await invoke({ hook_event_name: "PostToolUse", tool_name: "Bash", tool_response: "Not collected" });
    assert.equal(requests, before);
    const index = saved.length;
    await invoke({ hook_event_name: "UserPromptSubmit", prompt: "Hook question" });
    await invoke({ hook_event_name: "Stop", last_assistant_message: "Hook answer" });
    assert.equal(saved.length, index + 1);
    assert.equal(saved[index].answer, "Hook answer");
    assert.equal(saved[index].question, "Hook question");
  }
  assert.deepEqual(nonArchiveRequests, []);
});
