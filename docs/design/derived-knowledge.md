# Knowledge management and evolution · From originals to reusable claims

**English** · [简体中文](derived-knowledge.zh-CN.md)

## Formal knowledge workflow

Agents need verifiable current rules. Originals establish what the material says. Published versions select current text. Scope and business effective dates determine applicability. Private memory and Skills can cite a rule but cannot change it. Existing interfaces support the following workflow.

1. **Capture changes.** Select a named library and submit directly or run [manual directory sync](../API.en.md#manual-directory-sync) incrementally for Text, Markdown and PDFs with text layers. Preserve originals, hashes, parser and locators. Identical bytes skip publication. Paths are stable within a binding. Renames and missing files require review and cannot imply withdrawal. [Sync implementation](../../tools/directory_sync.py)
2. **Approve and activate.** Libraries allow direct writes by default. Select [required review](../API.en.md#knowledge-review) for pilot policies. Update the same `asset_id` with `expected_version`. Review changes and applicability labels, renew approval after edits, explicitly publish and wait for final commit. Reread and review after a race or policy change. Failure leaves the current version in place. Similarity hints cannot adjudicate conflicts. Distinguish publication from effective dates. Check dates and authorized originals for future, expired or unclear rules. Do not assume scheduled activation. [Publication checks](../../src/worker/knowledge_review.rs)
3. **Deliver and revise.** Scope the [knowledge route](../contracts/evidence-bundle.md#context-plan) by library and conditions. Read back the exact version, source, page or byte range. A complete group must support the entire qualified claim. [Wiki compiler](../../src/wiki_compile.rs) quote checks cannot establish semantic correctness. Investigate bad citations against originals. Revise erroneous originals or disable or repair affected derivations when only they are wrong. Retest with before-and-after citations. Never turn conversation text directly into policy.

### P0 · Independent task acceptance (pending)

Use the same library and ID in the [shared holdout](../Origence_效果评估与对比标准.en.md#versioned-evaluation). Publish a v1 limit of 100 and update the same scope to an effective v2 limit of 80. Drafts and losing concurrent submissions cannot displace the current version. A fresh agent session must cite the correct delivered v2 clause and complete the review. Guessing the amount fails. Reserve v1 for still-authorized pinned history. After withdrawing the sole source for v2, the next authorization check must suppress that clause and dependent Wiki and one-hop evidence without waiting for a rebuild or falling back to v1. Abstain if no valid alternative remains.

Record current version hits, complete supporting quotations, stale use, withdrawal residue and task outcomes per case. Compare rescues, regressions and rebuild cost for Wiki or one-hop separately only if original retrieval repeatedly misses cross-passage conclusions or declared relationships. Require actual blocked material before adding a format or sync source.

## Existing derivation lifecycle

The original publication is authoritative. Unconfigured Wiki and graph policies each default to enabled at revision 0 for every named library. A configured policy takes precedence. A default is persisted on first use in the publication transaction alongside its build job. Existing documents enroll when a new version is published. Derived features require the full derived schema. An existing instance whose schema differs only by the absence of all derived tables and indexes can start with its original database and continue serving originals and ordinary jobs. Its derived administration and status endpoints return 503, and derived retrieval yields no candidates. Startup performs no migration.

| Operation | Authority and ordering |
|---|---|
| Configure | Only the deployment administrator for the selected workspace may PUT an expected policy revision and an idempotency key. Each library and kind has a separate monotonically increasing revision. Changing or disabling a recipe invalidates its old epoch immediately. |
| Publish an original | After native publication, the existing final SQLite transaction records the new current version and at most one build job per enabled kind in the existing queue. An indexed dependency check can also enqueue a small planning job. A rollback leaves neither a new current source nor its job. |
| Plan | A cause and owner identify one build in one library, kind and policy epoch. Reverse edges are indexed by source asset, event and file. Planning reads at most 17 dependency rows per page and commits work for 16 owners plus a continuation. Causes are idempotent. |
| Build | A random generation UUID is the ordinary durable job ID. The claim pins library, kind, recipe, policy revision, owner asset, published version and source event. A named library has one independently replaceable shard per contributing asset and kind. A query reads these active shard pointers in the same authority transaction. The first implementation has no full-library rebuild. |
| Activate | The compiler runs outside SQLite. The worker checks exact source identity, native chunk bytes, locator and UTF-8 excerpt digest. A fresh write transaction checks the claim, desired generation, epoch, input version and all supports, stores the immutable manifest and digest, replaces the lookup and reverse index, switches the shard pointer and settles the job. A switch failure rolls back the entire projection transaction. The earlier original remains published. |
| Deliver | Up to 8 bounded lookup terms select up to 16 units. Every unit is one claim or one relation. The reader must have one complete group of sources. Every source in that group must be a current, readable knowledge chunk in the named library matching all requested applicability dimensions. The adapter receives the exact original excerpts to budget alongside its text. Native reads take place between two checked SQLite snapshots. The final snapshot revalidates the current key, active generation, policy, source identity and labels. A superseded, withdrawn or inaccessible proof cannot authorize a unit. |
| Restore | Crash-abandoned claims use normal queue recovery. At startup each active manifest digest and lookup membership is checked in bounded batches. An incomplete restored shard loses its active pointer and reports degraded; earlier generations are never reactivated. The ordinary source remains retrievable if its own authority and storage are valid. |

The ordinary HTTP/MCP Search, Resolve and Bundle inputs and default hybrid components keep their existing meanings. The isolated adapters use `Service::derived_evidence` with an explicit library and kind. The optional projection returns only an authorized complete support group with original bytes. On an empty result the caller retains the ordinary authorized original search. Authorization errors propagate. A derived candidate or a model response alone never counts as delivered evidence.

## Operation and budget

The administrator sends `PUT /admin/deployment/workspaces/{workspace}/knowledge-bases/{library}/derived/wiki` with an Idempotency-Key. Disabling the default Wiki uses `{"expected_revision":0,"enabled":false,"recipe":"wiki-claims:v1"}`. Graph uses its own kind and revision. Use the current revision to change a configured policy. Re-enabling starts another epoch. An installed compiler must implement that exact recipe. Use `GET /v1/knowledge-bases/{library}/derived/{kind}` for policy or add `?asset_id=...` for authorized shard state and the corresponding job. States distinguish disabled, idle, pending, building, ready, failed, degraded and superseded. Ready describes the sealed manifest; actual delivery still checks every source. Original job and receipt remain separate.

Each build accepts at most 32 units, 128 total source references, 8 lookup keys per unit, 4 independent groups per unit and 8 required proofs per group. A reference spans up to 8192 UTF-8 bytes. Manifest JSON is limited to 128 KiB. The single existing worker prioritizes ordinary jobs when claiming; an already running compiler has a 20-second cooperative timeout. Blocking compiler work must use the established bounded model and parsing facilities. This timeout is not an OS execution limit. One pending generation may supersede another, with an explicit superseded receipt. The adapter owns its bounded kernel, model accounting and output semantics. Compaction of historical derived manifests, an enterprise cost envelope, real model quality and production rollout remain outside this isolated test.

The SQLite manifest and its index are committed together. Original chunk bytes come from AnySeek and are verified in both deployment modes. A future separate Wiki or graph index must supply a durable write receipt and complete restore reconciliation before its membership can count as active. The common layer does not assume such an index exists. No production endpoint opts default search into these projections.

## Explicit repair and adapter inputs

A deployment administrator can rebuild one observed source with `POST /admin/deployment/workspaces/{workspace}/knowledge-bases/{library}/derived/{kind}/rebuild`, an Idempotency-Key, and `{"asset_id":"…","version":2,"source_event_id":"…","expected_policy_revision":1}`. A damaged active generation remains suppressed until the new job commits a fresh generation. A source that predates the epoch and has never been enrolled cannot be selected. A repeated command returns the same job. Index, dependency membership and the sealed job receipt are checked on reopen.

Trusted compilers can use `Service::derived_input_passages` for an exact current version enrolled in the same epoch, including a second document. The returned title, approved applicability labels, bytes and chunk-local proof share the final authority check. A query inspects at most 32 candidate units and 256 support references before emitting its requested maximum of 16 units. An exhausted lookup window makes no claim of completeness.

Adapters must be registered on the Service before the router and worker clone it. The shared layer can be verified with a synthetic compiler and the original AnySeek store. That test does not establish automatic Wiki quality, relationship semantics or an Agent task gain.

## Explicit Wiki topic navigation

Both host modes register the default recipes `wiki-claims:v1` and `declared-one-hop-v1`. Wiki uses the configured extraction model to generate claims with original quotes. Graph builds one-hop relations from `@relation` declarations in the document. To include graph evidence in Resolve or Bundle, send `one_hop_graph: true`.

In the console, select a named library on the Knowledge page to open Wiki or Graph.
Members use `/v1/knowledge-bases/{library}`. Deployment administrators use
`/admin/deployment/workspaces/{workspace}/knowledge-bases/{library}`.
All three read-only POST routes accept `applicability_labels` and verify current access and citations.

| Relative path | Request and response |
|---|---|
| `/wiki/topics` | Optional case-sensitive `prefix`. Returns `{"topics":[...]}` after considering up to 16 candidate names and verifying up to 32 candidate claims. A name appears only when at least one claim has deliverable citations. |
| `/wiki/topic` | Exact `topic` and optional `limit` (eight by default, at most 16 claims). |
| `/graph/one-hop` | Entity name as `query`. Returns `{"relations":[...]}` with up to four directed relations, their generations and original quotes. Select an endpoint to look up its own neighbors. The read uses verified relation records directly. |

For an authenticated member, `POST /v1/knowledge-bases/{library}/wiki/topic` accepts
`{"topic":"ticket","limit":8,"applicability_labels":{"region":["cn"]}}`.
Topic selection is exact. Each returned claim contains its statement, stable
claim ID, generation, effective applicability labels, and one complete group of
current original quotes with immutable file/chunk location and byte ranges.
`bounded_topic_candidates` does not imply complete coverage; `no_verified_claims`
is not evidence that the original does not exist. Continue using original search
for coverage and when no authoritative Wiki result is available.

One trigger batch may inspect two candidate topics in the current named library,
check no more than two further source publications, and issue one follow-up
model call. Only current publications enrolled in that policy revision can
contribute. Out-of-library or pre-epoch sources cannot join; a keyword candidate is not proof of relevance. Withdrawal
uses the shared dependency index to plan its affected source shards and exact
authority checks to suppress unsupported claims immediately, independent of
worker progress. The current bounded implementation does not guarantee discovery
of every topic, and regenerates a whole affected shard, not each claim separately.
