"""Run the real console promotion UI against a fresh Origence and local model stub."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
import uuid

from mcp_smoke import Host, isolated_env
from private_archive_smoke import Peer, peer


TEXT = "promotionbrowserneedle"


class LocalModel(Peer):
    def handle_call(self):
        assert self.path == "/v1/chat/completions"
        request = self.read_json()
        if request["messages"][0]["content"].startswith("Compose a knowledge draft"):
            assert json.loads(request["messages"][1]["content"]) == {"sources": [TEXT]}
            content = json.dumps({"title": "合成草稿", "markdown": TEXT})
        elif request.get("response_format") == {"type": "json_object"}:
            content = json.dumps({"entities": [], "relations": []})
        else:
            content = "Synthetic knowledge summary"
        self.reply(200, {"choices": [{"message": {"content": content}}]})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True)
    args = parser.parse_args()
    repo = Path(__file__).resolve().parents[1]
    with tempfile.TemporaryDirectory(prefix="origence-promotion-browser-") as directory, peer(LocalModel) as (_, url):
        env = isolated_env(directory)
        env.update(OC_ENABLE_MODELS="true", OC_EXTRACTION_MODEL="promotion-fixture", OC_EXTRACTION_BASE_URL=url + "/v1")
        remote = "OC_ANYSEEK_URL" in env
        with Host(str(Path(args.binary).resolve()), env, "", [], () if remote else ("--local",)) as host:
            host.token = (Path(directory) / "deployment-admin.key").read_text().strip()
            host.forbidden.append(host.token)
            scope, other = str(uuid.uuid4()), str(uuid.uuid4())
            admin = "/admin/deployment/workspaces"
            owner = host.request(f"{admin}/{scope}", {"name": "晋升工作区"}, method="PUT")["key"]["token"]
            host.request(f"{admin}/{other}", {"name": "其他合成空间"}, method="PUT")
            reader = host.request(f"{admin}/{scope}/keys", {})["token"]
            host.forbidden.extend([owner, reader])
            host.token = owner
            library = host.request("/v1/knowledge-bases", {"name": "发布手册"})["knowledge_base_id"]
            host.request("/v1/knowledge-bases", {"name": "其他手册"})
            asset = host.publish(TEXT)
            payload = dict(upstream=host.base, data=directory, owner=owner, reader=reader,
                           library=library, asset=asset, text=TEXT)
            subprocess.run(
                ["node", "ui/scripts/check-memory-promotion-browser.cjs"],
                cwd=repo, input=json.dumps(payload), text=True, env=os.environ.copy(),
                check=True, timeout=100,
            )
        print(f"PASS: real Chromium promotion through {'standalone' if remote else 'embedded'} AnySeek")


if __name__ == "__main__":
    main()
