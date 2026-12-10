"""Run the installer against native Claude Code, the HTTP API and the built console."""
import argparse
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import sys
import time
from urllib.request import Request, urlopen
import uuid

from mcp_smoke import fixture_directory, isolated_env, require, sanitized
from plugin_smoke import codex_session, tool_value

REPO = Path(__file__).resolve().parents[1]
WINDOWS = os.name == "nt"
PLUGIN = "origence@origence-tools"
SETUP = REPO / "bin" / ("origence-setup.cmd" if WINDOWS else "origence-setup")
DEPLOY = REPO / "bin" / ("origence-deploy.cmd" if WINDOWS else "origence-deploy")
VARIABLES = ("OC_API_KEY", "OC_SERVER_URL", "OC_WORKSPACE_ID", "OC_TURN_SYNC_PROJECT", "Path")


def port(preferred=0):
    with socket.socket() as reserved:
        try:
            reserved.bind(("127.0.0.1", preferred))
        except OSError:
            reserved.bind(("127.0.0.1", 0))
        return reserved.getsockname()[1]


def request(url, *, payload=None, headers=None, method=None):
    headers = dict(headers or {})
    if payload is not None:
        headers["Content-Type"] = "application/json"
    body = None if payload is None else json.dumps(payload).encode()
    with urlopen(Request(url, data=body, headers=headers, method=method), timeout=15) as response:
        return (json.load(response) if response.status != 204 else None), response.headers


def registry_values():
    import winreg
    with winreg.CreateKey(winreg.HKEY_CURRENT_USER, "Environment") as key:
        values = {}
        for name in VARIABLES:
            try:
                values[name] = winreg.QueryValueEx(key, name)
            except FileNotFoundError:
                values[name] = None
    return values


def set_registry_workspace_key(entry):
    import winreg
    with winreg.CreateKey(winreg.HKEY_CURRENT_USER, "Environment") as key:
        if entry is not None:
            winreg.SetValueEx(key, "OC_API_KEY", 0, entry[1], entry[0])
        else:
            try:
                winreg.DeleteValue(key, "OC_API_KEY")
            except FileNotFoundError:
                pass


def fresh_windows_environment():
    import ctypes
    from ctypes import wintypes
    kernel = ctypes.windll.kernel32
    advapi = ctypes.windll.advapi32
    userenv = ctypes.windll.userenv
    kernel.GetCurrentProcess.restype = wintypes.HANDLE
    kernel.CloseHandle.argtypes = (wintypes.HANDLE,)
    advapi.OpenProcessToken.argtypes = (wintypes.HANDLE, wintypes.DWORD, ctypes.POINTER(wintypes.HANDLE))
    userenv.CreateEnvironmentBlock.argtypes = (ctypes.POINTER(ctypes.c_void_p), wintypes.HANDLE, wintypes.BOOL)
    userenv.DestroyEnvironmentBlock.argtypes = (ctypes.c_void_p,)
    token = wintypes.HANDLE()
    block = ctypes.c_void_p()
    require(advapi.OpenProcessToken(kernel.GetCurrentProcess(), 0x000A, ctypes.byref(token)),
            "Cannot open Windows test account token")
    try:
        require(userenv.CreateEnvironmentBlock(ctypes.byref(block), token, False),
                "Cannot load a new Windows user environment")
        try:
            variables = {}
            offset = block.value
            while entry := ctypes.wstring_at(offset):
                if not entry.startswith("="):
                    name, value = entry.split("=", 1)
                    variables[name.upper()] = value
                offset += len(entry.encode("utf-16-le")) + 2
            return variables
        finally:
            userenv.DestroyEnvironmentBlock(block)
    finally:
        kernel.CloseHandle(token)


def installer(env, commands, forbidden, expected=0, *, entry=None, cwd=REPO, text_output=False):
    entry = entry or ["node", str(REPO / "tools/install.mjs")]
    # On Windows the public launcher is a .cmd file. Its test arguments are fixture values.
    shell = WINDOWS and entry[0].lower().endswith(".cmd")
    child = subprocess.run([*entry, *commands], env=env, cwd=cwd, shell=shell,
                           creationflags=subprocess.CREATE_NO_WINDOW if WINDOWS else 0,
                           capture_output=True, text=True, encoding="utf-8", timeout=150)
    sanitized(child.stdout + child.stderr, forbidden)
    require(child.returncode == expected, "Unexpected installer result: " + (child.stdout + child.stderr)[-3000:])
    if text_output:
        return child.stdout, child.stderr
    return {item["step"]: item for line in child.stdout.splitlines() if line
            for item in [json.loads(line)]}


