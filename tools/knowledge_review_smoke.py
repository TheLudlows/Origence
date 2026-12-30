"""Knowledge review through the real host and local client (synthetic inputs)."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import time
from urllib.error import HTTPError
from urllib.request import Request
from uuid import uuid4


ADMIN = "/admin/deployment/workspaces"


def text_pdf(lines):
    stream = "BT /F1 12 Tf 54 740 Td " + " 0 -18 Td ".join(f"({line}) Tj" for line in lines) + " ET\n"
    objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        f"<< /Length {len(stream)} >>\nstream\n{stream}endstream",
    ]
    data = b"%PDF-1.4\n"
    offsets = []
    for number, item in enumerate(objects, 1):
        offsets.append(len(data))
        data += f"{number} 0 obj\n{item}\nendobj\n".encode("ascii")
    table = len(data)
    data += f"xref\n0 {len(objects)+1}\n0000000000 65535 f \n".encode("ascii")
    data += b"".join(f"{offset:010d} 00000 n \n".encode("ascii") for offset in offsets)
    return data + f"trailer\n<< /Size {len(objects)+1} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n".encode("ascii")


class ReviewFixture:
    def __init__(self, host, admin):
        self.host, self.admin = host, admin
        self.space, self.other = str(uuid4()), str(uuid4())
        self.owner = self.request(admin, f"{ADMIN}/{self.space}", {"name": "review-fixture"}, method="PUT")["key"]["token"]
        self.reader = self.request(admin, f"{ADMIN}/{self.space}/keys", {})["token"]
        self.foreign = self.request(admin, f"{ADMIN}/{self.other}", {"name": "review-isolation"}, method="PUT")["key"]["token"]
        host.forbidden.extend((admin,self.owner,self.reader,self.foreign))
        self.library = self.request(self.owner,"/v1/knowledge-bases",{"name":"Review documentation"})["knowledge_base_id"]
        self.sibling = self.request(self.owner,"/v1/knowledge-bases",{"name":"Separate scope"})["knowledge_base_id"]
        self.policy = f"{ADMIN}/{self.space}/knowledge-bases/{self.library}/review-policy"

    def request(self, credential, path, data=None, *, method=None, key=None, status=200, raw=False):
        headers = {"Authorization": "Bearer " + credential}
        body = data
        if data is not None:
            headers.update({"Idempotency-Key":key or uuid4().hex,
                "Content-Type":"application/octet-stream" if isinstance(data,bytes) else "application/json"})
            if not isinstance(data,bytes): body = json.dumps(data).encode()
        req = Request(self.host.base + path, data=body, method=method, headers=headers)
        try:
            with self.host.opener.open(req, timeout=20) as response:
                assert response.status == status, f"expected {status}, got {response.status}"
                return response.read() if raw else json.load(response)
        except HTTPError as error:
            assert error.code==status, f"expected HTTP {status}, got {error.code} on {req.method} {path}"
            return error.read() if raw else json.load(error)

    def member(self, path, *args, **kwargs):
        return self.request(self.owner,path,*args,**kwargs)

    def admin_review(self,draft):
        return f"{ADMIN}/{self.space}/knowledge-reviews/" + draft

    def job(self, receipt, state="completed", *, credential=None, base="/v1"):
        deadline = time.monotonic()+20
        while time.monotonic()<deadline:
            job=self.request(credential or self.owner, f"{base}/jobs/{receipt['job_id']}")
            if job['state'] in ('completed','failed','cancelled','superseded'):
                assert job['state']==state, f"job expected {state}, got {job['state']} {job['error_code']}"
                return job
            time.sleep(.12)
        raise RuntimeError("review job did not settle")

    def document(self, format, count, marker, date="2026-12-05", scope="production"):
        lines = [f"Scope: {scope}", f"Effective: {date}", f"{marker} shipment limit is {count} units."]
        raw = text_pdf(lines) if format == "pdf" else ("\n".join(lines)+"\n").encode()
        title=marker + " handover"
        if format == "text":
            return {"title":title,"format":format,"content":raw.decode()},raw
        upload=self.member(f"/v1/knowledge-review-files?name=handbook.{format}&format={format}",raw)
        return {"title":title,"format":format,"attachment_id":upload["attachment_id"]},raw

    def draft(self, document, asset=None, expected=None, library=None, key=None, status=200):
        return self.member("/v1/knowledge-reviews", {"knowledge_base_id":library or self.library,
            "asset_id":asset,"expected_version":expected,"document":document},key=key,status=status)

    def submit(self, id, revision=1, key=None):
        return self.member(f"/v1/knowledge-reviews/{id}/action", {"expected_revision":revision,"action":"submit"},key=key)

    def decide(self, draft, approve=True, key=None, status=200):
        return self.request(self.admin,self.admin_review(draft['draft_id'])+"/decision",{
            "expected_revision":draft['revision'],"digest":draft['approval_digest'],"approve":approve,
            "reason":"Observed synthetic fixture"},key=key,status=status)

    def publish(self, draft, revision=1, key=None, status=200):
        return self.member(f"/v1/knowledge-reviews/{draft}/action", {"expected_revision":revision,"action":"publish"},key=key,status=status)

    def read(self,draft):
        return self.member(f"/v1/knowledge-reviews/{draft}")


def exercise(host, admin, temp):
    from mcp_smoke import Mcp
    f=ReviewFixture(host,admin)
    reader=Mcp(host.base,f.reader,host.forbidden)
    reader.initialize("2025-11-25","2025-11-25")
    assert f.member(f"/v1/knowledge-bases/{f.library}/review-policy") == {"required":False,"version":1}
    direct={"title":"Optional", "format":"text", "content":"optionalwritefixture", "knowledge_base_id":f.library}
    assert f.job(f.member("/v1/knowledge",direct))["outcome"] == "published"
    assert f.request(admin,f.policy,{"required":True,"expected_version":1},method="PUT") == {"required":True,"version":2}
    f.request(f.owner,f.policy,{"required":False,"expected_version":2},method="PUT",status=401)
    f.member("/v1/knowledge",direct,status=409)
    foreign_book=f.request(f.foreign,"/v1/knowledge-bases",{"name":"Denied"})["knowledge_base_id"]
    f.member("/v1/knowledge-reviews",{"knowledge_base_id":foreign_book,
        "document":{"title":"Denied","format":"text","content":"requires foreign scope"}},status=404)

    for format in ('text','markdown','pdf'):
        marker = "ocreview" + format
        document, raw = f.document(format,100,marker)
        receipt = f.draft(document)
        id=receipt['draft_id']
        path=f"/v1/knowledge-reviews/{id}"
        assert f.read(id)['state']=='draft'
        f.request(f.reader,path,status=404)
        f.request(f.foreign,path,status=404)
        f.request(f.admin,f"{ADMIN}/{f.other}/knowledge-reviews/{id}",status=404)
        assert f.member(path+"/original",raw=True)==raw
        if 'attachment_id' in document:
            f.member("/v1/files/"+document['attachment_id'],status=404)
        query={"query":marker,"knowledge_base_id":f.library}
        assert reader.tool("context_search",query)['hits']==[]
        prep=f.submit(id,key="prep-"+format)
        assert prep==f.submit(id,key="prep-"+format)
        assert f.job(prep)['outcome']=='review_ready'
        f.request(f.reader,f"/v1/jobs/{prep['job_id']}",status=404)
        draft=f.read(id)
        assert draft['state']=='submitted' and draft['evidence']['diff']['baseline'] is None
        if format=='pdf': assert draft['parts'][0]['locator']['page']==1
        f.publish(id,status=409)
        assert f.decide(draft,key="approve-"+format)['state']=='approved'
        approved_at = time.monotonic()
        assert f.decide(draft,key="approve-"+format)['state']=='approved'
        assert reader.tool("context_search",query)['hits']==[]
        now=time.monotonic()
        published = f.publish(id,key="publish-"+format)
        assert published==f.publish(id,key="publish-"+format)
        assert f.job(published)['outcome']=='published'
        asset=published['asset_id']
        assert f.request(f.reader,f'/v1/assets/{asset}?version=1')['format']==format
        assert f.request(f.admin,f'{ADMIN}/{f.space}/assets/{asset}?version=1')['format']==format
        hits=reader.tool("context_search",query)['hits']
        assert len(hits)==1 and hits[0]['version']==1 and '100' in hits[0]['content']
        observed = time.monotonic()
        print(f"review {format}: approve→first observed search {(observed-approved_at)*1000:.0f} ms; "
              f"publish→first observed search {(observed-now)*1000:.0f} ms", flush=True)
        initial = f.read(id)
        file_id = initial["published_file_id"]
        if format!='text': assert f.request(f.reader,f"/v1/files/{file_id}",raw=True)==raw
        f.member(f"/v1/assets/{asset}/restore",{"target_version":1,"expected_version":1,"reason":"fixture"},status=409)
        current, current_raw = f.document(format, 80, marker)
        f.member(path, {"expected_revision": 1, "document": current}, method="PUT", status=409)
        assert not initial["can_edit"] and not initial["can_manage_job"]
        proposed = f.document(format, 99, marker)[0] if format == "text" else current
        update=f.draft(proposed,asset,1)['draft_id']
        f.job(f.submit(update))
        waiting=f.read(update)
        assert waiting['evidence']['diff']['baseline']['version']==1
        assert any('100' in x['quote'] for x in waiting['evidence']['diff']['removed'])
        if format=='text':
            assert f.decide(waiting,approve=False)['state']=='rejected'
            f.publish(update,status=409)
            f.member(f"/v1/knowledge-reviews/{update}",{"expected_revision":1,"document":current},method="PUT")
            f.decide(waiting,status=409)
            f.job(f.submit(update,2))
            waiting=f.read(update)
        assert any('80' in x['quote'] for x in waiting['evidence']['diff']['added'])
        assert f.decide(waiting)['state']=='approved'
        assert reader.tool("context_search",query)['hits'][0]['version']==1
        result=f.publish(update,waiting['revision'])
        assert f.job(result)['result']['version']==2
        assert result['asset_id'] == asset
        publication = f.read(update)
        assert publication["published_asset_id"] == asset and publication["publish_job_id"] == result["job_id"]
        historical = f.member(path + "?revision=1")
        assert historical["state"] == "published" and historical["decision"] == "approved"
        assert historical["published_source_event_id"] == hits[0]["source_event_id"]
        assert historical["publish_job_id"] == published["job_id"] and historical["published_file_id"] == file_id
        assert f.member(path + "/original?revision=1", raw=True) == raw
        if format == "text":
            prior_path = f"/v1/knowledge-reviews/{update}?revision=1"
            f.request(f.reader, prior_path, status=404)
            prior = f.member(prior_path)
            assert prior["state"] == "superseded" and not prior["can_edit"] and not prior["can_manage_job"]
            assert prior["decision"] == "rejected" and prior["parts"][0]["content"] == proposed["content"]
            for field in ("publish_job_id", "published_asset_id", "published_source_event_id", "published_file_id"):
                assert prior[field] is None, field
        hit, = reader.tool("context_search",query)['hits']
        assert hit['version'] == 2 and hit['source_event_id'] == publication['published_source_event_id']
        bundle=reader.tool("recall",{**query,"routes":[{"route":"knowledge"}]})
        assert '80 units' in bundle['rendered_context'] and '100 units' not in bundle['rendered_context']
        item, = bundle["items"]
        proof = item["provenance"]
        assert proof["asset_id"] == asset and proof["asset_version"] == 2
        for field in ("source_event_id", "chunk_id", "locator"):
            assert proof[field] == hit[field], field
        part, = publication["parts"]
        assert proof["locator"] == part["locator"] and item["content"] == part["content"]
        event = f.member("/v1/events/" + proof["source_event_id"])
        original = event["content"].encode() if format == "text" else f.member("/v1/files/" + event["file_id"], raw=True)
        assert original == current_raw
        old=reader.tool("context_get",{"asset_id":asset,"version":1})
        assert '100 units' in old['content'] and old['source_event_id'] == hits[0]['source_event_id']
        assert old['source_event_id'] != proof['source_event_id']
        now=time.monotonic()
        f.member('/v1/events/'+proof['source_event_id'],{},method="DELETE")
        assert reader.tool("context_search",query)['hits']==[]
        assert reader.tool("recall",{**query,"routes":[{"route":"knowledge"}]})['items']==[]
        print(f"review {format}: withdrawal→first observed absent {(time.monotonic()-now)*1000:.0f} ms",flush=True)
        assert '100 units' in reader.tool("context_get",{"asset_id":asset,"version":1})['content']

    marker="closedscopefixture"
    anchor, _=f.document('text',100,marker)
    base = f.draft(anchor)['draft_id']
    f.job(f.submit(base))
    f.decide(f.read(base))
    f.job(f.publish(base))
    same,_=f.document('text',80,marker)
    candidate = f.draft(same)['draft_id']
    f.job(f.submit(candidate))
    assert 'possible_conflict' in {item['kind'] for item in f.read(candidate)['evidence']['overlap']['hints']}
    for variant in ({"date":"2026-12-06"}, {"scope":"staging"}):
        modified, _ = f.document('text',75,marker,**variant)
        modified_id = f.draft(modified)['draft_id']
        f.job(f.submit(modified_id))
        assert 'possible_conflict' not in {item['kind'] for item in f.read(modified_id)['evidence']['overlap']['hints']}

    dense = f.draft({'title':'Capped overlap','format':'text','content':
        'Scope: production\nEffective: 2026-12-05\n'+'internalrepeat shipment limit is 25 units.\n'*16})['draft_id']
    f.job(f.submit(dense))
    overlap = f.read(dense)['evidence']['overlap']
    assert overlap['complete'] is False and len(overlap['hints']) == 12

    repeated = f.draft(anchor)['draft_id']
    f.job(f.submit(repeated))
    assert 'duplicate' in {item['kind'] for item in f.read(repeated)['evidence']['overlap']['hints']}
    bad_bytes = b'%PDF-1.4 invalid fixture'
    attachment=f.member('/v1/knowledge-review-files?name=broken.pdf&format=pdf',bad_bytes)
    broken=f.draft({'title':'Broken PDF','format':'pdf','attachment_id':attachment['attachment_id']})['draft_id']
    preparation = f.submit(broken)
    failed=f.job(preparation,state='failed')
    assert failed['error_code']=='INVALID_ARGUMENT' and f.read(broken)['approval_digest'] is None
    f.publish(broken,status=409)
    path = f"/v1/knowledge-reviews/{broken}"
    corrected = {"title": "值班记录", "format": "text", "content": "交接前核对负责人，并保留工单号。"}
    f.member(path, {"expected_revision": 1, "document": corrected}, method="PUT")
    f.job(f.submit(broken, 2))
    f.decide(f.read(broken))
    fixed = f.publish(broken, 2)
    f.job(fixed)
    previous = f.member(path + "?revision=1")
    assert previous["state"] == "superseded" and previous["prepare_job_id"] == preparation["job_id"]
    assert previous["decision"] is None and previous["approval_digest"] is None and previous["publish_job_id"] is None
    assert f.member(path + "/original?revision=1", raw=True) == bad_bytes
    assert f.request(f.reader, f"/v1/assets/{fixed['asset_id']}")["content"] == corrected["content"]

    admin_base=f"{ADMIN}/{f.space}"
    submitted=f.request(admin,admin_base+'/knowledge-reviews',{'knowledge_base_id':f.library,
        'document':{'title':'Admin own fixture','format':'text','content':'adminownreviewfixture'}})
    draft_id = submitted['draft_id']
    admin_path = f.admin_review(draft_id)
    admin_prep=f.request(admin,admin_path+'/action',{'expected_revision':1,'action':'submit'})
    f.job(admin_prep,credential=admin,base=admin_base)
    admin_draft=f.request(admin,admin_path)
    f.request(admin,admin_path+'/action',{'expected_revision':1,'action':'publish'},status=409)
    f.decide(admin_draft)
    admin_pub=f.request(admin,admin_path+'/action',{'expected_revision':1,'action':'publish'})
    assert f.job(admin_pub,credential=admin,base=admin_base)['outcome']=='published'
    listed=f.request(admin,admin_base+'/knowledge-reviews?limit=1')
    assert len(listed['items'])==1 and listed['next_after']
    f.request(f.owner,admin_base+'/knowledge-reviews',status=401)

    candidate_file=Path(temp)/"origence-cli-review.md"
    candidate_file.write_text("# Review CLI fixture\n\nreviewcliopaqueexample\n")
    shell_env={key:value for key,value in os.environ.items() if not key.startswith('OC_')}
    shell_env.update(OC_SERVER_URL=host.base,OC_API_KEY=f.owner,OC_WORKSPACE_ID=f.space)
    command=["node",str(Path(__file__).resolve().parents[1]/"tools/install.mjs"),"upload","--file",str(candidate_file),"--knowledge-base",f.library]
    blocked=subprocess.run(command,env=shell_env,capture_output=True,text=True,timeout=20)
    assert blocked.returncode==1 and '--review' in blocked.stderr and not blocked.stdout
    start=subprocess.run([*command,"--review"],env=shell_env,capture_output=True,text=True,timeout=20)
    assert start.returncode==0, "review CLI did not queue preparation"
    accepted=json.loads(start.stdout)
    assert accepted['state']=='preparing' and f.job(accepted)['outcome']=='review_ready'
    assert reader.tool("context_search",{"query":"reviewcliopaqueexample","knowledge_base_id":f.library})['hits']==[]
    return f


def exercise_applicability(host, admin):
    f = ReviewFixture(host, admin)
    query = "scopedoperationpolicy"
    v1 = {"title": "Synthetic environment rule", "format": "text",
          "content": query + " uses the early limit.", "applicability_labels": {"environment": ["staging", "production"], "region": ["cn"]}}
    v2 = {**v1, "content": query + " uses the later limit.", "applicability_labels": {"environment": ["test"], "region": ["cn"]}}
    rejected = {**v1, "applicability_labels": {"environment": ["staging", "staging"], "region": ["cn"]}}
    assert b"duplicate applicability label value" in f.member(
        "/v1/knowledge-reviews", {"knowledge_base_id": f.library, "document": rejected}, status=422, raw=True
    )
    assert f.member("/v1/knowledge", {**v1, "knowledge_base_id": f.library}, status=422, raw=True)
    direct = f.member("/v1/knowledge", {"title": "Unmarked decoy", "format": "text",
                        "content": query + " is unmarked.", "knowledge_base_id": f.library})
    assert f.job(direct)["outcome"] == "published"

    def evidence(labels, expected_asset=None, expected_version=None, approved=None):
        if isinstance(labels, str):
            labels = {"environment": [labels], "region": ["cn"]}
        request = {"query": query, "knowledge_base_id": f.library, "applicability_labels": labels}
        for path, field in [("search", "hits"), ("resolve", "sources"), ("context", "items")]:
            response = f.request(f.reader, "/v1/" + path, request)
            hits = response[field]
            if not expected_asset:
                assert hits == [], (path, labels, hits)
                continue
            assert len(hits) == 1, (path, labels, hits)
            item = hits[0]
            ref = item["provenance"] if path == "context" else item
            assert ref["asset_id"] == expected_asset
            assert ref.get("asset_version", ref.get("version")) == expected_version
            assert item["applicability_labels"] == approved
            if path != "resolve" and "ORIGENCE_TEST_ANYSEEK_URL" in os.environ:
                assert any(entry["mode"] == "lexical" and entry["http_status"] == 200
                           for entry in response["retrieval"]["requests"])
            if path == "context":
                assert item["applicability"] == "approved_applicability_match"
                assert [route["route"] for route in response["routes"]] == ["knowledge"]

    def approve(document, asset=None, version=None):
        draft = f.draft(document, asset, version)["draft_id"]
        f.job(f.submit(draft))
        ready = f.read(draft)
        assert f.decide(ready)["state"] == "approved"
        return draft, ready["approval_digest"]

    initial = f.draft(v1)["draft_id"]
    assert f.read(initial)["document"]["applicability_labels"] == {"environment": ["production", "staging"], "region": ["cn"]}
    evidence("production")
    f.job(f.submit(initial))
    assert f.decide(f.read(initial))["state"] == "approved"
    evidence("production")
    first = f.publish(initial)
    assert f.job(first)["result"]["version"] == 1
    asset = first["asset_id"]
    evidence("production", asset, 1, {"environment": ["production", "staging"], "region": ["cn"]})
    evidence("staging", asset, 1, {"environment": ["production", "staging"], "region": ["cn"]})
    evidence("test")
    approved = {"environment": ["production", "staging"], "region": ["cn"]}
    evidence({"environment": ["missing", "production"], "region": ["cn", "us"]}, asset, 1, approved)
    evidence({"region": ["cn"]}, asset, 1, approved)
    evidence({"environment": ["production"], "region": ["us"]})
    evidence({"environment": ["production"], "jurisdiction": ["cn"]})
    assert {x["asset_id"] for x in f.request(f.reader, "/v1/search",
             {"query": query, "knowledge_base_id": f.library})["hits"]} == {asset, direct["asset_id"]}
    unscoped = {"query": query, "knowledge_base_id": f.library}
    assert f.request(f.reader, "/v1/search", unscoped)["hits"] == f.request(
        f.reader, "/v1/search", {**unscoped, "applicability_labels": {}})["hits"]
    for labels in ({"region": []}, {"region": ["*"]}, {"Region": ["cn"]}):
        assert b"applicability_labels needs" in f.request(
            f.reader, "/v1/search", {**unscoped, "applicability_labels": labels}, status=422, raw=True
        )
    request = {"query": query, "applicability_labels": approved}
    assert f.request(f.owner, "/v1/search", request)["hits"][0]["asset_id"] == asset
    assert f.request(f.reader, "/v1/search", request)["hits"][0]["asset_id"] == asset
    assert f.request(f.foreign, "/v1/search", request)["hits"] == []
    f.request(f.foreign, "/v1/context", {"query": query, "knowledge_base_id": f.library,
              "applicability_labels": {"environment": ["production"], "region": ["cn"]}}, status=404)
    f.member("/v1/knowledge", {"asset_id": asset, "expected_version": 1, "title": "Direct replacement",
             "format": "text", "content": query}, status=409)
    f.member("/v1/assets/" + asset + "/restore", {"target_version": 1, "expected_version": 1,
             "reason": "Scope must be reviewed"}, status=409)
    omitted = {field: value for field, value in v2.items() if field != "applicability_labels"}
    for document in (omitted, {**omitted, "applicability_labels": None}):
        error = f.draft(document, asset, 1, status=422)
        assert "document.applicability_labels" in error["error"]["message"]
    evidence("production", asset, 1, {"environment": ["production", "staging"], "region": ["cn"]})

    second, digest1 = approve({**v2, "applicability_labels": {"environment": ["staging"], "region": ["cn"]}}, asset, 1)
    competitor, _ = approve({**v2, "applicability_labels": {"environment": ["production"], "region": ["cn"]}}, asset, 1)
    error = f.member(f"/v1/knowledge-reviews/{second}", {"expected_revision": 1, "document": omitted},
                     method="PUT", status=422)
    assert "document.applicability_labels" in error["error"]["message"]
    assert f.read(second)["approval_digest"] == digest1
    f.member(f"/v1/knowledge-reviews/{second}", {"expected_revision": 1, "document": v2}, method="PUT")
    f.job(f.submit(second, 2))
    updated = f.read(second)
    assert updated["approval_digest"] != digest1 and updated["revision"] == 2
    f.decide({"draft_id": second, "revision": 1, "approval_digest": digest1}, status=409)
    assert f.decide(updated)["state"] == "approved"
    evidence("production", asset, 1, {"environment": ["production", "staging"], "region": ["cn"]})
    evidence("test")
    assert f.job(f.publish(second, 2))["result"]["version"] == 2
    approved_prior = f.member(f"/v1/knowledge-reviews/{second}?revision=1")
    assert approved_prior["state"] == "superseded" and approved_prior["decision"] == "approved"
    assert approved_prior["approval_digest"] == digest1 and approved_prior["published_source_event_id"] is None
    assert approved_prior["document"]["applicability_labels"] == {"environment": ["staging"], "region": ["cn"]}
    f.publish(competitor, status=409)
    evidence("production")
    evidence("test", asset, 2, {"environment": ["test"], "region": ["cn"]})
    from mcp_smoke import Mcp
    client = Mcp(host.base, f.reader, host.forbidden)
    client.initialize("2025-11-25", "2025-11-25")
    selected = {"query": query, "knowledge_base_id": f.library, "applicability_labels": {"environment": ["test"], "region": ["cn"]}}
    for name, field in (("context_search", "hits"), ("context_resolve", "sources"), ("recall", "items")):
        items = client.tool(name, selected)[field]
        assert len(items) == 1 and items[0]["applicability_labels"] == {"environment": ["test"], "region": ["cn"]}
        filters = {"environment": ["staging", "test"], "region": ["cn", "us"]}
        scoped = client.tool(name, {**selected, "applicability_labels": filters})[field]
        assert scoped == items
        assert client.tool(name, {**selected, "applicability_labels": {"environment": ["test"], "region": ["us"]}})[field] == []
        assert client.tool(name, {**selected, "applicability_labels": {"environment": ["production"], "region": ["cn"]}})[field] == []
    assert f.request(f.reader, f"/v1/assets/{asset}?version=1")["applicability_labels"] == {"environment": ["production", "staging"], "region": ["cn"]}
    f.member("/v1/events/" + f.read(second)["published_source_event_id"], {}, method="DELETE")
    evidence("test")
    evidence("production")
    assert f.request(f.reader, f"/v1/assets/{asset}?version=1")["applicability_labels"] == {"environment": ["production", "staging"], "region": ["cn"]}
    f.request(f.reader, f"/v1/assets/{asset}?version=2", status=404)
    restored_target, _ = approve(v1)
    restored_receipt = f.publish(restored_target)
    restored_asset = restored_receipt["asset_id"]
    f.job(restored_receipt)
    unmarked, _ = approve({**v2, "applicability_labels": {}}, restored_asset, 1)
    f.job(f.publish(unmarked))
    restored = f.member("/v1/assets/" + restored_asset + "/restore", {
        "target_version": 1, "expected_version": 2, "reason": "Historical wording without carrying approval labels",
    })
    assert f.job(restored)["result"]["version"] == 3
    evidence("production")
    assert not f.request(f.reader, f"/v1/assets/{restored_asset}?version=3").get("applicability_labels")
    assert f.request(f.reader, f"/v1/assets/{restored_asset}?version=1")["applicability_labels"] == {"environment": ["production", "staging"], "region": ["cn"]}
    restart_draft, _ = approve(v2)
    persist = f.publish(restart_draft)
    f.job(persist)
    evidence("test", persist["asset_id"], 1, {"environment": ["test"], "region": ["cn"]})
    print("PASS: multidimensional applicability, exact revision, concurrent baseline, withdrawn and restored evidence", flush=True)
    return f.reader, f.library, query, persist["asset_id"]


def exercise_applicability_ranking(binary):
    from mcp_smoke import Host, Mcp, fixture_directory, isolated_env
    from private_archive_smoke import Peer, peer

    class RankingModel(Peer):
        def handle_call(self):
            assert self.path == "/v1/embeddings"
            text = self.read_json()["input"]
            vector = [0.6, 0.8, 0.0] if "lower similarity reviewed rule" in text else [1.0, 0.0, 0.0]
            self.reply(200, {"data": [{"embedding": vector}]})

    with fixture_directory("origence-environment-ranking-") as root, peer(RankingModel) as (_, model):
        env = isolated_env(str(root))
        local = "OC_ANYSEEK_URL" not in env
        env.update(OC_ENABLE_MODELS="true", OC_EMBEDDING_BASE_URL=model + "/v1",
                   OC_EMBEDDING_MODEL="review-ranking-fixture", OC_EMBEDDING_DIMENSION="3")
        with Host(binary, env, "", [], ("--local",) if local else ()) as host:
            fixture = ReviewFixture(host, (root / "deployment-admin.key").read_text().strip())
            query = "envrankingneedle"
            def publish(environment, content):
                draft = fixture.draft({"title": environment, "format": "text", "content": content,
                                       "applicability_labels": {"environment": [environment], "region": ["cn"]}})["draft_id"]
                fixture.job(fixture.submit(draft))
                assert fixture.decide(fixture.read(draft))["state"] == "approved"
                receipt = fixture.publish(draft)
                assert fixture.job(receipt)["result"]["version"] == 1
                return receipt["asset_id"]

            target = publish("production", f"{query} lower similarity reviewed rule.")
            staging = publish("staging", query)
            # An approved record may match the environment but miss the region.
            region_only_match = {"environment": ["production"], "region": ["us"]}
            other = fixture.draft({"title": "US rule", "format": "text", "content": query,
                                   "applicability_labels": region_only_match})["draft_id"]
            fixture.job(fixture.submit(other))
            fixture.decide(fixture.read(other))
            assert fixture.job(fixture.publish(other))["result"]["version"] == 1
            # There must be more higher-scoring ineligible candidates than
            # the native top-100, as well as a different reviewed environment.
            for n in range(100):
                receipt = fixture.member("/v1/knowledge", {"title": f"Unmarked {n}", "format": "text",
                                           "content": query, "knowledge_base_id": fixture.library})
                assert fixture.job(receipt)["outcome"] == "published"

            client = Mcp(host.base, fixture.reader, host.forbidden)
            client.initialize("2025-11-25", "2025-11-25")
            for mode in ("vector", "hybrid"):
                query_args = {"query": query, "mode": mode, "knowledge_base_id": fixture.library}
                unrestricted = client.tool("context_search", {**query_args, "limit": 100})
                assert unrestricted["effective_mode"] == mode
                assert len(unrestricted["hits"]) == 100
                assert target not in {hit["asset_id"] for hit in unrestricted["hits"]}
                for name, extra, field in (
                    ("context_search", {"limit": 1}, "hits"),
                    ("context_resolve", {"budget_tokens": 4096}, "sources"),
                    ("recall", {"routes": [{"route": "knowledge", "limit": 1}]}, "items"),
                ):
                    for environment, asset in (("production", target), ("staging", staging), ("test", None)):
                        result = client.tool(name, {**query_args, **extra, "applicability_labels": {"environment": [environment], "region": ["cn"]}})
                        assert result["effective_mode"] == mode
                        rows = result[field]
                        if asset is None:
                            assert rows == [], (mode, name, environment)
                            continue
                        item, = rows
                        proof = item.get("provenance", item)
                        assert proof["asset_id"] == asset
                        assert proof.get("asset_version", proof.get("version")) == 1
                        assert item["applicability_labels"] == {"environment": [environment], "region": ["cn"]}
                assert fixture.request(fixture.reader, "/v1/search", {
                    **query_args, "applicability_labels": {"environment": ["production"], "region": ["cn"]}, "limit": 1,
                })["hits"][0]["asset_id"] == target
            host.check_stderr()
    print("PASS: vector/hybrid applicability filtering precedes native top-100 and route top-1", flush=True)


def main():
    from mcp_smoke import Host, fixture_directory, isolated_env
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary",required=True)
    parser.add_argument("--browser",action="store_true")
    args=parser.parse_args()
    if not __debug__:
        parser.error("run without optimization so fixture assertions are enabled")
    with fixture_directory("origence-knowledge-review-") as root:
        env=isolated_env(str(root))
        local='OC_ANYSEEK_URL' not in env
        serve_args = ("--local",) if local else ()
        restart = None
        with Host(args.binary,env,"",[],serve_args) as host:
            admin=(root/'deployment-admin.key').read_text().strip()
            if args.browser:
                fixture = ReviewFixture(host,admin)
                # Existing unlabelled versions predate the administrator turning on mandatory review.
                handbook = dict(knowledge_base_id=fixture.library, title="夜班交接", format="markdown",
                                content="# 夜班交接\n\n- 交接前核对排班表。\n- 记录未完成事项。\n")
                earlier = fixture.member("/v1/knowledge", handbook)
                fixture.job(earlier)
                asset = earlier["asset_id"]
                fixture.job(fixture.member("/v1/knowledge", dict(handbook, asset_id=asset, expected_version=1,
                            format="text", content="交接完成后，在工单中记录值班人。")))
                payload = dict(upstream=host.base, data=str(root), owner=fixture.owner, reader=fixture.reader,
                               library=fixture.library, unlabelled=asset, original=handbook["content"])
                subprocess.run(["node", "ui/scripts/check-knowledge-review-browser.cjs"],
                    cwd=Path(__file__).resolve().parents[1], input=json.dumps(payload), text=True, check=True, timeout=120)
            else:
                exercise(host,admin,root)
                restart = exercise_applicability(host,admin)
            host.check_stderr()
        if restart:
            reader, library, query, asset = restart
            with Host(args.binary, env, reader, [reader], serve_args) as reopened:
                hits = reopened.request("/v1/search", {
                    "query": query, "knowledge_base_id": library, "applicability_labels": {"environment": ["test"], "region": ["cn"]},
                })["hits"]
                assert [(hit["asset_id"], hit["applicability_labels"]) for hit in hits] == [(asset, {"environment": ["test"], "region": ["cn"]})]
                reopened.check_stderr()
            print("PASS: scope evidence after reopening the same database", flush=True)
    if not args.browser:
        exercise_applicability_ranking(args.binary)
    print("PASS: real Chromium author/administrator/reader lifecycle" if args.browser else "PASS: real HTTP, MCP, client CLI and review lifecycle",flush=True)


if __name__=='__main__':
    main()
