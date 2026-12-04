import { api } from "./api.js";
import { button, code, cursor, date, el, empty, heading, message, paged, short } from "./components.js";

interface SessionTurnsPage {
  turns: { sequence: number; created_at: number; question: string; answer: string; feedback?: unknown[]; memory_extraction?: unknown }[];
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

export function sessionsPage(root: HTMLElement, base: string, signal: AbortSignal) {
  const catalog = el("div", "", heading("会话", null));
  const details = el("div");
  details.hidden = true;
  root.append(catalog, details);
  paged<SessionThread, string>(catalog, signal,
    (after) => api.get(cursor(base + "/session-threads", after), signal),
    (thread) => {
      const label = thread.client
        ? `${clientLabels[thread.client]} 会话 ${short(thread.thread_id)}`
        : `未标注客户端的归档 ${short(thread.session_id)}`;
      const row = button(label, open, "catalog-row");
      row.append(el("span", "muted thread-meta", `${thread.turn_count} 轮 · ${date(thread.last_turn_at)}`));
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
        details.replaceChildren(heading(label, null, back));
        back.focus();
        const path = `${base}/sessions/${encodeURIComponent(thread.session_id)}/threads/${encodeURIComponent(thread.thread_id)}/turns`;
        void sessionHistory(details, path, AbortSignal.any([signal, view.signal]));
      }
    },
    () => empty("暂无会话", "Agent 完成并归档问答后，会话会显示在这里。"));
}

export function questionAnswer(question: string, answer: string) {
  return [
    el("div", "turn-question", el("h3", "", "提问"), el("p", "plain-text", question)),
    el("div", "turn-answer", el("h3", "", "回答"), el("p", "plain-text", answer)),
  ];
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
    status.replaceChildren();
    try {
      const page = await api.get<SessionTurnsPage>(path + "?after=" + after, signal);
      if (signal.aborted) return;
      after = page.next_after;
      for (const turn of page.turns) {
        const timestamp = el("time", "", date(turn.created_at));
        timestamp.dateTime = new Date(turn.created_at).toISOString();
        turns.append(el("article", "session-turn",
          el("header", "turn-header", el("h2", "", `第 ${turn.sequence} 轮`), timestamp),
          ...questionAnswer(turn.question, turn.answer),
          turn.feedback?.length ? el("details", "", el("summary", "", "反馈"), code(turn.feedback)) : null,
          turn.memory_extraction ? el("details", "", el("summary", "", "记忆提取候选"), code(turn.memory_extraction)) : null,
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
