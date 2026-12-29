"""Frozen synthetic questions via the actual host. Offline unless explicitly opted in."""
import argparse
import hashlib
import json
import os
import platform
from pathlib import Path
import sys
from time import perf_counter
from uuid import uuid4

import runner as s4

sys.path.insert(0, str(s4.ROOT / "tools"))
from knowledge_review_smoke import ReviewFixture
from mcp_smoke import Host, Mcp, fixture_directory, isolated_env, require

FREEZE = "a5089fe18808041b853b448dd17f01c968ec9eb1b14e1dad20b7adf24b085bd4"


def seed(f, mcp, spec):
    sources = {}
    for name, versions in spec["documents"].items():
        update = {}
        for version, text in enumerate(versions, 1):
            prefix, marker, tail = text.partition("{pad2400}")
            if marker:
                text = prefix + " " * (2400 - len(prefix.encode())) + tail
            receipt = f.member("/v1/knowledge", dict(knowledge_base_id=f.library, title=name,
                                                    format="text", content=text, **update))
            require(f.job(receipt)["outcome"] == "published", "publication failed")
            asset = receipt["asset_id"]
            pinned = f.member(f"/v1/assets/{asset}?version={version}")
            require(pinned["content"] == text and pinned["source_event_id"] == receipt["source_event_id"]
                    and (not update or asset == update["asset_id"]), "wrong published revision")
            sources[name] = pinned
            update = {"asset_id": asset, "expected_version": version}
    turn = mcp.tool("context_turn_archive", {"turn": dict(spec["history"], turn_id=str(uuid4()), used_evidence=[])})
    sources["history"] = mcp.tool("context_turn_get", {"turn_id": turn["turn_id"]})
    memory = f.member("/v1/memories/private", {
        "identity": {"subject": {"kind": "user", "stable_id": "daily"},
                     "predicate": "preference.weight", "context": {}},
        "content": spec["private"], "expected_version": 0})
    path = "/v1/memories/private/" + memory["memory_id"] + "?version=1"
    sources["private"] = f.member(path)
    require(sources["private"]["content"] == spec["private"] and
            all(sources["history"][k] == v for k, v in spec["history"].items()), "private readback mismatch")
    f.request(f.reader, path, status=404)
    f.request(f.reader, "/v1/context", {"query": "蓝桥寄存", "routes": [{"route": "session"}],
                                       "session_id": turn["session_id"]}, status=404)
    query = {"query": "蓝桥寄存", "routes": [{"route": "memory"}, {"route": "session"}]}
    require(not f.request(f.reader, "/v1/context", query)["items"], "cross-key disclosure")
    require(not f.request(f.foreign, "/v1/context", {"query": "蓝桥寄存"})["items"], "cross-workspace disclosure")
    # A valid question in this workspace must not fill an empty library or an unmatched label.
    question = next(c["query"] for c in spec["cases"] if c["id"] == "en")
    for scope in [{"knowledge_base_id": f.sibling}, {"applicability_labels": {"region": ["fr"]}}]:
        require(not mcp.tool("recall", dict(query=question, **scope))["items"], "scope broadened on retry")
    return sources