def interactive_installer(env, commands, prompts, forbidden, expected=0, *, cwd=REPO, script="install.mjs", tty=False):
    # Drive the real prompts and output selection without depending on a Windows or Unix PTY.
    terminal = """
import { PassThrough } from "node:stream";
import { pathToFileURL } from "node:url";
const replies = JSON.parse(process.env.ORIGENCE_TEST_PROMPTS);
delete process.env.ORIGENCE_TEST_PROMPTS;
if (process.env.ORIGENCE_TEST_TERMINAL === "1") process.stdout.isTTY = true;
const input = new PassThrough();
input.isTTY = true;
Object.defineProperty(process, "stdin", { value: input });
const write = process.stderr.write.bind(process.stderr);
process.stderr.write = (chunk, ...args) => {
    if (replies.length && String(chunk).includes(replies[0][0])) {
        const [, answer] = replies.shift();
        if (answer !== null) setImmediate(() => input.write(answer + "\\r"));
    }
    return write(chunk, ...args);
};
await import(pathToFileURL(process.argv[1]).href);
if (replies.length) {
    write("Expected installer prompt was not reached.\\n");
    process.exitCode = 2;
}
"""
    entry = ["node", "--input-type=module", "--eval", terminal, "--", str(REPO / "tools" / script)]
    return installer(dict(env, ORIGENCE_TEST_PROMPTS=json.dumps(prompts), ORIGENCE_TEST_TERMINAL=str(int(tty))),
                     commands, forbidden, expected, entry=entry, cwd=cwd, text_output=tty and "--json" not in commands)


def check_hook(project, env, credentials, archive_project):
    ui = credentials["ui"]
    profile, session = request(ui + "/api/console/session", headers={"Origin": ui}, payload={
        "workspace_key": credentials["token"],
    })
    workspace = credentials["workspace_id"]
    require(profile["session"]["workspaces"][0]["workspace_id"] == workspace,
            "The console login confirmed another workspace")
    headers = {"Cookie": session["Set-Cookie"].split(";")[0], "X-Origence-Workspace": workspace,
               "X-Origence-Session": profile["session"]["binding"]}
    hook_env = dict(env, OC_API_KEY=credentials["token"], OC_SERVER_URL=credentials["endpoint"],
                    OC_WORKSPACE_ID=workspace, OC_TURN_SYNC_PROJECT=archive_project,
                    CLAUDE_PLUGIN_DATA=str(Path(archive_project).parent / "plugin data"))
    session_event = {"session_id": str(uuid.uuid4()), "cwd": str(project)}

    def invoke_hook(kind, **fields):
        payload = dict(session_event, hook_event_name=kind, **fields)
        hook = REPO / "plugins" / "origence" / "hooks" / "entry.mjs"
        child = subprocess.run(["node", "--disable-warning=ExperimentalWarning", str(hook), "claude-code"], cwd=project,
                               env=hook_env, input=json.dumps(payload), text=True, capture_output=True,
                               timeout=20, check=True)
        sanitized(child.stdout + child.stderr, [credentials["token"], credentials["deployment_admin_key"]])
        require("Origence turn sync:" not in child.stderr, "The archive Hook reported a local queue failure")

    prompt_id = str(uuid.uuid4())
    question, answer = "Installer synthetic question", "Installer synthetic answer"
    invoke_hook("UserPromptSubmit", prompt_id=prompt_id, prompt=question)
    invoke_hook("Stop", prompt_id=prompt_id, last_assistant_message=answer)
    request(ui + "/api/console/session", headers=dict(headers, Origin=ui), method="DELETE")
    api = credentials["endpoint"]
    auth = {"Authorization": "Bearer " + credentials["token"], "X-Origence-Workspace": workspace}
    session, _ = request(api + "/v1/session", headers=auth)
    turns_url = api + "/v1/sessions/" + session["session_id"] + "/turns"
    deadline = time.monotonic() + 35
    while True:
        page, _ = request(turns_url, headers=auth)
        if page["turns"] or time.monotonic() >= deadline:
            break
        time.sleep(0.1)
    require(len(page["turns"]) == 1,
            f"Expected one background-archived private turn, found {len(page['turns'])}")
    turn = page["turns"][0]
    require(turn["question"] == question and turn["answer"] == answer, "The archived turn did not round-trip")
    return {"question": question, "answer": answer}


