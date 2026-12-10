// Chromium regression through the built console, real API and worker, and a synthetic extraction endpoint.
const assert = require("node:assert/strict");
const { spawn } = require("node:child_process");
const { once } = require("node:events");
const { mkdtemp, rm } = require("node:fs/promises");
const { createServer } = require("node:http");
const { tmpdir } = require("node:os");
const { join } = require("node:path");
const { setTimeout: sleep } = require("node:timers/promises");
const { chromium } = require("playwright");
const { seedWorkspace } = require("./browser-fixture-workspaces.cjs");

const bin = process.env.ORIGENCE_BIN ?? join(__dirname, "../../target/debug/origence");
const predicate = "travel.hotel_cap";
const prefix = "合成通知 🦀：";
const source = (date, value) => `${prefix}云舟境内酒店报销上限自${date}起为每晚${value} 元。`;
const currentSource = source("2026-01-01", 100);
const futureSource = source("2026-12-01", 80);

async function listen(server) {
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  return `http://127.0.0.1:${server.address().port}`;
}

async function waitFor(check) {
  for (let attempt = 0; attempt < 100; attempt++) {
    if (await check()) return;
    await sleep(100);
  }
  throw new Error("Origence did not reach the expected state");
}

const model = createServer(async (request, response) => {
  const parts = [];
  for await (const part of request) parts.push(part);
  const input = JSON.parse(Buffer.concat(parts).toString());
  const { source: content } = JSON.parse(input.messages[1].content);
  const quote = content.slice(prefix.length);
  const [, date, value] = /自(\d{4}-\d{2}-\d{2})起为每晚(\d+ 元)/.exec(quote);
  const fact = {
    identity: { subject: { kind: "project", stable_id: "云舟" }, predicate, context: { region: "境内" } },
    statement: { quote, value, byte_start: Buffer.byteLength(prefix), byte_end: Buffer.byteLength(content) },
    effective_date: date,
  };
  response.writeHead(200, { "Content-Type": "application/json" });
  response.end(JSON.stringify({ choices: [{ message: { content: JSON.stringify({ facts: [fact] }) } }] }));
});

async function preview(page, origin, token, date) {
  await page.goto(`${origin}/#contexts`);
  if (token) {
    await page.getByLabel("访问 Key", { exact: true }).fill(token);
    await page.getByRole("button", { name: "使用 Key 登录", exact: true }).click();
  }
  await page.getByLabel("任务与查询").fill("云舟境内酒店报销上限是多少？");
  const asOf = page.getByLabel("记忆业务日期（UTC）");
  if (!(await asOf.isVisible())) await page.getByText("高级条件与预算", { exact: true }).click();
  await asOf.fill(date);
  await page.getByRole("button", { name: "预览上下文" }).click();
  const memory = page.locator("details.source").filter({ hasText: `云舟 · ${predicate}` });
  await memory.locator(":scope > summary").click();
  return memory;
}

(async () => {
  const dir = await mkdtemp(join(tmpdir(), "origence-policy-browser-"));
  const reservation = createServer();
  let host, hostExit, relay, browser;
  try {
    const modelOrigin = await listen(model);
    const apiOrigin = await listen(reservation);
    await new Promise((resolve) => reservation.close(resolve));
    const writer = seedWorkspace(dir, "synthetic policy fixture", undefined);
    host = spawn(bin, ["--data-dir", dir, "serve", "--local", "--bind", new URL(apiOrigin).host], {
      env: { ...process.env, OC_ENABLE_MODELS: "true", OC_EMBEDDING_MODEL: "", OC_EXTRACTION_BASE_URL: modelOrigin, OC_EXTRACTION_MODEL: "fixture", OC_MODEL_API_KEY: "fixture", RUST_LOG: "warn" },
      stdio: ["ignore", "ignore", "inherit"],
    });
    hostExit = once(host, "exit");
    await waitFor(async () => {
      if (host.exitCode !== null) throw new Error(`Origence exited with ${host.exitCode}`);
      return (await fetch(`${apiOrigin}/health/ready`).catch(() => null))?.ok;
    });
    const api = (path, body, key, method = body ? "POST" : "GET") => fetch(apiOrigin + path, {
      method,
      headers: { Authorization: `Bearer ${writer.token}`, "Content-Type": "application/json", ...(key ? { "Idempotency-Key": key } : {}) },
      body: body && JSON.stringify(body),
    });
    assert.equal((await api("/admin/memory-properties", { predicate, cardinality: "single", required_context: ["region"] }, "property")).status, 200);
    const retain = async (content, key) => {
      const response = await api("/v1/memories/retain", { content }, key);
      assert.ok(response.ok);
      const receipt = await response.json();
      await waitFor(async () => {
        const result = await (await api(`/v1/jobs/${receipt.job_id}`)).json();
        assert.notEqual(result.state, "failed");
        return result.state === "completed";
      });
      return receipt.source_event_id;
    };
    await retain(currentSource, "original");
    const futureId = await retain(futureSource, "future");

    const { createUiServer } = await import("../dist/server.js");
    relay = createUiServer({ apiBaseUrl: apiOrigin });
    const origin = await listen(relay);
    browser = await chromium.launch({ executablePath: process.env.CHROMIUM });
    const writerPage = await browser.newPage();
    const writerMemory = await preview(writerPage, origin, writer.token, "2026-11-30");
    await writerMemory.getByText("2026-11-30 的结论 · 100 元", { exact: true }).waitFor();
    const future = writerMemory.locator(".citation").filter({ hasText: futureId });
    const openOriginal = future.getByRole("button", { name: "打开原文" });
    await openOriginal.click();
    await future.locator("mark").waitFor();
    assert.equal(await future.locator("mark").textContent(), futureSource.slice(prefix.length));
    assert.equal(await future.locator("mark").evaluate((mark) => mark.parentElement.textContent), futureSource);

    const after = await preview(writerPage, origin, null, "2026-12-01");
    await after.getByText("2026-12-01 的结论 · 80 元", { exact: true }).waitFor();
    const afterCitation = after.locator(".citation").filter({ hasText: futureId });
    const reopen = afterCitation.getByRole("button", { name: "打开原文" });
    await reopen.click();
    await afterCitation.locator("mark").waitFor();
    assert.ok((await api(`/v1/events/${futureId}`, null, "withdraw-future", "DELETE")).ok);
    await reopen.click();
    await afterCitation.getByRole("status").filter({ hasText: "来源已删除或不可访问。" }).waitFor();
    assert.equal(await afterCitation.locator("mark").count(), 0);
    console.log("PASS: dated console answers, original UTF-8 source opening, and withdrawal on reopen");
  } finally {
    await browser?.close();
    relay?.closeAllConnections();
    relay?.close();
    model.closeAllConnections();
    model.close();
    host?.kill();
    await hostExit;
    await rm(dir, { recursive: true, force: true });
  }
})().catch((error) => { console.error(error); process.exitCode = 1; });
