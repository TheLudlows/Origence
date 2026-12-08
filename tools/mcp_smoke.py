"""Black-box Streamable HTTP MCP regression against a built Origence binary.

Run: python3 tools/mcp_smoke.py --binary target/debug/origence

Runs the actual HTTP host with temporary data, scoped keys and no models.
"""
import argparse
from contextlib import contextmanager
from anyseek_fixture_env import configure_fixture
from native_fixture import admin_env, workspace as seed_workspace
from knowledge_review_smoke import exercise as exercise_knowledge_review
import json
import os
from pathlib import Path
import queue
import subprocess
import tempfile
import threading
import time
import urllib.error
import urllib.request
import uuid


TIMEOUT = 30
STARTUP_TIMEOUT = 120
MAX_BYTES = 8 * 1024 * 1024
QUERY = "MCPWIREPOLICY"
OLD_CONTENT = QUERY + " requires one approval. Café 审批."
CONTENT = QUERY + " requires two approvals. Café 审批."
BAD_INPUT = "MCP_UNTRUSTED_INPUT_MUST_NOT_LEAK"
PROTOCOLS = (
    ("2025-03-26", "2025-03-26"),
    ("2025-06-18", "2025-06-18"),
    ("2025-11-25", "2025-11-25"),
    ("2099-01-01", "2025-11-25"),
)
TOOL_FIELDS = {
    "context_search": {
        "query": "string", "mode": "string", "limit": "integer",
        "allow_partial": "boolean", "components": "object",
        "memory_identity": "object", "knowledge_base_id": "string", "applicability_labels": "object",
    },
    "context_resolve": {
        "query": "string", "mode": "string", "budget_tokens": "integer",
        "one_hop_graph": "boolean",
        "allow_partial": "boolean", "components": "object",
        "memory_identity": "object", "knowledge_base_id": "string", "applicability_labels": "object",
    },
    "context_bundle": {
        "query": "string", "mode": "string", "allow_partial": "boolean",
        "one_hop_graph": "boolean",
        "budget": "integer", "routes": "array", "memory_identity": "object",
        "as_of_ms": "integer",
        "applicability_context": "array", "session_id": "string",
        "exclude_session_id": "string", "knowledge_base_id": "string", "applicability_labels": "object",
    },
    "context_get": {"asset_id": "string", "version": "integer", "scope": "string"},
    "context_memory_retain": {
        "content": "string", "experience": None, "archive_candidate": "object",
        "idempotency_key": "string",
    },
    "context_memory_recall": {
        "query": "string", "identity": "object", "version": "integer", "as_of_ms": "integer",
        "limit": "integer", "applicability_context": "array",
    },
    "context_private_memory_save": {
        "identity": "object", "content": "string",
        "expected_version": "integer", "idempotency_key": "string",
    },
    "context_private_memory_recall": {"query": "string", "limit": "integer"},
    "context_session": {},
    "context_turn_get": {"turn_id": "string", "include_memory_status": "boolean"},
    "context_turn_archive": {"turn": "object"},
    "context_skill_discover": {"query": "string", "limit": "integer"},
}


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def sanitized(value, forbidden):
    text = value if isinstance(value, str) else json.dumps(value, ensure_ascii=False)
    for secret in forbidden:
        require(not secret or secret not in text, "response/log leaked a token, path, or source/input text")
    for marker in ("SELECT ", "INSERT INTO ", "UPDATE oc_", "panicked at", "stack backtrace:"):
        require(marker not in text, "response/log exposed an internal diagnostic")


def isolated_env(directory):
    env = {key: value for key, value in os.environ.items()
           if not key.upper().startswith("OC_")
           and key.upper() not in {"HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY"}}
    env.update(OC_ENABLE_MODELS="false", OC_DATA_DIR=directory, RUST_LOG="warn",
               NO_PROXY="127.0.0.1,localhost,::1", no_proxy="127.0.0.1,localhost,::1")
    configure_fixture(env)
    return env


@contextmanager
def fixture_directory(prefix):
    root = tempfile.gettempdir()
    cleanup_root = root
    if os.name == "nt" and not root.startswith("\\\\?\\"):
        # Normal paths for the host and vendor clients, long paths for cleanup.
        cleanup_root = "\\\\?\\UNC\\" + root[2:] if root.startswith("\\\\") else "\\\\?\\" + root
    with tempfile.TemporaryDirectory(prefix=prefix, dir=cleanup_root) as directory:
        yield Path(root) / Path(directory).name


