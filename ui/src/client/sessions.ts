import { api, idempotencyKey } from "./api.js";
import { badge, button, code, cursor, date, el, empty, heading, message, paged, short } from "./components.js";
import { markdownBody } from "./markdown-body.js";
import { turnFeedback, type SessionFeedbackData } from "./session-feedback.js";

interface MemoryExtraction {
  id?: string;
  state: string;
  outcome?: string;
  result?: { candidates?: { candidate_id: string; content: string }[] };
}

interface SessionTurnsPage {
  turns: (SessionFeedbackData & {
    sequence: number; created_at: number; question: string; answer: string; memory_extraction?: MemoryExtraction;
  })[];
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
const onlineWindowMs = 3 * 60_000;
const extractionLabels: Record<string, string> = {
  pending: "记忆提取排队中", processing: "记忆提取中", retry_wait: "记忆提取等待重试",
  failed: "记忆提取失败", cancelled: "记忆提取已取消",
};

export function sessionsPage(root: HTMLElement, base: string, signal: AbortSignal) {
  const list = el("div", "session-list");
  const catalog = el("div", "session-catalog", heading("会话", "按最近归档时间排序。在线表示该会话在近 3 分钟内同步过问答。",
    button("刷新会话", loadCatalog)), list);
  const details = el("div", "session-detail");
  details.hidden = true;
  root.append(catalog, details);
  let catalogRequest: AbortController | undefined;
  loadCatalog();

  function loadCatalog() {
    catalogRequest?.abort();
    catalogRequest = new AbortController();
    const listSignal = AbortSignal.any([signal, catalogRequest.signal]);
    list.replaceChildren();
    paged<SessionThread, string>(list, listSignal,
      (after) => api.get(cursor(base + "/session-threads", after), listSignal),
      (thread) => threadRow(thread, listSignal),
      () => empty("暂无会话", "Agent 完成并归档问答后，会话会显示在这里。"));
  }

  function threadRow(thread: SessionThread, listSignal: AbortSignal) {
    const label = thread.client
      ? `${clientLabels[thread.client]} 会话 ${short(thread.thread_id)}`
      : `未标注客户端的归档 ${short(thread.session_id)}`;
    const row = button("", open, "catalog-row session-row");
    const title = el("span", "session-row-title", label);
    const timestamp = el("time", "", date(thread.last_turn_at));
    timestamp.dateTime = new Date(thread.last_turn_at).toISOString();
    row.append(title, el("span", "muted session-row-meta", `${thread.turn_count} 轮对话 · `, timestamp));
    const age = Date.now() - thread.last_turn_at;
    if (thread.client && age >= 0 && age < onlineWindowMs) {
      const online = badge("在线", "good");
      title.append(online);
      const timer = setTimeout(() => {
        online.remove();
        listSignal.removeEventListener("abort", cancelExpiry);
      }, onlineWindowMs - age);
      const cancelExpiry = () => clearTimeout(timer);
      listSignal.addEventListener("abort", cancelExpiry, { once: true });
    }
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
      const member = base === "/v1";
      details.replaceChildren(heading(label, `${thread.turn_count} 轮对话 · 最近归档 ${date(thread.last_turn_at)}`, back));
      if (member) details.append(el("p", "session-note muted", "问答、反馈和提取候选按 Key 归档。确认候选后可保存为私有长期记忆。"));
      back.focus();
      const session = `${base}/sessions/${encodeURIComponent(thread.session_id)}`;
      const path = `${session}/threads/${encodeURIComponent(thread.thread_id)}/turns`;
      void sessionHistory(details, base, path, member ? session : null, AbortSignal.any([signal, view.signal]));
    }
  }
}

export function questionAnswer(question: string, answer: string) {
  return [
    el("div", "turn-question", el("h3", "turn-role", "提问"),
      markdownBody(question, { breaks: true }) ?? el("p", "plain-text", question)),
    el("div", "turn-answer", el("h3", "turn-role", "回答"),
      markdownBody(answer, { breaks: true }) ?? el("p", "plain-text", answer)),
  ];
}

function extractionView(job: MemoryExtraction, canConfirm: boolean, signal: AbortSignal) {
  const candidates = job.result?.candidates ?? [];
  const finished = job.state === "completed" && job.outcome === "awaiting_retain";
  const label = finished ? candidates.length ? `${candidates.length} 条记忆候选 · 提取完成` : "本轮没有提取到记忆"
    : extractionLabels[job.state] ?? "记忆提取状态";
  const view = el("details", "turn-extraction", el("summary", "", label));
  if (finished) {
    view.append(el("p", "muted", candidates.length
      ? "只有明确确认的候选才会保存。其他 Key 无法召回；共享到工作区须另行晋升为知识。"
      : "本轮问答已归档，没有提取到候选。"));
    if (candidates.length) view.append(el("ol", "extracted-memories", ...candidates.map(candidate => {
      const item = el("li", "", el("p", "plain-text", candidate.content));
      if (!canConfirm || !job.id) return item;
      const input = { archive_candidate: { job_id: job.id, candidate_id: candidate.candidate_id } };
      const key = idempotencyKey();
      const status = el("span", "muted");
      status.setAttribute("role", "status");
      const save = button("确认保存", async () => {
        save.disabled = true;
        status.textContent = "正在提交…";
        try {
          await api.post("/v1/memories/retain", input, signal, key(input));
          status.textContent = "已提交保存";
        } catch (error) {
          if (signal.aborted) return;
          status.textContent = error instanceof Error ? error.message : "提交失败";
          save.disabled = false;
        }
      });
      item.append(save, status);
      return item;
    })));
  } else {
    view.append(el("p", "muted", "提取与问答归档独立处理；原始问答不会因提取未完成而丢失。"));
  }
  view.append(el("details", "extraction-receipt", el("summary", "", "查看提取回执"), code(job)));
  return view;
}

async function sessionHistory(root: HTMLElement, base: string, path: string, memberSession: string | null, signal: AbortSignal) {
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
        const feedbackPath = memberSession && `${memberSession}/turns/${encodeURIComponent(turn.turn_id)}/feedback`;
        turns.append(el("article", "session-turn",
          el("header", "turn-header", el("h2", "", `第 ${turn.sequence} 轮`), timestamp),
          ...questionAnswer(turn.question, turn.answer),
          turnFeedback(turn, base, feedbackPath, signal),
          turn.memory_extraction ? extractionView(turn.memory_extraction, memberSession !== null, signal) : null,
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
