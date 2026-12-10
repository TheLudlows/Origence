import { api, idempotencyKey } from "./api.js";
import { button, code, el, field, form, heading, input, message, panel, select, submit, type ViewContext } from "./components.js";
import { trackJob } from "./jobs.js";
import { readKnowledgeBases } from "./knowledge-bases.js";
import type { Asset, MemoryVersion, Receipt } from "./types.js";

const stages = { submitted: "待审核", approved: "已批准", rejected: "已拒绝", cancelled: "已取消" };
interface Draft {
  draft_id: string;
  knowledge_base_id: string;
  revision: number;
  title: string;
  markdown: string;
  sources: { memory: MemoryVersion; source_event_id: string }[];
  review: { state: keyof typeof stages; job_id: string | null; asset_id: string | null } | null;
}

export function promotionDrafting(asset: Asset, ctx: ViewContext) {
  const body = el("div");
  const start = button("从此版本生成知识草稿", async () => {
    start.disabled = true;
    try {
      const bases = await readKnowledgeBases("/v1", ctx.signal);
      if (ctx.signal.aborted) return;
      if (!bases.length) {
        body.replaceChildren(el("p", "muted", "请先创建目标知识库。"),
          button("管理知识库", () => ctx.navigate("knowledge"), "link"));
        return;
      }
      const target = select([["", "选择目标知识库"], ...bases.map((base): [string, string] => [base.knowledge_base_id, base.name])]);
      target.required = true;
      const disclose = input("", "", "checkbox");
      disclose.required = true;
      const generate = submit("生成草稿");
      const feedback = el("div");
      const keyFor = idempotencyKey();
      const request = form(async () => {
        if (generate.disabled || !target.value || !disclose.checked) return;
        const payload = {
          knowledge_base_id: target.value,
          disclosure_confirmed: true,
          sources: [{ asset_id: asset.asset_id, version: asset.version, content_sha256: asset.content_hash }],
        };
        generate.disabled = true;
        feedback.replaceChildren();
        try {
          const receipt = await api.post<Receipt>("/v1/memory-promotions", payload, ctx.signal, keyFor(payload));
          start.remove();
          void trackJob(receipt, body, ctx);
        } catch (error) {
          if (!ctx.signal.aborted) message(feedback, error);
        } finally {
          generate.disabled = false;
        }
      }, field("目标知识库", target), field(`确认披露 v${asset.version} 用于生成草稿`, disclose), generate, feedback);
      body.replaceChildren(request);
      start.remove();
      target.focus();
    } catch (error) {
      if (!ctx.signal.aborted) message(body, error);
    } finally {
      start.disabled = false;
    }
  });
  return panel("记忆晋升", start, body);
}

function draftDetails(draft: Draft, base: string, signal: AbortSignal) {
  const target = el("p", "muted", `目标知识库 ${draft.knowledge_base_id}`);
  void readKnowledgeBases(base, signal).then((bases) => {
    const name = bases.find((base) => base.knowledge_base_id === draft.knowledge_base_id)?.name;
    if (name && !signal.aborted) target.textContent = `目标知识库 ${name} · ${draft.knowledge_base_id}`;
  }).catch(() => { /* The scoped ID remains available if the catalog cannot be read. */ });
  return el("div", "", el("p", "", `修订 ${draft.revision} · ${draft.review ? stages[draft.review.state] : "未提交"}`),
    target, el("h3", "", "选定记忆版本"), code(draft.sources));
}