class Child:
    """Drain bounded stdout lines on a thread (also works with Windows pipes)."""

    def __init__(self, command, env, forbidden):
        self.forbidden = forbidden
        self.stderr = tempfile.TemporaryFile()
        self.lines = queue.Queue(maxsize=16)
        self.reader_error = None
        try:
            self.process = subprocess.Popen(command, env=env, cwd=env["OC_DATA_DIR"],
                                            stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                            stderr=self.stderr)
        except BaseException:
            self.stderr.close()
            raise
        self.reader = threading.Thread(target=self._read, daemon=True)
        self.reader.start()

    def _read(self):
        try:
            while True:
                line = self.process.stdout.readline(MAX_BYTES + 1)
                if len(line) > MAX_BYTES:
                    raise RuntimeError("child stdout line exceeded size limit")
                self.lines.put_nowait(line)
                if not line:
                    return
        except BaseException:
            self.reader_error = "child stdout exceeded its limits or could not be read"

    def receive(self, timeout=TIMEOUT):
        require(self.reader_error is None, self.reader_error)
        try:
            line = self.lines.get(timeout=timeout)
        except queue.Empty:
            raise RuntimeError("child stdout response timed out") from None
        require(self.reader_error is None, self.reader_error)
        require(bool(line), "child exited before the expected response")
        require(line.endswith(b"\n"), "stdio message was not newline terminated")
        try:
            value = json.loads(line)
        except (ValueError, UnicodeError):
            raise RuntimeError("child wrote non-JSON output to stdout") from None
        require(isinstance(value, dict), "child stdout was not a JSON object")
        return value

    def check_stderr(self):
        self.stderr.seek(0)
        log = self.stderr.read(MAX_BYTES + 1)
        require(len(log) <= MAX_BYTES, "child stderr exceeded size limit")
        text = log.decode("utf-8", errors="replace")
        sanitized(text, self.forbidden)
        return text

    def close(self):
        if self.process.poll() is None:
            self.process.terminate()
            try:
                self.process.wait(timeout=TIMEOUT)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait(timeout=TIMEOUT)
        self.reader.join(timeout=TIMEOUT)
        self.process.stdin.close()
        self.process.stdout.close()
        self.stderr.close()

    def __enter__(self):
        return self

    def __exit__(self, kind, value, traceback):
        self.close()


class Mcp:
    def __init__(self, base, token, forbidden):
        self.url = base + "/mcp"
        self.token = token
        self.forbidden = forbidden
        self.next_id = 0
        self.protocol = "2025-11-25"
        self.opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))

    def send(self, message, *, expected_status=200):
        headers = {
            "Accept": "application/json, text/event-stream",
            "Content-Type": "application/json",
        }
        if message["method"] != "initialize":
            headers["MCP-Protocol-Version"] = self.protocol
        if self.token:
            headers["Authorization"] = "Bearer " + self.token
        request = urllib.request.Request(self.url, data=json.dumps(message).encode(), headers=headers)
        try:
            response = self.opener.open(request, timeout=TIMEOUT)
        except urllib.error.HTTPError as error:
            response = error
        with response:
            require(response.status == expected_status, f"Unexpected MCP HTTP status {response.status}")
            body = response.read(MAX_BYTES + 1)
            require(len(body) <= MAX_BYTES, "MCP response exceeded size limit")
            require("Mcp-Session-Id" not in response.headers, "MCP must be stateless")
            if expected_status == 401:
                require(response.headers.get("WWW-Authenticate") == "Bearer", "missing bearer challenge")
                sanitized(body.decode("utf-8"), self.forbidden)
                return None
            if expected_status == 202:
                require(not body, "MCP notification returned a body")
                return None
            require(response.headers.get_content_type() == "application/json", "expected a JSON response")
            return json.loads(body)

    def request(self, method, params=None):
        self.next_id += 1
        message = {"jsonrpc": "2.0", "id": self.next_id, "method": method}
        if params is not None:
            message["params"] = params
        response = self.send(message)
        require(response.get("jsonrpc") == "2.0", "invalid JSON-RPC version")
        require(response.get("id") == self.next_id, "JSON-RPC response ID mismatch")
        require(("result" in response) != ("error" in response), "invalid JSON-RPC response envelope")
        return response

    def success(self, method, params=None):
        response = self.request(method, params)
        require("result" in response, method + " unexpectedly returned a JSON-RPC error")
        return response["result"]

    def initialize(self, requested, expected):
        info = self.success("initialize", {
            "protocolVersion": requested, "capabilities": {},
            "clientInfo": {"name": "origence-mcp-smoke", "version": "1"},
        })
        require(info.get("protocolVersion") == expected, "MCP protocol negotiation changed")
        require(set(info.get("capabilities", {})) == {"tools"}, "MCP advertised unexpected capabilities")
        require(bool(info.get("serverInfo", {}).get("name")), "missing MCP server identity")
        require("untrusted evidence" in info.get("instructions", ""), "missing untrusted-evidence instruction")
        self.protocol = expected
        self.send({"jsonrpc": "2.0", "method": "notifications/initialized"}, expected_status=202)
        require(self.success("ping") == {}, "MCP ping did not return an empty result")

    def tool(self, name, arguments):
        result = self.success("tools/call", {"name": name, "arguments": arguments})
        require(result.get("isError", False) is False, name + " returned an error result")
        require(result.get("structuredContent") is None, name + " unexpectedly added structured output")
        content = result.get("content", [])
        require(len(content) == 1 and content[0].get("type") == "text",
                name + " must return one JSON text content block")
        try:
            value = json.loads(content[0]["text"])
        except (KeyError, ValueError, TypeError):
            raise RuntimeError(name + " returned invalid JSON text") from None
        require(isinstance(value, dict), name + " result must be a JSON object")
        return value

    def error(self, name, arguments, code, message):
        response = self.request("tools/call", {"name": name, "arguments": arguments})
        sanitized(response, self.forbidden)
        require("error" in response, name + " unexpectedly succeeded")
        error = response["error"]
        require(error.get("code") == code and error.get("message") == message,
                name + " changed its sanitized JSON-RPC error contract")
        require(error.get("data") is None, "MCP error exposed unexpected diagnostic data")

    def invalid_arguments(self, name, arguments, message=None):
        response = self.request("tools/call", {"name": name, "arguments": arguments})
        sanitized(response, self.forbidden)
        error = response.get("error", {})
        require(error.get("code") == -32602 and bool(error.get("message")),
                name + " failed to reject malformed arguments as invalid params")
        require(error.get("message", "").startswith("failed to deserialize parameters: "),
                "argument error changed its parameter-decoding prefix")
        if message is not None:
            require(error["message"] == message, "argument error changed its exact message")
        require(error.get("data") is None, "argument error exposed diagnostic data")


    def unauthorized(self, method, params):
        message = {"jsonrpc": "2.0", "id": 1, "method": method, "params": params}
        self.send(message, expected_status=401)


