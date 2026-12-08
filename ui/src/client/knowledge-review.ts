import { api, idempotencyKey } from "./api.js";
import { button, el, field, form, heading, input, message, panel, select, submit, type ViewContext } from "./components.js";
import { trackJob } from "./jobs.js";
import { readKnowledgeBases } from "./knowledge-bases.js";
import { downloadSource } from "./source.js";
import type { ApplicabilityLabels, ConsoleEnvironment } from "./types.js";

export type ReviewPolicy = { required: boolean; version: number };
export type ReviewReceipt = { draft_id: string; revision: number; job_id?: string };
type Part = { content: string; locator: { page?: number; line_start?: number; byte_start?: number } };
type Quote = { quote: string; page?: number; line?: number; quote_truncated?: boolean; scope?: string; effective?: string };
type Source = { asset: string; version: number; source_event_id: string };
type Draft = ReviewReceipt & {
  state: string; can_edit: boolean; current_revision: number; base_version: number | null; knowledge_base_id: string;
  document: { title: string; format: string; applicability_labels?: ApplicabilityLabels | null }; parser: string | null; original_sha256: string; content_sha256?: string;
  approval_digest: string | null; reason: string | null; prepare_job_id?: string; publish_job_id?: string;
  published_asset_id?: string; parts: Part[]; next_after: number | null; evidence_stale: boolean;
  evidence?: {
    diff: { baseline?: Source; removed: Quote[]; added: Quote[]; removed_count: number; added_count: number; preview_complete: boolean };
    overlap: { complete: boolean; candidates_checked: number; hints: { kind: string; source?: Source; draft: Quote; other: Quote }[] };
  };
};

const stages: Record<string, string> = { draft: "草稿", preparing: "准备差异", submitted: "待审核", approved: "已批准", rejected: "已拒绝", queued: "发布作业已受理", cancelled: "已取消", published: "已发布" };

export const environmentLabels = { production: "正式", staging: "预发", test: "测试" } satisfies Record<ConsoleEnvironment, string>;

export function hasApplicabilityLabels(labels?: ApplicabilityLabels | null): boolean {
  return Object.keys(labels ?? {}).length > 0;
}

export function describeApplicability(labels?: ApplicabilityLabels | null): string {
  return Object.entries(labels ?? {}).map(([dimension, values]) => dimension === "environment"
    ? "环境：" + values.map(value => Object.hasOwn(environmentLabels, value)
      ? environmentLabels[value as ConsoleEnvironment] : value).join("、")
    : `${dimension}：${values.join("、")}`).join("；");
}

export function environmentPicker(selected: ApplicabilityLabels = {}, confirmEmpty = false) {
  const { environment: existingEnvironments = [], ...otherLabels } = selected;
  const otherEnvironments = existingEnvironments.filter(value => !Object.hasOwn(environmentLabels, value));
  const untouched = otherEnvironments.length ? { ...otherLabels, environment: otherEnvironments } : otherLabels;
  const choices = (Object.keys(environmentLabels) as ConsoleEnvironment[]).map(environment => {
    const control = input("", "", "checkbox");
    control.checked = existingEnvironments.includes(environment);
    return { environment, control };
  });
  const value = (): ApplicabilityLabels => {
    const environment = [...otherEnvironments, ...choices.filter(({ control }) => control.checked).map(({ environment }) => environment)];
    return environment.length ? { ...otherLabels, environment } : otherLabels;
  };
  const clear = input("", "", "checkbox");
  const confirmation = confirmEmpty ? field("确认此修订不标注任何适用标签", clear) : null;
  if (confirmation) {
    const refresh = () => {
      confirmation.hidden = hasApplicabilityLabels(value());
      if (confirmation.hidden) clear.checked = false;
    };
    for (const { control } of choices) control.addEventListener("change", refresh);
    refresh();
  }
  const group = el("fieldset", "",
    el("legend", "", "整份文档适用环境"),
    ...choices.map(({ environment, control }) => field(environmentLabels[environment], control)),
    confirmation,
    hasApplicabilityLabels(untouched) ? el("p", "muted", "一并保留的适用标签 " + describeApplicability(untouched)) : null,
    el("p", "muted", "可多选。仅标注适用于所选环境的整份文档；不同条款适用范围不一致时请拆分文档。"));
  return { group, value, confirmsEmpty: () => clear.checked };
}

