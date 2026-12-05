import { sessionsPage } from "./sessions.js";
import { api, ApiError } from "./api.js";
import { assetDetail, assetsPage } from "./assets.js";
import { deploymentConsole } from "./deployment.js";
import { globalKnowledgePage } from "./global-knowledge.js";
import {
  brand,
  button,
  el,
  empty,
  field,
  form,
  heading,
  input,
  message,
  panel,
  submit,
  themeToggle,
  type ViewContext,
} from "./components.js";
import { contextPage } from "./context.js";
import { knowledgeReviewPage } from "./knowledge-review.js";
import { memoryPromotionPage } from "./memory-promotion.js";
import { overview } from "./overview.js";
import type { ConsoleSession, ConsoleSessionResponse, ConsoleWorkspace } from "./types.js";

const mount = document.getElementById("app")!;
const pages = [
  ["overview", "工作区概览"],
  ["memory", "记忆管理"],
  ["knowledge", "知识管理"],
  ["contexts", "上下文工作台"],
  ["sessions", "会话"],
] as const;
const sessionPath = "/console/session";
let session: ConsoleSession | null = null;
let user: ConsoleWorkspace | undefined;
let route = new AbortController();

function focusRoute(target: HTMLElement) {
  target.tabIndex = -1;
  target.focus({ preventScroll: true });
}

function navigate(page: string, id?: string, version?: number) {
  const hash =
    "#" +
    [page, id && encodeURIComponent(id)].filter(Boolean).join("/") +
    (version ? "?version=" + version : "");
  if (location.hash === hash) void render();
  else location.hash = hash;
}

function clearView() {
  api.setWorkspace();
  session = null;
  user = undefined;
  route.abort();
  document.querySelectorAll("dialog").forEach((dialog) => dialog.close());
  mount.replaceChildren();
}

async function logout() {
  clearView();
  try {
    const result = await api.request<ConsoleSessionResponse>(sessionPath, { method: "DELETE" });
    login(result.setupRequired);
  } catch (error) {
    if (error instanceof DOMException && error.name === "AbortError") return;
    const detail = el("div");
    mount.replaceChildren(panel("暂时无法退出", detail, button("重试退出", logout)));
    message(detail, error);
  }
}

function showSession(result: ConsoleSessionResponse) {
  session = result.session;
  if (!session) {
    login(result.setupRequired);
    return;
  }
  if (result.mode === "deployment") {
    user = undefined;
    route.abort();
    route = new AbortController();
    api.setWorkspace(undefined, session.binding);
    deploymentConsole(mount, session.account, route.signal, logout);
    return;
  }
  const workspace = session.workspaces[0];
  if (workspace) {
    api.setWorkspace(workspace.workspace_id, session.binding);
    user = workspace;
    void render();
    return;
  }
  mount.replaceChildren(panel(
    "你还没有获授权的工作区",
    el("p", "muted", "请联系管理员分配工作区权限。"),
    button("重新读取工作区", restoreSession),
    button("退出", logout),
  ));
}

async function restoreSession() {
  clearView();
  mount.replaceChildren(el("p", "muted", "正在检查登录会话…"));
  try {
    showSession(await api.get<ConsoleSessionResponse>(sessionPath));
  } catch (error) {
    if (error instanceof DOMException && error.name === "AbortError") return;
    const detail = el("div");
    mount.replaceChildren(panel("暂时无法读取登录会话", detail, button("重试", restoreSession), button("退出", logout)));
    message(detail, error);
  }
}

function login(setupRequired?: true) {
  const username = input("");
  username.required = true;
  username.autocomplete = "username";
  const heading = el("h1", "login-title", "登录控制台");
  const card = el("section", "login-form");
  mount.replaceChildren(el("main", "login", el("div", "login-layout", brand(), card)));

  function showForm(useKey: boolean, focus = false) {
    const secret = input(useKey ? "输入工作空间 Key" : "", "", "password");
    secret.required = true;
    secret.autocomplete = useKey ? "off" : "current-password";
    const error = el("div");
    const connect = submit(useKey ? "使用 Key 登录" : "登录");
    const switchMode = !setupRequired && button(useKey ? "用账号密码登录" : "用 Key 登录", () => {
      secret.value = "";
      showForm(!useKey, true);
    }, "link login-switch");
    const credentials = form(async () => {
      if (connect.disabled) return;
      connect.disabled = true;
      if (switchMode) switchMode.disabled = true;
      error.replaceChildren();
      try {
        const key = useKey ? secret.value.trim() : "";
        const payload = useKey
          ? { workspace_key: key }
          : { username: username.value.trim(), password: secret.value };
        const result = await api.post<ConsoleSessionResponse>(sessionPath, payload);
        secret.value = "";
        showSession(result);
      } catch (e) {
        message(error, e);
      } finally {
        connect.disabled = false;
        if (switchMode) switchMode.disabled = false;
      }
    }, !useKey && field("账号", username), field(useKey ? "访问 Key" : "密码", secret), connect, error);
    card.replaceChildren(heading, credentials);
    if (switchMode) card.append(switchMode);
    if (focus) (useKey ? secret : username).focus();
  }

  showForm(!!setupRequired);
}