def resolve_ref(root, node):
    if "$ref" in node:
        path = node["$ref"]
        require(path.startswith("#/"), "schema has a nonlocal reference")
        target = root
        for part in path[2:].split("/"):
            target = target[part.replace("~1", "/").replace("~0", "~")]
        return resolve_ref(root, target)
    return node


def dereference(root, node):
    node = resolve_ref(root, node)
    choices = node.get("anyOf", node.get("oneOf"))
    if choices:
        values = [choice for choice in choices if choice.get("type") != "null"]
        require(len(values) == 1, "schema changed nullable input shape")
        return dereference(root, values[0])
    return node


def nullable(root, node):
    node = resolve_ref(root, node)
    kind = node.get("type")
    if kind == "null" or isinstance(kind, list) and "null" in kind:
        return True
    return any(nullable(root, part) for part in node.get("anyOf", node.get("oneOf", [])))


def schema_type(root, node, expected):
    node = dereference(root, node)
    actual = node.get("type")
    require(actual == expected or actual == [expected, "null"] or actual == ["null", expected],
            "MCP input schema type changed")
    return node


def schema_object(root, node, fields, required, closed=True):
    node = schema_type(root, node, "object")
    require(set(node.get("properties", {})) == set(fields), "MCP input schema fields changed")
    require(set(node.get("required", [])) == set(required), "MCP input required fields changed")
    if closed:
        require(node.get("additionalProperties") is False, "MCP schema no longer rejects unknown fields")
    for name, expected in fields.items():
        if expected is not None:
            schema_type(root, node["properties"][name], expected)
    return node.get("properties", {})


def schema_variants(root, node):
    node = resolve_ref(root, node)
    choices = node.get("anyOf", node.get("oneOf"))
    if choices:
        return [variant for choice in choices for variant in schema_variants(root, choice)]
    return [] if node.get("type") == "null" else [node]


