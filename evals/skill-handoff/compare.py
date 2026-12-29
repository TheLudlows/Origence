"""Compare sealed Skill pairs offline. Never contacts a model or certifies a result."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "pilot"))
from evidence_files import digest, package_file, read_object
from pilot import check_evidence, score_file

DELIVERED = {"controls_sha256", "package_digest", "session_sha256", "native_instructions_sha256", "order"}
MEASURES = ("repeat_corrections", "elapsed_ms", "human_ms", "tokens", "cost_microusd")


def checked_card(path, freeze_path, checksum, freeze, row):
    check_evidence(path, freeze_path=freeze_path, freeze_sha256=checksum, case_id=row["id"], arm=row["arm"])
    root = path.parent.resolve()
    index = read_object(package_file(root, row["evidence"][0]), row["evidence_sha256"])
    delivery = index["delivery"]
    observed = read_object(package_file(root, delivery["path"]), delivery["sha256"])["skill_pair"]
    review = index["skill_pair"]
    if (not isinstance(observed, dict) or set(observed) != DELIVERED or type(observed["order"]) is not int
            or not isinstance(review, dict) or set(review) != {"judgment", "used", *MEASURES}):
        raise ValueError("invalid Skill card")
    card = observed | review
    pin = freeze["skill_pair"][row["scenario"]]
    if digest(card["controls_sha256"]) != digest(pin["controls_sha256"]):
        raise ValueError("model, scope, snapshot or budget differs from freeze")
    reuse = row["arm"] == "reuse"
    if card["package_digest"] != (digest(pin["package_digest"]) if reuse else None):
        raise ValueError("wrong package for arm")
    digest(card["session_sha256"])
    instructions = card["native_instructions_sha256"]
    if instructions is not None and (not reuse or digest(instructions) != digest(pin["instructions_sha256"])):
        raise ValueError("unexpected instructions in native input")
    if card["used"] is not None and (type(card["used"]) is not bool or (card["used"] and not instructions)):
        raise ValueError("use requires verified loading")
    for key in MEASURES:
        value = card[key]
        if value is not None and (type(value) is not int or value < 0):
            raise ValueError("expected nonnegative count or null")
    return card


def compare(path, freeze_path, checksum):
    freeze = read_object(freeze_path, digest(checksum), label="freeze")
    report = score_file(path, freeze_path=freeze_path)
    sheet = read_object(path)
    report["product_execution"] = sheet["product_execution"]
    if freeze.get("status") != "FROZEN" or freeze["data"].get("contaminated") is not False:
        report["score_mode"] = "PLANNING_ONLY"
    rows = sheet["cases"]
    pairs, sessions = {}, set()
    for row in rows:
        pair = pairs.setdefault(row["id"], {"scenario": row["scenario"]})
        arm = row["arm"]
        if row["outcome"] == "NOT_RUN":
            pair[arm] = {"status": "NOT_RUN"}
            continue
        if not row.get("reviewer") or not row.get("evidence"):
            pair[arm] = {"status": "UNKNOWN"}
            continue
        card = checked_card(path, freeze_path, checksum, freeze, row)
        if card["session_sha256"] in sessions:
            raise ValueError("reused session")
        sessions.add(card["session_sha256"])
        status = "PASS" if row["independent_success"] else "FAIL"
        if card["judgment"] not in (status, "UNKNOWN") or (status == "PASS" and card["judgment"] != status):
            raise ValueError("judgment differs from independent observation")
        pair[arm] = dict(card, status=card["judgment"])

    outcomes = {("PASS", "FAIL"): "regression", ("FAIL", "PASS"): "rescue",
                ("PASS", "PASS"): "both_pass", ("FAIL", "FAIL"): "both_fail"}
    summary = {}
    for scenario in ("database_wait", "expense_review"):
        ids = [i for i in pairs if pairs[i]["scenario"] == scenario]
        ids.sort(key=lambda i: sha256((report["tasks_sha256"] + i).encode()).digest())
        for ordinal, identity in enumerate(ids):
            pair = pairs[identity]
            pair["first"] = ("baseline", "reuse")[ordinal % 2]
            for arm in ("baseline", "reuse"):
                item = pair[arm]
                if "judgment" in item and item["order"] != (1 if arm == pair["first"] else 2):
                    raise ValueError("arm order differs from frozen schedule")
            states = (pair["baseline"]["status"], pair["reuse"]["status"])
            pair["outcome"] = outcomes.get(states, "NOT_RUN" if "NOT_RUN" in states else "UNKNOWN")
        summary[scenario] = Counter(pairs[i]["outcome"] for i in ids)
        for arm in ("baseline", "reuse"):
            cards = [pairs[i][arm] for i in ids]
            group = report["groups"][scenario + "/" + arm]
            group["judged"] = sum(c["status"] in ("PASS", "FAIL") for c in cards)
            if not group["judged"]:
                group["task_success_rate"] = None
            recorded = [c for c in cards if "judgment" in c]
            group["reported_loads"] = sum(bool(c["native_instructions_sha256"]) for c in recorded) if recorded else None
            group["reported_uses"] = sum(c["used"] is True for c in recorded) if recorded else None
            for field in MEASURES:
                values = [c[field] for c in cards if c.get(field) is not None]
                group[field] = dict(total=sum(values) if values else None, recorded=len(values))
    return dict(report, pairs=pairs, comparison=summary)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("observations", type=Path)
    parser.add_argument("--freeze", required=True, type=Path)
    parser.add_argument("--freeze-sha256", required=True)
    args = parser.parse_args()
    try:
        print(json.dumps(compare(args.observations, args.freeze, args.freeze_sha256), indent=2))
    except (OSError, ValueError, KeyError, TypeError, RecursionError) as error:
        parser.exit(1, f"Invalid or unavailable Skill evidence ({type(error).__name__})\n")
