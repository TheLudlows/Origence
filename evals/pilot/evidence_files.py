"""Read sealed, offline pilot artifacts without following package links."""
import hashlib
import json
import re
import stat
from pathlib import PureWindowsPath

SHA256 = re.compile(r"[0-9a-f]{64}")
MAX_JSON = 1024 * 1024


def unique_object(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError("duplicate JSON member")
        result[key] = value
    return result


def reject_constant(_):
    raise ValueError("non-finite JSON number")


def read_json(path, expected_hash=None, *, label="index", expected_bytes=None):
    if not stat.S_ISREG(path.stat().st_mode):
        raise ValueError("JSON input must be a regular file")
    with path.open("rb") as handle:
        raw = handle.read(MAX_JSON + 1)
    if len(raw) > MAX_JSON:
        raise ValueError("JSON exceeds 1 MiB")
    if expected_bytes is not None and len(raw) != expected_bytes:
        raise ValueError(f"{label} byte count mismatch")
    if expected_hash is not None and hashlib.sha256(raw).hexdigest() != expected_hash:
        raise ValueError(f"{label} SHA-256 mismatch")
    return json.loads(raw.decode("utf-8"), object_pairs_hook=unique_object,
                      parse_constant=reject_constant)


def read_object(path, expected_hash=None, *, label="index", expected_bytes=None):
    result = read_json(path, expected_hash, label=label, expected_bytes=expected_bytes)
    if not isinstance(result, dict):
        raise ValueError("expected JSON object")
    return result


def package_file(root, ref):
    if not isinstance(ref, str) or re.search(r'[\\:*?"<>|\x00-\x1f]', ref):
        raise ValueError("expected package-relative file path")
    parts = ref.split("/")
    if any(not part or part.endswith((".", " ")) or PureWindowsPath(part).is_reserved()
           for part in parts):
        raise ValueError("unsupported package path segment")
    path = root
    for part in parts:
        path /= part
        meta = path.lstat()
        if stat.S_ISLNK(meta.st_mode) or (
            getattr(meta, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT
        ):
            raise ValueError("links and reparse points are unsupported")
    if not stat.S_ISREG(meta.st_mode) or not path.resolve(strict=True).is_relative_to(root):
        raise ValueError("expected regular file within package")
    return path


def file_identity(path):
    meta = path.stat()
    return meta.st_dev, meta.st_ino


def digest(value):
    if not isinstance(value, str) or not SHA256.fullmatch(value):
        raise ValueError("expected lowercase SHA-256")
    return value


def verify_file(root, item, seen, *, as_object=False):
    path = package_file(root, item["path"])
    identity = file_identity(path)
    if identity in seen:
        raise ValueError("duplicate or reserved evidence file")
    seen.add(identity)
    length, checksum = item["bytes"], digest(item["sha256"])
    if type(length) is not int or length < 0 or length != path.stat().st_size:
        raise ValueError("evidence byte count mismatch")
    if as_object:
        return read_object(path, checksum, label="evidence", expected_bytes=length)
    hasher, count = hashlib.sha256(), 0
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(65536), b""):
            count += len(chunk)
            if count > length:
                raise ValueError("evidence byte count mismatch")
            hasher.update(chunk)
    if count != length:
        raise ValueError("evidence byte count mismatch")
    if hasher.hexdigest() != checksum:
        raise ValueError("evidence SHA-256 mismatch")