def check_browser(env, credentials, turn, forbidden):
    info = {name: credentials[name] for name in ("ui", "token")}
    child = subprocess.run(["node", str(REPO / "ui/scripts/check-installer-browser.cjs")],
                           env=env, input=json.dumps(dict(info, turn=turn)), capture_output=True,
                           encoding="utf-8", timeout=45)
    sanitized(child.stdout + child.stderr, forbidden)
    require(child.returncode == 0, child.stderr[-2000:])
    print(child.stdout.strip())


def check_codex(codex, project, env, credentials, forbidden):
    project.mkdir()
    with codex_session(str(codex), project, env, forbidden) as (rpc, thread):
        entries = rpc("mcpServerStatus/list", {"threadId": thread})["data"]
        require(sum(item["name"] == "origence" for item in entries) == 1,
                "Codex must load exactly one Origence MCP endpoint")
        result = tool_value(rpc("mcpServer/tool/call", {
            "server": "origence", "tool": "context_session", "threadId": thread, "arguments": {},
        }))
        require(result["workspace_id"] == credentials["workspace_id"], "Codex resolved the wrong workspace")


def codeagent_cli(codeagent, arguments, env, cwd):
    # A CodeAgent launcher may be a Windows batch file; run it through the shell.
    command = [str(codeagent), *arguments]
    shell = WINDOWS and str(codeagent).lower().endswith((".cmd", ".bat"))
    return subprocess.run(subprocess.list2cmdline(command) if shell else command, cwd=cwd, env=env,
                           shell=shell, creationflags=subprocess.CREATE_NO_WINDOW if WINDOWS else 0,
                           capture_output=True, encoding="utf-8", timeout=90)


def check_codeagent(codeagent, root, env, endpoint, token, workspace, forbidden):
    # Setup registers a user-scope CodeAgent HTTP MCP entry whose stored header
    # keeps the ${OC_API_KEY} reference and expands it at connection time.
    connect = dict(env, OC_API_KEY=token, OC_SERVER_URL=endpoint, OC_WORKSPACE_ID=workspace)
    setup = ["install", "--agent", "codeagent", "--from-env", "--codeagent", str(codeagent)]
    begin = codeagent_cli(codeagent, ["mcp", "list"], env, root)
    sanitized(begin.stdout + begin.stderr, forbidden)
    require(begin.returncode == 0 and not [line for line in begin.stdout.splitlines() if line.startswith("origence:")],
            "CodeAgent must start without an Origence MCP entry")
    first = installer(connect, setup, forbidden, cwd=root)
    require(first["whoami"]["status"] == "success" and first["codeagent"]["status"] == "success"
            and first["installation"]["detail"]["agents"] == ["codeagent"]
            and first["installation"]["detail"]["private_turn_sync"] is False
            and first["turn-sync"]["status"] == "skipped",
            "CodeAgent setup must connect retrieval only, without private turn archiving")
    listing = codeagent_cli(codeagent, ["mcp", "list"], connect, root)
    sanitized(listing.stdout + listing.stderr, forbidden)
    entry = [line for line in listing.stdout.splitlines() if line.startswith("origence:")]
    require(len(entry) == 1 and endpoint + "/mcp" in entry[0] and "Connected" in entry[0],
            "CodeAgent must list one connected Origence HTTP endpoint")
    stored = json.loads((root / ".cac.json").read_text(encoding="utf8"))["mcpServers"]["origence"]
    require(stored["type"] == "http" and stored["url"] == endpoint + "/mcp"
            and stored["headers"]["Authorization"] == "Bearer ${OC_API_KEY}",
            "CodeAgent must store the credential reference instead of the key")
    second = installer(connect, setup, forbidden, cwd=root)
    require(second["codeagent"]["status"] == "success", "A CodeAgent setup rerun must stay connected")
    listing = codeagent_cli(codeagent, ["mcp", "list"], connect, root)
    sanitized(listing.stdout + listing.stderr, forbidden)
    require(len([line for line in listing.stdout.splitlines() if line.startswith("origence:")]) == 1,
            "A CodeAgent setup rerun must not duplicate the entry")
    removed = installer(env, ["uninstall"], forbidden, cwd=root)
    require(removed["uninstall"]["status"] == "success", "CodeAgent uninstall failed")
    gone = codeagent_cli(codeagent, ["mcp", "list"], env, root)
    sanitized(gone.stdout + gone.stderr, forbidden)
    require(gone.returncode == 0 and not [line for line in gone.stdout.splitlines() if line.startswith("origence:")],
            "CodeAgent uninstall must remove its owned entry")


