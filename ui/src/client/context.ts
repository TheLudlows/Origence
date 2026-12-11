import { api } from "./api.js";
import {
  badge,
  button,
  code,
  el,
  empty,
  field,
  form,
  heading,
  input,
  message,
  panel,
  select,
  submit,
  table,
  type ViewContext,
} from "./components.js";
import { citation } from "./citation.js";
import { readKnowledgeBases } from "./knowledge-bases.js";
import { describeApplicability, environmentLabels, hasApplicabilityLabels } from "./knowledge-review.js";
import { sourcePreview, sourcePreviewTarget } from "./source.js";
import type {
  Bundle,
  LongTermMemoryCitation,
  LongTermMemoryProvenance,
  LongTermMemoryState,
} from "./types.js";

const routeLabels = { memory: "记忆", knowledge: "知识", learning: "经验", session: "私有会话" };
const modeLabels = { keyword: "关键词", hybrid: "混合检索", vector: "向量检索" };
const utf8 = new TextEncoder();

function labelFor(labels: Record<string, string>, value: string) {
  return Object.hasOwn(labels, value) ? labels[value]! : value;
}

function businessDate(ms: number) {
  const date = new Date(ms);
  return Number.isNaN(date.valueOf()) ? String(ms) : date.toISOString().split("T")[0];
}

function memoryState(state: LongTermMemoryState) {
  if (state.status === "current") return state.value;
  return state.status === "conflicting" ? "来源冲突，无法确定单一值" : "该日期缺少适用证据";
}

function memoryCitation(
  entry: LongTermMemoryCitation,
  ctx: ViewContext,
) {
  const preview = sourcePreviewTarget();
  const { byte_start, byte_end, quote } = entry.statement;
  const open = button("打开原文", () => sourcePreview(
    preview, entry.source_event_id, { byte_start, byte_end, byte_basis: "source_utf8" }, ctx, quote,
  ));
  const date = entry.effective_at_ms === null ? "无日期基线" : businessDate(entry.effective_at_ms);
  return el(
    "div", "citation",
    el("p", "muted", `${date} · ${entry.source_event_id} · 字节 ${byte_start}–${byte_end}`),
    open,
    preview.root,
  );
}

function datedMemory(ref: LongTermMemoryProvenance, ctx: ViewContext) {
  return el(
    "div", "",
    el("p", "", `${businessDate(ref.as_of_ms)} 的结论 · ${memoryState(ref.state)}`),
    el("p", "muted", `记忆版本 ${ref.version}`),
    table(["生效日期（UTC）", "结论"], ref.timeline.map(({ effective_from_ms, state }) => [
      effective_from_ms === null ? "无日期基线" : businessDate(effective_from_ms),
      memoryState(state),
    ])),
    ...ref.citations.map((entry) => memoryCitation(entry, ctx)),
  );
}

function renderBundle(bundle: Bundle, ctx: ViewContext) {
  const progress = el("progress");
  progress.max = Math.max(1, bundle.budget);
  progress.value = bundle.used_bytes;
  progress.setAttribute("aria-label", "UTF-8 字节预算使用");
  const requested = labelFor(modeLabels, bundle.requested_mode);
  const effective = labelFor(modeLabels, bundle.effective_mode);
  const stats = panel("上下文预算",
    el("div", "actions",
      el("strong", "", `${bundle.used_bytes.toLocaleString()} / ${bundle.budget.toLocaleString()} UTF-8 字节`),
      badge(`实际检索 ${effective}`),
      requested !== effective ? badge(`请求 ${requested}`) : null,
    ),
    progress,
    table(["来源", "候选", "保留", "预算省略", "返回前失效", "已用字节"], bundle.routes.map((route) => [
      labelFor(routeLabels, route.route), route.candidates, route.retained, route.omitted_for_budget,
      route.invalidated_before_render, route.used_bytes,
    ])),
  );

  const references = new Map<string, { detail: HTMLDetailsElement; summary: HTMLElement; title: string }>();
  const sources = panel("本次上下文来源");
  for (const item of bundle.items) {
    const ref = item.provenance;
    const title = item.title || item.evidence_id;
    const summary = el("summary", "", title, badge(labelFor(routeLabels, item.route)),
      item.semantic_status === "conflict" ? badge("冲突", "danger") : null);
    const tags = hasApplicabilityLabels(item.applicability_labels)
      ? el("p", "muted", describeApplicability(item.applicability_labels)) : null;
    const conditions = item.conditions?.length
      ? el("p", "muted",
        item.applicability === "caller_context_exact_match" ? "输入条件逐项匹配 · " : "适用条件待确认 · ",
        item.conditions.join(" · ")) : null;
    const detail = el("details", "source", summary, tags, conditions);
    if (ref.type === "long_term_memory") {
      detail.append(datedMemory(ref, ctx));
    } else {
      detail.append(code(item.content), citation(ref, ctx, {
        knowledgeQuote: item.route === "knowledge" ? item.content : undefined,
        label: item.normalization_status === "unnormalized" ? "查看证据" : undefined,
      }));
    }
    references.set(item.evidence_id, { detail, summary, title });
    sources.append(detail);
  }
  if (!bundle.items.length) sources.append(empty(
    "没有可保留的上下文", "请查看来源统计，然后调整检索范围或预算。",
  ));

  const conflicts = bundle.conflicts.map(({ identity, evidence_ids, warning }) => {
    const links = evidence_ids.flatMap((id) => {
      const item = references.get(id);
      if (!item) return [];
      return [el("li", "", button(item.title, () => {
        item.detail.open = true;
        item.summary.focus();
      }, "link"))];
    });
    return el("article", "context-conflict",
      el("h3", "", `${identity.subject.stable_id} · ${identity.predicate}`),
      el("p", "muted", [identity.subject.kind, ...Object.entries(identity.context).map(([key, value]) => `${key}=${value}`)].join(" · ")),
      el("p", "", warning),
      links.length ? el("ul", "", ...links) : null,
    );
  });

  const rendered = el("details", "panel context-rendered", el("summary", "", "实际渲染内容"),
    code(bundle.rendered_context), el("p", "muted", "本次为独立预览。客户端归档会单独标明证据使用情况。"));
  const warnings = bundle.warnings.filter((warning) =>
    warning !== "Conflict groups omitted whole due to byte ceilings; no side was rendered alone.");
  return [
    stats,
    ...warnings.map((warning) => el("p", "notice", warning === "embedding unavailable; used keyword retrieval"
      ? "向量检索当前不可用，本次已使用关键词检索。" : warning)),
    conflicts.length || bundle.omitted_conflict_groups ? panel("记忆冲突",
      el("p", "muted", "冲突检查覆盖本次召回的明确单值记忆。"),
      ...conflicts,
      bundle.omitted_conflict_groups
        ? el("p", "notice", `${bundle.omitted_conflict_groups} 组冲突因预算整体省略。`) : null,
    ) : null,
    sources,
    rendered,
  ].filter((node) => node !== null);
}

