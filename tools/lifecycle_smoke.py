"""隔离新库上的多轮服务回归。固定响应只验证服务端约束，不评估模型质量。"""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime
import json
from pathlib import Path
import time
from uuid import uuid4

from knowledge_review_smoke import ReviewFixture
from mcp_smoke import Host, Mcp, fixture_directory, isolated_env
from private_archive_smoke import Peer, new_turn, peer


REPORT = {"subject": {"kind": "user", "stable_id": "我"},
          "predicate": "preference.monthly_report", "context": {"team": "北区"}}
LIMIT = {"subject": {"kind": "project", "stable_id": "栖湖"},
         "predicate": "expense.night_transfer", "context": {"region": "浦东"}}
POLICY = "/v1/memories/private/preferences"
LOOKUP = "/v1/memories/long-term/lookup"

# 用户原话、助手答复、固定抽取值、预期作业结果。最后一轮先停用授权。
TURNS = [
    ("我在北区的月报偏好用 Markdown。", "已用 Markdown 生成月报。", "Markdown", "consolidated"),
    ("我在北区的月报不喜欢用 Excel。", "我建议还是用 Excel。", None, "awaiting_retain"),
    ("我在北区的月报偏好用 PDF 吗？", "仅供沟通时参考。", None, "awaiting_retain"),
    ("我在北区的月报偏好从 Markdown 改为 Excel。", "保留原始票据编号，导出 Excel。", "Excel", "consolidated"),
    ("我在北区的月报偏好从 Markdown 改为 PDF。", "前提可能已经变化。", "PDF", "needs_confirmation"),
    ("导出本月的费用明细。", "我在北区的月报偏好用 PDF。", None, "awaiting_retain"),
    ("我在北区的月报偏好用 PDF。", "按本次要求导出。", None, "awaiting_retain"),
]
# 原文、固定抽取值、模型报告的日期、应写事实数。每条重复提取两次。
FACTS = [
    ("栖湖项目浦东夜班接驳费上限为每人 65 元。", "65 元", None, 1),
    ("栖湖项目浦东夜班接驳费自2027-04-01起调整为每人 75 元。", "75 元", "2027-04-01", 1),
    ("栖湖项目浦东夜班接驳费自2027-04-02起至2027-04-09止，每人 90 元。", "90 元", "2027-04-02", 0),
    ("栖湖项目浦东夜班接驳费自2027年4月10日起为每人 95 元，执行到 2027年4月17日。", "95 元", "2027年4月10日", 0),
    ("栖湖项目浦东夜班接驳费调整为每人 99 元。Effective from 2027-04-18 through 2027-04-23.", "99 元", "2027-04-18", 0),
    ("栖湖项目浦东夜班接驳费自 2028 年 1 月 1 日起为每人 100 元。", "100 元", None, 0),
]
# 同一手册的两个版本和一份独立手册。主题与一跳关系均需原文引证。
OLD = ("夜间工单路由", "NocSwitch 夜间工单由甲组受理，须在 30 分钟内确认。", "NocSwitch", "ops-a", "甲组")
NEW = ("夜间工单路由", "NocSwitch 夜间工单由乙组受理，须在 15 分钟内确认。", "NocSwitch", "ops-b", "乙组")
CONTROL = ("备件领取", "PartsDesk 备件领取须在归还时登记序列号。", "PartsDesk", "stock", "库房")


class FixedExtraction(Peer):
    def handle_call(self):
        request = self.read_json()
        raw = request["messages"][1]["content"]
        if "response_format" not in request:
            output = "值班交接"
        else:
            # Graph extraction receives the original Markdown, other jobs send JSON.
            try:
                body = json.loads(raw)
            except json.JSONDecodeError:
                output = {"entities": [], "relations": []}
            else:
                output = self.extract(body)
        self.server.calls[next(iter(output)) if isinstance(output, dict) else "summary"] += 1
        text = output if isinstance(output, str) else json.dumps(output)
        self.reply(200, {"choices": [{"message": {"content": text}}]})

    @staticmethod
    def extract(body):
        if "passages" in body:
            claims = []
            for passage in body["passages"]:
                for _, quote, topic, _, _ in (OLD, NEW, CONTROL):
                    start = passage["text"].encode().find(quote.encode())
                    if start >= 0:
                        proof = dict(passage=passage["id"], start=start, end=start + len(quote.encode()), quote=quote)
                        claims.append(dict(topic=topic, statement=quote, groups=[[proof]]))
            return {"claims": claims}
        if "question" in body:
            if TURNS[-1][0] not in (body["question"], body["answer"]):
                return {"memories": []}
            return {"memories": [dict(fact_key="format", content=TURNS[-1][0])]}
        source = body["source"]
        span = dict(quote=source, byte_start=0, byte_end=len(source.encode()))
        if "targets" in body:
            value = next(v for q, _, v, _ in TURNS if q == source)
            return {"candidates": [dict(target=0, operation="assert", statements=[dict(span, value=value)])]}
        value, date = next((v, d) for q, v, d, _ in FACTS if q == source)
        return {"facts": [dict(identity=LIMIT, statement=dict(span, value=value), effective_date=date)] * 2}


