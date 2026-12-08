import { Marked } from "./marked-browser.js";
import createPurify from "./purify-browser.js";
import { el } from "./components.js";

function asText(text: string) {
  return text.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
}

const markdown = new Marked({
  async: false,
  gfm: true,
  renderer: {
    // Authored HTML is literal text. Images never fetch resources.
    html: ({ text }) => asText(text),
    image: ({ text }) => asText(text),
  },
});

export function markdownBody(source: string, { breaks = false } = {}): HTMLElement | null {
  try {
    const clean = createPurify(window).sanitize(markdown.parse(source, { async: false, breaks }), {
      RETURN_DOM_FRAGMENT: true,
      ALLOWED_TAGS: [
        "a", "p", "blockquote", "ul", "ol", "li", "pre", "code", "strong", "em", "del",
        "h1", "h2", "h3", "h4", "h5", "h6", "br", "hr", "table", "thead", "tbody", "tr", "th", "td",
      ],
      ALLOWED_ATTR: ["href", "title", "start"],
      ALLOW_DATA_ATTR: false,
      ALLOW_ARIA_ATTR: false,
      ALLOWED_URI_REGEXP: /^https?:\/\//i,
    });
    if (!clean) return null;
    for (const link of clean.querySelectorAll("a[href]")) {
      const href = link.getAttribute("href") ?? "";
      try {
        const url = new URL(href);
        if (!["https:", "http:"].includes(url.protocol) || url.username || url.password)
          throw new Error("Unsupported link");
        link.setAttribute("href", url.href);
        link.setAttribute("target", "_blank");
        link.setAttribute("rel", "noopener noreferrer");
      } catch {
        link.removeAttribute("href");
      }
    }
    for (const table of clean.querySelectorAll("table")) {
      const scroll = el("div", "table-scroll");
      table.replaceWith(scroll);
      scroll.append(table);
    }
    return el("div", "markdown-body", clean);
  } catch {
    // Keep the authorized source readable even if the preview cannot be built.
    return null;
  }
}
