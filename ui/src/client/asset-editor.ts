import { api, ApiError, idempotencyKey } from "./api.js";
import {
  button,
  el,
  empty,
  field,
  form,
  input,
  message,
  parseObject,
  select,
  submit,
  type ViewContext,
} from "./components.js";
import type { Asset, Receipt } from "./types.js";
import { knowledgeStage, trackJob, type knowledgeImports } from "./jobs.js";
import type { KnowledgeBase } from "./knowledge-bases.js";
import { describeApplicability, documentDigest, environmentPicker, hasApplicabilityLabels, knowledgeReviewPage, uploadReviewAttachment, type ReviewPolicy, type ReviewReceipt } from "./knowledge-review.js";

let dialogCount = 0;

function dialog(title: string, ctx: ViewContext) {
  const modal = el("dialog");
  const lifetime = new AbortController();
  ctx.signal.addEventListener("abort", () => modal.close(), { signal: lifetime.signal });
  const body = el("div");
  const label = el("h2", "", title);
  label.id = `asset-editor-title-${++dialogCount}`;
  modal.setAttribute("aria-labelledby", label.id);
  modal.append(
    el(
      "div",
      "dialog-head",
      label,
      button("关闭", () => modal.close()),
    ),
    body,
  );
  modal.addEventListener(
    "close",
    () => {
      lifetime.abort();
      modal.remove();
    },
    { once: true },
  );
  document.body.append(modal);
  modal.showModal();
  return {
    body,
    modal,
    ctx: { ...ctx, signal: AbortSignal.any([ctx.signal, lifetime.signal]) },
  };
}

