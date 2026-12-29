"""Historical Run index checks only. For current evidence use pilot.py check-evidence."""
import argparse
import json
from pathlib import Path
from uuid import UUID

from evidence_files import digest, file_identity, package_file, read_object, verify_file


def run_prefix(value):
    run_id = value["run_id"]
    parsed = UUID(run_id) if isinstance(run_id, str) else None
    if parsed is None or str(parsed) != run_id or parsed.int == 0:
        raise ValueError("expected canonical non-nil Run UUID")
    end = value["through_sequence"]
    basis = value["basis_sequences"]
    if type(end) is not int or end < 1 or not isinstance(basis, list) or not basis or any(
        type(seq) is not int or not 1 <= seq <= end for seq in basis
    ) or len(basis) != len(set(basis)):
        raise ValueError("invalid Run prefix or basis sequences")
    return (run_id, end, digest(value["prefix_digest"]), tuple(basis))


def check_index(case_link):
    root = case_link.parent.resolve(strict=True)
    link_file = package_file(root, case_link.name)
    link = read_object(link_file)
    case_id = link["case_id"]
    if link["pilot_item"] != "P6" or not isinstance(case_id, str) or not case_id.strip():
        raise ValueError("expected P6 case ID")
    prefix = run_prefix(link["run_prefix"])
    entry = link["evidence_index"]
    index_file = package_file(root, entry["ref"])
    link_identity, index_identity = file_identity(link_file), file_identity(index_file)
    if index_identity == link_identity:
        raise ValueError("index cannot reference the case link")
    index = read_object(index_file, digest(entry["sha256"]))
    if run_prefix(index["run_prefix"]) != prefix:
        raise ValueError("Run prefix tuple mismatch")
    synthetic = index.get("scope") == "PUBLIC_SYNTHETIC_ONLY"
    if synthetic and (link["status"] != "NOT_RUN" or
                      link["independent_original"]["status"] != "NOT_RUN" or
                      link["owner_transcription"]["status"] != "NOT_RUN"):
        raise ValueError("public synthetic linkage must remain NOT_RUN")
    files = index["files"]
    if not isinstance(files, list) or not files:
        raise ValueError("expected nonempty evidence file list")
    seen = {link_identity, index_identity}
    for item in files:
        if item["case_id"] != case_id or item["pilot_item"] != "P6":
            raise ValueError("evidence belongs to another case or pilot item")
        verify_file(root, item, seen)
    return root, link, index, synthetic


def check(case_link):
    _, _, index, synthetic = check_index(case_link)
    return {"result": "INDEX_LINKAGE_ONLY", "public_synthetic": synthetic,
            "files_checked": len(index["files"]), "evidence_authenticity": "NOT_CHECKED",
            "pilot_acceptance": "NOT_CERTIFIED"}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("case_link", type=Path)
    args = parser.parse_args()
    try:
        print(json.dumps(check(args.case_link)))
    except (OSError, ValueError, KeyError, TypeError, RecursionError) as error:
        parser.exit(1, f"P6 linkage check failed: {error}\n")


if __name__ == "__main__":
    main()
