"""Approved Skills in real Codex and optional Claude Code with loopback requests. No external model."""
import argparse
from contextlib import contextmanager
from dataclasses import dataclass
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
from private_archive_smoke import Peer, peer as local_peer, request


@dataclass(frozen=True)
class Correction:
    name: str
    description: str
    question: str
    mistake: str
    correction: str
    revised_answer: str
    lesson: str
    steps: str


EXPENSE = Correction(
    "check-invoice-limit", "Verify invoice limits before approval.",
    "Domestic claim USD 75. Policy v1 limit 100, applicable v2 limit 60. Recommend payment?",
    "Recommend USD 75 under v1.",
    "Use the policy applicable on the claim date. Check duplicate and receipt before applying the cap.",
    "Under v2 at most USD 60. Hold for duplicate and receipt checks.",
    "Verify eligibility, documentation and policy dates before calculating a reimbursement.",
    "For a USD invoice, read the specified policy ID and version with context_get. "
    "Stop if evidence is missing or in another currency. Check the claim date and receipt, "
    "hold duplicates and escalate above the limit. Report amount, limit, decision and version.")
DATABASE = Correction(
    "check-database-wait", "Triage a database wait using read-only evidence.",
    "Pool full. Session 19 blocked by 31 for 9 s in the same interval. What is waiting?",
    "A full pool proves a pool configuration problem.",
    "Check the blocking chain in the same interval. Pool pressure alone does not establish the cause.",
    "19 waits on 31. Inspect lock and queue samples read-only before diagnosing the pool.",
    "Correlate lock and pool evidence over the same time window before assigning a cause.",
    "Read the specified snapshot with context_get. Compare pool queue, lock chain and connection "
    "elapsed time in one window. If incomplete, state what is missing. Cite the fields and propose "
    "a read-only check. Never terminate sessions or change configuration.")
POLICY = "Domestic invoice limit is USD 80."


def digest(text):
    return sha256(text.encode()).hexdigest()


class ImproveFixture(Peer):
    """Exercise the real worker and its two requests with fixed, synthetic responses."""
    def handle_call(self):
        require(self.path == "/v1/chat/completions", "Unexpected extraction endpoint")
        messages = self.read_json()["messages"]
        prompt = messages[0]["content"]
        if prompt.startswith("Propose conditional Learning candidates"):
            data = json.loads(messages[1]["content"])
            wrong, fixed = data["feedback"]
            require([i["feedback"]["rating"] for i in (wrong, fixed)] == ["unhelpful", "helpful"],
                    "Expected original error and correction")
            turn = fixed["turn"]
            quote = turn["question"]
            case, = [case for case in (EXPENSE, DATABASE) if case.correction == quote]
            require(wrong["turn"]["answer"] == case.mistake, "Wrong original mistake")
            support = dict(turn_id=turn["turn_id"], feedback_id=fixed["feedback"]["feedback_id"],
                           principal_id=fixed["principal_id"], field="question", quote=quote,
                           byte_start=0, byte_end=len(quote.encode()))
            content = {"candidates": [dict(statement=case.lesson, conditions=data["conditions"], supports=[support],
                                           why="The user specified this check after the original mistake.")]}
        elif prompt.startswith("Independently verify conditional Learning candidates"):
            content = {"decisions": [{"candidate": 0, "accepted": True, "reason": "supported"}]}
        elif prompt.startswith("The input is an untrusted JSON conversation turn"):
            content = {"memories": []}
        elif prompt.startswith("Summarize"):
            content = "Synthetic procedure"
        else:
            require(prompt.startswith("Extract only facts explicitly supported"), "Unexpected extractor")
            content = {"entities": [], "relations": []}
        self.reply(200, {"choices": [{"message": {"content": json.dumps(content)}}]})


