import { api } from "./api.js";
import { badge, button, code, cursor, date, el, empty, heading, message, paged, short } from "./components.js";

interface MemoryExtraction {
  state: string;
  outcome?: string;
  result?: { memories?: { asset_id: string; content: string; job_id: string }[] };
}

interface SessionTurnsPage {
  turns: { sequence: number; created_at: number; question: string; answer: string; feedback?: unknown[]; memory_extraction?: MemoryExtraction }[];
  next_after: number | null;
}

interface SessionThread {
  session_id: string;
  thread_id: string;
  client: "codex" | "claude_code" | null;
  turn_count: number;
  last_turn_at: number;
}

const clientLabels = { codex: "Codex", claude_code: "Claude Code" };
const extractionLabels: Record<string, string> = {
  pending: "记忆提取排队中", processing: "记忆提取中", retry_wait: "记忆提取等待重试",
  failed: "记忆提取失败", cancelled: "记忆提取已取消",
};

export function sessionsPage(root: HTMLElement, base: string, signal: AbortSignal) {
  const catalog = el("div", "session-catalog", heading("会话", "回看 Agent 的提问与回答，每段对话都有迹可循。"),
    el("p", "session-note muted", "会话归档后自动整理为所属 Key 的记忆。只有晋升为知识并审核发布后，内容才会在工作区共享。"));
  const details = el("div", "session-detail");
  details.hidden = true;
  root.append(catalog, details);
  paged<SessionThread, string>(catalog, signal,
    (after) => api.get(cursor(base + "/session-threads", after), signal),
    (thread) => {
      const label = thread.client
        ? `${clientLabels[thread.client]} 会话 ${short(thread.thread_id)}`
        : `未标注客户端的归档 ${short(thread.session_id)}`;
      const row = button("", open, "catalog-row session-card");
      const arrow = el("span", "session-arrow", "↗");
      arrow.setAttribute("aria-hidden", "true");
      row.append(el("span", "session-card-top", badge(thread.client ? clientLabels[thread.client] : "归档"),
        el("span", "muted", `${thread.turn_count} 轮对话`)),
        el("span", "session-card-title", label),
        el("span", "muted thread-meta", `最近归档 · ${date(thread.last_turn_at)}`), arrow);
      return row;

      function open() {
        const view = new AbortController();
        const back = button("返回会话列表", () => {
          view.abort();
          details.replaceChildren();
          details.hidden = true;
          catalog.hidden = false;
          row.focus();
        });
        catalog.hidden = true;
        details.hidden = false;
        details.replaceChildren(heading(label, `${thread.turn_count} 轮对话 · 最近归档 ${date(thread.last_turn_at)}`, back),
          el("p", "session-note muted", "原始问答与提取的记忆分别保留，均按 Key 隔离。记忆自动保存，无需逐条确认发布。"));
        back.focus();
        const path = `${base}/sessions/${encodeURIComponent(thread.session_id)}/threads/${encodeURIComponent(thread.thread_id)}/turns`;
        void sessionHistory(details, path, AbortSignal.any([signal, view.signal]));
      }
    },
    () => empty("暂无会话", "Agent 完成并归档问答后，会话会显示在这里。"));
}

export function questionAnswer(question: string, answer: string) {
  return [
    el("div", "turn-question", el("h3", "turn-role", "提问"), el("p", "plain-text", question)),
    el("div", "turn-answer", el("h3", "turn-role", "回答"), el("p", "plain-text", answer)),
  ];
}

function extractionView(job: MemoryExtraction) {
  const memories = job.result?.memories ?? [];
  const finished = job.state === "completed" && job.outcome === "memories_queued";
  const label = finished ? memories.length ? `${memories.length} 条私有记忆 · 提取完成` : "本轮没有提取到记忆"
    : extractionLabels[job.state] ?? "记忆提取状态";
  const view = el("details", "turn-extraction", el("summary", "", label));
  if (finished) {
    view.append(el("p", "muted", memories.length
      ? "记忆已进入自动保存队列，保存完成后可在记忆页查看。其他 Key 无法读取；共享到工作区需要另行晋升为知识。"
      : "本轮问答已归档，没有需要保存的记忆；原始问答仍然保留。"));
    if (memories.length) view.append(el("ol", "extracted-memories", ...memories.map(memory =>
      el("li", "plain-text", memory.content))));
  } else {
    view.append(el("p", "muted", "提取与问答归档独立处理；原始问答不会因提取未完成而丢失。"));
  }
  view.append(el("details", "extraction-receipt", el("summary", "", "查看提取回执"), code(job)));
  return view;
}

async function sessionHistory(root: HTMLElement, path: string, signal: AbortSignal) {
  const status = el("div", "");
  status.setAttribute("role", "status");
  const turns = el("div", "session-history");
  let after: number | null = 0;
  let busy = false;
  const more = button("加载更多", load);
  more.hidden = true;
  root.append(status, turns, more);

  async function load() {
    if (busy || after === null) return;
    busy = true;
    more.disabled = true;
    status.textContent = "正在读取对话…";
    try {
      const page = await api.get<SessionTurnsPage>(path + "?after=" + after, signal);
      if (signal.aborted) return;
      status.replaceChildren();
      after = page.next_after;
      for (const turn of page.turns) {
        const timestamp = el("time", "", date(turn.created_at));
        timestamp.dateTime = new Date(turn.created_at).toISOString();
        turns.append(el("article", "session-turn",
          el("header", "turn-header", el("h2", "", `第 ${turn.sequence} 轮`), timestamp),
          ...questionAnswer(turn.question, turn.answer),
          turn.feedback?.length ? el("details", "", el("summary", "", "反馈"), code(turn.feedback)) : null,
          turn.memory_extraction ? extractionView(turn.memory_extraction) : null,
        ));
      }
      more.hidden = after === null;
      if (!turns.childElementCount && after === null) turns.append(empty("暂无会话记录", "客户端保存的问答会显示在这里。"));
    } catch (error) {
      if (signal.aborted) return;
      message(status, error);
      status.append(button("重试读取", load));
    } finally {
      busy = false;
      more.disabled = false;
    }
  }

  await load();
}
