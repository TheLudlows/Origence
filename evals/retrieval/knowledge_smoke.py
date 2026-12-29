"""Six unchanged S1 development queries against isolated HTTP Context and MCP Search."""
import argparse
import hashlib
import json
from pathlib import Path
import sys
from time import perf_counter

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "tools"))
from knowledge_review_smoke import ReviewFixture
from mcp_smoke import Host, Mcp, fixture_directory, isolated_env, require


# Freeze the checkout at #277. The historical v1 manifest differs on corpus bytes.
FROZEN = {
    "corpus.jsonl": "5a5787d8a97fa4cf6e10fbfda2e80334e9a9a219a872329a43c5ac006faa65aa",
    "cases.jsonl": "d74289bdd0df9071b00536f0d5c9f27ced669445aa2e364e208b6d70c4092462",
}


def rows(name, count):
    data = (HERE / name).read_bytes()
    require(hashlib.sha256(data).hexdigest() == FROZEN[name], "S1 input changed")
    return [json.loads(line) for line in data.splitlines()[:count]]


def run(host, admin):
    fixture = ReviewFixture(host, admin)
    client = Mcp(host.base, fixture.owner, host.forbidden)
    client.initialize("2025-11-25", "2025-11-25")
    sources = {}
    for doc in rows("corpus.jsonl", 3):
        receipt = fixture.member("/v1/knowledge", dict(knowledge_base_id=fixture.library,
                                 title=doc["title"], format="text", content=doc["content"]))
        require(fixture.job(receipt)["outcome"] == "published", "publication failed")
        original = fixture.member("/v1/assets/" + receipt["asset_id"] + "?version=1")
        require(original["content"] == doc["content"] and original["version"] == doc["source_version"]
                and original["source_event_id"] == receipt["source_event_id"], "original mismatch")
        sources[doc["id"]] = original

    cases = rows("cases.jsonl", 6)
    release = sources["release-policy"]
    control = dict(id="control", query="审批", evidence=[cases[0]["evidence"][0], cases[2]["evidence"][0]])
    for withdrawn in (False, True):
        for case in [*cases, control]:
            query = {"query": case["query"]}
            started = perf_counter()
            bundle = fixture.member("/v1/context", query)
            mid = perf_counter()
            search = client.tool("context_search", query)
            end = perf_counter()
            candidates = next(r["candidates"] for r in bundle["routes"] if r["route"] == "knowledge")

            def exact(source, content, version):
                raw = release["content"].encode()
                loc = source["locator"]
                return (source["asset_id"] == release["asset_id"]
                        and source["source_event_id"] == release["source_event_id"]
                        and version == release["version"]
                        and raw[loc["byte_start"]:loc["byte_end"]] == content.encode() == raw
                        and all(e["source_id"] == "release-policy" and e["source_version"] == version
                                and e["quote"] in content for e in case["evidence"]))

            delivered = any(exact(i["provenance"], i["content"], i["provenance"]["asset_version"])
                            and i["content"] in bundle["rendered_context"] for i in bundle["items"])
            mcp = any(exact(i, i["content"], i["version"]) for i in search["hits"])
            print(json.dumps(dict(id=case["id"], withdrawn=withdrawn, candidates=candidates,
                  items=len(bundle["items"]), http_exact=delivered, mcp_hits=len(search["hits"]),
                  mcp_exact=mcp, version=release["version"], http_ms=round(1000 * (mid - started), 2),
                  mcp_ms=round(1000 * (end - mid), 2), warnings=bundle["warnings"],
                  search_warnings=search["warnings"]), ensure_ascii=False), flush=True)
            if withdrawn:
                require(not (candidates or bundle["items"] or search["hits"]), "withdrawn evidence")
            elif case == control:
                require(delivered and mcp, "control missing rule or exception")
        if not withdrawn:
            fixture.member("/v1/events/" + release["source_event_id"], {}, method="DELETE")
    host.check_stderr()
    return fixture


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    args = parser.parse_args()
    with fixture_directory("oc-s1-") as root:
        env = isolated_env(str(root))
        flags = () if "OC_ANYSEEK_URL" in env else ("--local",)
        with Host(str(args.binary.resolve()), env, "", [], flags) as host:
            run(host, (root / "deployment-admin.key").read_text().strip())