function numberField(min: number, max: number, value = "", placeholder = "") {
  const control = input(placeholder, value, "number");
  control.min = String(min);
  control.max = String(max);
  return control;
}

function checkbox(checked = false) {
  const control = el("input");
  control.type = "checkbox";
  control.checked = checked;
  return control;
}

export function contextPage(root: HTMLElement, ctx: ViewContext) {
  const query = input("例如：Atlas 的正式环境发布要求", "", "search");
  query.required = true;
  const mode = select(Object.entries(modeLabels));
  const budget = numberField(0, 32000, "4000");
  budget.required = true;
  const asOf = input("", "", "date");
  const library = select([["", "全部知识"]]);
  const environment = select([["", "不限"], ...Object.entries(environmentLabels)]);
  const conditions = el("textarea");
  conditions.rows = 2;
  conditions.placeholder = "每行一项，按原样匹配";
  const partial = checkbox();
  const routes = Object.entries(routeLabels).map(([route, label]) => {
    const limit = numberField(1, 100, "20");
    const maxBytes = numberField(0, 32000, "", "随总预算");
    const limits = el("fieldset", "context-route-limit", el("legend", "", label),
      field("候选项", limit), field("预算（UTF-8 字节）", maxBytes));
    return { route, label, enabled: checkbox(route !== "session"), limit, maxBytes, limits };
  });
  const knowledge = routes.find(({ route }) => route === "knowledge")!.enabled;
  const memory = routes.find(({ route }) => route === "memory")!.enabled;
  const learning = routes.find(({ route }) => route === "learning")!.enabled;
  const libraryStatus = el("div", "muted context-library-status");
  let libraryState: "idle" | "loading" | "ready" | "failed" = "idle";
  const retryLibrary = button("重试加载知识库", loadLibraries, "link");
  retryLibrary.hidden = true;

  async function loadLibraries() {
    libraryState = "loading";
    library.disabled = true;
    retryLibrary.hidden = true;
    libraryStatus.textContent = "正在加载知识库…";
    libraryStatus.setAttribute("role", "status");
    try {
      const bases = await readKnowledgeBases("/v1", ctx.signal);
      if (ctx.signal.aborted) return;
      bases.sort((a, b) => a.name.localeCompare(b.name, "zh-CN"));
      for (const base of bases) {
        const option = el("option", "", base.name);
        option.value = base.knowledge_base_id;
        library.append(option);
      }
      libraryState = "ready";
      libraryStatus.replaceChildren();
    } catch (error) {
      if (ctx.signal.aborted) return;
      libraryState = "failed";
      retryLibrary.hidden = !knowledge.checked;
      message(libraryStatus, error);
    } finally {
      library.disabled = !knowledge.checked || libraryState !== "ready";
    }
  }

  const libraryField = el("div", "context-library", field("知识库", library), libraryStatus, retryLibrary);
  const environmentField = field("知识适用环境", environment);
  const dateField = field("记忆业务日期（UTC）", asOf);
  const conditionsField = field("经验适用条件", conditions);
  const partialField = el("label", "checkline", partial, "向量不可用时允许使用关键词检索");
  const settings = el("details", "query-disclosure", el("summary", "", "高级条件与预算"),
    el("div", "query-disclosure-body",
      el("div", "form-grid", libraryField, environmentField, dateField, field("总预算（UTF-8 字节）", budget)),
      conditionsField, partialField,
      el("fieldset", "context-route-limits", el("legend", "", "各来源上限"), ...routes.map(({ limits }) => limits)),
    ));
  settings.addEventListener("toggle", syncControls);

  function syncControls() {
    for (const route of routes) route.limits.hidden = route.limits.disabled = !route.enabled.checked;
    libraryField.hidden = environmentField.hidden = environment.disabled = !knowledge.checked;
    dateField.hidden = asOf.disabled = !memory.checked;
    conditionsField.hidden = conditions.disabled = !learning.checked;
    partialField.hidden = mode.value === "keyword";
    partial.disabled = mode.value === "keyword";
    library.disabled = !knowledge.checked || libraryState !== "ready";
    retryLibrary.hidden = !knowledge.checked || libraryState !== "failed";
    if (settings.open && knowledge.checked && libraryState === "idle") void loadLibraries();
  }

  const result = el("div", "context-results");
  const status = el("p", "muted context-status");
  status.setAttribute("role", "status");
  const run = submit("预览上下文");
  const cancel = button("取消预览", () => reset("预览已取消。"));
  cancel.disabled = true;
  let currentRequest: AbortController | undefined;

  function reset(text = "") {
    currentRequest?.abort();
    currentRequest = undefined;
    run.disabled = false;
    cancel.disabled = true;
    result.replaceChildren();
    status.classList.remove("error");
    status.textContent = text;
  }

  function validationError(text: string, control?: HTMLElement) {
    status.classList.add("error");
    status.textContent = text;
    control?.focus();
  }

  const request = form(async () => {
    reset();
    const value = query.value.trim();
    const selected = routes.filter(({ enabled }) => enabled.checked);
    const date = memory.checked && asOf.value ? asOf.valueAsNumber : undefined;
    const env = knowledge.checked ? environment.value : "";
    const learningContext = learning.checked ? conditions.value.split("\n").filter(line => line.trim()) : [];
    if (!value || utf8.encode(value).length > 4000 || value.includes("\0")) {
      validationError("请输入查询内容，最多 4,000 个 UTF-8 字节。", query);
      return;
    }
    if (!selected.length) {
      validationError("请至少选择一种来源。", routes[0]?.enabled);
      return;
    }
    if (env && date !== undefined) {
      settings.open = true;
      validationError("知识适用环境与记忆业务日期不能同时筛选。请清空其中一项。", environment);
      return;
    }
    if (learningContext.length > 32 || learningContext.some(line => utf8.encode(line).length > 256 || line.includes("\0"))) {
      settings.open = true;
      validationError("经验适用条件最多 32 项，每项最多 256 个 UTF-8 字节。", conditions);
      return;
    }
    const activeRequest = currentRequest = new AbortController();
    const signal = AbortSignal.any([ctx.signal, activeRequest.signal]);
    const totalBudget = Number(budget.value);
    run.disabled = true;
    cancel.disabled = false;
    status.textContent = "正在准备上下文…";
    try {
      const bundle = await api.post<Bundle>("/v1/context", {
        query: value,
        mode: mode.value,
        allow_partial: mode.value !== "keyword" && partial.checked || undefined,
        budget: totalBudget,
        routes: selected.map(({ route, limit, maxBytes }) => ({
          route, limit: Number(limit.value || "20"), max_bytes: maxBytes.value ? Number(maxBytes.value) : totalBudget,
        })),
        knowledge_base_id: knowledge.checked && library.value || undefined,
        applicability_labels: env ? { environment: [env] } : undefined,
        as_of_ms: date,
        applicability_context: learningContext.length ? learningContext : undefined,
      }, signal);
      if (signal.aborted) return;
      result.replaceChildren(...renderBundle(bundle, { ...ctx, signal }));
      status.textContent = `预览完成，保留 ${bundle.items.length} 项上下文。`;
    } catch (failure) {
      if (signal.aborted) return;
      status.textContent = "";
      const feedback = el("div");
      message(feedback, failure);
      result.replaceChildren(feedback);
    } finally {
      if (currentRequest === activeRequest) {
        run.disabled = false;
        cancel.disabled = true;
      }
    }
  }, el("div", "context-query", field("任务与查询", query), field("检索方式", mode)),
    el("fieldset", "context-sources", el("legend", "", "检索来源"),
      ...routes.map(({ label, enabled }) => el("label", "checkline", enabled, label))),
    settings,
    el("div", "actions", run, cancel),
    status,
  );
  function changed() {
    syncControls();
    if (currentRequest || result.childElementCount) reset("条件已更改，请重新预览。");
    else if (status.classList.contains("error")) reset();
  }
  request.addEventListener("input", changed);
  request.addEventListener("change", changed);
  request.addEventListener("invalid", (event) => {
    if (event.target instanceof HTMLElement && settings.contains(event.target)) settings.open = true;
  }, true);
  syncControls();
  root.append(heading("上下文工作台", "选择来源并预览召回结果，检查保留的证据和记忆冲突。"),
    panel("准备上下文", request), result);
}