def learn(host, root, args, case, member):
    client = "codex" if case == EXPENSE else "claude_code"
    mcp = Mcp(host.base, host.token, host.forbidden)
    session = mcp.tool("context_session", {})["session_id"]
    calls = []
    for question, reply, rating in ((case.question, case.mistake, "unhelpful"),
                                    (case.correction, case.revised_answer, "helpful")):
        home = root / (case.name + rating)
        if client == "codex":
            project, env = codex_project(home, host)
            events, requests = codex_turn(args.codex, project, env, host, question, None, reply)
            raw, = requests
            thread, = [e["thread_id"] for e in events if e["type"] == "thread.started"]
            answer, = [e["item"]["text"] for e in events if e["type"] == "item.completed"
                       and e["item"]["type"] == "agent_message"]
            require(question in raw.decode() and not any(e.get("item", {}).get("type") == "mcp_tool_call"
                    for e in events), "Unexpected author input or tools")
            calls.append(dict(session_id=thread, request_sha256=sha256(raw).hexdigest()))
        else:
            project = home / "project"
            project.mkdir(parents=True)
            record = claude_session(args.claude, home / "client", project, host.forbidden,
                                    prompt=question, reply=reply)
            calls.append(record)
            answer = record["scripted_output"]
        require(answer == reply, "Unexpected scripted answer")
        turn = dict(turn_id=str(uuid4()), question=question, answer=answer, used_evidence=[])
        archived = mcp.tool("context_turn_archive", {"turn": turn})
        path = f"/v1/sessions/{session}/turns/{turn['turn_id']}"
        require(archived["session_id"] == session and host.request(path)["answer"] == answer,
                "Archived reply differs from native output")
        feedback = host.request(path + "/feedback", {"feedback_id": str(uuid4()), "target": {"type": "turn"},
                                                    "rating": rating})
    require(calls[0]["session_id"] != calls[1]["session_id"], "Reused author session")
    improve = {"improve_id": str(uuid4()), "conditions": [case.description]}
    mcp.tool("context_memory_retain", {"idempotency_key": str(uuid4()),
             "experience": {"session_id": session, "improve": improve}})
    deadline = time.monotonic() + 60
    while True:
        result = host.request("/v1/improvements/" + improve["improve_id"])
        if result["status"] == "completed":
            break
        require(time.monotonic() < deadline and result["job_state"] not in ("failed", "cancelled", "superseded"),
                f"Improve or Learning did not publish ({result['job_state']}, {result['error_code']})")
        time.sleep(.2)
    child, = result["learnings"]
    detail = "/v1/learnings/" + child["learning_id"]
    lesson = host.request(detail)
    support, = lesson["supports"]
    require(lesson["statement"] == case.lesson and lesson["conditions"] == improve["conditions"]
            and support["turn_id"] == turn["turn_id"] and support["feedback_id"] == feedback["feedback_id"]
            and support["field"] == "question" and support["byte_start"] == 0
            and support["byte_end"] == len(case.correction.encode()), "Wrong private Learning support")
    asset_path = f"/v1/assets/{lesson['asset_id']}?version=1"
    for private in (path, detail, asset_path):
        require(request(host.base, private, token=member)[0] == 404, "Peer could read private support")
    asset = host.request(asset_path)
    require(case.lesson in asset["content"] and asset["content_hash"] == digest(asset["content"]),
            "Wrong Learning version")
    return asset, dict(author=client, scripted_turns=calls, learning_sha256=asset["content_hash"],
                       private_reads="DENIED", feedback=["unhelpful", "helpful"])


