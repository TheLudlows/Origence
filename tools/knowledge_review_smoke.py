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
            return json.load(error)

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

    def draft(self, document, asset=None, expected=None, library=None, key=None):
        return self.member("/v1/knowledge-reviews", {"knowledge_base_id":library or self.library,
            "asset_id":asset,"expected_version":expected,"document":document},key=key)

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
        hits=reader.tool("context_search",query)['hits']
        assert len(hits)==1 and hits[0]['version']==1 and '100' in hits[0]['content']
        observed = time.monotonic()
        print(f"review {format}: approve→first observed search {(observed-approved_at)*1000:.0f} ms; "
              f"publish→first observed search {(observed-now)*1000:.0f} ms", flush=True)
        file_id=f.read(id)['published_file_id']
        if format!='text': assert f.request(f.reader,f"/v1/files/{file_id}",raw=True)==raw
        f.member(f"/v1/assets/{asset}/restore",{"target_version":1,"expected_version":1,"reason":"fixture"},status=409)
        current, _=f.document(format,80,marker)
        update=f.draft(current,asset,1)['draft_id']
        f.job(f.submit(update))
        waiting=f.read(update)
        assert waiting['evidence']['diff']['baseline']['version']==1
        assert any('100' in x['quote'] for x in waiting['evidence']['diff']['removed'])
        assert any('80' in x['quote'] for x in waiting['evidence']['diff']['added'])
        if format=='text':
            assert f.decide(waiting,approve=False)['state']=='rejected'
            f.publish(update,status=409)
            f.member(f"/v1/knowledge-reviews/{update}",{"expected_revision":1,"document":current},method="PUT")
            f.decide(waiting,status=409)
            f.job(f.submit(update,2))
            waiting=f.read(update)
        assert f.decide(waiting)['state']=='approved'
        assert reader.tool("context_search",query)['hits'][0]['version']==1
        result=f.publish(update,waiting['revision'])
        assert f.job(result)['result']['version']==2
        assert [x['version'] for x in reader.tool("context_search",query)['hits']]==[2]
        bundle=reader.tool("context_bundle",{**query,"routes":[{"route":"knowledge"}]})
        assert '80 units' in bundle['rendered_context'] and '100 units' not in bundle['rendered_context']
        old=reader.tool("context_get",{"asset_id":asset,"version":1})
        assert '100 units' in old['content']
        now=time.monotonic()
        f.member('/v1/events/'+f.read(update)['published_source_event_id'],{},method="DELETE")
        assert reader.tool("context_search",query)['hits']==[]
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
    attachment=f.member('/v1/knowledge-review-files?name=broken.pdf&format=pdf',b'%PDF-1.4 invalid fixture')
    broken=f.draft({'title':'Broken PDF','format':'pdf','attachment_id':attachment['attachment_id']})['draft_id']
    failed=f.job(f.submit(broken),state='failed')
    assert failed['error_code']=='INVALID_ARGUMENT' and f.read(broken)['approval_digest'] is None
    f.publish(broken,status=409)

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


def main():
    from mcp_smoke import Host, fixture_directory, isolated_env
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary",required=True)
    parser.add_argument("--browser",action="store_true")
    args=parser.parse_args()
    with fixture_directory("origence-knowledge-review-") as root:
        env=isolated_env(str(root))
        local='OC_ANYSEEK_URL' not in env
        with Host(args.binary,env,"",[],('--local',) if local else ()) as host:
            admin=(root/'deployment-admin.key').read_text().strip()
            if args.browser:
                fixture = ReviewFixture(host,admin)
                payload = dict(upstream=host.base, data=str(root), owner=fixture.owner, reader=fixture.reader, library=fixture.library)
                subprocess.run(["node", "ui/scripts/check-knowledge-review-browser.cjs"],
                    cwd=Path(__file__).resolve().parents[1], input=json.dumps(payload), text=True, check=True, timeout=120)
            else:
                exercise(host,admin,root)
            host.check_stderr()
    print("PASS: real Chromium author/administrator/reader lifecycle" if args.browser else "PASS: real HTTP, MCP, client CLI and review lifecycle",flush=True)


if __name__=='__main__':
    main()