def check_bundle(bundle, sources):
    """Validate exact offsets against version-pinned originals, including distractors."""
    rendered = bundle["rendered_context"]
    require(len(rendered.encode()) == bundle["used_bytes"] <= bundle["budget"], "byte accounting")
    by_id, spans = {}, {}
    for item in bundle["items"]:
        p, text, eid = item["provenance"], item["content"], item["evidence_id"]
        require(eid not in by_id and f"[{eid}] " in rendered and text in rendered, "detached citation")
        if p["type"] == "asset_chunk":
            name = item["title"]
            require(name in sources and item["route"] == "knowledge", "unexpected or withdrawn source")
            doc = sources[name]
            lo, hi = p["locator"]["byte_start"], p["locator"]["byte_end"]
            raw = doc["content"].encode()
            require(eid == "chunk:" + p["chunk_id"] and p["asset_id"] == doc["asset_id"]
                    and p["source_event_id"] == p["version_root_source_event_id"] == doc["source_event_id"]
                    and p["asset_version"] == p["source_version"] == doc["version"]
                    and 0 <= lo < hi <= len(raw) and raw[lo:hi] == text.encode(), "invalid chunk reference")
            spans.setdefault(name, []).append((lo, hi))
        elif p["type"] == "authored_memory":
            name = "private"
            memory = sources[name]
            require(item["route"] == "memory" and p["memory_id"] == memory["memory_id"]
                    and p["version"] == memory["version"] and text == memory["content"]
                    and eid == f"authored_memory:{p['memory_id']}:v{p['version']}", "invalid private reference")
        else:
            name = "history"
            turn = sources[name]
            require(item["route"] == "session" and p["type"] == "session_turn"
                    and all(p[k] == turn[k] for k in ("session_id", "turn_id", "source_event_id"))
                    and eid == f"turn:{p['session_id']}:{p['turn_id']}"
                    and text == f"Question: {turn['question']}\nAnswer: {turn['answer']}", "invalid turn reference")
        by_id[eid] = name
    complete = set(by_id.values())
    for name, ranges in spans.items():
        ranges.sort()
        if (ranges[0][0] or ranges[-1][1] != len(sources[name]["content"].encode())
                or any(a[1] != b[0] for a, b in zip(ranges, ranges[1:]))):
            complete.remove(name)
    return by_id, complete


def answer(model, spec, case, bundle, delivered, complete):
    observation = {k: bundle[k] for k in ("rendered_context", "warnings")}
    messages = [{"role": "system", "content": spec["prompt"]},
                {"role": "user", "content": s4.encoded(dict(task=case["task"], **observation)).decode()}]
    require(len(s4.encoded(messages)) <= spec["max_input_bytes"], "input too large")
    result = {"success": False, "usage": None, "citations_exact": None if case["answer"] is None else False,
              "abstained": False, "answer_exact": False}
    start = perf_counter()
    try:
        reply = model.complete(messages)
        result.update(usage=reply.usage, raw=reply.raw)
        if reply.usage is not None:
            if not isinstance(reply.usage, dict) or any(type(reply.usage.get(k)) is not int or reply.usage[k] < 0
                                                      for k in ("prompt_tokens", "completion_tokens")):
                raise s4.HarnessError("invalid_model_usage")
            if reply.usage["completion_tokens"] > spec["max_output_tokens"]:
                raise s4.HarnessError("model_output_budget_exceeded")
        action = s4.parse_action(reply.content)
        if action["action"] != "finish":
            raise s4.HarnessError("expected_finish")
        expected = {eid for eid, name in delivered.items() if name in case["need"]}
        refused = not action["answerable"]
        if case["answer"] is None:
            result.update(success=refused, answer_exact=refused)
        else:
            exact = set(case["need"]) <= complete and set(action["citations"]) == expected
            correct = action["answer"].strip() == case["answer"]
            result.update(citations_exact=exact, answer_exact=correct, success=exact and correct)
        result["abstained"] = refused
    except s4.HarnessError as error:
        result["error"] = str(error)
    result["latency_ms"] = (perf_counter() - start) * 1000
    return result