def experience_schema(root, node):
    variants = schema_variants(root, node)
    require(len(variants) == 2, "expected direct and feedback experience schemas")
    direct, feedback = sorted(variants, key=lambda item: "basis" not in item.get("properties", {}))
    experience = schema_object(root, feedback, {"session_id": "string", "improve": "object"},
                               ["session_id", "improve"])
    improve = schema_object(root, experience["improve"],
                            {"improve_id": "string", "conditions": "array", "max_feedback": "integer"},
                            ["improve_id", "conditions"])
    schema_type(root, improve["conditions"]["items"], "string")
    require(improve["max_feedback"].get("default") == 32, "feedback limit default changed")
    direct_fields = {"statement": "string", "why": "string", "conditions": "array", "basis": None}
    statement = schema_object(root, direct, direct_fields, direct_fields)
    schema_type(root, statement["conditions"]["items"], "string")
    bases = schema_variants(root, statement["basis"])
    require(len(bases) == 2, "expected document and human-confirmation bases")
    basis_fields = {
        "asset_version": {"kind": "string", "asset_id": "string", "version": "integer",
                          "content_sha256": "string"},
        "human_confirmation": {"kind": "string"},
    }
    for basis in bases:
        tag = basis.get("properties", {}).get("kind", {}).get("const")
        require(tag in basis_fields, "unexpected direct experience basis")
        fields = basis_fields.pop(tag)
        schema_object(root, basis, fields, fields)


def memory_identity_schema(root, node):
    identity = schema_object(root, node,
                             {"subject": "object", "predicate": "string", "context": "object"},
                             ["subject", "predicate"])
    subject = schema_object(root, identity["subject"],
                            {"kind": "string", "stable_id": "string"}, ["kind", "stable_id"])
    require(set(dereference(root, subject["kind"])["enum"]) ==
            {"user", "agent", "project", "service", "team"}, "identity subject kinds changed")
    schema_type(root, identity["context"]["additionalProperties"], "string")


def check_tools(mcp):
    result = mcp.success("tools/list", {})
    require(result.get("nextCursor") is None, "unexpected MCP tool pagination")
    tools = result.get("tools", [])
    require(len(tools) == len(TOOL_FIELDS) and {tool.get("name") for tool in tools} == set(TOOL_FIELDS),
            "MCP exposed unexpected tool names")
    schemas = {}
    for tool in tools:
        name = tool["name"]
        require(bool(tool.get("description")), "MCP tool description missing")
        require(tool.get("outputSchema") is None, "MCP unexpectedly advertised structured output")
        root = tool["inputSchema"]
        schemas[name] = root
        required = {
            "context_get": ["asset_id"], "context_session": [],
            "context_memory_retain": ["idempotency_key"],
            "context_memory_recall": [],
            "context_private_memory_save": ["identity", "content", "expected_version", "idempotency_key"],
            "context_turn_get": ["turn_id"], "context_turn_archive": ["turn"],
        }.get(name, ["query"])
        properties = schema_object(root, root, TOOL_FIELDS[name], required,
                                   closed=name != "context_get")
        if name == "context_private_memory_save":
            memory_identity_schema(root, properties["identity"])
            continue
        if name == "context_private_memory_recall":
            require(nullable(root, properties["limit"]), "private recall limit must be optional")
            continue
        if name == "context_session":
            continue
        if name == "context_turn_get":
            require(properties["include_memory_status"].get("default") is False,
                    "archive memory status must be explicitly requested")
            continue
        if name == "context_turn_archive":
            fields = {"turn_id": "string", "question": "string", "answer": "string", "used_evidence": "array"}
            turn = schema_object(root, properties["turn"],
                                 {**fields, "evidence_use": "string", "client_thread": "object"}, fields)
            require(set(dereference(root, turn["evidence_use"]).get("enum", [])) == {"reported", "unknown"},
                    "archive evidence use states changed")
            require(nullable(root, turn["client_thread"]), "archive client thread no longer accepts null")
            thread = schema_object(root, turn["client_thread"], {"client": "string", "thread_id": "string"},
                                   ["client", "thread_id"])
            require(set(dereference(root, thread["client"]).get("enum", [])) == {"codex", "claude_code"},
                    "archive client types changed")
            continue
        if name == "context_get":
            require(nullable(root, properties["version"]), "get version no longer accepts null")
            require(nullable(root, properties["scope"]), "get scope no longer accepts null")
            continue
        if name == "context_skill_discover":
            require(tool.get("annotations", {}).get("readOnlyHint") is True,
                    "Skill discovery must be advertised as read-only")
            require(nullable(root, properties["limit"]), "Skill discovery limit must be optional")
            continue
        if name == "context_memory_retain":
            require(all(nullable(root, properties[field]) for field in ("content", "experience", "archive_candidate")),
                    "long-term retain source alternatives no longer accept null")
            experience_schema(root, properties["experience"])
            schema_object(root, properties["archive_candidate"],
                          {"job_id": "string", "candidate_id": "string"},
                          ["job_id", "candidate_id"])
            continue
        if name == "context_memory_recall":
            require(all(nullable(root, properties[field])
                        for field in ("query", "identity", "version", "as_of_ms", "limit")),
                    "long-term recall optional fields no longer accept null")
            schema_type(root, properties["applicability_context"]["items"], "string")
            memory_identity_schema(root, properties["identity"])
            continue
        require(nullable(root, properties["memory_identity"]), "memory identity no longer accepts null")
        require(nullable(root, properties["knowledge_base_id"]), "knowledge base filter no longer accepts null")
        labels = schema_type(root, properties["applicability_labels"], "object")
        require(not nullable(root, properties["applicability_labels"]),
                "applicability labels must be an object when supplied")
        values = schema_type(root, labels["additionalProperties"], "array")
        schema_type(root, values["items"], "string")
        require(properties["mode"].get("default") == "keyword", "retrieval default mode changed")
        require(properties["allow_partial"].get("default") is False, "partial retrieval default changed")
        memory_identity_schema(root, properties["memory_identity"])
        if name in ("context_search", "context_resolve"):
            components = schema_object(root, properties["components"],
                                       {"summaries": "boolean", "graph": "boolean"}, [])
            require(all(value.get("default") is True for value in components.values()),
                    "retrieval component defaults changed")
            field, default = ("limit", 10) if name == "context_search" else ("budget_tokens", 2000)
            require(properties[field].get("default") == default, "retrieval budget default changed")
        else:
            require(all(nullable(root, properties[field]) for field in ("session_id", "exclude_session_id")),
                    "bundle session filters no longer accept null")
            require(properties["budget"].get("default") == 4000, "bundle byte budget default changed")
            routes = schema_object(root, properties["routes"]["items"],
                                   {"route": "string", "limit": "integer", "max_bytes": "integer"},
                                   ["route"])
            require(set(dereference(root, routes["route"])["enum"]) ==
                    {"memory", "knowledge", "learning", "session"}, "bundle route enum changed")
            require(routes["limit"].get("default") == 20 and routes["max_bytes"].get("default") == 4000,
                    "bundle per-route defaults changed")
            require(properties["routes"].get("default") == [
                {"route": route, "limit": 20, "max_bytes": 4000}
                for route in ("memory", "knowledge", "learning")], "default bundle routes changed")
            schema_type(root, properties["applicability_context"]["items"], "string")
    return schemas


