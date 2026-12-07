import { api, ApiError } from "./api.js";
import { button, cursor, el, empty, field, input, message, select, short } from "./components.js";
import type { Asset, Page } from "./types.js";

export function memoryTitle(asset: Asset) {
  if (asset.normalization_status === "unnormalized" && asset.title === "Unnormalized evidence")
    return Array.from(asset.content?.trim().split(/\r?\n/, 1)[0] || "独立证据").slice(0, 80).join("");
  return asset.title || "未命名记忆";
}

export function memoryCatalog(base: string, lifetime: AbortSignal, open: (asset: Asset) => void,
  filter?: { form: HTMLElement; value: () => string }) {
  const query = input("输入标题、正文或主体", "", "search");
  const type = select([["", "全部"], ["evidence", "独立证据"], ["identity", "有明确身份"]]);
  const count = el("p", "muted");
  count.setAttribute("role", "status");
  const list = el("div", "memory-list");
  const error = el("div");
  let items: Asset[] = [];
  let after: string | null = null;
  let request: AbortController | undefined;

  function render() {
    const words = query.value.trim().toLocaleLowerCase().split(/\s+/).filter(Boolean);
    const matches = items.filter(a => {
      if (type.value === "evidence" && a.normalization_status !== "unnormalized") return false;
      if (type.value === "identity" && !a.identity) return false;
      const text = [memoryTitle(a), a.content, a.identity?.subject.stable_id, a.identity?.predicate]
        .join(" ").toLocaleLowerCase();
      return words.every(word => text.includes(word));
    });
    count.textContent = `已加载 ${items.length} 条 · 匹配 ${matches.length} 条`;
    list.replaceChildren(...matches.map(asset => {
      const title = memoryTitle(asset);
      const excerpt = asset.content?.trim() || "";
      const context = Object.entries(asset.identity?.context ?? {}).map(([key, value]) => `${key}=${value}`);
      const meta = [asset.normalization_status === "unnormalized" ? "独立证据" : `版本 v${asset.version}`,
        base.startsWith("/admin/") && asset.owner_logical_key_id ? `所属 Key ${short(asset.owner_logical_key_id)}` : null,
        asset.semantic_status === "conflict" ? "冲突证据" : asset.semantic_status,
        asset.identity?.subject.stable_id, asset.identity?.predicate, ...context].filter(Boolean).join(" · ");
      return el("article", "memory-entry",
        el("h3", "", button(title, () => open(asset), "memory-title")),
        excerpt && excerpt !== title ? el("p", "memory-excerpt", excerpt.slice(0, 400)) : null,
        el("small", "muted", meta));
    }));
    if (!matches.length) list.append(empty(after ? "本批暂无匹配的记忆" : "没有匹配的记忆",
      after ? "加载下一页可继续查找。" : items.length ? "试试其他关键词或清除筛选。"
        : "当前范围内暂无记忆。会话归档后自动提取候选，所属 Key 确认保存后可在这里查看。只有晋升为知识才需要审核发布。"));
  }

  const more = button("加载下一页", () => load(false));
  async function load(reset: boolean) {
    request?.abort();
    request = new AbortController();
    const signal = AbortSignal.any([lifetime, request.signal]);
    if (reset) { items = []; after = null; list.replaceChildren(); }
    count.textContent = "正在读取记忆…";
    more.disabled = true;
    more.hidden = true;
    error.replaceChildren();
    try {
      const path = base + "/assets?kind=memory&limit=12" +
        (filter ? "&memory_filter=" + encodeURIComponent(filter.value()) : "");
      const page = await api.get<Page<Asset>>(cursor(path, after), signal);
      const batch: Asset[] = [];
      for (let i = 0; i < page.items.length; i += 3) {
        const details = await Promise.all(page.items.slice(i, i + 3).map(async asset => {
          try {
            const detail = await api.get<Asset>(`${base}/assets/${encodeURIComponent(asset.asset_id)}?version=${asset.version}`, signal);
            return { ...asset, ...detail };
          } catch (e) {
            if (e instanceof ApiError && [403, 404].includes(e.status)) return null;
            throw e;
          }
        }));
        for (const detail of details) if (detail) batch.push(detail);
      }
      if (signal.aborted) return;
      items.push(...batch);
      after = page.next_after;
      render();
      more.hidden = after === null;
    } catch (e) {
      if (!signal.aborted) {
        render();
        message(error, e);
        error.append(button("重试读取", () => load(reset)));
      }
    } finally {
      if (!signal.aborted) more.disabled = false;
    }
  }
  query.addEventListener("input", render);
  type.addEventListener("change", render);
  const root = el("section", "panel", el("h2", "", "记忆目录"),
    el("div", "memory-filters", field("查找已加载记忆", query), field("记忆类型", type),
      button("刷新记忆", () => load(true))),
    filter ? el("details", "memory-advanced", el("summary", "", "高级筛选"), filter.form) : null,
    count, list, error, more);
  return { root, reload: () => load(true) };
}
