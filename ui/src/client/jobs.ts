import { api, idempotencyKey } from "./api.js";
import {
  badge,
  button,
  code,
  el,
  message,
  panel,
  status,
  type ViewContext,
} from "./components.js";
import type { Asset, Job, Receipt } from "./types.js";
const terminal = new Set(["completed", "failed", "cancelled", "superseded"]);

type KnowledgeJob = "publication" | "review";

export function knowledgeStage(label: string, active = true, tone = "") {
  const bar = active ? el("progress", "knowledge-progress-bar") : null;
  bar?.setAttribute("aria-label", label);
  return el("div", "knowledge-stage", badge(label, tone), bar);
}

function knowledgeJobStage(job: Job, kind: KnowledgeJob) {
  let label: string;
  switch (job.state) {
    case "pending": label = "排队中"; break;
    case "processing": label = kind === "review" ? "正在准备评审" : "正在处理文档"; break;
    case "retry_wait": label = "等待自动重试"; break;
    case "failed": label = "处理失败"; break;
    case "cancelled": label = "已取消"; break;
    case "superseded": label = "已被替代，未发布"; break;
    case "completed":
      label = job.outcome === "published"
        ? job.result?.version ? `已发布 · v${job.result.version}` : "已发布"
        : job.outcome === "review_ready" ? "评审材料已就绪" : "处理完成";
      break;
    default: label = "等待服务端状态";
  }
  return knowledgeStage(label, !terminal.has(job.state), job.state === "failed" || job.state === "superseded"
    ? "danger" : job.state === "completed" ? "good" : "");
}

export function knowledgeImports(ctx: ViewContext, base: string, onPublished: () => void) {
  const list = el("div", "knowledge-imports");
  const root = panel("知识入库进度", list);
  root.hidden = true;
  const track = (receipt: Receipt, title: string, modal: HTMLDialogElement, target: HTMLElement) => {
    const job = el("div");
    const card = el("article", "knowledge-import", el("h3", "", title), job);
    target.replaceChildren(card);
    modal.addEventListener("close", () => {
      if (ctx.signal.aborted) return;
      root.hidden = false;
      list.prepend(card);
    }, { once: true });
    return trackJob(receipt, job, ctx, base, {
      knowledge: "publication",
      onTerminal: settled => {
        if (settled.state === "completed" && settled.outcome === "published") onPublished();
      },
    });
  };
  return { root, track };
}

