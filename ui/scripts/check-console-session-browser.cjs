const assert = require("node:assert/strict");
const { once } = require("node:events");
const { createServer } = require("node:http");
const { chromium } = require("playwright");

const alpha = "11111111-1111-4111-8111-111111111111";
const beta = "22222222-2222-4222-8222-222222222222";
const excluded = "33333333-3333-4333-8333-333333333333";
const singleWorkspace = "55555555-5555-4555-8555-555555555555";
const workspaceKey = "oc_" + "a".repeat(64);
const deploymentKey = "oc_admin_" + "b".repeat(64);
const publication = "66666666-6666-4666-8666-666666666666";
const reviewCursor = "77777777-7777-4777-8777-777777777777";
const retainedSource = "88888888-8888-4888-8888-888888888888";
const password = "console-fixture-密码-01";
const threadPath = `sessions/${singleWorkspace}/threads/${alpha}/turns`;
const threads = { items: [
  { session_id: singleWorkspace, thread_id: alpha, client: "codex",
    turn_count: 1, last_turn_at: Date.now() },
  { session_id: singleWorkspace, thread_id: beta, client: "claude_code",
    turn_count: 2, last_turn_at: 1770000000000 },
], next_after: null };
async function listen(server) {
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  return `http://127.0.0.1:${server.address().port}`;
}

