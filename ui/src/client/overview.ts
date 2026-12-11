import { api } from "./api.js";
import { button, el, heading, message, panel, revealMemberKey, type ViewContext } from "./components.js";

export async function overview(root: HTMLElement, ctx: ViewContext, workspaceId: string) {
  const readiness = el("span", "stat-health", "读取中");
  readiness.title = "检查 Worker 和本地存储。模型健康需单独核对。";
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
  const destinations = [
    ["knowledge", "检索知识", "按知识库与环境查找已发布内容，核验原文和版本。"],
    ["contexts", "预览上下文", "组合检索来源，查看预算、适用条件和记忆冲突。"],
    ["sessions", "查看会话", "回读归档问答，对回答或引用记一条反馈。"],
    ["memory", "管理记忆", "查找、保存和更正记忆，核对历史版本。"],
  ];
  root.append(el("div", "overview-links", ...destinations.map(([path, title, detail]) => {
    const link = el("a", "overview-link", el("strong", "", title), el("span", "muted", detail));
    link.href = `#${path}`;
    return link;
  })));
  const result = el("div", "overview-key-result");
  const rotate = button("轮换我的 Key", async () => {
    if (rotate.disabled || !window.confirm("轮换后，旧 Key 和当前登录会话将失效。继续？")) return;
    rotate.disabled = true;
    try {
      const key = await api.request<{ token: string }>("/v1/key/rotate", { method: "POST", signal: ctx.signal });
      if (ctx.signal.aborted) return;
      revealMemberKey(result, key.token, "请保存新 Key，再用它重新登录并更新 Agent 配置。");
    } catch (error) {
      if (!ctx.signal.aborted) {
        message(result, error);
        rotate.disabled = false;
      }
    }
  });
  root.append(panel("工作区 Key", el("div", "actions", rotate), result));
  const [health] = await Promise.allSettled([api.get<{ status: string }>("/health/ready", ctx.signal)]);
  if (ctx.signal.aborted) return;
  const ready = health.status === "fulfilled" && health.value.status === "ready";
  readiness.classList.toggle("is-ready", ready);
  readiness.textContent = ready ? "就绪" : "不可用";
}
