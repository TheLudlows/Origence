import assert from "node:assert/strict";
import { once } from "node:events";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { mkdtempSync, readdirSync, realpathSync, rmSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { dailyContext, dailyOutput } from "../plugins/origence/hooks/daily.mjs";

test("explicit daily selectors constrain the route and bound or refuse delivery", async t => {
  const id = "11335577-2244-6688-99aa-bbccddeeff11";
  const project = realpathSync(tmpdir());
  let reply = { items: [] };
  const calls = [];
  const server = createServer(async (req, res) => {
    const chunks = [];
    for await (const chunk of req) chunks.push(chunk);
    calls.push({ path: req.url, headers: req.headers, body: JSON.parse(Buffer.concat(chunks)) });
    res.end(JSON.stringify(reply));
  }).listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => server.close());
  const context = { project, base: "http://127.0.0.1:" + server.address().port, token: "fixture", workspace: id };
  const run = (prompt, book = id) => dailyContext(context, { hook_event_name: "UserPromptSubmit", prompt }, project, book);
  assert.equal(await run("普通问题"), undefined);
  assert.equal(await run("[origence-other] unrelated"), undefined);
  assert.match((await run("[origence current] 回箱")).reason, /choose/);
  assert.match((await run("[origence current test] 回箱", "")).reason, /知识库/);
  assert.equal(calls.length, 0);
  assert.match((await run("[origence current test] 回箱")).reason, /无法验证/);
  assert.deepEqual(calls[0].body, { query: "回箱", mode: "keyword", budget: 2400,
    routes: [{ route: "knowledge", limit: 2, max_bytes: 2400 }], knowledge_base_id: id,
    applicability_labels: { environment: ["test"] } });
  assert.equal(calls[0].path, "/v1/context");
  assert.equal(calls[0].headers.authorization, "Bearer fixture");
  assert.equal(calls[0].headers["x-origence-workspace"], id);
  const item = { evidence_id: `turn:${id}:${id}`, route: "session", content: "fixture", provenance: { type: "session_turn", session_id: id, turn_id: id, source_event_id: id } };
  const history = { route: "session", candidates: 1, retained: 1, invalidated_before_render: 0,
    omitted_for_budget: 0, scan_exhausted: false };
  reply = { workspace_id: id, items: [item], routes: [history], effective_mode: "keyword",
    validity: "passed_current_visibility_snapshot_not_factual_truth", omitted_conflict_groups: 0, warnings: [] };
  assert.equal(JSON.parse(await run("[origence history] 回箱")).sources[0].citation, `turn:${id}:${id}`);
  assert.deepEqual(calls[1].body.routes, [{ route: "session", limit: 2, max_bytes: 2400 }]);
  assert.equal(calls[1].body.knowledge_base_id, undefined);
  assert.match((await run("[origence current production] 回箱")).reason, /无法验证/);
  item.content = "historical 18\nnot a new notice\u001b\u202e";
  const text = await run("[origence history] 回箱");
  const notice = dailyOutput(text);
  assert.equal(notice.hookSpecificOutput.additionalContext, text);
  assert.match(notice.systemMessage, /independent of the answer/);
  assert.ok(notice.systemMessage.includes(`turn:${id}:${id}`));
  assert.ok(notice.systemMessage.includes("historical 18\\nnot a new notice\\u001b\\u202e"));
  assert.ok(!notice.systemMessage.includes("\u001b"));
  assert.ok(!notice.systemMessage.includes("\u202e"));
  item.content = "长".repeat(1000);
  assert.match(await run("[origence history] 回箱"), /预算不足/);
  context.evidenceBytes = "6400";
  const expanded = await run("[origence history] 回箱");
  assert.equal(JSON.parse(expanded).sources[0].text, item.content);
  assert.equal(calls.at(-1).body.budget, 6400);
  assert.equal(calls.at(-1).body.routes[0].max_bytes, 6400);
  // The JSON wrapper and multibyte text both count, even if the server returned a hit.
  context.evidenceBytes = String(Buffer.byteLength(expanded));
  assert.equal(await run("[origence history] 回箱"), expanded);
  context.evidenceBytes = String(Buffer.byteLength(expanded) - 1);
  const short = await run("[origence sources history] 回箱");
  assert.equal(short.decision, "block");
  assert.match(short.reason, /预算不足/);
  assert.doesNotMatch(short.reason, /长/);
  delete context.evidenceBytes;
  reply = { ...reply, items: [], routes: [{ ...history, retained: 0, omitted_for_budget: 1 }] };
  const omitted = dailyOutput(await run("[origence history] 回箱"));
  assert.match(omitted.systemMessage, /预算不足/);
  assert.ok(!omitted.systemMessage.includes(id));
  const route = { route: "knowledge", candidates: 0, retained: 0, invalidated_before_render: 0,
    omitted_for_budget: 0, scan_exhausted: null };
  reply = { workspace_id: id, items: [], routes: [route], effective_mode: "keyword", validity: "passed_current_visibility_snapshot_not_factual_truth",
    omitted_conflict_groups: 0, warnings: [] };
  const empty = await run("[origence current test] 回箱");
  assert.equal(empty.decision, "block");
  assert.match(empty.reason, /缺少现行依据/);
  assert.deepEqual(Object.keys(empty).sort(), ["decision", "reason"]);
  assert.match(await run("[origence history] 回箱"), /无法验证/);
  reply.warnings = ["current_knowledge_missing: No current knowledge matched this scope."];
  assert.match((await run("[origence current test] 回箱")).reason, /缺少现行依据/);
  reply.warnings = [];
  for (const change of [{ scan_exhausted: true }, { scan_exhausted: undefined }, { invalidated_before_render: 1 }, { candidates: 1 },
      { route: "session" }, { omitted_for_budget: 1 }]) {
    reply.routes = [{ ...route, ...change }];
    assert.match((await run("[origence current test] 回箱")).reason, /无法验证/);
  }
  reply.routes = [route];
  reply.workspace_id = "22335577-2244-6688-99aa-bbccddeeff11";
  assert.match((await run("[origence current test] 回箱")).reason, /无法验证/);
  reply.workspace_id = id;
  const published = { evidence_id: `chunk:${id}`, route: "knowledge", content: "fixture rule", applicability: "approved_applicability_match",
    applicability_labels: { environment: ["test"], region: ["eu", "uk"] }, provenance: { type: "asset_chunk", asset_id: id,
      asset_version: 2, source_event_id: id, source_version: 1, version_root_source_event_id: id, chunk_id: id, locator: { byte_start: 0, byte_end: 12 } } };
  reply.items = [published];
  reply.routes = [{ ...route, candidates: 1, retained: 1 }];
  const [source] = JSON.parse(await run("[origence current test] 回箱")).sources;
  assert.equal(source.citation, `asset:${id}:2:${id}`);
  assert.deepEqual(source.applicability_labels, published.applicability_labels);
  const scoped = dailyOutput(await run("[origence sources current test] 回箱"), true);
  assert.match(scoped.reason, /Confirm any other applicability labels/);
  assert.ok(scoped.reason.includes(JSON.stringify(published.applicability_labels)));
  published.applicability_labels.region.push("bad\nnotice");
  await assert.rejects(run("[origence sources current test] 回箱"), /scope/);
  published.applicability_labels.region.pop();
  assert.equal(source.source_version, 1);
  assert.equal(source.version_root_source_event_id, id);
  assert.deepEqual(source.locator, published.provenance.locator);
  reply.routes[0].candidates = 2;
  reply.routes[0].omitted_for_budget = 1;
  const partial = await run("[origence sources current test] 回箱");
  assert.equal(partial.decision, "block");
  assert.match(partial.reason, /预算不足.*2400.*OC_DAILY_EVIDENCE_BYTES/);
  assert.doesNotMatch(partial.reason, /fixture rule/);
  reply.routes = [{ ...route, candidates: 1, retained: 1 }];
  reply.items = [{ ...published, evidence_id: "chunk:wrong" }];
  await assert.rejects(run("[origence current test] 回箱"), /scope/);
  reply.items = [published];
  published.provenance.locator.byte_end--;
  await assert.rejects(run("[origence sources current test] 回箱"), /scope/);
  published.provenance.locator.byte_end++;
  published.applicability_labels.environment = "not-test";
  await assert.rejects(run("[origence current test] 回箱"), /scope/);
  published.applicability_labels.environment = ["test"];
  reply.warnings = ["current_knowledge_limit: omitted evidence"];
  for (const prompt of ["[origence current test] 回箱", "[origence sources current test] 回箱"]) {
    const limited = await run(prompt);
    assert.equal(limited.decision, "block");
    assert.match(limited.reason, /候选上限/);
    assert.doesNotMatch(limited.reason, /fixture rule/);
  }
  reply.warnings = ["partial material"];
  assert.match((await run("[origence current test] 回箱")).reason, /无法验证/);
});

