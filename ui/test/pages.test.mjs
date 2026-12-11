import { test } from "node:test";
import assert from "node:assert/strict";
import { Window } from "happy-dom";

test("workspace DOM flows preserve API contracts, retry identity, version links and logout", async (t) => {
  const window = new Window({ url: "http://localhost:3000" });
  const original = new Map();
  for (const key of [
    "window",
    "document",
    "Node",
    "HTMLElement",
    "location",
    "sessionStorage",
    "Event",
    "SubmitEvent",
    "matchMedia",
    "confirm",
    "prompt",
  ]) {
    original.set(key, Object.getOwnPropertyDescriptor(globalThis, key));
    Object.defineProperty(globalThis, key, {
      configurable: true,
      writable: true,
      value:
        key === "confirm"
          ? () => true
          : key === "prompt"
            ? () => "test restore"
            : key === "matchMedia"
              ? window.matchMedia.bind(window)
              : window[key],
    });
  }
  document.body.innerHTML = '<div id="app"></div>';
  if (!window.HTMLDialogElement.prototype.showModal)
    window.HTMLDialogElement.prototype.showModal = function () {
      this.open = true;
    };
  if (!window.HTMLDialogElement.prototype.close)
    window.HTMLDialogElement.prototype.close = function () {
      this.open = false;
      this.dispatchEvent(new window.Event("close"));
    };
  const ids = {
    asset: "11111111-1111-4111-8111-111111111111",
    evidence: "cccccccc-cccc-4ccc-8ccc-cccccccccccc",
    source: "33333333-3333-4333-8333-333333333333",
    job: "44444444-4444-4444-8444-444444444444",
    library: "55555555-5555-4555-8555-555555555555",
    derivedSource: "88888888-8888-4888-8888-888888888888",
    reportedAsset: "66666666-6666-4666-8666-666666666666",
  };
  const asset = {
    asset_id: ids.asset,
    title: "<img src=x>",
    kind: "memory",
    version: 1,
    content: "中文 🦀 é",
    identity: {
      subject: { kind: "service", stable_id: "Atlas" },
      predicate: "release.rule",
      context: { env: "production" },
    },
    normalization_status: "explicit_identity",
    source_event_id: ids.source,
    content_hash: "a".repeat(64),
    restored_from: null,
  };
  const evidence = {
    ...asset,
    asset_id: ids.evidence,
    title: "独立审批证据",
    identity: null,
    normalization_status: "unnormalized",
    semantic_status: "conflict",
  };
  let captureRequest;
  let savedSkill;
  let evidenceVersion;
  const writes = [],
    keys = [];
  const searches = new Map();
  const catalogQueries = [];
  let signedIn = false;
  let fileUpload;
  let knowledgeSubmission;
  let knowledgeBase;
  let delayedKnowledgeSearch;
  const knowledgeQueries = [];
  const contextQueries = [];
  const derivedQueries = [];
  const quote = "中文 🦀 é <img src=x>";
  const preamble = "目录\n";
  const beforeQuote = "原文 ";
  const originalDerived = preamble + beforeQuote + quote + " 后文";
  const citations = [[{
    asset_id: ids.reportedAsset, version: 1, source_event_id: ids.derivedSource,
    locator: { parser: "source-ranges-v1", byte_start: Buffer.byteLength(preamble), byte_end: Buffer.byteLength(originalDerived) },
    start: Buffer.byteLength(beforeQuote), end: Buffer.byteLength(beforeQuote + quote),
  }, quote]];
  const workspaceKey = "oc_" + "a".repeat(64);
  let jobRetries = 0;
  let failMemory = true,
    unauthorized = false,
    conflictKnowledge = false,
    jobState = "completed";
  const originalFetch = globalThis.fetch;
  globalThis.fetch = async (url, options = {}) => {
    const path = new URL(url, "http://localhost:3000"),
      body =
        typeof options.body === "string"
          ? JSON.parse(options.body)
          : options.body;
    const response = (value, status = 200) =>
      new Response(JSON.stringify(value), {
        status,
        headers: { "content-type": "application/json" },
      });
    if (path.pathname === "/api/console/session") {
      if (options.method === "POST") {
        assert.deepEqual(body, { workspace_key: workspaceKey });
        signedIn = true;
      }
      if (options.method === "DELETE") signedIn = false;
      if (!signedIn || unauthorized) return response({ mode: "account", session: null, setupRequired: true });
      return response({ mode: "workspace", session: {
        account: "工作空间 Key",
        binding: "fixture-session-binding",
        workspaces: [{ id: ids.source, workspace_id: ids.asset, role: "workspace", name: ids.asset, is_default: true }],
      } });
    }
    if (unauthorized)
      return response({ error: { message: "authentication required" } }, 401);
    assert.equal(options.headers.get("Authorization"), null);
    assert.equal(options.headers.get("X-Origence-Workspace"), ids.asset);
    assert.equal(options.headers.get("X-Origence-Session"), "fixture-session-binding");
    if (path.pathname === "/api/health/ready")
      return response({ status: "ready" });
    if (path.pathname === "/api/v1/knowledge-bases") {
      if (options.method === "POST") {
        assert.deepEqual(body, { name: "运维手册" });
        knowledgeBase = { knowledge_base_id: ids.library, name: body.name };
        return response(knowledgeBase);
      }
      return response({ items: knowledgeBase ? [knowledgeBase] : [], next_after: null });
    }
    if (path.pathname === '/api/v1/knowledge-bases/' + ids.library + '/review-policy')
      return response({ required: false, version: 1 });
    if (path.pathname === "/api/v1/assets") {
      catalogQueries.push(path.searchParams);
      if (path.searchParams.get("memory_filter")?.includes("staging"))
        return response({items: path.searchParams.has("after") ? [asset] : [], next_after: path.searchParams.has("after") ? null : ids.asset});
      return response({
        items: [asset, evidence].filter((a) => a.kind === path.searchParams.get("kind")),
        next_after: null,
      });
    }
    if (path.pathname === `/api/v1/assets/${ids.asset}`) return response(asset);
    if (path.pathname === `/api/v1/assets/${ids.evidence}`) {
      evidenceVersion = path.searchParams.get("version");
      return response(evidence);
    }
    if (path.pathname === `/api/v1/assets/${ids.reportedAsset}`) {
      const version = path.searchParams.get("version");
      return response({
        ...asset, asset_id: ids.reportedAsset, kind: "knowledge", identity: null,
        version: version === "1" ? 1 : 2,
        title: version === "1" ? "历史手册" : "当前手册",
        content: version === "1" ? "仅 v1 原文" : "仅 v2 原文",
      });
    }
    if (path.pathname.startsWith("/api/v1/skill-candidates/") && options.method === "PUT") {
      savedSkill = body;
      return response({ candidate_id: path.pathname.split("/").at(-1), revision: 1 });
    }
    if (path.pathname === "/api/v1/memories/identified") {
      writes.push(body);
      keys.push(options.headers.get("Idempotency-Key"));
      if (failMemory) {
        failMemory = false;
        return response({ error: { message: "dependency unavailable" } }, 503);
      }
      assert.equal(body.expected_version, 0);
      assert.equal(body.identity.context.env, "production");
      return response({
        job_id: ids.job,
        asset_id: ids.asset,
        state: "accepted",
      });
    }
    if (path.pathname === "/api/v1/captures/semantic") {
      captureRequest = body;
      return response({ job_id: ids.job, state: "accepted" });
    }
    if (path.pathname === "/api/v1/events/" + ids.derivedSource)
      return response({ kind: "knowledge", content: originalDerived });
    const libraryPath = "/api/v1/knowledge-bases/" + ids.library;
    if (path.pathname.startsWith(libraryPath + "/")) {
      const view = path.pathname.slice(libraryPath.length);
      derivedQueries.push({ view, body });
      if (view === "/wiki/topics") return response({ topics: "发布策略".startsWith(body.prefix) ? ["发布策略"] : [] });
      if (view === "/wiki/topic") return response({ topic: body.topic, claims: [{
        statement: "发布前核对原文", applicability_labels: { environment: ["production"] }, sources: citations,
      }] });
      if (view === "/graph/one-hop") return response({ relations: [{
        edge: { from: { name: "发布服务" }, predicate: "routes_to", to: { name: "网关" } },
        sources: citations,
      }] });
    }
    if (path.pathname === `/api/v1/events/${ids.source}`)
      return response({ content: "source text is not verified PDF page text", file_id: ids.source });
    if (path.pathname === "/api/v1/files") {
      assert.equal(
        options.headers.get("Content-Type"),
        "application/octet-stream",
      );
      assert.equal(await body.text(), "# 中文 🦀 手册");
      assert.equal(path.searchParams.get("format"), "markdown");
      if (fileUpload) await fileUpload.promise;
      return response({ file_id: ids.source });
    }
    if (path.pathname === "/api/v1/knowledge") {
      if (conflictKnowledge) return response({error:{message:"asset/version mismatch"}},409);
      assert.equal(body.asset_id, null);
      assert.equal(body.expected_version, null);
      writes.push(body);
      if (knowledgeSubmission) await knowledgeSubmission.promise;
      return response({ job_id: ids.job, asset_id: ids.asset });
    }
    if (path.pathname === "/api/v1/search") {
      if (body.query === "独立审批证据")
        return response({ hits: [{ ...evidence, locator: {} }] });
      const pending = Promise.withResolvers();
      searches.set(body.query, pending);
      return pending.promise;
    }
    if (path.pathname === `/api/v1/jobs/${ids.job}/retry` && options.method === "POST") {
      jobRetries++;
      jobState = "pending";
      return response({ id: ids.job, state: jobState });
    }
    if (path.pathname === `/api/v1/jobs/${ids.job}`)
      return response({ state: jobState, outcome: jobState === "completed" ? "published" : null,
        result: jobState === "completed" ? { asset_id: ids.asset, version: 1 } : undefined });
    if (path.pathname === "/api/v1/context") {
      if (body.routes.length === 1 && body.routes[0].route === "knowledge" && body.budget === 32_000) {
        knowledgeQueries.push(body);
        const bundle = {
          routes: [{ route: "knowledge", omitted_for_budget: 0 }],
          effective_mode: "keyword", warnings: [],
          items: body.query === "没有结果" ? [] : [{
            title: "发布检索手册", route: "knowledge", content: "<img src=x> 发布片段",
            provenance: { type: "asset_chunk", asset_id: ids.reportedAsset, asset_version: 1 },
          }],
        };
        if (body.query === "检索故障") return response({ error: { message: "检索暂时不可用" } }, 503);
        if (body.query === "慢查询") await delayedKnowledgeSearch.promise;
        return response(bundle);
      }
      contextQueries.push(body);
      const tuned = body.query === "Atlas 范围验证";
      const primary = {
        evidence_id: "current-rule",
        title: asset.title,
        route: "memory",
        content: asset.content,
        provenance: { type: "asset_chunk", asset_id: ids.asset, asset_version: 1 },
        normalization_status: "explicit_identity",
      };
      return response({
        budget: body.budget,
        used_bytes: 32,
        routes: body.routes.map(route => ({
          ...route, candidates: 2, retained: 1, used_bytes: 32, omitted_for_budget: 1, invalidated_before_render: 0,
        })),
        items: tuned ? [primary,
          { ...primary, evidence_id: "other-rule", title: "另一条发布证据", semantic_status: "conflict" },
          { ...primary, evidence_id: "learning", route: "learning", title: "历史发布经验",
            conditions: ["发布团队已确认"], applicability: "caller_context_exact_match" },
        ] : [primary],
        conflicts: tuned ? [
          { identity: asset.identity, evidence_ids: ["current-rule", "other-rule"], warning: "保留双方引用" },
        ] : [],
        omitted_conflict_groups: tuned ? 1 : 0,
        warnings: tuned ? ["embedding unavailable; used keyword retrieval"] : [],
        effective_mode: "keyword",
        requested_mode: body.mode,
        rendered_context: asset.content,
      });
    }
    throw new Error("Unexpected fixture request: " + path.pathname);
  };
  t.after(async () => {
    globalThis.fetch = originalFetch;
    for (const [key, descriptor] of original) {
      if (descriptor) Object.defineProperty(globalThis, key, descriptor);
      else delete globalThis[key];
    }
    await window.happyDOM.close();
  });
  const wait = async (condition, attempts = 100) => {
    for (let n = 0; n < attempts; n++) {
      if (condition()) return;
      await new Promise((resolve) => setTimeout(resolve, 5));
    }
    assert.fail("DOM state did not settle");
  };
  const click = (text, scope = document) => {
    const node = [...scope.querySelectorAll("button")].find(
      (b) => b.textContent.trim() === text,
    );
    assert.ok(node, `Missing button ${text}`);
    node.click();
  };
  const control = (text, scope = document) => {
    const label = [...scope.querySelectorAll("label")].find(
      (l) => l.querySelector("span")?.textContent === text,
    );
    assert.ok(label, `Missing field ${text}`);
    return label.querySelector("input,select,textarea");
  };
  await import("../dist/client/app.js");
  await t.test("login shows the workspace status and no Run or Agent monitoring navigation", async () => {
    await wait(() => document.querySelector("input[type=password]"));
    control("访问 Key").value = workspaceKey;
    document.querySelector("form").requestSubmit();
    await wait(() => document.querySelector(".stat-health.is-ready"));
    assert.equal(document.querySelector("h1").textContent, "工作区概览");
    assert.equal(document.querySelector("main header code").textContent, ids.asset);
    assert.match(document.querySelector("nav").textContent, /会话/);
    assert.equal(document.querySelector('main a[href="#contexts"]').textContent.startsWith("预览上下文"), true);
    assert.doesNotMatch(document.querySelector("nav").textContent, /调用链路|Agent 连接/);
    assert.equal(window.localStorage.length, 0);
    assert.equal(window.sessionStorage.length, 0);
  });
  await t.test(
    "memory form retries the same operation without silent version overwrite",
    async () => {
      click("记忆管理");
      await wait(
        () => document.querySelector("h1")?.textContent === "记忆管理",
      );
      const main = document.querySelector("main");
      assert.equal(main.tabIndex, -1);
      assert.equal(document.activeElement, main);
      click("＋ 新建记忆");
      const modal = document.querySelector("dialog");
      const label = modal.querySelector("h2");
      assert.ok(label.id);
      assert.equal(
        document.getElementById(modal.getAttribute("aria-labelledby")),
        label,
      );
      assert.equal(label.textContent, "新建记忆");
      control("主体稳定 ID", modal).value = "Atlas";
      control("属性", modal).value = "release.rule";
      control("适用条件（字符串键值）", modal).value = '{"env":"production"}';
      control("事实正文 / 原始引用", modal).value = "中文 🦀 é";
      modal.querySelector("form").requestSubmit();
      await wait(() => modal.textContent.includes("dependency unavailable"));
      modal.querySelector("form").requestSubmit();
      await wait(() => modal.textContent.includes("completed"));
      assert.equal(keys.length, 2);
      assert.equal(keys[0], keys[1]);
      assert.deepEqual(writes[0], writes[1]);
      assert.equal(modal.querySelector("form").hidden, true);
      click("关闭", modal);
    },
  );
  await t.test("standalone evidence is captured and displayed without a user-facing version", async () => {
    click("记忆管理");
    await wait(() => document.body.textContent.includes(evidence.title));
    const rows = [...document.querySelectorAll(".memory-entry")];
    const evidenceRow = rows.find((row) => row.textContent.includes(evidence.title));
    assert.ok(evidenceRow);
    assert.match(evidenceRow.textContent, /独立证据/);
    assert.doesNotMatch(evidenceRow.textContent, /版本 v1/);
    const confirmedRow = rows.find((row) => row.textContent.includes(asset.title));
    assert.match(confirmedRow.textContent, /版本 v1/);

    click("从文本提取");
    const dialog = document.querySelector("dialog");
    control("原始文本", dialog).value = "生产发布需要双人审批";
    const targets = [{ identity: asset.identity }];
    control("目标身份（JSON 数组，每项含 identity，可留 []）", dialog).value = JSON.stringify(targets);
    dialog.querySelector("form").requestSubmit();
    await wait(() => dialog.textContent.includes("completed"));
    assert.deepEqual(captureRequest, { content: "生产发布需要双人审批", targets });
    click("关闭", dialog);

    const query = control("查询");
    query.value = evidence.title;
    query.closest("form").requestSubmit();
    await wait(() => document.body.textContent.includes("查看命中证据"));
    click("查看命中证据");
    await wait(() => document.querySelector("h1")?.textContent === evidence.title);
    assert.equal(evidenceVersion, "1");
    const detail = document.querySelector("main");
    assert.match(detail.textContent, /证据信息/);
    assert.doesNotMatch(detail.textContent, /v1|读取版本|版本比较|恢复此版本|更新内容/);
    assert.match(detail.textContent, /来源引用/);
  });
  await t.test("new knowledge preserves preconditions and follows an uploaded file after closing the form", async () => {
    click("知识管理");
    await wait(() => document.querySelector("h1")?.textContent === "知识管理");
    assert.ok(document.body.textContent.includes("已发布知识"));
    assert.ok(control("内容 ID"));
    click("＋ 新建 / 上传");
    const modal = document.querySelector("dialog[open]");
    control("文档标题", modal).value = "发布手册";
    control("正文", modal).value = "Atlas 中文操作说明";
    modal.querySelector("form").requestSubmit();
    await wait(() => modal.textContent.includes("已发布 · v1"));
    assert.equal(writes.at(-1).title, "发布手册");
    assert.ok(modal.textContent.includes("查看内容"));
    click("关闭", modal);
    assert.equal(document.querySelector('dialog[open][aria-label="新建知识库"]'), null);
    click("新建知识库");
    const creation = document.querySelector('dialog[open][aria-label="新建知识库"]');
    assert.ok(creation);
    control("知识库名称", creation).value = "运维手册";
    creation.querySelector("form").requestSubmit();
    await wait(() => !creation.open && control("知识库").value === ids.library);
    await wait(() => catalogQueries.at(-1)?.get("knowledge_base_id") === ids.library);
    click("＋ 新建 / 上传");
    const upload = document.querySelector("dialog[open]");
    assert.equal(control("目标知识库", upload).value, ids.library);
    const file = control("上传文件", upload);
    const chooseFile = (name) => {
      Object.defineProperty(file, "files", {
        configurable: true,
        value: [new File(["# 中文 🦀 手册"], name)],
      });
      file.dispatchEvent(new Event("change"));
    };
    chooseFile("manual.docx");
    assert.equal(file.checkValidity(), false);
    assert.match(upload.textContent, /请选择 TXT、Markdown 或 PDF 文件/);
    chooseFile("运行手册.v1.MD");
    assert.equal(file.checkValidity(), true);
    assert.equal(control("文档标题", upload).value, "运行手册.v1");
    assert.equal(control("格式", upload).closest("label").hidden, true);
    assert.equal(control("正文", upload).closest("label").hidden, true);
    assert.match(upload.textContent, /已识别为 Markdown/);
    fileUpload = Promise.withResolvers();
    knowledgeSubmission = Promise.withResolvers();
    jobState = "pending";
    upload.querySelector("form").requestSubmit();
    await wait(() => upload.textContent.includes("正在上传文件"));
    assert.ok(upload.querySelector("progress:not([value])"));
    fileUpload.resolve();
    await wait(() => upload.textContent.includes("正在提交入库"));
    knowledgeSubmission.resolve();
    await wait(() => upload.textContent.includes("排队中"));
    assert.equal(writes.at(-1).file_id, ids.source);
    assert.equal(writes.at(-1).title, "运行手册.v1");
    assert.equal(writes.at(-1).format, "markdown");
    assert.equal(writes.at(-1).knowledge_base_id, ids.library);
    assert.equal(writes.at(-1).content, undefined);
    click("关闭", upload);
    const tracked = () => [...document.querySelectorAll(".knowledge-import")]
      .find(card => card.querySelector("h3")?.textContent === "运行手册.v1");
    await wait(() => tracked()?.textContent.includes("排队中"));
    assert.equal(tracked().closest("section").hidden, false);
    const requestsBeforePublication = catalogQueries.length;
    jobState = "completed";
    await wait(() => tracked()?.textContent.includes("已发布 · v1"), 600);
    assert.equal(tracked().querySelector("progress"), null);
    assert.ok(tracked().textContent.includes("查看内容"));
    await wait(() => catalogQueries.length > requestsBeforePublication);
    fileUpload = knowledgeSubmission = undefined;
  });
  await t.test("knowledge search uses the selected library and opens the exact result version", async () => {
    const query = control("搜索内容");
    const scope = control("知识库");
    const searchForm = query.closest("form");
    const run = (value) => {
      query.value = value;
      searchForm.requestSubmit();
    };
    control("适用环境").value = "production";
    assert.equal(scope.value, ids.library);
    run("发布");
    await wait(() => document.querySelector(".knowledge-search-hit"));
    assert.deepEqual(knowledgeQueries.at(-1), {
      query: "发布", mode: "keyword", budget: 32000,
      routes: [{ route: "knowledge", limit: 20, max_bytes: 32000 }],
      knowledge_base_id: ids.library, applicability_labels: { environment: ["production"] },
    });
    assert.match(document.querySelector(".knowledge-search-hit").textContent, /<img src=x> 发布片段/);
    assert.equal(document.querySelector(".knowledge-search-hit img"), null);
    query.value = "修改查询";
    query.dispatchEvent(new Event("input"));
    assert.equal(document.querySelector(".knowledge-search-hit"), null);

    delayedKnowledgeSearch = Promise.withResolvers();
    run("慢查询");
    await wait(() => knowledgeQueries.at(-1)?.query === "慢查询");
    scope.value = "";
    scope.dispatchEvent(new Event("change"));
    delayedKnowledgeSearch.resolve();
    run("没有结果");
    await wait(() => document.body.textContent.includes("未找到匹配的知识"));
    assert.equal(knowledgeQueries.at(-1).knowledge_base_id, undefined);
    assert.equal(document.querySelector(".knowledge-search-hit"), null);

    run("检索故障");
    await wait(() => document.body.textContent.includes("检索暂时不可用"));
    assert.doesNotMatch(document.body.textContent, /未找到匹配的知识/);
    run("发布");
    await wait(() => document.querySelector(".knowledge-search-hit"));
    click("查看版本 v1");
    await wait(() => document.querySelector("h1")?.textContent === "历史手册");
    assert.equal(location.hash, `#asset/${ids.reportedAsset}?version=1`);
    assert.match(document.querySelector("main").textContent, /仅 v1 原文/);
  });
  await t.test("Wiki and graph use current library, approved environment and pinned citations", async () => {
    click("知识管理");
    await wait(() => document.querySelector("h1")?.textContent === "知识管理");
    const library = control("知识库");
    await wait(() => library.options.length > 1);
    click("Wiki");
    assert.equal(control("主题名称").disabled, true);
    assert.equal(derivedQueries.length, 0);

    library.value = ids.library;
    library.dispatchEvent(new Event("change"));
    await wait(() => document.querySelector(".knowledge-topic-list button"));
    const environment = control("适用环境");
    environment.value = "production";
    environment.dispatchEvent(new Event("change"));
    await wait(() => document.querySelector(".knowledge-topic-list button"));
    assert.deepEqual(derivedQueries.at(-1), {
      view: "/wiki/topics", body: { prefix: "", applicability_labels: { environment: ["production"] } },
    });
    const topicName = control("主题名称");
    topicName.value = "发布";
    topicName.form.requestSubmit();
    await wait(() => document.querySelector(".knowledge-topic-list button"));
    assert.deepEqual(derivedQueries.at(-1), {
      view: "/wiki/topics", body: { prefix: "发布", applicability_labels: { environment: ["production"] } },
    });
    click("发布策略");
    await wait(() => document.querySelector(".knowledge-claim")?.textContent === "发布前核对原文");
    assert.deepEqual(derivedQueries.at(-1), {
      view: "/wiki/topic", body: { topic: "发布策略", applicability_labels: { environment: ["production"] } },
    });
    const citation = document.querySelector(".knowledge-citation");
    assert.equal(citation.querySelector("img"), null);
    click("核验原始引用", citation);
    await wait(() => citation.querySelector("mark"));
    assert.equal(citation.querySelector("mark").textContent, quote);

    library.value = "";
    library.dispatchEvent(new Event("change"));
    assert.equal(document.querySelector(".knowledge-claim"), null);
    assert.equal(document.querySelector(".knowledge-topic-list button"), null);
    assert.equal(topicName.disabled, true);
    library.value = ids.library;
    library.dispatchEvent(new Event("change"));

    click("图谱");
    const entity = control("实体名称");
    entity.value = "发布服务";
    entity.form.requestSubmit();
    await wait(() => document.querySelector(".knowledge-graph-edge"));
    assert.deepEqual(derivedQueries.at(-1), {
      view: "/graph/one-hop", body: { query: "发布服务", applicability_labels: { environment: ["production"] } },
    });
    click("网关");
    await wait(() => document.querySelector(".knowledge-graph-edge"));
    assert.equal(derivedQueries.at(-1).body.query, "网关");

    click("Wiki");
    await wait(() => document.querySelector(".knowledge-topic-list button"));
    click("发布策略");
    await wait(() => document.querySelector(".knowledge-claim"));
    click("查看版本 v1");
    await wait(() => document.querySelector("h1")?.textContent === "历史手册");
    assert.equal(location.hash, "#asset/" + ids.reportedAsset + "?version=1");
  });
  await t.test("memory filters are server predicates and preserve empty-page continuation", async () => {
    click("记忆管理");
    await wait(() => document.querySelector("h1")?.textContent === "记忆管理");
    assert.ok(document.body.textContent.includes("记忆目录"));
    control("主体类型").value = "service";
    control("主体 ID").value = "Atlas";
    control("属性").value = "release.rule";
    control("完整适用条件").value = '{"env":"staging"}';
    click("应用目录筛选");
    await wait(() => document.body.textContent.includes("本批暂无匹配的记忆"));
    const first = catalogQueries.at(-1);
    assert.equal(first.has("after"), false);
    assert.deepEqual(JSON.parse(first.get("memory_filter")), {subject:{kind:"service",stable_id:"Atlas"},predicate:"release.rule",context:{env:"staging"}});
    click("加载下一页");
    await wait(() => document.querySelector(".memory-entry")?.textContent.includes("Atlas"));
    assert.equal(catalogQueries.at(-1).get("after"), ids.asset);
    assert.equal(catalogQueries.at(-1).get("memory_filter"), first.get("memory_filter"));
    control("完整适用条件").value = '{"env":"production"}';
    click("应用目录筛选");
    await wait(() => catalogQueries.at(-1).get("memory_filter")?.includes("production"));
    assert.equal(catalogQueries.at(-1).has("after"), false);
  });
  await t.test("failed jobs and version conflicts reread authority without replacing drafts", async () => {
    const { editor } = await import("../dist/client/asset-editor.js");
    const { trackJob } = await import("../dist/client/jobs.js");
    const lifetime = new AbortController();
    const ctx = { signal: lifetime.signal, role: "workspace", navigate() {} };
    const target = document.createElement("div");
    document.body.append(target);
    for (const [state, label] of [
      ["failed", "处理失败"], ["superseded", "已被替代，未发布"], ["cancelled", "已取消"],
    ]) {
      jobState = state;
      await trackJob({job_id: ids.job, asset_id: ids.asset}, target, ctx, "/v1", { knowledge: "publication" });
      assert.ok(target.textContent.includes(label));
      assert.equal(target.querySelector("progress"), null);
      assert.equal(target.textContent.includes("查看内容 →"), false);
      click("读取当前版本", target);
      await wait(() => target.textContent.includes("当前已发布 v1"));
      assert.equal(target.textContent.includes("重试任务"), state !== "superseded");
      assert.equal(target.textContent.includes("取消任务"), false);
    }
    jobState = "completed";
    conflictKnowledge = true;
    editor("knowledge", ctx, {...asset, kind: "knowledge"});
    const modal = document.querySelector("dialog");
    control("正文", modal).value = "retained draft";
    modal.querySelector("form").requestSubmit();
    await wait(() => modal.textContent.includes("版本冲突"));
    asset.version = 2;
    click("读取当前版本", modal);
    await wait(() => modal.textContent.includes("当前已发布 v2"));
    assert.equal(control("正文", modal).value, "retained draft");
    assert(modal.textContent.includes("基于 v1 提交"));
    assert.equal(modal.querySelector("form").hidden, false);
    click("关闭", modal);
    asset.version = 1;
    conflictKnowledge = false;
    target.remove();
    lifetime.abort();
  });
  await t.test("retry resumes job polling without another submission", async () => {
    const { trackJob } = await import("../dist/client/jobs.js");
    const lifetime = new AbortController();
    const target = document.createElement("div");
    const ctx = { signal: lifetime.signal, role: "workspace", navigate() {} };
    document.body.append(target);
    try {
      jobState = "failed";
      await trackJob({ job_id: ids.job, asset_id: ids.asset }, target, ctx);
      click("重试任务", target);
      click("重试任务", target);
      await wait(() => target.textContent.includes("pending"));
      jobState = "completed";
      await wait(() => target.textContent.includes("completed"), 600);
      assert.equal(jobRetries, 1);
      assert.equal(target.textContent.includes("取消任务"), false);
    } finally {
      lifetime.abort();
      target.remove();
      jobState = "completed";
    }
  });
  await t.test(
    "a superseded search cannot overwrite the newer query",
    async () => {
      click("记忆管理");
      await wait(
        () => document.querySelector("h1")?.textContent === "记忆管理",
      );
      const query = control("查询");
      const search = query.closest("form");
      query.value = "older";
      search.requestSubmit();
      await wait(() => searches.has("older"));
      query.value = "newer";
      search.requestSubmit();
      await wait(() => searches.has("newer"));
      const response = (title) =>
        new Response(
          JSON.stringify({
            hits: [{ ...asset, title }],
            effective_mode: "keyword",
          }),
        );
      searches.get("newer").resolve(response("newer result"));
      await wait(() => document.body.textContent.includes("newer result"));
      searches.get("older").resolve(response("older result"));
      await new Promise((resolve) => setTimeout(resolve, 10));
      assert.ok(document.body.textContent.includes("newer result"));
      assert.ok(!document.body.textContent.includes("older result"));
    },
  );
  await t.test(
    "context preserves default scope, sends requested options and exposes linked conflicts and byte accounting",
    async () => {
      click("上下文工作台");
      await wait(
        () => document.querySelector("h1")?.textContent === "上下文工作台",
      );
      control("任务与查询").value = "Atlas";
      document.querySelector("form").requestSubmit();
      click("取消预览");
      await wait(() => document.body.textContent.includes("预览已取消"));
      assert.ok(!document.body.textContent.includes("正在准备上下文"));
      document.querySelector("form").requestSubmit();
      await wait(() =>
        document.body.textContent.includes("32 / 4,000 UTF-8 字节"),
      );
      assert.deepEqual(contextQueries.at(-1).routes, ["memory", "knowledge", "learning"].map(route => ({
        route, limit: 20, max_bytes: 4000,
      })));
      assert.equal(document.querySelector("img"), null);
      assert.ok(document.body.textContent.includes("本次为独立预览"));

      const workbench = document.querySelector("main form");
      const change = (node, value) => {
        if (typeof value === "boolean") node.checked = value;
        else node.value = value;
        node.dispatchEvent(new window.Event("change", { bubbles: true }));
      };
      change(control("任务与查询"), "Atlas 范围验证");
      assert.match(workbench.textContent, /条件已更改/);
      assert.equal(document.querySelector(".context-results").children.length, 0);
      const advanced = workbench.querySelector("details");
      advanced.open = true;
      advanced.dispatchEvent(new window.Event("toggle"));
      await wait(() => !control("知识库").disabled);
      change(control("知识库"), ids.library);
      change(control("检索方式"), "hybrid");
      change(control("知识适用环境"), "production");
      change(control("总预算（UTF-8 字节）"), "9000");
      const [memory, knowledge, learning, session] = workbench.querySelectorAll(".context-sources input");
      change(session, true);
      change(control("经验适用条件"), "发布团队已确认\n保持原样 ");
      change(advanced.querySelector('input[type="checkbox"]'), true);
      const knowledgeLimits = [...advanced.querySelectorAll("fieldset")].find(group => group.firstChild.textContent === "知识");
      change(control("候选项", knowledgeLimits), "7");
      change(control("预算（UTF-8 字节）", knowledgeLimits), "1200");
      const prior = contextQueries.length;
      change(control("记忆业务日期（UTC）"), "2026-12-10");
      workbench.requestSubmit();
      await wait(() => workbench.textContent.includes("不能同时筛选"));
      assert.equal(contextQueries.length, prior);
      change(control("记忆业务日期（UTC）"), "");
      change(session, false);
      workbench.requestSubmit();
      await wait(() => document.body.textContent.includes("保留双方引用"));
      assert.deepEqual(contextQueries.at(-1), {
        query: "Atlas 范围验证", mode: "hybrid", allow_partial: true, budget: 9000,
        routes: [{ route: "memory", limit: 20, max_bytes: 9000 }, { route: "knowledge", limit: 7, max_bytes: 1200 },
          { route: "learning", limit: 20, max_bytes: 9000 }],
        knowledge_base_id: ids.library, applicability_labels: { environment: ["production"] },
        applicability_context: ["发布团队已确认", "保持原样 "],
      });
      assert.match(document.body.textContent, /实际检索 关键词.*请求 混合检索/);
      assert.match(document.body.textContent, /1 组冲突因预算整体省略/);
      assert.match(document.body.textContent, /输入条件逐项匹配/);
      click("另一条发布证据");
      assert.equal(document.activeElement.closest("details").open, true);
      assert.match(document.activeElement.textContent, /另一条发布证据/);
      for (const control of [memory, knowledge, learning]) change(control, false);
      workbench.requestSubmit();
      await wait(() => workbench.textContent.includes("请至少选择一种来源"));
      assert.equal(contextQueries.length, prior + 1);
    },
  );
  await t.test("PDF source distinguishes page locator from unavailable page text", async () => {
    const { sourcePreview, sourcePreviewTarget } = await import("../dist/client/source.js");
    const target = sourcePreviewTarget();
    document.body.append(target.root);
    try {
      await sourcePreview(target, ids.source, { page: 2, byte_start: 0, byte_end: 6 }, {
        signal: new AbortController().signal, navigate() {},
      });
      assert.ok(target.root.textContent.includes("PDF 第 2 页"));
      assert.ok(target.root.textContent.includes("未提供可核验的页内文本"));
      assert.ok(target.root.textContent.includes("下载原始文件"));
      assert.ok(!target.root.textContent.includes("source text is not verified"));
      assert.equal(target.root.querySelector("mark"), null);
    } finally {
      target.root.remove();
    }
  });
  await t.test("Skill drafting uses the displayed historical knowledge version without a Run", async () => {
    location.hash = `#asset/${ids.reportedAsset}?version=1`;
    await wait(() => document.querySelector("h1")?.textContent === "历史手册");
    click("从此版本起草 Skill");
    await wait(() => [...document.querySelectorAll("button")].some(b => b.textContent === "保存候选"));
    control("Skill 名称").value = "verify-release";
    control("描述").value = "Check release";
    control("方法步骤").value = "Check the exact version.";
    control("选定依据（审阅者可见）").value = "Public policy";
    document.querySelector('input[type="checkbox"]').checked = true;
    click("保存候选");
    await wait(() => savedSkill);
    assert.deepEqual(savedSkill.candidate.source, {
      kind: "asset", asset_id: ids.reportedAsset, version: 1, content_sha256: "a".repeat(64),
    });
    assert.equal(savedSkill.candidate.disclosure_confirmed, true);
    assert.equal(savedSkill.expected_revision, 0);
  });
  await t.test(
    "an invalid member session clears private UI and returns to Key login",
    async () => {
      unauthorized = true;
      click("记忆管理");
      await wait(() => document.querySelector("input[type=password]"));
      assert.equal(document.querySelector("nav"), null);
      assert.equal(document.querySelector("dialog"), null);
      assert.ok(!document.body.textContent.includes("codex_hook"));
    },
  );
});

