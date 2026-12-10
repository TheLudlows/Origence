import { badge, button, code, el, short, type ViewContext } from "./components.js";
import { sourcePreview, sourcePreviewTarget } from "./source.js";
import type { Provenance } from "./types.js";

export function citation(
  ref: Provenance,
  ctx: ViewContext,
  { knowledgeQuote, label }: { knowledgeQuote?: string; label?: string } = {},
) {
  const location = el("details", "source-location", el("summary", "", "引用定位信息"), code(ref));
  if (ref.type === "global_knowledge" && typeof ref.publication_id === "string") {
    const publication = ref.publication_id;
    const title = `全局知识 · v${ref.version}`;
    return el("div", "citation",
      button(title, () => ctx.navigate("global-knowledge", publication), "link"),
      location,
    );
  }
  const textSource = ref.source_event_id ? sourcePreviewTarget() : null;
  return el(
    "div",
    "citation",
    el("div", "actions", ref.asset_id
      ? button(
          label ?? `${short(ref.asset_id)} · v${ref.asset_version ?? "?"}`,
          () => ctx.navigate("asset", ref.asset_id, ref.asset_version),
          "link",
        )
      : badge(ref.type), textSource
        ? button("核验原始引用", () =>
            sourcePreview(textSource, ref.source_event_id!, ref.locator ?? {}, ctx, knowledgeQuote),
          )
        : null),
    location,
    textSource?.root,
  );
}
