"""Approved Skills in real Codex and optional Claude Code with loopback requests. No external model."""
import argparse
from contextlib import contextmanager
from datetime import datetime, timezone
from hashlib import sha256
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
import threading
import time
from uuid import uuid4

from live_archive_smoke import child_environment
from mcp_smoke import Host, MAX_BYTES, Mcp, fixture_directory, isolated_env, require, sanitized
from native_fixture import admin_env, workspace
from plugin_smoke import execute, tool_value
from private_archive_smoke import request

NAME = "check-invoice-limit"
DESCRIPTION = "Verify invoice limits before approval."
METHOD = "Check the requested policy revision. Escalate amounts above its limit. Stop if evidence is missing."
STEPS = ("For a USD invoice, read the specified policy ID and version with context_get. "
         "Stop if missing or in another currency. Escalate only above the limit. "
         "Report amount, limit, decision and policy version.")
POLICY = "Domestic invoice limit is USD 80."
SKILL_PATH = Path(".agents", "skills", NAME, "SKILL.md")


def digest(text):
    return sha256(text.encode()).hexdigest()


def publish(host, root, owner, admin, peer, cli):
    """Exercise the owner CLI and separate deployment-admin decision on synthetic bytes only."""
    receipt = host.request("/v1/knowledge", {"title": "Invoice procedure", "content": METHOD, "format": "text"})
    asset = host.wait_for_publication(receipt)
    source = cli("asset-source", asset, "1")
    require(source == {"kind": "asset", "asset_id": asset, "version": 1, "content_sha256": digest(METHOD)},
            "Selected procedure does not match the authored knowledge")
    candidate, skill = str(uuid4()), str(uuid4())
    target = {"tenant_id": owner["tenant_id"], "workspace_id": owner["workspace_id"],
              "skill_id": skill, "version": 1}
    selection = root / "selection.json"
    basis = "Cleared invoice procedure example."
    notes = "private fixture notes"

    def review(revision, steps):
        selection.write_text(json.dumps({"source": source, "name": NAME, "description": DESCRIPTION,
                                         "steps": steps, "selected_basis": basis, "disclosure_confirmed": True,
                                         "private_notes": notes}), encoding="utf-8")
        saved = cli("save", candidate, "--expected-revision", str(revision - 1), "--input", str(selection))
        require(saved["revision"] == revision, "Unexpected candidate revision")
        review_id = str(uuid4())
        packet = cli("submit", candidate, review_id, "--revision", str(revision),
                     "--tenant-id", target["tenant_id"], "--workspace-id", target["workspace_id"],
                     "--skill-id", skill, "--version", "1")
        path = f"/admin/deployment/workspaces/{target['workspace_id']}/skill-reviews/{review_id}"
        displayed = host.request(path)
        sanitized(displayed, [notes, asset])
        require(displayed["packet"] == packet and displayed["decision"] == "pending" and not displayed["published"]
                and packet["review_id"] == review_id and packet["target"] == target
                and packet["revision"] == revision and packet["basis"] == basis,
                "Reviewer did not see the selected revision")
        # Independent, single-file format-1 expectation. Never install server-supplied paths.
        files = {"SKILL.md": f'---\nname: "{NAME}"\ndescription: "{DESCRIPTION}"\n---\n\n{steps}\n'}
        manifest = {"format_version": 1, **target, "name": NAME, "description": DESCRIPTION,
                    "artifact_sha256": {"SKILL.md": digest(files["SKILL.md"])}}
        expected = digest(json.dumps([manifest, files], separators=(",", ":")))
        require(packet["package"] == {"manifest": manifest, "files": files, "digest": expected},
                "Package differs from the selected text, scope, version or hashes")
        host.request(path + "/decision", {"digest": packet["digest"], "approve": True})
        return packet

    host.token = admin
    first = review(1, "Check the specified invoice limit.")
    approved = review(2, STEPS)
    cli("publish", first["review_id"], first["digest"], expected="Skill revision changed")
    status, _ = request(host.base, f"/v1/skill-reviews/{approved['review_id']}/publish", "POST", peer,
                        {"digest": approved["digest"]})
    require(status == 404, "Expected the non-owner publication request to be denied")
    status, _ = request(host.base, f"/v1/skills/{skill}/versions/1/package", token=peer)
    require(status == 404, "Approval alone made the package available")
    require(cli("publish", approved["review_id"], approved["digest"]) == approved["package"],
            "Published bytes differ from approval")
    replacement = review(3, STEPS + " Request an additional check.")
    cli("publish", replacement["review_id"], replacement["digest"], expected="Skill version is immutable")
    host.token = owner["token"]
    return dict(source, source_event_id=receipt["source_event_id"]), candidate, approved