def exercise(mcp, asset_id, workspace_id):
    hits = mcp.tool("context_search", {"query": QUERY})
    require(mcp.tool("context_search", {"query": QUERY, "applicability_labels": {}})["hits"] == hits["hits"],
            "an empty applicability filter changed ordinary retrieval")
    require(hits["effective_mode"] == "keyword" and len(hits["hits"]) == 1,
            "keyword MCP search did not find exactly the seeded memory")
    hit = hits["hits"][0]
    require(hit["asset_id"] == asset_id and hit["version"] == 2 and hit["content"] == CONTENT,
            "MCP search returned wrong asset/version/content")
    for field in ("chunk_id", "source_event_id", "locator"):
        require(bool(hit.get(field)), "MCP search lost citation provenance")
    resolved = mcp.tool("context_resolve", {"query": QUERY, "budget_tokens": 4000})
    require(CONTENT in resolved["rendered_context"] and len(resolved["sources"]) == 1,
            "MCP resolve lost content or citation")
    require(resolved["sources"][0]["asset_id"] == asset_id, "MCP resolve cited the wrong asset")
    require(resolved["count"] == len(resolved["rendered_context"].encode("utf-8")) <= 4000,
            "MCP resolve byte budget changed")
    bundle = mcp.tool("context_bundle", {"query": QUERY, "budget": 4000})
    require(bundle["workspace_id"] == workspace_id and CONTENT in bundle["rendered_context"],
            "MCP bundle lost workspace scope or content")
    require(len(bundle["items"]) == 1 and bundle["items"][0]["route"] == "memory",
            "MCP bundle returned wrong evidence routes")
    require(bundle["items"][0]["provenance"]["asset_id"] == asset_id,
            "MCP bundle cited the wrong asset")
    require(bundle["used_bytes"] == len(bundle["rendered_context"].encode("utf-8")) <= 4000,
            "MCP bundle byte budget changed")
    current = mcp.tool("context_get", {"asset_id": asset_id})
    history = mcp.tool("context_get", {"asset_id": asset_id, "version": 1})
    require(current["version"] == 2 and current["content"] == CONTENT,
            "MCP get did not return the current version")
    require(history["version"] == 1 and history["content"] == OLD_CONTENT,
            "MCP get did not preserve historical version")
    require(mcp.tool("context_get", {"asset_id": asset_id, "scope": "workspace"}) == current,
            "MCP get's explicit workspace scope changed the default lookup")
    empty = mcp.tool("context_search", {"query": "MCPDEFINITELYABSENT"})
    require(empty["hits"] == [], "missing query unexpectedly produced search hits")
    long_term = mcp.tool("context_memory_recall", {"query": QUERY})
    require(len(long_term["memories"]) == 1 and
            long_term["fact_scan_exhausted"] is False and
            long_term["authored_scan_exhausted"] is False,
            "unified recall did not return the saved memory")
    memory = long_term["memories"][0]
    require(memory["kind"] == "evidence" and memory["memory_id"] == asset_id and
            memory["version"] == 2 and memory["content"] == CONTENT and
            memory["citation"]["chunk_id"] == hit["chunk_id"],
            "unified recall lost the current memory or its citation")
    mcp.error("context_get", {"asset_id": BAD_INPUT}, -32602, "asset_id must be a UUID")
    mcp.error("context_get", {"asset_id": str(uuid.uuid4())}, -32600,
              "NOT_FOUND: resource not found")
    mcp.error("context_get", {"asset_id": asset_id, "scope": "global"}, -32600,
              "NOT_FOUND: resource not found")
    mcp.error("context_get", {"asset_id": asset_id, "scope": BAD_INPUT}, -32602,
              "scope must be workspace or global")
    mcp.error("context_search", {"query": QUERY, "mode": BAD_INPUT}, -32600,
              "INVALID_ARGUMENT: query, mode or limit invalid")
    mcp.error("context_resolve", {"query": QUERY, "budget_tokens": 32001}, -32600,
              "INVALID_ARGUMENT: budget_tokens must be <=32000")
    mcp.error("context_bundle", {"query": QUERY, "mode": BAD_INPUT}, -32600,
              "INVALID_ARGUMENT: mode or budget invalid")
    mcp.error("context_memory_retain", {"idempotency_key": "missing-source"}, -32600,
              "INVALID_ARGUMENT: submit exactly one of content, experience or archive_candidate")
    # Exercise SDK parameter decoding as well as application-domain errors.
    mcp.invalid_arguments("context_search", {}, "failed to deserialize parameters: missing field `query`")
    mcp.error("context_missing", {}, -32602, "tool not found")
    mcp.invalid_arguments("context_search", {"query": QUERY, "unknown_flag": False})
    mcp.invalid_arguments("context_search", {"query": QUERY, "applicability_labels": {"region": []}})
    mcp.invalid_arguments("context_resolve", {"query": 42})
    mcp.invalid_arguments("context_bundle", {"query": QUERY, "budget": "wrong-type"})
    mcp.invalid_arguments("context_get", {"asset_id": asset_id, "version": "wrong-type"})
    # The same live connection must remain usable after errors.
    require(mcp.tool("context_get", {"asset_id": asset_id})["content"] == CONTENT,
            "MCP session failed to recover after invalid tool calls")


