#!/usr/bin/env python3
"""Exercise private archives through Origence HTTP, MCP and the Rust backup verifier."""
import argparse
import base64
import concurrent.futures
import contextlib
import hashlib
import http.server
import json
import os
from pathlib import Path
import secrets
import shutil
import socket
import sqlite3
import subprocess
import tempfile
import threading
import time
import urllib.error
import urllib.request
import uuid

from anyseek_smoke import wait_ready
from mcp_smoke import Host, Mcp, isolated_env
from native_fixture import admin_env, run as native_fixture, workspace as seed_workspace

MARKER = "privatearchiveneedle"
ANSWER = "Synthetic archive answer Café 审批 🦀"
OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def request(base, path, method="GET", token=None, body=None, key=None, headers=None, upstream_headers=None):
    headers = dict(headers or {})
    if token is not None:
        headers["Authorization"] = "Bearer " + token
    if body is not None:
        headers["Content-Type"] = "application/json"
        headers["Idempotency-Key"] = key or uuid.uuid4().hex
    data = json.dumps(body).encode() if body is not None else None
    call = urllib.request.Request(base + path, method=method, data=data, headers=headers)
    try:
        with OPENER.open(call, timeout=40) as response:
            if upstream_headers is not None:
                upstream_headers.update(response.headers.items())
            return response.status, json.load(response)
    except urllib.error.HTTPError as error:
        if upstream_headers is not None:
            upstream_headers.update(error.headers.items())
        data = error.read()
        return error.code, json.loads(data) if data.startswith(b"{") else None


def expect(result, status):
    assert result[0] == status, f"expected HTTP {status}, received {result[0]}"
    return result[1]