class LoopbackResponses(BaseHTTPRequestHandler):
    """Request one real read-only MCP operation. Never infer or grade a solution."""
    def log_message(self, *_args):
        pass

    def do_POST(self):
        length = int(self.headers.get("Content-Length", "-1"))
        if self.path != "/v1/responses" or not 0 < length <= MAX_BYTES or len(self.server.requests) >= 2:
            self.send_error(400)
            return
        raw = self.rfile.read(length)
        self.server.requests.append(raw)
        if len(self.server.requests) == 1 and self.server.lookup:
            item = {"type": "function_call", "call_id": "call_policy", "namespace": "mcp__origence",
                    "name": "context_get", "arguments": json.dumps(self.server.lookup)}
        else:
            item = {"id": "msg_done", "type": "message", "role": "assistant", "status": "completed",
                    "content": [{"type": "output_text", "text": "Fixture ended.", "annotations": []}]}
        response = {"id": "resp_fixture", "object": "response", "status": "completed", "output": [item]}
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        for event, payload in (("response.output_item.done", {"output_index": 0, "item": item}),
                               ("response.completed", {"response": response})):
            self.wfile.write(f"event: {event}\ndata: {json.dumps({'type': event, **payload})}\n\n".encode())


@contextmanager
def loopback(handler):
    with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
        server.requests = []
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield server
        finally:
            server.shutdown()
            thread.join()


class LoopbackMessages(BaseHTTPRequestHandler):
    """Observe Claude's native prompt, with tools disabled and no model inference."""
    def log_message(self, *_args):
        pass

    def do_POST(self):
        length = int(self.headers.get("Content-Length", "-1"))
        if self.path.split("?")[0] != "/v1/messages" or not 0 < length <= MAX_BYTES or self.server.requests:
            self.send_error(400)
            return
        raw = self.rfile.read(length)
        self.server.requests.append(raw)
        events = [
            {"type": "message_start", "message": {"id": "msg_fixture", "type": "message", "role": "assistant",
             "content": [], "model": json.loads(raw)["model"], "usage": {"input_tokens": 1, "output_tokens": 1}}},
            {"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}},
            {"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": "Fixture ended."}},
            {"type": "content_block_stop", "index": 0},
            {"type": "message_delta", "delta": {"stop_reason": "end_turn"}, "usage": {"output_tokens": 1}},
            {"type": "message_stop"},
        ]
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        for event in events:
            self.wfile.write(f"event: {event['type']}\ndata: {json.dumps(event)}\n\n".encode())


def claude_session(claude, home, project, forbidden, withdrawn=False):
    if not claude:
        return "NOT_RUN"
    home.mkdir()
    prompt = "Check USD 90." if withdrawn else f"/{NAME} Check USD 90."
    with loopback(LoopbackMessages) as server:
        env = dict(child_environment(), HOME=str(home), USERPROFILE=str(home), CLAUDE_CONFIG_DIR=str(home / "cfg"),
                   ANTHROPIC_BASE_URL=f"http://127.0.0.1:{server.server_port}", ANTHROPIC_API_KEY="fixture-local-only",
                   CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC="1", DISABLE_TELEMETRY="1", DISABLE_AUTOUPDATER="1")
        output = execute([claude, "-p", "--no-session-persistence", "--output-format", "stream-json", "--verbose",
                          "--tools", "", "--strict-mcp-config", "--mcp-config", '{"mcpServers":{}}',
                          "--model", "claude-sonnet-4-6", prompt], project, env, forbidden)
    events = [json.loads(line) for line in output.splitlines()]
    init, = [e for e in events if e.get("subtype") == "init"]
    raw, = server.requests
    messages = json.loads(raw)["messages"]
    sanitized(messages, forbidden)
    require(not init["tools"] and not init["mcp_servers"] and (NAME in init["skills"]) == (not withdrawn),
            "Unexpected Claude registry")
    if withdrawn:
        sanitized(messages, [STEPS, NAME, DESCRIPTION])
    else:
        require(STEPS in json.dumps(messages), "Claude did not send approved Skill instructions")
    result, = [e for e in events if e["type"] == "result"]
    require(not result["is_error"] and result["result"] == "Fixture ended.", "Incomplete Claude turn")
    return {"version": init["claude_code_version"], "session_id": init["session_id"], "tool": "NOT_RUN",
            "project": project.parent.name, "scripted_output": result["result"],
            "prompt_sha256": digest(prompt), "request_sha256": sha256(raw).hexdigest(),
            "native_load": "ABSENT" if withdrawn else "OBSERVED", "instructions_sha256": None if withdrawn else digest(STEPS)}