def exercise_knowledge_bases(host, mcp, other, memory_id):
    libraries = {}
    for label in ("operations", "engineering"):
        base_id = host.request("/v1/knowledge-bases", {"name": label})["knowledge_base_id"]
        content = f"{QUERY} is documented in the {label} handbook."
        host.forbidden.append(content)
        accepted = host.request("/v1/knowledge", {
            "title": "MCP policy", "content": content, "format": "text", "knowledge_base_id": base_id,
        })
        libraries[base_id] = (host.wait_for_publication(accepted), content)

    for base_id, (asset_id, content) in libraries.items():
        query = {"query": QUERY, "knowledge_base_id": base_id}
        hits = mcp.tool("context_search", query)["hits"]
        require([hit["asset_id"] for hit in hits] == [asset_id],
                "MCP search returned assets outside the selected base or missed its document")
        resolved = mcp.tool("context_resolve", query)
        require(content in resolved["rendered_context"] and
                [ref["asset_id"] for ref in resolved["sources"]] == [asset_id],
                "MCP resolve did not restrict its content and citations to the selected base")
        bundle = mcp.tool("context_bundle", query)
        items = [(item["route"], item["provenance"]["asset_id"]) for item in bundle["items"]]
        require(content in bundle["rendered_context"] and len(items) == 2 and
                set(items) == {("memory", memory_id), ("knowledge", asset_id)},
                "MCP bundle did not scope knowledge independently of memory")

    foreign_query = {"query": QUERY, "knowledge_base_id": next(iter(libraries))}
    for name in ("context_search", "context_resolve", "context_bundle"):
        other.error(name, foreign_query, -32600, "NOT_FOUND: resource not found")


