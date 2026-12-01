import { api } from "./api.js";
import {
  brand, button, cursor, el, empty, field, form, heading, input,
  labelControl, message, paged, panel, short, submit, themeToggle, type ViewContext,
} from "./components.js";
import type { Asset, Page } from "./types.js";
import { globalReviewPage } from "./global-knowledge.js";
import { editor } from "./asset-editor.js";
import { assetDetail } from "./assets.js";
import { overview, runsPage } from "./runs.js";
import { skillReviewPage } from "./skill-review.js";
import { sessionHistory } from "./sessions.js";
import { memoryCatalog } from "./memory-catalog.js";

const prefix = "/admin/deployment/workspaces";
type Workspace = { workspace_id: string; name: string };
type IssuedKey = { key_id: string; token: string };

export function deploymentConsole(root: HTMLElement, account: string, signal: AbortSignal, logout: () => Promise<void>) {
  const workspaceList = el("div", "workspace-list deployment-workspaces");
  const workspaceNav = labelControl(el("nav"), "工作区导航");
  const addWorkspace = labelControl(button("+ 新建", createWorkspace, "workspace-create"), "新建工作区");
  const reviewKnowledge = button("全局知识审核", reviews, "deployment-review");
  const sidebar = el("aside", "sidebar", brand(),
    el("div", "workspace", el("div", "workspace-heading", el("h2", "", "工作区"), addWorkspace), workspaceList),
    workspaceNav,
    el("div", "account", el("div", "account-identity", el("strong", "", account), el("small", "", "部署管理员")),
      button("退出", logout, "sidebar-exit")),
  );
  const scopeName = el("span", "breadcrumb-workspace", "部署管理");
  const pageName = el("strong", "", "工作区");
  const topbar = el("header", "topbar",
    el("div", "breadcrumb", scopeName, el("span", "breadcrumb-separator"), pageName),
    el("div", "topbar-actions", reviewKnowledge, themeToggle()));
  const content = el("main", "content", heading("管理员", "从左侧选择工作区。"));
  root.replaceChildren(el("div", "shell deployment-console", sidebar, el("div", "workspace-main", topbar, content)));
  let selected: AbortController | undefined;
  let listRequest: AbortController | undefined;
  let workspaceId: string | undefined;
  let activePage: HTMLButtonElement | undefined;

  function openScope(id?: string) {
    selected?.abort();
    selected = new AbortController();
    workspaceId = id;
    workspaceNav.replaceChildren();
    for (const item of workspaceList.querySelectorAll<HTMLButtonElement>("[data-workspace-id]")) {
      if (item.dataset.workspaceId === id) item.setAttribute("aria-current", "true");
      else item.removeAttribute("aria-current");
    }
    return AbortSignal.any([signal, selected.signal]);
  }

  function markPage(scope: string, name: string, control: HTMLButtonElement) {
    scopeName.textContent = scope;
    pageName.textContent = name;
    activePage?.removeAttribute("aria-current");
    control.setAttribute("aria-current", "page");
    activePage = control;
  }

  function revealKey(target: HTMLElement, key: IssuedKey) {
    const token = input("", key.token);
    token.readOnly = true;
    token.autocomplete = "off";
    token.spellcheck = false;
    target.replaceChildren(
      el("p", "muted", "Key 明文仅显示一次，请保存到凭据管理工具。"),
      field("新工作区 Key", token),
    );
    token.focus();
    token.select();
  }

  function createWorkspace() {
    const requestSignal = openScope();
    markPage("部署管理", "新建工作区", addWorkspace);
    const name = input("输入工作区名称");
    name.required = true;
    name.maxLength = 256;
    const create = submit("创建工作区");
    const result = el("div");
    let attempt: { id: string; name: string } | undefined;
    const request = form(async () => {
      if (create.disabled) return;
      create.disabled = true;
      result.replaceChildren();
      try {
        const value = name.value.trim();
        if (!value || new TextEncoder().encode(value).length > 256)
          throw new Error("请输入工作区名称，最多 256 字节");
        if (attempt?.name !== value) attempt = { id: crypto.randomUUID(), name: value };
        const { key, ...workspace } = await api.request<Workspace & { key?: IssuedKey }>(`${prefix}/${attempt.id}`, {
          method: "PUT", data: { name: value }, signal: requestSignal,
        });
        if (requestSignal.aborted) return;
        request.remove();
        refreshWorkspaces();
        const info = el("div");
        result.replaceChildren(
          el("p", "", `已创建「${workspace.name}」。`), info,
          button("打开工作区", () => select(workspace)),
        );
        if (key) revealKey(info, key);
        else info.append(el("p", "muted", "如未收到首次签发的 Key，请打开工作区轮换。"));
      } catch (error) {
        if (!requestSignal.aborted) message(result, error);
      } finally {
        create.disabled = false;
      }
    }, field("工作区名称", name), create);
    content.replaceChildren(heading("新建工作区", "创建独立工作区并签发它的 Key。"), panel("工作区", request, result));
    name.focus();
  }

  function reviews() {
    const scope = openScope();
    markPage("部署管理", "知识审核", reviewKnowledge);
    globalReviewPage(content, scope);
  }

  function select(workspace: Workspace) {
    const scope = openScope(workspace.workspace_id);
    const base = `${prefix}/${encodeURIComponent(workspace.workspace_id)}`;
    const runsPath = `${base}/runs`;
    let viewLifetime: AbortController | undefined;
    const show = (headingText: string | null, render: (target: HTMLElement, viewSignal: AbortSignal) => void) => {
      viewLifetime?.abort();
      viewLifetime = new AbortController();
      const viewSignal = AbortSignal.any([scope, viewLifetime.signal]);
      const section = headingText ? el("section", "panel") : el("div");
      if (headingText) content.replaceChildren(heading(headingText, null), section);
      else content.replaceChildren(section);
      render(section, viewSignal);
    };
    const openSession = (session: string, sole: boolean) => show(null, (target, viewSignal) => {
      target.append(heading("会话", sole ? workspace.name : `会话 ${short(session)}`,
        sole ? null : button("返回会话列表", sessions)));
      void sessionHistory(target, `${base}/sessions/${encodeURIComponent(session)}/turns`, viewSignal);
    });
    const sessions = () => show("会话", (target, viewSignal) =>
      paged<string, string>(target, viewSignal, async (after) => {
        const page = await api.get<Page<string>>(cursor(`${base}/sessions`, after), viewSignal);
        if (!viewSignal.aborted && after === null && page.next_after === null && page.items.length === 1)
          openSession(page.items[0]!, true);
        return page;
      },
        (session) => button(`会话 ${short(session)}`, () => openSession(session, false), "catalog-row"),
        () => empty("暂无会话", "Agent 归档到此工作区后，问答会显示在这里。")));
    const runContext = (signal: AbortSignal): ViewContext => ({
      signal,
      navigate: (page, id, version) => {
        if (page === "runs") openRuns(id);
        else if (page === "asset" && id) openAsset(undefined, id, version);
      },
    });
    const openRuns = (id?: string) => {
      markPage(workspace.name, "调用链路", traceControl);
      show(null, (target, signal) => void runsPage(target, runContext(signal), id, runsPath));
    };
    const label = (kind: Asset["kind"]) => kind === "memory" ? "记忆" : "知识";
    const editContext = (kind: Asset["kind"] | undefined, signal: AbortSignal): ViewContext => ({
      signal,
      navigate: (page, id, version) => {
        if (page === "asset" && id) openAsset(kind, id, version);
        else if (page === "memory" || page === "knowledge") {
          markPage(workspace.name, label(page), page === "memory" ? memoryControl : knowledgeControl);
          assets(page);
        }
      },
    });
    const openAsset = (kind: Asset["kind"] | undefined, assetId: string, version?: number) => show(null, (target, viewSignal) => {
      void assetDetail(target, assetId, version, editContext(kind, viewSignal), { base, workspaceName: workspace.name })
        .catch((error: unknown) => {
          if (!viewSignal.aborted) {
            const feedback = el("div");
            message(feedback, error);
            target.replaceChildren(button("返回列表", () => kind ? assets(kind) : openRuns()), feedback);
          }
        });
    });
    const assets = (kind: Asset["kind"]) => show(label(kind), (target, viewSignal) => {
      target.append(el("div", "actions",
        button(`新建${label(kind)}`, () => editor(kind, editContext(kind, viewSignal), undefined, base))));
      if (kind === "memory") {
        const catalog = memoryCatalog(base, viewSignal, a => openAsset(kind, a.asset_id, a.version));
        target.append(catalog.root);
        void catalog.reload();
        return;
      }
      paged<Asset, string>(target, viewSignal, (after) => api.get<Page<Asset>>(cursor(`${base}/assets?kind=${kind}`, after), viewSignal),
        (asset) => button(asset.title || short(asset.asset_id), () => openAsset(kind, asset.asset_id, asset.version), "catalog-row"),
        () => empty(`暂无已发布${label(kind)}`, `当前工作区：${workspace.name}`));
    });
    const keys = () => show("API Key", (target, viewSignal) => {
      const result = el("div");
      target.append(el("p", "muted", "工作区 ID ", el("span", "mono", workspace.workspace_id)), result);
      void api.get<{ key: { key_id: string } | null }>(`${base}/keys`, viewSignal).then((page) => {
        if (viewSignal.aborted) return;
        const state = el("p", "muted", page.key?.key_id ?? "暂无有效 Key");
        const rotate = button("轮换工作区 Key", async () => {
          if (rotate.disabled || !window.confirm("轮换后，旧 Key 将立即失效。继续？")) return;
          rotate.disabled = true;
          result.replaceChildren();
          try {
            const key = await api.request<IssuedKey>(`${base}/keys/rotate`, { method: "POST", signal: viewSignal });
            if (!viewSignal.aborted) {
              state.textContent = key.key_id;
              revealKey(result, key);
            }
          } catch (error) {
            if (!viewSignal.aborted) message(result, error);
          } finally {
            rotate.disabled = false;
          }
        });
        target.insertBefore(state, result);
        target.insertBefore(rotate, result);
      }).catch((error: unknown) => {
        if (!viewSignal.aborted) message(result, error);
      });
    });
    const sectionButton = (name: string, display: () => void) => {
      const control = button(name, () => {
        markPage(workspace.name, name, control);
        display();
      }, "nav-item");
      return control;
    };
    const overviewControl = sectionButton("运行总览", () => show(null, (target, signal) =>
      void overview(target, runContext(signal), workspace.workspace_id, runsPath)));
    const traceControl = button("调用链路", () => openRuns(), "nav-item");
    const sessionsControl = sectionButton("会话", sessions);
    const memoryControl = sectionButton("记忆", () => assets("memory"));
    const knowledgeControl = sectionButton("知识", () => assets("knowledge"));
    workspaceNav.replaceChildren(
      overviewControl, traceControl, sessionsControl, memoryControl, knowledgeControl,
      sectionButton("Skill 审核", () => show("Skill 审核", (target, signal) => skillReviewPage(target, `${base}/skill-reviews`, signal))),
      sectionButton("API Key", keys),
    );
    markPage(workspace.name, "会话", sessionsControl);
    sessions();
  }

  function refreshWorkspaces(onOpen = false) {
    listRequest?.abort();
    listRequest = new AbortController();
    const listSignal = AbortSignal.any([signal, listRequest.signal]);
    workspaceList.replaceChildren();
    paged<Workspace, string>(workspaceList, listSignal, async (after) => {
      const page = await api.get<Page<Workspace>>(cursor(prefix, after), listSignal);
      if (onOpen && !selected && !listSignal.aborted && after === null && page.next_after === null) {
        const [only] = page.items;
        if (page.items.length === 1 && only) select(only);
        else if (!only) content.replaceChildren(heading("还没有工作区", "创建工作区后可以接入 Agent。",
          button("新建工作区", createWorkspace, "primary")));
      }
      return page;
    }, (workspace) => {
      const item = button(workspace.name, () => select(workspace), "workspace-item");
      item.dataset.workspaceId = workspace.workspace_id;
      if (workspace.workspace_id === workspaceId) item.setAttribute("aria-current", "true");
      return item;
    }, () => el("p", "muted", "暂无工作区"));
  }

  refreshWorkspaces(true);
}