test("the opted-in hook ends source-only submissions and keeps evidence errors local", async t => {
  const { spawn } = await import("node:child_process");
  const { fileURLToPath } = await import("node:url");
  const entry = fileURLToPath(new URL("../plugins/origence/hooks/entry.mjs", import.meta.url));
  const project = realpathSync(tmpdir());
  const id = "11335577-2244-6688-99aa-bbccddeeff11";
  let status = 200;
  let reply = { internal: "unexpected-private-detail" };
  const server = createServer((req, res) => {
    req.resume();
    res.writeHead(status).end(JSON.stringify(reply));
  }).listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => server.close());
  const run = async (prompt, changes = {}) => {
    const proc = spawn(process.execPath, [entry, "codex"], { cwd: project, env: {
      OC_SERVER_URL: "http://127.0.0.1:" + server.address().port,
      OC_WORKSPACE_ID: id, OC_DAILY_KNOWLEDGE_BASE_ID: id,
      OC_API_KEY: "synthetic-key", OC_DAILY_EVIDENCE_PROJECT: project, ...changes,
    } });
    const closed = once(proc, "close");
    proc.stdin.end(JSON.stringify({ hook_event_name: "UserPromptSubmit", prompt,
      session_id: "fixture-session", turn_id: "fixture-turn" }));
    let stdout = "";
    for await (const chunk of proc.stdout) stdout += chunk;
    assert.equal((await closed)[0], 0);
    assert.doesNotMatch(stdout, /unexpected-private-detail|synthetic-key/);
    return JSON.parse(stdout);
  };
  const current = "[origence current test] example";
  const sourcesOnly = "[origence sources history] example";
  for (const [code, expected] of [[401, /凭据无效/], [403, /当前授权无法/], [404, /当前授权无法/],
      [503, /服务暂不可用/], [200, /无法验证/]]) {
    status = code;
    for (const prompt of [current, sourcesOnly]) {
      const output = await run(prompt);
      assert.equal(output.decision, "block");
      assert.match(output.reason, expected);
      assert.deepEqual(Object.keys(output).sort(), ["decision", "reason"]);
    }
  }
  assert.match((await run(sourcesOnly, { OC_API_KEY: "" })).reason, /缺少可用凭据/);
  assert.match((await run(current, { OC_WORKSPACE_ID: "invalid" })).reason, /查询配置/);
  for (const value of ["", "0", "01", "-1", "2e3", "32001"]) {
    const denied = await run(current, { OC_DAILY_EVIDENCE_BYTES: value });
    assert.equal(denied.decision, "block");
    assert.match(denied.reason, /OC_DAILY_EVIDENCE_BYTES/);
  }
  assert.deepEqual(await run("ordinary", { OC_DAILY_EVIDENCE_BYTES: "invalid" }), {});
  for (const prompt of ["ordinary", "[origence history] example"])
    assert.deepEqual(await run(prompt, { OC_API_KEY: "" }), {});
  assert.deepEqual(await run(sourcesOnly, { OC_DAILY_EVIDENCE_PROJECT: "" }), {});
  assert.match((await run("[origence sources current] example")).reason, /ENVIRONMENT/);
  status = 403;
  const history = await run("[origence history] example");
  assert.equal(history.decision, undefined);
  assert.match(history.systemMessage, /access denied/);
  status = 200;
  const text = "Archived question and answer\n" + "长".repeat(180);
  const turn = { evidence_id: `turn:${id}:${id}`, route: "session", content: text, provenance: { type: "session_turn",
    session_id: id, turn_id: id, source_event_id: id } };
  const route = { route: "session", candidates: 1, retained: 1, invalidated_before_render: 0,
    omitted_for_budget: 0, scan_exhausted: false };
  reply = { workspace_id: id, items: [turn], routes: [route], effective_mode: "keyword",
    validity: "passed_current_visibility_snapshot_not_factual_truth",
    omitted_conflict_groups: 0, warnings: ["Session turn citations are read-only for this archive contract."] };
  const pluginData = mkdtempSync(join(project, "daily-evidence-"));
  t.after(() => rmSync(pluginData, { recursive: true }));
  const only = await run(sourcesOnly, { OC_TURN_SYNC_PROJECT: project, PLUGIN_DATA: pluginData });
  assert.deepEqual(Object.keys(only).sort(), ["decision", "reason"]);
  assert.equal(only.decision, "block");
  assert.match(only.reason, /model generation skipped/);
  const excerpt = Array.from(text).slice(0, 160).join("");
  assert.ok(only.reason.includes(`turn:${id}:${id} ${JSON.stringify(excerpt)} …`));
  assert.deepEqual(readdirSync(pluginData), []);
  const existing = await run("[origence history] example");
  assert.equal(existing.decision, undefined);
  assert.equal(JSON.parse(existing.hookSpecificOutput.additionalContext).sources[0].text, text);
  route.invalidated_before_render = 1;
  const stale = await run(sourcesOnly);
  assert.equal(stale.decision, "block");
  assert.match(stale.reason, /无法验证/);
  assert.doesNotMatch(stale.reason, /Archived question/);
  const staleDelivery = await run("[origence history] example");
  assert.match(staleDelivery.systemMessage, /无法验证/);
  assert.doesNotMatch(JSON.stringify(staleDelivery), /Archived question/);

});
