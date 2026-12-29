#!/usr/bin/env python3
"""Explicit, journaled directory ingestion through Origence's public HTTP API."""
import argparse
from contextlib import ExitStack, contextmanager
from hashlib import sha256
import ipaddress
import json
import os
from pathlib import Path
import re
import stat
import sys
import tempfile
import time
from urllib.error import HTTPError, URLError
from urllib.parse import urlencode, urlsplit
from urllib.request import HTTPRedirectHandler, ProxyHandler, Request, build_opener
from uuid import UUID, uuid4, uuid5

FORMATS = {".txt": "text", ".md": "markdown", ".markdown": "markdown", ".pdf": "pdf"}
MAX_FILE_BYTES = 10 * 1024 * 1024
MAX_RESPONSE_BYTES = 8 * 1024 * 1024
MAX_FILES = 1000
PUBLICATION_BATCH = 100
TERMINAL_JOBS = {"failed", "cancelled", "superseded"}


class SyncError(Exception):
    pass


class ApiError(SyncError):
    def __init__(self, status, code=None, message=None):
        self.status = status
        # The server shares this code with CAS and idempotency conflicts.
        self.review_required = (status == 409 and code == "VERSION_OR_IDEMPOTENCY_CONFLICT"
                                and message == "knowledge review required; use /v1/knowledge-reviews")
        super().__init__(f"HTTP {status}" + (f" {code}" if code else ""))


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def server_url(value):
    url = urlsplit(value)
    if not url.hostname or url.username or url.password or url.query or url.fragment:
        raise SyncError("Use a server URL without credentials, query, or fragment.")
    if url.scheme == "https":
        return value.rstrip("/")
    try:
        loopback = ipaddress.ip_address(url.hostname).is_loopback
    except ValueError:
        loopback = url.hostname == "localhost"
    if url.scheme != "http" or not loopback:
        raise SyncError("Use HTTPS or a loopback HTTP endpoint.")
    return value.rstrip("/")


class Api:
    def __init__(self, base, token, workspace):
        self.base = server_url(base)
        self.headers = {"Authorization": "Bearer " + token, "X-Origence-Workspace": workspace}
        self.opener = build_opener(ProxyHandler({}), NoRedirect())

    def request(self, path, data=None, key=None, method=None):
        headers = dict(self.headers)
        if data is not None:
            assert key is not None
            binary = isinstance(data, bytes)
            headers["Content-Type"] = "application/octet-stream" if binary else "application/json"
            headers["Idempotency-Key"] = key
            data = data if binary else json.dumps(data).encode()
        try:
            with self.opener.open(Request(self.base + path, data, headers, method=method), timeout=15) as response:
                value = response.read(MAX_RESPONSE_BYTES + 1)
            if len(value) > MAX_RESPONSE_BYTES:
                raise SyncError("Response exceeded the client limit.")
            return json.loads(value)
        except HTTPError as error:
            with error:
                try:
                    detail = json.loads(error.read(8192))["error"]
                    code, message = detail["code"], detail.get("message")
                except (ValueError, TypeError, KeyError):
                    code, message = None, None
            safe_code = code if isinstance(code, str) and re.fullmatch(r"[A-Z_]+", code) else None
            raise ApiError(error.code, safe_code, message) from None
        except (URLError, OSError, ValueError):
            raise SyncError("An HTTP result could not be confirmed. Re-run with the same state file.") from None


@contextmanager
def lock(path):
    with path.with_suffix(path.suffix + ".lock").open("a+b") as fd:
        if os.name == "nt":
            import msvcrt
            try:
                fd.seek(0)
                msvcrt.locking(fd.fileno(), msvcrt.LK_NBLCK, 1)
            except OSError:
                raise SyncError("Another process is using the state file.") from None
        else:
            import fcntl
            try:
                fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                raise SyncError("Another process is using the state file.") from None
        yield


