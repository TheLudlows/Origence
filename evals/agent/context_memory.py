"""Supplementary HTTP/MCP budget regression. Synthetic turns and fixed extraction only."""
import argparse
import json
from pathlib import Path
import sys
from time import perf_counter
from uuid import uuid4

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools"))
from knowledge_review_smoke import ReviewFixture
from mcp_smoke import Host, Mcp, fixture_directory, isolated_env, require
from private_archive_smoke import Peer, peer

IDENTITY = {"subject": {"kind": "user", "stable_id": "I"}, "predicate": "preference.report_format", "context": {}}
VALUES = ["Markdown", "plain text"]
QUESTIONS = {f"I prefer {value} for my reports.": value for value in VALUES}


class FixedExtraction(Peer):
    def handle_call(self):
        source = json.loads(self.read_json()["messages"][1]["content"])["source"]
        statement = dict(quote=source, value=QUESTIONS[source], byte_start=0, byte_end=len(source.encode()))
        content = {"candidates": [dict(target=0, operation="assert", statements=[statement])]}
        self.reply(200, {"choices": [{"message": {"content": json.dumps(content)}}]})


def exercise(f, key, conflict):
    mcp = Mcp(f.host.base, key, f.host.forbidden)
    mcp.initialize("2025-11-25", "2025-11-25")
    f.request(key, "/v1/memories/private/preferences", {
        "expected_version": 0, "preferences": [{"identity": IDENTITY, "label": "reports", "values": VALUES}]})
    turns = {}  # active turn ID -> (value, independent memory source)
    version = 0
    memory = {"query": "reports", "routes": [{"route": "memory"}]}

    def check_sources(proof, expected):
        actual = {c["archive"]["turn_id"]: (c["statement"]["value"], c["source_event_id"]) for c in proof}
        require(len(proof) == len(expected) and actual == expected, "incorrect support, version or owner")

    def assess(request, *, short=False):
        start = perf_counter()
        result = mcp.tool("recall", request)
        elapsed = (perf_counter() - start) * 1000
        if "routes" in request:
            http = f.request(key, "/v1/context", request)
            require(all(http[k] == result[k] for k in ("warnings", "used_bytes", "omitted_conflict_groups", "routes")),
                    "HTTP/MCP budget mismatch")
            for left, right in zip(http["items"], result["items"], strict=True):
                require(left["evidence_id"] == right["evidence_id"] and
                        left["provenance"]["citations"] == right["provenance"]["citations"],
                        "HTTP/MCP source mismatch")
        route = next(r for r in result["routes"] if r["route"] == "memory")
        omitted = bool(route["omitted_for_budget"])
        print(json.dumps(dict(version=version, supports=len(turns), mixed="routes" not in request,
                              identity="memory_identity" in request, budget=result["budget"],
                              memory_bytes=route["used_bytes"], omitted=omitted, warnings=result["warnings"],
                              mcp_ms=round(elapsed, 2))), flush=True)
        warnings = result["warnings"]
        require(any(w.startswith("memory_budget:") for w in warnings) == omitted, "unreported omission")
        require(any(w.startswith("memory_missing:") for w in warnings) == (not turns), "miss confused with budget")
        require(route["retained"] + route["omitted_for_budget"] == int(bool(turns)), "missing memory group")
        require(omitted == short, "unexpected delivery at byte boundary")
        latest = {value: tid for tid, (value, _) in turns.items()}
        conflicting = len(latest) > 1
        require(result["omitted_conflict_groups"] == int(short and conflicting), "wrong conflict count")
        if short or not turns:
            require(not any(i["route"] == "memory" for i in result["items"]), "partial memory delivery")
        else:
            item, = (i for i in result["items"] if i["route"] == "memory")
            proof = item["provenance"]
            state = {"status": "conflicting"} if conflicting else {"status": "current", "value": next(iter(latest))}
            require(proof["state"] == state and proof["version"] == version and
                    item["semantic_value"] == state.get("value") and len(result["conflicts"]) == int(conflicting),
                    "incorrect current conclusion")
            check_sources(proof["citations"], {tid: turns[tid] for tid in latest.values()})
        return result

    assess(memory)
    checkpoints = (2, 3) if conflict else (6, 7, 62, 256)
    for n in range(1, checkpoints[-1] + 1):
        value = VALUES[1] if conflict and n >= 2 else VALUES[0]
        turn = dict(turn_id=str(uuid4()), question=f"I prefer {value} for my reports.", answer="OK", used_evidence=[])
        receipt = mcp.tool("context_turn_archive", {"turn": turn})
        job = f.job({"job_id": receipt["memory_job_id"]}, credential=key)
        require(job["outcome"] == "consolidated", "preference did not settle")
        turns[turn["turn_id"]] = (value, job["result"]["source_event_id"])
        version = n
        if n not in checkpoints:
            continue
        full = assess(memory)
        item, = full["items"]
        assess({"query": "reports"})
        assess(dict(memory, memory_identity=IDENTITY))
        assess(dict(memory, budget=32000, routes=[dict(route="memory", max_bytes=32000)]))
        detail = mcp.tool("context_memory_recall", {"identity": IDENTITY})
        require(detail["version"] == n and detail["evidence"] == item["provenance"]["citations"],
                "identity and keyword disagree")
        pinned = f.request(key, f"/v1/memories/long-term/{detail['memory_id']}?version={n}")
        require(pinned["version"] == n and pinned["memory_id"] == detail["memory_id"], "wrong pinned revision")
        check_sources(pinned["evidence"], turns)
        print(json.dumps(dict(version=n, current_citations=len(detail["evidence"]),
                              pinned_citations=len(pinned["evidence"]))), flush=True)
        short = assess(dict(memory, budget=full["used_bytes"] - 1), short=True)
        require(not short["items"] and not short["rendered_context"] and
                any(f"{full['used_bytes']} UTF-8 bytes" in w for w in short["warnings"]), "wrong byte warning")
        assess(dict(query="reports", budget=full["used_bytes"] - 1), short=True)
    if conflict:
        # Withdraw newest first. Conflict remains, resolves, then the topic disappears.
        while turns:
            tid, (_, source) = turns.popitem()
            f.request(key, "/v1/events/" + source, {}, method="DELETE")
            version += 1
            assess(memory)
            require(mcp.tool("context_turn_get", {"turn_id": tid})["turn_id"] == tid, "lost original turn")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    args = parser.parse_args()
    require(__debug__, "run without optimization so HTTP assertions are enabled")
    with fixture_directory("oc-memory-budget-") as root, peer(FixedExtraction) as (_, url):
        env = isolated_env(str(root))
        env.update(OC_ENABLE_MODELS="true", OC_EXTRACTION_MODEL="fixed-budget", OC_EXTRACTION_BASE_URL=url + "/v1")
        with Host(str(args.binary.resolve()), env, "", [], () if "OC_ANYSEEK_URL" in env else ("--local",)) as host:
            f = ReviewFixture(host, (root / "deployment-admin.key").read_text().strip())
            f.member("/admin/memory-properties", {"predicate": IDENTITY["predicate"], "cardinality": "single"})
            exercise(f, f.reader, conflict=False)
            exercise(f, f.owner, conflict=True)


if __name__ == "__main__":
    main()
