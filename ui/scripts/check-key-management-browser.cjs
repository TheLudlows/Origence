// Real Chromium and Origence, with disposable loopback workspaces and tokens.
const assert = require("node:assert/strict");
const { randomBytes, randomUUID } = require("node:crypto");
const { spawn } = require("node:child_process");
const { once } = require("node:events");
const { mkdtemp, rm } = require("node:fs/promises");
const { tmpdir } = require("node:os");
const { join, resolve } = require("node:path");
const { createInterface } = require("node:readline");
const { chromium } = require("playwright");
const { seedWorkspace, signInWithKey } = require("./browser-fixture-workspaces.cjs");

const password = "console-key-fixture-password";

async function loginAdmin(page) {
  await page.getByLabel("账号", { exact: true }).fill("admin");
  await page.getByLabel("密码", { exact: true }).fill(password);
  await page.getByRole("button", { name: "登录", exact: true }).click();
}

async function run(binary) {
  const { createUiServer } = await import("../dist/server.js");
  const { hashConsolePassword } = await import("../dist/console-accounts.js");
  const directory = await mkdtemp(join(tmpdir(), "origence-key-browser-"));
  const env = Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.toUpperCase().startsWith("OC_")));
  env.OC_DATA_DIR = directory;
  env.OC_ENABLE_MODELS = "false";
  const secrets = [];
  let host, ui, browser, stderr = "";
  try {
    const a = seedWorkspace(directory, "研发", undefined);
    const b = seedWorkspace(directory, "运营", a.workspace_id);
    const deploymentKey = "oc_admin_" + randomBytes(32).toString("hex");
    env.OC_DEPLOYMENT_ADMIN_KEY = deploymentKey;
    secrets.push(a.token, b.token, deploymentKey);
    host = spawn(binary, ["serve", "--local", "--bind", "127.0.0.1:0"], { cwd: directory, env });
    host.stderr.setEncoding("utf8").on("data", (chunk) => { stderr = (stderr + chunk).slice(-65536); });
    const lines = createInterface({ input: host.stdout });
    const deadline = setTimeout(() => host.kill(), 30_000);
    const [startup] = await Promise.race([
      once(lines, "line"),
      once(host, "exit").then(() => { throw new Error("Origence exited before reporting a listening address"); }),
    ]).finally(() => clearTimeout(deadline));
    const address = JSON.parse(startup).listening;
    assert.match(address, /^127\.0\.0\.1:\d+$/);
    const upstream = `http://${address}`;
    const whoami = (token, workspace) => fetch(`${upstream}/v1/whoami`, {
      headers: { Authorization: `Bearer ${token}`, ...(workspace ? { "X-Origence-Workspace": workspace } : {}) },
    });
    const call = (path, token, body) => fetch(`${upstream}${path}`, {
      method: body ? "POST" : "GET",
      headers: { Authorization: `Bearer ${token}`, ...(body && {
        "Content-Type": "application/json", "Idempotency-Key": randomUUID(),
      }) },
      body: body && JSON.stringify(body),
    });
    async function publishKnowledge(token, title, content) {
      const response = await call("/v1/knowledge", token, { title, content, format: "text" });
      assert.equal(response.status, 200);
      const { asset_id: asset, job_id: id } = await response.json();
      for (let attempt = 0; attempt < 100; attempt++) {
        const job = await (await call(`/v1/jobs/${id}`, token)).json();
        if (job.state === "completed") return asset;
        assert.ok(!["failed", "cancelled"].includes(job.state), job.state);
        await new Promise(resolve => setTimeout(resolve, 100));
      }
      assert.fail("Synthetic knowledge publication did not complete");
    }
    const passwordHash = await hashConsolePassword(password);
    ui = createUiServer({ apiBaseUrl: upstream, administrator: { passwordHash, deploymentAuthorization: `Bearer ${deploymentKey}` } });
    ui.listen(0, "127.0.0.1");
    await once(ui, "listening");
    const base = `http://127.0.0.1:${ui.address().port}`;
    browser = await chromium.launch({ executablePath: process.env.CHROMIUM });
    const page = await browser.newPage({ viewport: { width: 375, height: 800 } });
    await page.goto(base);
    const open = (name) => page.getByRole("dialog", { name, exact: true });
    await page.getByRole("button", { name: "用 Key 登录", exact: true }).click();
    await signInWithKey(page, a.token, "mouse");
    const nav = page.getByRole("navigation", { name: "主导航" });
    await nav.waitFor();
    assert.equal(await nav.getByRole("button", { name: "API Key" }).count(), 0);
    const denied = await page.evaluate(async (workspace) => {
      const { session } = await (await fetch("/api/console/session")).json();
      const response = await fetch(`/api/admin/deployment/workspaces/${workspace}/keys`, {
        method: "POST", headers: { "X-Origence-Session": session.binding },
      });
      return response.status;
    }, b.workspace_id);
    assert.equal(denied, 403);
    const assetId = await publishKnowledge(a.token, "Synthetic Skill basis", "Verify the result and retain exact evidence.");
    await page.goto(`${base}/#asset/${assetId}?version=1`);
    await page.getByRole("button", { name: "从此版本起草 Skill", exact: true }).click();
    await page.getByLabel("Skill 名称", { exact: true }).fill("verify-synthetic-output");
    await page.getByLabel("描述", { exact: true }).fill("Check an output");
    await page.getByLabel("方法步骤", { exact: true }).fill("Verify the reported output independently.");
    await page.getByLabel("选定依据（审阅者可见）", { exact: true }).fill("Browser fixture disclosed basis");
    await page.getByLabel("私有备注（可选）", { exact: true }).fill("Browser fixture private notes");
    await page.getByLabel("我确认可向管理员披露方法和选定依据").check();
    await page.getByRole("button", { name: "保存候选", exact: true }).click();
    await page.getByText("已保存修订 1。", { exact: true }).waitFor();
    const skillId = await page.getByLabel("目标 Skill ID", { exact: true }).inputValue();
    const packagePath = `/v1/skills/${skillId}/versions/1/package`;
    assert.equal(await page.getByLabel("审阅者凭据 ID", { exact: true }).count(), 0);
    await page.getByRole("button", { name: "提交审阅", exact: true }).click();
    await page.getByText("修订 1 已提交审阅。", { exact: true }).waitFor();
    await page.getByRole("button", { name: "退出", exact: true }).click();
    await loginAdmin(page);
    await page.getByRole("heading", { name: "管理员", exact: true }).waitFor();
    await page.getByRole("button", { name: "研发", exact: true }).waitFor();
    await page.getByRole("button", { name: "运营", exact: true }).waitFor();
    await page.getByRole("button", { name: "运营", exact: true }).click();
    await page.getByRole("button", { name: "Skill", exact: true }).click();
    await page.getByText("暂无记录", { exact: true }).waitFor();
    await page.getByRole("button", { name: "研发", exact: true }).click();
    await page.getByRole("button", { name: "Skill", exact: true }).click();
    await page.getByRole("button", { name: /修订 1 · 待审核/ }).click();
    await page.getByText("Browser fixture disclosed basis", { exact: true }).waitFor();
    assert.equal(await page.getByText("Browser fixture private notes", { exact: true }).count(), 0);
    await page.getByRole("button", { name: "批准", exact: true }).click();
    await page.getByText("已批准", { exact: true }).waitFor();
    assert.equal((await call(packagePath, a.token)).status, 404);
    await page.getByRole("button", { name: "发布 Skill", exact: true }).click();
    await page.getByText("已发布", { exact: true }).waitFor();
    assert.equal((await call(packagePath, a.token)).status, 200);
    assert.equal((await call(packagePath, b.token)).status, 404);
    await page.getByRole("button", { name: "内容管理", exact: true }).click();
    await page.getByRole("button", { name: "Skill 草稿", exact: true }).click();
    await page.getByRole("button", { name: /^Skill · / }).click();
    await page.getByText(/Browser fixture private notes/).waitFor();
    await page.getByRole("button", { name: "新建工作区", exact: true }).click();
    await page.getByLabel("工作区名称", { exact: true }).fill("独立试点");
    await page.getByRole("button", { name: "创建工作区", exact: true }).click();
    const workspaceSecret = page.getByLabel("新成员 Key", { exact: true });
    await workspaceSecret.waitFor();
    const firstKey = await workspaceSecret.inputValue();
    secrets.push(firstKey);
    const firstIdentity = await (await whoami(firstKey)).json();
    assert.equal(firstIdentity.role, "workspace");
    await page.getByRole("button", { name: "打开工作区", exact: true }).click();
    await page.getByRole("button", { name: "API Key", exact: true }).click();
    await page.getByRole("button", { name: "签发成员 Key", exact: true }).click();
    await workspaceSecret.waitFor();
    const nextKey = await workspaceSecret.inputValue();
    secrets.push(nextKey);
    assert.equal((await (await whoami(nextKey)).json()).workspace_id, firstIdentity.workspace_id);
    assert.equal((await whoami(firstKey)).status, 200);
    const sharedTitle = "Browser team reference";
    await publishKnowledge(firstKey, sharedTitle, "The two members can read this published reference.");
    const members = [
      { token: firstKey, question: "First member browser archive" },
      { token: nextKey, question: "Second member browser archive" },
    ];
    for (const member of members) {
      const response = await call("/v1/session", member.token);
      assert.ok(response.ok);
      const { session_id: session } = await response.json();
      const archive = await call(`/v1/sessions/${session}/turns`, member.token, {
        turn_id: randomUUID(), question: member.question, answer: "Synthetic browser answer.", used_evidence: [],
      });
      assert.ok(archive.ok);
    }
    for (const member of members) {
      const memberPage = await browser.newPage();
      try {
        await memberPage.goto(base);
        await memberPage.getByRole("button", { name: "用 Key 登录", exact: true }).click();
        await signInWithKey(memberPage, member.token, "mouse");
        await memberPage.getByRole("button", { name: "知识管理", exact: true }).click();
        await memberPage.getByText(sharedTitle, { exact: true }).waitFor();
        if (member === members[0]) {
          const library = memberPage.getByRole("combobox", { name: "知识库", exact: true });
          const query = memberPage.getByLabel("查询", { exact: true });
          const retrieve = memberPage.getByRole("button", { name: "检索预览", exact: true });
          const markdownText = "Registry serves the operations handbook.";
          const pdfText = "Registry serves the release notes.";
          const pdfPage = await browser.newPage();
          let pdf;
          try {
            await pdfPage.setContent(`<p>${pdfText}</p>`);
            pdf = await pdfPage.pdf();
          } finally { await pdfPage.close(); }
          const cases = [
            ["运维手册", markdownText,
              { name: "handbook.md", mimeType: "text/markdown", buffer: Buffer.from(markdownText) }],
            ["发布说明", pdfText, { name: "release.pdf", mimeType: "application/pdf", buffer: pdf }],
          ];
          for (const [name, , file] of cases) {
            await memberPage.getByRole("button", { name: "新建知识库", exact: true }).click();
            const creation = memberPage.getByRole("dialog", { name: "新建知识库", exact: true });
            await creation.getByLabel("知识库名称").fill(name);
            const created = memberPage.waitForResponse((response) =>
              new URL(response.url()).pathname === "/api/v1/knowledge-bases" &&
              response.request().method() === "POST");
            await creation.getByRole("button", { name: "创建知识库", exact: true }).click();
            const response = await created;
            assert.equal(response.status(), 200, "knowledge base creation");
            await creation.waitFor({ state: "hidden" });
            assert.equal(await library.locator("option:checked").textContent(), name);
            await memberPage.getByRole("button", { name: "＋ 新建 / 上传", exact: true }).click();
            const upload = memberPage.getByRole("dialog", { name: "新建知识", exact: true });
            assert.equal(await upload.getByLabel("目标知识库").locator("option:checked").textContent(), name);
            const title = upload.getByLabel("文档标题");
            const attachment = upload.getByLabel("上传文件", { exact: true });
            await attachment.setInputFiles(file);
            const pdf = file.mimeType === "application/pdf";
            const expectedTitle = pdf ? "Registry release" : "handbook";
            assert.equal(await title.inputValue(), pdf ? "release" : "handbook");
            await upload.getByRole("status").filter({ hasText: pdf ? "已识别为 PDF" : "已识别为 Markdown" }).waitFor();
            assert.equal(await upload.getByLabel("格式", { exact: true }).isVisible(), false);
            if (pdf) {
              await title.fill(expectedTitle);
              await attachment.setInputFiles({ ...file, name: "release-final.PDF" });
              assert.equal(await title.inputValue(), expectedTitle);
            }
            await upload.getByRole("button", { name: "提交发布", exact: true }).click();
            await upload.getByText("任务已受理。关闭页面不会取消后台任务。", { exact: true }).waitFor();
            await upload.getByRole("button", { name: "关闭", exact: true }).click();
            const latest = memberPage.locator(".knowledge-import").first();
            await latest.getByText("已发布 · v1", { exact: true }).waitFor();
            await latest.getByRole("button", { name: "查看内容 →", exact: true }).waitFor();
            await memberPage.locator(".knowledge-catalog").getByText(expectedTitle, { exact: true }).waitFor();
          }
          for (const [name, content] of cases) {
            await library.selectOption({ label: name });
            await query.fill("Registry");
            await retrieve.click();
            await memberPage.getByText(content, { exact: true }).waitFor();
            assert.equal(await memberPage.getByText(cases.find(([other]) => other !== name)[1], { exact: true }).count(), 0);
          }
          await memberPage.getByRole("button", { name: "＋ 新建 / 上传", exact: true }).click();
          const invalid = memberPage.getByRole("dialog", { name: "新建知识", exact: true });
          await invalid.getByLabel("文档标题").fill("损坏的合成 PDF");
          await invalid.getByLabel(/上传文件/).setInputFiles({
            name: "broken.pdf", mimeType: "application/pdf", buffer: Buffer.from("intentionally invalid PDF"),
          });
          await invalid.getByRole("button", { name: "提交发布", exact: true }).click();
          await invalid.getByText("处理失败", { exact: true }).waitFor();
          assert.equal(await invalid.getByRole("button", { name: "查看内容 →", exact: true }).count(), 0);
          await invalid.getByRole("button", { name: "关闭", exact: true }).click();
          await memberPage.locator(".knowledge-import").first().getByText("处理失败", { exact: true }).waitFor();
          assert.equal(await memberPage.locator(".knowledge-catalog").getByText("损坏的合成 PDF", { exact: true }).count(), 0);
        }
        await memberPage.getByRole("button", { name: "会话", exact: true }).click();
        const thread = memberPage.getByRole("button", { name: /未标注客户端的归档/ });
        await thread.click();
        await memberPage.getByText(member.question, { exact: true }).waitFor();
        assert.equal(await memberPage.getByText(members.find(other => other !== member).question, { exact: true }).count(), 0);
      } finally {
        await memberPage.close();
      }
    }
    const firstRow = page.locator("div.actions").filter({ has: page.getByText(firstIdentity.id, { exact: true }) });
    page.once("dialog", (dialog) => dialog.accept());
    await firstRow.getByRole("button", { name: "撤销", exact: true }).click();
    await firstRow.waitFor({ state: "detached" });
    assert.equal((await whoami(firstKey)).status, 401);
    assert.equal((await whoami(nextKey)).status, 200);
    assert.equal((await whoami(a.token)).status, 200);
    assert.equal((await whoami(b.token)).status, 200);
    await page.getByRole("button", { name: "知识", exact: true }).click();
    await workspaceSecret.waitFor({ state: "detached" });
    const browserData = await page.evaluate(() => JSON.stringify({ session: { ...sessionStorage }, local: { ...localStorage }, cookie: document.cookie }));
    assert.ok(secrets.every((value) => !browserData.includes(value)));
    await page.getByRole("button", { name: "新建 / 上传知识", exact: true }).click();
    const createKnowledge = open("新建知识");
    await createKnowledge.getByLabel("文档标题").fill("浏览器测试知识");
    await createKnowledge.getByLabel(/上传文件/).setInputFiles({
      name: "reference.txt", mimeType: "text/plain", buffer: Buffer.from("合成正文第一版"),
    });
    await createKnowledge.getByRole("button", { name: "提交发布", exact: true }).click();
    await createKnowledge.getByText("已发布 · v1", { exact: true }).waitFor();
    await createKnowledge.getByRole("button", { name: "查看内容 →", exact: true }).click();
    await createKnowledge.waitFor({ state: "detached" });
    await page.getByText("合成正文第一版", { exact: true }).waitFor();
    await page.getByRole("button", { name: "更新内容", exact: true }).click();
    const updateKnowledge = open("更新知识");
    await updateKnowledge.getByLabel("正文", { exact: true }).fill("合成正文第二版");
    await updateKnowledge.getByRole("button", { name: "提交新版本", exact: true }).click();
    await updateKnowledge.getByRole("button", { name: "查看内容 →", exact: true }).click();
    await page.getByText("合成正文第二版", { exact: true }).waitFor();
    await page.getByLabel("读取固定历史版本", { exact: true }).fill("1");
    await page.getByRole("button", { name: "读取版本", exact: true }).click();
    await page.getByText("合成正文第一版", { exact: true }).waitFor();
    page.once("dialog", (dialog) => {
      assert.equal(dialog.type(), "prompt");
      void dialog.accept("恢复经核实的正文");
    });
    await page.getByRole("button", { name: "恢复此版本", exact: true }).click();
    await page.getByRole("button", { name: "查看内容 →", exact: true }).click();
    await page.getByText("v3", { exact: true }).waitFor();
    await page.getByText("合成正文第一版", { exact: true }).waitFor();
    await page.getByRole("tab", { name: "原始来源", exact: true }).click();
    const source = page.getByRole("tabpanel", { name: "原始来源", exact: true }).locator("pre");
    const { file_id: originalFile } = JSON.parse(await source.textContent());
    assert.ok(originalFile, "restoring the uploaded version must keep its original file");
    const original = await call(`/admin/deployment/workspaces/${firstIdentity.workspace_id}/files/${originalFile}`, deploymentKey);
    assert.equal(original.status, 200);
    assert.deepEqual(Buffer.from(await original.arrayBuffer()), Buffer.from("合成正文第一版"));
    page.once("dialog", (dialog) => {
      assert.match(dialog.message(), /独立试点/);
      void dialog.accept();
    });
    await page.getByRole("button", { name: "撤回来源", exact: true }).click();
    await page.getByRole("heading", { name: "内容已阻断", exact: true }).waitFor();
    await page.getByRole("button", { name: "返回列表", exact: true }).click();
    await page.getByText(sharedTitle, { exact: true }).waitFor();
    assert.equal(await page.getByText("合成正文第一版", { exact: true }).count(), 0);
    await page.getByRole("button", { name: "全局知识审核", exact: true }).click();
    await page.getByRole("heading", { name: "全局知识审核", exact: true }).waitFor();
    await page.getByRole("button", { name: "退出", exact: true }).click();
    await page.getByRole("button", { name: "用 Key 登录", exact: true }).click();
    await signInWithKey(page, nextKey, "mouse");
    await page.getByRole("button", { name: "工作区概览", exact: true }).click();
    page.once("dialog", (dialog) => dialog.accept());
    await page.getByRole("button", { name: "轮换我的 Key", exact: true }).click();
    await workspaceSecret.waitFor();
    const rotated = await workspaceSecret.inputValue();
    secrets.push(rotated);
    assert.equal((await whoami(nextKey)).status, 401);
    assert.equal((await (await whoami(rotated)).json()).workspace_id, firstIdentity.workspace_id);
    assert.ok(secrets.every((value) => !stderr.includes(value)));
    console.log("PASS Chromium and Origence: independent member keys, selective revocation, self-rotation, admin Skill draft inspection, review and publication, knowledge base creation/upload/recall, knowledge create/update/restore and source withdrawal, global review");
  } finally {
    await browser?.close();
    if (ui) { ui.closeAllConnections(); ui.close(); }
    if (host && host.exitCode === null && host.signalCode === null) {
      const done = once(host, "exit");
      host.kill();
      await done;
    }
    await rm(directory, { recursive: true, force: true });
  }
}

run(resolve(process.argv[2])).catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