export async function documentDigest(file: File) {
  return Array.from(new Uint8Array(await crypto.subtle.digest("SHA-256", await file.arrayBuffer())),
    byte => byte.toString(16).padStart(2, "0")).join("");
}

export async function uploadReviewAttachment(base: string, file: File, format: string, signal: AbortSignal, key: string) {
  return api.post<{ attachment_id: string }>(`${base}/knowledge-review-files?name=${encodeURIComponent(file.name)}&format=${format}`, file, signal, key);
}

export async function knowledgeReviewPage(root: HTMLElement, id: string, ctx: ViewContext, base = "/v1", reviewer = false) {
  const path = `${base}/knowledge-reviews/${encodeURIComponent(id)}`;
  const view = el("div");
  root.replaceChildren(heading("知识评审", id), view);
  const keyFor = idempotencyKey(), fileKey = idempotencyKey();
  const signal = ctx.signal;
  let jobScope: AbortController | undefined;
  const load = () => api.get<Draft>(path, signal);
  render(await load());

  function render(draft: Draft) {
    if (signal.aborted) return;
    jobScope?.abort();
    jobScope = new AbortController();
    const jobSignal = AbortSignal.any([signal, jobScope.signal]);
    const feedback = el("div");
    const details = el("p", "", `${stages[draft.state] ?? draft.state} · 修订 ${draft.revision} · ${draft.base_version ? `基于 v${draft.base_version}` : "首次入库"}`);
    const actions = el("div", "actions");
    let busy = false;
    const run = async (operation: () => Promise<unknown>) => {
      if (busy) return;
      busy = true;
      feedback.replaceChildren();
      try { await operation(); render(await load()); }
      catch (error) { if (!signal.aborted) message(feedback, error); }
      finally { busy = false; }
    };
    const action = (action: string) => {
      const body = { expected_revision: draft.revision, action };
      return run(() => api.post(`${path}/action`, body, signal, keyFor(body)));
    };
    actions.append(button("刷新稿件", () => run(async () => {})), button("下载原件", async () => {
      try { downloadSource(await api.request<Blob>(`${path}/original?revision=${draft.revision}`, { signal, blob: true }), draft.document.title); }
      catch (error) { if (!signal.aborted) message(feedback, error); }
    }));
    if (draft.can_edit && draft.state === "draft") actions.append(button("提交评审", () => action("submit"), "primary"));
    if (draft.can_edit && draft.state === "approved") actions.append(button("显式发布", () => action("publish"), "primary"));
    if (draft.can_edit && ["draft", "preparing", "submitted", "approved"].includes(draft.state))
      actions.append(button("取消评审", () => action("cancel")));
    if (draft.published_asset_id) actions.append(button("查看发布版本", () => ctx.navigate("asset", draft.published_asset_id, (draft.base_version ?? 0) + 1)));
    const readParts = el("div");
    let next = draft.next_after;
    const append = (items: Part[]) => items.forEach(part => readParts.append(el("p", "muted", part.locator.page
      ? `PDF 第 ${part.locator.page} 页 · 字节 ${part.locator.byte_start ?? 0}` : `第 ${part.locator.line_start ?? 1} 行`), el("pre", "", part.content)));
    const more = button("继续读取原文", async () => {
      if (next === null) return;
      more.disabled = true;
      try {
        const page = await api.get<Draft>(`${path}?revision=${draft.revision}&after=${next}`, signal);
        append(page.parts);
        next = page.next_after;
        more.hidden = next === null;
      } catch (error) { if (!signal.aborted) message(feedback, error); }
      finally { more.disabled = false; }
    });
    append(draft.parts);
    more.hidden = next === null;
    const job = el("div");
    const evidence = renderEvidence(draft, ctx);
    const recordedLabels = draft.document.applicability_labels;
    const tagged = hasApplicabilityLabels(recordedLabels);
    view.replaceChildren(panel(draft.document.title, details,
      el("p", "muted", "整份文档适用标签 " + (describeApplicability(recordedLabels) || "未标注")),
      draft.base_version && recordedLabels && !tagged
        ? el("p", "muted", "此修订明确选择不标注任何适用环境。")
        : null,
      el("p", "muted", `知识库 ${draft.knowledge_base_id}`),
      el("p", "mono", `原件 SHA-256 ${draft.original_sha256}`),
      draft.parser ? el("p", "muted", `${draft.parser} · 正文 SHA-256 ${draft.content_sha256}`) : null,
      draft.reason ? el("p", "", draft.reason) : null, actions,
      evidence, panel("原文分页", readParts, more), feedback, job));
    if (draft.can_edit && !draft.publish_job_id) {
      const title = input("文档标题", draft.document.title);
      const format = select([["text", "Text"], ["markdown", "Markdown"], ["pdf", "PDF"]], draft.document.format);
      const content = el("textarea");
      const file = input("", "", "file");
      file.accept = ".txt,.md,.markdown,.pdf";
      const environments = environmentPicker(recordedLabels ?? {}, draft.base_version !== null);
      view.append(panel("新建修订", form(() => run(async () => {
        const selected = file.files?.[0];
        const chosen = environments.value();
        const clear = environments.confirmsEmpty();
        if (!hasApplicabilityLabels(chosen) && !clear && tagged)
          throw new Error("请选择适用环境，或确认此修订不标注任何适用标签。");
        const document: {
          title: string; format: string; applicability_labels?: ApplicabilityLabels; content?: string; attachment_id?: string;
        } = { title: title.value, format: format.value };
        if (hasApplicabilityLabels(chosen) || clear || (recordedLabels && !tagged))
          document.applicability_labels = chosen;
        if (selected) {
          if (selected.size > 10 * 1024 * 1024) throw new Error("文件不能超过 10 MiB");
          const digest = await documentDigest(selected);
          document.attachment_id = (await uploadReviewAttachment(base, selected, format.value, signal,
            fileKey({ name: selected.name, format: format.value, digest }))).attachment_id;
        } else document.content = content.value;
        const body = { expected_revision: draft.revision, document };
        await api.request(path, { method: "PUT", data: body, signal, key: keyFor(body) });
      }), field("文档标题", title), field("格式", format), field("替换正文", content), field("替换原文件", file), environments.group, submit("保存新修订"))));
    }
    if (reviewer && draft.state === "submitted" && draft.approval_digest) {
      const reason = el("textarea");
      reason.required = true;
      const confirmsScope = input("", "", "checkbox");
      const decide = (approve: boolean) => run(async () => {
        if (!reason.value.trim()) throw new Error("请输入评审理由");
        if (approve && tagged && !confirmsScope.checked) {
          throw new Error("请确认所选标签适用于整份文档");
        }
        const body = { expected_revision: draft.revision, digest: draft.approval_digest, reason: reason.value, approve };
        await api.post(`${path}/decision`, body, signal, keyFor(body));
      });
      view.append(panel("评审决定", field("理由", reason),
        tagged ? field("确认所选标签适用于整份文档", confirmsScope) : null,
        el("div", "actions", button("批准此修订", () => decide(true), "primary"), button("拒绝此修订", () => decide(false)))));
    }
    const jobId = draft.state === "preparing" ? draft.prepare_job_id : draft.state === "queued" ? draft.publish_job_id : null;
    if (jobId) void trackJob({ job_id: jobId }, job, { ...ctx, signal: jobSignal }, base, {
      review: true, readOnly: !draft.can_edit, knowledge: draft.state === "preparing" ? "review" : "publication",
      onTerminal: settled => {
        if (settled.state !== "completed" && settled.state !== "cancelled") return;
        void load().then(latest => {
          if (!jobSignal.aborted && (latest.state !== draft.state || latest.current_revision !== draft.current_revision)) render(latest);
        }).catch(error => { if (!signal.aborted) message(feedback, error); });
      },
    });
  }
}

