import { createServer, request } from "node:http";
import { once } from "node:events";
import { execFileSync, spawn } from "node:child_process";
import { test } from "node:test";
import assert from "node:assert/strict";
import { createUiServer } from "../dist/server.js";
import {
  hashConsolePassword,
  prepareConsoleAccounts,
  removeConsoleAdmin,
  setConsoleAdminPassword,
  loadConfiguredConsoleAdmin,
} from "../dist/console-accounts.js";
import { DatabaseSync } from "node:sqlite";
import { cp, mkdir, mkdtemp, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const a = "11111111-1111-4111-8111-111111111111";
const b = "22222222-2222-4222-8222-222222222222";
const adminKey = "oc_admin_" + "b".repeat(64);
const adminPassword = "fixture-Al!ce-密码-15";
const newAdminPassword = "fixture-Bob-密码-15";
const sessionPath = "/api/console/session";

async function listen(server, t, host = "127.0.0.1") {
  server.listen(0, host);
  await once(server, "listening");
  t.after(() => {
    server.closeAllConnections();
    server.close();
  });
  return `http://127.0.0.1:${server.address().port}`;
}

async function accountDatabase(t) {
  const dir = await mkdtemp(join(tmpdir(), "origence-console-config-"));
  t.after(() => rm(dir, { recursive: true, force: true }));
  const db = join(dir, "accounts.db");
  prepareConsoleAccounts(db);
  return db;
}

test("explicit administrator credentials use the default account database", async (t) => {
  const dir = await mkdtemp(join(tmpdir(), "origence-console-default-"));
  t.after(() => rm(dir, { recursive: true, force: true }));
  for (const folder of ["dist", "scripts"]) await mkdir(join(dir, "ui", folder), { recursive: true });
  const accountsModule = join(dir, "ui", "dist", "console-accounts.js");
  const accountsCli = join(dir, "ui", "scripts", "console-accounts.mjs");
  await cp(new URL("../dist/console-accounts.js", import.meta.url), accountsModule);
  await cp(new URL("../scripts/console-accounts.mjs", import.meta.url), accountsCli);
  await cp(new URL("../package.json", import.meta.url), join(dir, "ui", "package.json"));
  const { loadConfiguredConsoleAdmin } = await import(pathToFileURL(accountsModule).href);
  assert.equal(loadConfiguredConsoleAdmin({}), undefined);
  assert.throws(() => loadConfiguredConsoleAdmin({ ORIGENCE_UI_DEPLOYMENT_ADMIN_KEY: adminKey, ORIGENCE_UI_ACCOUNTS_DB: join(dir, "wrong-path.db") }), { code: "ENOENT" });

  const ui = await listen(createUiServer({ apiBaseUrl: "http://127.0.0.1:1" }), t);
  assert.deepEqual(await (await fetch(ui + sessionPath)).json(), {
    mode: "account", session: null, setupRequired: true,
  });
  const signIn = (origin, credentials) => fetch(origin + sessionPath, {
    method: "POST",
    headers: { Origin: origin, "Content-Type": "application/json" },
    body: JSON.stringify(credentials),
  });
  assert.equal((await signIn(ui, { key: "fixture-key" })).status, 400);
  const credentials = { username: "admin", password: adminPassword };
  assert.equal((await signIn(ui, credentials)).status, 503);

  const env = { ...process.env };
  delete env.ORIGENCE_UI_ACCOUNTS_DB;
  execFileSync(process.execPath, [accountsCli, "set-password"], {
    cwd: dir, env, input: credentials.password + "\n",
  });
  const administrator = loadConfiguredConsoleAdmin({ ORIGENCE_UI_DEPLOYMENT_ADMIN_KEY: adminKey });
  const upstream = await listen(createServer((req, res) => {
    assert.equal(req.url, "/admin/deployment/me");
    assert.equal(req.headers.authorization, `Bearer ${adminKey}`);
    res.end(JSON.stringify({ role: "deployment_admin" }));
  }), t);
  const configured = await listen(createUiServer({ apiBaseUrl: upstream, administrator }), t);
  const login = await signIn(configured, credentials);
  assert.equal(login.status, 200);
  assert.equal((await login.json()).session.account, credentials.username);
});

test("direct UI startup loads shared configuration with UI and environment overrides", { timeout: 20000 }, async (t) => {
  const root = await mkdtemp(join(tmpdir(), "origence-console-startup-"));
  const dataDir = join(root, "configured data 中文");
  const uiDir = join(root, "ui");
  const children = [];
  t.after(async () => {
    for (const { child, closed } of children) {
      child.kill();
      await closed;
    }
    await rm(root, { recursive: true, force: true });
  });
  await mkdir(dataDir);
  await mkdir(uiDir);
  await cp(new URL("../dist", import.meta.url), join(uiDir, "dist"), { recursive: true });
  await cp(new URL("../package.json", import.meta.url), join(uiDir, "package.json"));
  await writeFile(join(dataDir, "deployment-admin.key"), adminKey + "\n", { mode: 0o600 });
  const upstream = await listen(createServer((req, res) => {
    assert.equal(req.url, "/admin/deployment/me");
    assert.equal(req.headers.authorization, `Bearer ${adminKey}`);
    res.end(JSON.stringify({ role: "deployment_admin" }));
  }), t);
  await writeFile(join(root, ".env"), `OC_DATA_DIR="configured data 中文"\nORIGENCE_API_BASE_URL=${upstream}\n`);
  const env = { ...process.env };
  delete env.OC_DATA_DIR;
  delete env.ORIGENCE_API_BASE_URL;
  delete env.ORIGENCE_UI_ACCOUNTS_DB;
  delete env.ORIGENCE_UI_DEPLOYMENT_ADMIN_KEY;
  delete env.ORIGENCE_UI_ORIGIN;

  async function startUi(uiEnv) {
    const reservation = createServer();
    reservation.listen(0, "127.0.0.1");
    await once(reservation, "listening");
    const { port } = reservation.address();
    await new Promise((resolve) => reservation.close(resolve));
    const child = spawn(process.execPath, ["dist/server.js", "--host", "127.0.0.1", "--port", String(port)], {
      cwd: uiDir, env: uiEnv, stdio: ["ignore", "pipe", "inherit"],
    });
    const closed = once(child, "close");
    children.push({ child, closed });
    await Promise.race([
      once(child.stdout, "data"),
      closed.then(([code]) => { throw new Error(`UI exited before listening (${code})`); }),
    ]);
    return `http://127.0.0.1:${port}`;
  }

  const origin = await startUi(env);
  const login = await fetch(origin + sessionPath, {
    method: "POST",
    headers: { Origin: origin, "Content-Type": "application/json" },
    body: JSON.stringify({ username: "admin", password: "123" }),
  });
  assert.equal(login.status, 200);
  assert.equal((await login.json()).mode, "deployment");
  assert.deepEqual(await readdir(dataDir), ["deployment-admin.key"]);

  await writeFile(join(uiDir, ".env"), "OC_DATA_DIR=missing-data\n");
  const overridden = await startUi(env);
  assert.equal((await (await fetch(overridden + sessionPath)).json()).setupRequired, true);
  const explicit = await startUi({ ...env, OC_DATA_DIR: dataDir });
  const explicitLogin = await fetch(explicit + sessionPath, {
    method: "POST",
    headers: { Origin: explicit, "Content-Type": "application/json" },
    body: JSON.stringify({ username: "admin", password: "123" }),
  });
  assert.equal(explicitLogin.status, 200);
  const disabled = await startUi({ ...env, OC_DATA_DIR: dataDir, ORIGENCE_UI_DEPLOYMENT_ADMIN_KEY: "" });
  assert.deepEqual(await (await fetch(disabled + sessionPath)).json(), {
    mode: "account", session: null, setupRequired: true,
  });
});

test("the fixed admin password is limited to a loopback console and local API", async (t) => {
  await assert.rejects(hashConsolePassword("123"), /at least 15 characters/);
  const db = await accountDatabase(t);
  execFileSync(process.execPath, ["scripts/console-accounts.mjs", "--db", db, "set-local-admin-password"], {
    cwd: new URL("../", import.meta.url),
  });
  const administrator = loadConfiguredConsoleAdmin({ ORIGENCE_UI_ACCOUNTS_DB: db, ORIGENCE_UI_DEPLOYMENT_ADMIN_KEY: adminKey });
  let administratorChecks = 0;
  const upstream = await listen(createServer((req, res) => {
    assert.equal(req.url, "/admin/deployment/me");
    assert.equal(req.headers.authorization, `Bearer ${adminKey}`);
    administratorChecks++;
    res.end(JSON.stringify({ role: "deployment_admin" }));
  }), t);
  const signIn = (origin) => fetch(origin + sessionPath, {
    method: "POST",
    headers: { Origin: origin, "Content-Type": "application/json" },
    body: JSON.stringify({ username: "admin", password: "123" }),
  });
  const local = await listen(createUiServer({ apiBaseUrl: upstream, administrator }), t);
  const login = await signIn(local);
  assert.equal(login.status, 200);
  assert.equal((await login.json()).mode, "deployment");
  const wildcard = await listen(createUiServer({ apiBaseUrl: upstream, administrator }), t, "0.0.0.0");
  assert.equal((await signIn(wildcard)).status, 401);
  const publicOrigin = "https://console.example.test";
  const external = await listen(createUiServer({ apiBaseUrl: upstream, publicOrigin, administrator }), t);
  const publicLogin = await new Promise((resolve, reject) => {
    const req = request(external + sessionPath, { method: "POST",
      headers: { Host: new URL(publicOrigin).host, Origin: publicOrigin, "Content-Type": "application/json" },
    }, (res) => {
      res.resume();
      res.once("end", () => resolve(res.statusCode));
    });
    req.once("error", reject);
    req.end(JSON.stringify({ username: "admin", password: "123" }));
  });
  assert.equal(publicLogin, 401);
  const remoteApi = await listen(createUiServer({ apiBaseUrl: "https://api.example.test", administrator }), t);
  assert.equal((await signIn(remoteApi)).status, 401);
  assert.equal(administratorChecks, 1);
});

test("a workspace Key signs in without an account and stays scoped after reload", async (t) => {
  const key = "oc_" + "a".repeat(64);
  const name = "研发工作区";
  let active = true;
  let listedWorkspace = a;
  const seen = [];
  const upstream = await listen(createServer((req, res) => {
    seen.push(req.url);
    res.setHeader("Content-Type", "application/json");
    if (!active || req.headers.authorization !== `Bearer ${key}`) {
      res.statusCode = 401;
      return res.end("{}");
    }
    if (req.url === "/v1/workspaces") {
      return res.end(JSON.stringify({ workspaces: [{ workspace_id: listedWorkspace, name, role: "workspace", is_default: true }] }));
    }
    res.end(JSON.stringify({ id: b, workspace_id: a, role: "workspace" }));
  }), t);
  const ui = await listen(createUiServer({ apiBaseUrl: upstream }), t);
  const signedIn = await fetch(ui + sessionPath, {
    method: "POST",
    headers: { Origin: ui, "Content-Type": "application/json" },
    body: JSON.stringify({ workspace_key: key }),
  });
  assert.equal(signedIn.status, 200);
  const cookie = signedIn.headers.get("Set-Cookie").split(";")[0];
  const payload = await signedIn.text();
  assert.ok(!payload.includes(key) && !cookie.includes(key));
  const { mode, session } = JSON.parse(payload);
  assert.equal(mode, "workspace");
  assert.deepEqual(session.workspaces, [{ id: b, workspace_id: a, role: "workspace", name }]);
  assert.deepEqual(seen.sort(), ["/v1/whoami", "/v1/workspaces"]);
  const request = (path, workspace = a, method = "GET", body) => fetch(ui + path, {
    method,
    headers: {
      Cookie: cookie, "X-Origence-Session": session.binding, "X-Origence-Workspace": workspace,
      ...(body === undefined ? {} : { Origin: ui, "Content-Type": "application/json", "Idempotency-Key": "console-fixture" }),
    },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  assert.equal((await request("/api/v1/assets", b)).status, 403);
  assert.equal((await request("/api/admin/keys")).status, 404);
  assert.equal((await request("/api/admin/deployment/workspaces")).status, 403);
  assert.equal((await fetch(`${ui}/api/admin/deployment/global-knowledge/${a}/review`, {
    method: "POST",
    headers: { Origin: ui, Cookie: cookie, "X-Origence-Session": session.binding, "Content-Type": "application/json" },
    body: JSON.stringify({ decision: "approve" }),
  })).status, 403);
  assert.equal((await request("/api/v1/assets")).status, 200);
  const drafts = "/api/v1/memory-promotions";
  const draft = `${drafts}/${b}`;
  for (const [method, path, body] of [
    ["POST", drafts, { knowledge_base_id: a, disclosure_confirmed: true, sources: [] }],
    ["GET", draft],
    ["PUT", draft, { expected_revision: 1, title: "Approved draft", markdown: "Fixture edit" }],
    ["POST", `${draft}/review`, { expected_revision: 2, action: "publish" }],
  ]) {
    assert.equal((await request(path, a, method, body)).status, 200);
    assert.equal(seen.at(-1), path.slice(4));
  }
  const beforeDenied = seen.length;
  assert.equal((await request(`/api/admin/deployment/workspaces/${a}/memory-promotions/${b}/review`,
    a, "POST", { expected_revision: 2, approve: true })).status, 403);
  assert.equal((await request(draft, a, "DELETE")).status, 404);
  assert.equal(seen.length, beforeDenied);
  assert.deepEqual((await (await request(sessionPath)).json()).session, session);
  listedWorkspace = b;
  assert.equal((await request(sessionPath)).status, 502);
  listedWorkspace = a;
  active = false;
  assert.equal((await request("/api/v1/assets")).status, 401);
  assert.equal((await (await request(sessionPath)).json()).session, null);
});

test("administrator account sessions survive reload and enforce revocation and sign-out", async (t) => {
  let active = true;
  const seen = [];
  const upstream = await listen(createServer((req, res) => {
    assert.equal(req.headers.authorization, `Bearer ${adminKey}`);
    seen.push([req.method, req.url]);
    assert.equal(req.headers.cookie, undefined);
    if (!active) {
      res.statusCode = 401;
      return res.end("{}");
    }
    res.end(JSON.stringify(req.url === "/admin/deployment/me" ? { role: "deployment_admin" } : { items: [] }));
  }), t);
  const administrator = { passwordHash: await hashConsolePassword(adminPassword), deploymentAuthorization: `Bearer ${adminKey}` };
  const ui = await listen(createUiServer({ apiBaseUrl: upstream, administrator }), t);
  const signIn = (data, origin = ui) => fetch(ui + sessionPath, {
    method: "POST", headers: { Origin: origin, "Content-Type": "application/json" }, body: JSON.stringify(data),
  });
  const credentials = { username: "admin", password: adminPassword };
  assert.equal((await signIn({ deployment_key: adminKey })).status, 400);
  assert.equal((await signIn({ ...credentials, username: "member" })).status, 401);
  assert.equal((await signIn({ ...credentials, password: "incorrect" })).status, 401);
  assert.equal((await signIn(credentials, "https://another.example")).status, 403);
  const login = await signIn(credentials);
  assert.equal(login.status, 200);
  const cookieHeader = login.headers.get("set-cookie");
  assert.match(cookieHeader, /Path=\/api; Max-Age=28800; HttpOnly; SameSite=Strict/);
  const cookie = cookieHeader.split(";")[0];
  const payload = await login.text();
  assert.ok(!payload.includes(adminKey) && !cookie.includes(adminKey));
  const profile = JSON.parse(payload);
  assert.equal(profile.mode, "deployment");
  assert.deepEqual(profile.session.workspaces, []);
  const headers = { Cookie: cookie, "X-Origence-Session": profile.session.binding };
  const resume = () => fetch(ui + sessionPath, { headers });
  assert.deepEqual(await (await resume()).json(), profile);
  const adminPath = ui + "/api/admin/deployment/workspaces";
  assert.equal((await fetch(adminPath, { headers })).status, 200);
  const draft = `/admin/deployment/workspaces/${a}/memory-promotions/${b}`;
  assert.equal((await fetch(ui + "/api" + draft, { headers })).status, 200);
  assert.equal((await fetch(ui + "/api" + draft + "/review", {
    method: "POST",
    headers: { ...headers, Origin: ui, "Content-Type": "application/json" },
    body: JSON.stringify({ expected_revision: 1, approve: true }),
  })).status, 200);
  assert.deepEqual(seen.slice(-2), [["GET", draft], ["POST", draft + "/review"]]);
  assert.equal((await fetch(ui + "/api/v1/assets", { headers: { ...headers, "X-Origence-Workspace": a } })).status, 403);
  active = false;
  assert.equal((await fetch(adminPath, { headers })).status, 401);
  assert.equal((await (await resume()).json()).session, null);
  const logout = await fetch(ui + sessionPath, { method: "DELETE", headers: { Origin: ui, Cookie: cookie } });
  assert.match(logout.headers.get("set-cookie"), /Max-Age=0/);
  assert.equal((await fetch(adminPath, { headers })).status, 401);
});

test("admin password replacement and installer rollback persist across reopen", async (t) => {
  const database = await accountDatabase(t);
  const configured = () => loadConfiguredConsoleAdmin({
    ORIGENCE_UI_ACCOUNTS_DB: database, ORIGENCE_UI_DEPLOYMENT_ADMIN_KEY: adminKey,
  });
  const original = await hashConsolePassword(adminPassword);
  const replacement = await hashConsolePassword(newAdminPassword);
  setConsoleAdminPassword(database, original);
  prepareConsoleAccounts(database);
  setConsoleAdminPassword(database, replacement);
  const db = new DatabaseSync(database, { readOnly: true });
  try {
    const rows = db.prepare("SELECT username, password_hash FROM oc_console_accounts").all();
    assert.deepEqual(rows.map(row => ({ ...row })), [{ username: "admin", password_hash: replacement }]);
  } finally {
    db.close();
  }
  assert.deepEqual(configured(), { passwordHash: replacement, deploymentAuthorization: `Bearer ${adminKey}` });
  removeConsoleAdmin(database);
  assert.throws(configured, /requires a valid admin password/);
});
