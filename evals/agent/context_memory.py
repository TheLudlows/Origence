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
    turns = {}
    memory = {"query": "reports", "routes": [{"route": "memory"}]}

    def assess(request):
        start = perf_counter()
        result = mcp.tool("recall", request)
        elapsed = (perf_counter() - start) * 1000
        if "routes" in request:
            http = f.request(key, "/v1/context", request)
            require(all(http[k] == result[k] for k in ("warnings", "used_bytes", "omitted_conflict_groups", "routes")),
                    "HTTP/MCP budget mismatch")
        route = next(r for r in result["routes"] if r["route"] == "memory")
        omitted = bool(route["omitted_for_budget"])
        print(json.dumps(dict(turns=len(turns), mixed="routes" not in request, budget=result["budget"],
                              memory_bytes=route["used_bytes"], omitted=omitted, warnings=result["warnings"],
                              mcp_ms=round(elapsed, 2))), flush=True)
        warnings = result["warnings"]
        require(any(w.startswith("memory_budget:") for w in warnings) == omitted, "unreported omission")
        require(any(w.startswith("memory_missing:") for w in warnings) == (not turns), "miss confused with budget")
        require(route["retained"] + route["omitted_for_budget"] == int(bool(turns)), "missing memory group")
        if turns and not conflict:
            if len(turns) == 6 or (len(turns) == 7 and result["budget"] == 32000):
                require(not omitted, "lost a supported preference within budget")
            if not omitted:
                item, = (i for i in result["items"] if i["route"] == "memory")
                proof = item["provenance"]["citations"]
                require(item["semantic_value"] == VALUES[0] and proof and
                        all(turns[c["archive"]["turn_id"]] == c["statement"]["value"] for c in proof),
                        "unsupported preference or wrong member")
        if omitted and result["budget"] == 32000:
            require(any("maximum" in w for w in warnings), "ineffective retry guidance")
        return result

    assess(memory)
    for n in range(1, 3 if conflict else 63):
        value = VALUES[1] if conflict and n == 2 else VALUES[0]
        turn = dict(turn_id=str(uuid4()), question=f"I prefer {value} for my reports.", answer="OK", used_evidence=[])
        receipt = mcp.tool("context_turn_archive", {"turn": turn})
        job = f.job({"job_id": receipt["memory_job_id"]}, credential=key)
        require(job["outcome"] == "consolidated", "preference did not settle")
        turns[turn["turn_id"]] = value
        if conflict or n not in (6, 7, 62):
            continue
        assess(memory)
        assess({"query": "reports"})
        assess(dict(memory, budget=32000, routes=[dict(route="memory", max_bytes=32000)]))
    detail = mcp.tool("context_memory_recall", {"identity": IDENTITY})
    if not conflict:
        require(detail["state"] == {"status": "current", "value": VALUES[0]}, "lost supported fact")
        return
    full = assess(memory)
    item, = full["items"]
    require(item["semantic_value"] is None and item["provenance"]["state"]["status"] == "conflicting"
            and len(full["conflicts"]) == 1 and
            {c["archive"]["turn_id"]: c["statement"]["value"] for c in item["provenance"]["citations"]} == turns,
            "conflicting alternatives were not delivered together")
    short = assess(dict(memory, budget=full["used_bytes"] - 1))
    require(not short["items"] and not short["rendered_context"] and short["omitted_conflict_groups"] == 1,
            "partial conflict delivery")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    args = parser.parse_args()
    with fixture_directory("oc-memory-budget-") as root, peer(FixedExtraction) as (_, url):
        env = isolated_env(str(root))
        env.update(OC_ENABLE_MODELS="true", OC_EXTRACTION_MODEL="fixed-budget", OC_EXTRACTION_BASE_URL=url + "/v1")
        with Host(str(args.binary.resolve()), env, "", [], () if "OC_ANYSEEK_URL" in env else ("--local",)) as host:
            f = ReviewFixture(host, (root / "deployment-admin.key").read_text().strip())
            f.member("/admin/memory-properties", {"predicate": IDENTITY["predicate"], "cardinality": "single"})
            exercise(f, f.owner, conflict=False)
            exercise(f, f.reader, conflict=True)


if __name__ == "__main__":
    main()