export async function memoryPromotionPage(root: HTMLElement, id: string, ctx: ViewContext) {
  const path = `/v1/memory-promotions/${encodeURIComponent(id)}`;
  const view = el("div");
  const keyFor = idempotencyKey();
  root.append(heading("晋升草稿", id, button("返回记忆", () => ctx.navigate("memory"))), view);
  const read = () => api.get<Draft>(path, ctx.signal);
  render(await read());

  function render(draft: Draft) {
    if (ctx.signal.aborted) return;
    const details = draftDetails(draft, "/v1", ctx.signal);
    if (draft.review?.job_id) {
      const job = el("div");
      view.replaceChildren(panel(draft.title, details, code(draft.markdown), job));
      void trackJob({ draft_id: id, job_id: draft.review.job_id, asset_id: draft.review.asset_id ?? undefined }, job, ctx);
      return;
    }
    const title = input("草稿标题", draft.title);
    const markdown = el("textarea");
    title.required = true;
    markdown.required = true;
    markdown.rows = 8;
    markdown.value = draft.markdown;
    const feedback = el("div");
    const save = submit("保存草稿");
    const dirty = () => title.value !== draft.title || markdown.value !== draft.markdown;
    let busy = false;
    const review = draft.review?.state;
    const submitReview = !review ? button("提交审核", () => reviewAction("submit"), "primary") : null;
    const publish = review === "approved" ? button("发布到知识库", () => reviewAction("publish"), "primary") : null;
    const refresh = button("刷新审核状态", async () => {
      if (dirty() && !window.confirm("重新读取会丢弃未保存的更改。继续？")) return;
      await run(async () => render(await read()));
    });

    function controls() {
      for (const control of [title, markdown, save, refresh]) control.disabled = busy;
      for (const control of [submitReview, publish]) if (control) control.disabled = busy || dirty();
    }
    async function run(action: () => Promise<void>) {
      if (busy || ctx.signal.aborted) return;
      busy = true;
      controls();
      feedback.replaceChildren();
      try {
        await action();
      } catch (error) {
        if (!ctx.signal.aborted) message(feedback, error);
      } finally {
        busy = false;
        controls();
      }
    }
    async function reviewAction(action: "submit" | "publish") {
      if (dirty()) return;
      const data = { expected_revision: draft.revision, action };
      await run(async () => {
        const receipt = await api.post<Receipt>(`${path}/review`, data, ctx.signal, keyFor(data));
        if (action === "publish") {
          const job = el("div");
          view.replaceChildren(panel(draft.title, details, code(draft.markdown), job));
          void trackJob(receipt, job, ctx);
        } else render(await read());
      });
    }
    const editor = form(async () => {
      const data = { expected_revision: draft.revision, title: title.value, markdown: markdown.value };
      await run(async () => {
        await api.request(path, { method: "PUT", data, signal: ctx.signal, key: keyFor(data) });
        render(await read());
      });
    }, field("草稿标题", title), field("草稿正文", markdown), save);
    title.addEventListener("input", controls);
    markdown.addEventListener("input", controls);
    view.replaceChildren(panel("当前草稿", details, editor,
      el("div", "actions", submitReview, publish, refresh), feedback));
  }
}

export function memoryPromotionReview(root: HTMLElement, base: string, signal: AbortSignal) {
  const id = input("晋升草稿 UUID");
  id.required = true;
  id.pattern = "[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}";
  const body = el("div");
  const lookup = submit("读取草稿");
  const request = form(async () => {
    if (lookup.disabled) return;
    const path = `${base}/memory-promotions/${encodeURIComponent(id.value.trim())}`;
    lookup.disabled = true;
    body.replaceChildren();
    try {
      show(await api.get<Draft>(path, signal), path);
    } catch (error) {
      if (!signal.aborted) message(body, error);
    } finally {
      lookup.disabled = false;
    }
  }, field("草稿 ID", id), lookup);
  root.append(request, body);

  function show(draft: Draft, path: string) {
    if (signal.aborted) return;
    const feedback = el("div");
    const approve = button(`批准修订 ${draft.revision}`, () => decide(true), "primary");
    const reject = button(`拒绝修订 ${draft.revision}`, () => decide(false));
    async function decide(approved: boolean) {
      if (approve.disabled || signal.aborted) return;
      approve.disabled = reject.disabled = lookup.disabled = true;
      feedback.replaceChildren();
      try {
        await api.post(`${path}/review`, { expected_revision: draft.revision, approve: approved }, signal);
        show(await api.get<Draft>(path, signal), path);
      } catch (error) {
        if (!signal.aborted) message(feedback, error);
      } finally {
        approve.disabled = reject.disabled = lookup.disabled = false;
      }
    }
    body.replaceChildren(panel(draft.title, draftDetails(draft, base, signal), code(draft.markdown),
      draft.review?.state === "submitted" && el("div", "actions", approve, reject), feedback));
  }
}
