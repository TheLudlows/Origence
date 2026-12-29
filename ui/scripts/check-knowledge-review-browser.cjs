// Real console and client workflow, driven by tools/knowledge_review_smoke.py.
const assert = require("node:assert/strict");
const { once } = require("node:events");
const { readFileSync } = require("node:fs");
const { chromium } = require("playwright");
const { signInWithKey } = require("./browser-fixture-workspaces.cjs");

const fixture = JSON.parse(readFileSync(0, "utf8"));
const named = (page, name) => page.getByRole("button", { name, exact: true });
const isWrite = (response, tail, method = "POST") => response.url().endsWith(tail) && response.request().method() === method;
const title = "合成审核手册";
const tag = "reviewbrowserstablemarker";
const reviewedText = (units) => `# 适用限额\n\nScope: production\nEffective: 2026-12-05\n\n${tag} limit is ${units} units.\n`;

async function run() {
  const { createUiServer } = await import("../dist/server.js");
  const { loadLocalConsoleAdmin } = await import("../dist/console-accounts.js");
  const server = createUiServer({ apiBaseUrl: fixture.upstream, administrator: await loadLocalConsoleAdmin(fixture.data) });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const origin = `http://127.0.0.1:${server.address().port}`;
  let browser;
  try {
    browser = await chromium.launch({ executablePath: process.env.CHROMIUM });
    const a = await browser.newPage(), admin = await browser.newPage(), b = await browser.newPage();
    for (const page of [a, admin, b]) page.setDefaultTimeout(10000);
    await admin.goto(origin);
    await admin.getByLabel("账号", { exact: true }).fill("admin");
    await admin.getByLabel("密码", { exact: true }).fill("123");
    await named(admin, "登录").click();
    await named(admin, "review-fixture").click();
    await named(admin, "知识评审").click();
    await admin.getByRole("combobox", { name: /知识库/ }).selectOption(fixture.library);
    await admin.getByLabel("写入必须送审").check();
    const policyRoute = "**/review-policy";
    let lostKey;
    let committed = false;
    await admin.route(policyRoute, async route => {
      if (route.request().method() !== "PUT") return route.continue();
      lostKey = route.request().headers()["idempotency-key"];
      const upstream = await route.fetch();
      committed = upstream.ok() && (await upstream.json()).version === 2;
      await route.abort("failed");
    });
    await Promise.all([admin.waitForEvent("requestfailed", request => request.url().endsWith("/review-policy")),
      named(admin, "保存库级评审策略").click()]);
    assert.ok(committed && lostKey);
    await admin.unroute(policyRoute);
    const [policy] = await Promise.all([admin.waitForResponse(r => isWrite(r, "/review-policy", "PUT")), named(admin, "保存库级评审策略").click()]);
    assert.equal(policy.status(), 200);
    assert.equal(policy.request().headers()["idempotency-key"], lostKey);
    assert.equal((await policy.json()).version, 2);

    for (const [page, key] of [[a, fixture.owner], [b, fixture.reader]]) {
      await page.goto(`${origin}/#knowledge`);
      await named(page, "用 Key 登录").click();
      await signInWithKey(page, key);
    }
    async function propose(units, existing) {
      if (existing) {
        await a.goto(`${origin}/#asset/${existing}?version=1`);
        await named(a, "更新内容").click();
      } else {
        await named(a, "＋ 新建 / 上传").click();
        await a.getByLabel("目标知识库").selectOption(fixture.library);
      }
      await a.getByLabel("文档标题").fill(title);
      await a.getByRole("combobox", { name: "格式", exact: true }).selectOption("markdown");
      const content = reviewedText(units);
      if (existing) await a.getByRole("textbox", { name: "正文", exact: true }).fill(content);
      else await a.getByLabel(/上传文件/).setInputFiles({
        name: "review.md", mimeType: "text/markdown", buffer: Buffer.from(content),
      });
      if (existing) {
        assert.ok(await a.getByLabel("正式", { exact: true }).isChecked());
        await a.getByLabel("正式", { exact: true }).uncheck();
        await a.getByLabel("预发", { exact: true }).check();
      } else {
        await named(a, "提交发布").click();
        await a.getByText("该知识库要求评审。请再次确认创建评审稿。", { exact: false }).waitFor();
        await a.getByLabel("正式", { exact: true }).check();
      }
      const [response] = await Promise.all([a.waitForResponse(r => isWrite(r, "/knowledge-reviews")), named(a, "创建知识评审稿").click()]);
      assert.equal(response.status(), 200);
      assert.deepEqual(response.request().postDataJSON().document.applicability_labels,
        { environment: [existing ? "staging" : "production"] });
      const { draft_id } = await response.json();
      await a.getByText("已创建评审稿", { exact: true }).waitFor();
      await a.getByText("稿件发布后才会进入已发布知识。", { exact: true }).waitFor();
      await named(a, "提交评审").click();
      await a.getByText(/^待审核 · 修订 1/).waitFor();
      return draft_id;
    }
    async function approve(id, environment, checkDifference = false) {
      await named(admin, "刷新评审列表").click();
      await named(admin, `待审核 · r1 · ${id}`).click();
      await admin.getByRole("heading", { name: "版本差异" }).waitFor();
      if (checkDifference) {
        await admin.getByText(/原有片段/).waitFor();
        assert.ok(await admin.getByText(/limit is 100 units/).count());
        assert.ok(await admin.getByText(/limit is 80 units/).count());
      }
      await admin.getByText("整份文档适用标签 环境：" + environment, { exact: true }).waitFor();
      await admin.getByLabel("理由", { exact: true }).fill("已核对指定修订与原件");
      await admin.getByLabel("确认所选标签适用于整份文档").check();
      const [response] = await Promise.all([admin.waitForResponse(r => isWrite(r, `${id}/decision`)), named(admin, "批准此修订").click()]);
      assert.equal(response.status(), 200);
      assert.equal(response.request().postDataJSON().expected_revision, 1);
      await a.getByRole("button", { name: "刷新稿件", exact: true }).click();
      await a.getByText(/^已批准 · 修订 1/).waitFor();
    }
    async function publish(id) {
      const [response] = await Promise.all([a.waitForResponse(r => isWrite(r, `${id}/action`)), named(a, "显式发布").click()]);
      assert.equal(response.status(), 200);
      await a.getByText(/^已发布 · 修订 1/).waitFor();
      const asset = (await response.json()).asset_id;
      await named(a.getByRole("dialog"), "关闭").click();
      return asset;
    }
    async function search(environment = "") {
      await b.goto(`${origin}/#knowledge`);
      await b.getByRole("combobox", { name: /知识库/ }).selectOption(fixture.library);
      await b.getByLabel("搜索内容", { exact: true }).fill(tag);
      await b.getByRole("combobox", { name: "适用环境", exact: true }).selectOption(environment);
      await named(b, "检索").click();
    }
    const bareRestore = [];
    a.on("request", request => {
      if (request.url().endsWith("/restore") && request.method() === "POST") bareRestore.push(request);
    });
    await a.goto(`${origin}/#asset/${fixture.unlabelled}?version=1`);
    await a.route(policyRoute, route => route.abort("failed"), { times: 1 });
    await named(a, "恢复此版本").click();
    await a.getByRole("alert").waitFor();
    assert.equal(await a.getByRole("dialog").count(), 0);
    await named(a, "恢复此版本").click();
    const unlabelled = a.getByRole("dialog", { name: "创建恢复评审稿" });
    await unlabelled.getByText(/以当前 v2 为基线/).waitFor();
    assert.equal(await unlabelled.getByRole("combobox", { name: "格式", exact: true }).inputValue(), "markdown");
    assert.equal(await unlabelled.getByLabel("正文", { exact: true }).inputValue(), fixture.original);
    await unlabelled.getByLabel("正式", { exact: true }).check();
    const [submitted] = await Promise.all([
      a.waitForResponse(r => isWrite(r, "/knowledge-reviews")),
      named(unlabelled, "创建知识评审稿").click(),
    ]);
    assert.equal(submitted.status(), 200);
    const input = submitted.request().postDataJSON();
    assert.equal(input.asset_id, fixture.unlabelled);
    assert.equal(input.expected_version, 2);
    const pending = (await submitted.json()).draft_id;
    await named(a, "提交评审").click();
    await a.getByText(/^待审核 · 修订 1/).waitFor();
    await approve(pending, "正式");
    assert.equal(await publish(pending), fixture.unlabelled);
    await b.goto(`${origin}/#asset/${fixture.unlabelled}?version=3`);
    await b.getByRole("tabpanel", { name: "正文" }).getByRole("heading", { name: "夜班交接" }).waitFor();
    // A missing library list must not silently leave the author with only an unfiled upload.
    const libraries = "**/knowledge-bases?limit=100";
    await a.route(libraries, route => route.abort("failed"), { times: 1 });
    await a.goto(`${origin}/#knowledge`);
    await named(a, "重新加载知识库").waitFor();
    assert.ok(await named(a, "＋ 新建 / 上传").isDisabled());
    let blockedWhileLoading;
    await a.route(libraries, async route => {
      blockedWhileLoading = await named(a, "＋ 新建 / 上传").isDisabled();
      await route.continue();
    }, { times: 1 });
    await named(a, "重新加载知识库").click();
    const first = await propose(100);
    assert.ok(blockedWhileLoading);
    await approve(first, "正式");
    await search();
    await b.getByRole("heading", { name: "未找到匹配的知识" }).waitFor();
    const asset = await publish(first);
    const second = await propose(80, asset);
    await approve(second, "预发", true);
    await search();
    await named(b, "查看版本 v1").waitFor();
    assert.equal(await publish(second), asset);
    await search("production");
    await b.getByRole("heading", { name: "未找到匹配的知识" }).waitFor();
    await search("staging");
    await named(b, "查看版本 v2").click();
    await b.waitForURL(url => url.hash === `#asset/${asset}?version=2`);
    const readPublished = async (units) => {
      const body = b.getByRole("tabpanel", { name: "正文" });
      await body.getByRole("heading", { name: "适用限额" }).waitFor();
      await body.getByText(`${tag} limit is ${units} units.`, { exact: true }).waitFor();
      await named(body, "查看 Markdown 原文").click();
      assert.equal(await body.locator("pre.asset-prose").textContent(), reviewedText(units));
    };
    await readPublished(80);
    await b.goto(`${origin}/#asset/${asset}?version=1`);
    await readPublished(100);
    await a.goto(`${origin}/#knowledge-review/${first}`);
    await a.getByText(/^已发布 · 修订 1/).waitFor();
    assert.equal(await named(a, "保存新修订").count(), 0);
    await named(a, "查看发布版本").click();
    await a.waitForURL(url => url.hash === `#asset/${asset}?version=1`);
    await named(a, "创建恢复评审稿").click();
    const restore = a.getByRole("dialog", { name: "创建恢复评审稿" });
    await restore.getByText(/已带入 v1 的标题和正文，以当前 v2 为基线/).waitFor();
    assert.match(await restore.getByRole("textbox", { name: "正文", exact: true }).inputValue(), /limit is 100 units/);
    assert.equal(await restore.getByLabel("文档标题").inputValue(), title);
    assert.equal(await restore.getByLabel("先创建知识评审稿").isDisabled(), true);
    for (const environment of ["正式", "预发", "测试"]) {
      assert.equal(await restore.getByLabel(environment, { exact: true }).isChecked(), false);
    }
    const noScope = restore.getByLabel("确认此修订不标注任何适用标签", { exact: true });
    assert.equal(await noScope.isChecked(), false);
    await restore.getByRole("button", { name: "创建知识评审稿", exact: true }).click();
    await restore.getByText("请选择适用环境，或确认此修订不标注任何适用标签。", { exact: true }).waitFor();
    await restore.getByLabel("测试", { exact: true }).check();
    assert.equal(await noScope.isVisible(), false);
    const [restored] = await Promise.all([
      a.waitForResponse(r => isWrite(r, "/knowledge-reviews")),
      named(a, "创建知识评审稿").click(),
    ]);
    assert.equal(restored.status(), 200);
    const restoredInput = restored.request().postDataJSON();
    assert.equal(restoredInput.asset_id, asset);
    assert.equal(restoredInput.expected_version, 2);
    assert.deepEqual(restoredInput.document.applicability_labels, { environment: ["test"] });
    const { draft_id: restoreDraft } = await restored.json();
    await a.getByText("已创建评审稿", { exact: true }).waitFor();
    await named(a, "提交评审").click();
    await a.getByText(/^待审核 · 修订 1/).waitFor();
    await approve(restoreDraft, "测试");
    await search("staging");
    await named(b, "查看版本 v2").waitFor();
    await search("test");
    await b.getByRole("heading", { name: "未找到匹配的知识" }).waitFor();
    assert.equal(await publish(restoreDraft), asset);
    await search("test");
    await named(b, "查看版本 v3").click();
    await b.getByText(/limit is 100 units/).first().waitFor();
    assert.equal(bareRestore.length, 0);
    await a.goto(`${origin}/#asset/${asset}?version=3`);
    a.once("dialog", dialog => dialog.accept());
    await named(a, "撤回来源").click();
    await a.getByRole("heading", { name: "内容已阻断" }).waitFor();
    await search();
    await b.getByRole("heading", { name: "未找到匹配的知识" }).waitFor();

    // An API-authored extra dimension survives an environment-only console edit.
    const seeded = await fetch(`${fixture.upstream}/v1/knowledge-reviews`, {
      method: "POST",
      headers: { authorization: `Bearer ${fixture.owner}`, "content-type": "application/json", "idempotency-key": crypto.randomUUID() },
      body: JSON.stringify({ knowledge_base_id: fixture.library, document: {
        title: "地区标签保留", format: "text", content: "Synthetic regional scope.",
        applicability_labels: { environment: ["production"], region: ["cn"] },
      } }),
    });
    assert.equal(seeded.status, 200);
    const { draft_id: regionalDraft } = await seeded.json();
    await a.goto(`${origin}/#knowledge-review/${regionalDraft}`);
    await a.getByText("整份文档适用标签 环境：正式；region：cn", { exact: true }).waitFor();
    await a.getByText("一并保留的适用标签 region：cn", { exact: true }).waitFor();
    await a.getByLabel("正式", { exact: true }).uncheck();
    await a.getByLabel("测试", { exact: true }).check();
    await a.getByLabel("替换正文", { exact: true }).fill("Revised synthetic regional scope.");
    const [regionalEdit] = await Promise.all([
      a.waitForResponse(r => isWrite(r, regionalDraft, "PUT")),
      named(a, "保存新修订").click(),
    ]);
    assert.equal(regionalEdit.status(), 200);
    assert.deepEqual(regionalEdit.request().postDataJSON().document.applicability_labels,
      { environment: ["test"], region: ["cn"] });
    await a.getByText("整份文档适用标签 环境：测试；region：cn", { exact: true }).waitFor();
  } finally {
    if (browser) await browser.close();
    await new Promise(resolve => server.close(resolve));
  }
}

run().catch(error => {
  console.error(String(error.stack ?? error).replaceAll(fixture.owner, "[fixture key]").replaceAll(fixture.reader, "[fixture key]"));
  process.exitCode = 1;
});
