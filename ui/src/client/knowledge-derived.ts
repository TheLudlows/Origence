import { badge, button, el, type ViewContext } from "./components.js";
import { describeApplicability, hasApplicabilityLabels } from "./knowledge-review.js";
import { sourcePreview, sourcePreviewTarget } from "./source.js";
import type { ApplicabilityLabels } from "./types.js";

interface CitationProof {
  asset_id: string;
  version: number;
  source_event_id: string;
  locator: Record<string, unknown>;
  start: number;
  end: number;
}
type Citation = [CitationProof, string];

export interface WikiClaim {
  statement: string;
  applicability_labels: ApplicabilityLabels;
  sources: Citation[];
}

export interface GraphRelation {
  edge: {
    from: { name: string };
    predicate: string;
    to: { name: string };
  };
  sources: Citation[];
}

function citation([proof, quote]: Citation, ctx: ViewContext, base: string) {
  // A derived citation is a subrange of the pinned chunk. Keep the parser's
  // byte basis (including PDF page-local offsets) when locating the excerpt.
  const { byte_start: begin, byte_end: end, parser } = proof.locator;
  const page = proof.locator.page ?? proof.locator.page_number;
  const locator = (parser === "source-ranges-v1" || page) &&
      typeof begin === "number" && typeof end === "number" &&
      proof.start >= 0 && proof.end >= proof.start && begin + proof.end <= end
    ? { ...proof.locator, byte_start: begin + proof.start, byte_end: begin + proof.end }
    : proof.locator;
  const preview = sourcePreviewTarget();
  return el("li", "knowledge-citation",
    el("div", "actions", badge((page ? "PDF 第 " + String(page) + " 页 · " : "") + "v" + proof.version)),
    el("blockquote", "asset-prose", quote),
    el("div", "actions",
      button("查看版本 v" + proof.version, () => ctx.navigate("asset", proof.asset_id, proof.version), "link"),
      button("核验原始引用", () => sourcePreview(preview, proof.source_event_id, locator, ctx, quote, base)),
    ),
    preview.root,
  );
}

export function renderWikiClaim(claim: WikiClaim, ctx: ViewContext, base: string) {
  return el("article", "knowledge-search-hit",
    el("p", "knowledge-claim", claim.statement),
    hasApplicabilityLabels(claim.applicability_labels)
      ? el("p", "muted", describeApplicability(claim.applicability_labels)) : null,
    el("ul", "knowledge-citations", ...claim.sources.map(source => citation(source, ctx, base))),
  );
}

export function renderGraphRelation(
  relation: GraphRelation,
  ctx: ViewContext,
  base: string,
  explore: (name: string) => void,
) {
  const { from, predicate, to } = relation.edge;
  const node = (name: string) => {
    const control = button(name, () => explore(name), "knowledge-graph-node");
    control.setAttribute("aria-label", "探索实体 " + name);
    return control;
  };
  const arrow = el("span", "", " →");
  arrow.setAttribute("role", "img");
  arrow.setAttribute("aria-label", "指向");
  return el("article", "knowledge-search-hit",
    el("div", "knowledge-graph-edge",
      node(from.name),
      el("span", "knowledge-graph-predicate", predicate, arrow),
      node(to.name),
    ),
    el("ul", "knowledge-citations", ...relation.sources.map(source => citation(source, ctx, base))),
  );
}
