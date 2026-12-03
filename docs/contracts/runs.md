# Run trace

**English** · [简体中文](runs.zh-CN.md)

Trace is a core data domain in Origence. Run is the unit of storage and access for
recorded execution evidence. See the [architecture plan](../design/agent-data-foundation.en.md).
Run creation and append are authorized relational transactions. Each Run is bound
to a server-assigned private session and stable logical key. The owner and a
workspace admin can read the Run summary and recorded event bodies. Original
private archives, replay, and evidence operations retain their owner checks.
Rotation preserves ownership. Revocation blocks the revoked credential's access.

`run_id` and `event_id` are durable retry identities. Equal payloads return the
original receipt; changed payloads conflict. Events are append-only, monotonically
sequenced per Run and capped at 10,000. Readback is paginated, at most 100 events.
A digest addresses an exact immutable prefix, not the mutable latest Run.

Client/user/test labels are claims recorded beside the authenticated credential
identity, never server attestations. Reports support tool calls, context references,
results, feedback, and explicit unknown/partial/not-collected coverage. An omitted
event means unknown. A reported successful outcome is not independently verified.
MCP cannot observe unrelated client or tool activity.

The caller-inaccessible context preparation path records a SHA256 digest of the
exact serialized server bundle, immutable citations, route accounting, warnings,
and omission/budget information. It attests only that the server prepared that
bundle, not that a client received it or a model used it. Append, trace, and prefix
reads recheck source visibility. Administrator trace reads validate private citations
against the recorded Run session using citation metadata. Withdrawal suppresses stale
private source evidence. Empty prepared bundles are valid and preserve warnings.
No automatic capture of every context request, external tool call, or result is
claimed by this interface. Routes must check Run ownership before retrieval IO.

Selected Skill review can use the internal trusted-owner prefix digest helper,
not raw Run content or a caller-provided owner ID. Source guards remain in force;
private session-backed citations may therefore deny a different reviewer rather
than expand private read access.

Explicit `skill_loaded_reported` events associate an exact Skill UUID, positive
version and canonical SHA256 digest with a Run. `artifact_reported` associates an
opaque output UUID and bounded summary. Both are reports only: they neither prove
execution nor grant access, and do not imply that the referenced object exists.
Run readback never recursively resolves Skill packages (a Skill may itself cite
an immutable Run prefix). The owner-only prefix endpoint supplies the exact digest
needed for that nonrecursive source reference.

## Retrieval observations

Prepared context includes a request-local bounded retrieval trace and its checked
analysis/embedding configuration identity. The exact serialized bundle, including
observations, is hashed. Successful idempotent replay retains the first preparation's
IDs/timing and returns that same bundle; a context request digest prevents reusing
an event ID with another request even if both produce empty context.

The successful event stores a private evidence snapshot for retries. Replay reconstructs the rendered context and verifies the original bundle digest.
Replay checks the event and request digest before model/retrieval IO, revalidates
current permission, ownership and every original citation, and returns the original
bundle/receipt even during a backend outage or after corpus updates. Paginated
traces omit this internal snapshot. The append transaction repeats the replay
check so a concurrent successful preparation also wins over a later failed attempt.
Withdrawn sources still block replay; the snapshot never grants access to them.