def smoke(binary, claude, codex, root, browser, codeagent):
    env = isolated_env(str(root))
    env.pop("OC_DATA_DIR", None)
    env.update(HOME=str(root), USERPROFILE=str(root), LOCALAPPDATA=str(root), APPDATA=str(root),
               CLAUDE_CONFIG_DIR=str(root / "claude config"), CODEX_HOME=str(root / "codex config"),
               OC_WORKSPACE_ID=str(uuid.uuid4()), CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC="1",
               DISABLE_TELEMETRY="1")
    Path(env["CODEX_HOME"]).mkdir()
    env.pop("ZDOTDIR", None)
    state = root / ("Origence" if WINDOWS else ".origence") / "installer" / "state.json"
    env["ORIGENCE_UI_ACCOUNTS_DB"] = str(root / "unused-console-accounts.db")
    rc = root / ".bashrc"
    previous_shell = "export OC_API_KEY=prior-shell-value\n# unrelated edit"
    registry_before = registry_values() if WINDOWS else None
    if not WINDOWS:
        rc.write_text(previous_shell, encoding="utf-8")
    data = root / "instance data"
    output = root / "private credentials 验收.json"
    ui_port = port(3000)
    endpoint = f"http://127.0.0.1:{port()}"
    while endpoint.endswith(f":{ui_port}"):
        endpoint = f"http://127.0.0.1:{port()}"
    deploy_args = ["--endpoint", endpoint, "--ui-port", str(ui_port), "--data-dir", str(data),
                   "--origence", str(binary)]
    setup_args = ["--agent", "both", "--claude", str(claude), "--codex", str(codex)]
    deploy_cmd = [str(DEPLOY)]
    setup_cmd = [str(SETUP)]
    project = root / "Claude synthetic project"
    (project / ".git").mkdir(parents=True)
    (project / ".git" / "HEAD").write_text("ref: refs/heads/main\n", encoding="utf-8")
    subdir = project / "subdir"
    subdir.mkdir()
    forbidden = []
    try:
        alone = installer(env, ["uninstall"], [], entry=setup_cmd, cwd=root)
        require(alone["uninstall"]["status"] == "skipped", "Empty setup must be a no-op")
        overlap = installer(env, ["install", "--turn-sync-all-projects", "--no-turn-sync"], [],
                            expected=1, entry=setup_cmd, cwd=root)
        require("Choose one" in overlap["installation"]["detail"] and not state.exists(),
                "Conflicting archive modes must fail before setup saves settings")
        stdout, stderr = interactive_installer(
            env, ["install", *deploy_args, "--origence", str(root / "missing" / "origence")], [], [],
            expected=1, cwd=root, script="deploy.mjs", tty=True)
        require(not stdout.strip() and "Error: The requested Origence executable could not be found" in stderr
                and "--origence" in stderr and not data.exists(),
                "Missing Origence executable must produce a terminal diagnostic before creating a workspace")
        invalid = "invalid-installer-fixture-key"
        unreachable = installer(dict(env, OC_SERVER_URL=endpoint, OC_API_KEY=invalid),
                                ["install", "--from-env", *setup_args], [invalid],
                                expected=1, entry=setup_cmd, cwd=root)
        require("could not reach" in unreachable["installation"]["detail"] and not data.exists() and not state.exists(),
                "Agent setup against an unreachable API must not deploy a service or save state")
        initial = interactive_installer(env, ["install", "--json", *deploy_args, "--credentials-file", str(output)],
                                        [], forbidden, cwd=root, script="deploy.mjs", tty=True)
        credentials = json.loads(output.read_text(encoding="utf-8"))
        forbidden = [credentials["deployment_admin_key"]]
        sanitized(initial, forbidden)
        require(credentials["login_mode"] == "deployment" and credentials["role"] == "deployment_admin"
                and "token" not in credentials and credentials["username"] == "admin" and credentials["password"] == "123"
                and "password" not in initial["installation"]["detail"]
                and initial["deployment-admin-session"]["status"] == "success",
                "Fresh startup must register an administrator without provisioning a workspace")
        stdout, stderr = interactive_installer(env, ["install", *deploy_args], [], forbidden,
                                               cwd=root, script="deploy.mjs", tty=True)
        lines = [" ".join(line.split()) for line in stdout.splitlines()]
        require("Origence deployment ready" in stdout and credentials["ui"] in stdout and endpoint in stdout
                and "Administrator account" in stdout and f"Password {credentials['password']}" in lines
                and "origence-setup" in stdout and "verifying sign-in" in stderr,
                "Terminal deployment must show where to sign in and how to connect an Agent")
        admin = {"Authorization": "Bearer " + credentials["deployment_admin_key"]}
        created, _ = request(endpoint + "/admin/deployment/workspaces/" + str(uuid.uuid4()),
                             payload={"name": "Installer synthetic"}, headers=admin, method="PUT")
        credentials.update(token=created["key"]["token"], workspace_id=created["workspace_id"])
        forbidden.append(credentials["token"])
        initial_env = dict(env, OC_SERVER_URL=endpoint, OC_API_KEY=credentials["token"])
        first = installer(initial_env, ["install", "--from-env", "--force"],
                          forbidden, entry=deploy_cmd, cwd=root)
        require(first["whoami"]["detail"]["role"] == "workspace"
                and first["console-session"]["status"] == "success", "Existing workspace must support console sign-in")
        config = json.loads(state.read_text(encoding="utf-8"))["deploy"]["config"]
        require(config["password"] == "123", "Forced local setup must retain the fixed admin password")
        require((state.parent / "console-accounts.db").is_file()
                and not Path(env["ORIGENCE_UI_ACCOUNTS_DB"]).exists(),
                "Fresh deployment must use its managed console account database")
        require("claude-code" not in first and "codex" not in first and "agent" not in json.loads(state.read_text(encoding="utf-8")),
                "Deployment must not configure either agent")
        if WINDOWS:
            require(registry_values() == registry_before, "Deployment must leave the registry environment alone")
        else:
            require(output.stat().st_mode & 0o077 == 0 and rc.read_text(encoding="utf-8") == previous_shell,
                    "Deployment must protect exported credentials and leave shell config alone")
        env_key = dict(env, OC_SERVER_URL=endpoint, OC_API_KEY=credentials["token"])
        deployed = json.loads(state.read_text(encoding="utf-8"))["deploy"]
        second = installer(env_key, ["install", "--from-env"], forbidden, entry=deploy_cmd, cwd=root)
        require(second["api"]["status"] == second["ui"]["status"] == "skipped" and
                second["console-session"]["detail"] == first["console-session"]["detail"],
                "Deployment rerun must reuse its API and console")
        failure = installer(dict(env_key, OC_API_KEY=invalid), ["install", "--from-env", *setup_args],
                            [*forbidden, invalid], expected=1, entry=setup_cmd, cwd=root)
        require("401" in failure["installation"]["detail"], "Rejected key must yield an actionable 401")

        # The console is already listening. Agent setup only needs the API.
        if WINDOWS:
            set_registry_workspace_key(None)
        claude_only = interactive_installer(env, ["install", "--json", "--endpoint", endpoint, "--agent", "claude",
                                                  "--claude", str(claude)],
                                            [("Workspace API key: ", credentials["token"])], forbidden, cwd=subdir,
                                            tty=True)
        require("claude-code" in claude_only and "codex" not in claude_only,
                "Selecting Claude must leave Codex untouched")
        require(claude_only["installation"]["detail"]["private_turn_sync"] is True,
                "Setup with a writable Key must enable private turn archiving")
        destination = {"scope": "all-projects", "workspace_name": "Installer synthetic",
                       "workspace_id": credentials["workspace_id"]}
        split = json.loads(state.read_text(encoding="utf-8"))
        require(claude_only.get("turn-sync", {}).get("detail") == destination
                and split["agent"]["config"]["turnSyncProject"] == "*",
                "Fresh setup must default to all directories and name the destination workspace")
        if WINDOWS:
            sanitized(split["agent"], forbidden)
        legacy = {"version": 1, **split["deploy"],
                  **{name: split["agent"][name] for name in ("claude", "shell", "registry") if name in split["agent"]}}
        rerun_env, source_flags = env_key, ["--from-env"]
        if WINDOWS:
            previous = "prior-synthetic-workspace-key"
            legacy["registry"]["OC_API_KEY"] = {
                "before": {"value": previous, "kind": "String"},
                "installed": {"value": credentials["token"], "kind": "String"},
            }
            rerun_env, source_flags = dict(env, OC_API_KEY=invalid), []
            forbidden = [*forbidden, previous, invalid]
        state.write_text(json.dumps(legacy), encoding="utf-8")
        connected = installer(rerun_env, ["install", *source_flags, *setup_args, "--turn-sync-project", str(subdir)],
                              forbidden, entry=setup_cmd, cwd=root)
        require(connected["http-mcp"]["status"] == "success" and connected["claude-code"]["status"] == "success"
                and connected["codex"]["status"] == "success" and "ui" not in connected and "api" not in connected,
                "Agent setup must connect both clients without starting a UI or an API")
        replay = json.loads(state.read_text(encoding="utf-8"))
        require(replay["version"] == 2 and replay["deploy"] == deployed,
                "Agent setup must migrate a legacy journal without changing deployment settings")
        if WINDOWS:
            sanitized(replay["agent"], forbidden)
        stdout, stderr = interactive_installer(rerun_env, ["install", "--agent", "both"],
                                               [("Reuse the current workspace API key? [Y/n]", "")], forbidden,
                                               cwd=root, tty=True)
        require("Origence Agent setup complete" in stdout and "Claude Code, Codex" in stdout
                and "On for the selected project" in stdout and project.name in stdout
                and credentials["workspace_id"] in stdout and "context_session" in stdout and "/hooks" in stdout
                and "Checking the Origence MCP connection" in stderr,
                "Terminal setup must show both clients, their workspace, archive scope, and how to verify access")
        require(json.loads(state.read_text(encoding="utf-8")) == replay,
                "Agent setup rerun must reuse the same settings and ownership")
        actual = None
        if not WINDOWS:
            check = ('test "$OC_API_KEY" = "$EXPECTED" && test "$OC_WORKSPACE_ID" = "$WORKSPACE"'
                     ' && test "$OC_TURN_SYNC_PROJECT" = "$PROJECT"'
                     ' && { node --version && origence-setup --help && origence-deploy --help; } >/dev/null'
                     ' && printf "%s" "$OC_TURN_SYNC_PROJECT"')
            shell_env = dict(env, EXPECTED=credentials["token"], WORKSPACE=credentials["workspace_id"],
                             PROJECT=str(project.resolve()))
            inherited = subprocess.run(["bash", "--noprofile", "--rcfile", str(rc), "-ic", check], cwd=root,
                                       env=shell_env, capture_output=True, timeout=15, check=True, encoding="utf-8").stdout
            if shutil.which("zsh"):
                subprocess.run(["zsh", "-ic", check], cwd=root, env=shell_env,
                               capture_output=True, timeout=15, check=True)
        else:
            actual = fresh_windows_environment()
            inherited = actual["OC_TURN_SYNC_PROJECT"]
            require(actual["OC_API_KEY"] == credentials["token"] and actual["OC_SERVER_URL"] == endpoint and
                    actual["OC_WORKSPACE_ID"] == credentials["workspace_id"], "New Windows sessions must receive settings")
            require(shutil.which("node.exe", path=actual["PATH"]) is not None, "Windows PATH is missing Node.js")
            for launch in (SETUP, DEPLOY):
                found = shutil.which(launch.name, path=actual["PATH"])
                require(found is not None and Path(found).resolve() == launch, "Windows PATH is missing " + launch.name)
        scoped = dict(env_key, OC_WORKSPACE_ID=credentials["workspace_id"])
        require(Path(inherited).resolve() == project.resolve(), "New sessions must inherit the setup project's Git root")
        check_codex(codex, root / "Codex synthetic project", scoped, credentials, forbidden)
        turn = check_hook(subdir, env, credentials, inherited)
        if browser:
            check_browser(env, credentials, turn, forbidden)
        # The deployed API and console are still running here. CodeAgent setup
        # connects, verifies its MCP entry, and its uninstall rolls everything
        # back so the following installs start from a fresh journal.
        if codeagent:
            check_codeagent(codeagent, root, env, endpoint, credentials["token"], credentials["workspace_id"], forbidden)

        stdout, stderr = interactive_installer(env_key, ["install", "--from-env", *setup_args, "--turn-sync-all-projects"],
                                               [], forbidden, cwd=root, tty=True)
        require("On for all directories" in stdout
                and f"{destination['workspace_name']} ({destination['workspace_id']})" in stdout
                and "Private archiving will send new turns from all directories" in stderr
                and json.loads(state.read_text(encoding="utf-8"))["agent"]["config"]["turnSyncProject"] == "*",
                "All-directory setup must report the destination workspace and save the new mode")
        if WINDOWS:
            require(fresh_windows_environment()["OC_TURN_SYNC_PROJECT"] == "*",
                    "New Windows sessions must inherit all-directory archiving")

        if WINDOWS:
            # The Windows runner obtains its Node version on the job PATH.
            node = Path(shutil.which("node.exe", path=env["PATH"])).parent
            launch_path = os.pathsep.join((str(node), actual["PATH"]))
            installer(dict(env, PATH=launch_path), ["uninstall"], forbidden, entry=setup_cmd, cwd=root)
            require(registry_values() == dict(registry_before, OC_API_KEY=None),
                    "Setup uninstall must clear its workspace Key and restore other user settings")
        else:
            with rc.open("a", encoding="utf-8") as handle:
                handle.write("\n# added after agent setup")
            installer(env, [], forbidden, cwd=root,
                      entry=["bash", "--noprofile", "--rcfile", str(rc), "-ic", "origence-setup uninstall"])
            require(rc.read_text(encoding="utf-8") == previous_shell + "\n# added after agent setup",
                    "Setup uninstall must restore shell settings and preserve later edits")
        require(json.loads(state.read_text(encoding="utf-8"))["deploy"] == deployed,
                "Setup uninstall altered deployment ownership or settings")
        identity, _ = request(endpoint + "/v1/whoami", headers={"Authorization": "Bearer " + credentials["token"]})
        require(identity["workspace_id"] == credentials["workspace_id"], "Setup uninstall stopped the deployed API")
        with urlopen(credentials["ui"] + "/", timeout=10) as response:
            require(response.status == 200, "Setup uninstall stopped the deployed console")
        for cli in (claude, codex):
            inventory = subprocess.run([str(cli), "plugin", "list", "--json"], cwd=root, env=env,
                                       capture_output=True, encoding="utf-8", timeout=30, check=True)
            sanitized(inventory.stdout + inventory.stderr, forbidden)
            require(PLUGIN not in inventory.stdout, "Agent uninstall left an owned plugin installed")
        inventory = subprocess.run([str(codex), "mcp", "list", "--disable", "plugins", "--json"], cwd=root, env=env,
                                   capture_output=True, encoding="utf-8", timeout=30, check=True)
        require(not any(item["name"] == "origence" for item in json.loads(inventory.stdout)),
                "Agent uninstall left its owned Codex override")
        repeat = installer(env, ["uninstall"], forbidden, entry=setup_cmd, cwd=root)
        require(repeat["uninstall"]["status"] == "skipped", "Rerunning Agent uninstall must skip")

        (data / "preserve-me").write_text("preservation fixture", encoding="utf-8")
        other, _ = request(endpoint + "/admin/deployment/workspaces/" + str(uuid.uuid4()),
                           payload={"name": "Other synthetic"}, headers=admin, method="PUT")
        forbidden.append(other["key"]["token"])
        replacement = installer(dict(env, OC_SERVER_URL=endpoint, OC_API_KEY=other["key"]["token"]),
                                ["install", "--from-env", "--force"],
                                forbidden, entry=deploy_cmd, cwd=root)
        require((data / "preserve-me").read_text(encoding="utf-8") == "preservation fixture" and
                replacement["whoami"]["detail"]["workspace_id"] == other["workspace_id"],
                "Rebinding the installer must preserve the original data directory")
        config = json.loads(state.read_text(encoding="utf-8"))["deploy"]["config"]
        require(config["password"] == "123", "Local workspace rebinding must retain the fixed admin password")
        sanitized(replacement, forbidden)
        new_env = dict(env, OC_SERVER_URL=endpoint, OC_API_KEY=config["token"])
        if WINDOWS:
            import winreg
            adopted_key = (config["token"], winreg.REG_SZ)
            set_registry_workspace_key(adopted_key)
        paused = installer(new_env, ["install", "--from-env", *setup_args, "--no-turn-sync"],
                           forbidden, entry=setup_cmd, cwd=root)
        require(paused["installation"]["detail"]["private_turn_sync"] is False,
                "Setup must allow private turn archiving to be paused")
        session, _ = request(endpoint + "/v1/session", headers={"Authorization": "Bearer " + config["token"]})
        agent = json.loads(state.read_text(encoding="utf-8"))["agent"]
        replacement_key, _ = request(endpoint + "/v1/key/rotate",
                                     headers={"Authorization": "Bearer " + config["token"]}, method="POST")
        installer(env, ["uninstall"], forbidden, entry=deploy_cmd, cwd=root)
        remaining = json.loads(state.read_text(encoding="utf-8"))
        require("deploy" not in remaining and remaining["agent"] == agent,
                "Deployment uninstall must leave Agent settings and ownership alone")
        require((data / "context.db").is_file() and (data / "preserve-me").is_file(),
                "Deployment uninstall must preserve backend data")
        forbidden.append(replacement_key["token"])
        require(replacement_key["key_id"] != config["key"], "Key rotation must issue a new credential ID")
        rotated_env = dict(env, OC_SERVER_URL=endpoint, OC_API_KEY=replacement_key["token"])
        resumed = installer(rotated_env, ["install", "--from-env", "--ui-port", str(ui_port),
                                          "--data-dir", str(data), "--origence", str(binary)],
                            forbidden, entry=deploy_cmd, cwd=root)
        require(resumed["http-mcp"]["status"] == "success" and resumed["console-session"]["status"] == "success",
                "Deployment must accept the rotated Key")
        current_session, _ = request(endpoint + "/v1/session",
                                     headers={"Authorization": "Bearer " + replacement_key["token"]})
        require(current_session == session, "The rotated Key must keep its logical session")
        rejected_prompt = ("The current workspace API key was rejected (HTTP 401).", None)
        invalid_replacement = interactive_installer(new_env, ["install", "--agent", "both"],
                                                [rejected_prompt, ("Workspace API key: ", config["token"])],
                                                forbidden, expected=1, cwd=root)
        require("401" in invalid_replacement["installation"]["detail"]
                and json.loads(state.read_text(encoding="utf-8"))["agent"] == agent,
                "An invalid replacement must fail authentication and preserve the saved Agent configuration")
        replacement_prompts = [rejected_prompt, ("Workspace API key: ", replacement_key["token"])]
        single = interactive_installer(new_env, ["install", "--agent", "claude"], replacement_prompts, forbidden,
                                   expected=1, cwd=root)
        require("--agent both" in single["installation"]["detail"],
                "Changing a shared Key must require selecting both clients")
        declined = interactive_installer(new_env, ["install", "--agent", "both"],
                                     [*replacement_prompts, ("Update every installed client? [y/N]", "")], forbidden,
                                     expected=1, cwd=root)
        require("change canceled" in declined["installation"]["detail"]
                and json.loads(state.read_text(encoding="utf-8"))["agent"] == agent,
                "Declining a shared Key change must preserve the saved Agent configuration")
        if WINDOWS:
            require(registry_values()["OC_API_KEY"] == adopted_key,
                    "Declining a shared Key change must preserve the Windows user Key")
        installer(env, ["uninstall"], forbidden, entry=deploy_cmd, cwd=root)
        user_url = "http://127.0.0.1:20123/mcp"
        subprocess.run([str(codex), "mcp", "add", "origence", "--url", user_url, "--bearer-token-env-var",
                        "OC_API_KEY"], cwd=root, env=env, capture_output=True, timeout=30, check=True)
        result = installer(env, ["uninstall"], forbidden, entry=setup_cmd, cwd=root)
        require(result["codex-mcp"]["status"] == "skipped", "Uninstall must preserve a user-edited Codex entry")
        inventory = subprocess.run([str(codex), "mcp", "get", "origence", "--json"], cwd=root, env=env,
                                   capture_output=True, encoding="utf-8", timeout=30, check=True)
        require(json.loads(inventory.stdout)["transport"]["url"] == user_url,
                "Agent uninstall removed a user-edited Codex entry")
        if WINDOWS:
            require(registry_values()["OC_API_KEY"] == adopted_key,
                    "Agent uninstall must preserve a preconfigured user Key")
        require(not state.exists(), "Both uninstalls left an active journal")
        print("PASS split deployment and Agent setup, native Claude/Codex MCP, Hook private turn archive, existing data preservation, and isolated rollback")
    finally:
        try:
            if state.exists():
                installer(env, ["uninstall"], forbidden, entry=setup_cmd, cwd=root)
                installer(env, ["uninstall"], forbidden, entry=deploy_cmd, cwd=root)
        finally:
            if WINDOWS:
                set_registry_workspace_key(registry_before["OC_API_KEY"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--claude", type=Path, required=True)
    parser.add_argument("--codex", type=Path, required=True)
    parser.add_argument("--codeagent", type=Path,
                        help="Also connect a real CodeAgent CLI through origence-setup.")
    parser.add_argument("--browser", action="store_true", help="Also use Playwright Chromium to inspect the archived turn.")
    parser.add_argument("--allow-windows-user-env", action="store_true",
                        help="Permit registry writes and restoration in a disposable Windows runner account.")
    args = parser.parse_args()
    if WINDOWS and not args.allow_windows_user_env:
        sys.exit("Run Windows acceptance in a disposable account with --allow-windows-user-env.")
    with fixture_directory("origence installer ") as root:
        binary_dir = root / "Origence binaries"
        binary_dir.mkdir()
        binary = binary_dir / ("origence.exe" if WINDOWS else "origence")
        if WINDOWS:
            shutil.copy2(args.binary, binary)
        else:
            binary.symlink_to(args.binary.absolute())
        smoke(binary, args.claude.absolute(), args.codex.absolute(), root, args.browser,
              args.codeagent.absolute() if args.codeagent else None)
