import { api } from "./api.js";
import { button, el, empty, field, form, input, message, select, submit, type ViewContext } from "./components.js";
import { describeApplicability, environmentLabels, hasApplicabilityLabels } from "./knowledge-review.js";
import { sourcePreview, sourcePreviewTarget } from "./source.js";
import type { ApplicabilityLabels } from "./types.js";

interface WikiTopic {
  claims: {
    statement: string;
    applicability_labels: ApplicabilityLabels;
    sources: [{
      asset_id: string;
      version: number;
      source_event_id: string;
      locator: Record<string, unknown>;
      start: number;
      end: number;
    }, string][];
  }[];
}

export function wikiTopic(ctx: ViewContext, library: () => { id: string; name: string }) {
  const topic = input("输入主题的精确名称", "", "search");
  topic.required = true;
  const environment = select([["", "不限"], ...Object.entries(environmentLabels)]);
  const status = el("p", "muted");
  status.setAttribute("role", "status");
  const results = el("div", "knowledge-search-results");
  let request: AbortController | undefined;

  function clear() {
    request?.abort();
    status.textContent = "";
    results.replaceChildren();
  }

  const query = form(async () => {
    clear();
    const { id, name } = library();
    const value = topic.value.trim();
    if (!id) {
      status.textContent = "请先在上方选择一个命名知识库。";
      return;
    }
    if (!value || new TextEncoder().encode(value).length > 256) {
      status.textContent = "请输入主题名，最多 256 个 UTF-8 字节。";
      topic.focus();
      return;
    }
    request = new AbortController();
    const signal = AbortSignal.any([ctx.signal, request.signal]);
    status.textContent = "正在查询 Wiki 主题…";
    try {
      const { claims } = await api.post<WikiTopic>(`/v1/knowledge-bases/${encodeURIComponent(id)}/wiki/topic`, {
        topic: value,
        applicability_labels: environment.value ? { environment: [environment.value] } : undefined,
      }, signal);
      if (signal.aborted) return;
      status.textContent = `${name} · ${claims.length} 条通过来源校验的陈述`;
      if (!claims.length) {
        results.append(empty("暂无可核验的主题陈述", "请核对主题名，或在上方检索已发布原文。"));
        return;
      }
      results.append(el("p", "muted", "以下为有当前原文支持的有限结果。"));
      for (const claim of claims) {
        const item = el("article", "knowledge-search-hit",
          el("h3", "", claim.statement),
          hasApplicabilityLabels(claim.applicability_labels)
            ? el("p", "muted", describeApplicability(claim.applicability_labels)) : null);
        for (const [proof, quote] of claim.sources) {
          const preview = sourcePreviewTarget();
          item.append(el("div", "citation",
            el("blockquote", "asset-prose wiki-quote", quote),
            el("p", "muted", `原文分块内 UTF-8 字节 ${proof.start}–${proof.end}`),
            el("div", "actions",
              button(`查看来源版本 v${proof.version}`, () => ctx.navigate("asset", proof.asset_id, proof.version), "link"),
              button("打开原文来源", () => sourcePreview(preview, proof.source_event_id, proof.locator, { signal })),
            ),
            preview.root,
          ));
        }
        results.append(item);
      }
    } catch (error) {
      if (!signal.aborted) {
        status.textContent = "";
        message(results, error);
      }
    }
  }, el("div", "form-grid", field("主题名", topic), field("主题适用环境", environment)), submit("查询主题"));

  topic.addEventListener("input", clear);
  environment.addEventListener("change", clear);
  return {
    root: el("details", "query-disclosure wiki-topic", el("summary", "", "Wiki 主题"),
      el("div", "query-disclosure-body", query, status, results)),
    clear,
  };
}
