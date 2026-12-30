"""Exercise the directory sync CLI against a disposable real Origence host."""
import argparse
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
from threading import Thread
from urllib.error import HTTPError
from urllib.request import ProxyHandler, Request, build_opener

from knowledge_review_smoke import ADMIN, ReviewFixture, text_pdf
from mcp_smoke import Host, fixture_directory, isolated_env

SCRIPT = Path(__file__).with_name("directory_sync.py")


@contextmanager
def replay_proxy():
    class Handler(BaseHTTPRequestHandler):
        def handle_request(self):
            sample = self.server
            headers = {k: v for k, v in self.headers.items() if k.lower() in
                       {"authorization", "x-origence-workspace", "content-type", "idempotency-key"}}
            body = self.rfile.read(int(self.headers["Content-Length"])) if "Content-Length" in self.headers else None
            if self.command == "POST" and self.path == "/v1/knowledge" and sample.before_write:
                before_write, sample.before_write = sample.before_write, None
                before_write()
            try:
                response = sample.opener.open(Request(sample.upstream + self.path, body, headers,
                                                      method=self.command), timeout=10)
            except HTTPError as error:
                response = error
            with response:
                data = response.read()
                status = response.status
            if self.command == "POST":
                sample.post_paths.append(self.path)
            elif self.command == "GET" and self.path.startswith("/v1/assets"):
                sample.asset_reads.append(self.path)
                if sample.fail_catalog and self.path.startswith("/v1/assets?"):
                    sample.fail_catalog = False
                    status, data = 503, b'{"error":{"code":"DEPENDENCY_UNAVAILABLE"}}'
            if sample.lose_receipt and self.command == "POST" and self.path == "/v1/knowledge" and status == 200:
                sample.lose_receipt = False
                sample.lost = json.loads(data)
                self.close_connection = True
                self.connection.shutdown(socket.SHUT_RDWR)
                return
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        do_GET = do_POST = do_PUT = handle_request

        def log_message(self, *args):
            pass

    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        server.opener = build_opener(ProxyHandler({}))
        server.lose_receipt = False
        server.before_write = None
        server.lost = None
        server.post_paths = []
        server.asset_reads = []
        server.fail_catalog = False
        server.url = f"http://127.0.0.1:{server.server_port}"
        thread = Thread(target=server.serve_forever)
        thread.start()
        try:
            yield server
        finally:
            server.shutdown()
            thread.join(timeout=5)


def invoke(proxy, folder, state, workspace, library, owner, expected=0, args=()):
    run = subprocess.run([sys.executable, str(SCRIPT), "--directory", str(folder), "--state", str(state),
                          "--workspace", workspace, "--library", library, "--server", proxy.url, *args],
                         env=dict(os.environ, OC_WORKSPACE_KEY=owner), capture_output=True, text=True, timeout=40)
    assert run.returncode == expected and owner not in run.stdout + run.stderr, (
        run.returncode, run.stdout, run.stderr)
    if not run.stdout:
        return run.stderr
    return {row["path"]: row for row in json.loads(run.stdout)}