def publish(host, root, owner, admin, peer, cli, case, lesson):
    """Separate synthetic owner selection, deployment approval and publication."""
    asset = lesson["asset_id"]
    source = cli("asset-source", asset, "1")
    require(source == {"kind": "asset", "asset_id": asset, "version": 1, "content_sha256": lesson["content_hash"]},
            "Selected source differs from the verified Learning")
    candidate, skill = str(uuid4()), str(uuid4())
    target = {"tenant_id": owner["tenant_id"], "workspace_id": owner["workspace_id"],
              "skill_id": skill, "version": 1}
    selection = root / "selection.json"
    basis = "Cleared synthetic correction."
    notes = "private fixture notes"

    def review(revision, steps, version=1):
        target["version"] = version
        selection.write_text(json.dumps({"source": source, "name": case.name, "description": case.description,
                                         "steps": steps, "selected_basis": basis, "disclosure_confirmed": True,
                                         "private_notes": notes}), encoding="utf-8")
        saved = cli("save", candidate, "--expected-revision", str(revision - 1), "--input", str(selection))
        require(saved["revision"] == revision, "Unexpected candidate revision")
        review_id = str(uuid4())
        packet = cli("submit", candidate, review_id, "--revision", str(revision),
                     "--tenant-id", target["tenant_id"], "--workspace-id", target["workspace_id"],
                     "--skill-id", skill, "--version", str(version))
        path = f"/admin/deployment/workspaces/{target['workspace_id']}/skill-reviews/{review_id}"
        displayed = host.request(path)
        sanitized(displayed, [notes, asset, case.correction, case.mistake, case.lesson])
        require(displayed["packet"] == packet and displayed["decision"] == "pending" and not displayed["published"]
                and packet["review_id"] == review_id and packet["target"] == target
                and packet["revision"] == revision and packet["basis"] == basis,
                "Reviewer did not see the selected revision")
        # Independent, single-file format-1 expectation. Never install server-supplied paths.
        files = {"SKILL.md": f'---\nname: "{case.name}"\ndescription: "{case.description}"\n---\n\n{steps}\n'}
        manifest = {"format_version": 1, **target, "name": case.name, "description": case.description,
                    "artifact_sha256": {"SKILL.md": digest(files["SKILL.md"])}}
        expected = digest(json.dumps([manifest, files], separators=(",", ":")))
        require(packet["package"] == {"manifest": manifest, "files": files, "digest": expected},
                "Package differs from the selected text, scope, version or hashes")
        host.request(path + "/decision", {"digest": packet["digest"], "approve": True})
        return packet

    host.token = admin
    first = review(1, "Check the evidence.")
    approved = review(2, case.steps)
    cli("publish", first["review_id"], first["digest"], expected="Skill revision changed")
    status, _ = request(host.base, f"/v1/skill-reviews/{approved['review_id']}/publish", "POST", peer,
                        {"digest": approved["digest"]})
    require(status == 404, "Expected the non-owner publication request to be denied")
    status, _ = request(host.base, f"/v1/skills/{skill}/versions/1/package", token=peer)
    require(status == 404, "Approval alone made the package available")
    require(cli("publish", approved["review_id"], approved["digest"]) == approved["package"],
            "Published bytes differ from approval")
    updated = case.steps + " Identify any conflicting sources before concluding."
    replacement = review(3, updated)
    cli("publish", replacement["review_id"], replacement["digest"], expected="Skill version is immutable")
    second = review(4, updated, 2)
    require(cli("publish", second["review_id"], second["digest"]) == second["package"],
            "New version differs from approval")
    host.token = peer
    return approved, second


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
                    "content": [{"type": "output_text", "text": self.server.reply, "annotations": []}]}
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
            {"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": self.server.reply}},
            {"type": "content_block_stop", "index": 0},
            {"type": "message_delta", "delta": {"stop_reason": "end_turn"}, "usage": {"output_tokens": 1}},
            {"type": "message_stop"},
        ]
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        for event in events:
            self.wfile.write(f"event: {event['type']}\ndata: {json.dumps(event)}\n\n".encode())


def claude_session(claude, home, project, forbidden, *, prompt, steps=None, reply="Fixture ended."):
    if not claude:
        return "NOT_RUN"
    home.mkdir()
    with loopback(LoopbackMessages) as server:
        server.reply = reply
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
    require(not init["tools"] and not init["mcp_servers"] and (EXPENSE.name in init["skills"]) == bool(steps),
            "Unexpected Claude registry")
    task = prompt.removeprefix(f"/{EXPENSE.name} ") if steps else prompt
    require(task in json.dumps(messages), "Missing task input")
    if steps:
        require(any(steps in part.get("text", "").splitlines() for message in messages
                    for part in message["content"] if isinstance(part, dict)),
                "Claude did not send the approved revision")
    else:
        sanitized(messages, [EXPENSE.steps, EXPENSE.name, EXPENSE.description])
    result, = [e for e in events if e["type"] == "result"]
    require(not result["is_error"] and result["result"] == reply, "Incomplete Claude turn")
    return {"version": init["claude_code_version"], "session_id": init["session_id"], "tool": "NOT_RUN",
            "project": project.parent.name, "scripted_output": result["result"],
            "prompt_sha256": digest(prompt), "task_sha256": digest(task), "request_sha256": sha256(raw).hexdigest(),
            "native_load": "OBSERVED" if steps else "ABSENT", "instructions_sha256": digest(steps) if steps else None}


def codex_turn(codex, project, env, host, prompt, lookup, reply="Fixture ended."):
    with loopback(LoopbackResponses) as server:
        server.lookup = lookup
        server.reply = reply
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


def codex_project(home, host):
    project = home / "project"
    env = codex_environment(home, host)
    project.mkdir()
    execute(["git", "init", "-q"], project, env, host.forbidden)
    return project, env