def save(path, value):
    with tempfile.NamedTemporaryFile("w", encoding="utf-8", dir=path.parent,
                                     prefix=path.name + ".", delete=False) as fd:
        temporary = Path(fd.name)
        try:
            json.dump(value, fd, indent=2, ensure_ascii=False)
            fd.write("\n")
            fd.flush()
            os.fsync(fd.fileno())
        except BaseException:
            fd.close()
            temporary.unlink(missing_ok=True)
            raise
    try:
        os.replace(temporary, path)
        if os.name != "nt":
            directory = os.open(path.parent, os.O_RDONLY | os.O_DIRECTORY)
            try:
                os.fsync(directory)
            finally:
                os.close(directory)
    finally:
        temporary.unlink(missing_ok=True)


def files_in(root):
    files = {}
    def inaccessible(_):
        raise SyncError("Could not enumerate the selected directory.")

    for directory, dirs, filenames in os.walk(root, followlinks=False, onerror=inaccessible):
        # The explicit root establishes the scan boundary.
        dirs[:] = sorted(d for d in dirs if not (Path(directory) / d).is_symlink())
        for filename in sorted(filenames):
            path = Path(directory) / filename
            if path.suffix.lower() in FORMATS and stat.S_ISREG(path.lstat().st_mode):
                files[path.relative_to(root).as_posix()] = path
                if len(files) > MAX_FILES:
                    raise SyncError(f"Directory exceeds the limit of {MAX_FILES} supported files.")
    return files


def contents(root, path):
    if path.resolve(strict=True) != path or not path.is_relative_to(root):
        raise SyncError("File left the selected directory or became a symlink.")
    flags = os.O_RDONLY | getattr(os, "O_NOFOLLOW", 0) | getattr(os, "O_NONBLOCK", 0) | getattr(os, "O_BINARY", 0)
    with ExitStack() as opened:
        if os.open in os.supports_dir_fd and hasattr(os, "O_NOFOLLOW"):
            folder_flags = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW
            parent = os.open(root, folder_flags)
            opened.callback(os.close, parent)
            relative = path.relative_to(root).parts
            for part in relative[:-1]:
                parent = os.open(part, folder_flags, dir_fd=parent)
                opened.callback(os.close, parent)
            file_fd = os.open(relative[-1], flags, dir_fd=parent)
        else:
            file_fd = os.open(path, flags)
        fd = opened.enter_context(os.fdopen(file_fd, "rb"))
        if not stat.S_ISREG(os.fstat(fd.fileno()).st_mode):
            raise SyncError("Only regular files can be synchronized.")
        data = fd.read(MAX_FILE_BYTES + 1)
    if len(data) > MAX_FILE_BYTES:
        raise SyncError("File exceeds the 10 MiB upload limit.")
    if not data:
        raise SyncError("File is empty.")
    return data


def key(operation, stage):
    return "directory-sync-" + sha256(f"{operation}:{stage}".encode()).hexdigest()


def check_publication(view, library, asset, version, source):
    if not view or (view["asset_id"], view["knowledge_base_id"], view["version"], view["source_event_id"]) != (
            asset, library, version, source):
        raise SyncError("The current publication changed or is unavailable. The local baseline was preserved.")


def current(api, library, asset, version, source):
    check_publication(api.request("/v1/assets/" + asset), library, asset, version, source)


def verify_unchanged(api, library, rows):
    # Check live authority even when the local digest matches. Keep the full
    # content read for publication receipts and before changing a document.
    unchanged = [row for row in rows if row["state"] == "unchanged"]
    for start in range(0, len(unchanged), PUBLICATION_BATCH):
        batch = unchanged[start:start + PUBLICATION_BATCH]
        query = urlencode({"kind": "knowledge", "knowledge_base_id": library,
                           "asset_ids": ",".join(id_string(row["asset_id"]) for row in batch)})
        try:
            page = api.request("/v1/assets?" + query)
            current_by_id = {view["asset_id"]: view for view in page["items"]}
        except SyncError as error:
            for row in batch:
                row.update(state="error", error=str(error))
            continue
        for row in batch:
            try:
                check_publication(current_by_id.get(row["asset_id"]), library, row["asset_id"],
                                  row["version"], row["source_event_id"])
            except SyncError as error:
                row.update(state="error", error=str(error))


def id_string(value):
    return str(UUID(value))


