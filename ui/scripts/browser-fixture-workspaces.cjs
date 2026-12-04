const { execFileSync } = require("node:child_process");
const { join } = require("node:path");

function seedWorkspace(directory, name, sameTenantAs) {
  const python = process.env.PYTHON ?? (process.platform === "win32" ? "python" : "python3");
  return JSON.parse(execFileSync(python, [join(__dirname, "../../tools/native_fixture.py")], {
    input: JSON.stringify({ fixture: "workspace", name, same_tenant_as: sameTenantAs }),
    env: { ...process.env, OC_DATA_DIR: directory },
    encoding: "utf8",
  }));
}

const memberKey = "oc_" + "a".repeat(64);

function workspaceIdentity(path, workspaceId, keyId = workspaceId) {
  const workspace = { workspace_id: workspaceId, role: "workspace" };
  if (path === "/v1/whoami") return { ...workspace, id: keyId };
  if (path === "/v1/workspaces")
    return { workspaces: [{ ...workspace, name: "合成工作区", is_default: true }] };
}

async function signInWithKey(page, key = memberKey, interaction = "keyboard") {
  await page.getByLabel("访问 Key", { exact: true }).fill(key);
  const login = page.getByRole("button", { name: "使用 Key 登录", exact: true });
  if (interaction === "touch") await login.tap();
  else if (interaction === "mouse") await login.click();
  else await login.press("Enter");
}

module.exports = { memberKey, seedWorkspace, signInWithKey, workspaceIdentity };