def exercise(host, proxy, root, admin):
    probe = ReviewFixture(host, admin)
    directory, manifest = root / "directory", root / "binding.json"
    directory.mkdir()
    guide = directory / "a-guide.txt"
    old = "directionsyncpolicy original limit 100\n"
    new = "directionsyncpolicy updated limit 80\n"
    guide.write_text(old, encoding="utf-8", newline="\n")
    pdf = directory / "b-manual.pdf"
    original_pdf = text_pdf(["directories portable policy 100"])
    pdf.write_bytes(original_pdf)
    if os.name != "nt":
        outside = root / "outside"
        outside.mkdir()
        (outside / "untested-scope.txt").write_text("must stay outside the binding", encoding="utf-8", newline="\n")
        (directory / "external.txt").symlink_to(outside / "untested-scope.txt")
        (directory / "external-folder").symlink_to(outside, target_is_directory=True)
    input_args = (proxy, directory, manifest, probe.space, probe.library, probe.owner)
    first = invoke(*input_args)
    assert set(first) == {"a-guide.txt", "b-manual.pdf"}
    assert {line["state"] for line in first.values()} == {"published"}
    guide_id = first["a-guide.txt"]["asset_id"]
    first_source = first["a-guide.txt"]["source_event_id"]
    pdf_id = first["b-manual.pdf"]["asset_id"]
    posts = len(proxy.post_paths)
    proxy.asset_reads.clear()
    assert {line["state"] for line in invoke(*input_args).values()} == {"unchanged"}
    assert len(proxy.asset_reads) == 1 and proxy.asset_reads[0].startswith("/v1/assets?"), proxy.asset_reads
    snapshot = manifest.read_bytes()
    proxy.fail_catalog = True
    failed = invoke(*input_args, expected=1)
    assert len(failed) == 2 and all(row["state"] == "error" and "503" in row["error"] for row in failed.values())
    assert manifest.read_bytes() == snapshot and len(proxy.post_paths) == posts

    # Use the preview journal's original shape on this freshly issued Key.
    before = probe.member("/v1/whoami")
    legacy = json.loads(manifest.read_text())
    assert legacy["binding"].pop("logical_key_id") == before["logical_key_id"] == before["id"]
    legacy["binding"]["id"] = before["id"]
    manifest.write_text(json.dumps(legacy))
    original_token = probe.owner
    probe.owner = probe.request(original_token, "/v1/key/rotate", {}, method="POST")["token"]
    host.forbidden.append(probe.owner)
    probe.request(original_token, "/v1/whoami", status=401)
    assert "HTTP 401" in invoke(*input_args, expected=1)
    after = probe.member("/v1/whoami")
    assert before["id"] != after["id"] and before["logical_key_id"] == after["logical_key_id"]
    input_args = (proxy, directory, manifest, probe.space, probe.library, probe.owner)
    again = invoke(*input_args)
    assert {line["state"] for line in again.values()} == {"unchanged"} and len(proxy.post_paths) == posts
    assert again["a-guide.txt"]["source_id"] == first["a-guide.txt"]["source_id"]
    assert again["a-guide.txt"]["asset_id"] == guide_id and again["a-guide.txt"]["version"] == 1

    # The source directory is selected explicitly while the journal may move
    # independently. Moving the directory itself does not reuse the binding.
    elsewhere = root / "another-directory"
    elsewhere.mkdir()
    (elsewhere / guide.name).write_text(old, encoding="utf-8", newline="\n")
    assert "another source" in invoke(proxy, elsewhere, manifest, probe.space, probe.library, probe.owner, expected=1)
    journal_copy_path = root / "same-binding.json"
    manifest.rename(journal_copy_path)
    manifest = journal_copy_path
    input_args = (proxy, directory, manifest, probe.space, probe.library, probe.owner)
    assert invoke(*input_args)["a-guide.txt"]["source_id"] == first["a-guide.txt"]["source_id"]

    # Accepted write with the response discarded by this local loopback peer.
    guide.write_text(new, encoding="utf-8", newline="\n")
    proxy.lose_receipt = True
    lost = invoke(*input_args, expected=1)["a-guide.txt"]
    assert lost["state"] == "error"
    first_lost = proxy.lost
    assert probe.job(first_lost)["result"]["version"] == 2
    pending = json.loads(manifest.read_text())["files"]["a-guide.txt"]["pending"]
    assert pending["upload_id"] and "job_id" not in pending
    newer = "directionsyncpolicy changed after the lost receipt 60\n"
    guide.write_text(newer, encoding="utf-8", newline="\n")
    # Also replay this uncertain receipt after the same logical Key rotates.
    before = probe.member("/v1/whoami")
    previous_token = probe.owner
    probe.owner = probe.request(previous_token, "/v1/key/rotate", {}, method="POST")["token"]
    host.forbidden.append(probe.owner)
    probe.request(previous_token, "/v1/whoami", status=401)
    after = probe.member("/v1/whoami")
    assert before["logical_key_id"] == after["logical_key_id"] and before["id"] != after["id"]
    input_args = (proxy, directory, manifest, probe.space, probe.library, probe.owner)
    replayed = invoke(*input_args)
    assert replayed["a-guide.txt"]["asset_id"] == guide_id
    assert replayed["a-guide.txt"]["source_id"] == first["a-guide.txt"]["source_id"]
    assert replayed["a-guide.txt"]["version"] == 3
    assert probe.member(f"/v1/assets/{guide_id}?version=1")["content"] == old
    v2_view = probe.member(f"/v1/assets/{guide_id}?version=2")
    assert v2_view["content"] == new
    assert v2_view["source_event_id"] == first_lost["source_event_id"] != first_source
    asset = probe.member(f"/v1/assets/{guide_id}")
    assert asset["content"] == newer and asset["version"] == 3 and asset["knowledge_base_id"] == probe.library

    pdf.write_bytes(b"%PDF-1.4 invalid fixture")
    failure = invoke(*input_args, expected=1)
    assert failure["b-manual.pdf"]["state"] == "failed"
    assert failure["b-manual.pdf"]["error_code"] == "INVALID_ARGUMENT"
    assert probe.member(f"/v1/assets/{pdf_id}")["version"] == 1
    assert probe.member("/v1/events/" + first["b-manual.pdf"]["source_event_id"])["kind"] == "knowledge"
    unchanged_failure = invoke(*input_args, expected=1)
    assert unchanged_failure["b-manual.pdf"]["job_id"] == failure["b-manual.pdf"]["job_id"]

    pdf.write_bytes(original_pdf)
    guide.write_text(old, encoding="utf-8", newline="\n")
    rolled = invoke(*input_args)
    assert (rolled["a-guide.txt"]["asset_id"], rolled["a-guide.txt"]["version"]) == (guide_id, 4)
    assert rolled["b-manual.pdf"]["state"] == "unchanged"
    assert probe.member(f"/v1/assets/{guide_id}")["content"] == old
    assert probe.member(f"/v1/assets/{guide_id}?version=2")["content"] == new

    # A same-workspace member cannot adopt another binding. The other workspace
    # cannot use this library at all.
    before = len(proxy.post_paths)
    denied = invoke(proxy, directory, root / "foreign.json", probe.other, probe.library, probe.foreign, expected=1)
    assert "HTTP 404" in denied
    other_credential = invoke(proxy, directory, manifest, probe.space, probe.library, probe.reader, expected=1)
    assert "logical Key" in other_credential and len(proxy.post_paths) == before
    print("PASS: reconcile the original receipt before publishing changed bytes, including Key rotation")

    opt_in = root / "optional-review"
    opt_in.mkdir()
    (opt_in / "optional.txt").write_text("An optional review lives in an ordinary library.", encoding="utf-8", newline="\n")
    optional = invoke(proxy, opt_in, root / "optional.json", probe.space, probe.library,
                      probe.owner, expected=2, args=("--review",))["optional.txt"]
    assert optional["state"] == "awaiting_review" and probe.read(optional["draft_id"])["state"] == "draft"

    policy = f"{ADMIN}/{probe.space}/knowledge-bases/{probe.sibling}/review-policy"
    probe.request(admin, policy, {"required": True, "expected_version": 1}, method="PUT")
    review_dir = root / "review-input"
    review_dir.mkdir()
    review_file = review_dir / "controlled.md"
    review_file.write_text("# Manual\ncontrolledsync scoped value 100\n", encoding="utf-8", newline="\n")
    review_args = (proxy, review_dir, root / "review-binding.json", probe.space, probe.sibling, probe.owner)
    receipt = invoke(*review_args, expected=2)["controlled.md"]
    assert receipt["state"] == "awaiting_review"
    draft = receipt["draft_id"]
    assert probe.read(draft)["state"] == "draft"
    assert not probe.member(f"/v1/assets?kind=knowledge&knowledge_base_id={probe.sibling}")["items"]
    assert invoke(*review_args, expected=2)["controlled.md"]["draft_id"] == draft
    probe.job(probe.submit(draft))
    probe.decide(probe.read(draft))
    assert invoke(*review_args, expected=2)["controlled.md"]["state"] == "awaiting_review"
    assert not probe.member(f"/v1/assets?kind=knowledge&knowledge_base_id={probe.sibling}")["items"]
    probe.job(probe.publish(draft))
    published = invoke(*review_args)["controlled.md"]
    assert published["state"] == "published" and published["version"] == 1
    assert published["source_id"] == receipt["source_id"]
    review_file.write_text("# Manual\ncontrolledsync scoped value 80\n", encoding="utf-8", newline="\n")
    v2 = invoke(*review_args, expected=2)["controlled.md"]
    assert probe.read(v2["draft_id"])["base_version"] == 1
    probe.job(probe.submit(v2["draft_id"]))
    probe.decide(probe.read(v2["draft_id"]), approve=False)
    assert invoke(*review_args, expected=1)["controlled.md"]["state"] == "review_rejected"
    assert probe.member("/v1/assets/" + published["asset_id"])["version"] == 1
    review_file.write_text("# Manual\ncontrolledsync scoped value 75\n", encoding="utf-8", newline="\n")
    edited = invoke(*review_args, expected=2)["controlled.md"]
    assert edited["draft_id"] == v2["draft_id"]
    assert probe.read(edited["draft_id"])["revision"] == 2
    probe.job(probe.submit(edited["draft_id"], 2))
    probe.decide(probe.read(edited["draft_id"]))
    probe.job(probe.publish(edited["draft_id"], 2))
    recovered = invoke(*review_args)["controlled.md"]
    assert (recovered["asset_id"], recovered["version"]) == (published["asset_id"], 2)
    assert "value 75" in probe.member("/v1/assets/" + published["asset_id"])["content"]

    broken = review_dir / "broken.pdf"
    broken.write_bytes(b"%PDF-1.4 invalid preparation fixture")
    failed_draft = invoke(*review_args, expected=2)["broken.pdf"]["draft_id"]
    preparation = probe.submit(failed_draft)
    failure = probe.job(preparation, state="failed")
    assert failure["error_code"] == "INVALID_ARGUMENT"
    visible = invoke(*review_args, expected=1)["broken.pdf"]
    assert visible["state"] == "review_prepare_failed"
    assert visible["job_id"] == preparation["job_id"] and visible["error_code"] == failure["error_code"]
    assert visible["draft_id"] == failed_draft and "Cancel" in visible["error"]
    broken.write_bytes(text_pdf(["Corrected review preparation fixture"]))
    writes = len(proxy.post_paths)
    held = invoke(*review_args, expected=1)["broken.pdf"]
    assert held["state"] == "review_prepare_failed" and held["job_id"] == preparation["job_id"]
    assert len(proxy.post_paths) == writes
    probe.member(f"/v1/knowledge-reviews/{failed_draft}/action", {"expected_revision": 1, "action": "cancel"})
    amended = invoke(*review_args, expected=2)["broken.pdf"]
    assert amended["draft_id"] == failed_draft and "error_code" not in amended
    assert probe.read(failed_draft)["current_revision"] == 2
    assert probe.job(probe.submit(failed_draft, 2))["outcome"] == "review_ready"
    assert len(probe.member(f"/v1/assets?kind=knowledge&knowledge_base_id={probe.sibling}")["items"]) == 1
    print("PASS: terminal preparation reports the failed job and permits explicit cancel and correction")
    return input_args, probe.owner, guide_id, old