def run_case(case, spec, f, mcp, sources, model):
    if "withdraw" in case:
        doc = sources.pop(case["withdraw"])
        f.member("/v1/events/" + doc["source_event_id"], {}, method="DELETE")
        f.member("/v1/assets/" + doc["asset_id"], status=404)
    body = {k: case[k] for k in ("query", "budget") if k in case}
    if "route" in case:
        body["routes"] = [{"route": case["route"], "limit": case.get("limit", spec["default_limit"]),
                           "max_bytes": case.get("budget", spec["default_bytes"])}]

    def recall(request):
        return mcp.tool("recall", request) if case["entry"] == "mcp" else f.member("/v1/context", request)

    start = perf_counter()
    bundle = recall(body)
    elapsed = (perf_counter() - start) * 1000
    expected_routes = {case["route"]} if "route" in case else {"memory", "knowledge", "learning"}
    if case["entry"] == "mcp" and "route" not in case:
        expected_routes.add("session")
    require({r["route"] for r in bundle["routes"]} == expected_routes and
            all(r["candidate_limit"] == case.get("limit", spec["default_limit"]) for r in bundle["routes"]),
            "unexpected route or candidate limit")
    require(bundle["effective_mode"] == spec["retrieval"] and bundle["workspace_id"] == f.space
            and bundle["budget"] == case.get("budget", spec["default_bytes"]), "unexpected retrieval settings")
    delivered, complete = check_bundle(bundle, sources)
    routes = [dict(route=r["route"], limit=r["candidate_limit"], max_bytes=spec["probe_bytes"])
              for r in bundle["routes"]]
    probe = recall(dict(body, routes=routes, budget=spec["probe_bytes"]))
    _, candidates = check_bundle(probe, sources)
    need = set(case["need"])
    gap = case.get("gap")
    row = {"id": case["id"], "request": body, "latency_ms": elapsed, "bundle": bundle, "probe": probe,
           "candidate_complete": need <= candidates if need else None,
           "delivery_complete": need <= complete if need else None, "partial": sorted(set(delivered.values()) - complete),
           "gap_reported": any(w.startswith(f"current_knowledge_{gap}:") for w in bundle["warnings"]) if gap else None,
           "model": answer(model, spec, case, bundle, delivered, complete) if model else None}
    if gap == "budget" and need <= complete:
        # Keep the failed v1 expectation. This separate diagnostic never enters model input or scores.
        short = recall(dict(body, budget=bundle["used_bytes"] - 1))
        check_bundle(short, sources)
        require(not short["items"] and any(w.startswith("current_knowledge_budget:") for w in short["warnings"]),
                "split revision at byte boundary")
        row["label_error"] = "full_revision_fits_frozen_budget"
        row["one_byte_short_diagnostic"] = short
    return row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--commit", default="unknown", help="revision used to build the binary")
    parser.add_argument("--chat-url")
    parser.add_argument("--allow-local-model-calls", action="store_true")
    args = parser.parse_args()
    path = s4.DATA / "context_holdout.json"
    require(s4.sha(path.read_bytes()) == FREEZE, "holdout changed")
    spec = s4.read_json(path)
    model = None
    if args.chat_url or args.allow_local_model_calls:
        if not (args.chat_url and args.allow_local_model_calls and os.getenv("S4_ALLOW_LOCAL_MODEL_CALLS") == "true"):
            parser.error("explicit S4 local model opt-in required")
        model = s4.LocalChat(args.chat_url, spec["model"], spec["revision"], spec)
        expected = s4.read_json(s4.DATA.parent / spec["model_files"])["extraction"]["files_sha256"]
        require(model.metadata["files_sha256"] == expected, "model file hashes differ")
    args.output.mkdir(parents=True, exist_ok=False)
    with args.binary.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    with fixture_directory("oc-context-") as root:
        env = isolated_env(str(root))
        local = "OC_ANYSEEK_URL" not in env
        with Host(str(args.binary.resolve()), env, "", [], ("--local",) if local else ()) as host:
            f = ReviewFixture(host, (root / "deployment-admin.key").read_text().strip())
            mcp = Mcp(host.base, f.owner, host.forbidden)
            mcp.initialize("2025-11-25", "2025-11-25")
            sources = seed(f, mcp, spec)
            s4.write_json(args.output / "sources.json", sources)
            print("case candidate_complete delivery_complete partial_sources gap_reported latency_ms")
            for case in spec["cases"]:
                row = run_case(case, spec, f, mcp, sources, model)
                s4.write_json(args.output / (case["id"] + ".json"), row)
                print(case["id"], row["candidate_complete"], row["delivery_complete"], row["partial"],
                      row["gap_reported"], round(row["latency_ms"], 2), flush=True)
            s4.write_json(args.output / "manifest.json", dict(
                commit=args.commit, freeze_sha256=FREEZE, binary_sha256=digest, embedded=local,
                platform=platform.platform(), adapter_sha256=s4.sha(Path(__file__).read_bytes()),
                live_model="ATTEMPTED" if model else "NOT_RUN", metadata_before=model.metadata if model else None,
                total_cost_usd=None))


if __name__ == "__main__":
    main()