export function editor(
  kind: Asset["kind"], ctx: ViewContext, asset?: Asset, base = "/v1",
  knowledgeBases?: { choices: KnowledgeBase[]; selected: string; track?: ReturnType<typeof knowledgeImports>["track"] },
  restoreFrom?: Pick<Asset, "title" | "content" | "version">,
) {
  const view = dialog(
    restoreFrom ? "创建恢复评审稿" : `${asset ? "更新" : "新建"}${kind === "memory" ? "记忆" : "知识"}`,
    ctx,
  );
  ctx = view.ctx;
  const { body } = view;
  const content = el("textarea");
  content.rows = 7;
  const initial = restoreFrom ?? asset;
  content.value = initial?.content ?? "";
  content.required = true;
  const result = el("div", "operation-result");
  result.setAttribute("aria-live", "polite");
  const save = submit(asset ? "提交新版本" : "提交发布");
  const keyFor = idempotencyKey(),
    uploadKeyFor = idempotencyKey();
  const fields: HTMLElement[] = [];
  const name = input("文档标题", initial?.title ?? "");
  name.required = kind === "knowledge";
  const format = select([
    ["markdown", "Markdown"],
    ["text", "Text"],
    ["pdf", "PDF"],
  ], restoreFrom ? "text" : "markdown");
  const file = input("", "", "file");
  const library = kind === "knowledge" && !asset && knowledgeBases
    ? select([["", "未分库"], ...knowledgeBases.choices.map(({ knowledge_base_id, name }): [string, string] => [knowledge_base_id, name])], knowledgeBases.selected)
    : undefined;
  const review = input("", "", "checkbox");
  const publishedLabels = asset?.applicability_labels ?? {};
  const selectLabels = hasApplicabilityLabels(publishedLabels);
  const environments = environmentPicker(restoreFrom ? {} : publishedLabels, selectLabels);
  review.checked = !!restoreFrom || selectLabels;
  review.disabled = review.checked;
  const updateReview = () => {
    environments.group.hidden = !review.checked;
    save.textContent = review.checked ? "创建知识评审稿" : asset ? "提交新版本" : "提交发布";
  };
  review.addEventListener("change", updateReview);
  updateReview();
  file.accept = ".txt,.md,.markdown,.pdf";
  const identity = asset?.identity;
  const subject = select(
    ["user", "agent", "project", "service", "team"].map((v) => [v, v]),
    identity?.subject.kind ?? "service",
  );
  const stable = input("例如 Atlas", identity?.subject.stable_id);
  const predicate = input("例如 database.engine", identity?.predicate);
  const conditions = input(
    '{"env":"production"}',
    JSON.stringify(identity?.context ?? {}),
  );
  const semantic = select(
    [
      ["identified", "普通事实"],
      ["semantic", "语义事实（已登记属性）"],
    ],
    asset?.semantic_status ? "semantic" : "identified",
  );
  const verb = select(
    [
      ["assert", "确认事实 assert"],
      ["update", "更新单值 update"],
      ["supplement", "补充多值 supplement"],
      ["negate", "否定 negate"],
      ["propose", "提议 propose"],
      ["ambiguous", "待澄清 ambiguous"],
    ],
    asset ? "update" : "assert",
  );
  const value = input("语义值，例如 postgresql");
  if (kind === "memory") {
    if (asset && !identity) {
      body.append(
        empty(
          "此记忆尚未绑定身份",
          "若要使用明确的身份，请新建一条记忆。",
        ),
      );
      return;
    }
    for (const control of [subject, stable, predicate, conditions])
      control.disabled = !!identity;
    fields.push(
      field("主体类型", subject),
      field("主体稳定 ID", stable),
      field("属性", predicate),
      field("适用条件（字符串键值）", conditions),
      field("事实类型", semantic),
      field("语义操作", verb),
      field("语义值（语义事实必填）", value),
    );
  } else {
    if (library) fields.push(field("目标知识库", library));
    if (restoreFrom) fields.push(el("p", "muted",
      `已带入 v${restoreFrom.version} 的标题和正文，以当前 v${asset?.version} 为基线。现行版适用标签 ${describeApplicability(publishedLabels)}。请重新选择适用范围。此表单只为恢复稿填写环境，其它维度可通过评审 API 明确填写。`));
    fields.push(
      field("文档标题", name),
      field("格式", format),
      field("上传文件（选填，替代正文）", file),
      field("先创建知识评审稿", review),
      environments.group,
    );
    file.addEventListener("change", () => {
      content.required = !file.files?.length;
      content.disabled = !!file.files?.length;
      const name = file.files?.[0]?.name.toLowerCase();
      if (name)
        format.value = name.endsWith(".pdf")
          ? "pdf"
          : /\.(md|markdown)$/.test(name)
            ? "markdown"
            : "text";
    });
  }
  const formNode = form(
    async () => {
      if (save.disabled) return;
      save.disabled = true;
      let failureLabel = "提交失败";
      const stage = (label: string) => {
        result.removeAttribute("role");
        result.replaceChildren(knowledgeStage(label));
      };
      try {
        let payload: Record<string, unknown>, path: string;
        if (kind === "memory") {
          if (!stable.value.trim() || !predicate.value.trim())
            throw new Error("请填写主体 ID 和属性");
          payload = {
            identity: identity ?? {
              subject: { kind: subject.value, stable_id: stable.value.trim() },
              predicate: predicate.value.trim(),
              context: parseObject(conditions.value),
            },
            content: content.value,
            expected_version: asset?.version ?? 0,
          };
          path = `${base}/memories/${semantic.value}`;
          if (semantic.value === "semantic") {
            if (!value.value.trim()) throw new Error("请填写语义值");
            const size = new TextEncoder().encode(content.value).length;
            if (size > 8192)
              throw new Error("此表单的引用正文须在 8,192 UTF-8 字节以内");
            payload.operation = verb.value;
            payload.statements = [
              {
                value: value.value.trim(),
                quote: content.value,
                byte_start: 0,
                byte_end: size,
              },
            ];
          }
        } else {
          const selected = file.files?.[0];
          const documentFormat = format.value;
          const title = name.value;
          const text = content.value;
          const libraryId = library?.value;
          const forReview = review.checked;
          stage("正在检查文档");
          if (documentFormat === "pdf" && !selected)
            throw new Error("PDF 需上传原始文件");
          const book = asset?.knowledge_base_id ?? libraryId;
          if (book && !forReview) {
            const policy = await api.get<ReviewPolicy>(`${base}/knowledge-bases/${book}/review-policy`, ctx.signal);
            if (policy.required) {
              review.checked = true;
              review.dispatchEvent(new Event("change"));
              throw new Error("该知识库要求评审。请再次确认创建评审稿。");
            }
          }
          if (forReview && !book) throw new Error("评审稿需要命名知识库。");
          const chosen = environments.value();
          const clear = environments.confirmsEmpty();
          if (forReview && selectLabels && !hasApplicabilityLabels(chosen) && !clear)
            throw new Error("请选择适用环境，或确认此修订不标注任何适用标签。");
          let attachment: { file: File; key: string } | undefined;
          if (selected) {
            if (selected.size > 10 * 1024 * 1024) throw new Error("文件不能超过 10 MiB");
            const hash = await documentDigest(selected);
            attachment = { file: selected, key: uploadKeyFor({ name: selected.name, format: documentFormat, hash }) };
            stage("正在上传文件");
            failureLabel = "未能确认文件上传";
          }
          if (forReview) {
            const document: Record<string, unknown> = { title, format: documentFormat };
            if (hasApplicabilityLabels(chosen) || clear) document.applicability_labels = chosen;
            if (attachment) {
              document.attachment_id = (await uploadReviewAttachment(base, attachment.file, documentFormat, ctx.signal, attachment.key)).attachment_id;
            } else document.content = text;
            const request = { knowledge_base_id: book, asset_id: asset?.asset_id ?? null, expected_version: asset?.version ?? null, document };
            stage("正在保存评审稿");
            failureLabel = "未能确认评审稿提交";
            const draft = await api.post<ReviewReceipt>(`${base}/knowledge-reviews`, request, ctx.signal, keyFor(request));
            if (ctx.signal.aborted) return;
            const reviewBody = el("div");
            body.replaceChildren(knowledgeStage("已创建评审稿", false, "good"),
              el("p", "muted", "稿件发布后才会进入已发布知识。"), reviewBody);
            try { await knowledgeReviewPage(reviewBody, draft.draft_id, ctx, base, base !== "/v1"); }
            catch (error) { if (!ctx.signal.aborted) message(reviewBody, error); }
            return;
          }
          payload = {
            title,
            format: documentFormat,
            asset_id: asset?.asset_id ?? null,
            expected_version: asset?.version ?? null,
          };
          if (libraryId) payload.knowledge_base_id = libraryId;
          if (attachment) {
            const upload = await api.post<{ file_id: string }>(
              `${base}/files?name=${encodeURIComponent(attachment.file.name)}&format=${documentFormat}`,
              attachment.file,
              ctx.signal,
              attachment.key + "-upload",
            );
            payload.file_id = upload.file_id;
          } else payload.content = text;
          stage("正在提交入库");
          failureLabel = "未能确认入库提交";
          path = `${base}/knowledge`;
        }
        const receipt = await api.post<Receipt>(
          path,
          payload,
          ctx.signal,
          keyFor(payload),
        );
        if (ctx.signal.aborted) return;
        formNode.hidden = true;
        if (kind === "knowledge" && receipt.job_id && knowledgeBases?.track) {
          result.removeAttribute("aria-live");
          await knowledgeBases.track(receipt, String(payload.title), view.modal, result);
        } else {
          if (kind === "knowledge") result.removeAttribute("aria-live");
          await trackJob(receipt, result, ctx, base, { knowledge: kind === "knowledge" ? "publication" : undefined });
        }
      } catch (error) {
        if (ctx.signal.aborted) return;
        if (kind === "knowledge") {
          const detail = el("div");
          message(detail, error);
          result.replaceChildren(knowledgeStage(failureLabel, false, "danger"), detail);
        } else message(result, error);
        if (
          kind === "knowledge" &&
          asset &&
          error instanceof ApiError &&
          error.status === 409
        ) {
          const current = el("div");
          result.append(
            el(
              "p",
              "muted",
              "版本冲突。草稿和提交版本保持不变；请比较当前版本后重新打开更新表单。",
            ),
            button("读取当前版本", async () => {
              try {
                const latest = await api.get<Asset>(
                  `${base}/assets/${asset.asset_id}`,
                  ctx.signal,
                );
                current.replaceChildren(
                  el("p", "", `当前已发布 v${latest.version} · ${latest.title}`),
                  el("pre", "", latest.content),
                );
              } catch (failure) {
                message(current, failure);
              }
            }),
            current,
          );
        }
      } finally {
        save.disabled = false;
      }
    },
    ...fields,
    field(kind === "memory" ? "事实正文 / 原始引用" : "正文", content),
    asset
      ? el(
          "p",
          "muted",
          `基于 v${asset.version} 提交；版本竞争时重新读取后再提交。`,
        )
      : el(
          "p",
          "muted",
          "提交后由 Origence 异步发布，来源与权限仍由服务端核验。",
        ),
    save,
  );
  body.append(formNode, result);
}

