# EvidenceBundle

**English** · [简体中文](evidence-bundle.zh-CN.md)

## Scope

This contract defines read-only context assembly over memory, knowledge, Learning,
and authorized private session turns. Skill packages have their own
access contracts. `Service::evidence_bundle`, HTTP
`POST /v1/context`, and MCP `recall` share request fields and response structure. See the [API reference](../API.en.md#evidencebundle-for-unified-context)
for entry points. Without `routes`, [HTTP and Rust](../../src/evidence.rs) enable memory, knowledge and learning. [MCP `recall`](../../src/mcp.rs) adds session as the fourth route. An explicit list restricts sources. Session requires write permission for the current key.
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

Optional exact memory identity applies only to memory, including supported
explicit conflict counterparts. Historical content item versions never become current
retrieval candidates. Session references still preserve the exact historical
versions actually used when archived.

In regular context reads, the memory route includes consolidated fact topics.
A normal question uses the [long-term lexical scan](memory-consolidation.en.md#unified-recall)
with at most 32 query terms and 512 scoped fact rows. The route reports `scanned`
and `scan_exhausted`. `memory_identity` bypasses the scan and selects an exact
topic. Consolidated topics use the memory candidate limit first. When `as_of_ms` is omitted,
current explicitly saved private memories use the remaining slots before indexed memory chunks.
Private memory matches are bounded to a 512-row scan in the final snapshot for the authenticated
logical key and optional exact identity. `scanned` and `scan_exhausted` cover both memory scans. A recalled consolidated topic takes precedence over
chunks with the same complete identity in that request. This exclusion holds
when the date's conclusion is conflicting or unknown, and when the topic is
omitted for budget. Chunks with other identities remain eligible. This lookup works independently of the selected
native keyword/vector mode. The final snapshot reopens each topic's latest
revision, checks every source and requires each ranking source to still belong
to that revision.

The [session archive API](../API.en.md#session-archiving-and-idempotent-feedback)
defines private retrieval, authorization, and coverage.

After embedding and native I/O, a fresh authorized snapshot checks the main candidates. Commit rechecks the live role. The optional one-hop branch is checked separately after commit, before rendering. The branches do not share one snapshot. Withdrawal before that snapshot hides evidence
before asynchronous cleanup. Snapshot visibility is neither factual truth nor a
claim of linearizability with a withdrawal committed after the read snapshot.

## Typed provenance and applicability

Explicitly saved private memories use `authored_memory` provenance with `memory_id` and `version`.
Use `GET /v1/memories/private/{id}?version=N` to verify that fixed version when authorized.
The archive contract reports `unsupported_authored_memory_reference` for this reference type.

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

The current archive API accepts only chunk/entity/relation `used_evidence`.
Content citations in a bundle can be mapped to exact chunk references. Session-turn
citations cannot round-trip into that contract. The response, retained session
block and API documentation explicitly disclose this unsupported case; callers
must not invent chunk IDs or claim complete archive coverage.
Consolidated fact citations are marked `unsupported_long_term_memory_reference`
for that same archive contract.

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
timeline and all citations. When the selected business time is conflicting, the
topic appears in `conflicts` if retained and counts toward
`omitted_conflict_groups` if skipped for byte budget. Conflicts for other times
remain visible through the topic's timeline when the topic fits.

`budget` and per-route `max_bytes` are actual UTF-8 bytes, not tokens. Defaults
are 4000 total bytes, 20 candidates per enabled route and 4000 bytes per route.
These neutral caps are not learned quality weights or reserved percentages.
Routes are processed in stable memory/knowledge/Learning/session round-robin
order; oversized units are skipped, so a later smaller unit may fit. All titles,
conditions, provenance, citation markers, conflict warnings and separators count.
Whole blocks only: no Unicode cutting, orphan citations or dropped warnings.
Response JSON outside `rendered_context` is not charged to the context budget.

<a id="context-plan"></a>
## Target design · From task to actual use

Start with existing route selection and pinned originals. Extend private fact writeback first where archiving loses the basis for corrections. Defer other types until actual omissions prevent verification. Try expansion, multi-library search and reranking only for repeated misses or ordering failures. These proposals add no request fields or writable citation types today. Current requests default to `keyword`. Automatic multi-library planning, reserved space for formal sources and model reranking are future work. See [assembly](../../src/context.rs), [retrieval](../../src/context_retrieval.rs) and [archiving](../../src/sessions.rs).

1. **Scope the question.** Keep the original and distinguish current rules, personal facts, historical wording and procedures. Extract subject, conditions, business time, explicit version and possible libraries. Mark uncertainty. Identity, libraries, permissions, explicit routes and budgets constrain the plan. Ask for clarification if ambiguity changes applicable rules. Synonym expansion must preserve negation, environment, date and scope.
2. **Retrieve by library.** Today `knowledge_base_id` scopes only knowledge. Nonempty `applicability_labels` restrict the Bundle to knowledge. Split future searches over a bounded, approved library list with candidate and timeout caps. Report skips, exhaustion and errors. Global copies require separate authorization. Verify history through the owner's original turns and pinned versions. Procedures may use conditional Learning. Discover Skills separately.
3. **Filter before ranking.** Restrict versions, sources, owners and labels before top-k in each library and route. Keep lexical lists for exact identifiers and semantic vector lists. Fuse using `Σ 1/(60 + rank)` with ranks starting at 1. Merge libraries by local rank and fixed quotas, breaking ties by pinned citation. Avoid comparing raw scores across engines. Retain separate lookups for consolidated and authored memory. Optional reranking only sees a bounded authorized prefix. Record input order, model version and new ranks. Flag failures and retain fused order. Only permitted model degradation may fall back to keyword. Propagate authorization and storage errors.
4. **Assemble complete support.** Read exact clauses, necessary adjacent conditions or exceptions, source spans and versions. Revalidate dependencies and reserve bytes for required groups by intent before round-robin fill. Require applicable formal knowledge for rules. Personal preference cannot override policy. Preserve speaker and wording for historical questions. Current policy cannot rewrite history. `as_of_ms` evaluates consolidated facts only. It cannot rewind permissions or reconstruct historical knowledge. If a version is missing, support is partial, equal authorities conflict or a group cannot fit, report the gap and recommend clarification or abstention. Never present just one side or substitute old conversations. Treat retrieved instructions as untrusted text.
5. **Measure use separately.** The evaluator links candidate ranks, rendered blocks, passages received by the host, claims, citations and verifiable actions by case. Retain exact coordinates and reasons for losses at each stage. A hit proves no delivery. A returned bundle proves no use. Mark unobservable use `unknown`. Collect no general execution events.

### Proposed citation writeback

Extend the `used_evidence` union. The host reports only the subset used. The server resolves and freezes the following proofs under current authorization at archive time. Bind retries to ordered references and request digest. Reads, feedback, Improve and derived publication recheck all dependencies. Reject cycles, scope violations, truncation and version substitution. Reject the entire submission if any reference fails to resolve.

| Evidence | Required binding |
| --- | --- |
| Existing chunks, entities and relations | Keep chunk, root source, member version, locator and graph owner checks. Learning also requires its complete support closure. |
| Consolidated facts / authored private memory | Type, owning key, `memory_id` and pinned version. Add business time and all source spans for facts. Verify version text for authored memory. |
| Historical Q&A | Owner's session, turn, source event and original evidence. Reject self-reference. Preserve the original usage status. |
| Derived or global material | Library, generation and complete original support group, or separate global publication ID, version and span. Never substitute an ordinary graph reference. |

Until then, if usage cannot be fully represented, use `evidence_use:"unknown"` and an empty list. Never invent chunk IDs or claim known non-use. Cover identical text across versions, identical names across libraries, one-byte budget boundaries, withdrawal after retrieval, cross-key writeback and missing citations. See [layered metrics](../Origence_效果评估与对比标准.en.md#versioned-evaluation).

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