def exercise_global_knowledge(host, mcp, other, admin):
    content = "MCPGLOBALPOLICY requires independent review. Café 审批."
    host.forbidden.append(content)
    asset = host.wait_for_publication(host.request("/v1/knowledge", {
        "title": "Shared policy", "content": content, "format": "text",
    }))
    submission = host.request("/v1/global-knowledge", {"asset_id": asset, "version": 1})
    publication = submission["publication_id"]
    args = {"asset_id": publication, "scope": "global", "version": 1}
    mcp.error("context_get", args, -32600, "NOT_FOUND: resource not found")
    review_path = f"/admin/deployment/global-knowledge/{publication}/review"
    owner = host.token
    host.token = admin
    try:
        host.request(review_path, {"decision": "approve"})
        release = mcp.tool("context_get", args)
        require(release["content"] == content and release["version"] == 1 and release["scope"] == "global",
                "MCP get lost the global release's pinned version")
        other.error("context_get", args, -32600, "NOT_FOUND: resource not found")
        query = {"query": "MCPGLOBALPOLICY"}
        require(not other.tool("context_search", query)["hits"],
                "Default Search included another workspace's knowledge")
        require(not other.tool("context_resolve", {**query, "budget_tokens": 4000})["sources"],
                "Default Resolve cited another workspace's knowledge")
        require(not other.tool("context_bundle", query)["items"],
                "Default Context Bundle included another workspace's knowledge")
        mcp.error("context_get", {**args, "version": 2}, -32600, "NOT_FOUND: resource not found")
        host.request(review_path, {"decision": "withdraw"})
        mcp.error("context_get", args, -32600, "NOT_FOUND: resource not found")
    finally:
        host.token = owner


def exercise_private_archive(mcp, other_mcp, turn):
    writer_session = mcp.tool("context_session", {})["session_id"]
    other_session = other_mcp.tool("context_session", {})["session_id"]
    require(uuid.UUID(writer_session) != uuid.UUID(other_session),
            "independent keys resolved to the same archive")
    args = {"turn": turn}
    accepted = mcp.tool("context_turn_archive", args)
    require(accepted["session_id"] == writer_session and
            mcp.tool("context_turn_archive", args) == accepted, "archive retry changed receipt")
    read = mcp.tool("context_turn_get", {"turn_id": turn["turn_id"]})
    require(read["session_id"] == writer_session and read["answer"] == turn["answer"],
            "explicit archive could not be read by its owner")
    other_mcp.error("context_turn_get", {"turn_id": turn["turn_id"]},
                    -32600, "NOT_FOUND: resource not found")
    mcp.invalid_arguments("context_turn_get", {"turn_id": turn["turn_id"], "session_id": other_session})
    return writer_session


class Host(Child):
    def __init__(self, binary, env, token, forbidden, serve_args=(), bind="127.0.0.1:0"):
        super().__init__([binary, "serve", "--bind", bind, *serve_args], env, forbidden)
        self.token = token
        self.opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        try:
            listening = self.receive(STARTUP_TIMEOUT).get("listening", "")
            require(listening.startswith("127.0.0.1:"), "host did not bind an ephemeral loopback port")
            self.base = "http://" + listening
            deadline = time.monotonic() + STARTUP_TIMEOUT
            while True:
                require(self.process.poll() is None, "host exited before readiness")
                try:
                    self.request("/health/ready", authenticated=False)
                    break
                except (urllib.error.URLError, TimeoutError, ConnectionError):
                    require(time.monotonic() < deadline, "host readiness timed out")
                    time.sleep(0.2)
        except BaseException:
            self.close()
            raise

    def request(self, path, body=None, method=None, authenticated=True, *, workspace=None):
        headers = {}
        if authenticated:
            headers["Authorization"] = "Bearer " + self.token
        if workspace is not None:
            headers["X-Origence-Workspace"] = workspace
        if body is not None:
            headers.update({"Content-Type": "application/json", "Idempotency-Key": uuid.uuid4().hex})
        request = urllib.request.Request(self.base + path, method=method, headers=headers,
                                         data=None if body is None else json.dumps(body).encode())
        with self.opener.open(request, timeout=TIMEOUT) as response:
            value = response.read(MAX_BYTES + 1)
        require(len(value) <= MAX_BYTES, "host response exceeded size limit")
        return json.loads(value)

    def publish(self, content):
        return self.wait_for_publication(self.request("/v1/memories/identified", {
            "identity": {"subject": {"kind": "service", "stable_id": "mcp-smoke"},
                         "predicate": "fixture.policy", "context": {}},
            "content": content,
        }))

    def wait_for_publication(self, accepted):
        deadline = time.monotonic() + STARTUP_TIMEOUT
        while True:
            job = self.request("/v1/jobs/" + accepted["job_id"])
            if job["state"] == "completed":
                require(job["outcome"] == "published", "MCP fixture was not published")
                return accepted["asset_id"]
            require(job["state"] not in ("failed", "cancelled", "superseded"),
                    "MCP fixture publication failed")
            require(time.monotonic() < deadline, "MCP fixture publication timed out")
            time.sleep(0.2)


