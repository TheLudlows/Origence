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

export function knowledgeBaseControls(base: string, signal: AbortSignal, onChange: () => void, onLoad?: () => void) {
  const path = `${base}/knowledge-bases`;
  const selection = select([["", "全部知识"]]);
  const feedback = el("div");
  const name = input("输入知识库名称");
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
    selection.disabled = true;
    create.disabled = true;
    feedback.replaceChildren();
    try {
      bases = await readKnowledgeBases(base, signal);
      if (signal.aborted) return;
      updateOptions(selection.value);
      onLoad?.();
    } catch (error) {
      if (!signal.aborted) {
        message(feedback, error);
        retry.hidden = false;
      }
    } finally {
      selection.disabled = false;
      create.disabled = false;
    }
  }

  const creation = form(async () => {
    if (create.disabled) return;
    create.disabled = true;
    feedback.replaceChildren();
    try {
      const payload = { name: name.value.trim() };
      if (!payload.name) throw new Error("请输入知识库名称");
      const created = await api.post<KnowledgeBase>(path, payload, signal, keyFor(payload));
      if (signal.aborted) return;
      if (!bases.some((base) => base.knowledge_base_id === created.knowledge_base_id)) bases.push(created);
      updateOptions(created.knowledge_base_id);
      name.value = "";
      keyFor = idempotencyKey();
      disclosure.open = false;
      selection.focus();
      onChange();
    } catch (error) {
      if (!signal.aborted) message(feedback, error);
    } finally {
      create.disabled = false;
    }
  }, field("新知识库名称", name), create);
  selection.addEventListener("change", onChange);
  const disclosure = el("details", "knowledge-create", el("summary", "", "＋ 新建知识库"), creation);
  const root = el("div", "knowledge-base-controls", field("知识库", selection), disclosure, retry, feedback);
  void load();
  return { root, selected: () => selection.value, choices: () => bases };
}
