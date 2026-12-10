import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { setTimeout as delay } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { redact, syncArchive } from "../plugins/origence/hooks/archive.mjs";
import { host, HttpStatus, origin } from "../plugins/origence/hooks/protocol.mjs";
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
    child.kill("SIGKILL");
    await exited;
    await queue.send(() => { entered = true; });
    assert.equal(entered, true);
    assert.deepEqual(queue.read(), { pending: ["kept", "while sending"] });
  } finally {
    if (child.exitCode === null && child.signalCode === null) child.kill("SIGKILL");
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
  const requests = [];
  const server = createServer((req, res) => {
    requests.push(req.url);
    res.setHeader("Content-Type", "application/json");
    res.end(JSON.stringify({ tenant_id: tenant, workspace_id: workspace, key_id: key, session_id: session }));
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
  assert.deepEqual(requests, []);
  await assert.rejects(syncArchive({ ...context, data: repoData }, prompt, "*"), /storage inside project/);
  assert.deepEqual(requests, []);

  await syncArchive(context, prompt, "*");
  assert.deepEqual(requests, ["/v1/session"]);
  let woke = false;
  await syncArchive(context, stop, "*", () => { woke = true; });
  assert.equal(woke, true);
  const [directory] = readdirSync(data);
  const queue = spool(join(data, directory), "turns-v1.json", 16 * 1024 * 1024, initial, valid);
  assert.equal(queue.read().pending[0].question, "Question from home");
  assert.equal(queue.read().pending[0].answer, "Answer from home");

  await syncArchive(context, { ...prompt, prompt_id: "unfinished" }, "*", () => {});
  assert.equal(queue.read().prompts.length, 1);
  await syncArchive(context, { ...turn, hook_event_name: "SessionEnd" }, "*", () => {});
  assert.equal(queue.read().prompts.length, 0);
  assert.deepEqual(requests, ["/v1/session"]);
});

async function waitFor(check) {
  const deadline = Date.now() + 5000;
  do {
    if (check()) return;
    await delay(15);
  } while (Date.now() < deadline);
  assert.fail("background upload did not reach its expected state");
}

function delivered(directory) {
  const state = JSON.parse(readFileSync(join(directory, "turns-v1.json"), "utf8"));
  if (!state.pending.length) return true;
  const path = join(directory, "receipts-v1.json");
  if (!existsSync(path)) return false;
  const receipts = JSON.parse(readFileSync(path, "utf8"));
  return state.pending.every(item => receipts[item.queued_id ?? item.turn_id] === null);
}

test("both real hook processes save turns independently of background receipt writes",
  { timeout: 30000 }, async t => {
    const home = realpathSync.native(mkdtempSync(join(tmpdir(), "origence upload ")));
    const workspaceA = "e32b3270-155d-4e09-bf00-288601fe1516";
    const workspaceB = "db2d3a32-b4c4-4c5c-94a9-5aee9c868c84";
    const key = "6018ceee-51e1-4d40-8740-e9289f2a9258";
    const tenant = "c683dc0c-b5a3-4f0f-b6f9-2b0e3e012546";
    const session = "ccbf6f29-3baa-417f-be31-cd22cf3cdb8d";
    const attempts = [];
    const committed = new Map();
    let hold;
    let loseNextReceipt = false;
    const server = createServer(async (req, res) => {
      const token = req.headers.authorization;
      const workspace = token === "Bearer fixture-b" ? workspaceB : workspaceA;
      res.setHeader("Content-Type", "application/json");
      if (req.url === "/v1/session") {
        return res.end(JSON.stringify({ tenant_id: tenant, workspace_id: workspace, key_id: key, session_id: session }));
      }
      if (req.url !== `/v1/sessions/${session}/turns`) return res.writeHead(404).end("{}");
      let body = "";
      for await (const bytes of req) body += bytes.toString("utf8");
      const turn = JSON.parse(body);
      const idempotency = req.headers["idempotency-key"];
      const attempt = { token, workspace, sentWorkspace: req.headers["x-origence-workspace"], idempotency, turn };
      attempts.push(attempt);
      const archiveKey = JSON.stringify([workspace, token, idempotency]);
      const previous = committed.get(archiveKey);
      if (previous && JSON.stringify(previous) !== JSON.stringify(attempt))
        return res.writeHead(409).end("{}");
      committed.set(archiveKey, attempt);
      if (hold) await hold;
      if (loseNextReceipt && token === "Bearer fixture-a") {
        loseNextReceipt = false;
        return res.destroy();
      }
      res.end(JSON.stringify({ state: "archived", session_id: session, turn_id: turn.turn_id, source_event_id: key }));
    });
    t.after(async () => {
      server.closeAllConnections();
      await new Promise(resolve => server.close(resolve));
      rmSync(home, { recursive: true, force: true });
    });
    server.listen(0, "127.0.0.1");
    await once(server, "listening");
    const entry = fileURLToPath(new URL("../plugins/origence/hooks/entry.mjs", import.meta.url));
    const base = `http://127.0.0.1:${server.address().port}`;

    function start(client, data, token, input, upload = false, preload) {
      const env = { ...process.env, OC_API_KEY: token, OC_SERVER_URL: base,
        PLUGIN_DATA: data, CLAUDE_PLUGIN_DATA: data };
      delete env.OC_WORKSPACE_ID;
      delete env.OC_TURN_SYNC_PROJECT;
      delete env.OC_DAILY_EVIDENCE_PROJECT;
      if (input !== false) {
        env.OC_TURN_SYNC_PROJECT = "*";
        env.OC_DAILY_EVIDENCE_PROJECT = home;
      }
      const child = spawn(process.execPath,
        ["--disable-warning=ExperimentalWarning", ...(preload ? ["--require", preload] : []),
          entry, client, ...(upload ? ["--upload"] : [])],
        { cwd: home, env, stdio: ["pipe", "pipe", "pipe"] });
      let response = "", notice = "";
      child.stdout.setEncoding("utf8").on("data", chunk => { response += chunk; });
      child.stderr.setEncoding("utf8").on("data", chunk => { notice += chunk; });
      const closed = once(child, "close").then(([code, signal]) => ({ code, signal, response, notice }));
      child.stdin.end(input && !upload ? JSON.stringify(input) : undefined);
      return { child, closed };
    }

    for (const client of ["codex", "claude-code"]) {
      const data = join(home, client);
      const native = { session_id: `session-${client}`,
        [client === "codex" ? "turn_id" : "prompt_id"]: "entry-turn" };
      const prompt = { ...native, hook_event_name: "UserPromptSubmit", prompt: "Hook question" };
      const stop = { ...native, hook_event_name: "Stop", last_assistant_message: "Hook answer" };
      const invoke = async (event, token = "fixture-a", storage = data) => {
        const result = await start(client, storage, token, event).closed;
        assert.deepEqual(result, { code: 0, signal: null, response: "{}\n", notice: "" });
      };
      const before = attempts.length;
      await invoke(false);
      await invoke({ ...native, hook_event_name: "PostToolUse", tool_response: "Not collected" });
      await invoke(prompt);
      const [directory] = readdirSync(data);
      const state = () => JSON.parse(readFileSync(join(data, directory, "turns-v1.json"), "utf8"));

      let release;
      hold = new Promise(resolve => { release = resolve; });
      try {
        loseNextReceipt = true;
        const startedAt = performance.now();
        await invoke(stop);
        const hookMs = performance.now() - startedAt;
        await waitFor(() => attempts.length === before + 1);
        assert.equal(state().pending.length, 1);
        assert.equal(attempts[before].turn.answer, "Hook answer");
        assert.equal(attempts[before].turn.question, "Hook question");
        assert.equal(attempts[before].sentWorkspace, workspaceA);
        t.diagnostic(`${client} Stop process returned in ${Math.round(hookMs)} ms with the receipt withheld`);
        // Switch scope while A's sender is still waiting. A remains queued;
        // completing B must use its own credentials and turn.
        if (client === "claude-code") {
          await invoke({ ...prompt, prompt: "Question in B" }, "fixture-b");
          await invoke({ ...stop, last_assistant_message: "Answer in B" }, "fixture-b");
          await waitFor(() => attempts.length === before + 2);
          assert.equal(attempts[before + 1].sentWorkspace, workspaceB);
          assert.equal(attempts[before + 1].token, "Bearer fixture-b");
          assert.equal(attempts[before + 1].turn.question, "Question in B");
          assert.equal(state().pending.length, 1);
        }
      } finally {
        hold = undefined;
        release();
      }
      const count = client === "claude-code" ? 3 : 2;
      await waitFor(() => delivered(join(data, directory)) && attempts.length === before + count);
      const first = attempts[before];
      const replay = attempts.at(-1);
      assert.deepEqual(replay, first);
      assert.equal([...committed.values()].filter(attempt =>
        attempt.workspace === workspaceA && attempt.idempotency === first.idempotency).length, 1);
      if (client === "claude-code") {
        const otherDirectory = readdirSync(data).find(name => name !== directory);
        await waitFor(() => delivered(join(data, otherDirectory)));
      }

      // Model a completed local write for which its hook never launched a
      // worker, then kill an actual uploader while the response is held.
      const context = { client, token: "fixture-a", project: home, data, base: origin(base) };
      const later = { ...native, session_id: `later-${client}` };
      await syncArchive(context, { ...prompt, ...later }, "*", () => {});
      await syncArchive(context, { ...stop, ...later }, "*", () => {});
      assert.equal(state().pending.length, 1);
      const interruptedAt = attempts.length;
      hold = new Promise(resolve => { release = resolve; });
      const uploader = start(client, data, "fixture-a", {}, true);
      try {
        await waitFor(() => attempts.length === interruptedAt + 1);
        assert.equal(uploader.child.kill("SIGKILL"), true);
        assert.notEqual((await uploader.closed).code, 0);
        assert.equal(state().pending.length, 1);
      } finally {
        hold = undefined;
        release();
      }
      await invoke({ ...prompt, session_id: `new-process-${client}` });
      await waitFor(() => delivered(join(data, directory)));
      assert.deepEqual(attempts.at(-1), attempts[interruptedAt]);
      assert.equal(attempts.length, interruptedAt + 2);

      // Use a fresh queue and pause only this uploader's local file write,
      // after the server has already returned its archive receipt.
      const slowData = join(home, client + "-slow");
      const slow = { ...context, data: slowData };
      const following = { [client === "codex" ? "turn_id" : "prompt_id"]: "following-turn" };
      await invoke(prompt, "fixture-a", slowData);
      await invoke({ ...prompt, ...following, prompt: "Following question" }, "fixture-a", slowData);
      await syncArchive(slow, stop, "*", () => {});
      const [slowScope] = readdirSync(slowData);
      const gate = join(home, client + "-receipt-gate");
      mkdirSync(gate);
      const preload = join(gate, "pause.cjs");
      writeFileSync(preload, `
        const fs = require("node:fs");
        const { join } = require("node:path");
        const ready = join(__dirname, "ready");
        const release = join(__dirname, "release");
        const original = fs.openSync;
        fs.openSync = (path, ...args) => {
          if (typeof path === "string" && path.endsWith("-v1.json.node-stage") && !fs.existsSync(ready)) {
            fs.writeFileSync(ready, "");
            const deadline = Date.now() + 8000;
            const sleep = new Int32Array(new SharedArrayBuffer(4));
            while (!fs.existsSync(release) && Date.now() < deadline) Atomics.wait(sleep, 0, 0, 10);
            if (!fs.existsSync(release)) fs.writeFileSync(join(__dirname, "expired"), "");
          }
          return original(path, ...args);
        };
        require("node:module").syncBuiltinESMExports();
      `);
      const slowAt = attempts.length;
      const writer = start(client, slowData, "fixture-a", {}, true, preload);
      try {
        await waitFor(() => existsSync(join(gate, "ready")));
        assert.equal(attempts.length, slowAt + 1);
        const startedAt = performance.now();
        await invoke({ ...stop, ...following, last_assistant_message: "Following answer" }, "fixture-a", slowData);
        assert.equal(existsSync(join(gate, "expired")), false);
        const saved = JSON.parse(readFileSync(join(slowData, slowScope, "turns-v1.json"), "utf8"));
        assert.deepEqual(saved.pending.map(item => [item.question, item.answer]), [
          ["Hook question", "Hook answer"], ["Following question", "Following answer"],
        ]);
        assert.equal(attempts.length, slowAt + 1);
        t.diagnostic(`${client} durably saved the next pair in ${Math.round(performance.now() - startedAt)} ms while receipt writing was paused`);
      } finally {
        writeFileSync(join(gate, "release"), "");
        try {
          await waitFor(() => writer.child.exitCode !== null || writer.child.signalCode !== null);
        } finally {
          if (writer.child.exitCode === null && writer.child.signalCode === null) writer.child.kill("SIGKILL");
          await writer.closed;
        }
      }
      assert.deepEqual(await writer.closed, { code: 0, signal: null, response: "", notice: "" });
      await waitFor(() => delivered(join(slowData, slowScope)));
      assert.deepEqual(attempts.slice(slowAt).map(({ turn }) => [turn.question, turn.answer]), [
        ["Hook question", "Hook answer"], ["Following question", "Following answer"],
      ]);
      await invoke({ ...native, hook_event_name: "SessionEnd" }, "fixture-a", slowData);
      const cleaned = readFileSync(join(slowData, slowScope, "turns-v1.json"), "utf8");
      assert.deepEqual(JSON.parse(cleaned).pending, []);
      assert.doesNotMatch(cleaned, /Hook answer|Following answer/);
    }
  });
