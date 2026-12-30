#!/usr/bin/env python3
"""Exercise private archives or paired same-mode restore with real Origence and AnySeek."""
import argparse
import base64
import concurrent.futures
import contextlib
import hashlib
import http.server
import json
import os
from pathlib import Path
import re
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


def request(base, path, method="GET", token=None, body=None, key=None, headers=None,
            upstream_headers=None, raw=False):
    headers = dict(headers or {})
    if token is not None:
        headers["Authorization"] = "Bearer " + token
    if body is not None:
        headers["Content-Type"] = "application/octet-stream" if isinstance(body, bytes) else "application/json"
        headers["Idempotency-Key"] = key or uuid.uuid4().hex
    data = body if body is None or isinstance(body, bytes) else json.dumps(body).encode()
    call = urllib.request.Request(base + path, method=method, data=data, headers=headers)
    try:
        with OPENER.open(call, timeout=40) as response:
            if upstream_headers is not None:
                upstream_headers.update(response.headers.items())
            return response.status, response.read() if raw else json.load(response)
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
def native(binary, directory, port, secret, *, graceful=False, processes=None):
    env = dict(os.environ, MASTER_KEY_SECRET=secret, RUST_LOG="error", ANYSEEK_STORAGE_BACKEND="local")
    key = base64.b64encode(hashlib.sha256(secret.encode()).digest()).decode()
    base = f"http://127.0.0.1:{port}"
    with tempfile.TemporaryFile() as log:
        process = subprocess.Popen([binary, "local_ip=127.0.0.1", f"local_port={port}",
                                    f"index_path={directory}"], env=env, stdout=log, stderr=log)
        try:
            wait_ready(process, base, key)
            if processes is not None:
                processes["anyseek"] = process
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
        if graceful:
            assert process.returncode == 0, "AnySeek did not shut down cleanly"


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
            ordinary_query = {"query": MARKER}
            ordinary_bundle = mcp.tool("recall", ordinary_query)
            assert [r["route"] for r in ordinary_bundle["routes"]] == [
                "memory", "knowledge", "learning", "session",
            ]
            assert len(ordinary_bundle["items"]) == 1 and ANSWER in ordinary_bundle["rendered_context"]
            provenance = ordinary_bundle["items"][0]["provenance"]
            assert (provenance["type"], provenance["session_id"], provenance["turn_id"],
                    provenance["source_event_id"]) == (
                "session_turn", session, turn["turn_id"], saved[0]["source_event_id"],
            )
            assert host.request("/v1/context", ordinary_query)["items"] == []
            explicit_memory = dict(ordinary_query, routes=[{"route": "memory"}])
            assert mcp.tool("recall", explicit_memory)["items"] == []
            for other_key in (peer_key, foreign["token"]):
                other_mcp = Mcp(host.base, other_key, forbidden)
                other_mcp.initialize("2025-11-25", "2025-11-25")
                assert other_mcp.tool("recall", ordinary_query)["items"] == []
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
            saved_memory = mcp.tool("context_private_memory_save", {
                "idempotency_key": "authored-in-recall", "expected_version": 0,
                "identity": {"subject": {"kind": "service", "stable_id": "archive-smoke"},
                             "predicate": "fixture.preference"},
                "content": "Café synthetic private preference.",
            })
            mixed_default = mcp.tool("recall", {"query": "Café"})
            assert {item["provenance"]["type"] for item in mixed_default["items"]} == {
                "asset_chunk", "authored_memory", "session_turn",
            }
            selected = mcp.tool("recall", {
                "query": "Café", "applicability_labels": {"environment": ["production"]},
            })
            assert [r["route"] for r in selected["routes"]] == ["knowledge"]
            assert selected["items"] == []
            host.request(f"/v1/memories/private/{saved_memory['memory_id']}",
                         {"expected_version": saved_memory["version"]}, method="DELETE")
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
                changed = dict(delayed, question="changed after native write failure")
                expect(request(host.base, route, "POST", token, changed, "new-key"), 409)
                recovered = expect(request(host.base, route, "POST", token, delayed, "unwritten"), 200)
                assert host.request(route, delayed) == recovered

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


