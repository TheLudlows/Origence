import { createHash } from "node:crypto";
import { constants } from "node:fs";
import { open, stat } from "node:fs/promises";
import { basename, extname } from "node:path";
import { setTimeout } from "node:timers/promises";
import { parseArgs } from "node:util";
import { defaultEndpoint, tokenPattern } from "./command.mjs";
import { check } from "./platform.mjs";
import { endpointUrl, requestJson, uuid } from "./protocol.mjs";

const maxFileBytes = 10 * 1024 * 1024; // Origence's HTTP upload limit.
const formats = new Map([[".txt", "text"], [".md", "markdown"], [".markdown", "markdown"], [".pdf", "pdf"]]);
const usage = "Usage: origence-setup upload --file PATH --knowledge-base UUID [--review [--asset UUID --expected-version N]]";
const isId = value => typeof value === "string" && uuid.test(value) && value !== "00000000-0000-0000-0000-000000000000";

async function readDocument(path) {
  const name = basename(path);
  const format = formats.get(extname(name).toLowerCase());
  check(format && Buffer.byteLength(name) <= 512, "Choose a Text, Markdown or PDF file with a supported file name.");
  let document;
  try {
    check((await stat(path)).isFile(), "Not a regular file.");
    document = await open(path, constants.O_RDONLY | (constants.O_NONBLOCK ?? 0));
  } catch {
    throw new Error("Could not open the selected regular file.");
  }
  try {
    const metadata = await document.stat();
    const { size } = metadata;
    check(metadata.isFile() && size > 0 && size <= maxFileBytes,
      "Choose a nonempty regular file of at most 10 MiB.");
    const bytes = Buffer.allocUnsafe(size + 1);
    let offset = 0;
    while (offset < bytes.length) {
      const { bytesRead } = await document.read(bytes, offset, bytes.length - offset, offset);
      if (bytesRead === 0) break;
      offset += bytesRead;
    }
    check(offset === size, "The file size changed during the read. Run the same command again when the file is ready.");
    return { name, format, bytes: bytes.subarray(0, size) };
  } finally {
    await document.close();
  }
}

function uploadOptions(args) {
  try {
    return parseArgs({ args, options: {
      file: { type: "string" },
      "knowledge-base": { type: "string" },
      review: { type: "boolean" },
      asset: { type: "string" },
      "expected-version": { type: "string" },
      help: { type: "boolean" },
    } }).values;
  } catch {
    throw new Error(usage);
  }
}

async function awaitPublication(request, receipt) {
  const signal = AbortSignal.timeout(10_000);
  for (;;) {
    let job;
    try {
      job = await request(receipt.job_path, "Knowledge job status", { signal });
    } catch (error) {
      if (signal.aborted) return receipt;
      throw error;
    }
    check(job?.id === receipt.job_id && job.operation === "ingest", "The service returned an invalid knowledge job.");
    if (job.state === "completed" && job.outcome === "published"
      && job.result?.asset_id === receipt.asset_id && Number.isSafeInteger(job.result.version) && job.result.version > 0) {
      return { ...receipt, state: "published", version: job.result.version };
    }
    if (["failed", "cancelled", "superseded"].includes(job.state)) {
      return { ...receipt, state: job.state };
    }
    check(["pending", "processing", "retry_wait"].includes(job.state), "The service returned an unexpected knowledge job state.");
    await setTimeout(250);
    if (signal.aborted) return receipt;
  }
}