test("deployment navigation opens a sole workspace and scopes sidebar actions", async (t) => {
  const window = new Window();
  const saved = new Map(["document", "Node"].map((key) => [key, Object.getOwnPropertyDescriptor(globalThis, key)]));
  for (const key of saved.keys()) Object.defineProperty(globalThis, key, { configurable: true, value: window[key] });
  const { api } = await import("../dist/client/api.js");
  const { deploymentConsole } = await import("../dist/client/deployment.js");
  const prefix = "/admin/deployment/workspaces";
  const alpha = { workspace_id: "11111111-1111-4111-8111-111111111111", name: "研发" };
  const beta = { workspace_id: "22222222-2222-4222-8222-222222222222", name: "支持" };
  const root = document.createElement("div");
  let controller, workspaces, lastPath;
  t.after(async () => {
    controller?.abort();
    await window.happyDOM.close();
    for (const [key, descriptor] of saved) {
      if (descriptor) Object.defineProperty(globalThis, key, descriptor);
      else delete globalThis[key];
    }
  });
  t.mock.method(api, "get", async (path) => {
    lastPath = path;
    return { items: path === prefix ? workspaces : [], next_after: null };
  });
  const settle = () => new Promise((resolve) => setImmediate(resolve));
  async function mount(list) {
    controller?.abort();
    controller = new AbortController();
    workspaces = list;
    deploymentConsole(root, "admin", controller.signal, async () => {});
    await settle();
  }
  const workspaceNav = () => root.querySelector('nav[aria-label="工作区导航"]');
  const activeWorkspace = () => root.querySelector('.workspace-item[aria-current="true"]')?.textContent;
  const title = () => root.querySelector("main h1")?.textContent;

  await mount([alpha]);
  assert.equal(activeWorkspace(), alpha.name);
  assert.equal(title(), "会话");
  assert.equal(workspaceNav().querySelector('[aria-current="page"]').textContent, "会话");
  assert.equal(root.querySelector("main h3").textContent, "暂无会话");
  assert.equal(lastPath, `${prefix}/${alpha.workspace_id}/session-threads`);

  await mount([alpha, beta]);
  assert.equal(activeWorkspace(), undefined);
  assert.equal(workspaceNav().childElementCount, 0);
  [...root.querySelectorAll(".workspace-item")].find((button) => button.textContent === beta.name).click();
  const memory = [...workspaceNav().querySelectorAll("button")].find((button) => button.textContent === "记忆");
  assert.doesNotMatch(workspaceNav().textContent, /调用链路|运行总览/);
  assert.match(workspaceNav().textContent, /Skill|会话/);
  memory.click();
  await settle();
  assert.equal(activeWorkspace(), beta.name);
  assert.equal(title(), "记忆");
  assert.equal(memory.getAttribute("aria-current"), "page");
  assert.equal(lastPath, `${prefix}/${beta.workspace_id}/assets?kind=memory&limit=12`);
  assert.equal(root.querySelector("main nav"), null);

  const knowledge = [...workspaceNav().querySelectorAll("button")].find((button) => button.textContent === "知识");
  knowledge.click();
  await settle();
  const libraryId = "77777777-7777-4777-8777-777777777777";
  const workspacePath = prefix + "/" + beta.workspace_id;
  let searchBody;
  const derivedCalls = [];
  t.mock.method(api, "post", async (path, body) => {
    const selected = workspacePath + "/knowledge-bases/" + libraryId;
    if (path === selected + "/wiki/topics") {
      derivedCalls.push(path);
      return { topics: [] };
    }
    if (path === selected + "/graph/one-hop") {
      derivedCalls.push(path);
      return { relations: [] };
    }
    if (path === workspacePath + "/knowledge-search") {
      searchBody = body;
      return { items: [], routes: [], warnings: [], effective_mode: "keyword" };
    }
    assert.equal(path, workspacePath + "/knowledge-bases");
    assert.deepEqual(body, { name: "支持手册" });
    return { knowledge_base_id: libraryId, name: body.name };
  });
  root.querySelector('main button[aria-haspopup="dialog"]').click();
  const libraryDialog = root.querySelector('dialog[open][aria-label="新建知识库"]');
  assert.ok(libraryDialog);
  libraryDialog.querySelector("input").value = "支持手册";
  libraryDialog.querySelector("form").requestSubmit();
  await settle();
  assert.equal(libraryDialog.open, false);
  assert.equal(root.querySelector("main select").value, libraryId);
  assert.equal(lastPath, workspacePath + "/assets?kind=knowledge&knowledge_base_id=" + libraryId);
  const query = root.querySelector('main input[type="search"]');
  query.value = "支持策略";
  query.form.requestSubmit();
  await settle();
  assert.equal(searchBody.knowledge_base_id, libraryId);
  assert.deepEqual(searchBody.routes.map(({ route }) => route), ["knowledge"]);
  assert.match(root.textContent, /未找到匹配的知识/);
  const switchView = (name) => [...root.querySelectorAll(".knowledge-view-controls button")]
    .find((control) => control.textContent === name).click();
  switchView("Wiki");
  await settle();
  assert.match(root.textContent, /暂无符合条件的 Wiki 主题/);
  switchView("图谱");
  query.value = "运维服务";
  query.form.requestSubmit();
  await settle();
  assert.match(root.textContent, /暂无可核验的一跳关系/);
  const selected = workspacePath + "/knowledge-bases/" + libraryId;
  assert.deepEqual(derivedCalls, [selected + "/wiki/topics", selected + "/graph/one-hop"]);

  const create = root.querySelector('.sidebar .workspace-heading button[aria-label="新建工作区"]');
  const review = [...root.querySelectorAll(".topbar button")].find((button) => button.textContent === "全局知识审核");
  create.click();
  assert.equal(title(), "新建工作区");
  assert.equal(create.getAttribute("aria-current"), "page");
  assert.equal(memory.hasAttribute("aria-current"), false);
  review.click();
  await settle();
  assert.equal(title(), "全局知识审核");
  assert.equal(review.getAttribute("aria-current"), "page");
  assert.equal(create.hasAttribute("aria-current"), false);

  await mount([]);
  assert.equal(title(), "还没有工作区");
  assert.equal(root.querySelector("main button").textContent, "新建工作区");
});
