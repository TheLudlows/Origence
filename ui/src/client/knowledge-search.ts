import { api } from "./api.js";
import { badge, button, el, empty, field, form, input, message, panel, select, short, submit, type ViewContext } from "./components.js";
import type { knowledgeBaseControls } from "./knowledge-bases.js";
import { describeApplicability, environmentLabels, hasApplicabilityLabels } from "./knowledge-review.js";
import { sourcePreview, sourcePreviewTarget } from "./source.js";
import type { Bundle } from "./types.js";
import { wikiTopic } from "./wiki.js";

const modes: [string, string][] = [["keyword", "关键词"], ["hybrid", "混合"], ["vector", "向量"]];
const budget = 32_000;

export function knowledgeSearch(
  ctx: ViewContext,
  base: string,
  libraries: Pick<ReturnType<typeof knowledgeBaseControls>, "root" | "scope">,
) {
  const query = input("例如：生产环境发布要求", "", "search");
  query.required = true;
  const mode = select(modes);
  const environment = select([["", "不限"], ...Object.entries(environmentLabels)]);
  const feedback = el("p", "muted");
  feedback.setAttribute("role", "status");
  const results = el("div", "knowledge-search-results");
  let request: AbortController | undefined;
  const wiki = base === "/v1" ? wikiTopic(ctx, libraries.scope) : null;

  function clearSearch() {
    request?.abort();
    feedback.textContent = "";
    results.replaceChildren();
  }

  const search = form(async () => {
    clearSearch();
    const value = query.value.trim();
    if (!value) {
      feedback.textContent = "请输入要检索的内容。";
      query.focus();
      return;
    }
    request = new AbortController();
    const signal = AbortSignal.any([ctx.signal, request.signal]);
    const scope = libraries.scope();
    const selectedEnvironment = environment.value;
    feedback.textContent = "正在检索知识…";
    try {
      const bundle = await api.post<Bundle>(base === "/v1" ? "/v1/context" : `${base}/knowledge-search`, {
        query: value,
        mode: mode.value,
        budget,
        routes: [{ route: "knowledge", limit: 20, max_bytes: budget }],
        knowledge_base_id: scope.id || undefined,
        applicability_labels: selectedEnvironment ? { environment: [selectedEnvironment] } : undefined,
      }, signal);
      if (signal.aborted) return;
      const omitted = bundle.routes.find(({ route }) => route === "knowledge")?.omitted_for_budget ?? 0;
      const hits = bundle.items.flatMap(item => {
        const ref = item.provenance;
        const { asset_id: id, asset_version: version, source_event_id: event, locator = {} } = ref;
        if (item.route !== "knowledge" || ref.type !== "asset_chunk" || !id ||
          typeof version !== "number" || !Number.isInteger(version) || version < 1) return [];
        const preview = event ? sourcePreviewTarget() : undefined;
        return [el("article", "knowledge-search-hit",
          el("div", "actions", el("h3", "", item.title || short(id)), badge(`v${version}`)),
          hasApplicabilityLabels(item.applicability_labels)
            ? el("p", "muted", describeApplicability(item.applicability_labels)) : null,
          el("pre", "asset-prose", item.content),
          el("div", "actions",
            button(`查看版本 v${version}`, () => ctx.navigate("asset", id, version), "link"),
            preview && event ? button("核验原始引用", () =>
              sourcePreview(preview, event, locator, { ...ctx, signal }, item.content, base)) : null,
          ),
          preview?.root,
        )];
      });
      const effectiveMode = modes.find(([id]) => id === bundle.effective_mode)?.[1] ?? bundle.effective_mode;
      feedback.textContent = `${scope.name} · ${hits.length} 条片段 · ${effectiveMode}${omitted ? ` · ${omitted} 条因预算省略` : ""}`;
      results.replaceChildren(
        ...bundle.warnings.map(warning => el("p", "notice", warning)),
        ...hits,
      );
      if (!hits.length) results.append(empty(
        omitted ? "匹配片段超出显示预算" : "未找到匹配的知识",
        "可以调整关键词、适用环境或知识库后重试。",
      ));
    } catch (error) {
      if (!signal.aborted) {
        feedback.textContent = "";
        message(results, error);
      }
    }
  }, field("搜索内容", query), el("div", "form-grid", field("检索方式", mode), field("适用环境", environment)),
  submit("检索"));
  query.addEventListener("input", clearSearch);
  for (const control of [mode, environment]) control.addEventListener("change", clearSearch);
  return {
    root: panel("检索知识", libraries.root, search, feedback, results, wiki?.root),
    clear() {
      clearSearch();
      wiki?.clear();
    },
  };
}