def finish(api, library, item, operation, receipt):
    asset = id_string(receipt["asset_id"])
    version = receipt["version"]
    source = id_string(receipt["source_event_id"])
    if version != (operation["expected_version"] or 0) + 1 or operation["asset_id"] not in (None, asset):
        raise SyncError("Publication receipt does not match the pending operation.")
    current(api, library, asset, version, source)
    item["published"] = {"digest": operation["digest"], "asset_id": asset,
                         "version": version, "source_event_id": source}
    item.pop("pending")
    item.pop("reserved_asset", None)


def submit(api, journal, library, name, operation, data):
    if "upload_id" not in operation:
        if data is None or operation["digest"] != sha256(data).hexdigest():
            raise SyncError("Pending upload has no receipt. Restore the exact previous local bytes and retry.")
        upload = "/v1/knowledge-review-files" if operation["review"] else "/v1/files"
        uploaded = api.request(upload + "?" + urlencode({"name": name, "format": operation["format"]}),
                               data, key(operation["id"], "upload"))
        operation["upload_id"] = id_string(uploaded["attachment_id" if operation["review"] else "file_id"])
        journal()
    target = {"knowledge_base_id": library, "asset_id": operation["asset_id"],
              "expected_version": operation["expected_version"]}
    document = {"title": name, "format": operation["format"]}
    if operation["review"]:
        document["attachment_id"] = operation["upload_id"]
        if "edit_revision" in operation:
            receipt = api.request("/v1/knowledge-reviews/" + id_string(operation["draft_id"]),
                                  {"expected_revision": operation["edit_revision"], "document": document},
                                  key(operation["id"], "edit"), method="PUT")
        else:
            receipt = api.request("/v1/knowledge-reviews", {**target, "document": document},
                                  key(operation["id"], "review"))
        operation["draft_id"] = id_string(receipt["draft_id"])
        operation["review_revision"] = receipt["revision"]
    else:
        document["file_id"] = operation["upload_id"]
        try:
            receipt = api.request("/v1/knowledge", {**target, **document}, key(operation["id"], "write"))
        except ApiError as error:
            if not error.review_required:
                raise
            # A cached receipt wins over this policy check on the server.
            # This specific response confirms the original command was not admitted.
            operation["terminal"] = "review_required"
        else:
            operation["job_id"] = id_string(receipt["job_id"])
            operation["admitted_asset"] = id_string(receipt["asset_id"])
            operation["admitted_source"] = id_string(receipt["source_event_id"])
    journal()


def observe(api, library, item, operation, wait):
    if operation.get("draft_id"):
        draft = api.request("/v1/knowledge-reviews/" + id_string(operation["draft_id"]))
        if draft["current_revision"] != operation["review_revision"] or draft["original_sha256"] != operation["digest"]:
            raise SyncError("Review draft changed outside this sync; it cannot be adopted as this file.")
        if draft["state"] == "published":
            finish(api, library, item, operation, {
                "asset_id": draft["published_asset_id"], "source_event_id": draft["published_source_event_id"],
                "version": (draft["base_version"] or 0) + 1,
            })
            return "published"
        if draft["state"] in ("preparing", "queued"):
            preparing = draft["state"] == "preparing"
            operation["review_editable"] = False
            operation["job_id"] = id_string(draft["prepare_job_id" if preparing else "publish_job_id"])
            job = api.request("/v1/jobs/" + operation["job_id"])
            record_error(operation, job)
            if job["state"] in TERMINAL_JOBS:
                return ("review_prepare_" if preparing else "review_") + job["state"]
            return "awaiting_job"
        operation.pop("job_id", None)
        operation.pop("error_code", None)
        operation["review_editable"] = (draft["can_edit"] and not draft.get("publish_job_id")
                                        and draft["state"] in ("draft", "rejected", "cancelled"))
        return {"rejected": "review_rejected", "cancelled": "review_cancelled"}.get(
            draft["state"], "awaiting_review")
    end = time.monotonic() + wait
    while True:
        job = api.request("/v1/jobs/" + id_string(operation["job_id"]))
        if job["state"] == "completed":
            if job["outcome"] != "published":
                raise SyncError("Ingestion completed without publication.")
            finish(api, library, item, operation, {
                "asset_id": operation["admitted_asset"], "source_event_id": operation["admitted_source"],
                "version": job["result"]["version"],
            })
            return "published"
        if job["state"] in TERMINAL_JOBS:
            operation["terminal"] = job["state"]
            record_error(operation, job)
            return job["state"]
        if time.monotonic() >= end:
            return "awaiting_job"
        time.sleep(0.15)