def exercise_policy_switch(host, proxy, root, admin):
    probe = ReviewFixture(host, admin)
    folder = root / "policy-switch"
    folder.mkdir()
    pending = folder / "b-admitted.txt"
    pending.write_text("Previously admitted before the policy switch.", encoding="utf-8")
    manifest = root / "policy-switch.json"
    args = (proxy, folder, manifest, probe.space, probe.library, probe.owner)
    proxy.lose_receipt = True
    assert invoke(*args, expected=1)[pending.name]["state"] == "error"
    accepted = proxy.lost
    assert probe.job(accepted)["result"]["version"] == 1
    assert json.loads(manifest.read_text())["files"][pending.name]["pending"]["upload_id"]
    pending.rename(root / pending.name)

    candidate = folder / "a-switch.txt"
    candidate.write_text("Needs review after the policy switch.", encoding="utf-8")

    def require_review():
        policy = probe.request(admin, probe.policy, {"required": True, "expected_version": 1}, method="PUT")
        assert policy["required"]

    proxy.before_write = require_review
    before = len(proxy.post_paths)
    observed = invoke(*args, expected=2)
    assert observed[pending.name]["state"] == "published" and observed[pending.name]["version"] == 1
    assert observed[pending.name]["asset_id"] == accepted["asset_id"]
    assert observed[pending.name]["source_event_id"] == accepted["source_event_id"]
    assert proxy.post_paths[before:].count("/v1/knowledge") == 2
    assert proxy.post_paths[before:].count("/v1/knowledge-reviews") == 1
    draft = observed[candidate.name]["draft_id"]
    assert observed[candidate.name]["state"] == "awaiting_review"
    assert probe.read(draft)["state"] == "draft"
    assets = f"/v1/assets?kind=knowledge&knowledge_base_id={probe.library}"
    assert len(probe.member(assets)["items"]) == 1
    assert invoke(*args, expected=2)[pending.name]["state"] == "absent"
    probe.job(probe.submit(draft))
    probe.decide(probe.read(draft))
    assert len(probe.member(assets)["items"]) == 1
    probe.job(probe.publish(draft))
    assert invoke(*args)[candidate.name]["version"] == 1
    assert len(probe.member(assets)["items"]) == 2

    # A concurrent publication wins before the queued client write reaches
    # Origence. Its real CAS conflict must stay a conflict even under review.
    cas_dir = root / "version-conflict"
    cas_dir.mkdir()
    conflict = cas_dir / "guide.txt"
    conflict.write_text("Original CAS baseline.", encoding="utf-8")
    cas_args = (proxy, cas_dir, root / "version-conflict.json", probe.space, probe.sibling, probe.owner)
    old = invoke(*cas_args)[conflict.name]
    conflict.write_text("Local concurrent update.", encoding="utf-8")

    def competing_write():
        job = probe.member("/v1/knowledge", {"title": conflict.name, "format": "text",
            "content": "A different publication won the CAS.", "knowledge_base_id": probe.sibling,
            "asset_id": old["asset_id"], "expected_version": 1})
        assert probe.job(job)["result"]["version"] == 2
        policy = f"{ADMIN}/{probe.space}/knowledge-bases/{probe.sibling}/review-policy"
        probe.request(admin, policy, {"required": True, "expected_version": 1}, method="PUT")

    proxy.before_write = competing_write
    before = len(proxy.post_paths)
    for _ in range(2):
        rejected = invoke(*cas_args, expected=1)[conflict.name]
        assert rejected["state"] == "error" and "HTTP 409" in rejected["error"]
        assert "draft_id" not in rejected and rejected["asset_id"] == old["asset_id"]
    assert proxy.post_paths[before:].count("/v1/knowledge") == 2
    assert "/v1/knowledge-reviews" not in proxy.post_paths[before:]
    current = probe.member("/v1/assets/" + old["asset_id"])
    assert current["version"] == 2 and current["content"] == "A different publication won the CAS."
    print("PASS: removed-file receipt, explicit policy conversion, and real CAS rejection")


