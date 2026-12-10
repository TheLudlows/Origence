import { api, idempotencyKey } from "./api.js";
import { badge, button, date, el, field, form, message, select, short, submit } from "./components.js";
import { sourcePreview, sourcePreviewTarget } from "./source.js";

export interface SessionFeedbackData {
  turn_id: string;
  evidence_use?: "reported" | "unknown";
  used_evidence: {
    evidence_ref_id: string;
    reference: { kind: "chunk" | "entity" | "relation"; asset_id: string; asset_version: number };
    source_event_id: string;
    locator: Record<string, unknown>;
  }[];
  feedback: Feedback[];
}

type Target = { type: "turn" } | { type: "evidence"; evidence_ref_id: string };
type Rating = "helpful" | "unhelpful" | "neutral";
interface Feedback {
  target: Target;
  rating: Rating;
  comment?: string | null;
  created_at?: number;
}

const ratings: Record<Rating, string> = { helpful: "有帮助", unhelpful: "无帮助", neutral: "中立" };
const evidenceKinds = { chunk: "片段", entity: "实体", relation: "关系" };

export function turnFeedback(turn: SessionFeedbackData, base: string, writablePath: string | null, signal: AbortSignal) {
  const labels = new Map<string, string>();
  const references = el("ul", "turn-references");
  for (const [index, entry] of turn.used_evidence.entries()) {
    const { reference, locator, source_event_id } = entry;
    const label = `引用 ${index + 1} · ${evidenceKinds[reference.kind]} · ${short(reference.asset_id)} · v${reference.asset_version}`;
    labels.set(entry.evidence_ref_id, label);
    const preview = sourcePreviewTarget();
    references.append(el("li", "", el("div", "actions", el("span", "", label),
      button("打开引用原文", () => sourcePreview(preview, source_event_id, locator, { signal }, undefined, base), "link")),
      preview.root));
  }
  const coverage = turn.evidence_use === "unknown" ? "客户端未报告本轮使用了哪些证据。"
    : references.childElementCount ? `客户端报告了 ${references.childElementCount} 条已使用的证据。` : "客户端报告本轮未使用证据。";
  const entries = el("ul", "turn-feedback-list");
  const header = el("summary", "", "本轮证据与反馈");
  const count = badge(`${turn.feedback.length} 条反馈`);
  header.append(" ", count);
  const noFeedback = el("p", "muted", "暂无反馈。");
  const view = el("details", "turn-feedback", header, el("p", "muted", coverage),
    labels.size ? references : null, entries, noFeedback);
  function append(feedback: Feedback) {
    const target = feedback.target.type === "turn" ? "整轮回答"
      : labels.get(feedback.target.evidence_ref_id) ?? `引用 ${short(feedback.target.evidence_ref_id)}`;
    let timestamp: HTMLTimeElement | undefined;
    if (feedback.created_at !== undefined) {
      timestamp = el("time", "", date(feedback.created_at));
      timestamp.dateTime = new Date(feedback.created_at).toISOString();
    }
    entries.append(el("li", "",
      el("div", "actions", badge(ratings[feedback.rating]), el("span", "muted", target), timestamp),
      feedback.comment ? el("p", "plain-text", feedback.comment) : null,
    ));
    count.textContent = `${entries.childElementCount} 条反馈`;
    noFeedback.hidden = true;
  }
  for (const feedback of turn.feedback) append(feedback);
  if (!writablePath) return view;

  const target = select([["", "整轮回答"], ...labels]);
  const rating = select([["", "请选择"], ...Object.entries(ratings)]);
  rating.required = true;
  const comment = el("textarea");
  comment.rows = 2;
  const send = submit("记录反馈");
  const status = el("div", "muted");
  status.setAttribute("role", "status");
  const controls = el("fieldset", "turn-feedback-fields", el("legend", "", "填写反馈"),
    el("div", "form-grid", field("反馈对象", target), field("是否有帮助", rating)),
    field("备注（选填）", comment), send,
  );
  let keyFor = idempotencyKey();
  const write = form(async () => {
    if (controls.disabled || signal.aborted || !Object.hasOwn(ratings, rating.value)) return;
    status.setAttribute("role", "status");
    if (new TextEncoder().encode(comment.value).length > 4096) {
      status.textContent = "备注最多 4,096 个 UTF-8 字节。";
      comment.focus();
      return;
    }
    const payload = {
      target: target.value ? { type: "evidence", evidence_ref_id: target.value } as const : { type: "turn" } as const,
      rating: rating.value as Rating,
      comment: comment.value.trim() ? comment.value : undefined,
    };
    const id = keyFor(payload);
    controls.disabled = true;
    status.textContent = "正在记录反馈…";
    try {
      await api.post(writablePath, { ...payload, feedback_id: id }, signal, id);
      if (signal.aborted) return;
      append(payload);
      write.reset();
      keyFor = idempotencyKey();
      status.textContent = "反馈已记录。";
    } catch (error) {
      if (!signal.aborted) message(status, error);
    } finally {
      controls.disabled = false;
    }
  }, controls, status);
  view.append(write);
  return view;
}