def hook_recovery(binary, root, anyseek):
    class Busy(Proxy):
        def handle_call(self):
            if self.command == "POST" and self.path == "/api/v1/index" and self.server.action == "busy":
                self.read_json()
                self.server.rejected += 1
                self.reply(429, {}, {"x-anyseek-error-code": "busy", "x-anyseek-request-id": "a" * 32})
                return
            super().handle_call()

    directory = root / "origence"
    project = root / "project"
    project.mkdir()
    directory.mkdir()
    env = isolated_env(str(directory))
    administrator = admin_env(env)
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    with native(anyseek, root / "search", port, secrets.token_hex(32)) as backend, peer(Busy) as (proxy, endpoint):
        proxy.upstream, key = backend
        proxy.action, proxy.rejected = "busy", 0
        env.update(OC_ANYSEEK_URL=endpoint, OC_ANYSEEK_API_KEY=key, RUST_LOG="warn,origence::anyseek=debug")
        forbidden = [administrator, key, MARKER, ANSWER]
        with Host(binary, env, administrator, forbidden) as host:
            bind = host.base.removeprefix("http://")
            path = f"/admin/deployment/workspaces/{uuid.uuid4()}"
            token = host.request(path, {"name": "offline"}, method="PUT")["key"]["token"]
            forbidden.append(token)
            host.token = token
            route = f"/v1/sessions/{host.request('/v1/session')['session_id']}/turns"
            failed = expect(request(host.base, route, "POST", token, new_turn("unaccepted")), 503)
            assert failed["error"]["code"] == "DEPENDENCY_UNAVAILABLE" and proxy.rejected == 1
            data = root / "plugin"
            child = dict(isolated_env(str(project)), PLUGIN_DATA=str(data), OC_TURN_SYNC_PROJECT="*",
                         OC_API_KEY=token, OC_SERVER_URL=host.base)

            def hook(event, **body):
                payload = dict(session_id="session", turn_id="cold", hook_event_name=event, **body)
                entry = Path(__file__).resolve().parents[1] / "plugins/origence/hooks/entry.mjs"
                result = subprocess.run(["node", "--disable-warning=ExperimentalWarning", entry, "codex"],
                                        env=child, cwd=project, input=json.dumps(payload).encode(),
                                        capture_output=True, timeout=10, check=True)
                assert not result.stderr and result.stdout == b"{}\n"

            hook("UserPromptSubmit", prompt=MARKER)
            started = time.monotonic()
            hook("Stop", last_assistant_message=ANSWER)
            elapsed_ms = round((time.monotonic() - started) * 1000)
            queue, = data.glob("*/turns-v1.json")
            turn, = json.loads(queue.read_text())["pending"]
            receipts = queue.with_name("receipts-v1.json")
            assert turn["question"] == MARKER and turn["answer"] == ANSWER
            print(f"Stop returned in {elapsed_ms} ms with one pending turn", flush=True)
            deadline = started + 80
            while proxy.rejected < 7:
                assert time.monotonic() < deadline, "uploader did not exhaust its five backoffs"
                time.sleep(0.1)
            with contextlib.closing(sqlite3.connect(queue.with_name("sender.node-lock"))) as db:
                db.execute("BEGIN IMMEDIATE")
            assert not receipts.exists() and host.request(route)["turns"] == []
            print("PASS: HTTP 503 and six refused uploader attempts, no false receipt", flush=True)
            diagnostics = [line for line in host.check_stderr().splitlines()
                           if "AnySeek temporarily unavailable" in line]
            assert len(diagnostics) == 7
            assert all(all(field in line for field in ("429", "busy", "create", "a" * 32))
                       for line in diagnostics)
        proxy.action = None
        with Host(binary, env, token, forbidden, bind=bind) as host:
            hook("SessionEnd")
            wait_for(receipts.exists)
            assert json.loads(receipts.read_text()) == {turn["queued_id"]: None}
            hook("SessionEnd")
            assert not json.loads(queue.read_text())["pending"]
            stored, = host.request(route)["turns"]
            assert stored["turn_id"] == turn["turn_id"] and stored["question"] == MARKER
            mcp = Mcp(host.base, token, forbidden)
            mcp.initialize("2025-11-25", "2025-11-25")
            assert mcp.tool("context_turn_get", {"turn_id": turn["turn_id"]})["answer"] == ANSWER
            host.check_stderr()
            print("PASS: service restart, queue drained once, HTTP/MCP readback")