def protocols(base, token, forbidden):
    schemas = None
    for requested, expected in PROTOCOLS:
        mcp = Mcp(base, token, forbidden)
        mcp.initialize(requested, expected)
        found = check_tools(mcp)
        if schemas is None:
            schemas = found
        require(schemas == found, "tool schemas changed across protocol versions")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, help="built Origence executable (with host)")
    parser.add_argument("--local", action="store_true", help="use the embedded AnySeek Catalog")
    args = parser.parse_args()
    binary = str(Path(args.binary).resolve())
    require(Path(binary).is_file(), "Origence binary does not exist; build it first")
    with fixture_directory("oc-mcp-smoke-") as directory:
        env = isolated_env(str(directory))
        forbidden = [str(directory), OLD_CONTENT, CONTENT, BAD_INPUT]
        workspace = seed_workspace(env, "mcp-smoke")
        other = seed_workspace(env, "mcp-smoke isolated workspace", workspace["workspace_id"])
        token, workspace_id = workspace["token"], workspace["workspace_id"]
        admin = admin_env(env)
        bad_token = "oc_invalid_smoke_" + uuid.uuid4().hex
        forbidden.extend([token, other["token"], admin, bad_token])
        env["OC_API_KEY"] = token
        turn = {"turn_id": str(uuid.uuid4()), "question": "What changed here?",
                "answer": "This archive is private.", "used_evidence": [],
                "client_thread": {"client": "codex", "thread_id": str(uuid.uuid4())}}
        forbidden.append(turn["answer"])
        serve_args = ("--local",) if args.local else ()
        with Host(binary, env, token, forbidden, serve_args=serve_args) as host:
            asset_id = host.publish(OLD_CONTENT)
            require(host.publish(CONTENT) == asset_id, "fixture update created a second asset")
            protocols(host.base, token, forbidden)
            init = {"protocolVersion": "2025-11-25", "capabilities": {},
                    "clientInfo": {"name": "unauthenticated fixture", "version": "1"}}
            for rejected_token in (None, bad_token):
                Mcp(host.base, rejected_token, forbidden).unauthorized("initialize", init)
            mcp = Mcp(host.base, token, forbidden)
            other_mcp = Mcp(host.base, other["token"], forbidden)
            for peer in (mcp, other_mcp):
                peer.initialize("2025-11-25", "2025-11-25")
            exercise(mcp, asset_id, workspace_id)
            exercise_knowledge_bases(host, mcp, other_mcp, asset_id)
            exercise_global_knowledge(host, mcp, other_mcp, admin)
            exercise_knowledge_review(host, admin, directory)
            writer_session = exercise_private_archive(mcp, other_mcp, turn)
            token = host.request("/v1/key/rotate", {})["token"]
            forbidden.append(token)
            for name in TOOL_FIELDS:
                mcp.unauthorized("tools/call", {"name": name, "arguments": {}})
            mcp.unauthorized("initialize", init)
            require(other_mcp.tool("context_session", {})["workspace_id"] == other["workspace_id"],
                    "Rotation affected another workspace")
            host.check_stderr()
        with Host(binary, env, token, forbidden, serve_args=serve_args) as host:
            mcp = Mcp(host.base, token, forbidden)
            mcp.initialize("2025-11-25", "2025-11-25")
            require(mcp.tool("context_session", {})["session_id"] == writer_session and
                    mcp.tool("context_turn_get", {"turn_id": turn["turn_id"]})["answer"] == turn["answer"],
                    "archive changed after host restart")
            require(mcp.tool("context_get", {"asset_id": asset_id})["content"] == CONTENT,
                    "MCP failed to reopen after host restart")
        print("PASS: HTTP MCP negotiation, schemas, filtered knowledge, global lookup, safe errors, "
              "live revocation and reopen", flush=True)


if __name__ == "__main__":
    try:
        main()
    except (RuntimeError, KeyError, ValueError, OSError, subprocess.SubprocessError, queue.Empty) as error:
        # Never dump child logs, environment, HTTP requests, or issued tokens.
        # Only our own contract failure messages are suitable for CI output.
        detail = str(error) if type(error) is RuntimeError else type(error).__name__
        raise SystemExit("FAIL: MCP smoke: " + detail) from None
