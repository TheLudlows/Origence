# 会话归档、反馈与 Improve

**简体中文** · [English](session-host-contract.md)

## 通过既有 HTTP 显式归档 → 反馈 → Improve

MCP 使用 `context_turn_archive` 和 `context_turn_get`。以下 HTTP 请求使用同一逻辑 Key 完成私有归档与授权反馈。

在已授权、可销毁的宿主上运行合成示例，将 `OC_SERVER_URL` 与 `OC_API_KEY` 设置在环境中。给 `OC_EXAMPLE_TURN_ID` 设置一个新 UUID，重试时保留。示例显式归档所示合成问答及反馈。只在明确请求 Improve 时设置 `OC_EXAMPLE_IMPROVE=1`，此时需配置抽取模型。模型关闭时 Improve 返回 503。

```sh
export OC_SERVER_URL=http://127.0.0.1:8080
export OC_EXAMPLE_TURN_ID=33333333-3333-4333-8333-333333333333
# OC_API_KEY is supplied securely by your environment, not pasted into this file.
python3 - <<'PY'
import json, os, urllib.request, urllib.error, uuid
base = os.environ['OC_SERVER_URL'].rstrip('/')
turn = uuid.UUID(os.environ['OC_EXAMPLE_TURN_ID'])
def call(path, body=None, key=None):
    headers = {'Authorization': 'Bearer ' + os.environ['OC_API_KEY']}
    if body is not None:
        headers['Content-Type'] = 'application/json'
    if key:
        headers['Idempotency-Key'] = key
    req = urllib.request.Request(base + path, headers=headers,
        data=None if body is None else json.dumps(body).encode())
    # No redirects: never forward the credential to another origin.
    class NoRedirect(urllib.request.HTTPRedirectHandler):
        def redirect_request(self, *args, **kwargs):
            return None
    try:
        with urllib.request.build_opener(NoRedirect).open(req, timeout=60) as r:
            return json.load(r)
    except urllib.error.HTTPError as error:
        raise SystemExit(f'HTTP {error.code}; no success claimed; read back or retry identical IDs') from None
session = call('/v1/session')['session_id']
path = f'/v1/sessions/{session}/turns'
call(path, {'turn_id': str(turn), 'question': 'Synthetic example question',
    'answer': 'Synthetic example answer', 'used_evidence': []}, f'example-turn-{turn}')
feedback_id = str(uuid.uuid5(turn, 'feedback'))
feedback_path = f'{path}/{turn}/feedback'
call(feedback_path, {'feedback_id': feedback_id, 'target': {'type': 'turn'},
    'rating': 'helpful', 'comment': 'Synthetic explicit feedback'}, f'example-feedback-{turn}')
print('Archived turn and feedback readback:', call(feedback_path))
if os.environ.get('OC_EXAMPLE_IMPROVE') == '1':
    improve_id = str(uuid.uuid5(turn, 'improve'))
    print('Retain acceptance:', call('/v1/memories/retain',
        {'experience': {'session_id': session, 'improve': {
            'improve_id': improve_id, 'conditions': ['synthetic example only'],
            'max_feedback': 1}}}, f'example-improve-{turn}'))
    print('Improve status:', call(f'/v1/improvements/{improve_id}'))
PY
```

用同一 `/v1/session` 查找 MCP 归档轮次的会话，用已有 `turn_id` 提交反馈，避免以不同内容再次归档。对归档证据评价时，使用服务端分配的 `evidence_ref_id` 和 `target.type="evidence"`。重试保留 ID 和完整负载，修改返回冲突。Retain 受理后，可通过 Improve 状态和现有任务接口跟踪发布。来源撤回和当前所有权约束所有读取和重放。