export async function uploadKnowledge(args) {
  let receipt;
  try {
    const options = uploadOptions(args);
    if (options.help) {
      console.log(usage);
      return;
    }
    const book = options["knowledge-base"]?.toLowerCase();
    check(options.file && isId(book), usage);
    const asset = options.asset?.toLowerCase();
    const version = options["expected-version"];
    const expected = version === undefined ? null : Number(version);
    check(asset === undefined && expected === null || options.review && isId(asset)
      && /^[1-9][0-9]*$/.test(version) && expected < 2147483647, usage);
    check(Number(process.versions.node.split(".")[0]) >= 24, "Use Node.js 24 or later.");
    const token = process.env.OC_API_KEY;
    check(token && tokenPattern.test(token), "Set OC_API_KEY to a valid workspace Key.");
    const workspace = process.env.OC_WORKSPACE_ID;
    check(!workspace || isId(workspace), "Set OC_WORKSPACE_ID to a workspace UUID or leave it unset.");
    const endpoint = endpointUrl(process.env.OC_SERVER_URL ?? defaultEndpoint).origin;
    const headers = { Authorization: "Bearer " + token };
    if (workspace) headers["X-Origence-Workspace"] = workspace;
    const request = (path, operation, options = {}) =>
      requestJson(endpoint, path, operation, { ...options, headers: { ...headers, ...options.headers } });
    function post(path, operation, type, body, key) {
      return request(path, operation, {
        method: "POST", body, headers: { "Content-Type": type, "Idempotency-Key": key },
      });
    }

    // The scoped catalog checks membership even when the target book is empty.
    await request(`/v1/assets?kind=knowledge&limit=1&knowledge_base_id=${book}`, "Target knowledge base");
    if (!options.review) {
      const policy = await request(`/v1/knowledge-bases/${book}/review-policy`, "Knowledge review policy");
      check(policy?.required === false, "This knowledge base requires review. Run upload with --review.");
    }
    const { name, format, bytes } = await readDocument(options.file);
    if (options.review) {
      const digest = createHash("sha256").update(JSON.stringify([book, asset, expected, name, format]))
        .update(bytes).digest("hex");
      const upload = await post("/v1/knowledge-review-files?" + new URLSearchParams({ name, format }), "Review attachment upload",
        "application/octet-stream", bytes, "review-file-v1-" + digest);
      check(isId(upload?.attachment_id), "The service returned an invalid review attachment receipt.");
      const draft = await post("/v1/knowledge-reviews", "Review draft", "application/json", JSON.stringify({
        knowledge_base_id: book, asset_id: asset ?? null, expected_version: expected,
        document: { title: name, format, attachment_id: upload.attachment_id },
      }), "review-draft-v1-" + digest);
      check(isId(draft?.draft_id) && draft.revision === 1, "The service returned an invalid review draft receipt.");
      const draftPath = `/v1/knowledge-reviews/${draft.draft_id}`;
      receipt = { state: "draft", draft_id: draft.draft_id, revision: draft.revision,
        knowledge_base_id: book, draft_path: draftPath };
      const accepted = await post(draftPath + "/action", "Review submission", "application/json",
        JSON.stringify({ expected_revision: draft.revision, action: "submit" }), "review-submit-v1-" + digest);
      check(accepted?.draft_id === draft.draft_id && accepted.revision === draft.revision && isId(accepted.job_id)
        && accepted.state === "preparing", "The service returned an invalid review submission receipt.");
      console.log(JSON.stringify({ ...receipt, state: "preparing", job_id: accepted.job_id,
        job_path: `/v1/jobs/${accepted.job_id}` }));
      return;
    }
    const digest = createHash("sha256").update(JSON.stringify([book, name, format])).update(bytes).digest("hex");
    const upload = await post("/v1/files?" + new URLSearchParams({ name, format }), "File upload",
      "application/octet-stream", bytes, "client-file-v1-" + digest);
    check(isId(upload?.file_id), "The service returned an invalid file receipt.");
    const { file_id } = upload;
    const submission = await post("/v1/knowledge", "Knowledge submission", "application/json",
      JSON.stringify({ title: name, format, file_id, knowledge_base_id: book }), "client-knowledge-v1-" + digest);
    const { asset_id, source_event_id, job_id } = submission ?? {};
    check([asset_id, source_event_id, job_id].every(isId) && submission.knowledge_base_id === book,
      "The service returned an invalid knowledge receipt.");
    receipt = { state: "accepted", knowledge_base_id: book, asset_id, source_event_id, job_id, file_id,
      job_path: `/v1/jobs/${job_id}`, file_path: `/v1/files/${file_id}` };
    const result = await awaitPublication(request, receipt);
    console.log(JSON.stringify(result));
    if (result.state !== "accepted" && result.state !== "published") process.exitCode = 1;
  } catch (error) {
    // Use diagnostics owned by the command or transport. In particular, local
    // filesystem exceptions and HTTP response bodies can contain private data.
    if (receipt) console.log(JSON.stringify(receipt));
    console.error(error?.code ? "Could not read the selected file." : error.message);
    process.exitCode = 1;
  }
}
