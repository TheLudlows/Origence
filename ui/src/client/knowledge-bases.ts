import { api, idempotencyKey } from "./api.js";
import { button, cursor, el, field, form, input, message, select, submit } from "./components.js";
import type { Page } from "./types.js";

export type KnowledgeBase = { knowledge_base_id: string; name: string };

export async function readKnowledgeBases(base: string, signal: AbortSignal) {
  const items: KnowledgeBase[] = [];
  let after: string | null = null;
  do {
    const page: Page<KnowledgeBase> = await api.get(cursor(`${base}/knowledge-bases?limit=100`, after), signal);
    items.push(...page.items);
    after = page.next_after;
  } while (after);
  return items;
}

export function knowledgeBaseControls(base: string, signal: AbortSignal, upload: HTMLButtonElement, onChange: () => void) {
  const path = `${base}/knowledge-bases`;
  const selection = select([["", "全部知识"]]);
  const feedback = el("div");
  const creationFeedback = el("div");
  const modal = el("dialog", "knowledge-base-dialog");
  modal.setAttribute("aria-label", "新建知识库");
  const createButton = button("新建知识库", () => {
    creationFeedback.replaceChildren();
    modal.showModal();
    name.focus();
  });
  createButton.setAttribute("aria-haspopup", "dialog");
  signal.addEventListener("abort", () => {
    if (modal.open) modal.close();
  }, { once: true });
  const name = input("");
  name.required = true;
  name.maxLength = 256;
  const create = submit("创建知识库");
  let keyFor = idempotencyKey();
  let bases: KnowledgeBase[] = [];
  const retry = button("重新加载知识库", load);
  retry.hidden = true;

  function updateOptions(value: string) {
    bases.sort((left, right) => left.name.localeCompare(right.name, "zh-CN"));
    const options: [string, string][] = bases.map((base) => [base.knowledge_base_id, base.name]);
    selection.replaceChildren(...select([["", "全部知识"], ...options]).children);
    selection.value = value;
  }

  async function load() {
    retry.hidden = true;
    // The upload dialog takes a snapshot of the available target libraries.
    upload.disabled = true;
    selection.disabled = true;
    createButton.disabled = true;
    feedback.replaceChildren();
    try {
      bases = await readKnowledgeBases(base, signal);
      updateOptions(selection.value);
      upload.disabled = false;
    } catch (error) {
      if (!signal.aborted) {
        message(feedback, error);
        retry.hidden = false;
      }
    } finally {
      selection.disabled = false;
      createButton.disabled = false;
    }
  }

  const creation = form(async () => {
    if (create.disabled) return;
    retry.disabled = create.disabled = true;
    creationFeedback.replaceChildren();
    try {
      const payload = { name: name.value.trim() };
      const created = await api.post<KnowledgeBase>(path, payload, signal, keyFor(payload));
      if (signal.aborted) return;
      if (!bases.some((base) => base.knowledge_base_id === created.knowledge_base_id)) bases.push(created);
      updateOptions(created.knowledge_base_id);
      name.value = "";
      keyFor = idempotencyKey();
      if (modal.open) {
        modal.close();
        selection.focus();
      }
      onChange();
    } catch (error) {
      if (!signal.aborted) message(creationFeedback, error);
    } finally {
      retry.disabled = create.disabled = false;
    }
  }, field("知识库名称", name), creationFeedback,
    el("div", "actions", button("取消", () => modal.close()), create));
  modal.append(el("h2", "dialog-head", "新建知识库"), creation);
  selection.addEventListener("change", onChange);
  const root = el("div", "knowledge-base-picker", field("知识库", selection), retry, feedback, modal);
  void load();
  return {
    root, createButton, selected: () => selection.value, choices: () => bases,
    scope: () => ({ id: selection.value, name: selection.selectedOptions[0]?.textContent || "全部知识" }),
  };
}