def record_error(operation, job):
    operation.pop("error_code", None)
    code = job.get("error_code")
    if isinstance(code, str) and re.fullmatch(r"[A-Z_]+", code):
        operation["error_code"] = code


def advance(api, journal, library, name, item, operation, wait, data=None):
    if "job_id" not in operation and "review_revision" not in operation:
        if not operation.get("terminal"):
            try:
                submit(api, journal, library, name, operation, data)
            except ApiError as error:
                if error.status in (400, 422) and "draft_id" not in operation:
                    operation["terminal"] = "rejected_input"
                    journal()
                raise
        if operation.get("terminal"):
            return operation["terminal"]
    before = dict(operation)
    outcome = observe(api, library, item, operation, wait)
    if outcome == "published" or before != operation:
        journal()
    return outcome


def sync_file(api, journal, root, library, name, path, item, use_review, wait):
    operation = item.get("pending")
    published_now = False
    review_state = None
    if operation and any(field in operation for field in ("upload_id", "review_revision", "job_id")):
        # The journaled upload fixes the bytes. Recover the original command
        # before reading a changed file or treating a missing path as absent.
        observed = advance(api, journal, library, name, item, operation, wait)
        if observed == "published":
            published_now = True
            operation = None
        elif observed.startswith(("awaiting_", "review_")) and observed != "review_required":
            if not operation.get("review_editable") or path is None:
                return observed
            review_state = observed
    if path is None:
        if operation and not operation.get("terminal"):
            raise SyncError("Pending upload has no receipt and the source file is missing.")
        return "published" if published_now else "absent"

    data = contents(root, path)
    digest = sha256(data).hexdigest()
    if review_state is not None:
        if operation["digest"] == digest:
            return review_state
        # Reuse the author's existing draft. Its exact edit command and
        # observed revision survive an interrupted submission.
        operation = {
            "id": str(uuid4()), "digest": digest, "review": True, "format": operation["format"],
            "asset_id": operation["asset_id"], "expected_version": operation["expected_version"],
            "draft_id": operation["draft_id"], "edit_revision": operation["review_revision"],
        }
        item["pending"] = operation
        journal()
    if operation and operation.get("terminal"):
        if operation["terminal"] == "review_required":
            use_review = True
        else:
            if operation["digest"] == digest:
                return operation["terminal"]
            if not item.get("published") and operation.get("admitted_asset"):
                item["reserved_asset"] = operation["admitted_asset"]
            item.pop("pending")
            journal()
        operation = None

    if operation is None:
        published = item.get("published")
        if published:
            if published["digest"] == digest:
                if "pending" in item:
                    item.pop("pending")
                    journal()
                return "published" if published_now else "unchanged"
            current(api, library, id_string(published["asset_id"]),
                    published["version"], id_string(published["source_event_id"]))
        if use_review and item.get("reserved_asset"):
            raise SyncError("A failed unversioned direct write cannot be converted to a new review automatically.")
        operation = {"id": str(uuid4()), "digest": digest, "review": use_review,
                     "format": FORMATS[path.suffix.lower()],
                     "asset_id": published["asset_id"] if published else item.get("reserved_asset"),
                     "expected_version": published["version"] if published else None}
        item["pending"] = operation
        journal()

    outcome = advance(api, journal, library, name, item, operation, wait, data)
    if outcome != "review_required":
        return outcome
    if operation["asset_id"] is not None and operation["expected_version"] is None:
        raise SyncError("A failed unversioned direct write cannot be converted to a new review automatically.")
    # Use a new command and a private review attachment, preserving the exact
    # publication target and baseline. The rejected direct command stays unused.
    operation = {field: operation[field] for field in ("digest", "format", "asset_id", "expected_version")}
    operation.update(id=str(uuid4()), review=True)
    item["pending"] = operation
    journal()
    return advance(api, journal, library, name, item, operation, wait, data)