function renderEvidence(draft: Draft, ctx: ViewContext) {
  if (draft.evidence_stale) return el("p", "error", "比较所用的原文已失效，请提交新的修订。");
  if (!draft.evidence) return null;
  const { diff, overlap } = draft.evidence;
  const quote = (item: Quote) => el("pre", "", `${item.page ? `第 ${item.page} 页` : `第 ${item.line ?? 1} 行`}${item.scope ? ` · ${item.scope}` : ""}${item.effective ? ` · 生效 ${item.effective}` : ""}\n${item.quote}${item.quote_truncated ? "…" : ""}`);
  const reference = (source: Source) => el("div", "", el("p", "muted", `原文 ${source.asset} · v${source.version} · ${source.source_event_id}`),
    button(`查看固定引用 v${source.version}`, () => ctx.navigate("asset", source.asset, source.version), "link"));
  const hintLabels: Record<string, string> = { duplicate: "重复片段", possible_conflict: "疑似冲突", repeated_in_draft: "稿内重复" };
  return el("div", "",
    panel("版本差异", diff.baseline ? reference(diff.baseline) : el("p", "muted", "首次入库"),
      el("div", "columns", panel(`原有片段（${diff.removed_count}）`, ...diff.removed.map(quote)),
        panel(`新片段（${diff.added_count}）`, ...diff.added.map(quote))),
      diff.preview_complete ? null : el("p", "muted", "差异预览已截断，可用原文分页和原件复核。")),
    panel("同库重复与疑似冲突", el("p", "muted", `检查了 ${overlap.candidates_checked} 个同库版本${overlap.complete ? "" : "，检查受范围或大小限制"}。`),
      ...overlap.hints.map(hint => el("div", "", el("h4", "", hintLabels[hint.kind] ?? hint.kind),
        hint.source ? reference(hint.source) : null, quote(hint.other), quote(hint.draft)))));
}

