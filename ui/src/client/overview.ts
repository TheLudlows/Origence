import { api } from "./api.js";
import { button, el, field, heading, input, message, type ViewContext } from "./components.js";

export async function overview(root: HTMLElement, ctx: ViewContext, workspaceId: string) {
  const readiness = el("span", "stat-health", "读取中");
  root.append(
    heading(
      "工作区概览",
      el(
        "span",
        "overview-meta",
        el(
          "span",
          "overview-workspace-id",
          el("span", "", "工作区 ID"),
          el("code", "mono", workspaceId),
        ),
        el("span", "overview-service", el("span", "", "服务就绪状态"), readiness),
      ),
    ),
  );
  const result = el("div");
  const rotate = button("轮换我的 Key", async () => {
    if (rotate.disabled || !window.confirm("轮换后，旧 Key 和当前登录会话将失效。继续？")) return;
    rotate.disabled = true;
    try {
      const key = await api.request<{ token: string }>("/v1/key/rotate", { method: "POST", signal: ctx.signal });
      if (ctx.signal.aborted) return;
      const token = input("", key.token);
      token.readOnly = true;
      token.autocomplete = "off";
      token.spellcheck = false;
      result.replaceChildren(
        field("新成员 Key", token),
        el("p", "muted", "请保存新 Key，再用它重新登录并更新 Agent 配置。"),
      );
      token.focus();
      token.select();
    } catch (error) {
      if (!ctx.signal.aborted) {
        message(result, error);
        rotate.disabled = false;
      }
    }
  });
  root.append(rotate, result);
  const [health] = await Promise.allSettled([api.get<{ status: string }>("/health/ready", ctx.signal)]);
  if (ctx.signal.aborted) return;
  const ready = health.status === "fulfilled" && health.value.status === "ready";
  readiness.classList.toggle("is-ready", ready);
  readiness.textContent = ready ? "就绪" : "不可用";
  root.append(el("p", "muted overview-note",
    "服务就绪检查 Worker 与本地存储，模型健康需单独核对。",
  ));
}