export async function trackJob(
  receipt: Receipt,
  target: HTMLElement,
  ctx: ViewContext,
  base = "/v1",
  options: { onTerminal?: (job: Job) => void; review?: boolean; readOnly?: boolean; knowledge?: KnowledgeJob } = {},
) {
  if (!receipt.job_id) {
    target.replaceChildren(status(receipt.state ?? "已记录"), code(receipt));
    return;
  }
  const id = receipt.job_id;
  const state = el("div");
  const feedback = el("div");
  const live = el("div");
  if (options.knowledge) {
    live.setAttribute("aria-live", "polite");
    live.append(knowledgeStage("正在读取任务状态"));
  }
  const actionKey = idempotencyKey();
  let generation: number | undefined;
  let latest: AbortController | undefined;
  let observation: Promise<Job | undefined>;
  let polling = false, changing = false;
  let presented: string | undefined;
  let notifiedTerminal: string | undefined;
  const refresh = () => {
    const read = new AbortController();
    latest?.abort();
    latest = read;
    observation = observe(read);
    return observation;
  };
  const observe = async (read: AbortController): Promise<Job | undefined> => {
    try {
      const job = await api.get<Job>(
        `${base}/jobs/${id}`,
        AbortSignal.any([ctx.signal, read.signal]),
      );
      if (ctx.signal.aborted) return;
      // A stale poll must neither repaint the status nor decide when to stop.
      if (latest !== read) return observation;
      generation = job.generation;
      feedback.replaceChildren();
      feedback.removeAttribute("role");
      const snapshot = JSON.stringify(job);
      if (presented === snapshot) return job;
      presented = snapshot;
      live.replaceChildren(options.knowledge ? knowledgeJobStage(job, options.knowledge) : status(job.state));
      state.replaceChildren(
        !options.knowledge && job.outcome ? badge(job.outcome) : "",
        job.error_code ? el("p", "error", job.error_code) : "",
      );
      const asset =
        receipt.asset_id ??
        job.result?.asset_id ??
        job.result?.memories?.[0]?.asset_id;
      const promotionPublication = receipt.draft_id && receipt.asset_id;
      if (receipt.draft_id && job.state === "completed" && job.outcome === "draft_ready")
        state.append(button("查看晋升草稿", () => ctx.navigate("memory-promotion", receipt.draft_id), "link"));
      if (asset && job.state === "completed" && (!options.knowledge || job.outcome === "published"))
        state.append(
          button("查看内容 →", () => ctx.navigate("asset", asset,
            promotionPublication || options.knowledge ? job.result?.version : undefined), "link"),
        );
      if (asset && !promotionPublication && ["failed", "cancelled", "superseded"].includes(job.state)) {
        const current = el("div");
        state.append(
          el(
            "p",
            "muted",
            "此前发布的版本可能仍可读取。",
          ),
          button("读取当前版本", async () => {
            try {
              const latest = await api.get<Asset>(`${base}/assets/${asset}`, ctx.signal);
              current.replaceChildren(
                el("p", "", `当前已发布 v${latest.version} · ${latest.title}`),
                button(
                  "查看当前版本 →",
                  () => ctx.navigate("asset", asset),
                  "link",
                ),
              );
            } catch (error) {
              message(current, error);
            }
          }),
          current,
        );
      }
      if (!options.readOnly && (job.state === "failed" || (job.state === "cancelled" && !promotionPublication && !options.review)))
        state.append(button("重试任务", () => action("retry")));
      if (!options.readOnly && !terminal.has(job.state))
        state.append(button("取消任务", () => action("cancel")));
      if (terminal.has(job.state)) {
        const outcome = JSON.stringify([job.generation, job.state]);
        if (outcome !== notifiedTerminal) {
          notifiedTerminal = outcome;
          options.onTerminal?.(job);
        }
      } else notifiedTerminal = undefined;
      return job;
    } catch (error) {
      if (ctx.signal.aborted) return;
      if (latest !== read) return observation;
      message(feedback, error);
      if (options.knowledge) feedback.append(el("p", "muted", "暂时无法确认任务状态。可刷新状态继续查看。"));
    }
  };
  const poll = async (observed?: Job) => {
    if (polling) return;
    polling = true;
    try {
      for (let attempts = 0; attempts < 80 && !ctx.signal.aborted; attempts++) {
        const job = observed ?? await refresh();
        if (!job || ctx.signal.aborted) return;
        if (terminal.has(job.state)) return;
        observed = undefined;
        await new Promise<void>((resolve) => {
          const done = () => {
            clearTimeout(timer);
            ctx.signal.removeEventListener("abort", done);
            resolve();
          };
          const timer = setTimeout(done, 1500);
          ctx.signal.addEventListener("abort", done, { once: true });
        });
      }
      if (options.knowledge && !ctx.signal.aborted)
        feedback.replaceChildren(el("p", "muted", "已暂停自动刷新。可刷新状态继续查看。"));
    } finally {
      polling = false;
    }
  };
  const action = async (name: "retry" | "cancel") => {
    if (changing || ctx.signal.aborted) return;
    changing = true;
    try {
      const key = options.review ? actionKey({ name, generation }) : crypto.randomUUID();
      await api.post(`${base}/jobs/${id}/${name}`, {}, ctx.signal, key);
      if (ctx.signal.aborted) return;
      const job = await refresh();
      // Retry starts a new generation after the original terminal state stopped polling.
      if (name === "retry" && job && !terminal.has(job.state)) void poll(job);
    } catch (error) {
      if (!ctx.signal.aborted) message(feedback, error);
    } finally {
      changing = false;
    }
  };
  target.replaceChildren(
    el("p", "muted", "任务已受理。关闭页面不会取消后台任务。"),
    el("p", "mono", id),
    live,
    state,
    feedback,
    button("刷新状态", async () => {
      const job = await refresh();
      if (job && !terminal.has(job.state)) void poll(job);
    }),
  );
  await poll();
}