async function render() {
  if (!user || !session) return;
  route.abort();
  route = new AbortController();
  document.querySelectorAll("dialog").forEach((dialog) => dialog.close());
  if (location.hash === "#archive") history.replaceState(history.state, "", "#sessions");
  const raw = location.hash.slice(1) || "overview";
  const [path = "overview", search = ""] = raw.split("?");
  const [page = "overview", encodedId] = path.split("/");
  let id: string | undefined;
  try {
    id = encodedId ? decodeURIComponent(encodedId) : undefined;
  } catch {
    const error = empty("地址无效", "无法读取该资源标识。");
    mount.replaceChildren(
      error,
      button("回到总览", () => navigate("overview")),
    );
    focusRoute(error);
    return;
  }
  const versionValue = new URLSearchParams(search).get("version");
  const version = versionValue ? Number(versionValue) : undefined;
  if (
    versionValue &&
    (!Number.isInteger(version) || version! < 1 || version! > 2147483647)
  ) {
    const error = empty("版本无效", "请输入正整数版本号。");
    mount.replaceChildren(
      error,
      button("回到总览", () => navigate("overview")),
    );
    focusRoute(error);
    return;
  }
  const title = page === "global-knowledge" ? "共享发布" : page === "memory-promotion" ? "晋升草稿"
    : page === "knowledge-review" ? "知识评审"
    : pages.find(([key]) => key === page)?.[1] ?? "内容详情";
  const nav = el("nav");
  nav.setAttribute("aria-label", "主导航");
  for (const [key, label] of pages) {
    const link = button(label, () => navigate(key), "nav-item");
    if (key === page) link.setAttribute("aria-current", "page");
    nav.append(link);
  }
  const workspaceHeading = el("h2", "", "工作区");
  workspaceHeading.id = "workspace-list-title";
  const workspaceList = el("ul", "workspace-list");
  workspaceList.setAttribute("role", "list");
  workspaceList.setAttribute("aria-labelledby", workspaceHeading.id);
  workspaceList.append(el("li", "", el("span", "", user.name)));
  const content = el("main", "content");
  const ctx: ViewContext = { signal: route.signal, navigate };
  const activeWorkspace = user;
  mount.replaceChildren(
    el(
      "div",
      "shell",
      el(
        "aside",
        "sidebar",
        brand(),
        el(
          "div",
          "workspace",
          workspaceHeading,
          workspaceList,
        ),
        nav,
        el(
          "div",
          "account",
          el(
            "div",
            "account-identity",
            el("strong", "", session.account),
          ),
          button("退出", logout, "sidebar-exit"),
        ),
      ),
      el(
        "div",
        "workspace-main",
        el(
          "header",
          "topbar",
          el(
            "div",
            "breadcrumb",
            el("span", "breadcrumb-workspace", user.name),
            el("span", "breadcrumb-separator"),
            el("strong", "", title),
          ),
          themeToggle(),
        ),
        content,
      ),
    ),
  );
  // Move focus once when replacing the old page. Async results may arrive
  // after the user has already moved focus to a control on the new page.
  focusRoute(content);
  content.append(el("p", "muted", "正在读取…"));
  try {
    content.replaceChildren();
    if (page === "overview") await overview(content, ctx, activeWorkspace.workspace_id);
    else if (page === "memory" || page === "knowledge")
      await assetsPage(content, page, ctx);
    else if (page === "global-knowledge" && id)
      await globalKnowledgePage(content, ctx, id);
    else if (page === "contexts") contextPage(content, ctx);
    else if (page === "sessions") sessionsPage(content, "/v1", ctx.signal);
    else if (page === "asset" && id)
      await assetDetail(content, id, version, ctx);
    else if (page === "knowledge-review" && id)
      await knowledgeReviewPage(content, id, ctx);
    else if (page === "memory-promotion" && id)
      await memoryPromotionPage(content, id, ctx);
    else content.append(heading("页面不存在", "请使用左侧导航选择功能。"));
  } catch (error) {
    if (ctx.signal.aborted) return;
    if (error instanceof ApiError && error.status === 401) {
      void restoreSession();
      return;
    }
    content.replaceChildren(
      empty("暂时无法读取", "检查权限、来源状态或连接后重试。"),
      button("重新读取", render),
    );
    const detail = el("div");
    content.append(detail);
    message(detail, error);
  }
}

window.addEventListener("hashchange", () => {
  void render();
});
window.addEventListener("origence:unauthorized", () => {
  if (session) void restoreSession();
});
window.addEventListener("pagehide", clearView);
window.addEventListener("pageshow", (event) => {
  if (event.persisted) void restoreSession();
});
void restoreSession();