def stage_synthetic_issues(directory, pages):
    """Fixture only. Model a complete authorized snapshot before staging files."""
    cursor, consecutive_retry = "first", False
    documents = {}
    for expected_cursor, status, next_cursor, issues in pages:
        assert cursor == expected_cursor
        if status == 429 and not consecutive_retry:
            consecutive_retry = True
            continue
        if status != 200:
            return False
        consecutive_retry = False
        for issue in issues:
            if "pull_request" not in issue:
                documents[f"repo-42-issue-{issue['id']}.md"] = issue["title"] + "\n" + issue["body"]
        cursor = next_cursor
        if cursor is None:
            for name, body in documents.items():
                (directory / name).write_text(body, encoding="utf-8", newline="\n")
            return True
    assert cursor is not None
    return False


def exercise_saas(host, proxy, root, admin):
    fixture = ReviewFixture(host, admin)
    staging = root / "synthetic-issues"
    staging.mkdir()
    inputs = (proxy, staging, root / "synthetic-issues.json", fixture.space, fixture.library, fixture.owner)
    a = {"id": 1001, "title": "Original incident title", "body": "Synthetic operations context."}
    b = {"id": 1002, "title": "Second page incident", "body": "Synthetic second page."}
    pr = {"id": 1003, "title": "Pull request", "body": "Not within this source contract", "pull_request": {}}
    assert stage_synthetic_issues(staging, [("first", 200, "opaque-next", [a]),
        ("opaque-next", 429, None, []), ("opaque-next", 200, None, [b, pr])])
    first = invoke(*inputs)
    assert set(first) == {"repo-42-issue-1001.md", "repo-42-issue-1002.md"}

    changed = {**a, "title": "Renamed without touching the SaaS identity"}
    assert stage_synthetic_issues(staging, [("first", 200, None, [changed, b])])
    second = invoke(*inputs)
    before = first["repo-42-issue-1001.md"]
    after = second["repo-42-issue-1001.md"]
    assert (before["asset_id"], before["source_id"], before["version"]) == (after["asset_id"], after["source_id"], 1)
    assert after["version"] == 2 and second["repo-42-issue-1002.md"]["state"] == "unchanged"
    target = "/v1/assets/" + after["asset_id"]
    posts = len(proxy.post_paths)
    assert not stage_synthetic_issues(staging, [("first", 200, "next", [{**a, "body": "Incomplete page"}]),
                                               ("next", 403, None, [])])
    assert (staging / "repo-42-issue-1001.md").read_text() == changed["title"] + "\n" + changed["body"]
    asset = fixture.member(target)
    assert asset["version"] == 2 and len(proxy.post_paths) == posts
    fixture.request(fixture.foreign, target, status=404)
    fixture.member("/v1/events/" + after["source_event_id"], {}, method="DELETE")
    fixture.member(target, status=404)
    before = len(proxy.post_paths)
    checked = invoke(*inputs, expected=1)
    assert checked["repo-42-issue-1001.md"]["state"] == "error"
    assert checked["repo-42-issue-1002.md"]["state"] == "unchanged"
    assert len(proxy.post_paths) == before
    print("PASS: synthetic SaaS paging, retry and revocation with real downstream publication")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True)
    args = parser.parse_args()
    if not __debug__:
        parser.error("run without optimization so fixture assertions are enabled")
    with fixture_directory("origence-directory-sync-") as root, replay_proxy() as proxy:
        data = root / "data"
        data.mkdir()
        env = isolated_env(str(data))
        serve = () if "OC_ANYSEEK_URL" in env else ("--local",)
        with Host(str(Path(args.binary).resolve()), env, "", [], serve) as host:
            proxy.upstream = host.base
            admin = (data / "deployment-admin.key").read_text().strip()
            original, token, guide, old = exercise(host, proxy, root, admin)
            exercise_policy_switch(host, proxy, root, admin)
            exercise_saas(host, proxy, root, admin)
            host.check_stderr()
        with Host(str(Path(args.binary).resolve()), env, token, [token], serve) as host:
            proxy.upstream = host.base
            assert host.request("/v1/assets/" + guide)["content"] == old
            assert {row["state"] for row in invoke(*original).values()} == {"unchanged"}
            host.check_stderr()
    print("PASS: real directory CLI, idempotent replay, parser failure, review, scope, rollback and reopen")


if __name__ == "__main__":
    main()
