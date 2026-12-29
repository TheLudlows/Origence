# Long-term memory

**English** · [简体中文](memory-consolidation.md)

Long-term memory accepts sources for facts and experiences under a stable logical key. Facts have time-dependent conclusions. Experiences organize methods by applicable conditions. The same key can reuse both across conversations and clients. Rotation preserves ownership. Other keys in the workspace cannot read them. Deployment administrators retain inspection access. Sharing as knowledge requires review and publication.

| Operation | HTTP | MCP | Rust |
| --- | --- | --- | --- |
| Submit source | `POST /v1/memories/retain` | `context_memory_retain` | `Service::retain_long_term_memory` |
| Unified recall by question | `POST /v1/context` | `recall` | `Service::evidence_bundle` |
| Read fact by identity | `POST /v1/memories/long-term/lookup` | `context_memory_recall` with `identity` and optional time and version only | `Service::recall_long_term_memory` |
| Read fact by ID | `GET /v1/memories/long-term/{id}` | — | `Service::recall_long_term_memory_by_id` |

## Writes

New agent integrations explicitly submit selected sources through Retain. Use a workspace key and 1–200 ASCII characters for HTTP `Idempotency-Key` or MCP `idempotency_key`. Choose exactly one of `content`, `experience` and `archive_candidate` (see table below). Identical retries reuse the original job. Changed requests under the same key conflict.

- `{content}` submits up to 64 KiB of source text. A single transaction saves the original, consolidation job and `{state:"accepted",source_event_id,job_id}` receipt.
- `{experience:{statement,why,conditions,basis}}` submits a selected method, rationale and conditions. Use `{kind:"asset_version",asset_id,version,content_sha256}` for a published workspace knowledge version and digest or `{kind:"human_confirmation"}` to declare human confirmation. The system records the submitting credential identity and time. Direct experience uses existing knowledge ingestion without requiring private sessions or archived turns. The receipt includes `learning_id`, `asset_id`, `source_event_id`, `job_id` and `status:"accepted"`. Recall requires successful publication.
- `{experience:{session_id,improve:{improve_id,conditions,max_feedback?}}}` authorizes verification and publication under `conditions` using the current logical key's private session and feedback. Raw Q&A and feedback retain session access controls. The receipt includes `improve_id` and `job_id`. Check `GET /v1/improvements/{id}` for progress. [Experience verification and publication](learning.md)

Consolidation requires a configured extraction model and single-valued properties with required conditions registered by an administrator through `/admin/memory-properties`. Subject ID, condition values and fact value must appear in the source quotation. Invalid quotations fail the job. Spans are half-open UTF-8 byte ranges.

Undated assertions can form a baseline. Explicit effective dates use `YYYY-MM-DD` or `YYYY年M月D日` at UTC midnight. Missing conditions, detected but omitted dates, explicit end dates or temporary validity keep the source without consolidating affected facts.

Inspect `GET /v1/jobs/{job_id}`. Completion returns `outcome=consolidated` and `result.memories` with fact IDs and versions, possibly empty.

## Console writes and session extraction

These HTTP writes require a writable workspace key and idempotency key. Each endpoint checks its own request content. Changed requests under the same key conflict. Exact corrections require full identity and expected version.

| Entry | Source and publication behavior |
| --- | --- |
| `POST /v1/memories/identified` | Correct confirmed text by full identity and expected version, preserving the item ID and version history. |
| `POST /v1/memories/semantic` | Submit confirmed semantic facts with registered property, source quotation and expected version checks. |
| `POST /v1/captures/semantic` | The console supplies candidate identities and expected versions. The service checks the catalog and conditions, then publishes or retains evidence separately by statement status. |
| Background extraction | After archiving, `ArchiveExtract` produces `outcome:awaiting_retain` and `result.candidates:[{candidate_id,content}]` without creating long-term memory. The owning key explicitly selects `archive_candidate:{job_id,candidate_id}` through Retain to create a separate source and save job. Recall requires completion. Repeated confirmation reuses that job. Withdrawal blocks replay. Original Q&A is independent. |

## Unified recall

Use a workspace key with the [EvidenceBundle API](evidence-bundle.md). To restrict recall to memory and experience, send `{"query":"Atlas","routes":[{"route":"memory"},{"route":"learning"}]}`.
Use `memory_identity` to scope memory and `as_of_ms` for the business time of consolidated facts (Unix milliseconds, default now). Each route has candidate and byte limits under one shared byte budget.