def codex_turn(codex, project, env, host, prompt, lookup):
    with loopback(LoopbackResponses) as server:
        server.lookup = lookup
        # Native project Skills need no marketplace. A background plugin clone can
        # outlive the client and race temporary project cleanup on a failed check.
        output = execute([codex, "exec", "--disable", "plugins", "--ephemeral", "--json", "--ignore-user-config",
                          "--sandbox", "read-only", "-m", "gpt-5.4-mini", "-c", 'approval_policy="never"',
                          "-c", 'model_provider="fixture"', "-c", 'model_providers.fixture.name="Fixture"',
                          "-c", f'model_providers.fixture.base_url="http://127.0.0.1:{server.server_port}/v1"',
                          "-c", 'model_providers.fixture.env_key="ORIGENCE_CODEX_FIXTURE_KEY"',
                          "-c", f'mcp_servers.origence.url="{host.base}/mcp"',
                          "-c", 'mcp_servers.origence.bearer_token_env_var="OC_API_KEY"',
                          "-c", 'mcp_servers.origence.enabled_tools=["context_get"]',
                          "-c", 'mcp_servers.origence.tools.context_get.approval_mode="approve"', prompt],
                         project, env, host.forbidden)
    return [json.loads(line) for line in output.splitlines()], server.requests


def codex_environment(home, host):
    config = home / "codex"
    config.mkdir(parents=True)
    return dict(child_environment(), HOME=str(home), USERPROFILE=str(home), CODEX_HOME=str(config),
                GIT_ALLOW_PROTOCOL="file", ORIGENCE_CODEX_FIXTURE_KEY="fixture-local-only", OC_API_KEY=host.token)


def session(codex, home, host, approved, policy, cli, withdrawn=False):
    project = home / "project"
    env = codex_environment(home, host)
    project.mkdir()
    execute(["git", "init", "-q"], project, env, host.forbidden)
    path = project / SKILL_PATH
    target = approved["target"]
    download = f"/v1/skills/{target['skill_id']}/versions/{target['version']}/package"
    hits = Mcp(host.base, host.token, host.forbidden).tool("context_skill_discover", {"query": NAME})["hits"]
    require(cli("discover", NAME, token=host.token)["hits"] == hits, "CLI and MCP discovery disagree")
    status, package = request(host.base, download, token=host.token)
    install = ("project", "codex", "install", target["skill_id"], str(target["version"]), approved["package"]["digest"])
    if withdrawn:
        require(not hits and status == 404, "Withdrawn Skill still discoverable or downloadable")
        cli(*install, cwd=project, token=host.token, expected="NOT_FOUND")
    else:
        require(len(hits) == 1 and hits[0]["download_path"] == download, "Wrong discovered version")
        require(status == 200 and package == approved["package"], "Download differs from approved package")
        installed = cli(*install, cwd=project, token=host.token)["installed"]
        refreshed = cli("project", "codex", "refresh", cwd=project, token=host.token)["refreshed"]
        require(refreshed == [installed] and installed["digest"] == package["digest"]
                and installed["manifest"] == package["manifest"], "CLI did not install the selected package")
        require(sha256(path.read_bytes()).hexdigest() == package["manifest"]["artifact_sha256"]["SKILL.md"],
                "Installed file does not match approved hash")

    observed = codex_session(codex, project, env, host, approved, policy, withdrawn=withdrawn)
    return dict(observed, discovery_count=len(hits), download_http=status)