class Peer(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def read_json(self):
        return json.loads(self.rfile.read(int(self.headers["Content-Length"])))

    def reply(self, status, value, upstream_headers=None):
        data = json.dumps(value).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        for name, value in (upstream_headers or {}).items():
            if name.lower() in {"x-anyseek-request-id", "x-anyseek-error-code"}:
                self.send_header(name, value)
        self.end_headers()
        with contextlib.suppress(BrokenPipeError, ConnectionResetError):
            self.wfile.write(data)

    def do_GET(self):
        self.handle_call()

    def do_POST(self):
        self.handle_call()


class Model(Peer):
    def handle_call(self):
        body = self.read_json()
        assert self.path == "/v1/embeddings"
        text = body["input"].lower()
        vector = [1.0, 0.0, 0.0] if MARKER in text or "semantic paraphrase" in text else [0.0, 1.0, 0.0]
        self.reply(200, {"data": [{"embedding": vector}]})


class Proxy(Peer):
    def handle_call(self):
        peer = self.server
        body = self.read_json() if self.command == "POST" else None
        private = "/pr_" in self.path
        # Fault modes are armed for one request on the isolated peer.
        replace = self.path.endswith("/group/replace") and body
        group_read = self.path.endswith("/group/read") and body
        put = replace and body["records"]
        action = peer.action
        traced = getattr(peer, "traced_group", None)
        if private and traced:
            if group_read and traced in body["group_ids"]:
                peer.archive_reads.append("group_read")
            if f"/group?group_id={traced}" in self.path:
                peer.archive_reads.append("group_version")
            if self.path.endswith("/query") and body and any(
                traced in selector.get("String", {}).get("filter", []) for selector in body.get("filter", [])
            ):
                peer.archive_reads.append("browse_members")
        if private and put and action == "before":
            peer.action = None
            self.reply(503, {})
            return
        if private and action == "block_read":
            self.reply(503, {})
            return
        headers = {name: value for name in ("apikey", "X-AnySeek-Tenant", "X-AnySeek-Request-Id")
                   if (value := self.headers.get(name)) is not None}
        batch = private and group_read and len(body["group_ids"]) > 1
        if batch and action == "withdraw_before_batch":
            group = peer.withdraw_group
            assert group in body["group_ids"]
            peer.action = None
            withdrawn = expect(request(peer.upstream, self.path.removesuffix("read") + "replace", "POST",
                body={"operation_id": {"epoch": int(time.time() // 86400), "nonce": "page-withdraw-" + group},
                      "group_id": group, "expected_group_version": 1, "records": []}, headers=headers), 200)
            assert withdrawn["receipt"]["group_version"] == 2
        upstream_headers = {}
        status, value = request(peer.upstream, self.path, self.command, body=body, headers=headers,
                                upstream_headers=upstream_headers)
        page_reads = getattr(peer, "page_reads", None)
        if batch and page_reads is not None:
            page_reads.append((len(body["group_ids"]), status))
        if private and put and action == "after" and status == 200:
            peer.action = "block_read"
            self.reply(503, {})
            return
        if private and status == 200 and group_read and "body" in body.get("fields", []):
            if batch and action == "reorder_groups":
                value["groups"].reverse()
            if action == "hold_read":
                peer.action = None
                peer.entered.set()
                assert peer.release.wait(20)
            if action == "wrong_cut":
                value["visible_seq"] = 0
            for group in value["groups"]:
                if action == "missing_group":
                    group["group_version"], group["records"] = None, []
                if action == "missing":
                    group["records"] = [row for row in group["records"] if row["document"]["kind"] != "search"]
                if action == "wrong_group":
                    group["group_id"] = "wrong-isolated-group"
                if action == "corrupt":
                    for row in group["records"]:
                        if row["document"]["kind"] == "body":
                            row["document"]["body"]["answer"] = "Corrupted isolated fixture"
        self.reply(status, value, upstream_headers)


@contextlib.contextmanager
def peer(handler):
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        yield server, f"http://127.0.0.1:{server.server_port}"
    finally:
        server.shutdown()
        server.server_close()
        thread.join(timeout=5)


@contextlib.contextmanager
def native(binary, directory, port, secret):
    env = dict(os.environ, MASTER_KEY_SECRET=secret, RUST_LOG="error", ANYSEEK_STORAGE_BACKEND="local")
    key = base64.b64encode(hashlib.sha256(secret.encode()).digest()).decode()
    base = f"http://127.0.0.1:{port}"
    with tempfile.TemporaryFile() as log:
        process = subprocess.Popen([binary, "local_ip=127.0.0.1", f"local_port={port}",
                                    f"index_path={directory}"], env=env, stdout=log, stderr=log)
        try:
            wait_ready(process, base, key)
            yield base, key
        finally:
            process.terminate()
            try:
                process.wait(timeout=20)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()
            log.seek(0)
            data = log.read()
            assert MARKER.encode() not in data and key.encode() not in data


def archive_manifest(env, embedded, ok=True):
    child = native_fixture(env, "archive_manifest", embedded=embedded)
    assert (child.returncode == 0) == ok, "backup verifier status did not match"
    assert MARKER.encode() not in child.stderr
    return json.loads(child.stdout) if ok else None


def new_turn(question, answer=ANSWER):
    return {"turn_id": str(uuid.uuid4()), "question": question, "answer": answer, "used_evidence": []}


@contextlib.contextmanager
def database(directory):
    with contextlib.closing(sqlite3.connect(directory / "context.db", isolation_level=None)) as db:
        yield db


def check(directory, markers):
    with database(directory) as db:
        rows = db.execute("SELECT content FROM oc_events WHERE kind='session_turn'").fetchall()
        assert rows and all(row[0] == "" for row in rows)
    for path in directory.rglob("*"):
        if path.is_file() and "anyseek" not in path.relative_to(directory).parts:
            data = path.read_bytes()
            assert not any(marker.encode() in data for marker in markers), f"private body in {path.name}"


def run_contract(binary, root, model, anyseek):
    directory = root / "origence"
    directory.mkdir()
    env = isolated_env(str(directory))
    env.update(OC_ENABLE_MODELS="true", OC_EMBEDDING_BASE_URL=model + "/v1",
               OC_EMBEDDING_MODEL="synthetic-vector", OC_EMBEDDING_DIMENSION="3")
    env.pop("OC_ANYSEEK_URL", None)
    env.pop("OC_ANYSEEK_API_KEY", None)
    args = ["--local"] if anyseek is None else []
    forbidden = [MARKER, ANSWER]
    with contextlib.ExitStack() as stack:
        if anyseek:
            secret = secrets.token_hex(32)
            with socket.socket() as sock:
                sock.bind(("127.0.0.1", 0))
                port = sock.getsockname()[1]
            backend_dir = root / "native"
            backend = stack.enter_context(native(anyseek, backend_dir, port, secret))
            proxy, proxy_url = stack.enter_context(peer(Proxy))
            proxy.upstream, key = backend
            proxy.action = None
            proxy.entered = threading.Event()
            proxy.release = threading.Event()
            env.update(OC_ANYSEEK_URL=proxy_url, OC_ANYSEEK_API_KEY=key)
            forbidden.append(key)
        owner = seed_workspace(env, "private fixture")
        administrator = admin_env(env)
        foreign = seed_workspace(env, "second workspace", owner["workspace_id"])
        original_key = token = owner["token"]
        forbidden.extend([token, administrator, foreign["token"]])
        turn = new_turn(MARKER + " Café question")
        control = new_turn("Unrelated fixture orchard")
        rich = new_turn("界" * 21845 + "x", "\u0001" * 65535 + "y")
        assert len(rich["question"].encode()) == 65536 and len(rich["answer"].encode()) == 65536

        def start(binary=binary, env=env):
            return Host(binary, env, token, forbidden, args)

        with start() as host:
            session = host.request("/v1/session")["session_id"]
            route = f"/v1/sessions/{session}/turns"
            saved = []
            for item in (turn, control, rich):
                saved.append(host.request(route, item))
                time.sleep(0.005)
            with database(directory) as db:
                assert db.execute("SELECT COUNT(*) FROM oc_session_turns").fetchone() == (len(saved),)
                assert not db.execute(
                    "SELECT 1 FROM sqlite_schema WHERE name IN ('oc_private_archives','oc_private_archive_migration')"
                ).fetchall()
            context = {"query": MARKER, "routes": [{"route": "session"}]}
            keys = f"/admin/deployment/workspaces/{owner['workspace_id']}/keys"
            peer_key = expect(request(host.base, keys, "POST", administrator, {}), 200)["token"]
            forbidden.append(peer_key)
            peer_session = expect(request(host.base, "/v1/session", token=peer_key), 200)["session_id"]
            assert peer_session != session
            peer_route = f"/v1/sessions/{peer_session}/turns"
            peer_turn = new_turn("Independent member in the same workspace")
            expect(request(host.base, peer_route, "POST", peer_key, peer_turn), 200)
            expect(request(host.base, route + "/" + turn["turn_id"], token=peer_key), 404)
            expect(request(host.base, peer_route + "/" + peer_turn["turn_id"], token=token), 404)

        with start() as host:
            listed = host.request(route + "?limit=2")
            assert [item["turn_id"] for item in listed["turns"]] == [turn["turn_id"], control["turn_id"]]
            listing = host.request(route + f"?after={listed['next_after']}")
            assert listing["turns"][0]["question"] == rich["question"]
            assert listing["turns"][0]["answer"] == rich["answer"]
            listed_turn = dict(listing["turns"][0])
            extraction = listed_turn.pop("memory_extraction")
            assert extraction["id"] == saved[2]["memory_job_id"]
            assert host.request(route + "/" + rich["turn_id"]) == listed_turn
            assert host.request(route, turn) == saved[0]
            original = host.request(f"/v1/events/{saved[0]['source_event_id']}")
            assert json.loads(original["content"]) == {"question": turn["question"], "answer": turn["answer"]}
            mcp = Mcp(host.base, token, forbidden)
            mcp.initialize("2025-11-25", "2025-11-25")
            assert mcp.tool("context_turn_get", {"turn_id": turn["turn_id"]})["answer"] == ANSWER
            assert mcp.tool("context_turn_archive", {"turn": turn}) == saved[0]
            expect(request(host.base, route, "POST", token, dict(turn, answer="Changed synthetic answer")), 409)
            source = uuid.UUID(saved[0]["source_event_id"]).bytes
            with database(directory) as db:
                db.execute("UPDATE oc_events SET kind='knowledge' WHERE id=?", (source,))
            try:
                assert host.request(route + "/" + turn["turn_id"])["answer"] == ANSWER
                assert host.request("/v1/context", context)["items"][0]["provenance"]["turn_id"] == turn["turn_id"]
            finally:
                with database(directory) as db:
                    db.execute("UPDATE oc_events SET kind='session_turn' WHERE id=?", (source,))
            for mode, query in (("keyword", MARKER), ("vector", "semantic paraphrase"), ("hybrid", MARKER)):
                found = host.request("/v1/context", dict(context, query=query, mode=mode))
                assert found["items"][0]["provenance"]["turn_id"] == turn["turn_id"]
                assert len({item["provenance"]["turn_id"] for item in found["items"]}) == len(found["items"])
            shared = host.request("/v1/memories/identified", {
                "identity": {"subject": {"kind": "service", "stable_id": "session-smoke"},
                             "predicate": "fixture.shared", "context": {}},
                "content": "Workspace shared fixture banana. Café.",
            })
            wait_for(lambda: host.request(f"/v1/jobs/{shared['job_id']}")["state"] == "completed")
            assert host.request("/v1/search", {"query": "banana"})["hits"]
            empty = host.request("/v1/search", {"query": MARKER})
            assert empty["hits"] == []
            expect(request(host.base, route + "/" + turn["turn_id"], token=foreign["token"]), 404)
            other_results = expect(request(host.base, "/v1/context", "POST", foreign["token"], context), 200)
            assert other_results["items"] == []
            # Multiple client submissions settle to the first stable source ID.
            concurrent_turn = new_turn("Concurrent synthetic turn")
            with concurrent.futures.ThreadPoolExecutor(max_workers=5) as pool:
                results = list(pool.map(lambda _: host.request(route, concurrent_turn), range(5)))
            assert all(result == results[0] for result in results)
            source_path = f"/v1/events/{results[0]['source_event_id']}"
            assert json.loads(host.request(source_path)["content"])["question"] == concurrent_turn["question"]
            expect(request(host.base, source_path, "DELETE", token, {}, "withdraw-native-source"), 403)
            expect(request(host.base, route + "/" + concurrent_turn["turn_id"], token=token), 200)

            if anyseek:
                proxy.archive_reads = []
                proxy.traced_group = "t" + hashlib.sha256(f"{session}:{turn['turn_id']}".encode()).hexdigest()
                try:
                    assert host.request(route + "/" + turn["turn_id"])["answer"] == ANSWER
                    assert proxy.archive_reads == ["group_read"], proxy.archive_reads
                finally:
                    proxy.traced_group = None
                # The directory hit still exists. Losing the native group
                # is an integrity error on all read paths.
                proxy.action = "missing_group"
                try:
                    expect(request(host.base, f"/v1/events/{saved[0]['source_event_id']}", token=token), 503)
                    expect(request(host.base, route + "/" + turn["turn_id"], token=token), 503)
                    expect(request(host.base, "/v1/context", "POST", token, context), 503)
                finally:
                    proxy.action = None
                mixed_request = {"query": "Café", "routes": [{"route": "session"}, {"route": "memory"}]}
                mixed = host.request("/v1/context", mixed_request)
                assert {i["provenance"]["type"] for i in mixed["items"]} == {"asset_chunk", "session_turn"}
                proxy.entered.clear()
                proxy.release.clear()
                proxy.action = "hold_read"
                with concurrent.futures.ThreadPoolExecutor() as pool:
                    inflight = pool.submit(request, host.base, "/v1/context", "POST", token, mixed_request)
                    try:
                        assert proxy.entered.wait(15), "Context Bundle did not reach private body read"
                        expect(request(host.base, f"/v1/events/{shared['source_event_id']}",
                                       "DELETE", token, {}), 200)
                    finally:
                        proxy.release.set()
                    # A withdrawn participant invalidates the already computed native ranking.
                    failure = expect(inflight.result(), 503)
                    assert failure == {"error": {"code": "DEPENDENCY_UNAVAILABLE",
                                                 "message": "native retrieval became unavailable"}}
                remaining = host.request("/v1/context", mixed_request)
                assert {item["provenance"]["type"] for item in remaining["items"]} == {"session_turn"}
                assert "Workspace shared fixture banana." not in remaining["rendered_context"]
                assert host.request(route + "/" + turn["turn_id"])["answer"] == ANSWER

                proxy.action = "before"
                delayed = new_turn("unwrittenpendingneedle")
                expect(request(host.base, route, "POST", token, delayed, "unwritten"), 503)
                expect(request(host.base, route + "/" + delayed["turn_id"], token=token), 404)
                assert expect(request(host.base, "/v1/context", "POST", token,
                                      dict(context, query="unwrittenpendingneedle")), 200)["items"] == []
                # An unwritten native turn has no SQLite archive row to promote.
                with database(directory) as db:
                    assert db.execute("SELECT 1 FROM oc_session_turns WHERE turn_id=?",
                                      (uuid.UUID(delayed["turn_id"]).bytes,)).fetchone() is None
                expect(request(host.base, route, "POST", token, delayed, "unwritten"), 200)

                for action in ["missing", "wrong_group", "wrong_cut", "corrupt"]:
                    proxy.action = action
                    expect(request(host.base, route + "/" + turn["turn_id"], token=token), 503)
                proxy.action = "after"
                lost = new_turn("lostreceiptneedle")
                expect(request(host.base, route, "POST", token, lost, "lostreceipt"), 503)
                proxy.action = None

        with start() as host:
            if anyseek:
                found = host.request("/v1/context", dict(context, query="lostreceiptneedle"))
                assert found["items"][0]["provenance"]["turn_id"] == lost["turn_id"]
                recovered = host.request(route + "/" + lost["turn_id"])
                assert recovered["question"] == lost["question"]
                assert host.request(route, lost)["source_event_id"] == recovered["source_event_id"]
            rotate_path = "/v1/key/rotate"
            host.token = token
            if anyseek:
                proxy.entered.clear()
                proxy.release.clear()
                proxy.action = "hold_read"
                with concurrent.futures.ThreadPoolExecutor() as pool:
                    inflight = pool.submit(request, host.base, route + "/" + turn["turn_id"], "GET", token)
                    assert proxy.entered.wait(15)
                    rotation = host.request(rotate_path, {})
                    proxy.release.set()
                    expect(inflight.result(), 403)
            else:
                rotation = host.request(rotate_path, {})
            replacement = rotation["token"]
            forbidden.append(replacement)
            expect(request(host.base, route + "/" + turn["turn_id"], token=token), 401)
            rotated = expect(request(host.base, route + "/" + turn["turn_id"], token=replacement), 200)
            assert rotated["source_event_id"] == saved[0]["source_event_id"]
            expect(request(host.base, route + "/" + control["turn_id"], "DELETE", replacement), 405)
            expect(request(host.base, route + "/" + control["turn_id"], token=replacement), 200)


        token = replacement
        check(directory, [MARKER, ANSWER, "unwrittenpendingneedle", "lostreceiptneedle"])
        manifest = archive_manifest(env, not anyseek)
        assert manifest["format"] == "origence-private-archive-restore-v2"
        assert manifest["archived"] >= 2 and len(manifest["directory_sha256"]) == 64
        with database(directory) as db:
            try:
                db.execute("UPDATE oc_events SET content=? WHERE id=?", (ANSWER, source))
            except sqlite3.IntegrityError:
                pass
            else:
                raise AssertionError("SQLite accepted a private turn body")

        restored = root / "restored-origence"
        shutil.copytree(directory, restored)
        if not anyseek:
            incomplete = root / "authority-only"
            shutil.copytree(directory, incomplete, ignore=shutil.ignore_patterns("anyseek"))
            archive_manifest(dict(env, OC_DATA_DIR=str(incomplete)), True, ok=False)
        if anyseek:
            stack.close()
            native_copy = root / "restored-native"
            shutil.copytree(backend_dir, native_copy)
            stack.enter_context(native(anyseek, native_copy, port, secret))
            # Keep the endpoint name saved in the binding, and change the data
            # only behind it. A different endpoint requires a separate policy.
            proxy_server = http.server.ThreadingHTTPServer(("127.0.0.1", int(proxy_url.rsplit(":", 1)[1])), Proxy)
            proxy_server.upstream, proxy_server.action = proxy.upstream, None
            thread = threading.Thread(target=proxy_server.serve_forever, daemon=True)
            thread.start()
            stack.callback(proxy_server.server_close)
            stack.callback(proxy_server.shutdown)
        restore_env = dict(env, OC_DATA_DIR=str(restored))
        restored_manifest = archive_manifest(restore_env, not anyseek)
        assert restored_manifest == manifest
        with start(env=restore_env) as host:
            assert host.request(route + "/" + turn["turn_id"])["answer"] == ANSWER
            expect(request(host.base, route + "/" + turn["turn_id"], token=original_key), 401)
            expect(request(host.base, route + "/" + turn["turn_id"], token=peer_key), 404)
            restored_peer = expect(request(host.base, peer_route + "/" + peer_turn["turn_id"], token=peer_key), 200)
            assert restored_peer["question"] == peer_turn["question"]
            assert host.request(route + "?limit=1")["turns"][0]["sequence"] == 1
            assert host.request("/v1/context", context)["items"][0]["provenance"]["turn_id"] == turn["turn_id"]
            assert host.request("/v1/context", dict(context, query="semantic paraphrase", mode="vector"))["items"][0]["provenance"]["turn_id"] == turn["turn_id"]
            assert host.request("/v1/search", {"query": MARKER})["hits"] == []
            history = host.request(route)
            clear = f"/v1/sessions/{session}?through_sequence={history['through_sequence']}"
            expect(request(host.base, clear, "DELETE", token), 404)
            assert host.request(route) == history
            check_batched_pages(host, route, session, history["through_sequence"],
                                proxy_server if anyseek else None)


def check_batched_pages(host, route, session, after, proxy):
    def save(turns):
        for turn in turns:
            assert host.request(route, turn)["turn_id"] == turn["turn_id"]

    def read_page(path, expected, outcomes):
        if proxy:
            proxy.page_reads = []
        try:
            page = expect(request(host.base, path, token=host.token), 200)
            assert [row["turn_id"] for row in page["turns"]] == [row["turn_id"] for row in expected]
            assert all((row["question"], row["answer"]) == (turn["question"], turn["answer"])
                       for row, turn in zip(page["turns"], expected))
            if proxy:
                assert proxy.page_reads == outcomes, proxy.page_reads
            return page
        finally:
            if proxy:
                proxy.page_reads = None

    small = [new_turn(f"Synthetic page note {i}") for i in range(17)]
    save(small)
    small_path = route + f"?after={after}&limit=17"
    first = read_page(small_path, small, [(16, 200)])
    assert first["next_after"] == int(after) + 17

    question, answer = "\u0001" * 65535 + "Q", "\u0002" * 65535 + "A"
    large = [new_turn(question, answer) for _ in range(11)]
    assert sum(len(json.dumps(turn).encode()) for turn in large) > 8 * 1024 * 1024
    save(large)
    last = read_page(route + f"?after={first['next_after']}&limit=11", large,
                     [(11, 400), (5, 200), (6, 200)])
    assert last["next_after"] == first["next_after"] + 11

    if proxy:
        proxy.action = "reorder_groups"
        try:
            expect(request(host.base, small_path, token=host.token), 503)
        finally:
            proxy.action = None
        proxy.withdraw_group = "t" + hashlib.sha256(f"{session}:{small[0]['turn_id']}".encode()).hexdigest()
        proxy.action = "withdraw_before_batch"
        withdrawn = read_page(small_path, small[1:], [(16, 200)])
        assert withdrawn["next_after"] == first["next_after"]


def wait_for(predicate):
    until = time.monotonic() + 15
    while not predicate():
        assert time.monotonic() < until, "fixture did not converge"
        time.sleep(0.05)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True)
    parser.add_argument("--anyseek-binary")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="origence-private-archive-") as root, peer(Model) as (_, model):
        run_contract(str(Path(args.binary).resolve()), Path(root), model,
                     str(Path(args.anyseek_binary).resolve()) if args.anyseek_binary else None)
    print("Private archive HTTP, isolation, integrity, recovery and restore contract passed.")


if __name__ == "__main__":
    main()