export function capture(ctx: ViewContext) {
  const view = dialog("从文本提取记忆", ctx);
  ctx = view.ctx;
  const { body } = view;
  const content = el("textarea");
  content.rows = 7;
  content.required = true;
  const targets = el("textarea");
  targets.rows = 4;
  targets.value = "[]";
  const result = el("div");
  const save = submit("提交提取");
  const keyFor = idempotencyKey();
  body.append(
    form(
      async () => {
        save.disabled = true;
        try {
          const payload = {
            content: content.value,
            targets: JSON.parse(targets.value) as unknown,
          };
          if (!Array.isArray(payload.targets))
            throw new Error("目标须为 JSON 数组");
          await trackJob(
            await api.post<Receipt>(
              "/v1/captures/semantic",
              payload,
              ctx.signal,
              keyFor(payload),
            ),
            result,
            ctx,
          );
        } catch (error) {
          message(result, error);
        } finally {
          save.disabled = false;
        }
      },
      el(
        "p",
        "muted",
        "提取会保留原文引用和冲突证据。已有单值由人工确认后更新。空目标只产生未归一化证据，需配置提取模型。",
      ),
      field("原始文本", content),
      field(
        "目标身份（JSON 数组，每项含 identity，可留 []）",
        targets,
      ),
      save,
    ),
    result,
  );
}
