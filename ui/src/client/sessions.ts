import { api } from "./api.js";
import { button, date, el, empty, heading, message, type ViewContext } from "./components.js";

interface SessionTurnsPage {
  turns: { sequence: number; created_at: number; question: string; answer: string }[];
  next_after: number | null;
}

export async function sessionsPage(root: HTMLElement, ctx: ViewContext) {
  root.append(heading("会话", "查看本工作空间保存的问答。"));
  const { session_id } = await api.get<{ session_id: string }>("/v1/session", ctx.signal);
  await sessionHistory(root, "/v1/sessions/" + encodeURIComponent(session_id) + "/turns", ctx.signal);
}

export function questionAnswer(question: string, answer: string) {
  return [
    el("div", "turn-question", el("h3", "", "提问"), el("p", "plain-text", question)),
    el("div", "turn-answer", el("h3", "", "回答"), el("p", "plain-text", answer)),
  ];
}

export async function sessionHistory(root: HTMLElement, path: string, signal: AbortSignal) {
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