def backup_seed(host, administrator):
    def workspace(name):
        path = f"/admin/deployment/workspaces/{uuid.uuid4()}"
        return expect(request(host.base, path, "PUT", administrator, {"name": name}), 200)["key"]["token"]

    original_key = host.token = workspace("Backup owner")
    foreign_key = workspace("Backup foreign")
    host.forbidden.extend([original_key, foreign_key])

    def publish(marker, body, previous=None):
        upload = expect(request(host.base, "/v1/files?name=fixture.txt&format=text", "POST",
                                host.token, body), 200)
        receipt = host.request("/v1/knowledge", {
            "title": marker, "format": "text", "file_id": upload["file_id"],
            "asset_id": previous["asset_id"] if previous else None,
            "expected_version": 1 if previous else None,
        })
        host.wait_for_publication(receipt)
        return dict(receipt, file_id=upload["file_id"])

    raw = [f"pairedbackupneedle Révision {number} 审批 🦀\r\n".encode() for number in (1, 2)]
    old = publish("pairedbackupneedle", raw[0])
    current = publish("pairedbackupneedle", raw[1], previous=old)
    withdrawn = publish("pairedwithdrawnneedle", b"pairedwithdrawnneedle\r\n")
    host.request(f"/v1/events/{withdrawn['source_event_id']}", {}, method="DELETE")
    replacement = host.request("/v1/key/rotate", {})["token"]
    host.token = replacement
    host.forbidden.append(replacement)
    return (old, current), raw, withdrawn, original_key, foreign_key


def backup_witness(host, versions, raw, withdrawn, original_key, foreign_key):
    asset_path = f"/v1/assets/{versions[0]['asset_id']}"
    exact = []
    for version, (receipt, original) in enumerate(zip(versions, raw), 1):
        assert receipt["asset_id"] == versions[0]["asset_id"]
        item = host.request(f"{asset_path}?version={version}")
        assert item["version"] == version and item["source_event_id"] == receipt["source_event_id"]
        assert f"Révision {version} 审批 🦀" in item["content"]
        file_path = f"/v1/files/{receipt['file_id']}"
        source_path = f"/v1/events/{receipt['source_event_id']}"
        source = host.request(source_path)
        assert source["event_id"] == receipt["source_event_id"] and source["file_id"] == receipt["file_id"]
        assert expect(request(host.base, file_path, token=host.token, raw=True), 200) == original
        job = host.request(f"/v1/jobs/{receipt['job_id']}")
        assert job["state"] == "completed" and job["result"]["version"] == version
        exact.append({"asset": item, "source": source})
        for path in (file_path, source_path, f"{asset_path}?version={version}"):
            expect(request(host.base, path, token=foreign_key), 404)

    assert host.request(asset_path) == exact[-1]["asset"]
    expect(request(host.base, asset_path, token=original_key), 401)
    query = {"query": "pairedbackupneedle", "mode": "keyword"}
    hits = host.request("/v1/search", query)["hits"]
    assert len(hits) == 1
    hit = hits[0]
    current = versions[-1]
    assert (hit["asset_id"], hit["version"], hit["source_event_id"]) == (
        current["asset_id"], 2, current["source_event_id"])
    locator = hit["locator"]
    start, end = locator["byte_start"], locator["byte_end"]
    assert 0 <= start < end <= len(raw[-1])
    assert raw[-1][start:end].decode() == hit["content"]
    assert expect(request(host.base, "/v1/search", "POST", foreign_key, query), 200)["hits"] == []
    for path in (f"/v1/assets/{withdrawn['asset_id']}", f"/v1/assets/{withdrawn['asset_id']}?version=1",
                 f"/v1/events/{withdrawn['source_event_id']}"):
        expect(request(host.base, path, token=host.token), 404)
    assert host.request("/v1/search", {"query": "pairedwithdrawnneedle"})["hits"] == []
    return {"versions": exact, "chunk_id": hit["chunk_id"], "locator": locator}


def check_backup_collection(endpoint, scope, *, present):
    base, key = endpoint
    headers = {"apikey": key, "X-AnySeek-Tenant": scope["tenant_id"]}
    collection = f"ws_{uuid.UUID(scope['workspace_id']).hex}"
    listed = expect(request(base, "/api/v1/index", headers=headers), 200)
    assert any(entry["id"] == collection for entry in listed) == present, (
        "published workspace collection presence did not match the restore case")
    expect(request(base, f"/api/v1/index/{collection}", headers=headers), 200 if present else 403)