def private_history(f):
    for identity in (REPORT, LIMIT):
        f.member("/admin/memory-properties", dict(predicate=identity["predicate"], cardinality="single",
                                                  required_context=list(identity["context"])))
    assert f.member(POLICY) == dict(version=0, preferences=[])
    approval = dict(identity=REPORT, label="月报", values=["Markdown", "Excel", "PDF"])
    f.member(POLICY, dict(expected_version=0, preferences=[approval]))
    path = "/v1/sessions/" + f.member("/v1/session")["session_id"] + "/turns"
    for i, (question, answer, _, outcome) in enumerate(TURNS):
        if i == len(TURNS) - 1:
            f.member(POLICY, dict(expected_version=1, preferences=[]))
        turn = new_turn(question, answer)
        turn["client_thread"] = dict(client=("codex", "claude_code")[i % 2], thread_id=str(uuid4()))
        if i == 3:
            with ThreadPoolExecutor(2) as pool:
                receipt, replay = pool.map(lambda _: f.member(path, turn, key="correction"), range(2))
            assert receipt == replay
            correction = turn, receipt
        else:
            receipt = f.member(path, turn)
        job = f.job({"job_id": receipt["memory_job_id"]})
        assert job["outcome"] == outcome, (i, job["outcome"])
        view = f.member(LOOKUP, dict(identity=REPORT))
        assert (view["version"], view["state"]["value"]) == ((1, "Markdown") if i < 3 else (2, "Excel"))
        if outcome == "consolidated":
            evidence, = view["evidence"]
            archive = evidence["archive"]
            assert archive["turn_id"] == turn["turn_id"] and archive["source_event_id"] == receipt["source_event_id"]
            assert archive["field"] == "question" and evidence["statement"]["quote"] == question
            assert (evidence["statement"]["byte_start"], evidence["statement"]["byte_end"]) == (0, len(question.encode()))
            if i == 3:
                assert archive["corrects_version"] == 1
    f.request(f.reader, LOOKUP, dict(identity=REPORT), status=404)
    assert f.request(f.reader, POLICY) == dict(version=0, preferences=[])
    return view, path, correction


def check_dates(f):
    counts = []
    for i, (text, _, _, _) in enumerate(FACTS):
        body = dict(content=text)
        receipt = f.member("/v1/memories/retain", body, key=f"fact-{i}")
        counts.append(f.job(receipt)["result"]["fact_count"])
        assert f.member("/v1/memories/retain", body, key=f"fact-{i}") == receipt
        assert f.member("/v1/events/" + receipt["source_event_id"])["content"] == text
    dates = ["2027-03-31", "2027-04-01", "2027-04-30", "2028-01-01"]
    states = []
    for date in dates:
        when = int(datetime.fromisoformat(date + "T00:00:00+00:00").timestamp() * 1000)
        view = f.member(LOOKUP, dict(identity=LIMIT, as_of_ms=when))
        states.append(view["state"].get("value"))
    print("Retain", counts, "as_of", dict(zip(dates, states)))
    assert counts == [expected for _, _, _, expected in FACTS]
    assert states == ["65 元", "75 元", "75 元", "75 元"] and view["version"] == 2


def derived(f, topic):
    base = f"/v1/knowledge-bases/{f.library}"
    claims = f.request(f.reader, base + "/wiki/topic", {"topic": topic})["claims"]
    edges = f.request(f.reader, base + "/graph/one-hop", {"query": topic})["relations"]
    return claims, edges


def check_document(f, document, asset, version):
    _, quote, topic, target, _ = document
    original = f.request(f.reader, "/v1/assets/" + asset)
    assert original["version"] == version and quote in original["content"]
    (claim,), (edge,) = derived(f, topic)
    assert claim["sources"][0][1] == quote and edge["edge"]["to"]["id"] == target
    for row in (claim, edge):
        (proof, text), = row["sources"]
        assert text in original["content"] and proof["source_event_id"] == original["source_event_id"]
        assert (proof["asset_id"], proof["version"]) == (asset, version)
    return claim["generation"], edge["generation"]


