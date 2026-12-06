import { api } from "./api.js";
import { badge, button, cursor, el, empty, field, input, message, short } from "./components.js";
import type { KnowledgeBase } from "./knowledge-bases.js";
import type { Asset, Page } from "./types.js";

// Shared by member and administrator views; each caller supplies its authorized scope.
export function knowledgeCatalog(base: string, lifetime: AbortSignal, open: (asset: Asset) => void,
  libraries: { selected: () => string; choices: () => KnowledgeBase[] }) {
  const query = input("输入文档标题", "", "search");
  const count = el("p", "muted");
  count.setAttribute("role", "status");
  const list = el("div", "knowledge-list");
  const feedback = el("div");
  let items: Asset[] = [];
  let after: string | null = null;
  let request: AbortController | undefined;
  let loading = false;
  let readFailed = false;

  function render() {
    const words = query.value.trim().toLocaleLowerCase().split(/\s+/).filter(Boolean);
    const matches = items.filter(asset => words.every(word => asset.title.toLocaleLowerCase().includes(word)));
    count.textContent = loading ? "正在读取知识…" : readFailed && !items.length ? "读取失败，请重试"
      : `已加载 ${items.length} 篇 · 当前显示 ${matches.length} 篇`;
    list.replaceChildren(...matches.map(asset => {
      const library = libraries.choices().find(item => item.knowledge_base_id === asset.knowledge_base_id);
      const mark = el("span", "knowledge-document-mark", "文");
      mark.setAttribute("aria-hidden", "true");
      const read = button(asset.title || "未命名文档", () => open(asset), "knowledge-title");
      return el("article", "knowledge-entry", mark,
        el("div", "knowledge-document",
          el("h3", "", read),
          el("div", "knowledge-meta",
            el("span", "", library?.name || (asset.knowledge_base_id ? `知识库 ${short(asset.knowledge_base_id)}` : "未分库")),
            el("span", "", `版本 v${asset.version}`))),
        badge("已发布", "good"));
    }));
    if (!matches.length && !loading && !readFailed) list.append(empty(
      items.length || after ? "没有匹配的文档" : "这里还没有已发布知识",
      items.length ? "试试其他标题关键词，或清除筛选。" : after ? "加载更多文档后继续查找。"
        : "新建或上传 Text、Markdown、PDF 文档；完成入库与所需评审后，会显示在这里。"));
    clear.hidden = !query.value;
  }

  const clear = button("清除筛选", () => { query.value = ""; render(); query.focus(); }, "link");
  clear.hidden = true;
  const refresh = button("刷新", () => load(true));
  const more = button("加载更多文档", () => load(false));
  more.hidden = true;
  async function load(reset: boolean) {
    request?.abort();
    request = new AbortController();
    const signal = AbortSignal.any([lifetime, request.signal]);
    if (reset) { items = []; after = null; }
    loading = true;
    readFailed = false;
    list.setAttribute("aria-busy", "true");
    more.disabled = true;
    more.hidden = true;
    refresh.disabled = true;
    feedback.replaceChildren();
    render();
    try {
      const library = libraries.selected();
      const path = `${base}/assets?kind=knowledge&limit=25${library ? "&knowledge_base_id=" + encodeURIComponent(library) : ""}`;
      const page = await api.get<Page<Asset>>(cursor(path, after), signal);
      if (signal.aborted) return;
      items.push(...page.items);
      after = page.next_after;
    } catch (error) {
      if (!signal.aborted) {
        readFailed = true;
        message(feedback, error);
        feedback.append(button("重试读取", () => load(reset)));
      }
    } finally {
      if (!signal.aborted) {
        loading = false;
        list.setAttribute("aria-busy", "false");
        more.disabled = false;
        more.hidden = after === null;
        refresh.disabled = false;
        render();
      }
    }
  }
  query.addEventListener("input", render);
  const root = el("section", "knowledge-catalog",
    el("div", "knowledge-toolbar", field("筛选已加载文档", query), refresh),
    el("div", "knowledge-results-meta", count, clear),
    list, feedback, el("div", "knowledge-pagination", more),
    el("p", "muted", "仅显示当前可读取、来源有效的已发布文档。筛选范围为已加载内容。"));
  return { root, reload: () => load(true), render };
}