After owner/input checks, failed preparation attempts may append a server-observed
failure event with only a safe error code and content-free observations. Failed
attempts are immutable; recovery uses a new event ID. Trace and prefix reads retain
all existing owner and source guards. Backend progress is sampled after retrieval;
it is not an atomic read of the result, an Origence transaction, delivery proof, or
independent verification of the evidence. See [API](../API.en.md#retrieval-diagnostics).
Query diagnostics v2 include the current embedding-space SHA256 (or null), checked
against the admitted space on every response in addition to the analysis digest.

### Context query embedding input usage

An observed request to the configured embedding endpoint may contribute one
`retrieval.context_query_embedding` to the preparation's existing retrieval
evidence, even when the embedding or later retrieval fails. It has
`model_config_sha256` (hash of the configured embedding profile, not proof of the
effective model) and `provider_reported_prompt_tokens` (only an unsigned 32-bit
integer from the endpoint's `usage.prompt_tokens`). Explicit zero remains zero.
Unknown or unusable counts are null. Omission means no observation (for example,
keyword mode or older evidence), not zero. The optional field is omitted when
serializing old bundles, preserving their existing digests.

This is the provider's reported input usage as observed by Origence, not an
independent measurement, client's Agent usage, Run total, or billable amount.
Ordinary Context previews are not attached to a Run. Only the existing preparation
recording path archives this evidence; it may not contain all physical requests
(e.g., duplicate attempts before a receipt is recorded). No pricing or aggregation
is inferred. No query, vector, endpoint URL, model name, or credentials are stored
in this observation.

<a id="exact-asset-version-recorded-associations"></a>
## Recorded Run associations for an exact content version

`GET /v1/assets/{asset_id}/runs?version=N&after=UUID&limit=25` is a read-only
current-logical-key lookup. A positive `version` is required; no implicit latest.
`limit` is 1–100. `after` defaults to nil and advances by Run UUID, not timestamps.
The response contains `asset_id`, `asset_version`, `items` (`run_id`,
`created_at_ms` only), `next_after`, `scope:"current_logical_key"` and
`coverage:"recorded_references"`. It exposes no Run summary, query, body or quote.

The lookup table is a projection maintained atomically with accepted client
context-reference and server-prepared events. One pointer per owner, content item, version, and
Run retains the first immutable archived reference as its proof. Retries do not
create duplicates. The primary key (scope, owner, content item, version, and Run) supports a bounded
range read; there is no scan of all Runs or JSON search. In one authorized read
snapshot the server checks the exact content item version, sources, logical owner/private
session, authoritative event reference identity and current reference visibility.
The projection alone grants no access. An invisible/missing proof is omitted
conservatively, even if a later event also mentions that content item; the endpoint does
not search other events to replace withdrawn evidence. Cursor advancement counts
examined pointers, so an empty page can still have `next_after`.

These are recorded associations, not complete capture or proof of receipt/use.
The response does not grant access to a full trace: opening the Run rechecks the
trace's own sources, including unrelated references. A workspace administrator
cannot enumerate another logical key's associations; credential rotation retains
ownership. Withdrawal of the item or its source denies the lookup. The UI clears stale results
on retry, provides empty/error states, and clears the displayed content item on 403/404.

This fresh-only schema adds `oc_run_asset_refs`; exact schema admission rejects
an existing database without the table without creating it or rewriting evidence.
Same-schema reopen retains associations. No migration or backfill is performed.

## Run creation overview

Workspace keys use `GET /v1/runs` and `GET /v1/runs/overview?window=24h|7d` to list
and count Runs belonging to their logical key. Deployment administrators use
`/admin/deployment/workspaces/{id}/runs` and its `overview` subpath for Runs in the
selected workspace. The directory shows the Run ID, logical owner,
creation time and latest reported outcome. A missing or unknown result is unknown.
Directory summaries are limited to the owner's rows. Administrators can read the
summary and events on any Run detail page in their workspace. Each durable Run row counts once,
and credential rotation retains its logical owner. Empty scopes receive zeroes
without creating a session.

A single service clock reading supplies the end of the rolling window. The
interval is `[end_ms - duration_ms, end_ms)` in UTC Unix milliseconds.
Buckets start at the window start and are contiguous half-open intervals,
one hour for `24h` and 24 hours for `7d`. They are anchored to the exact
request cutoff and can cross clock hours or UTC midnight. The server computes
all bucket counts within one authorized SQLite read snapshot, includes empty
buckets and returns their sum as `created_runs`.

Creation is the server's durable record of a Run, independent of result,
event count and whether historical evidence is still readable. A retry of
the same accepted Run ID leaves the count unchanged. The existing UUID-ordered
Run directory keeps its pagination. Successful runs, verified outcomes,
end-to-end latency, tokens and cost require separate observations.

The existing primary key sorts by Run UUID. The new covering index
`oc_runs_owner_created_at` supports each bounded owner/time count and avoids
reading Run bodies. A request takes at most 24 disjoint index range counts
over at most seven days. Admin reports group creation counts in a single covering
index scan of the selected workspace. Work scales with the entries scanned.
The index is installed only on fresh SQLite authority databases. The new
binary rejects a database missing the index during read-only schema admission.
The previous binary also rejects a database containing the new index. Keep
each data directory with its matching binary. Both rejections preserve the
existing data, and there is no migration.

### Whole-Run metering

An authorized Run owner can append a `metering_reported` event through
`POST /v1/runs/{run}/events` or MCP `context_run_report`. Supply at least
one of the following fields once the whole-Run measurement is available:

- `duration_ms`: elapsed milliseconds from the execution start to its final
  return, measured with the executor's monotonic clock.
- `agent_tokens`: complete input and output token total from execution model
  usage records. Leave this absent if the total is incomplete. Both duration
  and tokens use unsigned 32-bit integers.
- `estimated_cost` and `billed_cost`: an executor-supplied estimate and
  a charge attributable to this Run, respectively. Each has a three-letter
  uppercase `currency` and integer `micros` between 0 and 9,007,199,254,740,991.
  One currency unit is 1,000,000 micros. Origence records the claim with the
  authenticated principal, reporter and observation time.

Each metric is immutable once reported. The same event ID and payload return
the original receipt. A new event can fill missing metrics, including a delayed
bill. A new event that repeats any already recorded metric is rejected in full
with 409. Explicit zero values are retained.

Overview returns `metering` for Runs **created** in the selected window, using
the measurements received so far. `duration_p95_ms` is the nearest-rank P95 of
the `duration_runs` samples. `agent_tokens` sums the `token_runs` observations.
Both values are null without samples. Each `costs` group gives the
`basis` (`estimated` or `billed`), `currency`, `micros` and contributing
`runs`. Aggregate token and cost values are exact decimal integer strings.
Currency and basis groups are presented separately, without exchange rates.

The caller supplies metering. The current Codex and Claude Code Hooks do not
have complete whole-Run measurements. The query embedding observation remains
separate. Workspace administrators can read workspace aggregates and recorded
metering events. The event and its time- and scope-indexed metering projection commit
together on fresh SQLite databases. Reads do not scan Run bodies.

## Managed client observations

Managed integrations can append `codex_command_reported` and
`claude_interrupt_reported` using the same private HTTP or MCP Run event API.
They preserve the existing Run authorization, replay, and prefix rules.
Command status and cancellation are client observations and leave the Run's
business outcome unchanged. See [managed Run reporting](../MANAGED-RUNS.en.md).

## External verification records

External references and owner-transcribed assessments use a separate [verification contract](run-verification.md).
They address an exact Run prefix and preserve attribution, basis, unknown use
versions and withdrawal. They are never platform attestations; a claimed verifier
or `reporter=user/test` label does not grant private Run access.

## PDF page preview from a private Run

`GET /v1/runs/{run}/pdf-source?sequence=N&evidence_ref_id=UUID` resolves an
archived PDF citation from that Run event. The UUID is server assigned and read
from the event's archive references. The query accepts neither a file ID nor an
content item version, page, range or parser supplied by the caller. The route requires
the existing original-source Write permission and the current logical Run owner.
It checks the event's current reference visibility, the exact published member
and root sources, and the original file before and after file/parse work.

The response has `asset_version`, a known one-based `page` or null, and a `span`
of `before`, `highlight`, `after` or null. A span requires the integrity-checked
original, the archived PDF parser marker, a valid page-local UTF-8 byte range,
the immutable published chunk hash, and a unique exact match on the extracted
page. Extraction warnings or ambiguous, invalid or unusable text yield a null
span. Returned text is the verified extraction for that page. The PDF viewer
uses the separate original file and opens at its recorded page. There is no
coordinate overlay or OCR. Scan-only files still follow existing ingestion rules.

Adding `original=true` returns the same authorized, integrity-checked original as
a no-store attachment. The UI fetches it again on every open and applies a
browser Blob URL page fragment. Source withdrawal and credential revocation
prevent new previews and opens. A copy already received by a user or opened in a
viewer remains under the existing download semantics.

Preview reads are bounded by the existing upload size, page count and extracted
text limits. The parser runs off async threads and outside storage transactions.
At most two blocking preview tasks run at once in a process. Busy requests may
retry. Dropping an HTTP request does not abort an active parser; its permit is
released when it finishes. The ingest parser marker, durable worker and
fresh-database schema remain unchanged.

<a id="run-retirement-inventory"></a>
## Retirement inventory (#216)

This inventory uses #217 as the client and Console boundary. That change removes automatic plugin reporting and Console proxy routes. The server still accepts explicit Run requests. Production traffic and active dependencies are unknown.

| Endpoint | Repository callers found | Replacement or condition for removal |
| --- | --- | --- |
| `POST /v1/runs`, `POST /v1/runs/{id}/events` | Rust `Client::create_run` and `append_run_event`, MCP `context_run_create` and `context_run_report`, explicit host examples, synthetic acceptance and evals | Archive private turns through the session API. Confirm callers have retired event, coverage, metering, and tool-trace reports |
| `POST /v1/runs/{id}/context`, `GET /v1/runs/{id}` | Rust `Client::prepare_run_context` and `run_trace`, MCP `context_run_prepare` and `context_run_get`, diagnostics and recovery fixtures including `tools/anyseek_smoke.py` and `tools/private_archive_smoke.py` | Callers that only need a fresh evidence bundle can use `POST /v1/context` or `context_bundle`. Keep receipt replay, event-bound evidence and historical reads for callers that still require them |
| `GET /v1/runs/{id}/prefix` | Explicit Skill CLI evidence lookup, synthetic evals and tests. Stored Skill sources use the underlying prefix validation within SQLite transactions | Use exact knowledge or published Learning versions and their content hashes for new candidates. Preserve ownership, prefix validation and withdrawal for active Run-backed evidence |
| `GET /v1/runs`, `/v1/runs/overview`, `/v1/assets/{id}/runs`, `/v1/runs/{id}/pdf-source`, Run verification and withdrawal | #217 removes Console navigation and proxy callers. Catalog, citation and verification tests still exercise these routes. `tools/plugin_smoke.py` reads the catalog to confirm the plugin created zero Runs | Confirm custom clients and external verification workflows. Ordinary Context Bundle text and PDF citations keep their event, file and exact-version routes |
| `GET /admin/deployment/workspaces/{id}/runs`, `/runs/overview`, `/runs/{run}`, `GET /admin/agents` | #217 removes Console callers. Deployment authorization and MCP presence regressions still use the backend | Confirm that deployment operators have retired external monitoring scripts. Node health continues through `/health/live`, `/health/ready`, and service logs |

`oc_runs` stores workspace- and Key-scoped identity. `oc_run_events` stores events, preparation receipts, references and replay state. `oc_run_asset_refs`, `oc_run_measurements` and `oc_run_verifications` support reverse references, metering and verification. Current candidates use `oc_skill_candidates.current_revision` to locate the immutable `oc_skill_revisions.content.sources`. `oc_skill_reviews` binds pending and approved reviews to a revision. Publishers copy sources into `oc_skill_packages.sources`, so later edits to a candidate leave an existing package's dependency intact. Prefix validation and readback still enforce scope, logical Key, live source status and digest.

### Count Skill dependencies

Run only against an authorized standalone SQLite backup copy at a complete commit cut. The copy must have no adjacent WAL, SHM or rollback journal. The reader opens the copy as immutable and read-only and emits counts per tenant and workspace.

```sh
python3 -B tools/audit_run_skill_dependencies.py /path/to/authorized/standalone-copy.sqlite
```

Drafts count current Run-backed candidates without a pending or approved review. The two review counts cover review rows at the current revision. Published package counts use frozen sources and distinguish unwithdrawn and withdrawn versions. Each item counts once even if it has several Run sources. Unwithdrawn packages count even when another source makes them temporarily or permanently unreadable. Output omits turns, Run IDs, prefix sequences, digests, review basis and private notes.

Deployment owners also need aggregate counts by HTTP route template and MCP tool name, plus confirmations from jobs, external host and CLI callers, and verification users. Record environment, observation window and caller disposition. Treat missing log coverage and unauthorized environments as unknown. Remove the server endpoints, validation and Run-only tables in new schemas only after the caller inventory and active Skill evidence are resolved. Deleting or rewriting historical databases requires separate authorization.