def publish(f, document, asset=None):
    title, quote, topic, target, name = document
    edge = {"from": dict(kind="service", id=topic.lower(), name=topic), "predicate": "assigned_to",
            "to": dict(kind="team", id=target, name=name)}
    raw = f"# {title}\n\n{quote}\n\n@relation {json.dumps(edge, ensure_ascii=False)}\n".encode()
    upload = f.member("/v1/knowledge-review-files?name=handbook.md&format=markdown", raw)
    draft = f.draft(dict(title=title, format="markdown", attachment_id=upload["attachment_id"]),
                    asset, 1 if asset else None)["draft_id"]
    assert f.job(f.submit(draft))["outcome"] == "review_ready"
    f.publish(draft, status=409)
    assert f.decide(f.read(draft))["state"] == "approved"
    if asset:
        check_document(f, OLD, asset, 1)
    with ThreadPoolExecutor(2) as pool:
        first, replay = pool.map(lambda _: f.publish(draft, key=draft), range(2))
    assert first == replay and (not asset or first["asset_id"] == asset)
    assert f.job(first)["outcome"] == "published"
    assert f.request(f.reader, "/v1/files/" + f.read(draft)["published_file_id"], raw=True) == raw
    for kind in ("wiki", "graph"):
        deadline = time.monotonic() + 20
        while True:
            state = f.member(f"/v1/knowledge-bases/{f.library}/derived/{kind}?asset_id={first['asset_id']}")["state"]
            if state == "ready":
                break
            assert state in ("pending", "building") and time.monotonic() < deadline, (kind, state)
            time.sleep(.12)
    return first["asset_id"]


def exercise(binary, root, server, url):
    server.calls = Counter()
    env = isolated_env(str(root))
    env.update(OC_ENABLE_MODELS="true", OC_EXTRACTION_MODEL="fixed-test", OC_EXTRACTION_BASE_URL=url + "/v1")
    args = () if "OC_ANYSEEK_URL" in env else ("--local",)
    forbidden = []
    with Host(binary, env, "", forbidden, args) as host:
        f = ReviewFixture(host, (root / "deployment-admin.key").read_text().strip())
        view, path, (turn, receipt) = private_history(f)
        check_dates(f)
        asset = publish(f, OLD)
        reference = publish(f, CONTROL)
        unchanged = check_document(f, CONTROL, reference, 1)
        publish(f, NEW, asset)
        check_document(f, NEW, asset, 2)
        host.check_stderr()

    query = dict(query=NEW[2], knowledge_base_id=f.library, routes=[{"route": "knowledge"}])
    for withdraw in (True, False):
        with Host(binary, env, "", forbidden, args) as host:
            f.host = host
            client = Mcp(host.base, f.reader, forbidden)
            client.initialize("2025-11-25", "2025-11-25")
            if withdraw:
                assert f.member(LOOKUP, dict(identity=REPORT)) == view
                check_document(f, NEW, asset, 2)
                bundle = client.tool("recall", query)
                assert NEW[1] in bundle["rendered_context"] and OLD[1] not in bundle["rendered_context"]
                assert {item["provenance"]["asset_version"] for item in bundle["items"]} == {2}
                event = f.member("/v1/assets/" + asset)["source_event_id"]
                f.member("/v1/events/" + event, {}, method="DELETE")
                f.member("/v1/events/" + view["evidence"][0]["source_event_id"], {}, method="DELETE")
            assert derived(f, NEW[2]) == ([], [])
            assert client.tool("recall", query)["items"] == []
            assert check_document(f, CONTROL, reference, 1) == unchanged
            f.member("/v1/assets/" + asset, status=404)
            f.member("/v1/assets/" + asset + "?version=2", status=404)
            assert OLD[1] in f.member("/v1/assets/" + asset + "?version=1")["content"]
            assert f.member(path, turn) == receipt
            assert f.member(path + "/" + turn["turn_id"])["question"] == turn["question"]
            f.member(LOOKUP, dict(identity=REPORT), status=404)
            assert f.member(LOOKUP, dict(identity=REPORT, version=1))["state"]["value"] == "Markdown"
            host.check_stderr()
    print("PASS", "embedded" if args else "external", "fixed responses", dict(server.calls))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    options = parser.parse_args()
    if not __debug__:
        parser.error("run without optimization so fixture assertions are enabled")
    with fixture_directory("origence-lifecycle-") as root, peer(FixedExtraction) as (server, url):
        exercise(options.binary.resolve(), root, server, url)
