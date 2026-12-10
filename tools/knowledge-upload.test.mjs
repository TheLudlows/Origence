import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { once } from "node:events";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const launcher = fileURLToPath(new URL("./install.mjs", import.meta.url));
const workspace = "f13735f4-3fc5-4f94-9102-47ea71424319";
const book = "9aadb6b6-637f-4aaf-8a26-9f7c617f799a";
const file = "18d600bb-0213-41bc-a9bd-c58bf887a401";
const job = "ede29a4e-5dc2-4b06-8838-bef624068f3a";
const asset = "7ae91e3e-70d2-4523-b9e7-4fd96c7535e1";
const source = "14ee731f-6eb9-4cfd-af08-bc82c2a2ea79";
const key = "fixture-knowledge-upload-key";
const contents = Buffer.from("# 合成验收文档\n\nAtlas cabinet bulletin.\n");

async function fixture(t, respond) {
  const dir = await mkdtemp(join(tmpdir(), "origence knowledge upload "));
  const path = join(dir, "发布 手册.md");
  await writeFile(path, contents);
  let handlerError;
  const server = createServer(async (req, res) => {
    try {
      const chunks = [];
      for await (const chunk of req) chunks.push(chunk);
      assert.equal(req.headers.authorization, "Bearer " + key);
      assert.equal(req.headers["x-origence-workspace"], workspace);
      await respond(req, res, Buffer.concat(chunks));
    } catch (error) {
      handlerError = error;
      res.destroy();
    }
  });
  t.after(async () => {
    server.closeAllConnections();
    await new Promise(resolve => server.close(resolve));
    await rm(dir, { recursive: true, force: true });
    if (handlerError) throw handlerError;
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const env = { ...process.env, OC_SERVER_URL: `http://127.0.0.1:${server.address().port}`,
    OC_API_KEY: key, OC_WORKSPACE_ID: workspace };
  return async (filePath = path) => {
    const result = await new Promise(resolve => {
      execFile(process.execPath, [launcher, "upload", "--file", filePath, "--knowledge-base", book],
        { env, timeout: 15000 }, (error, stdout, stderr) => resolve({ code: error?.code ?? 0, stdout, stderr }));
    });
    const output = result.stdout + result.stderr;
    for (const secret of [dir, key, "Atlas cabinet bulletin", "发布 手册"]) {
      assert.equal(output.includes(secret), false, "The command disclosed local or response data.");
    }
    return { ...result, receipt: result.stdout ? JSON.parse(result.stdout) : null };
  };
}

function json(res, body = {}, status = 200) {
  res.writeHead(status, { "Content-Type": "application/json" }).end(JSON.stringify(body));
}

test("client upload keeps the file, job and source IDs through a lost acceptance response", async t => {
  const keys = { file: [], submission: [] };
  let jobReads = 0;
  const upload = await fixture(t, (req, res, body) => {
    const url = new URL(req.url, "http://localhost");
    if (url.pathname === "/v1/assets") {
      assert.equal(req.method, "GET");
      assert.equal(url.searchParams.get("knowledge_base_id"), book);
      return json(res, { items: [] });
    }
    if (url.pathname.endsWith("/review-policy")) return json(res, { required: false, version: 1 });
    if (url.pathname === "/v1/files") {
      assert.equal(req.method, "POST");
      assert.equal(req.headers["content-type"], "application/octet-stream");
      assert.equal(url.searchParams.get("name"), "发布 手册.md");
      assert.equal(url.searchParams.get("format"), "markdown");
      assert.deepEqual(body, contents);
      keys.file.push(req.headers["idempotency-key"]);
      return json(res, { file_id: file });
    }
    if (url.pathname === "/v1/knowledge") {
      assert.equal(req.method, "POST");
      assert.equal(req.headers["content-type"], "application/json");
      assert.deepEqual(JSON.parse(body), {
        title: "发布 手册.md", format: "markdown", file_id: file, knowledge_base_id: book,
      });
      keys.submission.push(req.headers["idempotency-key"]);
      if (keys.submission.length === 1) return res.destroy();
      return json(res, { job_id: job, asset_id: asset, source_event_id: source, knowledge_base_id: book });
    }
    assert.equal(url.pathname, `/v1/jobs/${job}`);
    assert.equal(req.method, "GET");
    if (++jobReads === 1) return json(res, { id: job, operation: "ingest", state: "processing" });
    return json(res, { id: job, operation: "ingest", state: "completed", outcome: "published",
      result: { asset_id: asset, version: 1 } });
  });
  const lost = await upload();
  assert.equal(lost.code, 1);
  assert.equal(lost.receipt, null);
  const replay = await upload();
  assert.equal(replay.code, 0);
  assert.deepEqual(replay.receipt, {
    state: "published", knowledge_base_id: book, asset_id: asset, source_event_id: source, job_id: job,
    file_id: file, job_path: `/v1/jobs/${job}`, file_path: `/v1/files/${file}`, version: 1,
  });
  assert.ok(keys.file[0] && keys.submission[0]);
  assert.notEqual(keys.file[0], keys.submission[0]);
  assert.deepEqual(keys.file, [keys.file[0], keys.file[0]]);
  assert.deepEqual(keys.submission, [keys.submission[0], keys.submission[0]]);
  assert.equal(jobReads, 2);
});

test("client refuses a foreign book before upload and reports ingest failure without publication", async t => {
  let allowed = false;
  const writes = [];
  const upload = await fixture(t, (req, res) => {
    if (req.url.startsWith("/v1/assets?")) {
      return allowed ? json(res, { items: [] }) : json(res, { error: "fixture-knowledge-upload-key" }, 404);
    }
    assert.ok(allowed, "Unauthorized operation reached the server.");
    if (req.url.endsWith("/review-policy")) return json(res, { required: false, version: 1 });
    if (req.method === "POST") writes.push(req.url.split("?")[0]);
    if (req.url.startsWith("/v1/files?")) return json(res, { file_id: file });
    if (req.url === "/v1/knowledge") {
      return json(res, { job_id: job, asset_id: asset, source_event_id: source, knowledge_base_id: book });
    }
    assert.equal(req.url, `/v1/jobs/${job}`);
    return json(res, { id: job, operation: "ingest", state: "failed", result: { private: "Atlas cabinet bulletin" } });
  });
  const refused = await upload();
  assert.equal(refused.code, 1);
  assert.match(refused.stderr, /Target knowledge base.*HTTP 404/);
  assert.equal(refused.receipt, null);
  assert.deepEqual(writes, []);
  allowed = true;
  const failed = await upload();
  assert.equal(failed.code, 1);
  assert.equal(failed.receipt?.job_id, job);
  assert.equal(failed.receipt?.state, "failed");
  assert.equal(failed.receipt?.version, undefined);
  assert.deepEqual(writes, ["/v1/files", "/v1/knowledge"]);
});