export function deploymentKnowledgeReviews(root: HTMLElement, base: string, ctx: ViewContext) {
  const list = el("div"), detail = el("div"), policyResult = el("div");
  const signal = ctx.signal;
  const selector = select([["", "选择知识库"]]);
  const required = input("", "", "checkbox");
  const save = submit("保存库级评审策略");
  save.disabled = true;
  let policy: ReviewPolicy | undefined;
  const policyKey = idempotencyKey();
  const readPolicy = async () => {
    const selected = selector.value;
    save.disabled = true;
    policy = undefined;
    if (!selected) return;
    const current = await api.get<ReviewPolicy>(`${base}/knowledge-bases/${selected}/review-policy`, signal);
    if (selected !== selector.value || signal.aborted) return;
    policy = current;
    required.checked = policy.required;
    save.disabled = false;
    policyResult.replaceChildren(el("p", "muted", `策略版本 ${policy.version}`));
  };
  const policyForm = form(async () => {
    if (!policy || save.disabled) return;
    save.disabled = true;
    const selected = selector.value;
    const data = { required: required.checked, expected_version: policy.version };
    try {
      await api.request(`${base}/knowledge-bases/${selected}/review-policy`, { method: "PUT", signal,
        key: policyKey({ selected, ...data }), data });
      await readPolicy();
    } catch (error) { if (!signal.aborted) message(policyResult, error); save.disabled = false; }
  }, field("知识库", selector), field("写入必须送审", required), save, policyResult);
  selector.addEventListener("change", () => void readPolicy().catch(error => message(policyResult, error)));
  void readKnowledgeBases(base, signal).then(bases => {
    bases.forEach(base => selector.append(new Option(base.name, base.knowledge_base_id)));
  }).catch(error => { if (!signal.aborted) message(policyResult, error); });
  let inspection: AbortController | undefined;
  let next: string | null | undefined;
  const more = button("加载下一页评审", () => loadPage(false));
  async function loadPage(reset: boolean) {
    if (reset) { next = undefined; list.replaceChildren(); }
    if (next === null) return;
    more.disabled = true;
    try {
      const page = await api.get<{ items: { draft_id: string; revision: number; state: string }[]; next_after: string | null }>(
        `${base}/knowledge-reviews?limit=25${next ? `&after=${next}` : ""}`, signal);
      next = page.next_after;
      page.items.forEach(row => list.append(button(`${stages[row.state] ?? row.state} · r${row.revision} · ${row.draft_id}`, () => {
        inspection?.abort();
        inspection = new AbortController();
        const read = AbortSignal.any([signal, inspection.signal]);
        void knowledgeReviewPage(detail, row.draft_id, { ...ctx, signal: read }, base, true)
          .catch(error => { if (!read.aborted) message(detail, error); });
      })));
      if (!list.childElementCount) list.append(el("p", "muted", "当前工作区暂无提交的知识评审。"));
      more.hidden = next === null;
    } catch (error) { if (!signal.aborted) message(list, error); }
    finally { more.disabled = false; }
  }
  root.replaceChildren(panel("库级策略", policyForm), panel("工作空间评审", button("刷新评审列表", () => loadPage(true)), list, more), detail);
  void loadPage(true);
}