- `long_term_memory` returns consolidated facts. Lexical matching scans up to 512 authorized fact evidence rows. Exact identity bypasses this scan. Hits include the conclusion at the chosen time, version, timeline and original spans.
- `learning` returns currently visible experience, including statement, explanation, conditions and published chunk location. Direct submissions include `publication` with the selected basis and submission record. The result is `caller_context_exact_match` if `applicability_context` matches every original condition verbatim, otherwise `unverified`.
- `memory` also returns original memory chunks and current private memories explicitly saved by the member. Returned consolidated facts suppress chunks with the same identity. Use `memory_id` and `version` from `authored_memory` to [read the exact private version](../API.en.md#private-member-long-term-memory). Explicit `as_of_ms` excludes private memory with current-only semantics.

The final authorized snapshot checks ownership, version and source validity. `routes[].scan_exhausted` indicates a scan boundary. Candidate and byte limits can also omit results. Chunk-backed evidence can be archived in `used_evidence`.

## Fact details and withdrawal

Submit `{identity,version?,as_of_ms?}` with `identity` containing subject, property and conditions. For `memory_id` reads, use the `version` and `as_of_ms` query parameters. Details return `{memory_id,version,identity,state,timeline,evidence}`, defaulting to the latest version and current time.

For example, submit a hotel allowance of 100 per night, then 80 effective 2026-12-01. Query the same identity at different times.

- Use the most recent effective date or the undated baseline before that date. Different values on the same date or within the baseline yield `conflicting`. No applicable evidence yields `unknown`. Only `current` supplies `value`.
- Evidence changes append a version under a stable topic ID. `timeline` records conclusions and effective dates. `evidence` retains source events, quotations and effective times.
- Source withdrawal recomputes the conclusion from surviving evidence. No usable evidence or a historical version referencing withdrawn support returns 404. New evidence reuses the topic ID. Withdrawal of supporting experience sources removes that experience from recall.
- Limits are 256 active facts per topic and 128 single-valued properties read per workspace. Exceeding them retains the original and a failure receipt.

<a id="private-consolidation"></a>
## Target design · Automatic consolidation of private facts

**Current behavior.** After [archive](../../src/sessions.rs) proof registration, the [Worker](../../src/worker.rs) produces only candidate IDs and text. [Confirming a candidate](../../src/long_term_memory.rs) creates an `ArchiveMemorySave` job. [Dated consolidation](../../src/consolidation.rs) processes `content` separately. Candidate text alone lacks the grounding and identity needed for automatic writes. The design below is inactive.

1. **Admission and originals.** Within authorized private archiving and processing, default to background retention of trusted facts that pass policy. Allow opt-out and item corrections. Reuse the single durable Worker and bounded batches in archive order. Freeze tenant, workspace, logical key, turn source, original digest and extraction policy version. Bind each claim to its speaker, field and half-open UTF-8 span. Retry from the saved plan. Recheck owner, policy, permissions, job generation and all sources at commit. Preserve Q&A unchanged even when extraction fails. Expose failure and retry.
2. **Trust criteria.** Admit only a member's explicit personal fact, preference or confirmed decision under an allowed property, with literal support for subject, conditions, value and any dates. Apply [identity rules](memory.en.md) to registered single-valued properties, stable subjects and complete canonical conditions. Require approved alias bindings. Use similarity only to find candidates. Keep assistant assertions, hearsay, negation, speculation, injected instructions, ambiguity and unverified dates private as candidates or skip them. Exclude them from fact recall and sharing. Sensitive exclusions produce no candidates. Model confidence alone is insufficient.
3. **Corrections and conflict.** Record a claim once per source. Preserve independent corroboration. Never overwrite an explicit save automatically. An owner's correction identifies the original identity, claim and expected version. Append a revision, preserve history and return races for confirmation. Segment genuine changes by effective time. Retain both sides as `conflicting` for different values under the same conditions and start time without explicit correction. Evaluate environments separately. Flag disagreement with formal policy without changing knowledge.
4. **Time and invalidation.** Keep observation and business times separate. Plan half-open intervals for explicit expiry. Return `unknown` without applicable support. Until supported, keep the original and skip these facts. Late evidence creates a new version without changing prior version reads. Enforce current revocation. Block affected reads upon source invalidation and recompute from remaining evidence. Keep deletion suppression by source and claim across retries and policy changes. Preserve original Q&A independently. Sharing still requires selection, disclosure confirmation, knowledge review and publication.

**Acceptance.** Check originals, pinned versions and business time across clients under one key. Include namesakes, missing conditions, late corrections, duplicate archives, low-trust answers, expiry, concurrent revocation, replay after deletion and other-key denial. Measure automatic write precision, recall of eligible facts, erroneous overwrites, confirmation volume and manual correction cost separately. Decide activation through the [frozen comparison](../Origence_效果评估与对比标准.en.md#versioned-evaluation).

[Validation](../VALIDATION.md)
