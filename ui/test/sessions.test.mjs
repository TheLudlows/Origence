import { test } from "node:test";
import assert from "node:assert/strict";
import { Window } from "happy-dom";
import { sessionsPage } from "../dist/client/sessions.js";

test("session details preserve thread paging, candidate confirmation and feedback retry identity", async (t) => {
  const window = new Window();
  const saved = new Map(["window", "document", "Node", "fetch"].map(
    (key) => [key, Object.getOwnPropertyDescriptor(globalThis, key)],
  ));
  t.after(async () => {
    for (const [key, descriptor] of saved) {
      if (descriptor) Object.defineProperty(globalThis, key, descriptor);
      else delete globalThis[key];
    }
    await window.happyDOM.close();
  });
  Object.assign(globalThis, { window, document: window.document, Node: window.Node });
  const pages = [];
  const writes = [];
  const feedbackWrites = [];
  const now = 1796135561551;
  t.mock.timers.enable({ apis: ["Date", "setTimeout"], now });
  let catalogReads = 0;
  const endpoint = "/api/v1/sessions/private-session/threads/thread-one/turns?after=";
  globalThis.fetch = async (path, request) => {
    if (path === "/api/v1/sessions/private-session/turns/turn-one/feedback") {
      assert.equal(request.method, "POST");
      feedbackWrites.push({ key: request.headers.get("Idempotency-Key"), body: JSON.parse(request.body) });
      if (feedbackWrites.length === 1) return Response.json({ error: { message: "反馈暂时不可用" } }, { status: 503 });
      return Response.json({ state: "recorded" });
    }
    if (path === "/api/v1/memories/retain") {
      assert.equal(request.method, "POST");
      assert.ok(request.headers.get("Idempotency-Key"));
      writes.push(JSON.parse(request.body));
      return Response.json({state: "accepted"}, {status: 202});
    }
    assert.equal(request.method, "GET");
    if (path === "/api/v1/session-threads") return Response.json({
      items: [
        { session_id: "private-session", thread_id: "thread-one", client: "codex", turn_count: 2,
          last_turn_at: ++catalogReads === 1 ? now - 179_000 : Date.now() },
        { session_id: "private-session", thread_id: "unassigned", client: null, turn_count: 1,
          last_turn_at: now - 179_000 },
        { session_id: "private-session", thread_id: "thread-two", client: "claude_code", turn_count: 1,
          last_turn_at: now - 180_000 },
      ],
      next_after: null,
    });
    pages.push(path);
    if (pages.length === 2) return Response.json({ error: { message: "Unavailable" } }, { status: 503 });
    if (pages.length === 1) return Response.json({
      next_after: 16,
      turns: [{ turn_id: "turn-one", sequence: 1, created_at: 1796135561551, question: "**第一轮**\n保留换行",
        answer: ["摘要", "", "### 第一条答复", "", "- 归档步骤", "", "```text", "<原样代码>", "```", "",
          "<span id='literal-archive'>保留 HTML 原文</span>", "",
          "![附件](https://example.invalid/archive.png)"].join("\n"),
        used_evidence: [{ evidence_ref_id: "quoted-reference", source_event_id: "original-source", locator: {},
          reference: { kind: "chunk", asset_id: "abcdefgh-0000-4000-8000-000000000000", asset_version: 2 } }],
        feedback: [{ target: { type: "turn" }, rating: "neutral", comment: "第一条备注", created_at: now }],
        memory_extraction: { id: "extract-one", state: "completed", outcome: "awaiting_retain", result: {
          candidates: [{ candidate_id: "candidate-one", content: "用户叫李青 <script>alert(1)</script>" }],
        } } }],
    });
    return Response.json({ next_after: null, turns: [{ turn_id: "turn-two", sequence: 17, created_at: 1796136561551,
      question: "第二轮", answer: "第二条答复", evidence_use: "unknown", used_evidence: [], feedback: [],
      memory_extraction: { state: "failed", error_code: "model_unavailable" } }] });
  };
  const root = document.body;
  sessionsPage(root, "/v1", new AbortController().signal);
  const click = (name) => {
    const button = [...root.querySelectorAll("button")].find((control) =>
      control.textContent === name && !control.closest("[hidden]"));
    assert.ok(button, name);
    button.click();
  };
  async function waitFor(text) {
    for (let attempt = 0; attempt < 50; attempt++) {
      if (root.textContent.includes(text)) return;
      await new Promise((resolve) => setImmediate(resolve));
    }
    assert.fail("Missing text: " + text);
  }
  await waitFor("Codex 会话");
  const [row, unassigned, inactive] = root.querySelectorAll(".catalog-row");
  assert.match(row.textContent, /Codex 会话.*在线/);
  assert.match(inactive.textContent, /Claude Code 会话/);
  assert.doesNotMatch(inactive.textContent + unassigned.textContent, /在线/);
  t.mock.timers.tick(1_000);
  assert.doesNotMatch(row.textContent, /在线/);
  assert.equal(pages.length, 0);
  row.click();
  await waitFor("第一条答复");
  assert.match(root.querySelector(".turn-extraction > summary").textContent, /1 条记忆候选/);
  assert.match(root.querySelector(".extracted-memories").textContent, /用户叫李青 <script>/);
  assert.equal(root.querySelector("script"), null);
  assert.equal(root.querySelector(".turn-question strong").textContent, "第一轮");
  assert.match(root.querySelector(".turn-question br").nextSibling.textContent, /保留换行/);
  const answer = root.querySelector(".turn-answer .markdown-body");
  assert.equal(answer.querySelector("h3").textContent, "第一条答复");
  assert.equal(answer.querySelector("ul li").textContent, "归档步骤");
  assert.equal(answer.querySelector("pre code").textContent.trim(), "<原样代码>");
  assert.equal(answer.querySelector("#literal-archive, img"), null);
  assert.match(answer.textContent, /<span id='literal-archive'>保留 HTML 原文<\/span>/);
  assert.deepEqual(writes, []);
  click("确认保存");
  await waitFor("已提交保存");
  assert.deepEqual(writes, [{archive_candidate: {job_id: "extract-one", candidate_id: "candidate-one"}}]);
  const feedback = root.querySelector(".turn-feedback");
  feedback.open = true;
  assert.match(feedback.querySelector(".turn-references li").textContent, /片段.*abcdefgh.*v2/);
  assert.match(feedback.querySelector(".turn-feedback-list").textContent, /中立.*第一条备注/);
  const [target, rating] = feedback.querySelectorAll("select");
  const comment = feedback.querySelector("textarea");
  target.value = "quoted-reference";
  rating.value = "helpful";
  comment.value = "🦀".repeat(1025);
  click("记录反馈");
  await waitFor("备注最多 4,096 个 UTF-8 字节");
  assert.equal(feedbackWrites.length, 0);
  comment.value = "引用原文明确 <img src=x>";
  click("记录反馈");
  await waitFor("反馈暂时不可用");
  click("记录反馈");
  await waitFor("反馈已记录");
  const [original, retry] = feedbackWrites;
  assert.match(original.key, /^[\w-]{36}$/);
  assert.deepEqual(original, retry);
  assert.deepEqual(original.body.target, { type: "evidence", evidence_ref_id: "quoted-reference" });
  assert.equal(original.body.rating, "helpful");
  assert.equal(original.body.comment, "引用原文明确 <img src=x>");
  assert.match(feedback.querySelector(".turn-feedback-list").textContent, /有帮助.*引用原文明确/);
  assert.equal(feedback.querySelectorAll(".turn-feedback-list li").length, 2);
  assert.equal(feedback.querySelector("img"), null);
  click("加载更多");
  await waitFor("重试读取");
  click("重试读取");
  await waitFor("第二条答复");
  assert.deepEqual(pages, [endpoint + "0", endpoint + "16", endpoint + "16"]);
  assert.match(root.textContent, /第一条答复/);
  assert.match(root.textContent, /记忆提取失败/);
  const unknown = root.querySelectorAll(".turn-feedback")[1];
  assert.match(unknown.textContent, /客户端未报告本轮使用了哪些证据/);
  assert.deepEqual([...unknown.querySelector("select").options].map(option => option.textContent), ["整轮回答"]);
  assert.doesNotMatch(root.textContent, /清空会话记录|删除这一轮/);
  assert.deepEqual([...root.querySelectorAll("article h2")].map((h) => h.textContent), ["第 1 轮", "第 17 轮"]);
  click("返回会话列表");
  assert.equal(root.querySelector("article"), null);
  assert.equal(document.activeElement, row);
  click("刷新会话");
  await waitFor("Codex 会话");
  assert.equal(catalogReads, 2);
  assert.match(root.querySelector(".catalog-row").textContent, /在线/);
});