def verified_copy(source, destination):
    def manifest(directory):
        files = {}
        for path in directory.rglob("*"):
            if path.is_file():
                with path.open("rb") as stream:
                    files[path.relative_to(directory)] = hashlib.file_digest(stream, "sha256").digest()
        return files

    before = manifest(source)
    shutil.copytree(source, destination)
    assert before and manifest(destination) == before, "paired backup file set or digest changed"


def paired_backup(binary, root, anyseek, medium):
    directory = root / "origence"
    directory.mkdir()
    env = isolated_env(str(directory))
    env.pop("OC_ANYSEEK_URL", None)
    env.pop("OC_ANYSEEK_API_KEY", None)
    administrator = admin_env(env)
    forbidden = [administrator]
    args = [] if anyseek else ["--local"]
    backup = medium / "origence"
    restored = root / "restored"

    def start(location, token, startup_env):
        return Host(binary, dict(startup_env, OC_DATA_DIR=str(location)), token, forbidden, args)

    if anyseek:
        secret = secrets.token_hex(32)
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            port = sock.getsockname()[1]
        backend = native(anyseek, root / "search", port, secret, graceful=True)
    else:
        backend = contextlib.nullcontext()

    with backend as source_endpoint:
        if source_endpoint:
            base, source_key = source_endpoint
            env.update(OC_ANYSEEK_URL=base, OC_ANYSEEK_API_KEY=source_key)
            forbidden.append(source_key)
        with start(directory, administrator, env) as host:
            fixture = backup_seed(host, administrator)
            before = backup_witness(host, *fixture)
            token = host.token
            if source_endpoint:
                scope = host.request("/v1/whoami")
                check_backup_collection(source_endpoint, scope, present=True)
            host.process.terminate()
            assert host.process.wait(timeout=45) == 0, "Origence did not shut down cleanly"
            host.check_stderr()
        verified_copy(directory, backup)
        if source_endpoint:
            headers = {"apikey": source_key}
            epoch = int(time.time() // 86400)
            backup_body = {"operation_id": {"epoch": epoch, "nonce": uuid.uuid4().hex}}
            saved = expect(request(base, "/api/v1/service-backups", "POST", body=backup_body, headers=headers), 200)
            assert re.fullmatch("[a-f0-9]{64}", saved["backup_id"])
            archive = "service-backup-" + saved["backup_id"]
            verified_copy(root / "search" / archive, medium / archive)

    restore_env = dict(env)
    startup_admin = admin_env(restore_env)
    assert startup_admin != administrator
    forbidden.append(startup_admin)
    incomplete = root / "incomplete"
    shutil.copytree(backup, incomplete, ignore=shutil.ignore_patterns("anyseek"))
    if anyseek:
        # The original service is stopped. Only the exported archive is available
        # to the replacement service, with a clean catalog and a fresh credential.
        staging = root / "staging"
        with native(anyseek, staging, port, secrets.token_hex(32), graceful=True) as (base, staging_key):
            verified_copy(medium / archive, staging / archive)
            restore_body = {"operation_id": {"epoch": int(time.time() // 86400), "nonce": uuid.uuid4().hex},
                            "backup_id": saved["backup_id"]}
            target = expect(request(base, "/api/v1/service-restores", "POST", body=restore_body,
                                    headers={"apikey": staging_key}), 200)
            assert target["started"] is False and target["snapshot"]["restored_from"] == saved["backup_id"]
            search_root = Path(target["target_root"]).resolve()
            assert search_root.parent == root and search_root.name.startswith("restored-service-")
        restore_secret = secrets.token_hex(32)
        assert restore_secret != secret
        missing = native(anyseek, root / "empty-search", port, restore_secret, graceful=True)
        recovered = native(anyseek, search_root, port, restore_secret, graceful=True)
        # The CLI masks backend details. The authenticated probes below
        # establish that the committed collection is absent.
        reason = "local storage unavailable"
    else:
        missing = recovered = contextlib.nullcontext()
        reason = "local AnySeek data directory is missing for the existing backend binding"
    with missing as empty_endpoint:
        if empty_endpoint:
            check_backup_collection(empty_endpoint, scope, present=False)
            restore_env["OC_ANYSEEK_API_KEY"] = empty_endpoint[1]
            forbidden.append(empty_endpoint[1])
        failed = subprocess.run([binary, "serve", "--bind", "127.0.0.1:0", *args],
                                cwd=incomplete, env=dict(restore_env, OC_DATA_DIR=str(incomplete)),
                                capture_output=True, timeout=30)
        assert failed.returncode == 1 and b'"listening"' not in failed.stdout, (
            "expected a controlled startup refusal before Origence listened")
        assert failed.stderr.splitlines()[-1:] == [f"Error: {reason}".encode()], (
            f"expected startup to fail with {reason}")
        if empty_endpoint:
            check_backup_collection(empty_endpoint, scope, present=False)

    verified_copy(backup, restored)
    with contextlib.closing(sqlite3.connect((restored / "context.db").as_uri() + "?mode=ro", uri=True)) as db:
        assert db.execute("PRAGMA integrity_check").fetchall() == [("ok",)]
        assert db.execute("PRAGMA foreign_key_check").fetchall() == []
    with contextlib.ExitStack() as stack:
        restored_endpoint = stack.enter_context(recovered)
        if restored_endpoint:
            assert restored_endpoint == empty_endpoint
            check_backup_collection(restored_endpoint, scope, present=True)
            expect(request(restored_endpoint[0], "/api/v1/index",
                           headers={"apikey": source_key, "X-AnySeek-Tenant": scope["tenant_id"]}), 401)
        host = stack.enter_context(start(restored, token, restore_env))
        admin_path = "/admin/deployment/me"
        assert expect(request(host.base, admin_path, token=administrator), 200)["role"] == "deployment_admin"
        for credential in (startup_admin, token):
            denied = expect(request(host.base, admin_path, token=credential), 401)
            assert denied["error"]["code"] == "UNAUTHENTICATED"
        after = backup_witness(host, *fixture)
        assert after == before, "exact versions, source events, or search locator changed in restore"
        host.process.terminate()
        assert host.process.wait(timeout=45) == 0, "restored Origence did not shut down cleanly"
        host.check_stderr()

    mode = "standalone" if anyseek else "embedded"
    print(f"PASS {mode}: SHA-256 verified copies, separate filesystem={medium.stat().st_dev != root.stat().st_dev}")
    print(f"PASS {mode}: incomplete pair rejected ({reason}); complete pair ready")
    print(f"PASS {mode}: original administrator authenticated; alternate bootstrap key and member denied")
    if anyseek:
        print("PASS standalone: authenticated probes confirm the committed collection is absent before restore "
              "and present in the recovered root")
        print("PASS standalone: restored AnySeek authenticates with new service key and denies the old key")
    print(f"PASS {mode}: exact v1/v2, completed jobs, original UTF-8 bytes, source events and locator, "
          "foreign workspace and rotated key denial, withdrawal")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True)
    parser.add_argument("--anyseek-binary")
    parser.add_argument("--paired-backup", action="store_true",
                        help="run the paired backup acceptance instead of the private archive contract (Linux)")
    parser.add_argument("--backup-parent", type=Path, help="parent for a temporary backup copy on a test mount")
    parser.add_argument("--hook-recovery", action="store_true",
                        help="verify the real Node uploader across bounded AnySeek overload and restart")
    args = parser.parse_args()
    if not __debug__:
        parser.error("run without optimization so fixture assertions are enabled")
    binary = str(Path(args.binary).resolve())
    anyseek = str(Path(args.anyseek_binary).resolve()) if args.anyseek_binary else None
    if args.hook_recovery:
        if not anyseek or args.paired_backup or args.backup_parent or os.name != "posix":
            parser.error("--hook-recovery needs Linux, Node and --anyseek-binary without backup options")
        with tempfile.TemporaryDirectory(prefix="origence-hook-") as root:
            hook_recovery(binary, Path(root).resolve(), anyseek)
        return
    if args.paired_backup:
        if os.name != "posix":
            parser.error("use the manual Windows procedure in the operations guide")
        with tempfile.TemporaryDirectory(prefix="origence-paired-backup-") as root, \
                tempfile.TemporaryDirectory(dir=args.backup_parent, prefix="origence-medium-") as medium:
            paired_backup(binary, Path(root).resolve(), anyseek, Path(medium).resolve())
        return
    if args.backup_parent:
        parser.error("--backup-parent requires --paired-backup")
    with tempfile.TemporaryDirectory(prefix="origence-private-archive-") as root, peer(Model) as (_, model):
        run_contract(binary, Path(root), model, anyseek)
    print("Private archive HTTP, isolation, integrity, recovery and restore contract passed.")


if __name__ == "__main__":
    main()
