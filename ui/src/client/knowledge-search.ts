import { api } from "./api.js";
import { badge, button, el, empty, field, form, input, message, panel, select, short, submit, type ViewContext } from "./components.js";
import type { knowledgeBaseControls } from "./knowledge-bases.js";
import { renderGraphRelation, renderWikiClaim, type GraphRelation, type WikiClaim } from "./knowledge-derived.js";
import { describeApplicability, environmentLabels, hasApplicabilityLabels } from "./knowledge-review.js";
import { sourcePreview, sourcePreviewTarget } from "./source.js";
import type { ApplicabilityLabels, Bundle } from "./types.js";

const modes: [string, string][] = [["keyword", "关键词"], ["hybrid", "混合"], ["vector", "向量"]];
const budget = 32_000;
const views = {
  original: { name: "原文检索", label: "搜索内容", hint: "例如：生产环境发布要求", action: "检索" },
  wiki: { name: "Wiki", label: "主题名称", hint: "按主题名称开头筛选", action: "查找主题" },
  graph: { name: "图谱", label: "实体名称", hint: "例如：发布服务", action: "查找关系" },
} as const;
type View = keyof typeof views;

export function knowledgeSearch(
  ctx: ViewContext,
  base: string,
  libraries: Pick<ReturnType<typeof knowledgeBaseControls>, "root" | "scope">,
) {
  let active: View = "original";
  const query = input(views.original.hint, "", "search");
  const queryLabel = el("span", "", views.original.label);
  query.required = true;
  const mode = select(modes);
  const modeField = field("检索方式", mode);
  const environment = select([["", "不限"], ...Object.entries(environmentLabels)]);
  const environmentHelp = el("p", "muted", "按知识版本经审核的环境标签筛选。");
  environmentHelp.id = "knowledge-environment-help";
  environment.setAttribute("aria-describedby", environmentHelp.id);
  const feedback = el("p", "muted");
  feedback.setAttribute("role", "status");
  const topicList = el("div", "actions knowledge-topic-list");
  topicList.setAttribute("role", "group");
  topicList.setAttribute("aria-label", "Wiki 主题");
  const results = el("div", "knowledge-search-results");
  const searchButton = submit(views.original.action);
  const chooseLibrary = el("p", "muted", "请选择一个知识库。");
  chooseLibrary.hidden = true;
  let request: AbortController | undefined;
  let topicRequest: AbortController | undefined;

  const choices = (Object.keys(views) as View[]).map(view => {
    const control = button(views[view].name, () => activate(view));
    control.setAttribute("aria-pressed", String(view === active));
    return { control, view };
  });
  const navigation = el("div", "actions knowledge-view-controls", ...choices.map(({ control }) => control));
  navigation.setAttribute("role", "group");
  navigation.setAttribute("aria-label", "知识视图");

  function activate(view: View) {
    if (active === view) return;
    active = view;
    const { label, hint, action } = views[view];
    for (const { control, view: key } of choices) control.setAttribute("aria-pressed", String(view === key));
    queryLabel.textContent = label;
    query.placeholder = hint;
    query.value = "";
    query.required = view !== "wiki";
    searchButton.textContent = action;
    modeField.hidden = view !== "original";
    refreshScope();
  }

  function clear() {
    request?.abort();
    topicRequest?.abort();
    feedback.textContent = "";
    topicList.replaceChildren();
    results.replaceChildren();
  }

  function refreshScope() {
    clear();
    const scoped = active === "original" || Boolean(libraries.scope().id);
    chooseLibrary.hidden = scoped;
    searchButton.disabled = query.disabled = !scoped;
    if (scoped && active === "wiki") void run();
  }

  async function openTopic(
    control: HTMLButtonElement,
    path: string,
    topic: string,
    labels: ApplicabilityLabels | undefined,
    listSignal: AbortSignal,
  ) {
    topicRequest?.abort();
    topicRequest = new AbortController();
    const signal = AbortSignal.any([listSignal, topicRequest.signal]);
    for (const peer of topicList.querySelectorAll("button")) peer.setAttribute("aria-pressed", String(peer === control));
    results.replaceChildren();
    feedback.textContent = "正在读取 Wiki 主题…";
    try {
      const page = await api.post<{ topic: string; claims: WikiClaim[] }>(path + "/wiki/topic", {
        topic, applicability_labels: labels,
      }, signal);
      if (signal.aborted) return;
      feedback.textContent = page.topic + " · " + page.claims.length + " 条陈述";
      results.replaceChildren(
        el("h3", "", page.topic),
        ...(page.claims.length
          ? page.claims.map(claim => renderWikiClaim(claim, { ...ctx, signal }, base))
          : [empty("暂无可核验的陈述", "可重新查找主题，或返回原文检索。")]),
      );
    } catch (error) {
      if (!signal.aborted) {
        feedback.textContent = "";
        message(results, error);
      }
    }
  }

  async function run() {
    clear();
    const scope = libraries.scope();
    const view = active;
    if (view !== "original" && !scope.id) return;
    const value = query.value.trim();
    if (query.required && !value) {
      feedback.textContent = view === "graph" ? "请输入实体名称。" : "请输入要检索的内容。";
      query.focus();
      return;
    }
    if (view !== "original" && new TextEncoder().encode(value).length > 256) {
      feedback.textContent = "请输入更短的主题或实体名称。";
      query.focus();
      return;
    }
    request = new AbortController();
    const signal = AbortSignal.any([ctx.signal, request.signal]);
    const labels = environment.value ? { environment: [environment.value] } : undefined;
    const path = base + "/knowledge-bases/" + encodeURIComponent(scope.id);
    try {
      if (view === "wiki") {
        feedback.textContent = "正在查找 Wiki 主题…";
        const { topics } = await api.post<{ topics: string[] }>(path + "/wiki/topics", {
          prefix: value, applicability_labels: labels,
        }, signal);
        if (signal.aborted) return;
        feedback.textContent = scope.name + " · " + topics.length + " 个可浏览主题";
        for (const topic of topics) {
          const control = button(topic, () => openTopic(control, path, topic, labels, signal));
          control.setAttribute("aria-pressed", "false");
          topicList.append(control);
        }
        if (!topics.length) results.append(empty("暂无符合条件的 Wiki 主题",
          "构建完成后会显示可核验的主题。也可以调整主题名称或适用环境。"));
      } else if (view === "graph") {
        feedback.textContent = "正在查找一跳关系…";
        const { relations } = await api.post<{ relations: GraphRelation[] }>(path + "/graph/one-hop", {
          query: value, applicability_labels: labels,
        }, signal);
        if (signal.aborted) return;
        feedback.textContent = scope.name + " · " + relations.length + " 条一跳关系";
        const explore = (name: string) => {
          query.value = name;
          query.focus();
          void run();
        };
        results.replaceChildren(...relations.map(relation => renderGraphRelation(relation, { ...ctx, signal }, base, explore)));
        if (!relations.length) results.append(empty("暂无可核验的一跳关系",
          "图谱显示已发布文档中的关系声明。可以调整实体名称或适用环境后重试。"));
      } else {
        feedback.textContent = "正在检索知识…";
        const bundle = await api.post<Bundle>(base === "/v1" ? "/v1/context" : base + "/knowledge-search", {
          query: value,
          mode: mode.value,
          budget,
          routes: [{ route: "knowledge", limit: 20, max_bytes: budget }],
          knowledge_base_id: scope.id || undefined,
          applicability_labels: labels,
        }, signal);
        if (signal.aborted) return;
        const omitted = bundle.routes.find(({ route }) => route === "knowledge")?.omitted_for_budget ?? 0;
        const hits = originalHits(bundle, { ...ctx, signal }, base);
        const effectiveMode = modes.find(([id]) => id === bundle.effective_mode)?.[1] ?? bundle.effective_mode;
        feedback.textContent = scope.name + " · " + hits.length + " 条片段 · " + effectiveMode +
          (omitted ? " · " + omitted + " 条因预算省略" : "");
        results.replaceChildren(...bundle.warnings.map(warning => el("p", "notice", warning)), ...hits);
        if (!hits.length) results.append(empty(
          omitted ? "匹配片段超出显示预算" : "未找到匹配的知识",
          "可以调整关键词、适用环境或知识库后重试。",
        ));
      }
    } catch (error) {
      if (!signal.aborted) {
        feedback.textContent = "";
        message(results, error);
      }
    }
  }

  const search = form(run, el("label", "field", queryLabel, query),
    el("div", "form-grid", modeField, field("适用环境", environment)),
    environmentHelp, searchButton);
  query.addEventListener("input", clear);
  mode.addEventListener("change", clear);
  environment.addEventListener("change", refreshScope);
  return { root: panel("检索知识", libraries.root, navigation, chooseLibrary, search, feedback, topicList, results), refreshScope };
}

function originalHits(bundle: Bundle, ctx: ViewContext, base: string) {
  return bundle.items.flatMap(item => {
    const ref = item.provenance;
    const { asset_id: id, asset_version: version, source_event_id: event, locator = {} } = ref;
    if (item.route !== "knowledge" || ref.type !== "asset_chunk" || !id ||
      typeof version !== "number" || !Number.isInteger(version) || version < 1) return [];
    const preview = event ? sourcePreviewTarget() : undefined;
    return [el("article", "knowledge-search-hit",
      el("div", "actions", el("h3", "", item.title || short(id)), badge("v" + version)),
      hasApplicabilityLabels(item.applicability_labels)
        ? el("p", "muted", describeApplicability(item.applicability_labels)) : null,
      el("pre", "asset-prose", item.content),
      el("div", "actions",
        button("查看版本 v" + version, () => ctx.navigate("asset", id, version), "link"),
        preview && event ? button("核验原始引用", () =>
          sourcePreview(preview, event, locator, ctx, item.content, base)) : null,
      ),
      preview?.root,
    )];
  });
}
