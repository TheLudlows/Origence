#!/usr/bin/env python3
"""Linux private archive endurance run, synthetic inputs and a local fixed extraction response."""
import argparse
import concurrent.futures
import contextlib
import datetime
import fcntl
import hashlib
import json
import os
from pathlib import Path
import platform
import resource
import secrets
import shutil
import signal
import socket
import subprocess
import threading
import time
import uuid

from private_archive_smoke import ANSWER, Host, Mcp, Peer, expect, isolated_env, native, new_turn, peer, request

DEFAULT_SECONDS = 2 * 3600
REPO = Path(__file__).resolve().parents[1]


class Extraction(Peer):
    def handle_call(self):
        assert self.path == "/v1/chat/completions"
        body = self.read_json()
        prompt = json.loads(body["messages"][1]["content"])["question"]
        if prompt == self.server.probe and not self.server.release.is_set():
            self.server.processing.set()
            assert self.server.release.wait(30)
        # Simulate a nonzero service time so a burst queues behind the durable worker.
        time.sleep(0.2)
        self.reply(200, {"choices": [{"message": {"content": '{"memories":[]}'}}]})


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def resources(process):
    assert process.poll() is None, "service stopped"
    root = Path("/proc") / str(process.pid)
    status = (root / "status").read_text().splitlines()
    counters = {k: int(v.split()[0]) for k, v in (line.split(":", 1) for line in status)
                if k in ("VmRSS", "VmHWM", "Threads")}
    fields = (root / "stat").read_text().split()
    return dict(counters, fds=len(list((root / "fd").iterdir())),
                cpu_s=(int(fields[13]) + int(fields[14])) / os.sysconf("SC_CLK_TCK"))


def save_state(path, fixture):
    temporary = path.with_suffix(".tmp")
    with temporary.open("w") as stream:
        json.dump(fixture, stream)
        stream.flush()
        os.fsync(stream.fileno())
    temporary.replace(path)


def run(args, record):
    identity = {"origence_sha256": digest(args.binary), "anyseek_sha256": digest(args.anyseek_binary)
                if args.anyseek_binary else None, "runner_sha256": digest(Path(__file__)),
                "helpers_sha256": {name: digest(REPO / "tools" / name) for name in
                                   ("mcp_smoke.py", "anyseek_smoke.py", "private_archive_smoke.py", "native_fixture.py")},
                "mode": "standalone" if args.anyseek_binary else "embedded",
                "interval_s": args.interval, "concurrency": args.concurrency}
    root = args.directory
    state = root / "fixture.json"
    if args.resume:
        fixture = json.loads(state.read_text())
        assert identity == fixture["identity"], "changed binaries, runner or load profile"
    else:
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            port = sock.getsockname()[1]
        fixture = dict(identity=identity, port=port, admin="oc_admin_" + secrets.token_hex(32))
        save_state(state, fixture)

    limits = {}
    for key in ("cpu.max", "memory.max", "pids.max"):
        path = Path("/sys/fs/cgroup") / key
        if path.is_file():
            limits[key] = path.read_text().strip()
    record("start", **identity, cgroup_v2=limits, requested_duration_s=args.seconds, resume=args.resume,
           platform=platform.platform(),
           python=platform.python_version(), cpus=len(os.sched_getaffinity(0)),
           fd_limit=resource.getrlimit(resource.RLIMIT_NOFILE)[0],
           git_head=subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=REPO, text=True).strip(),
           sample="synthetic v1, fixed empty extraction after 200 ms, no external model")
    services = {}
    directory = root / "origence"
    directory.mkdir(exist_ok=True)
    env = isolated_env(str(directory))
    env.pop("OC_ANYSEEK_URL", None)
    env.pop("OC_ANYSEEK_API_KEY", None)
    env["OC_DEPLOYMENT_ADMIN_KEY"] = fixture["admin"]
    flags = [] if args.anyseek_binary else ["--local"]
    with contextlib.ExitStack() as stack:
        if args.anyseek_binary:
            url, key = stack.enter_context(native(args.anyseek_binary, root / "search", fixture["port"],
                                                 secrets.token_hex(32), graceful=True, processes=services))
            env.update(OC_ANYSEEK_URL=url, OC_ANYSEEK_API_KEY=key)
        model, url = stack.enter_context(peer(Extraction))
        model.processing, model.release = threading.Event(), threading.Event()
        model.probe = "Synthetic restart check " + uuid.uuid4().hex
        stack.callback(model.release.set)
        env.update(OC_ENABLE_MODELS="true", OC_EXTRACTION_MODEL="local-fixture",
                   OC_EXTRACTION_BASE_URL=url + "/v1")
        with Host(args.binary, env, fixture["admin"], [], flags) as host:
            if "token" not in fixture:
                path = f"/admin/deployment/workspaces/{uuid.uuid4()}"
                fixture["token"] = host.request(path, {"name": "endurance"}, method="PUT")["key"]["token"]
                save_state(state, fixture)
            host.token = fixture["token"]
            session = host.request("/v1/session")["session_id"]
            route = f"/v1/sessions/{session}/turns"
            # Kill the test host after admission, before the fixed extraction response.
            turn = new_turn(model.probe)
            saved = host.request(route, turn)
            assert model.processing.wait(30), "extraction did not start"
            host.process.kill()
            host.process.wait(timeout=10)
            model.release.set()
            record("fault", signal="SIGKILL", job=saved["memory_job_id"])
        host = stack.enter_context(Host(args.binary, env, fixture["token"], [], flags))
        services["origence"] = host.process
        assert host.request(route, turn) == saved
        drain(host, [saved], record)
        record("recovered", job=saved["memory_job_id"])
        mcp = Mcp(host.base, host.token, [])
        mcp.initialize("2025-11-25", "2025-11-25")

        def archive(index):
            turn = new_turn(f"合成问答 {tick}/{index} Café")
            start = time.monotonic()
            status, value = request(host.base, route, "POST", host.token, turn)
            return turn, status, value, round((time.monotonic() - start) * 1000, 2)

        pool = stack.enter_context(concurrent.futures.ThreadPoolExecutor(args.concurrency))

        def snapshot():
            return {name: resources(p) for name, p in services.items()}

        record("load_start", resources=snapshot())
        start = time.monotonic()
        previous = start
        tick = 0
        while True:
            began = time.monotonic()
            assert began - previous <= args.interval + 60, "unobserved load gap"
            previous = began
            batch = list(pool.map(archive, range(args.concurrency)))
            record("burst", tick=tick, statuses=[s for _, s, _, _ in batch],
                   errors=[(v or {}).get("error", {}).get("code") for _, s, v, _ in batch if s != 200],
                   latency_ms=[ms for _, _, _, ms in batch])
            if any(status != 200 for _, status, _, _ in batch):
                record("http_failure", tick=tick, resources=snapshot())
            receipts = [expect((status, value), 200) for _, status, value, _ in batch]
            assert len({r["source_event_id"] for r in receipts}) == args.concurrency
            turn, _, receipt, _ = batch[0]
            assert mcp.tool("context_turn_archive", {"turn": turn}) == receipt
            assert mcp.tool("context_turn_get", {"turn_id": turn["turn_id"]})["answer"] == ANSWER
            drain(host, receipts, record)
            assert host.request("/health/ready", authenticated=False)["status"] == "ready"
            elapsed = time.monotonic() - start
            runtime = time.monotonic() - began
            record("sample", tick=tick, elapsed_s=elapsed, work_s=runtime,
                   resources=snapshot(),
                   free_bytes=shutil.disk_usage(root).free)
            assert runtime <= 60, "burst failed to complete within one minute"
            if elapsed >= args.seconds:
                break
            tick += 1
            time.sleep(max(0, args.interval - runtime))
        host.process.terminate()
        assert host.process.wait(timeout=45) == 0, "unclean Origence shutdown"
        host.check_stderr()
    assert digest(args.binary) == identity["origence_sha256"], "binary changed during run"
    if args.anyseek_binary:
        assert digest(args.anyseek_binary) == identity["anyseek_sha256"], "peer changed during run"
    record("finish", requested_duration_s=args.seconds, elapsed_s=elapsed, ticks=tick + 1,
           completed_requested_duration=elapsed >= args.seconds)