def codex_session(codex, project, env, host, approved, policy, *, withdrawn=False, read_policy=True):
    start = time.monotonic()
    path = project / SKILL_PATH
    lookup = {"asset_id": policy["asset_id"], "version": policy["version"]}
    prompt = f"${NAME} Check USD 90 using policy {lookup['asset_id']} version {lookup['version']}."
    tool_input = lookup if read_policy and not withdrawn else None
    events, raw_requests = codex_turn(codex, project, env, host, prompt, tool_input)
    session_id, = [e["thread_id"] for e in events if e["type"] == "thread.started"]
    require(any(e["type"] == "turn.completed" for e in events), "Codex turn failed")
    requests = [json.loads(raw)["input"] for raw in raw_requests]
    sanitized(requests, host.forbidden)
    require(len(requests) == (2 if tool_input else 1), "Unexpected Responses exchange")
    texts = [part["text"] for item in requests[0] if item.get("role") == "user"
             for part in item["content"] if part["type"] == "input_text"]
    require(prompt in texts, "Wrong task input")
    output, = [e["item"]["text"] for e in events if e["type"] == "item.completed"
               and e["item"]["type"] == "agent_message"]
    calls = [e["item"] for e in events if e["type"] == "item.completed" and e["item"]["type"] == "mcp_tool_call"]
    record = {"project": project.parent.name, "thread_id": session_id,
              "prompt_sha256": digest(prompt), "scripted_output": output,
              "request_sha256": [sha256(r).hexdigest() for r in raw_requests],
              "elapsed_seconds": round(time.monotonic() - start, 3)}
    if withdrawn:
        require(not path.exists() and not calls, "Unexpected installation or tool use after withdrawal")
        sanitized(requests, [STEPS, DESCRIPTION, f"<name>{NAME}</name>"])
        return dict(record, native_load="ABSENT", tool="NOT_RUN")
    body = approved["package"]["files"]["SKILL.md"]
    require(f"<skill>\n<name>{NAME}</name>\n<path>{path.resolve()}</path>\n{body}\n</skill>" in texts,
            "Missing exact native Skill input")
    if not read_policy:
        require(not calls, "Unexpected MCP call in direct launch")
        return dict(record, native_load="OBSERVED", input_file_sha256=digest(body), tool="NOT_RUN")
    call, = calls
    require(call["server"] == "origence" and call["tool"] == "context_get" and call["status"] == "completed"
            and call["arguments"] == lookup and tool_value(call["result"]) == policy, "Wrong MCP read")
    result, = [item for item in requests[1] if item["type"] == "function_call_output"
               and item["call_id"] == "call_policy"]
    require(json.loads(result["output"][-1]["text"]) == policy, "Tool result missing from follow-up input")
    return dict(record, native_load="OBSERVED", input_file_sha256=digest(body),
                tool=call["tool"], arguments=call["arguments"], status=call["status"],
                content_sha256=policy["content_hash"], source_event_id=policy["source_event_id"],
                content=policy["content"], tool_result_in_next_input=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--codex", default="codex")
    parser.add_argument("--claude", help="Optional Claude Code CLI name or absolute path")
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    skill = binary.with_name("origence-skill" + binary.suffix)
    with fixture_directory("origence-skill-") as root:
        env = isolated_env(str(root))
        external = "OC_ANYSEEK_URL" in env
        serve_args = () if external else ("--local",)
        owner = workspace(env, "Synthetic Skill")
        admin = admin_env(env)
        forbidden = [owner["token"], admin]
        if external:
            forbidden.append(env["OC_ANYSEEK_API_KEY"])

        def cli(*args, expected=None, token=owner["token"], cwd=root):
            env = dict(child_environment(), OC_API_KEY=token, OC_SERVER_URL=host.base)
            raw = execute([skill, *args], cwd, env, forbidden, expected=expected)
            return None if expected else json.loads(raw)

        with Host(binary, env, admin, forbidden, serve_args=serve_args) as host:
            peer = host.request(f"/admin/deployment/workspaces/{owner['workspace_id']}/keys", {})["token"]
            forbidden.append(peer)
            host.token = owner["token"]

            source, candidate, packet = publish(host, root, owner, admin, peer, cli)
            asset = host.wait_for_publication(host.request("/v1/knowledge", {
                "title": "Invoice policy", "content": "Domestic invoice limit is USD 100.", "format": "text"}))
            updated = host.request("/v1/knowledge", {
                "asset_id": asset, "expected_version": 1, "title": "Invoice policy", "content": POLICY,
                "format": "text"})
            host.wait_for_publication(updated)
            host.token = peer
            policy = host.request(f"/v1/assets/{asset}?version=2")
            require(policy["asset_id"] == asset and policy["version"] == 2 and policy["content"] == POLICY
                    and policy["content_hash"] == digest(POLICY)
                    and policy["source_event_id"] == updated["source_event_id"], "Wrong policy")
            before = session(args.codex, root / "active", host, packet, policy, cli)
            project = root / "active" / "project"
            offline = root / "offline.txt"
            offline.write_bytes((project / SKILL_PATH).read_bytes())
            cli("project", "claude", "install", packet["target"]["skill_id"], "1",
                packet["package"]["digest"], cwd=project, token=peer)
            host.check_stderr()

        clients = {"codex": SKILL_PATH, "claude": Path(".claude", "skills", NAME, "SKILL.md")}

        def launch(client, phase):
            home = root / f"{client}-{phase}"
            if client == "claude":
                return claude_session(args.claude, home, project, forbidden)
            return codex_session(args.codex, project, codex_environment(home, host), host, packet, policy,
                                 read_policy=phase != "unrefreshed")

        def managed(phase, expected=None):
            # Same short circuit as 'origence-skill project <client> refresh && <client>'.
            results = {}
            for client, path in clients.items():
                refreshed = cli("project", client, "refresh", cwd=project, token=peer, expected=expected)
                if refreshed is None:
                    require(expected and not (project / path).exists(), "Failed refresh left a managed Skill active")
                    results[client] = {"refresh_error": expected, "native_load": "NOT_STARTED"}
                else:
                    require((project / path).read_bytes() == offline.read_bytes(), "Wrong file after host restart")
                    results[client] = launch(client, phase)
            return results

        unavailable = managed("offline", "DEPENDENCY_UNAVAILABLE")
        # Restart the actual authority, using the same database and a new loopback port.
        with Host(binary, env, peer, forbidden, serve_args=serve_args) as host:
            active = managed("restarted")
            cli("withdraw", packet["target"]["skill_id"], "1")
            # Direct clients can still consume the old local files until the next managed refresh.
            direct = {client: launch(client, "unrefreshed") for client in clients}
            denied = managed("withdrawn", "NOT_FOUND")
            claude_after = claude_session(args.claude, root / "claude-removed", project, forbidden, withdrawn=True)
            if args.claude:
                require(len({r["session_id"] for r in (active["claude"], direct["claude"], claude_after)}) == 3,
                        "Reused Claude session")
            after = session(args.codex, root / "withdrawn", host, packet, policy, cli, withdrawn=True)
            require(len({r["thread_id"] for r in (before, active["codex"], direct["codex"], after)}) == 4,
                    "Reused Codex session")
            manifest = packet["package"]["manifest"]
            require(sha256(offline.read_bytes()).hexdigest() == manifest["artifact_sha256"]["SKILL.md"],
                    "Offline copy changed")
            host.check_stderr()
            print(json.dumps({"case": "skill-handoff", "scope": "CALIBRATION_ONLY",
                              "backend": "external" if external else "embedded",
                              "utc": datetime.now(timezone.utc).isoformat(), "reader": "same-workspace peer",
                              "provider": "scripted loopback", "formal_trial": "NOT_RUN",
                              "model_result": "NOT_RUN",
                              "claude_code": [active["claude"], claude_after] if args.claude else "NOT_RUN",
                              "managed_offline": unavailable, "managed_codex_restart": active["codex"],
                              "direct_after_withdrawal_before_refresh": direct, "managed_withdrawn": denied,
                              "managed_files_after_restart": list(clients),
                              "managed_reload": "DENIED_AFTER_WITHDRAWAL",
                              "codex": execute([args.codex, "--version"], root, child_environment(), forbidden).strip(),
                              "source": source, "candidate_id": candidate, "revision": packet["revision"],
                              "review_id": packet["review_id"],
                              "packet_digest": packet["digest"], "manifest": manifest,
                              "package_digest": packet["package"]["digest"], "sessions": [before, after],
                              "offline_copy_unchanged": True}, indent=2))


if __name__ == "__main__":
    main()