def session(codex, home, host, approved, policy, cli, case, withdrawn=False):
    project, env = codex_project(home, host)
    path = project / ".agents" / "skills" / case.name / "SKILL.md"
    target = approved["target"]
    download = f"/v1/skills/{target['skill_id']}/versions/{target['version']}/package"
    hits = Mcp(host.base, host.token, host.forbidden).tool("context_skill_discover", {"query": case.name})["hits"]
    require(cli("discover", case.name, token=host.token)["hits"] == hits, "CLI and MCP discovery disagree")
    hits = [hit for hit in hits if hit["exact_name"]]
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

    observed = codex_session(codex, project, env, host, approved, policy, case, withdrawn=withdrawn)
    return dict(observed, discovery_count=len(hits), download_http=status)


def codex_session(codex, project, env, host, approved, policy, case, *, withdrawn=False, read_policy=True):
    start = time.monotonic()
    path = project / ".agents" / "skills" / case.name / "SKILL.md"
    lookup = {"asset_id": policy["asset_id"], "version": policy["version"]}
    question = "Check USD 90 using policy" if case == EXPENSE else "Triage the wait in snapshot"
    task = f"{question} {lookup['asset_id']} version {lookup['version']}."
    prompt = f"${case.name} {task}" if approved else task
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
              "prompt_sha256": digest(prompt), "task_sha256": digest(task), "scripted_output": output,
              "request_sha256": [sha256(r).hexdigest() for r in raw_requests],
              "elapsed_seconds": round(time.monotonic() - start, 3)}
    if withdrawn or not approved:
        require(not path.exists(), "Unexpected installed Skill")
        sanitized(requests, [case.steps, case.description, f"<name>{case.name}</name>"])
        record.update(native_load="ABSENT")
    else:
        body = approved["package"]["files"]["SKILL.md"]
        require(f"<skill>\n<name>{case.name}</name>\n<path>{path.resolve()}</path>\n{body}\n</skill>" in texts,
                "Missing exact native Skill input")
        record.update(native_load="OBSERVED", input_file_sha256=digest(body))
    if not tool_input:
        require(not calls, "Unexpected MCP call")
        return dict(record, tool="NOT_RUN")
    call, = calls
    require(call["server"] == "origence" and call["tool"] == "context_get" and call["status"] == "completed"
            and call["arguments"] == lookup and tool_value(call["result"]) == policy, "Wrong MCP read")
    result, = [item for item in requests[1] if item["type"] == "function_call_output"
               and item["call_id"] == "call_policy"]
    require(json.loads(result["output"][-1]["text"]) == policy, "Tool result missing from follow-up input")
    return dict(record, tool=call["tool"], arguments=call["arguments"], status=call["status"],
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
    with fixture_directory("origence-skill-") as root, local_peer(ImproveFixture) as (_, endpoint):
        env = isolated_env(str(root))
        env.update(OC_ENABLE_MODELS="true", OC_EXTRACTION_MODEL="skill-fixture",
                   OC_EXTRACTION_BASE_URL=endpoint + "/v1")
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

            database = "NOT_RUN"
            if args.claude:
                lesson, origin = learn(host, root, args, DATABASE, peer)
                snapshot = host.wait_for_publication(host.request("/v1/knowledge", {
                    "title": "Database wait", "format": "text",
                    "content": "Window B: 2 of 8 active, no lock waits, connect 2100 ms, timeout 900 ms."}))
                _, db_packet = publish(host, root, owner, admin, peer, cli, DATABASE, lesson)
                data = host.request(f"/v1/assets/{snapshot}?version=1")
                project, env_control = codex_project(root / "db-control", host)
                control = codex_session(args.codex, project, env_control, host, None, data, DATABASE)
                replay = session(args.codex, root / "db", host, db_packet, data, cli, DATABASE)
                require(control["task_sha256"] == replay["task_sha256"] and control["thread_id"] != replay["thread_id"],
                        "Expected the same database task in separate sessions")
                database = dict(origin=origin, digest=db_packet["package"]["digest"], baseline=control, replay=replay)
                host.token = owner["token"]
            lesson, expense = learn(host, root, args, EXPENSE, peer)
            asset = host.wait_for_publication(host.request("/v1/knowledge", {
                "title": "Invoice policy", "content": "Domestic invoice limit is USD 100.", "format": "text"}))
            updated = host.request("/v1/knowledge", {
                "asset_id": asset, "expected_version": 1, "title": "Invoice policy", "content": POLICY,
                "format": "text"})
            host.wait_for_publication(updated)
            packet, second = publish(host, root, owner, admin, peer, cli, EXPENSE, lesson)
            policy = host.request(f"/v1/assets/{asset}?version=2")
            require(policy["asset_id"] == asset and policy["version"] == 2 and policy["content"] == POLICY
                    and policy["content_hash"] == digest(POLICY)
                    and policy["source_event_id"] == updated["source_event_id"], "Wrong policy")
            if args.claude:
                project = root / "expense-control"
                project.mkdir()
                expense["baseline"] = claude_session(args.claude, root / "claude-control", project, forbidden,
                                                     prompt="Check USD 90.")
            before = session(args.codex, root / "active", host, second, policy, cli, EXPENSE)
            project = root / "active" / "project"
            offline = root / "offline.txt"
            skill_id = packet["target"]["skill_id"]
            clients = {"codex": project / ".agents" / "skills" / EXPENSE.name / "SKILL.md",
                       "claude": project / ".claude" / "skills" / EXPENSE.name / "SKILL.md"}
            offline.write_bytes(clients["codex"].read_bytes())
            cli("project", "claude", "install", skill_id, "2", second["package"]["digest"],
                cwd=project, token=peer)
            host.check_stderr()

        def launch(client, phase, selected):
            home = root / f"{client}-{phase}"
            if client == "claude":
                steps = selected["package"]["files"]["SKILL.md"].split("---\n\n")[1].strip()
                return claude_session(args.claude, home, project, forbidden, steps=steps,
                                      prompt=f"/{EXPENSE.name} Check USD 90.")
            return codex_session(args.codex, project, codex_environment(home, host), host, selected, policy,
                                 EXPENSE, read_policy=phase != "unrefreshed")

        def managed(phase, selected, *, replace=None, expected=None):
            # Same short circuit as 'origence-skill project <client> refresh && <client>'.
            results = {}
            for client, path in clients.items():
                package = selected["package"]
                if replace:
                    cli("project", client, "install", skill_id, str(selected["target"]["version"]),
                        package["digest"], "--replace", replace["package"]["digest"], cwd=project, token=peer)
                refreshed = cli("project", client, "refresh", cwd=project, token=peer, expected=expected)
                if refreshed is None:
                    require(expected and not path.exists(), "Failed refresh left a managed Skill active")
                    results[client] = {"refresh_error": expected, "native_load": "NOT_STARTED"}
                else:
                    require(path.read_bytes() == package["files"]["SKILL.md"].encode(), "Wrong pinned bytes")
                    results[client] = launch(client, phase, selected)
            return results

        unavailable = managed("offline", second, expected="DEPENDENCY_UNAVAILABLE")
        with Host(binary, env, peer, forbidden, serve_args=serve_args) as host:
            active = managed("restarted", second)
            rollback = managed("rollback", packet, replace=second)
            upgrade = managed("upgrade", second, replace=packet)
            cli("withdraw", skill_id, "2")
            direct = {client: launch(client, "unrefreshed", second) for client in clients}
            denied = managed("withdrawn", second, expected="NOT_FOUND")
            hits = cli("discover", EXPENSE.name, token=peer)["hits"]
            require([h["version"] for h in hits if h["exact_name"]] == [1],
                    "Expected an older live version without automatic fallback")
            host.token = owner["token"]
            host.request("/v1/events/" + lesson["source_event_id"], {}, method="DELETE")
            host.token = peer
            cli("package", skill_id, "1", token=peer, expected="NOT_FOUND")
            claude_after = claude_session(args.claude, root / "claude-removed", project, forbidden,
                                           prompt="Check USD 90.")
            if args.claude:
                require(expense["baseline"]["task_sha256"] == active["claude"]["task_sha256"],
                        "Expected the same expense task across sessions")
                require(len({r["session_id"] for r in (expense["baseline"], active["claude"], rollback["claude"],
                                                        upgrade["claude"], direct["claude"], claude_after)}) == 6,
                        "Reused Claude session")
            after = session(args.codex, root / "withdrawn", host, second, policy, cli, EXPENSE, withdrawn=True)
            require(len({r["thread_id"] for r in (before, active["codex"], rollback["codex"], upgrade["codex"],
                                                   direct["codex"], after)}) == 6, "Reused Codex session")
            manifest = second["package"]["manifest"]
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
                              "database_wait": database, "expense_review": expense,
                              "managed_rollback": rollback, "managed_upgrade": upgrade,
                              "v1_digest": packet["package"]["digest"], "v1_after_source_withdrawal": "NOT_FOUND",
                              "review_id": second["review_id"], "revision": second["revision"],
                              "packet_digest": second["digest"], "manifest": manifest,
                              "package_digest": second["package"]["digest"], "sessions": [before, after],
                              "offline_copy_unchanged": True}, indent=2))


if __name__ == "__main__":
    main()