def drain(host, receipts, record):
    start = time.monotonic()
    peak = 0
    seen_retries = set()
    while True:
        jobs = [host.request("/v1/jobs/" + r["memory_job_id"]) for r in receipts]
        states = [job["state"] for job in jobs]
        for receipt, job in zip(receipts, jobs):
            job_id = receipt["memory_job_id"]
            if job["state"] == "retry_wait" and job_id not in seen_retries:
                record("retry_wait", job=job_id, code=job.get("error_code"))
                seen_retries.add(job_id)
        pending = sum(s != "completed" for s in states)
        peak = max(peak, pending)
        elapsed = time.monotonic() - start
        if not pending:
            assert all(j["outcome"] == "awaiting_retain" and j["result"]["candidates"] == [] for j in jobs)
            record("drained", observed_pending=peak, seconds=elapsed)
            return
        if elapsed > 60 or any(s not in ("pending", "processing", "retry_wait", "completed") for s in states):
            record("job_failure", states=states, seconds=elapsed)
            raise RuntimeError("jobs failed or stalled")
        time.sleep(0.1)


def main():
    signal.signal(signal.SIGTERM, signal.default_int_handler)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--directory", type=Path, required=True, help="new private fixture directory")
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--anyseek-binary", type=Path)
    parser.add_argument("--seconds", type=int, default=DEFAULT_SECONDS, help="continuous load duration (default: %(default)s s)")
    parser.add_argument("--interval", type=int, default=60, help="seconds between bursts")
    parser.add_argument("--concurrency", type=int, default=4)
    parser.add_argument("--resume", action="store_true", help="reuse fixture, start a new continuous window")
    args = parser.parse_args()
    if not __debug__ or args.seconds < 1 or not 1 <= args.interval <= 60 or not 1 <= args.concurrency <= 32:
        parser.error("require Python assertions, positive duration, 1–60 s interval and concurrency 1–32")
    args.directory = args.directory.resolve()
    args.binary = args.binary.resolve(strict=True)
    if args.anyseek_binary:
        args.anyseek_binary = args.anyseek_binary.resolve(strict=True)
    os.umask(0o077)
    if not args.resume:
        args.directory.mkdir()
    elif not (args.directory / "fixture.json").is_file():
        parser.error("missing prior fixture")
    with (args.directory / "observations.jsonl").open("a") as log:
        fcntl.flock(log, fcntl.LOCK_EX | fcntl.LOCK_NB)
        segment = uuid.uuid4().hex

        def record(event, **fields):
            line = json.dumps(dict(segment=segment, utc=datetime.datetime.now(datetime.UTC).isoformat(),
                                   event=event, **fields), sort_keys=True)
            log.write(line + "\n")
            log.flush()
            os.fsync(log.fileno())
            print(line, flush=True)

        try:
            run(args, record)
        except BaseException as error:
            record("failure", error=type(error).__name__)
            raise


if __name__ == "__main__":
    main()
