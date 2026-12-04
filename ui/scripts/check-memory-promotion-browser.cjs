// Driven by tools/promotion_browser_smoke.py with isolated Origence data.
const assert = require("node:assert/strict");
const { once } = require("node:events");
const { readFileSync } = require("node:fs");
const { chromium } = require("playwright");
const { signInWithKey } = require("./browser-fixture-workspaces.cjs");

const fixture = JSON.parse(readFileSync(0, "utf8"));
const approvedTitle = "审核通过的发布手册";
const named = (page, name) => page.getByRole("button", { name, exact: true });
const text = (page, label) => page.getByText(label, { exact: true });
const atAsset = (page, id, version = 1) => page.waitForURL((url) => url.hash === `#asset/${id}?version=${version}`);

async function run() {
  const { createUiServer } = await import("../dist/server.js");
  const { loadLocalConsoleAdmin } = await import("../dist/console-accounts.js");
  const server = createUiServer({
    apiBaseUrl: fixture.upstream,
    administrator: await loadLocalConsoleAdmin(fixture.data),
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const origin = `http://127.0.0.1:${server.address().port}`;
  let browser;
  try {
    browser = await chromium.launch({ executablePath: process.env.CHROMIUM });
    const source = `${origin}/#asset/${fixture.asset}?version=1`;
    const a = await browser.newPage();
    a.setDefaultTimeout(10000);
    await a.goto(source);
    await named(a, "用 Key 登录").click();
    await signInWithKey(a, fixture.owner);
    await named(a, "从此版本生成知识草稿").click();
    await a.getByLabel("目标知识库").selectOption(fixture.library);
    await a.getByLabel("确认披露 v1 用于生成草稿").check();
    await named(a, "生成草稿").click();
    await named(a, "查看晋升草稿").click();
    await a.waitForURL((url) => url.hash.startsWith("#memory-promotion/"));
    const draft = new URL(a.url()).hash.split("/")[1];
    await a.getByLabel("草稿标题", { exact: true }).fill(approvedTitle);
    await a.getByLabel("草稿正文", { exact: true }).fill(`# 审定版本\n\n${fixture.text}`);
    assert.equal(await named(a, "提交审核").isDisabled(), true);
    await named(a, "保存草稿").click();
    await text(a, "修订 2 · 未提交").waitFor();
    const [submission] = await Promise.all([
      a.waitForRequest((request) => request.url().endsWith(`/memory-promotions/${draft}/review`)),
      named(a, "提交审核").click(),
    ]);
    assert.deepEqual(submission.postDataJSON(), { expected_revision: 2, action: "submit" });
    await text(a, "修订 2 · 待审核").waitFor();
    assert.equal(await named(a, "发布到知识库").count(), 0);

    const admin = await browser.newPage();
    admin.setDefaultTimeout(10000);
    await admin.goto(origin);
    await admin.getByLabel("账号", { exact: true }).fill("admin");
    await admin.getByLabel("密码", { exact: true }).fill("123");
    await named(admin, "登录").click();
    await named(admin, "其他合成空间").click();
    await named(admin, "晋升审核").click();
    await admin.getByLabel("草稿 ID", { exact: true }).fill(draft);
    const [wrongScope] = await Promise.all([
      admin.waitForResponse((response) => response.url().endsWith(`/memory-promotions/${draft}`)),
      named(admin, "读取草稿").click(),
    ]);
    assert.equal(wrongScope.status(), 404);
    await named(admin, "晋升工作区").click();
    await named(admin, "晋升审核").click();
    await admin.getByLabel("草稿 ID", { exact: true }).fill(draft);
    await named(admin, "读取草稿").click();
    await admin.getByText(`目标知识库 发布手册 · ${fixture.library}`, { exact: true }).waitFor();
    await admin.getByRole("heading", { name: approvedTitle }).waitFor();
    const [approval] = await Promise.all([
      admin.waitForRequest((request) => request.url().endsWith(`/memory-promotions/${draft}/review`)),
      named(admin, "批准修订 2").click(),
    ]);
    assert.deepEqual(approval.postDataJSON(), { expected_revision: 2, approve: true });
    await text(admin, "修订 2 · 已批准").waitFor();

    await named(a, "刷新审核状态").click();
    const [publication] = await Promise.all([
      a.waitForResponse((response) => response.url().endsWith(`/memory-promotions/${draft}/review`)),
      named(a, "发布到知识库").click(),
    ]);
    assert.equal(publication.status(), 200);
    const published = await publication.json();
    await named(a, "查看内容 →").click();
    await atAsset(a, published.asset_id);

    const b = await browser.newPage();
    b.setDefaultTimeout(10000);
    await b.goto(`${origin}/#knowledge`);
    await named(b, "用 Key 登录").click();
    await signInWithKey(b, fixture.reader);
    async function search() {
      await b.getByRole("combobox", { name: /知识库/ }).selectOption(fixture.library);
      await b.getByLabel("查询", { exact: true }).fill(fixture.text);
      await named(b, "检索预览").click();
    }
    await search();
    await named(b, "查看命中版本 v1").click();
    await atAsset(b, published.asset_id);
    await b.getByRole("heading", { name: approvedTitle }).waitFor();
    await b.getByRole("button", { name: /^查看原记忆 v1/ }).click();
    await atAsset(b, fixture.asset);
    await text(b, `记忆 · v1 · ${fixture.asset}`).waitFor();
    assert.equal(await named(b, "从此版本生成知识草稿").count(), 0);

    await a.goto(source);
    a.once("dialog", (dialog) => dialog.accept());
    await named(a, "撤回来源").click();
    await a.getByRole("heading", { name: "内容已阻断" }).waitFor();
    await b.goto(`${origin}/#knowledge`);
    await search();
    await named(b, "查看命中版本 v1").click();
    await atAsset(b, published.asset_id);
    await b.getByRole("heading", { name: approvedTitle }).waitFor();
    assert.equal(await b.getByRole("button", { name: /^查看原记忆 v1/ }).count(), 0);

    await a.goto(`${origin}/#asset/${published.asset_id}?version=1`);
    a.once("dialog", (dialog) => dialog.accept());
    await named(a, "删除知识").click();
    await a.getByRole("heading", { name: "内容已阻断" }).waitFor();
    await b.goto(`${origin}/#knowledge`);
    await search();
    await b.getByRole("heading", { name: "本次没有匹配结果" }).waitFor();
  } finally {
    if (browser) await browser.close();
    await new Promise((resolve) => server.close(resolve));
  }
}

run().catch((error) => {
  console.error(String(error.stack ?? error).replaceAll(fixture.owner, "[fixture key]").replaceAll(fixture.reader, "[fixture key]"));
  process.exitCode = 1;
});
