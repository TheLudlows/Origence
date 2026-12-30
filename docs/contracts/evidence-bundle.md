# EvidenceBundle

**English** · [简体中文](evidence-bundle.zh-CN.md)

## Scope

This contract defines read-only context assembly over memory, knowledge, Learning,
and authorized private session turns. Skill packages have their own
access contracts. `Service::evidence_bundle`, HTTP
`POST /v1/context`, and MCP `recall` share request fields and response structure. See the [API reference](../API.en.md#evidencebundle-for-unified-context)
for request fields. With `routes` omitted, ordinary HTTP and Rust reads select memory,
knowledge and Learning. Daily MCP recall includes session. Explicit lists never gain
extra routes. Nonempty `applicability_labels` restrict delivery to knowledge.
`knowledge_base_id` alone scopes only that route. Session access requires write
permission and an explicit session ID must belong to the caller's logical key.
These checks run before model or native IO.
Search/resolve retain their separate contracts. Guidance remains external
evidence without an independent publication lifecycle. Current-stage databases are fresh databases per AGENTS.md.

Engineering coverage and Agent effectiveness are separate gates. Fixtures prove
only harness behavior. A live-model run is **NOT_RUN** until a verified runtime,
source bindings and any necessary provider/data/spending approval exist.

## Recall and authority

Memory, ordinary knowledge and Learning use independent current-chunk candidate
pools. Type, scope, exact identity and complete source visibility are checked
before branch caps and native vector top-k. One query embedding is shared by
all enabled content retrieval routes. Keyword uses the existing all-query-terms matching
rule; hybrid is deterministic RRF60. Each route has at most 100 candidates per
branch and an explicit returned candidate limit 1–100. Native content retrieval
uses original chunks. Search/resolve remain available for their existing components.

In default or explicit keyword mode, Context may retry an empty knowledge route.
Search may retry a completely empty lookup without a memory identity. Both retry
only knowledge once with unchanged authorization, library, labels and budget.
English questions ending in `?` or `？` may lose one leading `what is` or `what are`
(ASCII case insensitive). Chinese questions can omit punctuation. One tokenized
frame may be removed, such as 是什么, 是多少, 什么是, 吗, 什么, 哪些, 谁, 如何, 怎么
or 哪 followed by 个, 类, 种, 项, 位, 条 or 些. All remaining terms must match
and at least one is required. Context identifies these hits with `keyword_question`
in `retrieval_routes`, Search and Resolve with `keyword_question:` in `warnings`.
Budget omissions, authorization failures and storage errors never trigger a retry.
This does not resolve synonyms or arbitrary paraphrases.

Optional exact memory identity applies only to memory, including supported
explicit conflict counterparts. Historical content item versions never become current
retrieval candidates. Session references still preserve the exact historical
versions actually used when archived.

In regular context reads, the memory route includes consolidated fact topics.
A normal question uses up to 32 query terms for [lexical matching](memory-consolidation.md#统一召回).
For the current logical key, the route ranks matching fact quotes by the number of distinct
terms shared with the query and keeps up to 512. `memory_identity` bypasses this step
and selects an exact topic. Consolidated topics use the memory candidate limit first. When `as_of_ms` is omitted,
current explicitly saved private memories use the remaining slots before indexed memory chunks.
In the final snapshot the route also ranks private memories for the authenticated logical key
and optional exact identity, keeping up to 512 matches. `scanned` adds the two counts before
further filtering. `scan_exhausted` is true if either set has more than 512 matches. A recalled consolidated topic takes precedence over
chunks with the same complete identity in that request. This exclusion holds
when the date's conclusion is conflicting or unknown, and when the topic is
omitted for budget. Chunks with other identities remain eligible. This lookup works independently of the selected
native keyword/vector mode. The final snapshot reopens each topic's latest
revision, checks every source and requires each ranking source to still belong
to that revision.

The [session archive API](../API.en.md#session-archiving-and-idempotent-feedback)
defines private retrieval, authorization, and coverage.

After embedding and native IO, a fresh authorized snapshot revalidates the
main candidates. Commit rechecks the live role. The optional one-hop branch
uses separate verification before rendering. Withdrawal before that snapshot hides evidence
before asynchronous cleanup. Snapshot visibility is neither factual truth nor a
claim of linearizability with a withdrawal committed after the read snapshot.

## Typed provenance and applicability

Explicitly saved private memories use `authored_memory` provenance with `memory_id` and `version`.
Use `GET /v1/memories/private/{id}?version=N` to verify that fixed version when authorized.

Content item citations include chunk, content item, and version, original source and source version,
version-root source event, and immutable locator. These three version/source
concepts are deliberately distinct. Session provenance is a tagged real
(session_id, turn_id, source_event_id) tuple with archived references, never a
fictional chunk. Citation IDs include both session and turn IDs.

`as_of_ms` selects business time in Unix milliseconds (default now).
`long_term_memory` provenance includes `memory_id`, `version`, `as_of_ms`,
`effective_from_ms`, the `state` at selection time, the `timeline` of conclusion
changes, and `citations`. Each citation includes `source_event_id`, the fact's
`effective_at_ms`, and a verbatim `statement` with half-open UTF-8 byte offsets.
`effective_from_ms` is `null` for an undated baseline or an `unknown` result.
`current` includes one value. `conflicting` and `unknown` carry no selected
value. A question with no visible matched topic yields no consolidated item.
Keyword matches have `unverified` applicability. An exact caller identity has
`caller_identity_exact_match`.

The console reopens the source event with the Workspace Key and checks the fixed
quote against the original byte range before highlighting. Each open enforces
current source visibility.

Published Learning provides the statement, rationale, and exact conditions.
Raw supporting Q&A and private support pointers require the owning logical Key. Conditions appear in retained text, item metadata and citation
provenance. Caller context uses exact string membership for every condition;
`caller_context_exact_match` means only that the caller supplied those strings.
Otherwise applicability is explicitly `unverified`. No model interprets,
broadens or infers applicability.

In the existing `used_evidence` list, submit a chunk, entity or relation with its
exact supporting asset fields. For `authored_memory` use the exact memory ID and
version. For `long_term_memory` also preserve the delivered `as_of_ms`. For
`session_turn` use the owning session and original turn IDs. Set `kind` to the
corresponding private provenance type. The [archive contract](../API.en.md#session-archiving-and-idempotent-feedback)
specifies the returned byte ranges, hashes and source events. The server verifies
ownership and current visibility and derives the locators. Referencing a turn
does not copy the turn's own claims of use.

Rust hosts can call `UsedEvidence::from_bundle(&bundle, &["chunk:…", "turn:…:…"])`
with the ordered subset observed being used. Missing, duplicate, unsupported or
mismatched IDs fail the whole selection. Direct constructors use
`UsedEvidence::Asset(AssetReference { … })` or `UsedEvidence::Private(PrivateReference::…)`.
Compare the archived reference and locator against the exact source on read.
A delivery or an answer's citation string does not establish use. When coverage
is uncertain submit `evidence_use:"unknown"` with an empty list, as the automatic
hooks do.

## Conflict and budgeting contract

Only identical typed evidence locations coalesce, retaining keyword/vector
origins. Equal text at distinct locations/versions is never similarity-deduped.
Only exact explicit memory identities with a registered single-valued property and
confirmed/conflict semantic values qualify for deterministic conflict grouping.
Multi-valued facts, different contexts, negation, proposals, ambiguity and
unstructured prose are not inferred to conflict. Assessment is bounded to
recalled candidates. General memory/document/Learning prose contradictions are
`not_assessed`, not certified absent.

Each conflict group is one indivisible render unit containing all recalled
alternatives and its warning. If it does not fit, the whole group is omitted
and reported; one side is never rendered alone after a detected conflict.
Each consolidated topic is likewise one whole block covering its selection,
timeline and selected citations. After validating all active sources, current
recall cites the latest automatic preference support for each distinct value.
Explicitly retained evidence stays separate. Pin the version by topic ID or
complete identity to read all support for that revision.
When the selected business time is conflicting, the
topic appears in `conflicts` if retained and counts toward
`omitted_conflict_groups` if skipped for byte budget. Conflicts for other times
remain visible through the topic's timeline when the topic fits.

`budget` and per-route `max_bytes` are actual UTF-8 bytes, not tokens. Defaults
are 4000 total bytes, 20 candidates per enabled route and 4000 bytes per route.
An explicit `session_id` gives history the first opportunity each round.
Otherwise `memory_identity` or `as_of_ms` prioritizes memory. Other requests
try current knowledge first. Remaining routes follow stable memory, knowledge,
Learning, session order. Fused knowledge hits reserve candidate slots for each
revision in order of its first hit. If the group cannot fit, later independent
sources can use the slots. `candidates` counts selected hits and
`omitted_for_budget` counts subsequent omissions for bytes. Each revision's
selected chunks and applicability labels stay together. Unmatched clauses
and material beyond native branch limits are outside this guarantee. All titles,
conditions, provenance, citation markers, conflict warnings and separators count.
Whole blocks only: no Unicode cutting, orphan citations or dropped warnings.
Response JSON outside `rendered_context` is not charged to the context budget.

A memory-only query or explicit `memory_identity` reports `memory_missing:` on an
empty result only if no scan was exhausted and no candidate was invalidated.
This describes only the current lookup.
In all scopes, `memory_budget:` reports the UTF-8 size of the largest memory group
omitted for bytes. Other groups need their own space. Narrow scope or adjust
both the total and memory `max_bytes`. If a single group exceeds 32000 bytes,
verify the originals or use `context_memory_recall` or
`POST /v1/memories/long-term/lookup` with a consolidated fact's complete identity.
Do not use historical turns to infer a current value or select one side of a conflict.

For current rules select knowledge only and specify the applicable scope.
If fused hits exceed the route limit or a native knowledge branch reaches 100
hits, `current_knowledge_limit:` advises narrowing the scope or checking the
complete sources even if some evidence was delivered. A miss produces
`current_knowledge_missing:` and omission for bytes produces `current_knowledge_budget:`.
Mixed requests may still deliver independent evidence. Historical statements
and preferences cannot establish a current rule. For quotations select session
only. For preferences select memory only and confirm conflicting values.
No task type is inferred from natural language.
The daily current selector filters on the selected library and environment.
Both delivery and the source notice include the approved labels. Confirm other
dimensions such as region before using a rule, or specify them in an explicit
HTTP or MCP request.

## Independent Agent evidence

The `evals/agent` data, `evals/agent/runner.py`, and
`evals/agent/local_chat.py` harness use separately authored synthetic cases.
Four arms share model, prompts, tool permissions, model-call limits and context budget: no memory, simple hybrid (summary/graph disabled),
EvidenceBundle, and explicitly nondeployable gold diagnostic. A bounded
model/tool loop records raw actions, observations, final answer, citations,
errors, assigned-task denominators, token usage, latency and unknown costs as
unknown. Fixed synthetic labels are never supplied to non-gold prompts.

Dedicated generic local JSON chat handling avoids the old local model server's
graph-specific JSON dispatch. A deterministic fixture run is engineering evidence
only. A live answer-model pilot or heuristic substring proxy cannot establish
reproducible Agent benefit. Paired repeated outcomes, independently reviewed
citation support and explicit cost/latency evidence are required before that
claim. No paid provider, model download or private-data transmission is implied
by this implementation.