def synchronize(api, root, output, workspace, library, review, wait):
    authority = api.request("/v1/whoami")
    if authority["workspace_id"] != workspace:
        raise SyncError("The workspace does not match the authenticated selection.")
    policy = api.request(f"/v1/knowledge-bases/{library}/review-policy")
    scope = {"server": api.base, "directory": str(root), "library": library,
             **{field: authority[field] for field in ("tenant_id", "workspace_id")}}
    member = id_string(authority["logical_key_id"])
    binding = {**scope, "logical_key_id": member}
    save_binding = not output.exists()
    if save_binding:
        state = {"schema": 1, "binding": binding, "source_namespace": str(uuid4()), "files": {}}
    else:
        state = json.loads(output.read_text(encoding="utf-8"))
        previous = state["binding"]
        if state["schema"] != 1:
            raise SyncError("Unsupported directory sync state format.")
        if previous != binding:
            # The first issued credential's ID equals its logical Key ID.
            # An active replacement may also upgrade its own preview state.
            legacy = ({**scope, "id": id_string(authority["id"])}, {**scope, "id": member})
            if previous not in legacy:
                raise SyncError("The state file belongs to another source, server, library, or logical Key.")
            state["binding"] = binding
            save_binding = True

    def journal():
        try:
            save(output, state)
        except OSError as error:
            raise RuntimeError("The state journal is not durable. Stop and re-run with the same state.") from error

    candidates = files_in(root)
    tracked = state["files"]
    paths = set(tracked) | set(candidates)
    if len(paths) > MAX_FILES:
        raise SyncError(f"Binding exceeds the limit of {MAX_FILES} tracked files.")
    new_paths = sorted(paths - set(tracked))
    namespace = UUID(state["source_namespace"])
    for name in new_paths:
        tracked[name] = {"source_id": str(uuid5(namespace, name))}
    if save_binding or new_paths:
        journal()
    rows = []
    for name in sorted(paths):
        item = tracked[name]
        row = {"path": name, "source_id": item["source_id"]}
        try:
            row["state"] = sync_file(api, journal, root, library, Path(name).name, candidates.get(name),
                                     item, review or policy["required"], wait)
            if row["state"].startswith("review_prepare_"):
                row["error"] = "Cancel the failed review before syncing corrected bytes, or recover it explicitly."
        except (SyncError, OSError) as error:
            row.update(state="error", error=str(error) if isinstance(error, SyncError) else "Local file or state write failed.")
        row.update({key: val for key, val in item.get("published", {}).items() if key != "digest"})
        for field in ("draft_id", "job_id", "error_code"):
            if field in item.get("pending", {}):
                row[field] = item["pending"][field]
        rows.append(row)
    verify_unchanged(api, library, rows)
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", required=True)
    parser.add_argument("--workspace", required=True, type=id_string)
    parser.add_argument("--library", required=True, type=id_string)
    parser.add_argument("--directory", required=True, type=Path)
    parser.add_argument("--state", required=True, type=Path, help="Persistent source binding and operation journal")
    parser.add_argument("--review", action="store_true", help="Create drafts in an optional-review library")
    parser.add_argument("--wait-seconds", type=int, default=10, choices=range(61), metavar="0..60")
    args = parser.parse_args()
    token = os.environ.get("OC_WORKSPACE_KEY")
    if not token:
        parser.error("Set OC_WORKSPACE_KEY to the selected workspace Key.")
    try:
        directory = args.directory.resolve(strict=True)
        output = args.state.resolve()
        if not directory.is_dir() or output.is_relative_to(directory):
            raise SyncError("Select a directory and a state-file path outside it.")
        with lock(output):
            rows = synchronize(Api(args.server, token, args.workspace), directory, output,
                               args.workspace, args.library, args.review, args.wait_seconds)
        print(json.dumps(rows, ensure_ascii=False, indent=2))
    except (SyncError, RuntimeError, OSError, KeyError, TypeError, ValueError) as error:
        print(error if isinstance(error, (SyncError, RuntimeError)) else "Invalid state, path, or server response.",
              file=sys.stderr)
        return 1
    positive = {"unchanged", "published", "absent"}
    pending = {"awaiting_review", "awaiting_job"}
    if any(row["state"] not in positive | pending for row in rows):
        return 1
    return 2 if any(row["state"] in pending for row in rows) else 0


if __name__ == "__main__":
    raise SystemExit(main())
