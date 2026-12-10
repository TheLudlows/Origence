import { el, field, input, select } from "./components.js";

const fileFormats: Partial<Record<string, "text" | "markdown" | "pdf">> = {
  ".txt": "text",
  ".md": "markdown",
  ".markdown": "markdown",
  ".pdf": "pdf",
};
const formatLabels = { text: "纯文本", markdown: "Markdown", pdf: "PDF" };
const unsupportedFile = "请选择 TXT、Markdown 或 PDF 文件。";

function readFileName(name: string) {
  const extension = name.lastIndexOf(".");
  const format = fileFormats[name.slice(extension).toLowerCase()];
  if (!format) return undefined;
  return { format, title: name.slice(0, extension).trim() || name };
}

export function knowledgeDocumentFields(
  content: HTMLTextAreaElement,
  options: { title?: string; format?: string; replacing?: boolean },
) {
  const title = input("", options.title);
  const format = select([["markdown", "Markdown"], ["text", "纯文本"]],
    options.format === "text" || options.format === "pdf" ? "text" : "markdown");
  const file = input("", "", "file");
  file.accept = Object.keys(fileFormats).join(",");
  const formatField = field("格式", format);
  const contentField = field(options.replacing ? "替换正文" : "正文", content);
  const fileStatus = el("p", "muted", "支持 TXT、Markdown 和 PDF");
  fileStatus.setAttribute("role", "status");
  title.required = true;
  content.required = true;
  let automaticTitle: string | undefined;

  file.addEventListener("change", () => {
    const selected = file.files?.[0];
    const detected = selected && readFileName(selected.name);
    const hasFile = !!selected;
    const unsupported = hasFile && !detected;
    file.setCustomValidity(unsupported ? unsupportedFile : "");
    fileStatus.textContent = detected ? "已识别为 " + formatLabels[detected.format]
      : unsupported ? unsupportedFile : "支持 TXT、Markdown 和 PDF";
    fileStatus.classList.toggle("error", unsupported);
    formatField.hidden = format.disabled = hasFile;
    contentField.hidden = content.disabled = hasFile;
    title.required = content.required = !hasFile;
    if (!title.value.trim() || title.value === automaticTitle) {
      automaticTitle = detected?.title;
      title.value = automaticTitle ?? "";
    }
  });

  return {
    fields: [
      field(options.replacing ? "替换原文件" : "上传文件", file),
      fileStatus,
      field("文档标题", title),
      formatField,
      contentField,
    ],
    read() {
      const selected = file.files?.[0];
      const detected = selected && readFileName(selected.name);
      if (selected && !detected) throw new Error(unsupportedFile);
      if (selected && selected.size > 10 * 1024 * 1024) throw new Error("文件不能超过 10 MiB");
      return {
        title: title.value.trim() || detected?.title || "",
        format: detected?.format ?? format.value,
        file: selected,
        text: content.value,
      };
    },
  };
}
