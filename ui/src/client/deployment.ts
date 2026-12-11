import { api } from "./api.js";
import {
  brand, button, code, cursor, el, empty, field, form, heading, input,
  labelControl, message, paged, panel, revealMemberKey, short, submit, themeToggle, type ViewContext,
} from "./components.js";
import type { Asset, Page } from "./types.js";
import { globalReviewPage } from "./global-knowledge.js";
import { editor } from "./asset-editor.js";
import { assetDetail } from "./assets.js";
import { skillReviewPage } from "./skill-review.js";
import { sessionsPage } from "./sessions.js";
import { memoryCatalog } from "./memory-catalog.js";
import { downloadSource } from "./source.js";
import { knowledgeBaseControls } from "./knowledge-bases.js";
import { knowledgeSearch } from "./knowledge-search.js";
import { deploymentKnowledgeReviews } from "./knowledge-review.js";
import { knowledgeImports } from "./jobs.js";
import { memoryPromotionReview } from "./memory-promotion.js";

const prefix = "/admin/deployment/workspaces";
type Workspace = { workspace_id: string; name: string };
type IssuedKey = { token: string };
type MemberKey = { member_id: string; key_id: string };
const issuedKeyNote = "Key 明文仅显示一次，请保存到凭据管理工具。";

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
        if (key) revealMemberKey(info, key.token, issuedKeyNote);
        else info.append(el("p", "muted", "如未收到首次签发的 Key，可在工作区签发新成员 Key。"));
      } catch (error) {
        if (!requestSignal.aborted) message(result, error);
      } finally {
        create.disabled = false;
      }
    }, field("工作区名称", name), create);
    content.replaceChildren(heading("新建工作区", "创建工作区并签发首个成员 Key。"), panel("工作区", request, result));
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
    const sessions = () => show(null, (target, viewSignal) => sessionsPage(target, base, viewSignal));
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
            target.replaceChildren(button("返回列表", () => kind ? assets(kind) : sessions()), feedback);
          }
        });
    });
    const assets = (kind: Asset["kind"]) => show(label(kind), (target, viewSignal) => {
      const bases = kind === "knowledge" ? knowledgeBaseControls(base, viewSignal, () => {
        finder?.refreshScope();
        loadKnowledge();
      }) : undefined;
      if (!bases) {
        const catalog = memoryCatalog(base, viewSignal, a => openAsset(kind, a.asset_id, a.version));
        target.append(catalog.root);
        void catalog.reload();
        return;
      }
      const ctx = editContext(kind, viewSignal);
      const finder = knowledgeSearch(ctx, base, bases);
      const imports = knowledgeImports(ctx, base, loadKnowledge);
      const list = el("div");
      let libraryRead: AbortController | undefined;
      target.append(el("div", "actions", bases.createButton, button("新建 / 上传知识",
        () => editor(kind, ctx, undefined, base, {
          choices: bases.choices(), selected: bases.selected(), track: imports.track,
        }), "primary")), finder.root, imports.root, list);
      loadKnowledge();

      function loadKnowledge() {
        libraryRead?.abort();
        libraryRead = new AbortController();
        const signal = AbortSignal.any([viewSignal, libraryRead.signal]);
        const library = bases?.selected();
        const path = `${base}/assets?kind=knowledge${library ? "&knowledge_base_id=" + encodeURIComponent(library) : ""}`;
        list.replaceChildren();
        paged<Asset, string>(list, signal, (after) => api.get<Page<Asset>>(cursor(path, after), signal),
          (asset) => button(asset.title || short(asset.asset_id), () => openAsset(kind, asset.asset_id, asset.version), "catalog-row"),
          () => empty("暂无已发布知识", `当前工作区：${workspace.name}`));
      }
    });
    const keys = () => show("API Key", (target, viewSignal) => {
      const result = el("div");
      const list = el("div");
      const feedback = el("div");
      const issue = button("签发成员 Key", async () => {
        if (issue.disabled) return;
        issue.disabled = true;
        result.replaceChildren();
        try {
          const key = await api.request<IssuedKey>(`${base}/keys`, { method: "POST", signal: viewSignal });
          if (!viewSignal.aborted) {
            revealMemberKey(result, key.token, issuedKeyNote);
            loadKeys();
          }
        } catch (error) {
          if (!viewSignal.aborted) message(feedback, error);
        } finally {
          issue.disabled = false;
        }
      });
      target.append(issue, result, feedback, list);
      function loadKeys() {
        list.replaceChildren();
        paged<MemberKey, string>(list, viewSignal,
          (after) => api.get(cursor(`${base}/keys`, after), viewSignal),
          (key) => {
            const revoke = button("撤销", async () => {
              if (revoke.disabled || !window.confirm("撤销后，这位成员的 Key 将立即失效。继续？")) return;
              revoke.disabled = true;
              try {
                await api.request(`${base}/keys/${key.member_id}`, { method: "DELETE", signal: viewSignal });
                if (!viewSignal.aborted) loadKeys();
              } catch (error) {
                if (!viewSignal.aborted) message(feedback, error);
              } finally {
                revoke.disabled = false;
              }
            });
            return el("div", "actions", el("code", "mono", key.key_id), revoke);
          },
          () => empty("暂无有效成员 Key", "签发 Key 后，成员可用它登录这个工作区。"));
      }
      loadKeys();
    });
    const inspection = () => show("内容管理", (target, viewSignal) => {
      const catalog = el("div");
      const detail = el("div");
      let request: AbortController | undefined;
      const entries = [
        ["sources", "来源记录"],
        ["files", "上传文件"],
        ["skills", "Skill 草稿"],
      ] as const;
      function open(kind: typeof entries[number][0]) {
        request?.abort();
        request = new AbortController();
        const active = AbortSignal.any([viewSignal, request.signal]);
        catalog.replaceChildren();
        detail.replaceChildren();
        let selection: AbortController | undefined;
        paged<{ id: string; label: string }, string>(
          catalog, active,
          (after) => api.get(cursor(`${base}/content/${kind}`, after), active),
          (item) => button(`${item.label} · ${short(item.id)}`, async () => {
            selection?.abort();
            selection = new AbortController();
            const signal = AbortSignal.any([active, selection.signal]);
            detail.replaceChildren();
            try {
              if (kind === "files") {
                const blob = await api.request<Blob>(`${base}/files/${item.id}`, { signal, blob: true });
                if (!signal.aborted) downloadSource(blob, item.label || item.id);
              } else {
                const path = kind === "sources" ? "events" : "skill-candidates";
                const value = await api.get<unknown>(`${base}/${path}/${item.id}`, signal);
                if (!signal.aborted) detail.replaceChildren(code(value));
              }
            } catch (error) {
              if (!signal.aborted) message(detail, error);
            }
          }, "catalog-row"),
        );
      }
      target.append(el("div", "actions", ...entries.map(([kind, label]) => button(label, () => open(kind)))), catalog, detail);
      open("sources");
    });
    const sectionButton = (name: string, display: () => void) => {
      const control = button(name, () => {
        markPage(workspace.name, name, control);
        display();
      }, "nav-item");
      return control;
    };
    const sessionsControl = sectionButton("会话", sessions);
    const memoryControl = sectionButton("记忆", () => assets("memory"));
    const knowledgeControl = sectionButton("知识", () => assets("knowledge"));
    workspaceNav.replaceChildren(
      sessionsControl, memoryControl, knowledgeControl,
      sectionButton("内容管理", inspection),
      sectionButton("知识评审", () => show("知识评审", (target, signal) => deploymentKnowledgeReviews(target, base, editContext("knowledge", signal)))),
      sectionButton("晋升审核", () => show("晋升审核", (target, signal) => memoryPromotionReview(target, base, signal))),
      sectionButton("Skill", () => show("Skill 审核与发布", (target, signal) => skillReviewPage(target, `${base}/skill-reviews`, signal))),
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
