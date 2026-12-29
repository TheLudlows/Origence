"""Exercise the shipped hook entry point against a fresh real Origence service. No model calls."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
from threading import Barrier
import time
from uuid import uuid4

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
from knowledge_review_smoke import ReviewFixture
from mcp_smoke import Host, Mcp, fixture_directory, isolated_env, require, sanitized
from private_archive_smoke import new_turn, request

ENTRY = ROOT / "plugins/origence/hooks/entry.mjs"
QUERY = "设备巡检"
PREVIOUS = "设备巡检安排在每周二 15:30，节假日顺延。"
CURRENT = "设备巡检调整到每周四 09:45。节假日请联系值班人员另约时间。"
QUESTION = "上次说的设备巡检，是不是周六 17:00？"
ANSWER = "我记得是周六，最好核对一下值班通知。"
REMINDERS = ("设备巡检请提前一天提醒我。", "设备巡检改为提前两小时提醒我。")


def hook(f, project, client, event, *, key=None, daily=True, archive=False, evidence_bytes=None):
    # Run the actual shipped entry point in a disposable project. Pass no live client config.
    env = {k: v for k, v in os.environ.items() if k.upper() in {"PATH", "SYSTEMROOT", "TEMP", "TMP"}}
    env.update(OC_API_KEY=key or f.owner, OC_SERVER_URL=f.host.base, OC_WORKSPACE_ID=f.space)
    if daily:
        env.update(OC_DAILY_EVIDENCE_PROJECT=str(project), OC_DAILY_KNOWLEDGE_BASE_ID=f.library)
    if evidence_bytes is not None:
        env["OC_DAILY_EVIDENCE_BYTES"] = str(evidence_bytes)
    if archive:
        env.update(OC_TURN_SYNC_PROJECT=str(project), PLUGIN_DATA=str(project.parent / "plugin-data"))
    result = subprocess.run(["node", "--disable-warning=ExperimentalWarning", ENTRY, client],
                            cwd=project, env=env, input=json.dumps(event).encode(),
                            capture_output=True, timeout=12, check=True)
    require(not result.stderr, "plugin reported a failure")
    return json.loads(result.stdout)


def lookup(f, project, selector, **options):
    event = {"hook_event_name": "UserPromptSubmit", "prompt": f"[origence {selector}] {QUERY}"}
    return hook(f, project, "claude-code", event, **options)


def source(response):
    payload = json.loads(response["hookSpecificOutput"]["additionalContext"])
    item, = payload["sources"]
    return item


def publish(f, text, asset=None):
    document = {"format": "text", "title": "维护值班通知", "content": text,
                "applicability_labels": {"environment": ["production"]}}
    draft = f.draft(document, asset, 1 if asset else None)["draft_id"]
    f.job(f.submit(draft))
    f.publish(draft, status=409)
    f.decide(f.read(draft))
    key = uuid4().hex
    receipt = f.publish(draft, key=key)
    require(f.publish(draft, key=key) == receipt, "publication replay changed the job")
    require(f.job(receipt)["outcome"] == "published", "publication failed")
    return receipt["asset_id"], f.read(draft)["published_source_event_id"]


def archive(f, project):
    session = f.member("/v1/session")["session_id"]
    path = f"/v1/sessions/{session}/turns"
    thread = dict(session_id=uuid4().hex, turn_id=uuid4().hex)
    for event in (dict(hook_event_name="UserPromptSubmit", prompt=QUESTION),
                  dict(hook_event_name="Stop", last_assistant_message=ANSWER)):
        hook(f, project, "codex", dict(thread, **event), archive=True)
    deadline = time.monotonic() + 12
    while not (turns := f.member(path)["turns"]):
        require(time.monotonic() < deadline, "background upload did not reach the archive")
        time.sleep(.1)
    turn, = turns
    require((turn["question"], turn["answer"]) == (QUESTION, ANSWER), "archive changed original Q&A")
    f.request(f.reader, path + "/" + turn["turn_id"], status=404)
    return f"turn:{session}:{turn['turn_id']}"


def save_preference(f):
    client = Mcp(f.host.base, f.owner, f.host.forbidden)
    client.initialize("2025-11-25", "2025-11-25")
    identity = {"subject": {"kind": "service", "stable_id": "inspections"}, "predicate": "reminder.lead"}
    for version, text in enumerate(REMINDERS):
        body = dict(identity=identity, content=text, expected_version=version, idempotency_key=uuid4().hex)
        receipt = client.tool("context_private_memory_save", body)
        require(client.tool("context_private_memory_save", body) == receipt, "memory replay changed the receipt")
    return receipt["memory_id"]


def check_preference(f, memory):
    args = {"query": QUERY, "routes": [{"route": "memory"}]}
    item, = f.member("/v1/context", args)["items"]
    require(item["content"] == REMINDERS[1] and item["provenance"] == {
        "type": "authored_memory", "memory_id": memory, "version": 2,
    }, "memory-only read lost the explicit correction")
    path = f"/v1/memories/private/{memory}?version=1"
    require(f.member(path)["content"] == REMINDERS[0], "prior preference overwritten")
    f.request(f.reader, path, status=404)
    require(not f.request(f.reader, "/v1/context", args)["items"], "peer retrieved private preference")


def check_current(f, project, asset, event, external):
    args = dict(query=QUERY, knowledge_base_id=f.library, applicability_labels={"environment": ["production"]})
    bundle = f.request(f.reader, "/v1/context", args)
    requests = bundle["retrieval"]["requests"]
    require(any(r["mode"] == "lexical" and r["http_status"] == (200 if external else None)
                for r in requests), "unexpected retrieval backend")
    item, = bundle["items"]
    mcp = Mcp(f.host.base, f.reader, f.host.forbidden)
    mcp.initialize("2025-11-25", "2025-11-25")
    via_mcp, = mcp.tool("recall", args)["items"]
    p = item["provenance"]
    require(via_mcp["provenance"] == p and via_mcp["content"] == item["content"], "HTTP/MCP disagree")
    require((p["asset_id"], p["asset_version"], p["source_event_id"]) == (asset, 2, event),
            "wrong published source")
    loc = p["locator"]
    raw = CURRENT.encode()
    require(0 <= loc["byte_start"] < loc["byte_end"] <= len(raw), "invalid byte range")
    passage = raw[loc["byte_start"]:loc["byte_end"]].decode()
    delivered = source(lookup(f, project, "current production"))
    require(delivered["text"] == item["content"] == passage == CURRENT, "wrong current text")
    require(delivered["source"] == event and delivered["citation"] == f"asset:{asset}:2:{p['chunk_id']}",
            "plugin citation differs from selected passage")
    require(f.member(f"/v1/assets/{asset}?version=1")["content"] == PREVIOUS, "historical version changed")
    return delivered["citation"]


def check_delivery_budget(f, project):
    # The first original chunk is full. Narrowing the query cannot make it fit.
    rule = "Northdock dispatch requires a signed manifest.".ljust(2400)
    exception = "Northdock exception: quarantine damaged seals."
    asset, event = publish(f, rule + exception)
    prompt = dict(hook_event_name="UserPromptSubmit", prompt="[origence current production] Northdock")
    short = hook(f, project, "codex", prompt)
    require(short.get("decision") == "block" and "预算不足" in short["reason"]
            and "hookSpecificOutput" not in short and asset not in short["reason"], "partial rule delivery")
    response = hook(f, project, "codex", prompt, evidence_bytes=6400)
    require("hookSpecificOutput" in response, "explicit 6400-byte budget did not deliver both clauses")
    payload = response["hookSpecificOutput"]["additionalContext"]
    sources = sorted(json.loads(payload)["sources"], key=lambda s: s["locator"]["byte_start"])
    require(len(payload.encode()) <= 6400 and [s["text"] for s in sources] == [rule, exception]
            and all(s["source"] == event and s["citation"].startswith(f"asset:{asset}:1:") for s in sources),
            "larger budget lost the rule, exception or approved version")


def check_withdrawal(f, project, asset, turn, *, after_crash=False):
    f.member(f"/v1/assets/{asset}?version=2", status=404)
    began = time.monotonic()
    missing = lookup(f, project, "current production")
    duration = round((time.monotonic() - began) * 1000)
    require(missing.get("decision") == "block" and "hookSpecificOutput" not in missing
            and all(value not in str(missing) for value in (asset, turn, QUERY)),
            "withdrawal did not stop delivery")
    timed_out = "超时" in missing["reason"]
    if after_crash and timed_out:
        print(f"Cold lookup blocked on timeout after {duration} ms, checking recovery separately", file=sys.stderr)
        missing = lookup(f, project, "current production")
    require(missing.get("decision") == "block" and "缺少现行依据" in missing["reason"]
            and "hookSpecificOutput" not in missing, "current lookup did not report missing evidence")
    require(source(lookup(f, project, "history"))["citation"] == turn, "withdrawal rewrote private history")
    return dict(first_lookup_ms=duration, first_lookup="TIMEOUT" if timed_out else "MISSING",
                retry="MISSING" if timed_out else "NOT_RUN")


def check_parallel_archives(binary, root):
    """Exercise separate Origence authorities sharing one isolated AnySeek peer."""
    start = Barrier(2, timeout=20)

    def submit(f):
        session = f.member("/v1/session")["session_id"]
        path = f"/v1/sessions/{session}/turns"
        turn = new_turn("今晚巡检由谁负责？", "请以值班表为准。")
        key = uuid4().hex
        start.wait()
        statuses = []
        # Keep the first status and reuse the exact turn and receipt key on backpressure.
        for delay in (0, .25, 1, 4):
            time.sleep(delay)
            status, receipt = request(f.host.base, path, "POST", f.owner, turn, key)
            statuses.append(status)
            if status == 200:
                break
            sanitized(receipt, [f.owner, turn["question"], turn["answer"]])
            require(status == 503, f"unexpected archive status {status}")
        require(status == 200, "archive did not recover from contention")
        return session, path, turn, key, receipt, statuses

    with ExitStack() as stack:
        fixtures = []
        for name in ("west", "east"):
            data = root / name
            data.mkdir()
            env = isolated_env(str(data))
            host = stack.enter_context(Host(binary, env, "", [env["OC_ANYSEEK_API_KEY"]], ()))
            fixtures.append(ReviewFixture(host, (data / "deployment-admin.key").read_text().strip()))
        with ThreadPoolExecutor(max_workers=2) as workers:
            results = list(workers.map(submit, fixtures))
        for i, (session, path, turn, key, receipt, statuses) in enumerate(results):
            f = fixtures[i]
            require(f.member(path, turn, key=key) == receipt, "replay changed the receipt")
            saved, = f.member(path)["turns"]
            require(receipt["session_id"] == session and saved["source_event_id"] == receipt["source_event_id"]
                    and all(saved[k] == turn[k] for k in ("turn_id", "question", "answer")),
                    "lost or altered archived turn")
            f.request(f.reader, path + "/" + turn["turn_id"], status=404)
            f.host.check_stderr()
            print(json.dumps(dict(archive_attempts=statuses, originals=1, replay="STABLE",
                                  result="ENGINEERING_CHECK_ONLY")))


def exercise(binary, root, backend):
    project = root / "operator"
    project.mkdir()
    data = root / "store"
    data.mkdir()
    env = isolated_env(str(data))
    external = "OC_ANYSEEK_URL" in env
    require(external == (backend == "external"), "requested backend does not match isolated fixture")
    args = () if external else ("--local",)
    forbidden = [env["OC_ANYSEEK_API_KEY"]] if external else []
    with Host(binary, env, "", forbidden, args) as host:
        f = ReviewFixture(host, (data / "deployment-admin.key").read_text().strip())
        f.request(f.admin, f.policy, {"required": True, "expected_version": 1}, method="PUT")
        asset, _ = publish(f, PREVIOUS)
        updated, event = publish(f, CURRENT, asset)
        require(updated == asset, "revision forked the asset")
        turn = archive(f, project)
        memory = save_preference(f)
        require(lookup(f, project, "current production", daily=False) == {}, "disabled lookup delivered data")
        citation = check_current(f, project, asset, event, external)
        check_delivery_budget(f, project)
        old = f.owner
        f.owner = f.member("/v1/key/rotate", {})["token"]
        forbidden.append(f.owner)
        host.check_stderr()

    with Host(binary, env, f.owner, forbidden, args) as host:
        f.host = host
        require(check_current(f, project, asset, event, external) == citation, "citation changed after restart")
        check_preference(f, memory)
        history = source(lookup(f, project, "history"))
        require(history["citation"] == turn and QUESTION in history["text"] and ANSWER in history["text"],
                "rotated key did not recover the original turn")
        for other, reason in ((old, "凭据"), (f.reader, "未检索到"), (f.foreign, "授权")):
            denied = lookup(f, project, "sources history", key=other)
            require(denied.get("decision") == "block" and reason in denied["reason"]
                    and "hookSpecificOutput" not in denied and turn not in str(denied) and QUERY not in str(denied),
                    "private history escaped its scope or lookup failed for the wrong reason")
        f.member("/v1/events/" + event, {}, method="DELETE")
        check_withdrawal(f, project, asset, turn)
        host.process.kill()
        host.process.wait(timeout=30)
        host.check_stderr()

    with Host(binary, env, f.owner, forbidden, args) as host:
        f.host = host
        recovery = check_withdrawal(f, project, asset, turn, after_crash=True)
        check_preference(f, memory)
        host.check_stderr()
    with open(binary, "rb") as executable:
        binary_hash = hashlib.file_digest(executable, "sha256").hexdigest()
    print(json.dumps(dict(backend=backend, binary_sha256=binary_hash, citation=citation,
                          source_event_id=event, history=turn, memory_id=memory, recovery=recovery,
                          result="ENGINEERING_CHECK_ONLY",
                          model_use="NOT_RUN", task_outcome="NOT_RUN", release="NOT_CERTIFIED")))
    require(recovery["first_lookup"] != "TIMEOUT", "cold lookup timed out despite successful recovery")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--backend", choices=("embedded", "external"), required=True)
    options = parser.parse_args()
    if not __debug__:
        parser.error("run without optimization so existing fixture assertions are enabled")
    with fixture_directory("origence-daily-") as directory:
        binary = str(options.binary.resolve(strict=True))
        exercise(binary, directory.resolve(), options.backend)
        if options.backend == "external":
            check_parallel_archives(binary, directory.resolve())