async function run() {
  const { createUiServer } = await import("../dist/server.js");
  const { hashConsolePassword } = await import("../dist/console-accounts.js");
  const knowledge = { asset_id: alpha, title: "共享运维手册", version: 1, kind: "knowledge",
    content: "发布版运维知识正文", source_event_id: excluded, content_hash: "a".repeat(64),
    identity: null, normalization_status: "not_applicable", restored_from: null };
  let submission;
  let reviewRetry = false;
  const upstream = createServer(async (req, res) => {
    const url = new URL(req.url, "http://fixture.invalid");
    const { pathname: path } = url;
    const readJson = async () => {
      const parts = [];
      for await (const part of req) parts.push(part);
      return JSON.parse(Buffer.concat(parts).toString());
    };
    const send = (value, status = 200) => {
      res.writeHead(status, { "Content-Type": "application/json" });
      res.end(JSON.stringify(value));
    };
    if (path === "/health/ready") return send({ status: "ready" });
    if (req.headers.authorization === `Bearer ${deploymentKey}`) {
      const base = "/admin/deployment/workspaces";
      const review = "/admin/deployment/global-knowledge";
      if (path === "/admin/deployment/me") return send({ role: "deployment_admin" });
      if (path === review) {
        if (submission?.state === "pending" && url.searchParams.get("state") === "pending") {
          if (url.searchParams.get("after") !== reviewCursor)
            return send({ items: [{ ...submission, publication_id: reviewCursor, title: "另一条待审核知识" }], next_after: reviewCursor });
          if (!reviewRetry) {
            reviewRetry = true;
            return send({ error: { message: "模拟审核分页失败" } }, 502);
          }
        }
        return send({ items: submission?.state === url.searchParams.get("state") ? [submission] : [], next_after: null });
      }
      if (path === `${review}/${publication}`) return send(submission);
      if (path === `${review}/${publication}/review` && req.method === "POST") {
        const { decision } = await readJson();
        submission.state = decision === "approve" ? "approved" : decision === "withdraw" ? "withdrawn" : "rejected";
        return send(submission);
      }
      if (path === base) return send({ items: [{ workspace_id: singleWorkspace, name: "Alpha space" }, { workspace_id: beta, name: "Beta space" }], next_after: null });
      if (path === `${base}/${singleWorkspace}/session-threads`) return send(threads);
      if (path === `${base}/${singleWorkspace}/${threadPath}` ||
          path === `${base}/${singleWorkspace}/sessions/${singleWorkspace}/turns`)
        return send({ turns: [{ sequence: 1, session_id: singleWorkspace, turn_id: beta, source_event_id: excluded,
          created_at: 1770000000000, question: "管理员可见问题", answer: "管理员查看原始会话", used_evidence: [], feedback: [] }], next_after: null });
      if (path === `${base}/${singleWorkspace}/assets`)
        return send({ items: [{ asset_id: alpha, title: "Unnormalized evidence", version: 1 }], next_after: null });
      if (path === `${base}/${singleWorkspace}/assets/${alpha}`)
        return send({ asset_id: alpha, kind: "memory", title: "Unnormalized evidence", normalization_status: "unnormalized",
          version: 1, content: "Recorded memory body", source_event_id: retainedSource,
          source_turn: { session_id: singleWorkspace, turn_id: beta, sequence: 1, source_event_id: excluded } });
      if (path === `${base}/${singleWorkspace}/events/${retainedSource}` && req.method === "DELETE")
        return send({ id: retainedSource, blocked: true });
      return send({}, 404);
    }
    if (req.headers.authorization === `Bearer ${workspaceKey}`) {
      if (path === "/v1/whoami") return send({ id: singleWorkspace, workspace_id: singleWorkspace, role: "workspace" });
      if (path === "/v1/workspaces") return send({ workspaces: [{ workspace_id: singleWorkspace, name: "Alpha space", role: "workspace", is_default: true }] });
      if (path === `/v1/assets/${alpha}`) return send(knowledge);
      if (path === "/v1/assets") return send({ items: [knowledge], next_after: null });
      if (path === "/v1/context")
        return send({ effective_mode: "keyword", warnings: [], routes: [{ route: "knowledge", omitted_for_budget: 0 }],
          items: [{ route: "knowledge", title: knowledge.title, content: knowledge.content, provenance: {
            type: "asset_chunk", asset_id: knowledge.asset_id, asset_version: knowledge.version,
          } }] });
      if (path === "/v1/global-knowledge" && req.method === "POST") {
        assert.deepEqual(await readJson(), { asset_id: alpha, version: 1 });
        submission ??= { publication_id: publication, workspace_id: singleWorkspace, title: knowledge.title,
          version: knowledge.version, content: knowledge.content, state: "pending" };
        return send(submission);
      }
      if (path === `/v1/global-knowledge/${publication}` && submission?.state === "approved") return send(submission);
      if (path === "/v1/session-threads") return send(threads);
      if (path === `/v1/${threadPath}`)
        return send({ turns: [{ sequence: 1, created_at: 1770000000000, turn_id: singleWorkspace,
          question: "**归档问题**\n补充说明", answer: "### 归档原文\n\n```text\n保留代码\n```", used_evidence: [], feedback: [] }],
          next_after: null, through_sequence: "1" });
      return send({}, 404);
    }
    return send({}, 401);
  });
  let ui, keyUi, browser;
  try {
    const passwordHash = await hashConsolePassword(password);
    const apiBaseUrl = await listen(upstream);
    ui = createUiServer({
      apiBaseUrl,
      administrator: { passwordHash, deploymentAuthorization: `Bearer ${deploymentKey}` },
    });
    const base = await listen(ui);
    browser = await chromium.launch({ executablePath: process.env.CHROMIUM });
    const context = await browser.newContext({ viewport: { width: 375, height: 800 }, hasTouch: true });
    const page = await context.newPage();
    page.setDefaultTimeout(5000);
    await page.goto(base + "/#knowledge");
    const username = page.getByLabel("账号", { exact: true });
    const passwordField = page.getByLabel("密码", { exact: true });
    const accountLogin = page.getByRole("button", { name: "登录", exact: true });
    const switchToKey = page.getByRole("button", { name: "用 Key 登录", exact: true });
    const alternateKeyField = page.getByLabel("访问 Key", { exact: true });
    const focused = (control) => control.evaluate((node) => node === document.activeElement);
    await username.fill("admin");
    assert.equal(await alternateKeyField.count(), 0);
    assert.equal(await page.locator(".login form").count(), 1);
    await passwordField.fill(password);
    await page.keyboard.press("Tab");
    assert.equal(await focused(accountLogin), true);
    await page.keyboard.press("Tab");
    assert.equal(await focused(switchToKey), true);
    await page.keyboard.press("Enter");
    assert.equal(await focused(alternateKeyField), true);
    assert.equal(await username.count(), 0);
    assert.equal(await page.locator(".login form").count(), 1);
    await alternateKeyField.fill(workspaceKey);
    await page.getByRole("button", { name: "用账号密码登录", exact: true }).tap();
    assert.equal(await focused(username), true);
    assert.equal(await username.inputValue(), "admin");
    assert.equal(await passwordField.inputValue(), "");
    assert.equal(await alternateKeyField.count(), 0);
    await passwordField.fill(password);
    await accountLogin.click();
    await page.getByRole("heading", { name: "管理员", exact: true }).waitFor();
    await page.getByRole("button", { name: "Beta space", exact: true }).waitFor();
    await page.reload();
    await page.getByRole("heading", { name: "管理员", exact: true }).waitFor();
    assert.equal((await context.cookies()).find((cookie) => cookie.name.startsWith("origence-console-")).httpOnly, true);
    await page.getByRole("button", { name: "退出", exact: true }).click();
    await page.goto(base + "/#sessions");
    await switchToKey.tap();
    assert.equal(await alternateKeyField.inputValue(), "");
    await alternateKeyField.fill(workspaceKey);
    await page.getByRole("button", { name: "使用 Key 登录", exact: true }).click();
    await page.getByRole("heading", { name: "会话", exact: true }).waitFor();
    await page.getByRole("button", { name: /^Codex 会话/ }).click();
    await page.getByText("归档原文", { exact: true }).waitFor();
    await page.getByRole("button", { name: "退出", exact: true }).click();
    await username.waitFor();
    console.log("PASS single-form account/Key switch, keyboard focus, credential reset, and Key sign-in with accounts configured (synthetic HTTP, Chromium)");

    keyUi = createUiServer({ apiBaseUrl });
    const keyBase = await listen(keyUi);
    const keyPage = await context.newPage();
    keyPage.setDefaultTimeout(5000);
    await keyPage.goto(keyBase + "/#archive");
    const keyField = keyPage.getByLabel("访问 Key", { exact: true });
    await keyField.fill(workspaceKey);
    assert.equal(await keyPage.getByLabel("账号", { exact: true }).count(), 0);
    assert.equal(await keyPage.getByRole("button", { name: "用账号密码登录", exact: true }).count(), 0);
    await keyPage.getByRole("button", { name: "使用 Key 登录", exact: true }).click();
    await keyPage.waitForURL("**/#sessions");
    await keyPage.getByRole("heading", { name: "会话", exact: true }).waitFor();
    const threadRow = keyPage.getByRole("button", { name: /^Codex 会话/ });
    const olderThread = keyPage.getByRole("button", { name: /^Claude Code 会话/ });
    await threadRow.getByText("在线", { exact: true }).waitFor();
    await olderThread.waitFor();
    assert.equal(await olderThread.getByText("在线", { exact: true }).count(), 0);
    const firstRow = await threadRow.boundingBox();
    const secondRow = await olderThread.boundingBox();
    assert.ok(secondRow.y >= firstRow.y + firstRow.height && secondRow.x === firstRow.x);
    assert.equal(await keyPage.getByText("归档原文", { exact: true }).count(), 0);
    await threadRow.click();
    await keyPage.getByRole("heading", { name: "归档原文", exact: true }).waitFor();
    assert.equal(await keyPage.locator(".turn-question strong").innerText(), "归档问题");
    assert.equal((await keyPage.locator(".turn-answer pre code").innerText()).trim(), "保留代码");
    assert.equal(await keyPage.getByRole("list", { name: "工作区", exact: true }).innerText(), "Alpha space");
    assert.equal(await keyPage.getByRole("button", { name: /删除这一轮|清空会话记录|API Key/ }).count(), 0);
    await keyPage.getByRole("button", { name: "返回会话列表" }).click();
    assert.equal(await focused(threadRow), true);
    await keyPage.reload();
    await threadRow.click();
    await keyPage.getByText("归档原文", { exact: true }).waitFor();
    assert.equal(await keyPage.evaluate(() => localStorage.length), 0);
    console.log("PASS workspace Key sign-in, legacy bookmark redirect, and private session navigation (synthetic HTTP, Chromium)");
    await keyPage.goto(`${keyBase}/#asset/${alpha}?version=1`);
    await keyPage.getByRole("button", { name: "提交到全局知识审核" }).click();
    await keyPage.getByText("全局知识 v1 · 待审核", { exact: true }).waitFor();
    await keyPage.goto(`${keyBase}/#global-knowledge/${publication}`);
    await keyPage.getByRole("heading", { name: "暂时无法读取", exact: true }).waitFor();
    await keyPage.getByRole("button", { name: "退出", exact: true }).click();
    await keyPage.goto(base);
    await keyPage.getByLabel("账号", { exact: true }).fill("admin");
    await keyPage.getByLabel("密码", { exact: true }).fill(password);
    await keyPage.getByRole("button", { name: "登录", exact: true }).click();
    await keyPage.getByRole("heading", { name: "管理员", exact: true }).waitFor();
    await keyPage.getByRole("button", { name: "Beta space", exact: true }).waitFor();
    await keyPage.getByRole("button", { name: "Alpha space", exact: true }).click();
    await keyPage.getByRole("heading", { name: "会话", exact: true }).waitFor();
    await threadRow.click();
    await keyPage.getByText("管理员查看原始会话", { exact: true }).waitFor();
    assert.equal(await keyPage.getByRole("button", { name: /删除|清空/ }).count(), 0);
    await keyPage.getByRole("button", { name: "记忆", exact: true }).click();
    const findMemory = keyPage.getByLabel("查找已加载记忆");
    await findMemory.fill("no such text");
    await keyPage.getByText("没有匹配的记忆", { exact: true }).waitFor();
    await findMemory.fill("memory body");
    await keyPage.getByLabel("记忆类型").selectOption("evidence");
    await keyPage.getByRole("button", { name: "Recorded memory body", exact: true }).click();
    await keyPage.getByRole("tab", { name: "原始来源" }).click();
    await keyPage.getByText("管理员查看原始会话", { exact: true }).waitFor();
    keyPage.once("dialog", dialog => dialog.accept());
    await keyPage.getByRole("button", { name: "撤回来源", exact: true }).click();
    await keyPage.getByRole("heading", { name: "内容已阻断", exact: true }).waitFor();
    await keyPage.getByRole("button", { name: "全局知识审核", exact: true }).click();
    await keyPage.getByText("另一条待审核知识", { exact: true }).waitFor();
    await keyPage.getByRole("button", { name: "加载更多", exact: true }).click();
    await keyPage.getByText("模拟审核分页失败", { exact: true }).waitFor();
    await keyPage.getByRole("button", { name: "重试", exact: true }).click();
    await keyPage.getByRole("button", { name: "查看 共享运维手册", exact: true }).click();
    await keyPage.getByText(knowledge.content, { exact: true }).waitFor();
    await keyPage.getByRole("button", { name: "批准发布", exact: true }).click();
    await keyPage.getByText(/v1 · 已发布/).waitFor();
    await keyPage.getByRole("button", { name: "退出", exact: true }).click();
    await keyPage.goto(keyBase);
    await keyField.fill(workspaceKey);
    await keyPage.getByRole("button", { name: "使用 Key 登录", exact: true }).click();
    await keyPage.getByRole("button", { name: "知识管理", exact: true }).click();
    await keyPage.getByLabel("搜索内容", { exact: true }).fill("运维");
    await keyPage.getByRole("button", { name: "检索", exact: true }).click();
    await keyPage.getByRole("button", { name: "查看版本 v1", exact: true }).click();
    await keyPage.waitForURL(`**/#asset/${alpha}?version=1`);
    assert.equal(await keyPage.getByRole("navigation", { name: "主导航" })
      .getByRole("button", { name: "全局知识", exact: true }).count(), 0);
    await keyPage.goto(`${keyBase}/#global-knowledge/${publication}`);
    await keyPage.getByText(knowledge.content, { exact: true }).waitFor();
    await keyPage.getByRole("button", { name: "返回知识管理", exact: true }).click();
    await keyPage.waitForURL("**/#knowledge");
    await keyPage.getByRole("button", { name: "退出", exact: true }).click();
    await keyPage.goto(base);
    await keyPage.getByLabel("账号", { exact: true }).fill("admin");
    await keyPage.getByLabel("密码", { exact: true }).fill(password);
    await keyPage.getByRole("button", { name: "登录", exact: true }).click();
    await keyPage.getByRole("button", { name: "全局知识审核", exact: true }).click();
    await keyPage.getByLabel("审核状态").selectOption("approved");
    await keyPage.getByRole("button", { name: "查看 共享运维手册", exact: true }).click();
    await keyPage.getByRole("button", { name: "下架", exact: true }).click();
    await keyPage.getByText(/v1 · 已下架/).waitFor();
    console.log("PASS workspace knowledge navigation, explicit shared release, deployment review, and withdrawal (synthetic HTTP, Chromium)");
    console.log("PASS deployment administrator sign-in, workspace browsing, archive provenance, and retained source withdrawal (synthetic HTTP, Chromium)");
    console.log("PASS console login, administrator account reload, scoped workspace Key mode, keyboard focus and sign-out (synthetic HTTP, Chromium)");
  } finally {
    await browser?.close();
    for (const server of [ui, keyUi, upstream]) {
      server?.closeAllConnections();
      server?.close();
    }
  }
}

run().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
