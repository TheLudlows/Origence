# Origence · Current verification

**English** · [简体中文](VALIDATION.md)

The latest local verification was 2026-12-04. Each section identifies its exact source revision. The 2026-11-17 records are synchronized to main [`92258fc`](https://github.com/TheLudlows/Origence/commit/92258fc578bbdb1c21ca949ddbbcfb1729a5813a). The latest local results appear first. Historical results apply only to their listed revisions and do not describe current CI. See [STATUS](STATUS.en.md) for capabilities and follow-up work. This page records evidence and limits.

## 2026-12-04 · Default administrator sign-in for the local console

Baseline `ead454b`. On Windows with Node.js 24.15.0, `npm --prefix ui run check` and `npm --prefix ui test` passed, including all 30 tests. The new process test covers loading the selected instance key on direct startup, signing in with the fixed password without an account database, and opting out of automatic configuration. Existing tests cover rejection of the fixed password on wildcard listeners, public origins, and remote APIs.

On Windows, the rebuilt UI connected to a real embedded Origence instance and passed administrator sign-in, session reload, and the proxied readiness check. An isolated `origence-deploy` smoke test with synthetic data verified administrator and workspace-Key-only sign-in and uninstalled both test deployments. Rust 1.98.0 MSVC passed `cargo fmt --all -- --check` and `cargo clippy --locked --offline --all-targets -j 4 -- -D warnings`. This verification did not cover Linux or the installer's Agent flows.

After rebasing onto `599e46d`, Rust formatting, strict all-target Clippy, `npm run check`, and all 30 UI tests passed again on Windows. The UI checks ran against a temporary copy.

## 2026-12-04 · Workspace member Keys and deployment administration (#225)

Baseline `ead454bcdffbd29b25eebd0eb1a3881cadc51598`. Two independent members coexist in one workspace. Rotation retains the member archive and idempotency identity. Revoking one member leaves other members active. They share published knowledge and explicitly retained memory, with private archives, feedback, candidates and unpublished attachments separated. The deployment administrator can inspect archives, feedback, extraction candidates, attachments and Skill drafts. Ordinary Keys cannot fetch an approved release from a different workspace by ID. A deterministic model pause verifies that a revocation blocks in-flight delivery and publication.

`cargo test --locked --offline --lib --test local -- --test-threads=4` passed 211 unit and 197 integration tests. Formatting and strict all-target Clippy passed for default and SQLite-only features. `npm --prefix ui test` passed 29 tests. The real-host Chromium script `ui/scripts/check-key-management-browser.cjs` passed, including issuance, selective revocation, self-rotation, two members signing into the same workspace to read common knowledge and separate archives, and administrative Skill draft inspection. The synthetic console browser suite passed all five flows.

`tools/mcp_smoke.py` and `tools/private_archive_smoke.py` passed against real embedded and standalone HTTP AnySeek. Paired same-version restore preserved old credential invalidation and separate archives for members in the same workspace. `tools/anyseek_smoke.py --embedded` passed. Data, models and client inputs were synthetic. Production migration, a live client pilot and local Windows verification were outside this run.

## 2026-12-04 · Workspace knowledge libraries and default retrieval (#216 P2)

Baseline `535a7a9a47adbc263c00d157fceb34eec1226257`. Separate keys for two workspaces in one tenant kept Search, Resolve and Context Bundle scoped after a shared release was approved. Catalog and explicit read checks still gate on publication state. A concurrent withdrawal fences an in-flight explicit read. An invalid shared body fails its explicit read and leaves workspace retrieval available.

`cargo test --locked --offline --lib --test local -- --test-threads=4` passed 211 unit and 197 integration tests. Formatting and strict all-target Clippy passed for default and SQLite-only features. `npm --prefix ui test` passed 29 tests. The synthetic Chromium acceptance covered the workspace knowledge sidebar, shared links, administrator review and withdrawal. `tools/mcp_smoke.py` passed against embedded and standalone HTTP AnySeek and exercised explicit shared reads and all three default retrieval routes.

The same synthetic fixture was extended from `5597c81` with an empty workspace in another tenant. Its key received HTTP 200 and pinned v1 for an explicit read of the approved release, then HTTP 404 after withdrawal. Search, Resolve and Context Bundle returned no hits in that workspace while the release was approved. The existing same-tenant checks still verified local hits in the populated workspace. `cargo test --locked --offline --test local global_knowledge:: -- --test-threads=4` passed one test.

## 2026-12-04 · Retire legacy memory writes (#216 P1)

Baseline `b507f7a633436afd4d637da049d190ae19d7c44c`. Synthetic checks against the real embedded and standalone HTTP AnySeek backends returned 404 for all three retired routes. Identified writes, confirmed semantic writes and semantic capture published over HTTP. Retain published through MCP. Semantic capture preserved a separate conflict while the original fact stayed at version 1. Resolve returned the published asset's source.

Both modes produced two private archive candidates and workspace Search hit counts of 0 before confirmation, 1 after one confirmation, and 0 after withdrawal. Concurrent confirmation reused one publication job, and the original archive remained readable. The existing HTTP archive, recovery and restore smoke passed. Inputs and model responses were synthetic.

Strict all-target Clippy with default and SQLite-only features, formatting, `cargo test --locked --offline --lib --test local -- --test-threads=4` (211 unit and 198 integration tests), and `npm --prefix ui test` (29 tests) passed. `tools/smoke.py` and `tools/mcp_smoke.py` passed against standalone AnySeek.

## 2026-12-04 · Private archive candidates and explicit Retain (#216 P1)

Baseline `9e3fa57e5f6634e24ff76988f0303d5d2141876d`. The fixed synthetic model produced two candidates for one turn with the embedded SDK and standalone HTTP AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`. Completed extraction returned zero workspace hits. After explicit MCP confirmation, Search and Context Bundle in a fresh session found one hit, and the unselected candidate remained absent. Concurrent HTTP retries returned the same receipt. Two archived turns produced two extraction jobs, and confirmation created one publication job. Source withdrawal reduced hits to zero and preserved the original turn.

After an injected model failure, the original turn remained readable and the second model call completed the same job. A different workspace, a different logical key, and the deployment administrator were denied candidate access. Supported credential rotation kept the original logical key and receipt. For the distinct-logical-key check, an offline synthetic database replaced the active key while preserving the one-active-key constraint. Verification used synthetic data and fixed model responses. Live model quality and production load remain unmeasured.

`cargo fmt --all -- --check`, strict all-target Clippy with default and SQLite-only features, `cargo test --locked --offline --test local -- --test-threads=4` (198 tests), `tools/mcp_smoke.py` against standalone AnySeek, and `npm --prefix ui test` (29 tests) passed. `CHROMIUM=/usr/bin/chromium node ui/scripts/check-console-session-browser.cjs` also exercised deployment inspection of the original archive and withdrawal of the separate retained source.

## 2026-12-04 · Submit feedback-based Learning through Retain (#216 P1)

The baseline is `9e3fa57e5f6634e24ff76988f0303d5d2141876d`. Explicit HTTP and MCP Retain requests share one admission path. The retired session Improve POST returns 404. `GET /v1/improvements/{id}` continues to serve job status.

- `cargo fmt --all -- --check` and `cargo clippy --locked --offline --all-targets -j 2 -- -D warnings` passed. `cargo test --locked --offline --test local learning_loop:: -- --test-threads=2` passed 23 tests, and `cargo test --locked --offline --test local -- --test-threads=4` passed all 198 tests. Coverage includes HTTP, MCP and Rust library receipt reuse, payload conflicts, frozen feedback, workspace isolation, recovery, publication, withdrawal, and Learning as Skill evidence.
- Fresh synthetic databases used the real Origence binary with the embedded SDK and standalone HTTP AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`. Both exercised cross-protocol idempotency, conflict, publication and recall for direct Retain, the retired route, unauthorized access, a missing extraction model, and preservation of the original archive. Successful feedback distillation used fixed model responses. Live model quality and production load were outside verification.
- Both real AnySeek modes used the same `seedalpha` query in hybrid mode with summaries disabled. The fixture has a memory with more lexical matches and a stronger vector match and a knowledge source with one-hop evidence. At 4,000 bytes, Resolve with graph on/off and Context Bundle return the same two chunks and source locators. The graph branch moves the knowledge chunk to first place in Resolve. At 235 bytes, Resolve with graph off retains the memory (228 bytes), and graph on retains the knowledge (190 bytes). No graph citation fits in the rendered text, while the graph field still contains two edges. Context Bundle renders neither chunk at this budget. Withdrawal leaves only the memory in both endpoints. This fixture demonstrates why Resolve needs a separate migration decision.
- The existing long-term-memory fixture covers all three citation types through MCP. A published Learning chunk round-trips with its exact version and locator. A consolidated fact ID or a private session turn ID submitted as a chunk is rejected. A turn with `evidence_use=unknown` and an empty `used_evidence` list still accepts feedback. Improve accounts for it as `evidence_use_unknown` without another proposal-model call.

## 2026-12-04 · Run backend retirement and session archiving (#216 P0)

The baseline is `377a02663b9306f1198a06cb9a332d7ec4dedcee`, which includes the retirement inventory. The owner confirmed that there was no live deployment, external Run caller, or Run evidence requiring retention. Verification used fresh synthetic databases and their copies. Startup rejects the retired Run schema, and the regression checks that the file bytes are identical after rejection.

- `cargo fmt --all -- --check` and strict all-target Clippy with default features and `--no-default-features --features sqlite` passed. `cargo test --locked --offline --lib --test local --test skill-workflow --no-fail-fast -j 2` passed 420 tests covering retired routes, pinned Skill sources, review and withdrawal, authorization, backup, and restore.
- `tools/anyseek_smoke.py` and `tools/private_archive_smoke.py` passed with the embedded SDK and the standalone HTTP AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`. The standalone fixture also passed `tools/mcp_smoke.py` and `tools/ui_smoke.py`. Withdrawal during native ranking invalidates the in-flight Context request with a 503. A new request keeps only the remaining authorized private evidence. The HTTP PDF regression checks Context citations against the published source, page and byte locator, and original file.
- The installed Hook commands for both plugins passed with synthetic input. Each AnySeek mode was exercised through MCP with fixed model responses, covering archive, exactly-once extraction, recall in a separate session after restart, and the original turn remaining readable after extraction failed. Four Node Hook, six Python tooling, 44 offline evaluation, and 52 pilot fixture tests passed. Live model quality and production load were outside verification.
- The full Windows lifecycle suite reproduced the first Codex prompt timeout. With the single authorized `/v1/session` request, the server handler completed in 10 ms, and the Hook's `fetch` timed out after 2,113 ms while waiting for headers. The Hook uses Node's native HTTP/TLS requests with the two-second budget, scope checks, bounded responses, and redirects disabled. See the candidate PR's regular CI for its Windows result. [Original flow diagnostic](https://github.com/TheLudlows/Origence/actions/runs/47245766226/job/144748527038) · [Response phase diagnostic](https://github.com/TheLudlows/Origence/actions/runs/47249512564/job/144761325985)

## 2026-12-03 · Read-only Run retirement inventory (#216)

The source inventory uses the client and Console boundary of #217 and the registered Rust routes and SQLite schema. `python3 -B -m unittest discover -s tools -p 'test_*.py' -v` passed. A synthetic backup covered current and superseded revisions, isolated workspace counts, frozen package sources, withdrawal, and rejection of adjacent WAL files. The reader left the fixture bytes intact. Deployment callers and Skill dependencies had yet to be confirmed at the time of this inventory. See the [inventory and retirement gate](contracts/runs.md#run-retirement-inventory).

<a id="anyseek-native-group-withdrawal"></a>
## 2026-12-03 · Native partial group CAS withdrawal (#214)

Origence baseline `a4f9e8ad410b8c4dfff42d870fa6c99200f79e72`. The embedded SDK and standalone fixture both pin AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`, which includes [native withdrawal](https://github.com/TheLudlows/anyseek/pull/299) and the [explicit pre-admission backend error](https://github.com/TheLudlows/anyseek/pull/300). Verification used fresh synthetic Linux roots. Cleanup verifies candidates and the version in one group read and protects the graph anchor. Local collections without archiving use native withdrawal. The explicit `group_withdrawal_unsupported` response selects whole-group replacement at the original version.

Each arm removed one chunk from the same seeded 64-member snapshot. A loopback proxy measured request bodies through the actual Origence standalone cleanup, and WAL growth includes the frame header. The unarchived collection took three collection requests. Its mutation body was 305 bytes and appended one 759-byte tombstone frame. The archive-enrolled collection took four requests. It explicitly refused a 305-byte native request before accepting a 340,244-byte replacement. Only the replacement appended to the WAL, adding 355,019 bytes. The retained content was readable on reopen, and repeating cleanup added no WAL bytes on either backend. This is one synthetic snapshot comparison. The runner, probe, and data are available in the outer workspace under `origence-202-evidence/p214_origence_archive_probe.py`, `p214_archive_probe.rs`, and `p214_origence_native_archive_ab.json`.

- Rust 1.98.0 passed all 228 tests in `cargo test --locked --offline --lib -j 3`. Embedded cleanup covers a stale CAS, graph-anchor protection, exact retained rows, and retry after reopen. `tools/anyseek_smoke.py --embedded --binary <origence>` also passed publication, replay, and restart. Formatting and strict all-target Clippy passed with default and host-only features.
- `cargo test --locked --offline --no-default-features --features host --test anyseek -j 3` passed seven tests. `tools/anyseek_smoke.py --anyseek-binary <anyseek_server> --cargo-tests` passed eight standalone HTTP contracts with a real engine. The fixture also passed the HTTP and MCP smoke. A competing write after the group read made cleanup return 409. On a committed withdrawal with a lost receipt, the next cleanup confirmed the member was absent without rewriting the group. A generic `rejected` response did not trigger replacement.
- AnySeek passed 30 tests with two existing ignored cases in `cargo +1.99.1 test --locked --offline -p anyseek --lib --no-default-features -j 3 group -- --test-threads=2`. An archive-enrolled partition and a remote object fixture both declined native withdrawal before mutation. Real S3, native Windows, and production load were outside this verification.

`scripts/record_service_smoke.py --server <anyseek_server> --section base` also passed against that engine, including backup restore and original receipt replay after partial withdrawal.

<a id="anyseek-publication-group-cut"></a>
## 2026-12-03 · Group reads for regular publication recovery and cleanup (#202 P1.7)

Origence baseline `f20d1a329c66cc38545a79cb4b3219ea631e5353`. The embedded SDK and standalone service pin AnySeek `76ee730a8b8be6cf179b3dbddb6b814ea81fa12f`. Regular publication verifies the complete membership against the saved input. The group version and members come from one `group/read`. Cleanup still discovers candidates in a query, verifies that they belong to the group, and atomically replaces the group with its retained members under the snapshot version.

Linux verification used fresh synthetic data. The real AnySeek HTTP service committed the first write before the proxy dropped its receipt. Retrying with an old operation epoch issued one group read and made no replacement request. Cleanup issued a discovery query, one group read, and one group replacement. The proxy committed a competing write after the group read and before replacement. The stale CAS returned 409. The published record remained readable, and cleanup retried successfully from the new cut. Service reopen recovery, vector retention after partial withdrawal, body and graph validation, and tenant isolation also passed.

- `cargo test --locked --offline --no-default-features --features host --test anyseek -j 2` passed seven protocol tests. `tools/anyseek_smoke.py --anyseek-binary <anyseek_server> --cargo-tests --binary <host>` passed eight real-engine contracts and the HTTP/MCP smoke.
- The default build passed all 228 tests in `cargo test --locked --offline --lib -j 2`, including the embedded vector and graph group regression. It passed `tools/anyseek_smoke.py --embedded --binary <origence>`, and `tools/private_archive_smoke.py` passed in both modes. Formatting and strict all-target Clippy passed with default, host-only, SQLite-only, and no default features.
- `cargo test --locked --offline --test local -j 2` passed all 211 tests. In the first Linux CI run, the two vector identity regressions used a fixture that seeded a group version but still reported a visible sequence of zero. The fixture now tracks the publication cut for both direct seeding and HTTP commits while preserving the HTTP write-attempt assertions. Both previously failing tests and eight production storage regressions passed.
- Group reads still return complete members. Reducing readback bytes requires a complete content digest tied to the group version. Native partial withdrawal requires a group CAS deletion protocol. Native Windows, real S3, and production load were outside this run.

<a id="anyseek-private-page-group-read"></a>
## 2026-12-03 · Batched private-session paging (#202 P1.6)

Based on Origence [#208](https://github.com/TheLudlows/Origence/pull/208) at `9c471b3c832ca952d704cbf0db00373a3398ea7e`, with AnySeek `6f2107797277a645767d66983f239763be0a0c19`. Paging keeps directory order and its cursor. Each batch has its own cut and includes up to 16 groups. A rejected multi-group read is split in order. A rejected single group, malformed results, or an authorization failure fails the page. A group withdrawn after the directory read is omitted, and the cursor advances through the last directory entry checked.

The real `GET /v1/sessions/{session}/turns` route on Linux passed in embedded and standalone modes with 17 small turns and a page of 11 synthetic turns whose bodies exceed 8 MiB. The standalone service saw a 16-group batch and returned the tail turn. The over-8-MiB group read returned 400, followed by successful reads of five and six groups. An out-of-order group response produced 503. A real group withdrawal on the synthetic collection after the directory read and before group readback omitted that turn while preserving `next_after`.

After #208 landed, the tests were repeated on main `66d6d94`. Formatting, 15 session regressions, and private archive smoke tests in both modes passed. To reproduce, run `tools/private_archive_smoke.py --binary <origence>` and add `--anyseek-binary <anyseek_server>` for standalone mode. The local run used synthetic directories. Native Windows and real S3 were outside its scope.

<a id="anyseek-private-turn-group-read"></a>
## 2026-12-03 · Private turn group read (#202 P1.6)

Origence baseline `34beaf0cd5ee1a3b1e2112be8aa53ddb63576d1e`. The embedded SDK and standalone HTTP service use the AnySeek [#296](https://github.com/TheLudlows/anyseek/pull/296) merge commit `6f2107797277a645767d66983f239763be0a0c19`. Only the AnySeek source revision changes in `Cargo.lock`. The `host`-only dependency tree excludes the embedded SDK.

A real `GET /v1/sessions/{session}/turns/{turn}` issues one group read in place of two group-version requests and one body query. Collection configuration validation still runs separately. Body and projection membership, source, sequence, digest, tenant authorization, and final authority validation still apply. Paging keeps directory order and reads one turn at a time.

Linux builds used Rust 1.98.0 for Origence and 1.99.1 for the standalone engine built from the merge commit. `cargo fmt --all -- --check` and `cargo clippy --locked --offline --all-targets -j 2 -- -D warnings` passed with default features and with `--no-default-features --features host`. Targeted `session_feedback::` (15), `mcp_runs::` (3), and `native_archive_orders_and_recovers_groups` (1) tests all passed.

On fresh synthetic directories, `tools/private_archive_smoke.py --binary <origence>` passed with the embedded SDK. The standalone test with `--anyseek-binary <anyseek_server>` also passed. Coverage includes reopening and paired same-version backup and restore. HTTP assertions cover incorrect group identities or cuts, missing groups and members, corrupt content, lost-response recovery, workspace key rotation, and dependency withdrawal. Ordinary CI runs both smoke tests. Native Windows and real S3 were outside this local run.

<a id="anyseek-cold-config-p19"></a>
## 2026-12-03 · Local cold collection configuration validation (#202 P1.9)

Origence baseline `66d6d948066ed1928f88215147ab67c803236f6b`. The embedded SDK and standalone HTTP fixture both use AnySeek [#298](https://github.com/TheLudlows/anyseek/pull/298) merge commit `76ee730a8b8be6cf179b3dbddb6b814ea81fa12f`. Only the AnySeek source revision changes in `Cargo.lock`.

Linux loopback tests used fresh synthetic data directories. All 10 standalone HTTP and 5 embedded probe cases passed. Replacing the disk partition while retaining the original Catalog made standalone Info, point reads, and Origence readiness return 503. Embedded startup refused the mismatch. Restoring the original partition recovered readiness and published asset reads to 200. Standalone mode continued to reject missing partitions, missing or damaged committed WAL, and damaged checkpoints or selected index components. An invalid unreferenced segment did not affect readiness. The external `origence-202-evidence/` directory retains `p19_cold_authority.py --fixed` and `p19_cold_authority_merged.json`.

Origence used Rust 1.98.0 and the standalone engine used Rust 1.99.1. `cargo fmt --all -- --check` passed. `cargo clippy --locked --offline --all-targets -j 2 -- -D warnings` passed with default features and with `--no-default-features --features host`. The `host` dependency tree excludes the embedded SDK. `python3 -B tools/private_archive_smoke.py --binary <origence>` passed in embedded mode and with `--anyseek-binary <anyseek_server>` in standalone mode. Native Windows, real S3, and startup performance were outside the local run.

<a id="anyseek-cold-open-phases-p19"></a>
### Cold-open phase measurements

Origence `a6f9cc0e2866ab26653a5b65d0eb70c91025ca63` and AnySeek `76ee730a8b8be6cf179b3dbddb6b814ea81fa12f`. Each workspace published three synthetic memories through the application and sealed a checkpoint. Each Linux loopback round used a fresh copy and restarted processes while retaining the OS page cache. Each stock mode and workload ran four times. Origence startup timing began after standalone Live succeeded. The first search is the first keyword query after readiness. Times are medians in milliseconds.

| Mode | Workspaces | First readiness | Host / engine RSS (MiB) | First / subsequent search |
| --- | ---: | ---: | ---: | ---: |
| Standalone HTTP | 2 | 503 | 39.0 / 43.4 | 1013 / 46 |
| Standalone HTTP | 8 | 1834 | 38.5 / 45.3 | 984 / 45 |
| Embedded | 2 | 447 | 67.3 / in process | 1049 / 48 |
| Embedded | 8 | 1503 | 69.0 / in process | 937 / 37 |

Standalone mode issued 6 and 24 Info requests before first readiness. Each collection cold-opened once. A separate HTTP A–B–B–A comparison used identical timing probes with four runs per variant and changed only the optimization level of the SHA-256 dependency. The eight workspaces selected 57,779,984 bytes across index packages, including 57,671,680 bytes in `metadata.bin`. Search hit signatures matched across both variants.

| Eight workspaces | Default debug build | Only SHA-256 dependency optimized |
| --- | ---: | ---: |
| Selected package file authentication | 1204.55 | 52.89 |
| Index reader open | 25.92 | 31.40 |
| Empty tail initialization | 163.67 | 165.03 |
| Total Record cold open | 1510.56 | 321.62 |
| Origence first readiness | 1785.06 | 567.85 |

The controlled build comparison identifies costs in the debug build. Release measurements follow below. Both real entry points passed all 10 standalone and five embedded fault and recovery probes. The timing and optimized SHA-256 standalone builds continued to reject same-length corruption and configuration mismatches. The external `origence-202-evidence/` directory retains the rerun script, timing patch, and JSON. Physical cold-cache behavior, real S3, and formal NVMe acceptance were outside this run.

#### Release experiment for deferring the empty tail

The source baselines are the same as above. Origence used the `host` release build with Rust 1.98.0, and the standalone AnySeek engine used Rust 1.99.1. Both used their repository's default release profile. A/B used the same instrumented AnySeek binary and changed only the deferral switch. The probe applies to a local collection with a sealed checkpoint, no archive, no suffix or derived prefix to recover, and no live TTL entries. Each workload used two independently seeded batches with four runs per variant in each batch, alternating in A–B–B–A order, for eight runs per variant. The same Linux loopback and OS page-cache conditions apply.

| Metric | 2 workspaces, eager → deferred | 8 workspaces, eager → deferred |
| --- | ---: | ---: |
| Origence process start to first readiness (ms) | 114.24 → 77.26 | 360.19 → 232.77 |
| AnySeek start to Live plus Origence readiness (ms) | 124.19 → 86.22 | 368.70 → 252.73 |
| Total Record cold open (ms) | 48.81 → 23.27 | 242.12 → 113.39 |
| Total empty tail initialization (ms) | 26.39 → 0.00 | 123.63 → 0.00 |
| Host / engine RSS (MiB) | 20.61 / 18.25 → 20.34 / 17.63 | 20.69 / 19.03 → 20.62 / 18.47 |
| First / subsequent keyword search (ms) | 277.94 / 20.06 → 230.78 / 19.38 | 193.49 / 19.73 → 185.53 / 19.27 |

Values are medians. Subsequent search uses each run's median of five requests. For eight workspaces, the host readiness medians for the two batches were 340.59 → 245.50 and 415.18 → 231.36 ms. Including engine startup, the corresponding medians were 348.33 → 360.61 and 424.27 → 239.70 ms. Combined startup results varied between batches. Within each batch and workload, hit signatures, Info request counts, and authenticated byte counts matched between variants. Two and eight workspaces authenticated 14,444,996 and 57,779,982 bytes, respectively.

The real HTTP path passed cold reads, an explicit checkpoint before the first write, first group replacement and individual write, concurrent first writes with a single tail install, reopen with a WAL suffix, receipt replay, and rejection of same-length corruption. When tail initialization failed, the WAL bytes were unchanged and retrying the same operation succeeded after restoring directory permissions. The timing-only release baseline reopened the probe's output and returned the same receipts. Deferral moved initialization to the first write. In two functional runs, first group writes spent 14.1 and 35.5 ms initializing the tail, and first individual writes spent 7.9 and 12.6 ms. A group receipt replay preserved the deferred state. An individual receipt replay still initialized the tail while preserving the visible sequence.

The probe is retained in the external `origence-202-evidence/` directory. Production work requires an explicit distinction between a read-only sealed view and a writable tail, installing the tail after an individual write is identified as new, and coverage for background compaction, reclamation, crash recovery, and Windows. This run covered standalone HTTP. Embedded Release, physical cold caches, real S3, and formal NVMe acceptance remain unmeasured. Raw results are in `p19_cold_phases_release_defer.json`, `p19_cold_phases_release_defer_repeat.json`, and `p19_tail_first_write_release_full.json`.

<a id="anyseek-readiness-p19"></a>
## 2026-12-03 · Deduplicate startup and readiness checks (#202 P1.9)

Origence baseline `0067230c6ea6c7384bcedfa8793c1c0bd30b87b2`. Standalone HTTP and the embedded SDK use AnySeek `032faa359cd557122e4f80d40697c5942bad8012`. Startup and each `/health/ready` probe read the required collections and vector profiles from one SQLite snapshot and release it before AnySeek validation. Each validation requests Info once per collection in the union of required and previously admitted collections. Global knowledge, missing collections, configuration drift, and backend health checks remain covered.

Linux x86-64 loopback HTTP A–B–B–A with restarts and an independent copy of the same synthetic fixture per pass. Eight workspaces each publish three records. The OS page cache stays in place. Times are in milliseconds, and p95 and p99 use nearest rank. Bytes count only AnySeek response bodies.

| Repeated readiness | Baseline | Candidate |
| --- | ---: | ---: |
| Successes / attempts | 48 / 48 | 48 / 48 |
| Live / Info per probe | 2 / 24 | 1 / 8 |
| Response bytes per probe | 77,942 | 25,983 |
| p50 / p95 / p99 | 115.701 / 155.581 / 204.483 | 60.882 / 101.694 / 108.430 |

Both binaries returned 503 in all 16 per-collection drift checks and 200 after restoring the response. Between standalone service readiness and first host readiness, each pass went from six Live and 48 Info requests to four Live and 24 Info requests. Time to first readiness was 918–941 versus 949–1,159 ms, first search was 1,044–1,292 versus 955–1,487 ms, and subsequent searches were 36–52 versus 39–84 ms. Search hits were identical. Initial host RSS was 39.3 versus 41.2–41.7 MiB and engine RSS was 104.6–110.7 versus 104.8–110.4 MiB. Two passes per variant give inconclusive startup, search, and RSS measurements. In the pinned engine, Info still opens cold collections. A catalog-only check needs equivalent evidence for missing or damaged collections and configuration drift.

Rust 1.98.0 passed `cargo fmt --all -- --check`, `cargo clippy --locked --offline --all-targets -j 3 -- -D warnings` with default features and with `--no-default-features --features host`, and `cargo test --locked --offline -j 3 --test local` with `production_storage::` (8) and `global_knowledge::` (2). The `host`-only build passed `production_storage::committed_` (2). Both real `tools/anyseek_smoke.py` modes passed, including publication, reads, replay, withdrawal, and reopening. Embedded startup also refused a missing catalog. The host used the candidate binaries and the synthetic workspace fixture used prebuilt binaries from the same baseline. The loopback driver `p19_abba.py` and raw output `p19_abba.json` are in the outer `origence-202-evidence/` directory. Native Windows, physical cold-cache behavior, production workloads, and optional full CI were outside this run.

## 2026-12-02 · Client thread list and archived turns

Windows x86-64, Rust 1.98.0, Node.js 24.15.0, baseline `668bcbf` plus this change.
`cargo +1.98.0 test --locked --offline -j 4 --test local turn_sync::` passed 1 test. A fresh database with embedded AnySeek covers two Codex threads, a Claude Code thread, lost-receipt retry, paging, workspace and deployment administrator permissions, and reads after restart.
`cargo +1.98.0 test --locked --offline -j 4 --lib` passed 228 tests. `cargo +1.98.0 test --locked --offline -j 4 --test local --quiet` passed 211 tests.
`cargo +1.98.0 clippy --locked --offline --all-targets -j 4 -- -D warnings` and `cargo +1.98.0 fmt --all -- --check` passed.
`npm.cmd test` passed 35 tests in an isolated UI build directory, including opening a thread, restoring focus on return, and forwarding the new endpoints. `node --disable-warning=ExperimentalWarning --test tools/plugin-hook.test.mjs` passed 4 tests.
Manual SQLite review verified single-relation catalog queries and scope and source rechecks after body retrieval. This run used fresh databases and left the running database untouched. The Linux and Chromium browser checks were outside this run.

On 2026-12-03, [#205](https://github.com/TheLudlows/Origence/pull/205) was retested on main `a0f076f`. Linux Rust 1.98.0 passed formatting, strict Clippy with default and host-only features, and all 211 `local` tests. Embedded and standalone AnySeek both passed the real MCP smoke, which checked the optional `client_thread` fields and client enum and submitted a threaded archive. Node.js 24.22.1 passed four Hook tests, 35 UI tests, and the Chromium synthetic session flow. A controlled spool lock test verified that a duplicate SessionEnd can finish silently, that later replay sends the same archive, and that unfinished prompts are cleared. Native Windows was outside this local rerun.

<a id="anyseek-issue-202"></a>
## 2026-12-02 · AnySeek retrieval follow-up (#202)

The experiment starts from Origence `a493f806cb919a958ad9d4ca43c67688093a5cc1`. The embedded SDK and standalone fixture both use AnySeek `032faa359cd557122e4f80d40697c5942bad8012`. Checkouts and data directories were created for this experiment.

| Stage | Local commit | Scope |
| --- | --- | --- |
| P0.1 | `2bc2416` | Shared identity preflight for Search summary, body, and exactly matching vector candidates. Vector metadata checks, per-branch ranking, and final authority checks remain. EvidenceBundle's original-chunk routes use their existing candidate reads. |
| P0.2 | `16f476a`, `0dd397c` | Native GET and SDK `get` for a single exact ranked chunk or a single immutable global release chunk. Logical historical reads without a generation and multi-chunk reads use the scoped batch path. The follow-up restores the 30-second embedded waiter deadline. |
| P0.3 | `afea5d2` | Scoring asks for metadata and receives `count_total:null`. Completeness and paging reads keep exact counts. Final batch hydration requests payload and validation fields. The pinned engine still computes its count when `count:false` suppresses the value. |

### Correctness checks

Windows x86-64 MSVC, Rust 1.98.0. The standalone engine was built from the pinned checkout with `cargo +1.98.0 build --locked --no-default-features --bin anyseek_server`.

- At `0dd397c`, `cargo fmt --all -- --check` and `cargo clippy --locked --offline --all-targets -j 4 -- -D warnings` passed. `cargo test --locked --offline --lib -j 4` passed 228 tests. `cargo test --locked --offline --test anyseek -j 4` passed six tests and skipped the eight real-service contracts. Successful and missing SDK point reads were exercised. The run did not force an SDK read to wait for the full deadline.
- The `host`-only `local` target passed the `content_storage` (5), `global_knowledge` (2), and `retrieval_diagnostics` (3) filters. Targeted tests also covered the shared proof count and projection, a duplicate with the wrong vector metadata, and authority changes during content reads.
- At `0dd397c`, `tools/anyseek_smoke.py` with the standalone pinned server passed all eight real-service Rust contracts and the HTTP/MCP smoke. It verified publication, multilingual point reads, wrong generation, exact citations, history, withdrawal, Run replay, and recovery after restart. A final embedded Search smoke also returned the same ordered hit and a single `point` observation across four fresh snapshot runs. Linux was outside this local run.
- The private archive smoke passed paired backup and restore in both modes using the Windows extended-path prefix for snapshot copies. In one earlier standalone run the gated key-rotation check returned 200 instead of its expected 403. A fresh repeat on the same host-only build and a repeat on the final default build passed. The baseline standalone check also passed. The intermittent result remains unexplained. Physical backup media and S3 were outside this run.

### Paired performance check

The local driver publishes the same synthetic corpus once per transport, with 8 and 72 authorized candidates in two workspaces and a deterministic loopback model. Each A–B–B–A pass starts from an independent copy of the freshly generated corpus and restarts the host and, for HTTP, the server. It compares ordered hits, scores, and bodies. It measures process startup and first queries with the OS file cache left in place. The measured commits precede the P0.2 deadline follow-up. The build manifest records each binary hash.

The driver records all attempted request outcomes and read/write p50, p95, and p99. A read-after-write measurement follows each successful two-record group write. It records peak working sets, request types, query progress samples, and the host's search timing stages. The adapter duration includes transport and serialization. The engine's reported query duration and the post-query index progress are separate observations. The small sample p99s are exploratory.

| Stage | Transport | 72-candidate read A p50 / p95 / p99 (ms) | B p50 / p95 / p99 (ms) |
| --- | --- | --- | --- |
| P0.1 | SDK | 452–536 / 635–637 / 635–637 | 508–531 / 578–613 / 578–613 |
| P0.1 | HTTP | 521–666 / 845–860 / 845–860 | 474–514 / 655–794 / 655–794 |
| P0.2 | SDK | 441–449 / 611–648 / 611–648 | 418–433 / 482–712 / 482–712 |
| P0.2 | HTTP | 399–419 / 557–629 / 557–629 | 454–632 / 767–791 / 767–791 |
| P0.3 | SDK | 434–490 / 533–615 / 533–615 | 457–517 / 535–686 / 535–686 |
| P0.3 | HTTP | 527–536 / 622–645 / 622–645 | 485–582 / 677–816 / 677–816 |
| P0.4 trial | SDK | 1369–1381 / 1482–1490 / 1540–1658 | 1340–1369 / 1439–1477 / 1489–1611 |
| P0.4 trial | HTTP | 1368–1404 / 1452–1465 / 1573–1600 | 1361–1407 / 1442–1491 / 1537–1575 |

The ranges cover the two passes for each variant. P0.2 returns top one. Other stages return top ten. P0.1 and P0.2 each use 12 warm reads per case and pass, P0.3 uses 16, and P0.4 uses 64 with 16 reader clients and one concurrent writer. All 1,968 measured requests succeeded, including startup first reads and the two-record write/read pairs. No client-visible Busy or timeout was observed. Returned chunk order, score, and body matched within each paired comparison. The post-query samples for the 72-candidate collection report committed, lexical, and vector sequence 72.

- P0.1 cut the AnySeek reads per hybrid request from 7 to 5 for eight candidates and from 10 to 6 for 72 in both modes. The scoring requests still run separately.
- P0.2 replaced one browse with one point read. At 72 candidates, the first query's hydration adapter duration was 2.456–2.659 → 0.636–0.644 ms in the SDK and 4.133–4.140 → 3.036–3.572 ms over HTTP. End-to-end latency was mixed, and the HTTP read tail increased in this sample.
- P0.3 reduced the combined AnySeek HTTP response bodies from 45,417 to 38,602 bytes in a separate eight-candidate top-ten probe. The integration fixture checked counts and scores. The pinned engine still computes the count. The timed comparison did not show a consistent reduction in end-to-end latency.
- P0.4 overlapped just summary and body scoring. Keep serial scoring. Read-tail gains varied, and two-record write p99 rose from 509–526 to 534–765 ms in the SDK, and 477–557 to 563–713 ms over HTTP. Write p50/p95/p99 and immediate read-back distributions for each pass are in the raw results. Peak working set for the standalone server was around 58 MiB before and 61 MiB in the trial. Embedded host peaks were 136–139 MiB before and 139–141 MiB in the trial. These are synthetic debug-build measurements.

Run `python .local/issue-202-run-ab.py --output .local/issue-202-recheck` from the parent workspace with the experiment artifacts present. The wire check uses `issue-202-ab.py` with the standalone fixture, P0.2 and P0.3 binaries, and `--candidates 8 --limits 10 --samples 1 --wire`. `.local/issue-202-results/` holds the per-pass JSON Lines, build hashes, and the isolated concurrency experiment diff. Revert the dependent commits in reverse order to roll back a stage. Revert both P0.2 commits together when removing point reads.

### Deferred replacements

| Item | Finding and disposition |
| --- | --- |
| P1.5 Batch evidence | Keep deduplication, 64-ID batches, exact counts, and conflict checks. The pinned SDK and HTTP API provide individual GETs but no exact-ID batch read. No batch bottleneck was established. |
| P1.6 Private sessions | Needs a protocol returning members and group version at the same read point. Keep the version–read–version check and per-turn page verification. |
| P1.7 Retry and withdrawal | The exact original group replacement can replay its receipt. HTTP operation lookup covers ordinary writes, and a later version read proves neither the original CAS nor its contents. Keep the current group comparison and CAS replacement. A version-bound member digest or CAS member deletion needs its own protocol. |
| P1.8 Typed SDK | Defer until conversion is profiled. Current conversion enforces the 2 MiB request and 8 MiB response bounds and normalizes floating-point JSON across transports for durable Run evidence. |
| P1.9 Startup | Pinned HTTP collection Info opens a cold collection. Origence checks committed collections on startup and readiness. Embedded AnySeek already opens active collections with its Catalog. A catalog-only check needs equivalent missing/incompatible-data evidence before it can replace current checks. |
| P2.10 Native Hybrid | Defer to a ranking and candidate-window experiment. AnySeek fuses a shared filtered stream. Origence combines per-generation and per-branch ranking and rechecks authoritative evidence. |
| P2.11 Ordinary ANN | Defer until a large-set exact-vector comparison measures full evidence recall and tail latency. Keep `all:true` for current ordinary vector searches. |
| P2.12 Time and entity | Needs trusted event time, entity and edge projections, and separate single-route acceptance first. The four-lane engine path also requires local storage without archive, one positive analyzed term, and exact vectors. |
| P2.13 Retention and recovery | Deployment- or workload-specific. TTL enforces a retention policy. Vector patch is a conditional record write. Point-in-time recovery needs aligned Origence and AnySeek authority and separate physical-media evidence. |

At this engine pin, group replacement, group receipts, and write-then-query improvements apply to the existing group path. Native get is now called by eligible singleton hydration. Record-count-limit removal and query-candidate admission are already in the baseline. HTTP response handoff and idle collection reclamation belong to the standalone runtime. Raw append-only publication, native Hybrid filtering, and ordinary-write receipts do not replace Origence group writes or establish their capacity. Local no-archive and archived/S3 recovery remain distinct. The #201 verification below records the previously exercised paired backup/restore path.

<a id="anyseek-202-p1"></a>
## 2026-12-02 · AnySeek P1 follow-up (#202)

Baseline `0067230c6ea6c7384bcedfa8793c1c0bd30b87b2`, Windows x86-64 with Rust 1.98.0 and AnySeek `032faa359cd557122e4f80d40697c5942bad8012`. The production Rust and dependency files match the `0dd397c` Origence executable used in these probes. Each fixture creates its own data directory.

### P1.5 · Batch evidence hydration

`python -B .local/issue-202-p1/p15/measure.py --repetitions 16` used two text publications with 72 chunks of 2,400 bytes and four keyword Search limits. All 128 warm requests succeeded with stable ordered hits, bodies, and scores. The HTTP byte counts come from a separate untimed probe. Raw results are in `.local/issue-202-p1/p15/result.json`.

| Returned chunks | Hydration calls | SDK adapter p50 (ms) | HTTP adapter p50 (ms) | HTTP response body bytes |
| ---: | ---: | ---: | ---: | ---: |
| 8 | 1 | 5.478 | 8.543 | 27,223 |
| 32 | 1 | 20.724 | 14.953 | 106,557 |
| 64 | 1 | 31.973 | 25.879 | 212,346 |
| 72 | 2 | 40.835 | 32.342 | 239,564 |

With 72 hits, the median per-request hydration share of end-to-end latency was 14.064% in SDK mode and 14.679% in HTTP mode. Hydration p95 was 71.824 and 60.679 ms respectively, the maximum in each 16-request sample. These are synthetic debug-build timings. Keep the scoped counted browse. A true exact-ID batch needs a new bounded endpoint in both transports and trusted publication identities. A logical chunk reference without an exact generation still needs the residual-generation and conflict checks. Any replacement must preserve deduplication, missing and duplicate detection, hash and locator validation, graph checks, and final authority reads.

### P1.6 and P1.7 · Private archive and group recovery

`python .local/issue-202-p1/group_probe.py --output .local/issue-202-p1/group-probe.json` recorded actual private collection HTTP calls. The corpus was twelve synthetic turns with two records each. The loopback proxy counted wire bodies and requests. Its results describe request shape rather than latency.

| Operation | Private collection calls | Response body bytes |
| --- | ---: | ---: |
| Single turn | 6 | 10,979 |
| Page of 1 / 4 / 12 | 8 / 15 / 38 | 14,543 / 23,451 / 64,224 |
| Source lookup | 4 | 6,606 |
| Keyword evidence with 4 turns | 15 | 24,529 |
| Initial turn / exact repeat | 7 / 8 | 7,349 / 9,702 |
| Commit followed by a lost response | 7 | 7,355 |

The 12-turn page made 24 group-version probes and 12 member queries. The exact repeat reused the original source ID with zero group replacements. When the proxy returned 503 after a successful replacement, Origence recovered the original turn and made one replacement total. The eight pinned standalone Rust contracts passed, including published-group lost-response recovery and partial cleanup. The snapshot, replay and deletion requirements are in [the group protocol design](design/current-implementation.en.md#anyseek-p1-group-protocol).

### P1.8 · Embedded SDK JSON conversion

`python -B .local/issue-202-p1/p18/run.py --samples 20` used a scratch instrumented build of the real embedded adapter. Each of two fresh workspaces ran 20 warm serial hybrid searches with 384-dimensional vectors. Timings include request budget encoding and typed decoding plus bounded result encoding and parsing. All measured searches agreed on ordered results, scores, and bodies. The measured stage times are costs of the current implementation.

| Candidates | Conversion wall p50 (ms) | Blocking conversion p50 (ms) | Engine wall p50 (ms) | Search p50 (ms) | Median per-request conversion share of Search |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 8 | 7.624 | 5.766 | 16.632 | 127.439 | 6.09% |
| 72 | 59.176 | 55.158 | 83.676 | 614.253 | 8.73% |

At 72 candidates, the response conversion wall p50 was 56.374 ms and request conversion wall p50 was 3.039 ms. The archived lexical score persisted in Run evidence was `0.49191087` in both the SDK and actual standalone HTTP. Widening the original `f32` directly would give `0.4919108748435974`. The 2,668-byte prepared Run response replayed byte for byte after a repeat request and after restarting into the original build. Keep the current normalization and size checks. Any candidate typed transport needs measured release-build gains and must preserve the 2 MiB request budget, 8 MiB response budget, diagnostics and errors, numeric normalization, evidence digests, and exact Run replay. Raw timing and replay evidence are in `.local/issue-202-p1/p18/results.json`.

### P1.9 · Multi-workspace startup and readiness

`python .local/issue-202-p1/p19/startup_probe.py --output .local/issue-202-p1/p19/results.json` used eight workspaces with zero or three publications each. Each condition had three restarts per mode and six warm queries per restart. The models were disabled, and the OS file cache stayed in place. Host launch-to-ready excludes the separate engine launch in HTTP mode.

| Mode and publications per workspace | Host ready p50 (ms) | Host / engine working set at ready (MiB) | First / warm Search p50 (ms) |
| --- | ---: | ---: | ---: |
| SDK, 0 | 159.44 | 25.67 / — | 1178.22 / 8.21 |
| SDK, 3 | 1997.84 | 60.42 / — | 1185.08 / 71.48 |
| HTTP, 0 | 172.17 | 23.81 / 16.88 | 1175.54 / 8.05 |
| HTTP, 3 | 2137.69 | 24.75 / 51.90 | 1193.50 / 62.44 |

A separate direct HTTP probe showed cold and warm collection Info medians of 250.61 and 6.71 ms. Across eight collections, the standalone process working set rose from 17.89 to 52.26 MiB during Info. With two committed scopes, a wire trace counted eight Info calls through the first successful readiness response and four on repeat readiness. First Search also took about 1.18 s with empty workspaces, so the host path includes costs beyond collection opening.

Both modes refused startup before binding when the active physical partition was missing but the Catalog remained. Neither recreated the missing generation. A mismatched Info response returned HTTP 503 at readiness and then 200 when the original response was restored. The available Info and list operations open the partition. A catalog-only replacement would need authorized current generation, equivalent configuration evidence, and physical availability or recovery validation. Embedded active collection eager open is an engine lifecycle step. The current checks remain in use.

<a id="anyseek-202-p1-gains"></a>
### P1 candidate measurements

Candidate binaries and harnesses are isolated under `.local/issue-202-p1-gains/`. Baseline production Rust and dependencies still match `0067230` and the fixed AnySeek revision. The results use Windows debug builds and synthetic workloads. All cells have fewer than 100 samples, so nearest-rank p99 is the observed maximum.

#### P1.5 · Counted browse versus bounded concurrent exact GETs

`python -B .local/issue-202-p1-gains/p15/compare.py --repetitions 12` used two publications with 72 chunks of 2,400 bytes each. Each transport ran in ABBA order. The variant uses native GETs only when ranked evidence uniquely identifies the chunk, source version, and generation, with at most eight GETs in flight per Search. Other cases still use counted browse.

| Returned chunks | Hydration calls | SDK Search p50 / p95 (ms) | HTTP Search p50 / p95 (ms) | HTTP hydration response body (bytes) |
| ---: | ---: | ---: | ---: | ---: |
| 8 | 1 → 8 | 149.2 / 271.4 → 149.1 / 203.6 | 156.5 / 252.6 → 152.5 / 270.3 | 27,223 → 30,710 |
| 32 | 1 → 32 | 169.3 / 269.9 → 156.4 / 265.3 | 181.8 / 282.2 → 173.5 / 249.4 | 106,554–106,556 → 122,833 |
| 64 | 1 → 64 | 194.4 / 308.9 → 188.3 / 309.8 | 198.8 / 311.3 → 198.3 / 280.6 | 212,337–212,339 → 245,672 |
| 72 | 2 → 72 | 194.9 / 308.2 → 189.8 / 303.0 | 200.7 / 307.7 → 202.7 / 264.5 | 239,562–239,564 → 276,384 |

All 384 timed searches and 16 separate wire probes succeeded. Each transport and candidate count returned the same ordered identities, bodies, locators, and scores. Each cell has 24 timed requests per variant. At 72 hits, the direction of the median difference varied across passes, while HTTP hydration response bodies grew by about 15.4%. Keep counted browse. This variant tests the cost of concurrent GETs. It lacks a common multi-record snapshot, residual-generation conflict detection, and an aggregate read budget. Raw samples and binary and patch hashes are in `.local/issue-202-p1-gains/p15/result.json`.

At 72 hits, Search p99 was 316.937 → 354.421 ms for SDK and 387.683 → 306.875 ms for HTTP.

#### P1.6 and P1.7 · Atomic group reads, compact proofs, and member removal

`python .local/issue-202-p1-gains/group/probe.py --output .local/issue-202-p1-gains/group/results.json` made real HTTP requests to a standalone experimental build of the pinned AnySeek revision. Existing and experimental endpoints ran in ABBA order in the same binary. Each variant supplied 16 samples per read path and six per withdrawal path on local groups with TTL disabled. The P1.6 baseline uses the nine archive projection fields that Origence requests. The atomic view also carries the fixture's original terms and vectors. Page timings cover the engine calls once the group keys are known.

| Operation | Engine HTTP calls | p50 / p95 (ms) | Median request / response body bytes |
| --- | ---: | ---: | ---: |
| Two-record turn, version-bracketed browse → atomic group read | 3 → 1 | 5.858 / 8.108 → 1.893 / 4.513 | 194 / 11,459 → 45 / 10,441 |
| Twelve-turn page, sequential groups → atomic batch | 36 → 1 | 67.708 / 99.314 → 7.461 / 7.875 | 2,328 / 137,508 → 188 / 125,160 |
| Full current-state readback → canonical digest | 3 → 1 | 5.245 / 13.865 → 2.819 / 5.357 | 115 / 11,562 → 44 / 149 |
| Full readback → exact original receipt alone | 3 → 1 | 5.218 / 9.484 → 3.079 / 3.850 | 115 / 11,562 → 10,351 / 177 |
| Full readback → original receipt and current digest | 3 → 2 | 5.591 / 8.583 → 5.707 / 11.201 | 115 / 11,562 → 10,395 / 326 |
| Client readback and replacement → compact group CAS removal | 4 → 1 | 29.932 / 30.667 → 22.147 / 24.531 | 17,648 / 20,657 → 140 / 180 |

The variant distinguishes missing from retained-empty groups and binds the digest to the group version and full member semantics. Changing a member, document, vector, graph, or time field changed the digest. All 32 group snapshots taken during concurrent writes returned complete, version-consistent results. The server rejected a stale CAS, changed contents under an existing operation ID, and a foreign member. Compact removal preserved the retained records and their vector searchability. Both write paths replayed their original receipts after a newer publication and a restart. The old receipt proves the original operation. Current state needs a separate check, and the combined path did not improve latency. Compact removal still rewrites retained members in the engine. This experiment covers this HTTP workload. Origence and SDK integration, S3, TTL, expired receipts, and WAL volume were outside the run. Raw results and the binary hash are in `.local/issue-202-p1-gains/group/results.json`.

`python .local/issue-202-p1-gains/group/lost_ack_probe.py --output .local/issue-202-p1-gains/group/lost-ack-results.json` injected one lost response for full replacement and one for compact removal. The proxy discarded the entire receipt after the engine returned 200, and the client observed a disconnect. The atomic digest before retry confirmed one version advance. Exact replay matched the original receipt and still worked after restarting. Changed contents under the original operation ID and a new operation with a stale CAS both returned 409. This tested post-commit transport failure. Internal engine crash windows were outside the run.

#### P1.8 · Typed results in the embedded SDK

`python -B .local/issue-202-p1-gains/p18/compare.py --samples 16` ran 128 warm hybrid searches in ABBA order with the same debug binary and matching seed snapshots. Each path supplied 32 samples per candidate count. The typed variant decodes response metadata and constructs hits from typed values while retaining the 8 MiB bounded response encoding, numeric normalization, and depth checks. The 2 MiB request conversion path stayed in use.

| Candidates | SDK response conversion p50 / p95 (ms) | Search p50 / p95 (ms) |
| ---: | ---: | ---: |
| 8 | 4.295 / 8.998 → 5.462 / 9.369 | 98.819 / 192.220 → 108.150 / 176.734 |
| 72 | 29.341 / 40.991 → 25.013 / 40.090 | 466.200 / 575.386 → 451.580 / 498.005 |

Timed queries agreed on ordered hits. All 21 full backend comparisons matched JSON Values and serialized bytes. Cross-build replay after restart worked both ways. The two private Runs kept their original 2,668- and 4,284-byte responses, and the lexical score remained `0.49191087`. Median response conversion latency fell at 72 candidates and rose at eight in both paired passes. The 72-candidate engine median also moved from 35.471 to 29.574 ms, so the end-to-end difference cannot be assigned to conversion alone. Raw results, replay hashes, and the binary identity are in `.local/issue-202-p1-gains/p18/results.json`.

Search p99 was 195.990 → 183.330 ms at eight candidates and 697.045 → 563.286 ms at 72. This run used a debug build. The later release comparison follows.

<a id="anyseek-p18-sdk-release"></a>
##### P1.8 · Release comparison of embedded SDK response conversion

Linux x86-64 with Rust 1.98.0, on Origence `f20d1a329c66cc38545a79cb4b3219ea631e5353` and embedded AnySeek `76ee730a8b8be6cf179b3dbddb6b814ea81fa12f`. Both variants used the same instrumented binary and the repository's default release profile. The candidate reconstructs output hits from typed values and skips full JSON deserialization of those hits. It retains the 2 MiB request limit, 8 MiB bounded response encoding, JSON depth checks, score normalization, and diagnostic checks.

The regular publication route seeded two workspaces with 8 and 72 synthetic memories using a fixed 384-dimensional loopback embedding model. Each pass reopened a copy of the same published fixture with the OS page cache retained. Two A–B–B–A blocks supplied 64 timed warm searches per workload and variant. SDK conversion time sums queue, encoding, and decoding time for the SDK responses issued by each Search.

| Synthetic records | SDK conversion p50 / p95 (ms), current → prototype | Search p50 / p95 (ms), current → prototype |
| ---: | ---: | ---: |
| 8 | 0.515 / 0.807 → 0.528 / 0.767 | 22.532 / 29.035 → 22.390 / 28.599 |
| 72 | 1.672 / 2.275 → 1.821 / 3.385 | 117.576 / 146.196 → 120.139 / 154.256 |

Median SDK conversion time increased for both workloads in both blocks. The end-to-end direction reversed between blocks at eight records. The response-only prototype showed no release benefit, so the current conversion remains in use. All 256 timed searches matched hit identity, order, score, and body signatures between variants. A separate comparison found equal JSON values and encoded bytes for 44 actual SDK responses. Four Run replays across restarts, covering both workloads and both conversion directions, preserved the exact response bytes.

For a rerun, apply `p18_release_response_probe.patch` in the external workspace, run `cargo build --release --locked --offline --bin origence -j 3`, and then run `p18_release_abba.py <origence> <output> --samples 16 --batches 2`. The external `origence-202-evidence/` directory retains the patch, raw `p18_sdk_release_abba.json`, and rerun environment details. Native Windows, standalone HTTP performance, and production load were outside this run.

#### P1.9 · Deduplicate checks within one readiness request

`python -B .local/issue-202-p1-gains/p19/compare.py --output .local/issue-202-p1-gains/p19/results.json` ran baseline and variant in ABBA order. Each pass reopened a fresh copy of the same eight-workspace fixture with three publications per workspace. The variant checks the union of already-admitted and authoritative scopes once. It retains the strict Info check and active embedding configuration validation.

| Mode | Repeat readiness p50, baseline → variant (ms) | Repeat p95 (ms) | Host ready, two-pass range (ms) |
| --- | ---: | ---: | ---: |
| SDK | 59.570 → 56.325 | 83.832 → 97.709 | 2,044–2,067 → 1,701–2,208 |
| HTTP | 133.039 → 98.034 | 165.232 → 127.008 | 1,933–2,168 → 2,067–2,214 |

Each mode and variant supplied 48 repeat-ready samples. The two-collection HTTP wire probe counted 4 → 2 Info calls per repeat readiness and 8 → 6 through initial readiness. Both variants returned 503 for incompatible Info, recovered to 200 after restoring it, and refused startup with a missing physical partition in both modes. This variant improved repeat HTTP readiness. Cold startup and embedded tail latency had mixed results. It does not defer collection opening.

Repeat readiness p99 was 95.126 → 98.703 ms for SDK and 175.041 → 131.950 ms for HTTP.

At readiness, the two-pass host working-set range was 60.18–60.43 → 59.85–60.75 MiB for SDK and 24.55–24.61 → 24.80–24.87 MiB for HTTP. The standalone engine was 51.94–52.14 → 51.61–51.97 MiB. The first Search after readiness took 1,200–1,210 → 1,190–1,219 ms for SDK and 1,194–1,228 → 1,194–1,223 ms for HTTP. Readiness had already opened the collections.

`python -B .local/issue-202-p1-gains/p19/check_scope_guards.py` also checked a committed vector scope alongside an admitted scope with a blocked, uncommitted publication. Readiness still refused incompatible Info from either scope, then recovered. Info calls dropped from 5 to 2 and Live calls from 2 to 1.

Main passed `cargo fmt --all -- --check`, `cargo +1.98.0 clippy --locked --offline --all-targets -j 4 -- -D warnings`, and `git diff --check`. The eight standalone contracts used `python tools/anyseek_smoke.py --anyseek-binary target/issue-202-engine/debug/anyseek_server.exe --run target/issue-202/debug/deps/anyseek-eb149db7ddd1e3ad.exe --ignored --test-threads=1`. Measurements used synthetic data and Windows debug builds.

<a id="anyseek-202-p2"></a>
## 2026-12-02 · AnySeek P2 local experiments (#202)

Production baseline `0067230c6ea6c7384bcedfa8793c1c0bd30b87b2` and pinned AnySeek `032faa359cd557122e4f80d40697c5942bad8012`. This run used Windows x86-64, Rust 1.98.0, and fresh synthetic data. Harnesses and results are in `.local/issue-202-p2/`.

### P2.10 · Native Hybrid with lexical and exact-vector scoring

`python -B .local/issue-202-p2/hybrid/compare.py --repetitions 8` compared real Origence Search in ABBA order in embedded SDK and standalone HTTP modes. Each pass started from a fresh copy of the same fixture. The candidate requires identical lexical and vector identities and source versions in one generation and uses `all:true` in the combined request. It returns the union and raw scores from up to 100 candidates per lane for Origence to rank and verify. Adapter time in the table covers only the replaced body and vector scoring calls.

| Mode | Candidates | Engine calls | Body and vector adapter p50 (ms) | Search p50 / p95 (ms) |
| --- | ---: | ---: | ---: | ---: |
| SDK | 8 | 5 → 4 | 7.149 → 3.805 | 90.703 / 134.759 → 82.353 / 140.168 |
| SDK | 72 | 6 → 5 | 26.186 → 14.780 | 358.623 / 460.123 → 343.992 / 487.427 |
| SDK | 144 | 7 → 6 | 32.020 → 25.067 | 546.847 / 621.659 → 533.982 / 742.797 |
| HTTP | 8 | 5 → 4 | 10.396 → 6.360 | 108.998 / 160.174 → 120.678 / 191.419 |
| HTTP | 72 | 6 → 5 | 32.539 → 16.422 | 395.345 / 554.281 → 394.799 / 556.197 |
| HTTP | 144 | 7 → 6 | 40.334 → 34.138 | 630.669 / 939.001 → 891.622 / 1,222.967 |

All 192 timed searches succeeded with identical ordered hits, scores, bodies, and citations. Each cell has 16 attempts per variant, so nearest-rank p95 and p99 are the observed maximum. Shadow checks compared raw scores, ties, a query with no lexical matches, and the top 100 from each lane. At 144 candidates the complete union contained 130 SDK hits and 125 HTTP hits. Both transports excluded a withdrawn source immediately. The comparison during cleanup crossed cuts 3 and 4 and produced different lexical scores for the same candidates. It agreed again at cut 4 after cleanup. The candidate reduced calls and adapter time. End-to-end p95 showed no benefit, so retain separate scoring. Binary and patch hashes and raw samples are in `.local/issue-202-p2/hybrid/results.json`.

### P2.11 · Ordinary vector ANN

`python -B .local/issue-202-p2/ann/probe.py inline-http --fixture .local/issue-202-p2/ann/repro-http --count 1000 --repetitions 1 --output .local/issue-202-p2/ann/repro-http.json` seeded groups in the same engine process and waited for committed, lexical, and vector progress to reach 19. The fixture contains 1,000 384-dimensional vectors. The wide and narrow scopes authorize 1,000 and 112 records, respectively. Seven sealed components contained 128 vectors and 22 clusters each. Twelve fixed queries ran through `all:true` and probes 1, 4, and 16 in forward and reverse order. Each cell has 24 attempts. All 192 actual HTTP queries succeeded.

| Scan | Wide p50 / p95 (ms) | Wide mean recall@10 / @100 | Narrow p50 / p95 (ms) | Narrow mean recall@10 / @100 |
| --- | ---: | ---: | ---: | ---: |
| `all:true` | 27.422 / 44.380 | 100% / 100% | 25.657 / 33.703 | 100% / 100% |
| `nprobe:1` | 21.580 / 35.840 | 71.67% / 37.92% | 9.140 / 14.364 | 55.00% / 16.92% |
| `nprobe:4` | 22.108 / 35.051 | 88.33% / 71.25% | 12.310 / 18.508 | 78.33% / 32.58% |
| `nprobe:16` | 26.111 / 41.529 | 100% / 95.08% | 27.465 / 31.585 | 97.50% / 81.92% |

All modes retained the seeded identical-vector anchors and excluded wrong-generation, foreign-workspace, non-allowlisted, and withdrawn rows. The narrow `nprobe:1` queries returned as few as 13 candidates. Latencies include HTTP and response parsing. Origence's 64-record preflight batches, fusion, and final revalidation were outside this probe. Raw samples, p99, process peak working set, and index progress are in `.local/issue-202-p2/ann/results-inline-http.json`.

Run `python -B .local/issue-202-p2/ann/build_sdk.py`, then use the `inline-sdk` phase with new fixture and output paths to repeat the SDK comparison. The SDK seeded the same logical groups independently and reached cut 19. All 192 SDK queries succeeded, and the ordered IDs and raw scores matched HTTP. Native SDK call p50 / p95 moved from 19.711 / 63.217 to 19.637 / 50.546 ms at `nprobe:16` for the wide scope, and from 18.659 / 32.784 to 15.396 / 40.862 ms for the narrow scope. With response encoding and numeric normalization, wide p95 moved from 75.161 to 68.212 ms and narrow p95 from 51.642 to 58.483 ms. Raw results are in `.local/issue-202-p2/ann/results-inline-sdk.json`.

The 10,000-record seed encountered index backlog and many bounded Busy retries. The seed had retried Busy 641 times at 4,096 indexed records, and the last observed grouped index components covered 4,608 records. The offline copy returned `503 outcome_unknown` on eight Info waits during cold open and did not reach a queryable state within 240 seconds. A separate explicit checkpoint of the 1,000-record fixture also exceeded the service wait. The measured path queries a caught-up, warm fixture in the same process. There are no 5,000- or 10,000-record samples. Lower probe counts traded away recall, so retain `all:true` for now. Setup observations are in `.local/issue-202-p2/ann/setup-observations.json`.

### P2.12 · Event time and explicit one-hop entity recall

`python -B .local/issue-202-p2/time/event_time.py` exercised time-only retrieval with synthetic incidents. All 31 standalone HTTP status assertions matched expectations, with 23 successful responses and eight expected rejections. The query used explicit event time and checked a half-open UTC millisecond window, ordering at equal times, missing timestamps, source version and generation filters, and tenant isolation. Group CAS moved one event out of the window, withdrew another, and added a new event. The expected results were visible before refresh at cut 8, up from cut 5. Refresh and restart preserved the same hits. A regular full checkpoint made the projection unavailable, with `event_time_unavailable` until an administrator rebuilt it at the same cut and restored the same hits. Raw statuses and the engine hash are in `.local/issue-202-p2/time/event-time-http.json`.

`python -B .local/issue-202-p2/entity/probe.py` used the pinned standalone HTTP engine to query a known incident and an explicit dependency edge. The fixture namespaces Origence's deterministic entity UUIDs and publishes a seed, an edge declaration, and a target record. Queries rejected missing projections and visits beyond the request budget. The engine rejected a tenant-scoped projection build and kept evidence isolated between tenants and workspace collections. Six groups of checks passed, including direction, relation type, evidence versions, explicit refresh, withdrawal, and restart. Changing the target from Payments to Ledger advanced the cut and all three evidence versions from 1 to 2. Withdrawal advanced the cut to 3 and stayed empty after restart. Raw responses and the engine hash are in `.local/issue-202-p2/entity/results.json`.

These probes check engine behavior on local, unarchived collections. Origence integration needs trusted event timestamps and source versions, workspace authorization, and final withdrawal checks for the seed, declaration, and target evidence. The existing substring search and explicit entity entry point serve different query shapes. Four-lane fusion was outside the single-lane checks.

Both drivers also accept `--sdk-binary`. The pinned SDK reopened the same fixture after the HTTP process stopped. The time probe matched the full JSON values at cut 8 and rebuilt the projection removed by the full checkpoint. The entity probe matched path results after the update at cut 2 and after withdrawal and restart at cut 3. Combined results are in `.local/issue-202-p2/time/event-time-http-sdk.json` and `.local/issue-202-p2/entity/results-http-sdk.json`.

### P2.13 · Deployment prerequisites

The review used the pinned engine contracts. TTL needs a policy for which records may expire and how long Run references and backups must remain available. Background reclamation has no fixed deadline, and a clock rollback across a restart can make an unreclaimed record visible again. Vector backfill requires acceptance of lexical visibility before vector availability and verification of the body-version condition, group publication, and withdrawal. Point-in-time recovery needs stated data-loss and downtime targets and a witness binding the SQLite and Blob backup to each AnySeek collection's business cut. A restore drill needs a fresh output path and independent media. This pass reviewed prerequisites. Deployment and restore experiments were outside the run. [Paired archive recovery](OPERATIONS.en.md#private-archive-and-paired-recovery)

The Hybrid scratch checkout passed `cargo +1.98.0 fmt --all -- --check` and `cargo +1.98.0 clippy --locked --offline --all-targets -j 4 -- -D warnings`. The eight baseline standalone contracts passed with `python tools/anyseek_smoke.py --anyseek-binary target/issue-202-engine/debug/anyseek_server.exe --run target/issue-202/debug/deps/anyseek-eb149db7ddd1e3ad.exe --ignored --test-threads=1`. Timings are Windows debug-build results on synthetic workloads.

## 2026-12-02 · New AnySeek integration

Linux x86-64, Origence baseline `40a72776` plus this change. Both embedded and standalone modes use AnySeek `032faa359cd557122e4f80d40697c5942bad8012`. Origence used Rust 1.98.0; the standalone AnySeek test server was built with Rust 1.99.1.

- Formatting, the locked all-target check, and strict Clippy passed. The default-build AnySeek test target passed six tests; the eight contracts that require a real service passed separately in remote mode.
- The existing `tools/anyseek_smoke.py` checked embedded publication, retrieval, restart, and rejection of a missing Catalog. The remote checks covered real HTTP/MCP, publication, retrieval, withdrawal, and restart. The remote host dependency tree contains no AnySeek SDK.
- `tools/private_archive_smoke.py` passed on fresh directories in both modes, covering private conversation group replacement, retry, isolation, integrity, and paired restore. This run does not cover earlier versions, data migration, Windows, or group-write capacity. The AnySeek 100,000-record ordinary-create result is not an Origence group-write acceptance result.

## 2026-12-01 · Finding memories and reading archived sources

Windows, main `8c04bb2` plus local changes. Rust 1.98.0 formatting, `cargo clippy --locked --all-targets -j 4 -- -D warnings`, and `cargo build --locked --bin origence -j 4` passed. All five tests in `cargo test --locked --test local workspace_access:: -j 2` passed, covering exact extracted-memory turn references, workspace isolation and archive withdrawal restrictions. No Linux run. The change reuses existing scoped source and sequence queries within the transaction.

With Node.js 24.15.0, all 35 tests in `npm --prefix ui test` passed. The synthetic Chrome check covered content-based titles, empty search results, combining keyword and type filters, and reading the source exchange. After restarting the local API, a separate administrator browser check verified three existing memories, keyword search, the 390 px layout and the original question and answer for turns 8, 8 and 7.

## 2026-12-01 · Session reading and memory catalog refresh

Windows, main `8c04bb2` with local UI changes, Node.js 24.15.0 and Rust 1.98.0.

- `npm --prefix ui test` built the console and passed all 35 tests. The session history test covers retrying the same cursor and preserving gaps in archived turn numbers.
- `ui/scripts/check-console-session-browser.cjs` passed with synthetic data in local Chrome. A separate read-only check in the running console opened a sole session directly, checked role labels across a seven-turn history and turn width in a 390 px viewport, found three memories before and after refresh, and opened a memory body.
- `cargo fmt --all -- --check` and `cargo clippy --locked --all-targets -j 4 -- -D warnings` passed. This console-only change was not tested with the Rust test suite or a Linux browser.

## 2026-11-29 · Installer terminal prompts and results

Verified changes based on main `59e6ce7` on Linux with Node.js 24.22.1, Rust 1.98.0, and isolated synthetic data.

- `tools/installer_smoke.py` passed deployment, Claude Code and Codex setup, session archiving, reinstall, and uninstall. A synthetic terminal verified sign-in information in the deployment summary, archive scope in the Agent summary, an actionable error for a missing executable, and JSON Lines with credentials hidden when `--json` is used in an interactive terminal.
- All 16 Node Hook and managed Run tests passed. Both Unix launchers passed checks for missing Node.js, help, and JSON uninstall output. Node, Python, and shell syntax checks, Rust formatting, strict Clippy, and diff checks passed. Native Windows acceptance has yet to run.

## 2026-11-28 · All-directory default for Agent archiving

Verified changes based on main `1a71dc7` on Windows with Rust 1.98.0 MSVC, Node.js 24.15.0, and Python 3.13.11.

- Seven isolated installer runs passed with a synthetic Origence API, a Claude Code stub, and a temporary file standing in for the Windows user environment. Fresh setup without scope options named the destination workspace and saved all-directory archiving. An explicit project or pause overrode the default, reruns reused the saved scope, fresh setup honored an existing `OC_TURN_SYNC_PROJECT`, and the explicit all-directory option resumed archiving.
- `node --disable-warning=ExperimentalWarning --test tools/managed-run/managed-run.test.mjs tools/plugin-hook.test.mjs` passed 16 tests. `cargo test --locked --offline -j 3 --test local turn_sync::` passed one test. `cargo fmt --all -- --check`, `cargo clippy --locked --offline --all-targets -j 4 -- -D warnings`, `node --check tools/install.mjs`, `python -m py_compile tools/installer_smoke.py`, and `git diff --check` passed. Full native installer acceptance and Linux acceptance were outside this run.

## 2026-11-28 · All-directory Agent archiving

Verified changes based on `a02a62e` on Windows with Rust 1.98.0 MSVC, Node.js 24.15.0, Claude Code 2.1.332, and Python 3.13.11.

- An isolated Windows setup used synthetic Origence and model endpoints and saved the user environment to a temporary file. Setup reported the destination workspace, upgraded the installed Claude plugin from 0.4.0 to 0.4.1, and persisted the all-directory mode. Native Claude Code ran one turn from its temporary home directory and the archive endpoint received the complete turn. A separate isolated profile verified the Codex plugin upgrade from 0.4.0 to 0.4.1.
- `node --disable-warning=ExperimentalWarning --test tools/managed-run/managed-run.test.mjs tools/plugin-hook.test.mjs` passed 16 tests, including project selection, home-directory archiving, and rejection of Git working trees as spool locations. `cargo test --locked --offline -j 3 --test local turn_sync::` passed the two-client turn pairing and lost-receipt replay test.
- `cargo fmt --all -- --check`, `cargo clippy --locked --offline --all-targets -j 4 -- -D warnings`, installer syntax checks, and `git diff --check` passed. This run used a simulated model. Full deployment acceptance and native Linux acceptance were outside its scope.

## 2026-11-28 · Interactive workspace key replacement in Agent setup

Verified changes based on main `67b5db5` on Windows with Rust 1.98.0 MSVC, Node.js 24.15.0, and Python 3.13.11.

- Ten isolated installer commands passed using a synthetic HTTP API, terminal input, Windows user environment, and client stubs. The checks covered first entry, reuse with Enter, manual replacement, 401 recovery, shared key approval, and failure handling for a 403 and for `--from-env`. They verified that keys stayed hidden and cancellation preserved the saved configuration.
- `node --disable-warning=ExperimentalWarning --test tools/managed-run/managed-run.test.mjs tools/plugin-hook.test.mjs` passed 15 tests. Both changed Node.js files passed `node --check`. `python -m py_compile tools/installer_smoke.py` passed.
- `cargo test --locked --offline -j 3 --test local workspace_commands::` passed four tests covering workspace principal isolation and retry authorization after key revocation.
- `cargo fmt --all -- --check`, `cargo clippy --locked --offline --all-targets -j 4 -- -D warnings`, and `git diff --check` passed. Full installation acceptance with native Claude Code and Codex was outside this run.

## 2026-11-28 · Fixed local administrator password

Verified changes based on main `2602893` on Windows with Rust 1.98.0 MSVC and Node.js 24.15.0.

- `npm --prefix ui test` passed 34 tests. The loopback console accepts the fixed password. A wildcard listener, a configured public origin, and a remote upstream each reject it. Ordinary accounts still require at least 15 characters.
- Isolated Windows `origence-deploy` installations accepted the fixed password on the first install, repeat install, and forced reinstall. The installer removed the temporary services after verification.
- `cargo fmt --all -- --check`, `cargo clippy --locked --offline --all-targets -j 4 -- -D warnings`, and `git diff --check` passed. This run covered Windows deployment and sign-in. Full Agent installation acceptance was outside its scope.

## 2026-11-28 · Administrator Run overview and traces

Verified local changes based on main `877c515` on Windows with Rust 1.98.0 MSVC and Node.js 24.15.0.

- `cargo test --locked --offline -j 2 --test local catalog::` passed seven tests. The checks cover the selected workspace, an empty workspace, no-store responses, rejection of workspace credentials, and invalid windows through the public Rust service and HTTP interfaces.
- `npm --prefix ui test` passed 34 tests. The administrator view shares the creation chart, Run list, and read-only timeline. Tests cover workspace scope, proxy authorization, and visibility of operations that require the owning key.
- Chrome verified the 24-hour and 7-day charts, a Run timeline, return to the list, and an empty workspace with isolated data. Both pages also opened in the running `dev` workspace after restart.
- `cargo fmt --all -- --check`, `cargo clippy --locked --offline --all-targets -j 4 -- -D warnings`, and `git diff --check` passed. This verification ran on Windows.

## 2026-11-28 · Administrator control placement

Verified local changes based on main `877c515` on Windows with Rust 1.98.0 MSVC and Node.js 24.15.0.

- `npm --prefix ui test` passed 34 tests. The navigation test opens workspace creation from the workspace list and Global Knowledge Review from the top toolbar, then checks the active controls.
- Chrome opened both pages. Checks used 1440-, 375-, and 320-pixel layouts. The review toolbar fit at 320 pixels without horizontal overflow or clipped labels.
- `cargo fmt --all -- --check`, `cargo clippy --locked --offline --all-targets -j 4 -- -D warnings`, and `git diff --check` passed.

## 2026-11-28 · Administrator workspace sidebar

Verified local changes based on main `877c515` on Windows with Rust 1.98.0 MSVC and Node.js 24.15.0.

- `npm --prefix ui test` passed 34 tests. Administrator navigation coverage includes an empty workspace list, opening a sole workspace, choosing from multiple workspaces, and reading memory in the selected workspace.
- Chrome connected to the local console. The check confirmed administrator sign-in, selecting `dev`, sidebar navigation and highlighting, Global Knowledge Review, and reload. Checks used 1440- and 375-pixel layouts. The narrow layout had no horizontal overflow.
- `cargo fmt --all -- --check`, `cargo clippy --locked --offline --all-targets -j 4 -- -D warnings`, and `git diff --check` passed. This verification ran on Windows.

## 2026-11-28 · Show the workspace name in the console

Verified local changes based on main `877c515` on Windows with Rust 1.98.0 MSVC and Node.js 24.15.0.

- `npm --prefix ui test` passed 33 tests. Coverage includes workspace sign-in, reload, a mismatched workspace identity, and credential revocation.
- Chrome connected to the local API and console. The sidebar showed `dev` after Key sign-in and reload, and the header showed the same name. Workspace and administrator sign-in both passed.
- `cargo fmt --all -- --check`, `cargo clippy --locked --offline --all-targets -j 4 -- -D warnings`, and `git diff --check` passed. Linux verification was outside this run.

## 2026-11-28 · Replay deferred archive delivery in installer acceptance

Based on main `772912e`, with Linux, Rust 1.98.0, Node.js 24.22.1, and a fresh store with synthetic data.

- With CPU contention, the first archive request timed out. The private Run was visible in the console while the archive page was empty. The installer smoke test now triggers one replay in a new `SessionEnd` Hook process when the Hook reports deferred delivery and the page is empty.
- A loopback proxy delayed the first archive request. Both attempts used the same idempotency key and byte-identical payloads. The service returned exactly one complete turn. The smoke test still failed after one replay when the service remained unavailable.
- `tools/installer_smoke.py` passed deployment, Codex and Claude Code setup, archive, reinstall, and uninstall on Linux. Three Node Hook tests and all 211 tests in `cargo test --offline --locked --test local -j 3` passed. Rust formatting, strict Clippy, and diff checks passed. Native Windows acceptance is pending a rerun.

## 2026-11-28 · Derive console sign-in from credentials

Based on main `4f69478`, with Linux, Rust 1.98.0, Node.js 24.22.1, and isolated synthetic data.

- `npm --prefix ui test` passed 33 tests. The built console rejected the removed startup flag. Rust formatting, strict Clippy on default targets, and diff checks passed.
- Two independently installed consoles pointed to the same API. The administrator console accepted the `admin` password. The workspace console accepted its workspace Key and rejected the administrator password even when it inherited the existing account database path. The API stayed ready after uninstalling the workspace console.
- `tools/installer_smoke.py` passed deployment, both Agent setups, Run and private archive, and uninstall checks. Native Windows was outside this run.

## 2026-11-28 · Remove superseded developer tools

Based on main `d8dd128`, with Linux, Rust 1.98.0, Node.js 24.22.1, and isolated synthetic data.

- `cargo fmt --all -- --check`, `cargo clippy --locked --offline --all-targets -j 3 -- -D warnings`, `git diff --check`, and updated documentation links passed. Python `unittest discover` passed 3 tests in `tools` and 58 in `evals/pilot`.
- `tools/anyseek_smoke.py --embedded --binary <origence>` passed. With the CI-pinned standalone AnySeek `6a46fc7`, `--cargo-tests --binary <origence> --run python3 tools/smoke.py --binary <origence>` passed eight real-backend contracts plus HTTP/MCP, restart, and withdrawal checks. The removed option returns an argument error.
- `tools/installer_smoke.py --binary <origence> --claude <claude> --codex <codex>` passed deployment, setup, reinstall, and uninstall. The npm registry refused the connection, so the console was rebuilt from existing dependencies matching the lockfile. Native Windows and live-model acceptance were outside this run.

## 2026-11-28 · Remove the legacy key list and reviewer appointments

Verified implementation `1282215c4151bafaafd4a215e1dc556ee8724750` against isolated fresh stores.
Administrators inspect the current workspace key. Administrator-only Skill review was verified with
candidate revision, approval digest, source withdrawal, and credential rotation checks.
Linux passed 468 Rust tests and 33 UI tests. Formatting and strict all-target Clippy passed with all features
and with only `sqlite`. Chromium covered key management, Skill drafting, review and publication.
UI, HTTP, and MCP smoke checks against the CI-pinned standalone AnySeek `6a46fc7` covered key rotation,
workspace isolation, and reopen. The fixes to the Windows-only import and plugin fixture are pending native CI.

## 2026-11-28 · Skill review for single-key workspaces

Verified implementation `9e32c9e67996501f6aca9b71c26d205d48669fd4` on main base
`496960f17f67682c994fb608d94518289bad6ea1` with Linux, Rust 1.98.0, Node 24.22.1, and isolated fresh stores.
The CLI, HTTP, and public Rust API checks cover workspace-key submission, denial of self-approval, selected packet
disclosure, same-tenant workspace isolation, pagination, rejection, digest checks, and idempotent decision auditing.
The Run used in the review cites a private session turn. Administrator credential and workspace key rotation preserved
the original candidate and approval for publication of the same package.

The full Rust suite passed 478 tests with eight configured skips. Formatting and strict all-target Clippy passed
with all features and with only `sqlite`.
Chromium 156.0.8078.79 passed `check-key-management-browser.cjs`, including workspace-key submission,
administrator account review in the selected workspace, separate publication, and download checks before and after publication.
All 33 UI tests, type checking, and the live-process HTTP MCP smoke passed. The checks used synthetic data. Windows,
native product clients, and GitHub CI remain unverified for this change.

After integrating the host feature changes, `faaeb1494138e154a515acaeb80939476a02e8a7` was verified
on main base `c716e0c4ed55f5fcae87fb5a54a466eee2fc64f4`. The default Rust suite passed 478 tests
with 11 ignored. Both Skill CLI tests also passed with only `host`. Chromium and HTTP MCP smoke checks
passed again against the rebuilt default binary.
Formatting and strict all-target Clippy passed with all features, `host` only, and `sqlite` only.

After integrating #187, Linux verification at `09493a735a526ed6e2f51affaced8c2f5d657c68` on main base
`d8fd22da59b9f79fe11e779386f248ecd1d3c9fc` passed 469 Rust tests with 11 configured skips.
Strict Clippy with all features and with only `sqlite`, formatting, 33 UI tests, 15 Agent protocol fixture
tests, and the HTTP MCP smoke passed. Chromium verified workspace isolation, Skill review and publication,
history restoration, dated source citations, and source withdrawal. An isolated installer check covered administrator bootstrap,
workspace provisioning, administrator reuse during reinstall, a scoped synthetic Run, and uninstall.
Native product clients were not run.

## 2026-11-28 · Workspace credential isolation and administrator accounts

Verified `4cbdc4960b07f5ce674afa599a31a424b1a3f381` on main base
`340aa501d101f7d0beebc6aa3b32a67b65ebc015`, using Linux, Rust 1.98.0, Node 24.22.1, and isolated fresh stores.
HTTP, MCP, and library checks confirmed that even workspaces in the same tenant use separate credentials and that
the workspace header cannot expand access. Rotation during model I/O blocked old authorizations and let the worker retry
under the current key without changing the original submitter. The full Rust suite passed 476 tests with eight configured skips.
Formatting, strict all-target Clippy with all features and `sqlite` only, and the HTTP MCP smoke passed.

All 33 UI tests and type checking passed. Chromium covered administrator account login, single-workspace key sign-in,
navigation focus, content tabs, and workspace key rotation. Isolated deployment smoke covered init, reinstall, supplied
administrator credentials, a synthetic Run write/read, and uninstall. The client installation fixture now uses independent
workspace keys and passed syntax checks. Native clients, native Windows, and GitHub CI are pending.

## 2026-11-28 · Administrator version restore and source withdrawal

Verified `0de6327ac945bddd07bd7ab01d7772bcbea6df8f` on main base
`340aa501d101f7d0beebc6aa3b32a67b65ebc015`, using Linux, Rust 1.98.0, Node 24.22.1, and isolated fresh stores.
The targeted HTTP and Rust library case restored v1 as v3 and verified administrator attribution. Withdrawing the source
blocked reads of v1 and v3, preserved v2 with its separate source, cancelled a queued restore, and rejected new restores
of v1. It also checked original record retention, idempotent replay, stale version preconditions, workspace isolation,
and the existing protections for original conversation turns.

The full Rust suite passed 487 tests with eight configured skips. Formatting, strict all-target Clippy with all features
and `sqlite` only, 34 UI tests, type checking, and the HTTP MCP smoke passed. Chromium 156.0.8078.79 used a real loopback
service to check pinned versions, restore, source reads, and withdrawal as administrator. Console session and content tab
regressions used synthetic fixtures. Native Windows and GitHub CI are pending.

## 2026-11-28 · Retire legacy console key management and child workspace discovery

Verified `3eb7daf8b220430406c5300781c697002c28c97f` on main base
`340aa501d101f7d0beebc6aa3b32a67b65ebc015`, using Linux, Rust 1.98.0, Node 24.22.1, and isolated fresh stores.
HTTP coverage includes rejection of retired administrator multi-key routes and owned workspace listing,
single-key rotation, and continued access with existing legacy credentials.
The full default-feature Rust suite passed 486 tests with eight configured skips.
Formatting and strict all-target Clippy passed with all features, `sqlite` only, and no default features.
The HTTP MCP smoke passed.

All 34 UI tests and type checking passed. Chromium 156.0.8078.79 passed `check-key-management-browser.cjs`,
`check-console-session-browser.cjs`, and `check-navigation-focus-browser.cjs` with synthetic data.
The checks cover administrator sign-in and rotation in the selected workspace, denial of rotation for a workspace key,
unaffected credentials in other workspaces, removal of automatic child workspace listing, and navigation focus and Tab order.
Native Windows and GitHub CI are pending.

## 2026-11-28 · Administrator management of workspace memory and knowledge

Implementation and browser checks used `b534ee9bf521e8e9e15830e06368a1e0ab68bcbd`, with main
`340aa501d101f7d0beebc6aa3b32a67b65ebc015` merged, on Linux with Rust 1.98.0, Node 24.22.1, and isolated fresh databases.
All six workspace access cases passed. Loopback HTTP covered administrator memory and knowledge writes, file upload,
job cancel and retry, pinned historical reads, idempotent deletion, and revocation after administrator credential rotation.
Another workspace in the same tenant was denied job reads, attachment use, updates, and deletion. Audit rows recorded
the selected workspace and the administrator credential's internal identity.
The full default-feature Rust suite passed 486 tests with eight configured skips. Formatting and strict all-target
Clippy passed for all features, `sqlite` only, and no default features.

All 34 UI tests, type checking, and the HTTP MCP smoke passed. Chromium 156.0.8078.79 passed
`check-key-management-browser.cjs` and `check-console-session-browser.cjs`. An administrator signed in and created,
updated, and deleted knowledge against a loopback service. The checks also covered rejection of an ordinary account,
workspace key rotation, and access to global review. The fixtures use synthetic data. Native Windows and GitHub CI are pending.

## 2026-11-28 · Administrator label and jobs across workspace key rotation

Linux verification used main `92759833a943d8f5529e2938e77d0c10b636cd75`, Rust 1.98.0, and Node 24.22.1.
`cargo test --locked --offline --test local workspace_access::` passed five tests. HTTP, MCP, and public library
checks read the original session and source, Run, memory, and knowledge with the current key. The previous key
received HTTP 401 through HTTP and MCP. A pending knowledge job published its new version, and a cancelled
memory job completed after the current key retried it. The original submitter remained recorded, and another
workspace's key remained valid and was denied access to the knowledge.
The default-feature `cargo test --locked --offline --no-fail-fast --quiet -j 3` passed 486 tests with eight ignored.
Formatting, strict Clippy for all targets and features, and the local HTTP MCP smoke passed. The MCP smoke covered
protocol negotiation, tool contracts, and revocation.

Node type checking and 34 UI tests passed. Chromium 156.0.8078.79 passed `check-console-session-browser.cjs`
and `check-key-management-browser.cjs` with loopback services and synthetic data, covering the administrator
label, sign-in, peer workspace creation, key rotation, and global knowledge review. Native Windows is pending.
## 2026-11-28 · Remove the old `api` startup command

Based on main `c716e0c` and #187's client module removal `4877b20`. Linux, Rust 1.98.0, synthetic test data.

- `cargo fmt --all -- --check` and `cargo clippy --offline --locked --all-targets -j 3 -- -D warnings` passed. Strict Clippy also passed with `--no-default-features --features host` and `--no-default-features --features sqlite`.
- `cargo test --offline --locked --test local -j 3 local_app::` passed all 12 tests. The old command returns an argument error, and `serve` handles HTTP search after reopening storage. Two targeted tests of the installed Node hook and private archives for both clients also passed.- `cargo test --offline --locked --no-default-features --features host --test anyseek -j 3` passed 7 tests. Eight tests requiring real AnySeek remained ignored. `tools/plugin_smoke.py --bind 127.0.0.1:0` passed for Codex 0.171.0 and Claude Code 2.1.330 with no Origence binary on the client PATH. Windows was outside local verification.


## 2026-11-28 · Rust client module removal

Based on Origence main `496960f` and #187's shared Hook commit `f314875`. Linux with Rust 1.98.0 and Node.js 24.22.1. All client inputs and model responses were synthetic.

- `cargo fmt --all -- --check` and `cargo clippy --offline --locked --all-targets -j 3 -- -D warnings` passed. Clippy also passed with `--no-default-features --features local-storage` and with `--no-default-features --features sqlite`.
- `cargo test --offline --locked --test local` passed these targeted filters: `agent_hooks::` (1), `turn_sync::` (1), `mcp_runs::` (3), `foundation_http::` (3), and `local_app::cli_exposes_only_serve` (1). These exercise the installed Node hook, queue retries, private archives, identity reuse through MCP, and authorized Skill package downloads. `cargo test --offline --locked --test skill-workflow -j 3` passed the standalone drafting, review, publication, and withdrawal workflow (1).
- `node --disable-warning=ExperimentalWarning --test tools/plugin-hook.test.mjs` passed 3 tests and `python3 -m unittest discover -s evals/pilot -p 'test_*.py'` passed 58 tests. A standalone synthetic fixture check staged the downloaded Markdown and text references in both project layouts and verified that a 404 left the destination absent.
- `python3 tools/plugin_smoke.py --binary <origence> --claude <claude> --codex <codex> --bind 127.0.0.1:0` passed with Codex 0.171.0 and Claude Code 2.1.330. Local verification did not include Windows or live-model Skill loading.

## 2026-11-28 · Shared Node.js Agent hook

Based on #187 at `8b051a9`. Linux, Rust 1.98.0, and Node.js 24.22.1. Codex 0.171.0 and Claude Code 2.1.330 used synthetic HTTP and model responses.

- `node --disable-warning=ExperimentalWarning --test tools/plugin-hook.test.mjs` passed three tests covering process lock exclusion and recovery after termination, event adapters, and archive redaction.
- Rust integration test filters `local_app::cli_exposes_only_serve`, `client_hooks::`, and `turn_sync::` passed 1, 6, and 1 tests. These cover the server CLI, real Run and archive interfaces, authorization boundaries, and lost receipts.
- `python3 tools/plugin_smoke.py --binary <origence> --claude <claude> --codex <codex> --bind 127.0.0.1:0` and `python3 tools/installer_smoke.py --binary <origence> --claude <claude> --codex <codex>` passed. Both clients installed the shared package and reported Runs with no Origence binary on the client PATH.
- The previous Rust hook wrote pending Run and private archive records. After it exited, Node.js replayed the original v1 files with the same scopes, event IDs, and JSON payloads for both clients. Windows and live models were outside local verification.

## 2026-11-28 · CLI reduction and startup administrator registration

Based on main `340aa50`. Linux, Rust 1.98.0, Node 24, with synthetic data in temporary directories.

- `cargo fmt --all -- --check` passed. `cargo clippy --offline --locked --all-targets -j 3 -- -D warnings` passed for the default build and for the standalone AnySeek host build with `--no-default-features --features local-storage`.
- `cargo test --offline --locked --test local -j 3` passed 12, 6, and 5 tests filtered by `local_app::`, `client_hooks::`, and `workspace_access::`. They cover the binary command surface, the compatibility alias, preservation of the existing administrator, online workspace provisioning, and the actual hook.
- `python3 tools/anyseek_smoke.py --embedded --binary <origence>`, `python3 tools/mcp_smoke.py --local --binary <origence>`, `python3 tools/private_archive_smoke.py --binary <origence>`, and `npm test --prefix ui` passed. The local installer and console accepted plain install, rejected `--init`, and preserved data across reinstall and uninstall.
- Windows, Docker, live models, and native Claude Code / Codex sessions were outside this local verification.
## 2026-11-28 · Host build feature simplification

Based on main `496960f`, using Linux and Rust 1.98.0. `cargo clippy --locked --offline
--all-targets -- -D warnings` passed for the default, `host`-only, and `sqlite`-only builds.
The latter two used `--no-default-features --features host` or
`--no-default-features --features sqlite`. Format and diff checks passed. `cargo tree`
confirmed that the default links the AnySeek SDK and SQLite, `host` alone links SQLite,
and the core build with default features disabled has no SQLite dependency.

- `cargo test --locked --offline --no-default-features --features host --test anyseek`
  passed 7 tests and ignored 8. The remote host rejected missing remote configuration and `--local`.
- `cargo test --locked --offline --test anyseek` passed 6 tests and ignored 8.
  `python3 tools/anyseek_smoke.py --embedded --binary <origence>` passed and covered
  embedded AnySeek publication, diagnostics, replay, restart, and refusal to recreate a lost Catalog.
- `cargo test --locked --offline --no-default-features --features sqlite --test identity-layout`
  ignored all 3 diagnostics by default. Appending `identity_layout_before_after -- --ignored --exact`
  ran the selected diagnostic successfully.

A standalone AnySeek server, the Docker image, and native Windows builds were outside this local run.

## 2026-11-28 · Global knowledge retrieval review

Based on `14278f4`, using Linux and Rust 1.98.0. The HTTP protocol fixture verified
merged ranking across batches containing 257 approved chunks. Withdrawal during a
global body read left only the still-visible workspace hit in the final result. Existing
lost-response, pinned version, source deletion, and withdrawn Run replay checks also passed.

## 2026-11-28 · Move global knowledge content to AnySeek

Based on main `340aa50`, using Linux and Rust 1.98.0. Passed 232 library and 225 local
integration tests. The targeted global knowledge rerun covered a lost write response,
pending release isolation, cross-tenant reads, a pinned version, deletion of the private
original, tampered text rejection, and Run replay denial after withdrawal.
Strict all-target Clippy with all features and with only `sqlite`, Rust formatting,
and `git diff --check` passed.

`tools/anyseek_smoke.py --anyseek-binary <anyseek_server> --run python tools/mcp_smoke.py --binary <origence>`
verified HTTP/MCP global reads and restart with standalone AnySeek `6a46fc7`.
Native Windows and GitHub CI were not run.

## 2026-11-28 · PR #186 build and remote publication checks

Based on `24d847b`. Linux with Rust 1.98.0 reproduced the unused-code error in the build
without default features. Strict Clippy and the full test suites passed without default
features and with only `sqlite` after the fix.
`tools/anyseek_smoke.py --cargo-tests --binary <origence> --anyseek-binary <anyseek_server>`
passed eight real-backend contracts and the HTTP/MCP restart smoke using CI's pinned
standalone AnySeek `6a46fc7`. The lost-response test checks that the first and resumed
writes use the same operation epoch and that completion clears the SQLite retry record.

## 2026-11-28 · Publication retry, evidence, and retrieval storage cleanup

Based on `ca40c0c` (main `9275983`). Linux checks used Rust 1.98.0, Node 24.22.1,
and isolated fresh databases. `cargo test --locked --offline --lib --test local`
passed 232 library and 225 integration tests. Regressions cover restart after a lost
model-free publication response, digest tamper rejection, exact Run replay without
a stored rendered string during a retrieval outage, external reference permissions
and idempotency, exact retrieval of approved Skill packages, and completed Improve counts
and child receipts. Console type checking and 34 tests passed, including display
and removal of external references when access fails.

`python tools/anyseek_smoke.py --embedded --binary <origence>` passed publication,
diagnostics, replay, and restart with the real embedded engine. A loopback model fixture
and three Chinese knowledge documents also passed within-chunk summary AND matching,
independent ranking contribution, isolation from keyword retrieval, and restart.
Formatting, strict all-target Clippy with all features and with only `sqlite`, and
`git diff --check` passed. Native Windows, standalone remote AnySeek, real models, and
GitHub CI were not run.

## 2026-11-28 · Publication and experience copies

Based on main `9275983`, Linux verification used Rust 1.98.0 and isolated SQLite databases.
`cargo test --locked --offline --lib --test local` passed 234 library tests and 224 integration tests.
Formatting, strict all-target Clippy with all features and with only `sqlite`, and `git diff --check` passed.
Completed message batches retained exact receipt metadata. Failure and restart checks verified that
chunk identities and model call counts were preserved. Public experience reads confirmed that the
source event no longer duplicates the text and its rendered text matches the exact published version.
`tools/anyseek_smoke.py --embedded` and an isolated HTTP smoke verified publication and restart
against real embedded AnySeek, including multilingual experience text, removal of the SQLite copies,
and withdrawal. Native Windows and remote CI were not run.

## 2026-11-28 · Deployment administrators and peer workspaces

Linux verification used main `dc1f040`, Rust 1.98.0, Node 24.22.1, and isolated SQLite databases.
`cargo test --locked --offline --lib --test local` passed 234 library tests and 224 local integration tests.
The checks covered rejection of workspace keys for peer provisioning, create retries without replaying a raw key,
rotation preserving logical identity, membership grants, and workspace isolation. Rust formatting, strict all-target
Clippy for both all features and `sqlite` only, Node and Python syntax, `npm --prefix ui run check`, 34 UI tests,
and `git diff --check` passed.

Chromium 156.0.8078.79 ran `check-key-management-browser.cjs` against a real loopback service to verify
administrator password sign-in, peer workspace creation, the previous key returning 401 after rotation, and global
knowledge review. `check-console-session-browser.cjs` used a loopback fixture to verify workspace list isolation for
regular accounts, key sign-in, and deployment administrator inspection. An isolated local install verified that
`origence-deploy install --init` creates a password-based administrator, `--verify-write` writes and reads a synthetic
Run, reinstalling reuses the installation, and uninstalling preserves the database. An existing workspace install accepted
an explicitly provided deployment administrator key, enabled deployment administrator sign-in, preserved the existing workspace, and reused the setting
on rerun. Native Windows and remote CI were not run.

## 2026-11-28 · Sessions terminology in the console

Based on main `41a0ae2`, Node 24.22.1 on Linux passed type checking and 34 UI tests,
including retrying session history deletion over the original range. Chromium 156.0.8078.79
passed the console session, navigation focus, and narrow-screen emulated touch checks
against a loopback fixture. They covered new and legacy bookmarks, read-only sessions in
single-key workspaces, deployment administrator session viewing, and navigation focus in
both themes. All four updated Chinese and English documentation anchors were checked.
Windows and physical touch were not exercised.

## 2026-11-28 · Windows Agent setup key storage

Based on main `eb37e8f8fd401f1f24d7ef3db55238568dd8e7c9`. Linux with Node 24.22.1 and a loopback HTTP/MCP
fixture ran the setup entry point. A simulated Windows user environment covered default reruns, removal of
key strings from legacy records, the key-change guard, removal of setup-owned values on uninstall, and
preservation of user-set values. The Linux setup, rerun, and uninstall also passed with fixtures.
Rust 1.98.0 formatting and all-target strict Clippy, Node and Python syntax checks, and `git diff --check`
passed. The updated native Windows installer smoke assertions are awaiting a Windows run.

## 2026-11-28 · Console sign-in switch and lighter styling

Based on main `91479ea`, Node 24.22.1 on Linux passed `npm --prefix ui run check` and 34 UI tests.
Chromium 156.0.8078.79 against a loopback fixture passed `check-console-session-browser.cjs`,
`check-navigation-focus-browser.cjs`, `check-narrow-touch-browser.cjs`, and `check-asset-tabs-browser.cjs`.
The checks covered one-form account/key switching, keyboard focus, clearing credentials, sign-in with and
without configured accounts, and navigation and page layout at widths from 320 to 1440px.
At 375px the key sign-in link had text contrast of 7.55:1 in light mode and 10.45:1 in dark mode.
Its emulated touch target was at least 44×44 CSS px. Windows and live deployments were not exercised.

After adjusting the overview layout and palette on PR #180 based on `6781757`, the same type
check, 34 UI tests, and four Chromium regressions passed again. At 375px the revised key sign-in
link measured 7.49:1 in light mode and 10.66:1 in dark mode, with an emulated touch target of at
least 44×44 CSS px.

## 2026-11-28 · Installer defaults to archiving private turns for the project

Local verification used a worktree based on main `493e38b`, Windows, Rust 1.98.0, Node 24.15.0, and fresh test databases.
`cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, `node --check tools/install.mjs`, Python parsing of the installer smoke script, and `git diff --check` passed.
`cargo test --locked --test local -- turn_sync::` passed one test covering both client hooks, pausing with an empty setting, project isolation, and turn retry.
`cargo test --locked --test local -- client_hooks::` passed six tests.

## 2026-11-27 · Single-key deployment and global knowledge cleanup

Windows validation used PR #178 at `ec3aebc` with the cleanup changes, embedded AnySeek, and Rust 1.98.0.
`cargo fmt --all -- --check` and `cargo clippy --locked --all-targets -- -D warnings` passed.
`cargo test --locked --test local` passed nine tests across the `global_knowledge`, `workspace_access`, and `mcp_runs` filters.
Manual SQL review confirmed that approval still reads one table within the same transaction, orders rows by starting byte, and verifies the content hash.
After fixing Agent connections access, `cargo test --locked --test local -- mcp_http` passed four tests. A real MCP handshake appeared in the workspace key's own activity list. Selecting another workspace in the same tenant returned 403. Console tests verified local activity and cross-workspace denial.
After updating the existing permission assertions, `cargo test --locked --all-targets` passed 485 tests with eight ignored by configuration.

`npm --prefix ui test` passed 34 tests on Node 24.15.0. `node ui/scripts/check-console-session-browser.cjs` passed in local Chromium against the fixture server, including review pagination and retry, opening the pinned release according to search scope, and both account and workspace key sign-in.
The public Windows deployment launcher passed sign-in and Run reads for both modes in temporary directories. Fresh deployment also verified administrator sign-in and started without creating an account database while the inherited account database path was absent. Membership mode still created and used the managed account database.
The local checks did not rerun Linux or the full native agent installer suite.

## 2026-11-27 · MCP and native client CI contracts

Based on PR #178 at `37129e8` and its follow-up changes, with Rust 1.98.0, fresh isolated Windows
databases, and embedded AnySeek. Formatting, strict Clippy, Python and Node syntax checks, and
`git diff --check` passed. The original Linux CI failed while checking MCP input fields.
The local Windows `tools/mcp_smoke.py --local` run passed schema checks for four protocol
requests, pinned global lookup, denial before approval and after withdrawal, safe errors, and reopen.

Native Windows client acceptance used Codex 0.171.0 and Claude Code 2.1.330. Codex returned five
enabled hooks before the fix, while the old assertion expected four. With the updated contract,
`tools/plugin_smoke.py --bind 127.0.0.1:0` passed native install, default and selected workspace
access, historical version lookup, Run hooks, and uninstall for both clients. Port 8080 was
already occupied, so the native smoke used an ephemeral loopback port. Installer acceptance adds a real offline key-rotation case,
and checks that HTTP and MCP resolve the same logical key and session.

## 2026-11-27 · Global knowledge and deployment key provisioning

Verified on a Windows working tree based on `55c0ece`, with Rust 1.98.0, Node 24.15.0, and fresh databases.
`cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, and `git diff --check` passed.
`cargo test --locked --lib --quiet` passed 233 tests. The isolated `cargo test --locked --target-dir
target/run-admin-check --test local --` passed 62 selected tests across global knowledge, workspace access,
sessions, evidence bundles, catalogs, semantic extraction, HTTP/MCP, Runs, and retrieval. The new case verifies
cross-tenant access, pinned versions, rejection, review after reopen, combined recall, and failure to replay
prepared Run context after withdrawal. An older assertion was updated for same-workspace administrator trace access.

`npm test` passed 34 tests in an isolated UI checkout. Local Chrome passed `check-console-session-browser.cjs`
for workspace submission, deployment review, approved browsing, withdrawal, login, and read-only inspection.
An isolated Windows deployment with real SQLite and embedded AnySeek verified key issuance through
`origence-deploy --init`, both console login modes, publication and combined recall, withdrawal, install replay,
backup before forced reinitialization, and database preservation on uninstall. The deployment and installer browser scripts passed Node syntax checks.
The full client installer smoke script passed Python syntax checking. Linux verification was unavailable.
The existing dev deployment was left in place.

## 2026-11-27 · Automatic extraction for single-key conversations

Verified on a Windows working tree based on `55c0ece`, with Rust 1.98.0 and fresh test databases.
`cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, and `git diff --check` passed.
`cargo test --locked --lib --quiet` passed 233 tests. The running service held `origence.exe` open in the default
target directory. `cargo test --locked --target-dir target/run-admin-check --test local --` passed 48 selected
workspace, session, semantic extraction, catalog, HTTP/MCP, Run, and retrieval tests. The isolated CLI build passed
single-key workspace creation, workspace-key rotation, and deployment administrator key issuance on a fresh database.
The same target passed `local_app::local_host_api_cli_mcp_models_and_recovery` as an additional test
covering existing extraction, HTTP, MCP, and recovery.
Real SQLite and synthetic AnySeek and model endpoints verified the archive receipt, service reopen,
key rotation, retrieval and workspace isolation for the extracted memory, and replay after deletion with the original
job and conversation intact. Real-model extraction quality and Linux were untested.

## 2026-11-27 · Read-only deployment administrator inspection

Verified on a Windows working tree based on `55c0ece`, with Rust 1.98.0, Node 24.15.0, and fresh test databases.
`cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, and
`git diff --check` passed. All 233 library tests passed. `cargo test --locked --test local --no-run`
returned 1 because the running service held `origence.exe` open. The newly built `local` executable passed
22 selected integration tests. Real SQLite and a synthetic AnySeek archive verified cross-tenant reads of
sessions, Runs, and published content, rejection of IDs from another workspace, denial of workspace credentials
at administrator endpoints, denial of administrator credentials for workspace writes, cache prevention, and key rotation.

`npm test` passed 34 tests in an isolated UI checkout. The local Chrome run of
`check-console-session-browser.cjs` used a synthetic API to exercise administrator sign-in, workspace switching,
and reads of original turns, Run events, and memory. Workspace-key and account sign-in regressions passed.
Linux verification was unavailable. The running dev service kept its existing version.

## 2026-11-27 · Single-key workspaces and console sign-in

Verified on a Windows working tree based on `55c0ece`, with Rust 1.98.0, Node 24.15.0, and fresh test directories.
`cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, `git diff --check`, and
`node --check tools/installer/protocol.mjs` passed. `cargo test --locked --lib --quiet` passed 233 tests.
`cargo test --locked --test local --no-run` returned 1 because the running service held `origence.exe` open.
The new `local` integration test executable passed 21 selected workspace-key, catalog, HTTP/MCP, Run, and retrieval tests.
They cover workspace scope, refusal to issue another credential, archive continuity after rotation, memory deletion, and
HTTP 403 for deletion of original turns through either the session or source endpoint. Integration uses real SQLite and a synthetic AnySeek fixture.

`npm test` passed 34 tests in an isolated UI checkout. `check-console-session-browser.cjs` passed in local Chrome.
Coverage includes workspace-key sign-in, the single workspace, read-only archive controls, reload, and existing account sign-in.
The only local WSL distribution was Docker Desktop's internal distribution, with its engine stopped. Linux verification was unavailable.
The running service kept its database and build artifacts.

## 2026-11-27 · Read-only workspace administrator access to Run traces

Based on `eef2134` on Windows with Rust 1.98.0, Node 24.15.0, and fresh test databases.
`cargo fmt --all -- --check` and `cargo clippy --locked --all-targets -- -D warnings` passed.
`cargo test --locked --lib` passed 233 tests. `cargo test --locked --test local --no-run` exited 1 while updating
`origence.exe` held open by the running service. The newly built `local` test executable passed 20 relevant integration tests.
The public library, HTTP, and MCP checks covered access to recorded event bodies for same-workspace admins,
isolation for other roles and workspaces, pagination, prefix and write restrictions, denial of original private source access,
and preservation of event positions with unavailable-source counts after withdrawal.

`npm.cmd --prefix ui test` passed 33 tests, including an administrator opening another key's trace with read-only controls
and link behavior with older API responses. `check-navigation-focus-browser.cjs` passed in local Chrome.
The live UI served the asset that reads the backend authorization flag. Linux and live API deployment were untested.

## 2026-11-27 · Remove the metering panel from the Run overview

On the Windows working tree based on `eef2134`, with Node 24.15.0 and Rust 1.98.0,
`npm.cmd --prefix ui test` passed all 32 tests. Coverage includes rendering the trend when the
API returns populated or empty metering, switching windows, and retrying.
`node ui/scripts/check-navigation-focus-browser.cjs` passed in Chrome 158.0.8127.88, covering chart width,
keyboard, hover, and touch at 1440, 1024, and 320 pixels.
`cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, and
`git diff --check` passed. The running local console served the updated frontend assets.

## 2026-11-27 · Standalone AnySeek collection limit compatibility

On Linux x86-64 with Rust 1.98.0 and fresh synthetic stores, standalone AnySeek Release
`74d48d92db27d4fa155ce38004ac079f3bf92835` was paired with Origence `d34804c` and the fix.
The baseline exited during ordinary asset publication after receiving collection Info without
`max_records`. The fixed HTTP path ingested, published and found the original text in search.
Both builds matched the private archive `directory_sha256` before and after paired restore,
then passed the turn list, readback and withdrawal checks. [AnySeek #229](https://github.com/TheLudlows/anyseek/issues/229)

- `cargo fmt --all -- --check` and `cargo clippy --locked --all-targets --all-features -- -D warnings` passed.
- `cargo test --locked --test anyseek` passed six cases. Collection checks cover omitted, positive and invalid advertised Record limits and still require a positive `max_candidates`.
- `python3 tools/anyseek_smoke.py --anyseek-binary <frozen Release> --binary target/debug/origence --test-executable <test binary from the prior command>` passed eight real-backend contracts and the HTTP, MCP, service reopen and withdrawal checks.
- The legacy Info shape uses a contract fixture. The live probe used the Linux binary above.

## 2026-11-27 · Remove interval details from the Run overview

Based on `3a341e4` on Windows with Node 24.15.0 and Rust 1.98.0. `npm --prefix ui test` passed all
32 tests, including the overview chart and metering after removal of the collapsible table.
`node ui/scripts/check-navigation-focus-browser.cjs` passed in local Chrome and covered responsive
chart layout plus keyboard, hover, and touch input.

`cargo fmt --all -- --check` and `cargo clippy --locked --all-targets -- -D warnings` passed.
`cargo test --locked --test local catalog::` exited 1 when updating `origence.exe` held open by the
running service. The newly built integration test executable passed all seven tests matching
`catalog::` and all three matching `foundation_http::`, including administrator directory visibility
and owner-only trace access. The live UI served the updated frontend asset. The running API uses
the older role constraints and was kept on its existing binary.

## 2026-11-27 · Workspace ID in the Run overview

Verified `3f86479` on Windows, based on `d72a71a`. With Node.js 24.15.0, `npm test` in `ui`
passed all 32 tests, including coverage for displaying the active workspace ID in the Run overview
and omitting it from the sidebar. With Rust 1.98.0, `cargo fmt --check` and
`cargo clippy --locked --all-targets -- -D warnings` passed. `git diff origin/main --check` passed.
Real browser checks and the Rust test suite were not run.

## 2026-11-27 · Writers can review and publish

Based on main `d34804c`, using Linux, fresh synthetic databases, and Rust 1.98.0. Skill
regressions used separate writer credentials to submit, approve, and publish. They checked reader
denial, private candidate and Run isolation, stale approvals, and source withdrawal. Workspace
regressions covered role changes, rejection of the former reviewer role, writer restore and job
retry, and administrator-only cleanup.

234 Rust library tests, 220 local integration tests, and 1 Skill CLI test passed.
Node type checking, 32 UI tests, and 12 managed Run tests passed. Real Chromium verified the three
API key roles, workspace grants and rotation, and the Skill submission, approval, and publication
flow. Strict Clippy passed with all features, SQLite only, and without default features.
Formatting passed. Windows and upgrades of existing databases were untested.

Cleanup based on `88bb7a0` consolidated role validation and removed the unused generic
permission parameter from job retry. The same 455 Rust tests and 32 UI tests, Node type
checking, strict Clippy, formatting, and relative documentation link checks passed on
Linux. Chromium and Windows were not rerun for the cleanup.

## 2026-11-27 · Console sign-in and content layout

Based on main `d34804c52560936e0c654ef40a0440fba3a23ca8`. Node.js 24.22.1 type checking and 32 UI tests
passed. Rust 1.98.0 formatting and strict all-target Clippy passed. Chromium 156.0.8078.79 on Linux
used synthetic loopback data to check the single-column sign-in, retry after invalid credentials,
workspace switching, sign-out, keyboard focus, touch targets, the Run chart, and knowledge list and detail
layouts. Checks covered 320 to 1440px and both color schemes. Knowledge detail checks also covered
source tabs, pinned versions, and comparisons. Measured detail text contrast ranged from 6.52:1 to 9.63:1.

On main `3a341e4`, the 32 UI tests, type checking, and the Chromium checks above passed again.
On main `493e38b`, 34 UI tests and type checking passed. Chromium verified member-account, workspace-key,
and deployment-admin sign-in, global knowledge submission and review, navigation focus, touch targets,
content and version comparison, and the simplified Run trend.

## 2026-11-27 · Direct private archive deletion

Based on main `7b362c6d6aeed56fb4d438df00a2c08e356c7830` on Linux with fresh synthetic data.
`tools/private_archive_smoke.py` passed with embedded and standalone AnySeek (`6a46fc7`).
It covered single-turn deletion, multi-batch clears and same-range retries, retention of newer turns,
rejection of delayed writes, failure before deletion, lost responses after deletion, retained Run
events with blocked replay, and offline paired recovery.

On Rust 1.98.0, 234 library tests, 220 local integration tests, and 7 long-term memory
tests passed. Formatting and strict Clippy passed for all features and for SQLite only.

Node type checking and 32 UI tests passed. Chromium used the real console proxy and loopback API
to verify retry after a lost delete response, preservation of turns above the cutoff, and the
360px layout. Navigation focus passed at 1440, 1024, 320, 736, and 375px, with both color schemes
at 736/375px. The checks used synthetic data. Windows and production migration were untested.

## 2026-11-27 · Project cleanup-after-change skill

Based on main `241374ed0f960a4aff67acb3e62a4c09ff5cea0f`. This change only updates project instructions, the skill, and documentation references.

- Reviewed the 5 sections and 27 rules in both skill languages, YAML frontmatter, interface metadata, and implicit invocation. `git diff --check`, `git diff --cached --check`, and Python 3 / PyYAML checks passed.
- Maintain only the root `AGENTS.md`. Confirmed that its translated mirror had no unique constraints before removing it. Audited all 80 Markdown files and 120 script, workflow, and configuration files at commit `845aeab839716c6a32dc7741cfa727ad13019ed7`, repaired current navigation and the SQL-constraint anchor, and documented the exception to bilingual maintenance. No bilingual check script depended on the mirror.
- Reference and anchor checks passed; other historical validation entries remain intact. Runtime code was unchanged, no tests were added, and Rust or Node.js builds and test suites were not run. These checks do not establish runtime or CI validation results.


## 2026-11-27 · Private Q&A on fresh databases

Based on `c385544f8723f30f51654ac79d1c64143ff47716` on Linux x86_64 with Rust 1.98.0.
The standalone AnySeek server used CI pin `6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a`.

- `cargo test --locked` passed 481 tests. Eight real-backend AnySeek contracts also passed.
  All-target Clippy passed with `-D warnings` for SQLite only and all features.
  Formatting, documentation links, and diff checks passed.
- `tools/private_archive_smoke.py` exercised the CLI, HTTP, and MCP with both backends.
  It covered private search and shared search isolation, ordered reads, credential rotation,
  failed commits and lost receipts, withdrawal races, Run replay, SQLite rejection of
  private Q&A writes, and a paired restore with `archive-verify`.
- Synthetic databases from before #168, from #168, and from the preceding #170 commit
  were rejected by both `serve` and `archive-verify`. The SQLite file SHA-256 remained
  unchanged. Local validation covered Linux and stopped copies.

## 2026-11-27 · Native private turn directory and direct experience publication

Based on main `a542ff0af5cd6ac8a315d6fe8d4a6c5f99734f57` on Linux x86_64 with
Rust 1.98.0. Standalone AnySeek used CI pin `6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a`.

- The default Rust suite passed 482 tests and the real AnySeek contracts passed another 8.
  All-target Clippy with warnings denied passed
  for SQLite only and all features. Formatting and links passed.
- The private archive smoke passed through the actual CLI, HTTP, and MCP on both backends.
  It checks the absence of a SQLite directory row for ordinary turns, exact and ordered reads,
  key and workspace isolation, lost receipt recovery, late writes and withdrawal races, mixed
  Run source checks, and stopped paired restore.
- Isolated tests ran `copy / verify / purge` for the pre-#168 SQLite bodies and explicit
  admission of a #168 store. They compared original SQLite bytes, old IDs, withdrawals, and
  mixed pagination order. Five concurrent first submissions returned the same receipt.
- With models disabled, HTTP and MCP published experiences from human confirmation and
  a pinned document version without a private turn archive. Both backends returned the
  published experiences and hid the document-based experience after source withdrawal.
  Existing Improve and effective-date fact paths retained their separate behavior.

All checks used disposable synthetic data. Native Windows, production data migration,
and online restore remain outside this validation.

The follow-up review starts from `97d0bc6e264250c8cc939d3c66a294f22a4c19c7`.
The actual CLI, HTTP, and MCP smokes ran again with embedded and standalone AnySeek.
A missing known archive group returns 503 on source, turn, and context reads. Withdrawing
an unreferenced turn by source ID creates no SQLite dependency proof. The restore manifest
changes with a logical withdrawal and stays fixed when cleanup removes the withdrawn record.
A concurrent Run preparer replays the committed result and leaves proofs only for the
selected turns. Direct publication and Improve Learning regressions also passed.
The follow-up default Rust suite passed 482 tests and the real AnySeek contracts passed eight.
Strict SQLite-only and all-feature Clippy, formatting, and link checks passed.

## 2026-11-27 · AnySeek private turn archive

Origence is based on `af9030310bd5d313e23d9ac42373fa0b1e7d38a7`. The embedded SDK remains
`5626dadfd5414b294a3cf0f6b845f5261760f68b`. Standalone AnySeek was built from the CI pin
`6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a` with Rust 1.99.1. Origence verification used
Rust 1.98.0 on Linux x86_64 and synthetic turns in disposable stores.

- `cargo fmt --package origence -- --check`, `cargo clippy --locked --all-targets -j 2 -- -D warnings`,
  `cargo test --locked -j 2 --no-fail-fast` (484 passed), and `git diff --check` passed.
  `python3 tools/anyseek_smoke.py --anyseek-binary <CI fixture> --cargo-tests` passed 8 additional
  real-backend contracts with just `local-storage`. Compilation checks passed with no default
  features and with the standalone `sqlite` and `local-storage` feature sets.
- `python3 tools/private_archive_smoke.py --binary <origence> --legacy-binary <af90303-binary>`
  passed through the embedded CLI, HTTP, and Streamable HTTP MCP. Adding
  `--anyseek-binary <CI fixture>` passed against the pinned standalone server. Both covered exact
  and ordered reads, UTF-8 limits, keyword, synthetic vector and hybrid search, scope separation,
  credential rotation, shared search isolation, Run replay and legacy prefix verification, batched migration, explicit purge,
  repeat execution, and stopped paired restore. Restore compared the ordered directory digest,
  SQLite confirmation sequences, engine version, and AnySeek visible sequences.
- The standalone run injected a pre-write failure, an expired epoch, a lost write receipt, missing
  group members, a hash mismatch, a late write after withdrawal, and revocation during delivery.
  It killed the offline migration process after the native commit and before SQLite confirmation.
  Re-running recovered the same turn. SQLite files and Run replay were checked for leaked bodies.
  The Improve regression checked that snapshots keep references and durable quotes are digests.
- Windows, real embedding quality, object storage and online/cross-version snapshots, and migration
  of real sessions remain outside this validation.

The PR was rebased onto main `8d6605ff6dcb4ceaa60c72cd5a9106dcd2525461`. The embedded
and pinned standalone private-archive smokes, all 8 real-backend contracts, and the full live
HTTP MCP smoke ran again. Mixed context kept #165's before/after values and exact provenance
and denied the private route to readers. A new standalone test withdrew a cited shared source
while a mixed Run replay waited on a private body read. Replay returned 404 and the authorized
private turn remained readable. The purged synthetic authority files passed the body check
and the untouched pre-cutover backup still exposed its original to authorized test code.
Verification covered active files and logical visibility. Physical erasure of SQLite pages,
historical WAL, and backups was outside the test.

The #168 cleanup starts from `4bfab721e981348024b14a7053d6e4568443e720`. Strict all-target
Clippy passed with SQLite only and all features. The default Rust suite passed 478 tests.
Seven internal tests for the retired SQLite body scan were removed. Current Context, Run replay, and Improve tests
still cover authorization and evidence references. The embedded and pinned standalone archive
smokes verify that an invalid copy limit leaves the schema untouched, an unmatched legacy source
blocks purge, and a source of the wrong kind cannot be read or retrieved. The standalone smoke
also withdraws a turn while Context waits on the private body read and checks that final delivery
omits it. Purge leaves the pre-cutover synthetic backup intact.

## 2026-11-27 · Dated reimbursement policy in everyday context

Based on main `1a8544b647613864582354bc9f5942e69426b463` on Linux x86_64 with Rust 1.98.0,
Node.js 24.22.1, and Chromium 156.0.8078.79. HTTP `/v1/context` and MCP `context_bundle`
covered a natural Chinese query, effective dates, same-day conflicts, missing evidence, byte
budgets, workspace isolation within a tenant, and recomputation after withdrawal. Chromium
used the built console, live local host, and worker to verify original UTF-8 highlighting for
writers, pinned published excerpts for readers, and denial when reopening a withdrawn citation.

The default Rust suite passed 485 tests with 8 AnySeek tests ignored by default. Formatting,
strict all-features all-targets Clippy, 31 UI tests, embedded HTTP MCP smoke, 3 MCP schema tests,
and both Chromium context citation regressions passed. [Commands](VALIDATION.md#2026-11-27--日常上下文召回带日期的报销上限)

An extraction fixture supplied synthetic responses. Windows, live models, native Agent clients,
and the official pilot remain unverified.

PR #165 review added a confirmed explicit value alongside a dated topic with the same full
identity. Before the fix, the HTTP historical response returned both values. The HTTP and MCP
regression covers historical, current, unknown, conflicting, and budget-limited reads. It also
checks that an extra identity condition keeps a separate value eligible and that conflict
reporting follows the selected business time.

After syncing main `af9030310bd5d313e23d9ac42373fa0b1e7d38a7`, HTTP and MCP Run preparation
returned `INVALID_ARGUMENT` for `as_of_ms` after checking write access and ownership. Neither
request recorded an event, and preparation without the date succeeded using the same event ID.
The standalone HTTP/MCP date recall and identity/budget regressions passed on the updated main.

## 2026-11-27 · Draft Skill candidates from Run details

Based on main `1a8544b647613864582354bc9f5942e69426b463` on Linux x86_64 with Rust 1.98.0,
Node.js 24.22.1, and Chromium 156.0.8078.79. The real console and Origence ran on loopback
with a fresh temporary directory and synthetic data. Account sign-in and Run navigation
verified the exact prefix, explicit disclosure, idempotent retry after a lost save response,
reopening the candidate, invalidation of approval after a basis-only edit, and narrow layout.
The same host verified reviewer isolation, publication permission, package contents,
cross-workspace denial, and source withdrawal. The official pilot and native client loading
were outside this run. See the [commands](VALIDATION.md#2026-11-27--从-run-详情起草-skill-候选).

## 2026-11-27 · Restore AnySeek default keyword AND

On main `0c1f815bf579c8c653e47e2cc8ea254bc7e182b7`, a partial-term query matched incorrectly.
The original real-backend suite had 7 passes and 1 failure. The fix was tested on main
`1a8544b647613864582354bc9f5942e69426b463` on Linux x86_64 with Rust 1.98.0. The standalone AnySeek
fixture was built from the CI pin `6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a` with Rust 1.99.1.

`python3 tools/anyseek_smoke.py --anyseek-binary <anyseek_server> --cargo-tests --binary <origence>`
passed all 8 real-backend contracts. The public Rust library, HTTP, and Streamable HTTP MCP covered
default keyword queries with all, some, or none of the terms present. The suite also checked cross-workspace
isolation, key revocation, source withdrawal, citation locations, publication and Run replay, and restart.
The default Rust suite passed 484 tests, with the 8 real-backend contracts run separately. Formatting,
strict all-target Clippy, embedded AnySeek startup and restart, and separate HTTP, MCP, and Node UI smokes
passed. All 24 synthetic keyword seed queries completed with zero query errors. Verification used synthetic
data and zero model calls. Windows, real-model retrieval quality, and the official pilot remain open.

## 2026-11-27 · Run overview and roadmap cleanup

Based on main `1a8544b647613864582354bc9f5942e69426b463` on Linux x86_64 with Node.js 24.22.1, Chromium 156.0.8078.79,
and Rust 1.98.0. `npm --prefix ui run check` and `npm --prefix ui test` passed (31 tests). Chromium passed
`check-navigation-focus-browser.cjs` and `check-console-session-browser.cjs`, covering trends, metering, responsive navigation,
retry focus, and account sessions. Browser sign-in against local Origence, the Node console, and fresh SQLite verified the
24-hour and 7-day trends for 26 synthetic Runs, reported duration, tokens and cost, and loading the 26th Run through the Run list.
The overview displayed service readiness with the page-count card removed. Replaying the legacy field with the same idempotency key
returned the same receipt. Changing only `publish_if_authorized` returned HTTP 409.
`cargo fmt --all -- --check` and `cargo clippy --locked --offline --all-features --all-targets -- -D warnings` passed.
`cargo test --locked --offline --no-default-features --features local-storage --lib --test local --test memory-consolidation --quiet`
passed 239 library, 218 local integration, and 6 long-term memory tests, including Run statistics and metering and both legacy
extraction endpoints and controlled extraction. Private integrations and formal pilots were untested.

## 2026-11-27 · Simplify standalone evidence capture and display

Based on local extraction commit `0d84a6c99ad6271af8c74f4274c0b3489e2f043d`. Local HTTP
tests used synthetic model responses and checked version-free targets, the saved admission
version, idempotent replay, stale explicit versions, and concurrent first publication.
Older standalone extraction evidence remained readable by fixed version.

239 library tests, 217 local integration tests, 6 long-term memory tests, formatting, and
strict all-feature all-target Clippy passed. Node type checking and 31 UI tests passed.
The UI tests covered the capture form, standalone evidence details, and fixed references.
Chromium passed the asset tabs and version comparison regression at 320, 375, 736, and
1024px in both color schemes and reader/writer roles. The verification ran on Linux.

On `a989e7f2fcb4bb5f642ee28590f6ddd914b82e8c`, the two older extraction endpoints now share
publication logic, and asset reads fetch identity in the existing query. The Rust, Node, and
Chromium checks above passed again on Linux, including authorization, fixed-version reads,
withdrawal, and replay.

## 2026-11-27 · Append extracted evidence

Based on main `c1ab0d5a82b5e098f699288c78dcb6b1f99f0cf2` on Linux x86_64 with Rust 1.98.0.
239 library, 217 local integration, and 6 long-term memory tests passed. Formatting, strict
all-target all-feature Clippy, Node type checking, and 30 UI tests passed.

A local HTTP service with synthetic model responses verified separate conflict evidence, rejection
of the former `allow_update` field, explicit correction, retry and withdrawal. Both older extraction
endpoints kept the existing version while saving separately retrievable evidence. Long-term memory
tests checked effective dates, same-day conflicts, and recomputation after withdrawal.

## 2026-11-26 · Incremental private turns for Codex and Claude Code

On main `a5fbcd230795e2132362b6d5ae9a0240a8b36e53` with Linux x86_64 and Rust 1.98.0,
synthetic hooks in separate processes and a real HTTP host covered pairing, redaction, offline staging,
byte-for-byte replay, concurrency, conflicts, scope, withdrawal, and unknown evidence use in retrieval
and Improve. Formatting, strict all-features Clippy, 239 library tests, 216 local integration tests,
and 3 Python MCP schema tests passed. HTTP MCP smoke passed with embedded AnySeek and the CI-pinned
standalone AnySeek `6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a`, built with Rust 1.99.1.
Native clients, live models, and Windows and macOS paths await verification.

On 2026-11-27, review cleanup on main `224e1897ffe9fd886b706adb3d007a7e1e24e694` passed formatting,
strict all-features Clippy, 239 library tests, 216 local integration tests, 3 Python MCP schema tests,
and standalone AnySeek HTTP MCP smoke. The standalone AnySeek contract suite had 7 passes and 1 failure.
The missing-term search assertion at `tests/anyseek.rs:145` also failed on clean main.

## 2026-11-26 · Management console visual update

Based on main `a5fbcd230795e2132362b6d5ae9a0240a8b36e53`. Node.js 24.22.1 type checking,
30 UI tests, and Rust 1.98.0 formatting and strict Clippy passed. Chromium 156.0.8078.79 used
loopback synthetic data to verify the side-by-side chart and metering at 1440px, stacking at
1024px and 320px, light and dark navigation at 736px and 375px, sign-in, workspace switching,
keyboard focus, and retry. Measured text contrast on knowledge details ranged from 6.0259:1
to 8.1043:1. A coarse pointer was emulated at 320px, 375px, and 736px to check hit targets for
sign-out, dialogs, and disclosure controls.

See the [Chinese record](VALIDATION.md#2026-11-26--管理控制台视觉更新) for the commands.

## 2026-11-26 · Run creation chart

Based on main `78f08ab95494eb9cca9944e3a87fa0181374e1ef`. Node.js 24.22.1 type checking and 30 UI
tests passed. Chromium 156.0.8078.79 used loopback synthetic data at 1024px in light mode and
320px in dark mode to check the 24-hour and 7-day intervals, zero baseline and proportional columns,
local timestamps with millisecond boundaries, keyboard and hover, an emulated tap, collapsed
details, and retry focus. The 736px and 375px light and dark navigation checks passed. Under
Rust 1.98.0, formatting, strict Clippy, and two local integration tests for Run counts and metering passed.

```sh
npm --prefix ui run check
npm --prefix ui test
NODE_PATH=/path/to/playwright/node_modules CHROMIUM=/path/to/chromium \
  node ui/scripts/check-navigation-focus-browser.cjs
cargo test --locked --no-default-features --features local-storage --test local catalog::run_
```

## 2026-11-26 · Separate Agent setup and local deployment

On main `13e2a4cb7bea7e97f67525d138453b6f9a0fdba1`, Linux tested native Claude Code, Codex, and
Chromium. Deployment started the API and console. Agent setup connected both clients while the
console was running, with Codex using a non-default API port. The smoke test checked legacy journal
upgrade, repeat install, invalid credentials, Hook Run readback, independent rollback, retention
of a user-edited Codex MCP entry, and data backup. Node type checking, 30 UI tests, Rust formatting,
and strict Clippy passed. The native Windows workflow includes the split test, which has yet to
run on Windows or macOS. [Installation guide](INSTALLER.en.md)

Run `python3 tools/installer_smoke.py --binary target/debug/origence --claude /path/to/claude --codex /path/to/codex`.
Add `--browser` and set `NODE_PATH` and `CHROMIUM` for Chromium.

## 2026-11-26 · Origence local installer

Based on main `b4e8879fa952b5afd729fd5b89a630c6d5705696`, Linux x86_64, Rust 1.98.0,
Node.js 24.22.1, native Claude Code 2.1.330 and Chromium 156.0.8078.79.
The installer started the live local API and console on non-default ports with spaces in the binary
and data paths. MCP initialization, all 11 tools, and session identity passed. Claude Code reported
the installed plugin connected. Chromium signed in with the generated account and read the Run
recorded by the real hook executable from a synthetic event. New Bash and Zsh processes loaded the
persisted settings. Reruns reused listeners and the probe Run, the reader key skipped the write,
an invalid key returned 401, reinitialization backed up the old database, and uninstall restored
shell settings while preserving a subsequent unrelated edit. A new install reused a running API
and left it up on uninstall. A clean distribution built the console and installed the pinned Claude
package via npm. Strict Clippy, 215 local Rust integration tests, Node type checking, 29 UI tests,
and the existing native two-client synthetic plugin check on a non-default port passed.

Reproduce with `python3 tools/installer_smoke.py --binary target/debug/origence --claude /path/to/claude`.
Set `NODE_PATH` and `CHROMIUM` and add `--browser` for the Chromium check. The run used loopback
and synthetic events with no live model. The native Windows acceptance workflow can exercise registry
rollback and fresh process inheritance. Windows and macOS paths have not yet been executed for this installer.
[Installer guide](INSTALLER.en.md)

On installer commit `6f8bf7a`, reran the Linux native Claude Code and Chromium acceptance.
`origence uninstall` rolled back shell and PATH changes from outside the checkout and preserved the database
and backup. A repeated call skipped, and legacy state pointed to the script. Rust formatting and strict Clippy passed.

Based on main `2c8a7147a7b4f2c6fadd447a256a726d65ba3abc`, standalone `origence-setup install`
and `origence-setup uninstall` passed the native Claude Code and Chromium integration on Linux.
Setup launched outside the checkout, new Bash and Zsh processes found it on PATH, and uninstall
ran outside the checkout. Repeated uninstall skipped. Rollback restored user settings and preserved
the database and backup. The backend help had no setup commands. Rust formatting, strict Clippy,
Node type checking and 30 UI tests passed. The Windows .cmd entry is wired into the native workflow
and has yet to run.

Using main `620188115c89b20bc1411f5ec1e48b93f68548eb` as the base, fix commit
`4e3d95fc3ea495e6beaf7138d4cec6c52a894dc6` passed installer acceptance
on Windows Server 2025 (10.0.26100), Node.js 24, and native Claude Code 2.1.330. A missing
`origence.exe` produced the `--origence` diagnostic before workspace data was created. A first install
through `.cmd` verified the Claude MCP connection, console sign-in, and Hook Run readback. A new
process received the credentials and PATH from the user registry. Reruns reused services and the
probe Run, an invalid key returned 401, and forced reinstallation backed up the original database.
Uninstall from outside the checkout restored the original registry values and types, removed the
Claude Code plugin, and preserved the database and backup. Repeated uninstall skipped. The same
commit passed the native Claude Code and Chromium acceptance on Linux, Rust formatting, and strict
Clippy. These runs used loopback services and synthetic data with no live model calls.
[Windows acceptance](https://github.com/TheLudlows/Origence/actions/runs/45813998221)

## 2026-11-26 · Codex commands and Claude SDK cancellation

Tested `2396dfa3ffd303c0cbfbd63068930fb36926ab8b` on main
`b4e8879fa952b5afd729fd5b89a630c6d5705696`, Linux x86_64, Rust 1.98.0 and
Node.js 24. Formatting, strict local-storage Clippy, 236 library tests, 215
local integration tests, Node type checking, and 30 UI tests passed. Twelve
managed Run fixtures covered command correlation, missing fields, explicit
zero, byte-identical retry, the metadata allowlist, out-of-order cancellation
receipts and results, other prompts, older receipts, timeouts and late
cancellation. The pinned SDK was installed and its `query` export verified.

A loopback check ran the actual Origence HTTP host, temporary SQLite, the Node
relay and Chromium. Synthetic Codex notifications went through the CLI and
were replayed. A Claude SDK fixture exercised all three cancellation stages.
Chromium showed exit codes, durations, unknown values, acknowledgement and
confirmed interruption separately. Private payloads were absent from the Run
and the business outcome stayed unknown. This check used synthetic protocol
events. Managed execution with native clients and live models is unverified.

## 2026-11-26 · #89 End-to-end expense trace preflight

Based on main `3984085ca5872dc68ea44b062e2d0791f92102a3`, using Linux x86_64, Rust 1.98.0,
Codex 0.171.0, and Chromium 156.0.8078.79. The native Codex app-server used HTTP MCP to create a Run,
prepare policy v2, and record a synthetic completion report for 120 units and unknown model-use coverage.
The fixture derived a failed external transcription from the v2 cap of 80, bound it to the first two events,
and verified a successful identical replay and 409 for a conflicting conclusion.

The built console used its Node proxy and account sessions to read the same Run from live Origence.
Chromium distinguished preparation, client report, owner-transcribed failure, and unknown model use. After v3
published, the Run still opened v2. A second key was denied the private Run. Withdrawing the v2 source
blocked reads of both the Run and pinned v2 while v3 remained readable. This was an engineering preflight
with synthetic data and no model generation or independent sign-off. The formal #91 pilot remains
`NOT_RUN`. [Reproduction (Chinese)](../evals/pilot/P6-EVIDENCE.md#端到端追溯预检)

All 214 local Rust integration tests, 28 UI tests, and 58 pilot tooling tests passed on the same baseline,
along with the existing Chromium check for the verification UI.
After syncing main `39d8075e90914e0c51f2416e9309847b3679b419`, the rebuilt Origence and console passed
the end-to-end trace preflight, the existing Chromium verification check, 215 local Rust integration tests,
Node type checking, 29 UI tests, and 58 pilot tooling tests.

## 2026-11-26 · Admin Agent connections

Tested `fd7209dadcde3559e5271d4b8a1c269e202bf943` on main
`3984085ca5872dc68ea44b062e2d0791f92102a3`, Linux x86_64 and Rust 1.98.0.
Formatting, strict `--no-default-features --features local-storage --all-targets`
Clippy, 236 unit tests, and 215 local integration tests passed. MCP and admin
API tests checked grouping, empty results, administrator access, tenant isolation,
workspace grant removal, key rotation, and rebuilding the HTTP router. The unit
test checked concurrent request counts and idle expiration.

Node type checking and 29 UI tests passed. Chromium exercised sidebar keyboard
navigation at 320, 375, 736, and 1024px. An additional loopback test used the
actual Origence HTTP host, the Node relay, and a temporary SQLite console
account. It verified grouping from synthetic MCP handshakes and denied access
after switching to a reader workspace, including direct navigation.

## 2026-11-26 · #76 whole-Run metering

Tested source `abff834cf610d2dcc5c453e34893f32b5c55e5cb` on main
`c6e0b8437f2b4c983deb24e565b403deaccb271d`, Linux x86_64 and Rust 1.98.0.
Formatting, strict `--no-default-features --features local-storage --all-targets`
Clippy and all 214 `--test local` integration tests passed. Real SQLite,
loopback HTTP and Streamable HTTP MCP covered nearest-rank P95, window
boundaries, exact micro-unit totals, zeros and missing data, permission
isolation, key rotation, replay and old-schema rejection. The SQL review
checked that projection writes, grouping and ranking each use one relation.

Node.js type checking and 28 tests passed. Chromium with a loopback fixture
verified display, window switches, removal of stale values on errors and
retry. The executor supplies whole-Run metrics. This verification used test
usage and charges with no live model or provider bill.

## 2026-11-26 · Native Windows plugins and pilot preparation

Product baseline main `318e17178a8c4a24d3000bc3caa6d3250019eb10`, with acceptance script revision
`7116d909df38d3248de9914fc47c3f713d63ba60`. GitHub's native x64 Windows Server 2025 runner
(NT 10.0.26100.0) built Origence with Rust 1.98.0 and ran `tools/plugin_smoke.py`. Claude Code 2.1.330
and Codex 0.171.0 installed from the local marketplace and passed on port 8080 and a non-default loopback port.
One reader key worked in the default and explicitly selected workspaces. Each client found v2 and retrieved pinned
v1 without Origence on its PATH. The writer hook recorded a private Run only in the selected workspace.
The test also covered no reader Run activity, uninstall, and missing and invalid credentials. The log lists the three
native binary SHA-256 digests. [Windows run](https://github.com/TheLudlows/Origence/actions/runs/45778860377)

The same fixture passed on Linux on both ports. The clients used isolated settings, synthetic data, and scripted
loopback models. #89 passed the HTTP and Chromium checks for prepared v2, the exact prefix, transcribed conclusions,
withdrawal, and cross-key denial. #76 passed Chromium touch emulation, focus and accessibility-state checks, and 28 UI tests.
Actual screen readers and physical touchscreens still await acceptance. #91 passed 58 Python pilot tests and a public
preparation-sheet run. The formal freeze is `BLOCKED` on materials, model authorization, and independent roles. The
official trial and independent sign-off are `NOT_RUN`. [Freeze readiness (Chinese)](../evals/pilot/FREEZE-READINESS.md)

## 2026-11-26 · Client plugins move to HTTP MCP

Based on PR #139 at `3d99e7e1c6220a2e7810e4b2921a707730cff6e4`, Linux x86_64 with Rust 1.98.0. All-target Clippy with warnings denied passed for all features, SQLite-only and the cloud build. The default Rust suite passed 469 tests with 8 existing live AnySeek contracts ignored. The stdio startup test for old hosts that ignored workspace selection was removed. Live HTTP tests still cover default and explicit scope, disallowed selection, revocation, and an empty header from a plugin with no workspace selection.

- `python3 tools/mcp_smoke.py --binary target/debug/origence --local` passed negotiation, all tool schemas, safe errors, private archives, revocation, and reads after host restart.
- `python3 tools/plugin_smoke.py --binary target/debug/origence` used Claude Code 2.1.330 and Codex 0.171.0. Both installed the plugin, retrieved a pinned published version without Origence on the client PATH, reported a Run through the default hook with the binary and a synthetic writer key, and uninstalled. A rerun with `--bind 127.0.0.1:0` verified the Claude Code origin variable and Codex's same-name endpoint override. The clients used isolated settings and scripted loopback model responses. Windows clients, an external HTTPS proxy, and live models were outside this run.
- The older standalone AnySeek `6614bbf` available locally returned a dependency error during fixture publication, before any MCP request. The CI-pinned `6a46fc7` still awaits GitHub verification.

## 2026-11-26 · Streamable HTTP MCP

Based on main `85d6264ab720437d8620d3cdb5289ace85a5942c`, Linux x86_64 with Rust 1.98.0. Format and all-target Clippy with warnings denied passed for all features and the cloud build (`--no-default-features --features local-storage`). `cargo test --locked --offline` passed 470 tests with 8 existing live AnySeek contracts ignored. Two new live HTTP regressions cover negotiation, Host and Origin checks, request size, credential revocation, workspace isolation, reader write denial, private archives, and replaying a Run preparation receipt through the public Rust library.

- Native Claude Code 2.1.330 and Codex CLI 0.171.0 used the [direct connection commands](CLIENTS.en.md#direct-http-mcp). Each used temporary settings, a non-default port, a synthetic reader key supplied through `OC_API_KEY`, and a client `PATH` without `origence`. Both called `context_session`, `context_search`, and `context_get` and returned the expected workspace and pinned published version. Claude Code used scripted model responses on loopback. Codex called the tools through its app-server.
- Windows, an external HTTPS proxy, live models, and plugin hooks were outside this run. A local HTTP protocol test covers matching a configured HTTPS origin and non-default port.

The first PR #139 `fast-check` and main `85d6264` both failed SQLite-only Clippy because the `Administrator` variant was unused. The fix compiles the administrator workspace path and its dedicated query under the same `local-storage` feature as the entry point. SQLite-only all-target Clippy with warnings denied passed on Linux, along with 245 tests and 5 existing ignored cases.
[Initial PR failure](https://github.com/TheLudlows/Origence/actions/runs/45771086287/job/139743624086) · [Main failure](https://github.com/TheLudlows/Origence/actions/runs/45642868907/job/139305927994)

## 2026-11-25 · Workspace Run status and statistics for administrators

Based on `607bcdb7b03b9299a9741b4b24014ae9e5b43245` and the child workspace authorization changes in the same checkout. Native Windows with Rust 1.98.0 and Node.js 24.15.0.

- `cargo fmt --all --check`, `cargo clippy --locked --offline --no-default-features --features local-storage --all-targets -- -D warnings`, and `git diff --check` passed.
- `cargo test --locked --offline --target-dir target/run-admin-check --test local --quiet` passed 212 tests. Public Rust library and real HTTP/SQLite checks covered admin UUID pagination, the latest reported result from another owner, hidden summaries, 404 on private detail, non-admin scope, workspace and tenant isolation, and the 24-hour and seven-day windows. Manual review verified that each new SQL statement accesses one relation and that the catalog, status and trend use their authorized read transactions. The database schema is unchanged.
- `npm.cmd run check` and `npm.cmd test` passed, with 28 tests. The DOM fixture verified another owner's reported status and logical key with no detail action on the row.
- The local development API restarted gracefully with the same data directory. An authenticated Node console request returned the workspace scope for `admin`, and direct HTTP returned the logical-key scope for `writer`. Both services reported ready. Linux and Chromium acceptance were not run for this change.

## 2026-11-25 · Child workspace creation by root administrators

Based on `607bcdb7b03b9299a9741b4b24014ae9e5b43245`. Native Windows with Rust 1.98.0 and Node.js 24.15.0.

- `cargo fmt --all --check` and `cargo clippy --locked --offline --no-default-features --features local-storage --all-targets -- -D warnings` passed.
- `cargo test --locked --offline --no-default-features --features local-storage --test local --quiet` passed 212 tests. Real SQLite and HTTP covered creation by ordinary and explicitly granted root admins, same-UUID retries, writer access to the new child, isolation of existing children, and denial for writers and child admins. Public-library owned-workspace regressions continued to cover the explicit capability.
- `npm.cmd run check` and `npm.cmd test` passed, with 28 tests. The console proxy used an HTTP fixture to check root-admin creation, the effective child role, and denial from an unauthorized workspace.
- Manual review confirmed that each changed SQLite statement accesses one relation and that listing and creation use their original transaction boundaries. Chromium acceptance was not run for this change. WSL only had Docker Desktop's internal distribution, and the Linux container engine was unavailable, so Linux regression tests were not run.

## 2026-11-25 · Console API key management

Based on main `b8dc33b77f474f5fc453061c755b9c710c0576ea`. On Linux with Rust 1.98.0, formatting,
all-target all-feature Clippy with `-D warnings`, 212 local tests, Node type checking, and 28 UI tests
passed. Public library and HTTP regressions checked pagination, admin authorization, workspace and
tenant isolation, rotation, and inactive grants after revocation.

`node ui/scripts/check-key-management-browser.cjs <ORIGENCE_BINARY>` used Chromium 156 against the
Node console and a disposable Origence `serve --local` host. It checked issuance, copying, role changes,
restoring default access, rotation, revocation, cross-workspace grants, reader denial, and one-time token
display. Upstream authentication confirmed old-token rejection. Browser storage and host logs contained
no fixture token. The account, focus, and narrow viewport scripts passed. Native Windows was not run.

## 2026-11-25 · Default plugin Run hooks

Based on main `b7ce2679ddadda045f35fb108b63cc822a68029c`, on Linux with Rust 1.98.0.
Formatting, Clippy with all targets and features and `-D warnings`, and all 211 local tests passed,
including six hook regressions.
The CLI fixture covered explicit and default workspace selection, mismatched scope, reader access,
the disable switch, retry after receipt loss, and exclusion of raw prompt text.

`python3 tools/plugin_smoke.py --binary target/debug/origence --claude <CLI> --codex <CLI>`
installed both plugins from a local marketplace in fresh projects using Claude Code 2.1.330 and Codex
0.171.0. Reader retrieval, writer prompt and Stop events, absence of handwritten project config,
uninstall, and startup diagnostics passed. Claude Code also recorded the plugin's own search and
get calls. Codex first showed four enabled hooks awaiting trust. The fixture allowed them for a
single isolated turn. Both model endpoints were scripted on loopback. Native Windows installation,
remote marketplace fetches, and complete lifecycle coverage remain unverified.

## 2026-11-25 · Visible workspace list after sign-in

Based on main `cadce521a09a65e9c59f8feb50c192f5b7649c41`. On Linux with Node 24.22.1,
type checking, 27 UI tests and the diff check passed. Chromium 156 with synthetic accounts verified
that the sidebar shows every granted workspace, including an existing child. A separate account saw
only its single workspace. Keyboard switching, mobile touch emulation, child creation retry, restoring
the active workspace on reload, and sign-out passed. Navigation focus and narrow viewport scripts passed.

## 2026-11-25 · Default console account sign-in

Based on main `c3a28a851b06e4831eae16ff1cff630316f3d3bc`. On Linux with Node 24.22.1, type
checking, 27 UI tests and the diff check passed. Tests covered startup with no account database setting,
API-key sign-in rejection, creation of the default account database, and account authentication. An
isolated Node console and synthetic HTTP upstream also passed Chromium 156 checks for the fresh setup
prompt, first account provisioning without database flags, sign-in, reload and sign-out. Seven existing
Chromium scripts passed for workspace accounts, asset tabs, knowledge evidence, knowledge jobs,
narrow viewports, navigation focus and Run coverage. All data and credentials were synthetic.

## 2026-11-24 · #132 main sync and CI fix

Synced main `9924ec3f31eccacc2c164129be01640923f61547`. The SQLite-only Clippy command reproduced
`dead_code` on two host-only methods. Gating them on `local-storage` fixed strict Clippy.
The SQLite-only suite passed 245 tests, with five external AnySeek cases ignored as configured.
The full host's `cargo test --locked --no-default-features --features local-storage --test local`
passed 210 tests. Strict Clippy and formatting passed.
The combined HTTP regression checks a derived writer and an explicit reader on the same child
workspace, and verifies denial for an ungranted key and a root key from another tenant.
Node type checking, all 26 UI tests, and the Chromium 156 create, retry, switch, reload, and logout fixture passed.

## 2026-11-24 · Multi-workspace API access

Based on main `8226b4c1492c2a8f480977f10fbddc7379aaca18`. Linux, Rust 1.98.0, fresh temporary databases.
`cargo test --locked --offline --no-default-features --features local-storage --lib --test local`
passed 235 library tests and 209 integration tests. The new regression uses real SQLite, Origence HTTP, a stdio
MCP process, and an AnySeek protocol fixture. It checks scoped search, workspace roles, tenant and archive
isolation, revocation without fallback, and grant and session continuity after rotation. A separate
default-feature build passed the same-tenant bootstrap and two scoped stdio session, search, and pinned
version reads on embedded AnySeek with models disabled. Formatting,
strict Clippy on all `local-storage` targets, and the SQLite-only library check passed.
Native in-chat switching and Windows plugin installation in both clients remain to be verified.

During review of #134, a loopback fixture emulated an older host ignoring `X-Origence-Workspace`.
The original MCP process started and read the default workspace. The fixed CLI rejects this response
before serving stdio tools, and the regression checks that its error omits the test credential.

## 2026-11-23 · Console child workspace creation

Base `8226b4c1492c2a8f480977f10fbddc7379aaca18`. On Linux with Rust 1.98.0, formatting, strict `local-storage` Clippy for all targets, and `cargo test --locked --no-default-features --features local-storage --test local` passed (208 tests). Real SQLite and HTTP covered administrator capability, bounded pagination, same-UUID retry, cross-tenant denial, derived roles, private Run isolation, and credential revocation. The new SQL reads only `oc_workspaces` scoped by tenant and parent. Creation reuses the existing transaction and audit path.

Node 24.22.1 passed type checking and all 26 UI tests. Chromium 156 verified retry with the original UUID after a simulated lost receipt, automatic workspace switching, reload, and hiding the entry in unauthorized workspaces. A temporary SQLite console account and real Origence HTTP covered unauthorized creation, retry, and the child catalog with models disabled.

## 2026-11-23 · SQLite configuration tables for console accounts

Base account commit `6a47e21edb2965418e9dbcd65089c3fb8aea145b`. On Linux with Node 24.22.1, type checking, all 26 Node tests, and `git diff --check` passed. SQLite tests covered reopening, password changes that retain grants, revocation, account removal, duplicate credentials, and incorrect workspace mappings. Chromium 156 passed login, workspace switching, reload, and sign-out. The provisioning CLI and real Origence HTTP verified SQLite-backed login and scoped access to two temporary workspaces with models disabled.

## 2026-11-23 · Local console accounts and workspace switching

Base `b182b84ca4d1e73b32b931713280671f13cac974`. On Linux and Node 24.22.1, `npm run check`, `npm test` (25 tests), and `git diff --check` passed. Seven Chromium 156 checks covered account login, workspace switching on a narrow viewport, reload, sign-out, navigation, sources, knowledge ingestion, and Run reads. HTTP fixtures covered unauthorized workspaces, revoked grants, stale tab sessions, and key isolation between accounts.

The real Origence HTTP server and Node console validated file-based account login, `whoami` for two temporary workspaces, session restoration, and sign-out with models disabled. The full `tools/ui_smoke.py` received a 502 while polling a publication job. The main-branch UI failed at the same step against the same backend and local AnySeek `6614bbf`. Rust 1.98.0 formatting and strict `local-storage` Clippy passed.

After rebasing the account changes onto terminology commit `dfb2b2dbb59164cbe0f0cbc23bd515188e9ca329`, the UI rebuilt successfully and passed type checking and all 25 tests. Chromium verified the updated knowledge catalog heading after account login, workspace switching, and reload. The UI source and generated distribution were checked for legacy labels.

## 2026-11-23 · Memory, knowledge, and Skills terminology

Base `b182b84ca4d1e73b32b931713280671f13cac974`. On Linux with Node 24.22.1, `npm run check` and all 22 `npm test` tests passed. Chromium 156 passed the knowledge-ingestion retry, keyboard navigation and focus, and narrow-screen touch emulation checks. Synthetic HTTP responses covered the catalogs, job receipts, and pinned-version details.

On Rust 1.98.0, `cargo fmt --all -- --check`, `cargo clippy --locked --no-default-features --features local-storage --all-targets -- -D warnings`, and `cargo test --locked --no-default-features --features local-storage --test local mcp` passed (3 tests). This covered reading a memory through MCP `context_get` with `asset_id`. The bilingual Run contract links and existing HTTP route examples were also checked.

## 2026-11-23 · Local and cloud AnySeek builds

Linux / Rust 1.98.0. The default build passed 459 Rust tests plus embedded CLI publication, Run replay, and restart checks. The cloud build uses `--no-default-features --features local-storage`. Its Cargo dependency tree excludes the AnySeek SDK. All 6 normal AnySeek tests passed, including refusing to start without remote settings and rejecting `--local`. All 8 standalone AnySeek contract tests passed. Real HTTP and MCP covered publication, pinned-version readback, and restart.

The Dockerfile build settings and Compose default entry point were inspected. No Docker engine was available. Verification used a host binary built with the same Dockerfile features.

## 2026-11-23 · Embedded storage through the AnySeek Rust SDK

Linux / Rust 1.98.0, AnySeek SDK pinned to `5626dad`. The default Origence suite passed 459 tests. All 16 Python tool tests passed, with 5 using PowerShell 7.4.13. Standalone HTTP passed 8 real AnySeek contract tests, plus HTTP and stdio MCP, pinned-version reads, and restart. The public Rust SDK tests cover exclusive open, tenant isolation, idempotent atomic replacement, shutdown, and reopen. [AnySeek SDK PR](https://github.com/TheLudlows/anyseek/pull/218)

Embedded mode started real Origence with an empty `PATH`. Verified publish and update, keyword search, Run diagnostics without HTTP status, exact replay, current and historical text after reopen, and refusal to rebuild a missing bound Catalog. Additional Rust tests cover vector retrieval, one-hop graph candidates, text reads, and deletion for the same record. All five AnySeek snapshot and recovery regressions passed, covering multiframes, original field order, write receipts, and reopen of vectors and nested JSON. Native Windows Terminal shutdown was not tested locally.

## 2026-11-23 · Origence-managed local AnySeek

Baseline `a01fc9c`. Local Linux Rust 1.98.0 formatting and `git diff --check` passed. All 16 Python tool regressions passed with PowerShell 7.4.13, including 5 covering the Windows script's argument forwarding, paths with spaces, UI readiness order, and failure handling.

Linux CI at `3a9e58d` passed strict Clippy, default Rust tests, and real AnySeek `6a46fc7` integration. `serve --local` passed first initialization, port conflict, full-text write and update, SIGTERM exit, current and historical text and retrieval after reopening the same directory, and refusal to rebuild a missing bound Catalog. Existing standalone AnySeek HTTP, MCP, and UI smokes also passed. [CI #482](https://github.com/TheLudlows/Origence/actions/runs/45109060442)

Native Windows CI build, Clippy, and local lifecycle tests passed. Foreground Ctrl+C and reopening the real AnySeek subprocess were not tested in a Windows terminal.

## 2026-11-21 · #91 offline binding of frozen tasks and P6 receipts

Baseline `1f25c9912bdc7341892aca77b906f66a23b9c14b` (#121). The synthetic cases start from an independently supplied frozen digest and trace it to the original task-set bytes, held-out observation rows, actual handoff records, and exact Run prefixes. They then verify the stored original sign-offs and owner receipts. See [P6 evidence](../evals/pilot/P6-EVIDENCE.en.md). Linux Python 3.12.14 passed 54 offline pilot tests (18 new), 42 evaluation adapter tests, and 11 tool tests with 7 skipped. The public index CLI and `git diff --check` passed. Structural linkage does not establish signature verification, live revocation checks, or business success. Live clients, models, the formal pilot and independent sign-off were outside this run.

## 2026-11-21 · #91 offline scoring and P6 index preflight

Baseline `ddf7fc99ed3c64011592d14406dc6dcdd889865b`. The prior scorer could count a synthetic row with `reviewer: true` and `evidence: [null]` as success. The fix rejects invalid reviewer and evidence references, retains preregistered denominators, and marks group metrics `OBSERVATION_SHEET_ONLY`. The P6 checker compares Run prefix fields and raw index and evidence bytes. See [P6 evidence](../evals/pilot/P6-EVIDENCE.en.md). Public examples stay `NOT_RUN`.

Linux Python 3.12.14 passed 36 pilot and 42 evaluation adapter tests, plus 11 tooling tests with 7 skipped. Public example CLI and `git diff --check` passed. No real clients, models, formal pilot, or independent sign-off. Index preflight does not verify frozen tasks, evidence truth, original sign-off, or owner receipts.

## 2026-11-19 · #92 integration with main #108

Integrated main `2094f81c990aaf7d69d4ff09295c1a2a837c4ba1`. Passed 24 offline pilot tests and a public synthetic scoring CLI smoke. Repeated score was byte-identical. The scorer rejects another batch in the same split, preparation batches, blank freeze templates, and public rehearsals. Both scoring modes use four groups with 8 tasks and 32 checks each.

Four #108 CI checks passed at `96fb05052ae70eca63ae5b8ad1fba72abef84b7f`. Integrated #92 uses its own revision's CI. Real clients, models, formal pilot, and independent sign-off remain pending. [#108 CI](https://github.com/TheLudlows/Origence/actions/runs/44439456768)

## 2026-11-19 · #92 integration with main #106

Integrated main `533658b4f378228f888c1c9b27b5d9b119e19c6b`. Passed 24 offline pilot tests and public synthetic CLI smoke. Reproduction checked independent freeze digest, byte-identical repeated inputs, rejection of wrong batches and public rehearsals, and original denominators.
#106 hook fixtures, #87 Windows integration, and #91 public rehearsal retain their original coverage.
Product clients and models did not run here. Actual hook capture, formal pilot, and independent sign-off remain pending.

## 2026-11-18 · #105 offline Codex and Claude Code hook verification

Linux x86_64 (6.18.57), Rust 1.98.0, main `e024b78eb2ecbf1aa1851783c89be8238ca819a1`. `cargo fmt --all -- --check`, `cargo clippy --offline --locked --all-targets -j 2 -- -D warnings`, and `cargo test --offline --locked -j 2` passed. Total 455 Rust passes and 8 ignored existing real-AnySeek tests. The 3 Python MCP schema regressions and JSON parsing of three integration examples and two redacted fixtures passed.

- Five hook fixtures cover disabled mode with no queue or HTTP requests, project/client boundaries, missing identities, reordering, deduplication, concurrency and capacity, durable recovery after refusal, byte-for-byte replay after missing receipts, and dequeue isolation after configuration or credential changes.
- Codex fixtures check Stop, main-thread Interrupt, structured MCP tool errors, and unknown Bash status. Claude Code fixtures check start/stop within one prompt ID, tool success/failure, optional duration, abort, API error, and explicitly correlated subagents. Both check sensitive placeholders stay out of queue and HTTP payloads.
- Synthetic stdio MCP connects to actual local Origence HTTP and SQLite to verify explicit sharing, including MCP-first and hook-first creation, other-key read denial, reader write denial, old items held after rotation/revocation, and new events in the original logical key's Run. Existing MCP, Run, PDF source locator, and regression cases also passed.

First Windows Clippy on draft PR #106 failed on `unused_mut` because the mutable directory builder was only used by Unix permissions. The fix explicitly creates a `0700` directory on Unix and performs ordinary directory creation inheriting the private parent's ACL on Windows. Linux reran format, all-target Clippy, five hooks, two targeted MCP/Run tests, and aggregate regressions successfully. [First Windows CI log](https://github.com/TheLudlows/Origence/actions/runs/44326867155/job/134880390115)

On 2026-11-19, based on main `e663c3a723262450b639680752a1e10ed69a43f8`, corrected the concurrent fixture's queue-lock assertion.
In #92 Windows CI, eight threads submitted the same event concurrently. Four did not acquire the lock within the 75 ms budget.
That produced `hook queue busy`. The fixture now requires exactly one enqueue and verifies contending submissions deduplicate after contention. Another event cannot change the queue while the test holds the lock. Existing sender isolation and capacity assertions continue. Linux Rust 1.98.0 format, all-target Clippy, 5 hooks, and 2 targeted MCP/Run regressions passed. `cargo test --offline --locked -j 2` passed 455 and ignored the 8 existing real-AnySeek cases. [Original Windows CI log](https://github.com/TheLudlows/Origence/actions/runs/44436948640/job/135268079885)

Current evidence is from a local fixture. Real Codex and Claude Code hook loading, actual event and identity coverage, Windows file behavior, real models, and the formal pilot still await acceptance. Claude Code lacks a reliable user interruption signal for the whole turn, and events without a correlation ID are skipped. Explicit MCP correlation requires the caller's exact IDs. Automatic conversation-body archiving is follow-up work. [Client integration and coverage](CLIENTS.en.md#enable-private-run-hooks-per-project)

## 2026-11-18 · #91 offline tasks and score sheets

Windows based on #92 `2f29c8c`. Two public seeds retested cross-set duplicate rejection, mismatched observation sheets, inserted cross-batch rows, and task-file replacement. All 22 pilot tests passed. The earlier evaluation suite found 42 tests, with 40 passed and 2 skipped. Rust 1.98.0 `cargo fmt --all -- --check` and `cargo clippy --offline --locked --all-targets -j 2 -- -D warnings` passed. [Reproduction](../evals/pilot/RUNBOOK.en.md#question-sets-and-scoring-tables)

## 2026-11-18 · #91 public two-scenario cross-client handoff

The public Windows rehearsal completed two-way handoff for database troubleshooting and expense auditing. [Individual results, failed attempts, and permission checks](../evals/pilot/VALIDATION.en.md#public-dual-scenario-cross-client-replay-2026-11-18)

## 2026-11-18 · #91 both clients load the same Skill version

Native loading succeeded in both clients. After source withdrawal, new export returned resource not found. Existing local files still matched the published digest. [Evidence and limits per client](../evals/pilot/VALIDATION.en.md#dual-client-native-skill-loading-2026-11-18)

## 2026-11-18 · #87 cross-client archive reads and independent Runs

Windows, main [`4160fd5`](https://github.com/TheLudlows/Origence/commit/4160fd5a7cbd7e21af54903a9471fcda15f5f08c), AnySeek `6a46fc7`. Fresh workspace, same temporary writer key provided to both clients. Claude Code 2.1.327 reported `glm-5.3`. Codex CLI 0.170.0 selected `gpt-6.2-sol` and its events did not report precise model revision. Total 62.26 seconds.

- Claude Code explicitly archived Q&A containing a random answer, then created and prepared the first Run. Codex read back by turn ID, archived a separate Q&A, and created and prepared its own Run. A fresh Claude Code session read by the second turn ID. Neither prompt supplied its target answer. Both final outputs contained the other's random answer. The server verified Q&A and both preparation receipts by ID.
- Replaying preparation over HTTP with the same credential retained receipt and event list. Reusing the event ID with a changed query returned 409. A vector preparation without embedding returned 503 and appended a server-observed preparation failure.
- A different administrator in the workspace received 404 for archive and Run. Rotation made the old credential return 401. The replacement retained session, archive, and preparation receipts. After revocation, reads and replays returned 401.

This covers [#87](https://github.com/TheLudlows/Origence/issues/87) integration acceptance. Business answers, native Skill loading, and independent verification belong to the [#91](https://github.com/TheLudlows/Origence/issues/91) pilot.

The repository [reproduction script](../tools/live_archive_smoke.py) completed the same checks on Windows using these main and AnySeek builds in 67.68 seconds. Both readbacks returned the right random answer. Receipts, conflicts, failure events, and credential isolation passed. During development an old binary returned 404 for missing session endpoint before launching clients, and another attempt could not verify the peer's answer from Codex output. The final rerun reads Codex's final message file explicitly. Native Linux execution of the script remains pending.

Rust 1.98.0 `cargo fmt --all -- --check` and `cargo clippy --offline --locked --all-targets -j 2 -- -D warnings` passed. Python script compilation and all 3 `test_mcp_schema.py` tests passed. [Dual-client archive acceptance](CLIENTS.en.md#rerun-dual-client-archive-acceptance)

## 2026-11-18 · Noninteractive Codex search and version readback

On Windows used main [`4160fd5`](https://github.com/TheLudlows/Origence/commit/4160fd5a7cbd7e21af54903a9471fcda15f5f08c), local AnySeek, and Codex CLI 0.170.0 on a synthetic expense case. Both runs used `gpt-6.2-sol`, the same prompt, read-only sandbox, and `approval_policy = "never"`. Each used a fresh workspace, separate reader key, and identical v1/v2 rules. The direct MCP control read v2 in both.

- The first run took 31.09 seconds. Codex discovered both tools, but both `context_search` calls failed due to client approval before reaching Origence.
- The second run took 34.62 seconds. With `approval_mode = "approve"` for `context_search` and `context_get`, search returned v2 and readback by matched asset ID and version returned v2 text. Asset ID, version, and 100 TEST units matched expectations.

This result covers one synthetic preflight case. Real P0 tasks and independent sign-off remain pending. [Client setup](CLIENTS.en.md#verify-read-only-retrieval-using-codex-noninteractively)

## 2026-11-17 · #88 standalone Skill candidate entry point (local)

See the [#88 verification record](https://github.com/TheLudlows/Origence/blob/a56246406a0688f646a45a85cc2954fb14a8d28a/docs/validation/issue-88-skill.md) for the standalone CLI on `293e2bf6af3b180d43c8050731047b552ac07519`, binding selected evidence to its revision, synthetic authorization and revocation regressions, and remaining acceptance gaps. This work was unpublished, preserved the historical evidence below, and did not stand in for five-way P0 integration acceptance.

## 2026-11-17: #90 Console facts and knowledge governance (local)

The baseline is `293e2bf6af3b180d43c8050731047b552ac07519`, and the independent branch is `feat/console-governance-p0`. The old local `be3474b` directory filtering and `e9dc434` task/409 feedback are selected. The current SQLite/AnySeek text storage is adapted, without moving the old schema, STATUS, or other functions. The Run UI, source verification interface, shared navigation/DTOs, CI, storage format, or permissions are not changed.

The memory catalog uses `memory_filter` and `Service::list_memories` to match persistent identity exactly by subject, attribute and complete condition set. It does not infer unknown identities. Each seek selects at most 100 candidates by scoped primary key and 1 lookahead. Within one read transaction it filters and rechecks ordinary asset sources and semantic visibility, then returns at most limit items. The candidate cursor can continue through empty pages, with no total count or unbounded scanning. The catalog omits bodies, and identity definitions and writes are unchanged. Manual SQL review found one table, `oc_assets`, bound to tenant/workspace/after. It adds no JOINs, subqueries, tables, indexes, migrations, native I/O within the transaction or intermediate commits. EXPLAIN regression confirmed SEARCH/INDEX without SCAN or TEMP B-TREE. Production-scale performance remains outside this evidence.

A 409 while editing knowledge explicitly preserves the draft and original expected_version, so the user can reread the current version for comparison. For failed, canceled or superseded jobs on known assets, the UI can reread current published metadata. Job failure does not indicate asset loss. Retry and cancel use existing APIs and permissions. The UI cannot bypass completed or revoked states.

### Automated results

Linux，Node 24.22.1 / Rust 1.98.0：

- `npm --prefix ui run check`, `npm --prefix ui test`: 19 items passed. The same pages fixture is reused, and existing assertions such as Run/PDF/association are retained. New filtering continued scrolling and task/409 sub-uses are added.
- `cargo test --locked --test local catalog::` passed 5 tests. Coverage includes catalog HTTP and Service, exact filtering, production/staging, unknown identities, revocation, rotation, cross-workspace isolation, limit 1 pagination, traversal through an empty page with 101 unpublished candidates, invalid filters and limits, and exact reverse lookup of existing Runs.
- `cargo test --locked --lib memory_identity::` and `--no-default-features`: 9 items passed each.
- `cargo test --locked --test local racing_expected_versions_supersede_the_loser`: 1 item passed.
- `cargo test --locked --no-default-features --features sqlite --test local catalog::`: 3 items for semantic_catalog passed; HTTP/native catalog tests were excluded by local-storage cfg, so not considered as double runs.
- `cargo build --locked`, `cargo fmt --all -- --check`, and `git diff --check` passed. The three groups: `cargo clippy --locked --all-targets -- -D warnings`, with `--no-default-features` and `--no-default-features --features sqlite`, also passed.

### Local real browser range

Used current main's pinned AnySeek `6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a` rebuilt with Rust 1.99.1, this branch's Origence and Node UI, and headless Chromium 156.0.8078.79. The current `tools/anyseek_smoke.py --anyseek-binary <pin binary> --run python3 <fixture>` wrapped three reused Playwright scripts. Each used fresh SQLite v2 and AnySeek directories, disposable test keys and synthetic documents. No API interception, paid models or production data were used. Original scripts failed on the memory body label, a response wait condition and an inapplicable assumption about highlighting ordinary chunks. Fixed the selectors and exact request waits, then reran against a real semantic fact with source_span. The backend API seeded attributes because the UI proxy does not expose the admin attributes route. The proxy allowlist stayed unchanged. Ordinary chunk offsets were not counted as source ranges, and the failed runs did not count as passing product evidence.

The memory workflow passed. Reader catalog used actual filtering to fetch 25+1 production entries and excluded withdrawn entries. Subject, predicate, full conditions, staging, unknown identity, empty conditions, and reset were checked. Refiltering after staging withdrawal returned empty. When editing production, identity fields were locked. Publishing v2 left staging under the same subject on its original text/v1. Registered a property with admin and made a real semantic write containing Chinese, emoji, and combining characters with nonzero source_span. The clicked verified mark matched the authoritative UTF-8 byte slice. Direct source reads by reader received 403. This check does not add highlighting to ordinary explicit facts. PDF page-local text remained pending separately.

The knowledge workflow passed. Corrupt PDF update and retry failed, while v1 remained readable and searchable by keyword. A stale form received real expected_version 409, retained its draft, and reread v2. Reader had no update button and writes and job access were denied. Writer could not withdraw sources. A completed job's retry/cancel returned 409, and a failed job could not retry after source withdrawal. Run was reverified without changes. A pinned v1 reference on 320px opened v1 when current was v2. Withdrawal cleared text, and clicking the old reference, refreshing a pinned URL, and reopening the Run did not reveal obsolete text. Other-key denial and real event provenance labels were checked. All 7 passed.

No new pushes, no new CI; real Windows, physical devices/assistive technologies, all semantic states, PDF page highlighting, complete #76 and external dual clients/enterprise tasks were not completed on this path. Screenshots, temporary data, and credentials were not submitted.

## 2026-11-17: #82 synchronized with #85 to resolve document conflicts (current).

From PR #82 HEAD `74de4655d5c251970be716ad873f8cfdb1ee0a3a` merged into main `92258fc578bbdb1c21ca949ddbbcfb1729a5813a` (also merged into #85). Only conflicts exist in STATUS and this document; the merge retains narrow-screen/PDF validation, automatic routing for #85 workspace, and historical evidence for each batch. Compared to the main branch, there are no changes to Rust, API, SQL, Cargo/Node dependencies, or CI processes; UI changes remain limited to CSS, source hints, and DOM regression.

This version of Linux / Node 24.19.0 and Rust 1.98.0:

- `npm --prefix ui run check`, `npm --prefix ui test` passed **17 items**; uses existing dependencies consistent with lock files.
- `cargo fmt --all -- --check`, the default feature `cargo clippy --locked --all-targets -- -D warnings` and `git diff --check` passed. No rerunning of the entire Rust test suite was required; the 435 results from the main branch were retained as originally submitted.
- Real localhost Node UI → Origence → AnySeek **passed**: identity, upload/publish, directory, history, retrieval, context, private Run isolation, and source withdrawal. The backend uses the same Rust source code as the main branch, producing binary files; uses AnySeek `6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a`, independent fresh data directory, automatic workspace collection, and one-time service credentials. No real model is called, nor is the API intercepted or simulated.
- Headless Chromium **154.0.8037.57**. Five pages × 1440/1024/736/375/320 × light/dark. **50 layout combinations** had no whole-page horizontal overflow and visible sign-out. **10 Run detail layouts** also passed. In 320px touch simulation, theme toggle, trace navigation, visible controls ≥44px tall, and return to login after sign-out passed.
- The 375px layout called the real PDF source preview. Page 2 prompt, notice that page text was unverifiable, no generated highlight, and authorized download all passed. Download SHA-256 matched the original uploaded two-page PDF bytes. This run did not add actual page-text display or highlighting or repeat all historical keyboard and withdrawal checks.

Browser scripts and one-time data are only stored in temporary directories and do not submit tokens/screenshots or test results. Real Windows, physical touchscreens, and screen readers were not tested; this version does not claim to be a complete acceptance of #76. The remote CI will consider this merge as the final submission.

## 2026-11-17: #82 synchronized with the latest main branch, with limited retesting.

The original PR HEAD `6978745ff33fb16dce472f403818ca1db3fa29d3`, merged with the main branch `739be8cc8cf62ba80d8ea598504327e1fd63e24e`. Resolved conflicts between STATUS, this document, and pages fixture: retained the main SQLite, fixed version association with Run, Windows launcher, and AnySeek text storage; merged two fixture branches and assertions for PDF source and asset association. No changes to Rust/API/SQL/CI compared to the main branch. The classification of gaps in the historical evidence below applies only to the baseline sections; the associated Run has been addressed in #83.

- Node 24.22.1: `npm --prefix ui run check`, `npm --prefix ui test` passed with 17 items. The first installation of npm failed due to the non-writable default home cache; `npm ci` succeeded after using a temporary cache.
- Rust 1.98.0: `cargo build --locked`, `cargo fmt --all -- --check`, and the default / `--no-default-features` / `--no-default-features --features sqlite` groups `cargo clippy --locked --all-targets -- -D warnings` passed. `git diff --check` also passed.
- `cargo test --locked --test local catalog::` passed with 5 items (including semantic_catalog); `cargo test --locked --test local content_storage::` passed with 4 items; covered precise version associations, key isolation/withdrawal, reopening, text corruption, and permission changes during reading. No rerunning of the entire Rust suite was performed.
- Rebuilt Origence and the Node UI after the merge, and built actual AnySeek from exact pin `d813b915b7f12e7139ca316adc15699688493196`. Used separate fresh SQLite v2 directories and collections, synthetic data, and one-time keys, without external models. The existing Playwright script used `tools/anyseek_smoke.py --anyseek-binary … --run python3 …` for separate layout, revocation and PDF scenarios. HTTP calls were not intercepted and responses were not simulated.
- Headless Chromium 156.0.8078.79. Five pages × 1440/1024/736/375/320 × light/dark yielded 50 combinations with no whole-page horizontal overflow and visible sign-out. Simulated small-screen touch buttons ≥44px and tapping navigation passed. Desktop keyboard navigation and 10 Run failure-event keyboard selection/focus combinations passed.
- At 320px, pinned v1 with current v2, withdrawal, old Run click, pinned URL refresh and sign-in, refusing old text on reopen, other-key denial, and event provenance labels all passed, 7 checks. Real two-page PDF at 375px passed page-two location, notice of unverifiable page text, no false highlight, and authorized download SHA-256 matching original bytes.

Scripts/screenshots/temporary keys remained local and were not submitted; no real Windows, physical touchscreen, or screen reader tests were conducted. This section does not claim to be a complete acceptance of #76. The remote CI is based on the actual runs submitted with this merge, and cannot use the results from the old HEAD.

## 2026-11-17: #85 synchronized the main branch with the merged conflicts (current).

The main `739be8c` (including #84 Windows initialization and #86 AnySeek text storage) was merged into #85. The `origence-content-sha256-v1` payload schema is retained, along with immutable historical content/Source verification and automatic workspace routing. A new text reading interface is added to pass the authenticated Scope with each query. Routing returns different texts saved with the same chunk/source ID in three tenant/workspaces, and the respective return values are checked. The backend binding is changed to `origence-content-backend-v2`, with the text format and automatic routing being fixed. Old bindings are rejected, not converted, or overwritten.

The Windows launcher no longer requires or forwards `OC_ANYSEEK_COLLECTION`, instead using `/api/v1/live` to verify the version with service credentials; Origence continues to check published collections. The initialization documentation removes old tenant registration/Key issuance/manual collection requests. Test assertions correctly detect paths, service credentials, process environment isolation, exit cleanup, and failure propagation; no port, directory, output suppression, or process ownership constraints are relaxed.

Linux / Rust 1.98.0; AnySeek is built normally with a fixed `6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a` (Rust 1.99.1); no real user data or model services are used.

| Check | Result |
| --- | --- |
| Default full regression | PASS: 222 lib + 5 protocols + 14 cores + 194 local = 435 items; 8 real contracts executed separately |
| Core library / Independent SQLite authority | PASS: 87 / 233 items; 5 real contracts ignored and not counted as passes |
| Clippy | PASS: default, no-default, no-default + sqlite, three groups for all targets, all with `-D warnings` |
| Format/patch | PASS: `cargo fmt --check`, `git diff --check` |
| Real AnySeek | PASS: 8 contracts, HTTP/stdio MCP, historical version/Run replay, and text/index consistency after AnySeek process restarts |
| Real HTTP / Node UI | PASS: Two sets of smoke tests, including upload, publishing, retrieval, context, history, private Run, and source revocation |
| Linux PowerShell 7.4.13 | PASS: 7 simulated sub-service/process contract regressions; officially released SHA-256 verification followed by execution |

The conflict resolution added no SQL or dependencies. Main's single-table transactions, asynchronous I/O boundaries and authorization and source rechecks were retained. This entry is new; evidence below keeps each batch's original scope. PowerShell on Linux does not establish real Windows console signal handling or native MSVC acceptance. Remote Windows/Linux CI applies to the merge commit recorded here.

## 2026-11-17: Workspace automatic mapping (synchronizing before main)

`AnySeekConfig::new(base, service_key)` takes only connection details and the service credential. Tenant and collection settings were removed. The authenticated Scope's tenant UUID is the namespace and the workspace maps to `ws_<无连字符 UUID>` (UUID without hyphens). Service startup uses no placeholder collection. First use creates the fixed schema. Startup strictly validates published collections, and a missing published collection is never recreated. The v6 binding stores endpoint, routing rules, model and the analysis digest persisted on first use. It does not store credentials.

Linux / Rust 1.98.0; the actual engine is AnySeek [`6a46fc7`](https://github.com/TheLudlows/anyseek/commit/6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a) with normal production builds (Rust 1.99.1, no fault-injection). The CI fixture is the same for all commits.

| Check | Result |
| --- | --- |
| `cargo test --locked --no-fail-fast` | PASS: 431 items, 8 additional items with actual engine contracts ignored and executed separately |
| `cargo test --locked --no-default-features` | PASS: 87 items, 5 additional items with actual engine contracts ignored, not counted as passes |
| Default with no default Clippy features | PASS: `cargo clippy --locked [--no-default-features] --all-targets -- -D warnings` |
| Formatting and patches | PASS: `cargo fmt --check`, `git diff --check` |
| Actual AnySeek contracts | PASS: 8 items; full text/vectors/graphs, publication retry, response loss recovery, and reopening of public Services |
| HTTP / stdio MCP | PASS: Search, reading, referencing, updating, history, user key revocation, Run diagnostics, and process restart |
| `tools/smoke.py` tested with actual AnySeek | PASS: Public HTTP, identity scope, publication, retrieval, and reopening |
| Node UI → Origence → True AnySeek | PASS: Upload, publish, directory, history, retrieval, context, private isolation, and source revocation |

Protocol regressions cover tenant UUIDs starting with digits, different workspaces within one tenant, reuse of a workspace UUID across tenants, concurrent initialization, strict readback after a lost creation response, refusal to recreate a missing published collection, analysis digest drift, and credentials kept off disk. Fixtures scope data by namespace and collection. Real acceptance no longer precreates collections. AnySeek returns 403 for an unknown scoped ID. The client only creates a collection after confirming its absence in the namespace list with service credentials. Other permission errors do not establish absence.

Enumeration of published workspaces reuses bounded single-table reads and same-transaction source checks. No SQL statement, JOIN or table was added. Remote collections are accessed once the transaction ends. An earlier offline CLI fixture injected projections directly and bypassed initial binding. It now initializes using the public publication path. Full regression and live acceptance were both rerun after correction. This round verifies isolated fresh stores, same-version restart and recovery. It excludes native Windows builds, real cloud S3 and live model quality. Earlier verification records remain below, and this section's automatic routing supersedes their explicit namespace and collection settings.

## 2026-11-17: AnySeek service credentials and explicit tenant namespaces

Baseline main `c70a1aa`. `AnySeekConfig::new` explicitly takes the service credential, namespace, and collection. The environment adds required `OC_ANYSEEK_TENANT`. Requests send `apikey` and `X-AnySeek-Tenant`. Namespace and collection are validated as lowercase AnySeek path components. The service credential remains sensitive and is never persisted. The v5 backend binding pins the namespace. A namespace change is rejected before remote I/O, preserving the old binding. Rotating credentials for the same backend does not change the binding. Origence business UUID scopes, logical user keys, private sessions and authorization rechecks are unchanged.

Linux / Rust 1.98.0, compatible with AnySeek Catalog 7, built for production (Rust 1.99.1, no fault-injection). Final commit is [`800e3f1`](https://github.com/TheLudlows/anyseek/commit/800e3f1c2862c72d7de6afecde1ab921cef24671). All real-engine fixtures use localhost, independent temporary data root/namespace/collection, and one-time service credentials. No real models are called, and no external S3 or user services are accessed.

| Check | Result |
| --- | --- |
| `cargo test --locked --no-fail-fast` | PASS: 431 items; 8 real-engine contracts were explicitly ignored and executed separately |
| `cargo test --locked --no-default-features` | PASS: 88 items; 5 real-engine contracts were ignored, not counted as passes |
| Real AnySeek contracts | PASS: 8 items, including full text/vectors/graphs, missing responses, publication verification, recovery, and public Services |
| Real HTTP / stdio MCP | PASS: Search, read, reference, update, history, Origence user key revocation, reopening, and Run diagnostic replay |
| `tools/smoke.py` passed by real AnySeek | PASS: Public HTTP paths and process reopening |
| Node UI → Origence → Real AnySeek | PASS: Identity, upload, publish, directory, history, search, context, private Run isolation, and source revocation |
| Default and no-default Clippy features | PASS: `cargo clippy --locked [--no-default-features] --all-targets -- -D warnings` |
| `cargo fmt --check`, all-targets check, normal service build, `git diff --check` | PASS |
| Node 24 UI | PASS: `npm --prefix ui run check`, `npm --prefix ui test` (16 items) |

The protocol fixtures also enforce service credentials and namespaces to prevent mock scripts from ignoring new request headers. New regression verification namespaces were added, backend binding isolation was maintained, binding files remained unchanged, and service credentials were not included in bindings. No new SQL or query execution entries were added; changes were only made in HTTP adaptation, configuration, existing bindings, and acceptance fixtures. The original JOIN-free constraints were retained.

The first follow-up library test build exhausted workspace disk space through the compile cache. Kept the failure record, cleared only the regenerable Cargo incremental cache and set `CARGO_INCREMENTAL=0`. All checks above passed on rerun. Data directories were not rewritten. Windows, live external Agents or models, production capacity, cross-host behavior and power-loss acceptance were not run. Node UI HTTP smoke only checks that path. Historical browser evidence applies to its own commits.

## 2026-11-17: #86 was reviewed and useless metadata and word segmentation backtracking were removed.

Continuing from PR #86's `70c7281`, the main `8fe01a5` (#84 Windows development launcher) was merged. After manually verifying the entire call chain, `oc_chunks.search_terms` was removed: candidate reads only consumed IDs, the old implementation only passed terms before discarding them; `oc_summaries.model_revision` was removed: there was no SQL reader, and the model source was saved in the AnySeek payload. Corresponding write parameters, SELECT/decoding, candidate tuple fields, and directories that did not have content fields were also removed.

All release types were changed to freeze the main text/document terms once outside the transaction. Emptyable chunk terms were removed, and re-segmentation was performed during restoration. Document segmentation no longer occurred within the release transaction. Document recall terms, original sources, locators, owners/index/ledgers, and complete restoration plans still had actual consumers, maintaining the original validation. Existing historical validation records were not rewritten; the schema was still developed within the fresh-only scope of this PR, without automatically converting to the old layout.

Local Linux / Rust 1.98.0: default **433 passed** (221 lib + 4 protocols + 14 cores + 194 local); pure-core **87 passed**; independent sqlite authority **233 passed**. All three groups of Clippy passed with warnings denied, and fmt/diff checks were passed. Added retry rejection for damaged freeze terms, proving that re-segmentation or release would not occur. Column missing assertions covered the newly removed items. Existing sources, history, cross-scopes, cancellations, retries, and private Run/Skill tests were passed.

**8 real AnySeek d813b91 contracts passed.** Actual HTTP and stdio MCP, historical reads, Run diagnostics, reopen, and current/historical text and index checks after restarting AnySeek passed. Use the exact current PR #86 run for Windows/Linux CI. This run adds no production performance, model quality, or browser-layout acceptance.

## 2026-11-17: Main text and index share the AnySeek collection

The baseline is `c70a1aa`, the branch is `refactor/anyseek-content`, Rust version is 1.98.0, operating on Linux. AnySeek is fixed to `d813b915b7f12e7139ca316adc15699688493196` (with a Rust 1.99.1 fixture binary already available). This section records the local working tree of this branch. Future Windows/Linux commits will be based on the CI status, subject to changes in the PR. Only synthetic data, temporary directories/collections, and one-time credentials are used; no migration or rewriting of existing user data is performed.

- `cargo fmt --check`, `git diff --check`, and three groups of `cargo clippy --locked --all-targets -- -D warnings` (the latter two with corresponding feature parameters) passed.
- `cargo test --locked --no-fail-fast`: 221 lib + 4 AnySeek protocol + 14 core + 193 local = **432 passed**; 8 real engine contracts are ignored by default and will be tested separately in the next step. No doctest used.
- `cargo test --locked --no-default-features`: 71 lib + 2 protocol + 14 core = **87 passed**. `cargo test --locked --no-default-features --features sqlite`: 138 lib + 2 protocol + 14 core
  + 79 local = **233 passed**; The pure core does not introduce SQLite, and no new dependencies are added to Cargo.toml/Cargo.lock.
- `tools/anyseek_smoke.py --cargo-tests --binary target/debug/origence` passed **8 live AnySeek contract tests**. New assertions check storage and retrieval of original UTF-8 and CRLF, digest and model version, and locator with the payload. Normal HTTP/stdio MCP query, version updates, historical reads, key revocation, Run diagnostics and reopen passed.
- The `--binary` command added assertions for normal shutdown/reboot of the real AnySeek process, followed by restarting Origence to read the current/historical text and retrieve data. **Passed**. No claim to consistency across storage or online snapshots in case of power failure.
- The actual AnySeek instance wrapped `tools/smoke.py` and `tools/ui_smoke.py`. HTTP and Node UI → Origence → AnySeek passed end to end, covering upload, search, Context, version history, private Runs and source revocation. `ui/npm run build` and `ui/npm test` passed (**16 passed** for tests). Browser layout and accessibility acceptance was not added.

The new `content_storage` regression confirms body and index share one Record. Three old body or summary columns were removed. Pinned past versions and restored data retain original bytes after Origence reopens. Missing or tampered payloads fail explicitly. GET, Search and Context deny output when the key or source is revoked during the read. Existing PDF, semantic collections, Learning, Skill, private Run, idempotency, lost-response recovery, cross-scope, SQL transaction and cancellation regressions continue to pass.

Manually reviewed each new or changed executed SQL statement, including fixtures, DDL and expanded formats. Statements read a single table or use existing relation adapters, with no JOINs, correlated subqueries, remote I/O in a transaction or intermediate commits. SQL retains original sources, locators, frozen recall terms, full recovery plans and private snapshots. Only published body and summary text moved. Formats `origence-sqlite-v2` and `origence-content-sha256-v1` target fresh data. Older formats are rejected without automatic conversion. These regressions do not establish production relevance, capacity, latency, model quality or online backup recovery.

## 2026-11-17: #76 precise version associated with Run (independent local slicing)

Baseline main `593e8fa71d7c354587cffdd1aae7c4b2e2d2a554`; independent branch, excluding changes for the first batch `fix/issue76-browser-coverage`. Added a read-only `GET /v1/assets/{id}/runs?version=N`, restricting to the current logic key, exact version, and 1–100 candidates, with a UUID cursor. The new table is only the first recorded reference projection; the reference event remains authoritative: client reporting and server preparation for updates within the original transaction, same as snapshot reading assets, sources, owners, and re-verifying the exact reference in the event; no scanning of all Runs, no return of private content. Non-readable proof is conservatively omitted, not claimed to be fully associated/collected; specific boundaries are defined in the Run contract. All newly added SQL statements have been reviewed individually, all are single-table operations, with no JOINs.

Real localhost Node UI → Origence → AnySeek, fresh synthetic v4 data, disposable key and no model. AnySeek pin `d813b915b7f12e7139ca316adc15699688493196` and headless Chromium 156.0.8078.79 at 1440×1000. Playwright used actual clicks without response interception for Run → pinned v1 → recorded association → original Run. Current v2 had no association. Another admin in the same workspace saw no association and was denied direct Run reads. Rereading after source revocation cleared text and stale links. Clicking old citations, refreshing sign-in or reopening the Run still denied old evidence. All 10 real browser assertions passed. This slice did not rerun five-page responsive acceptance or use live external clients.

Local Node 24.22.1 `npm --prefix ui run check`, `npm --prefix ui test` PASS (build/16 items). The existing DOM fixture only adds sub-tests for exact version association. Rust 1.98.0:
- `cargo test --test local catalog::` passed 5 tests, including 3 existing semantic_catalog tests. New cases cover v1/v2, isolation from another admin in the same workspace, key rotation, idempotent deduplication, cursor and limit, cross-workspace behavior, reopen and source revocation. The exact test passed again after adding an empty-page cursor assertion for missing authoritative links.
- `cargo test --test local workspace_schema_rejection::` PASS (5 items); `cargo test --no-default-features --test local workspace_schema_rejection::` PASS (5 items). Rejection occurs when new tables are missing, while the database byte remains unchanged.
- `cargo test --test local retrieval_diagnostics::run_diagnostics_are_private_durable_and_replay_original_evidence` PASS (1 item).
- `cargo fmt --check`, default/no-default `cargo clippy --all-targets -- -D warnings`, `git diff --check` PASS. Not run on Windows; no new CI (not pushed). No pushing, no creating PRs, no closing #76; Production metrics, alerts, PDF text within pages, and complete external acceptance are still lacking.

## 2026-11-17: #76 first batch of responsive and PDF source acceptance (local checkpoint)

Baseline main `593e8fa71d7c354587cffdd1aae7c4b2e2d2a554` includes #80. Fixed real browser panel-grid minimum content widths. The Run catalog at 320px had 350px, and the knowledge catalog at 320/375px had 430px. The tables now scroll within their containers. Small screens retain sign-out. Coarse-pointer and mixed-input links and theme buttons reach 44px. PDF provenance distinguishes page/page-local bytes, missing verified page text, and download. It does not display empty source event text as a highlight. No API, permission, or storage changes.

Local Node 24.22.1 `npm --prefix ui run check`, `npm --prefix ui test` PASS (build and 16 items). Only DOM sub-case verification of PDF page numbers, missing text descriptions, download entries, and no error highlighting generated. Rust 1.98.0 `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo clippy --all-targets --no-default-features -- -D warnings`, `git diff --check` PASS.

Actual localhost Node UI → Origence → AnySeek, fresh v4 synthetic data, disposable key, models disabled, engine pinned `d813b915b7f12e7139ca316adc15699688493196`. Playwright drove headless Chromium 156.0.8078.79 without intercepting the API. 50 layout combinations of five pages, 1440/1024/736/375/320 × 1000, light/dark. document.scrollWidth equaled viewport and sign-out was visible. 736/375/320 used touch and actual taps. CDP reapplied touch for each page, asserted any-pointer:coarse, and measured visible buttons ≥44px. The original script reset input simulation, so its mouse state cannot count as touch coverage. Desktop Enter navigation worked. All 10 Run layouts allowed selecting real preparation failures by keyboard with outline=solid and server-observed/not-prepared. This is not full physical-touch, screen-reader, or all-control keyboard-order acceptance.

A separate fresh v4 flow uploaded a real-xref synthetic two-page PDF and waited for actual ingestion. At 375px, keyword search reached page two and clicking verified locator page=2, parser=pdf-oxide-0.3.78-v1, page text unavailable, and no mark. Authorized download SHA-256 matched uploaded bytes. Screenshots were retained locally and are not in the repository. The source event API does not return extracted page text, so page-local highlights were still unimplemented. Do not apply page-local offsets to the concatenated asset body.

After checkpoint `78d39f57017860c0ceccb53b38b4f72cfe958def`, real 320×1000 browser testing was run: The Run reference still opens the fixed v1 when the current asset is v2; the source is cleared immediately; previous opened Run is clicked again, the fixed v1 URL is refreshed, logging in again, and the original Run is reopened, all rejecting the old content; another logical key reading of the Run was rejected. Both real failure labels and client-reported labels were passed. All 7 assertions passed.

### #76 no evidence classification for selected items

| Item | Current Status and Boundaries |
| --- | --- |
| Object/List/Aggregate/Alert Contract | Partially: Asset directory and current logical key Run directory exist; Aggregates, alerts, and reverse check contracts missing |
| Memory identity and status queries | Partially: Existing directory/retrieval/explicit identity entry and semantic status guards; Complete filtering and real status matrix not accepted |
| Knowledge Upload/Retained from Old Versions/Source/Restoration | Part: Current genuine PDF uploads, task releases, source downloads verified; all formats and updates failed/Restoration matrix not rerun |
| expected_version/409/Duplicate/Task/Role | Part: Existing DOM overrides for retry identities, server-side contracts exist; full role genuine browser concurrency/Task matrix not accepted |
| Pinned version / PDF / UTF-8 | Partial: the preceding section has actual pinned v1 and revocation evidence. This batch verified PDF page two and original download. UTF-8 Chinese/Japanese/Korean and emoji boundary unit tests passed. An API to verify in-page PDF text is still missing |
| Genuine Budget/Token/Costs | Part: Actual UTF-8 byte budget displayed; no credible Token/pricing contracts, costs not calculated |
| Key/Role/Withdrawal/Expired References | Part: Another genuine key refused in previous section, fixed reference withdrawals verified; all roles/expired combinations not completed |
| Keyboard/Touch Screen/Theme/Size | Part: 50 layout for this batch, touch screen buttons/navigation and 10 Run keyboard combination passed; complete focus order, accessibility technologies, physical devices not accepted |
| Frozen Genuine Client/Enterprise Tasks | External acceptance: No genuine Claude Code/Codex client or enterprise tasks run |

Source code verification for the next batch of backend contracts: A single preparation diagnosis can record up to 128 query observations with omitted numbers. It cannot achieve a complete Run success rate/P95. Contracts without a trusted lifecycle, Token, price, aggregation window, or alarm status are not included. There is no reverse interface/index from assets to Runs, making it impossible to enumerate across keys or fill in from front-end caches. Boundaries must be established based on owner keys, with precise versions and rechecks against the same snapshot source. Returns must cover/span the cursor. PDF pages with verifiable text must be read in an immutable version, and the continuous UTF-8 range, parser, and source permissions of the chunks within the page must be verified. The current parser cannot reinterpret old offsets. These contracts have not been implemented in this batch, and #76 is still unfinished.

## 2026-11-19 — #76 Narrow-screen touch target areas and interactions (Chromium simulation)

Based on the main `2ad69260522676ecf70f9cd86fc3e3e47d453c8a`. In Chromium's coarse pointer touch screen simulation, the "exit" button under 320 / 375 / 736 CSS pixels was originally 38×44 pixels, with the context source expansion control being only about 24 pixels high. The fix only applies under coarse pointers: the button is at least 44×44 pixels, and the native source expansion control has a minimum height of 44 pixels. The original expansion markers are retained. The private session checkbox is small, but the 47 pixels of the surrounding label can be tapped, without any changes being made.

Linux, Node 24.22.3, Playwright 1.57.0 / Chromium 153.0.8010.0. The UI after building is synthesized as HTTP through real Node relay docking loopback. All three width (light / dark / light color) original size assertions failed, but they have been fixed. Verification with browser taps confirmed that the focus is returned after closing the new knowledge dialog box, and reopening does not retain a draft state. The private session line edge can be switched repeatedly, and the session is accurately carried when submitting. The source can expand/collapse from the target edge, and the fixed v1 link and routing focus are correct. Finally, clicking to exit clears the private interface. No full-page lateral overflow was found on the page. The existing navigation keyboard/focus and context knowledge have returned to Chromium, UI type checking, and 21 Node tests have passed.

```sh
npm --prefix ui run build
NODE_PATH="$browser_deps/node_modules" CHROMIUM=/usr/bin/chromium \
  node ui/scripts/check-narrow-touch-browser.cjs
```

This is not a physical touch screen, real screen reader, or complete #76 acceptance criteria. No real client, model, pilot, or deployment has been run.

## 2026-11-17: Run event source labels and real browser orientation acceptance (local)

The baseline main `01d4f82b20c986278b077e8660f9bbc0538e8d6c`. Only UI event labels and details were modified: `server_prepared` indicates successful server preparation, clearly not proving receipt/use; `server_observed`'s `context_preparation_failed` indicates that the server observed preparation failure/non-preparation context; `reported/client` indicates client reporting, while other or unknown sources are not presumed to be client. The API, permissions, and backend semantics remain unchanged. The existing pages fixture failed to expand/be client-side/unknown source. The timeline and details were verified, and no additional duplicate test suites were added.

Local Node 24.22.1: `cd ui && npm run check && npm test` PASS (Build and 15 items). Origence Rust 1.98.0 `cargo build --locked`, `cargo fmt --package origence -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, and `git diff --check` PASS.

Real browser: Playwright driver system Chromium **156.0.8078.79**, headless, 1440×1000, directly accessing the real Node UI on localhost → Origence → AnySeek. AnySeek fixes the current main pin `d813b915b7f12e7139ca316adc15699688493196`; fresh v4 temporary directory, one-time key, no external model. The API only preloads assets/Run/client events: first release v1 and prepare Run, then release the same asset v2; use a disabled model's vector to prepare requests to generate real 503 and server failure events. No browser responses are intercepted or forged.

| Browser Action | Observation Results |
| --- | --- |
| Open Run, click successfully, failed, and client events one by one | Source badge is correct; failed details include server/not_prepared, successful ones clearly indicate no confirmation of receipt or use |
| Open the Run with another key | Read refusal, original text not appeared |
| The current asset is v2, click on v1 reference in Run | URL contains `?version=1`; title/body is v1, no v2 independent markers present |
| Click "Recover source" on v1 details and confirm | Displays "Content blocked", old text cleared |
| Click on the old v1 reference in the pre-opened Run tab after recovery | Displays "Temporarily unreadable" and resource not found, no old text returned |
| Refresh the fixed v1 address and log in again; open the original Run again | Read refusal, no old text displayed anymore |

Review can be repeated in a new workspace: first prepare v1's Run, update to v2, then click on references in the browser and recover sources. Check the opened tabs, the page after refreshing, and access with another key. Screenshots and local driver scripts are not included in PR; test credentials are not saved, and services are shut down and temporary data deleted at the end.

These are real browser results for a single specified path, not a pure HTTP or happy-dom alternative acceptance; they do not cover mobile, full site accessibility, all browsers, real client collection, metering/alarm, or reverse correlation. This does not indicate that issue #76 is fully completed; this section only records local verification and does not represent CI, merging, or deployment.

## 2026-11-17: #79 merged with the latest main

Merged main `3d474d9b4efe2edb0cf0c6a4aca9c0d1c3cba3fe` into #79 at `04eb4b6774e5c9f6a8346b05b95d10754d58557a` without rewriting the branch. Text conflicts affected only STATUS and VALIDATION. Current UI, diagnostics and Run content comes from main, with historical checks retained for each original commit. After the automatic code merge, reviewed Search, Context and publication_tests. Main's diagnostic capture, route tags, bundle observations and new fixture metadata were retained, and Turso still batch-rechecks all candidates participating in native ranking. Run/API, AnySeek, UI and CI match main. Removed this branch's redundant fixture feature gate because main already has one. SQL, error priority and Run replay, failure and revocation contracts were unchanged. Earlier CI and unit tests were not restored.

The real backend for this round is set to the current CI's `d813b915b7f12e7139ca316adc15699688493196`, built in an independent clean worktree; it no longer represents the current agreement with the earlier `6614bbf` results. Local Origence Rust is 1.98.0, AnySeek Rust is 1.99.1, and Node is 24.22.1; temporary data and credentials are used.

| Merged Check | Results |
| --- | --- |
| `cargo test --locked --lib` | PASS: 216 items; including offline rank, final review/stack constraints for publication, diagnostic isolation, and storage of Run contracts |
| `cargo test --locked --test local` | PASS: 202 items; including EvidenceBundle, production storage, diagnostic configuration, successful/failed/replay/withdrawal and reopening of Run contracts |
| `npm ci --ignore-scripts --cache /tmp/pr79-npm-cache`, `npm test` | PASS: UI build and 15 items; the initial default cache directory is not writable, but it was resolved after switching to a temporary cache |
| Python tools / evals | PASS: 11 / 42 items |
| `cargo test --locked --no-default-features --lib` | PASS: 136 items |
| Default/no-default `cargo clippy --locked --all-targets -- -D warnings` | PASS; No default command with `--no-default-features` |
| `cargo fmt --package origence -- --check`、`git diff --check` | PASS |
| `cargo build --locked` | PASS |
| Latest stable version of AnySeek: `anyseek_smoke.py --cargo-tests --binary … --run python3 tools/mcp_smoke.py --binary …` | PASS: 8 real engine contracts, complete MCP forwarding/offline, HTTP/stdio, Run diagnostic correlation/retry/restart |
| Latest stable version of AnySeek: `anyseek_smoke.py --run python3 tools/ui_smoke.py --binary … --ui-entry ui/dist/server.js` | PASS: UI to backend storage/directory/history/retrieval/context, Run isolation and source retraction |

This round did not rerun the no-default complete integration suite, Windows, real browser layout, production performance, or real model/client tasks. The CI before merging or local passes were not written as remote CI passes for the new HEAD.

## 2026-11-17: #79 CI bug fixes and audit

Failed CI run [44036124032](https://github.com/TheLudlows/Origence/actions/runs/44036124032) corresponds to #79 `5ce7f4c`. After reading the actual job logs, the exact failing MCP call chain reproduced locally. `protocols → check_tools → schema_object` accessed missing `properties` on the empty-argument schema at line 299 and raised `KeyError`. The earlier passing `anyseek_smoke.py --binary` is a narrower contract check than CI's full `--run python3 tools/mcp_smoke.py` check. The actual fast-check failure was `graph_evidence_for_publication` marked dead_code without default features.

Fix commit `b6b0bf0af39f67d8cf5ed3fe49058fa90e0471c8` compiles the graph method only with `local-storage`, its sole caller's feature. The same feature gates the Service fixture. An empty schema defaults missing properties to an empty set, keeping field-set, required, type and additionalProperties checks. Moved the fixture gate from the declaration in `tests/local.rs` to file scope in `tests/support/mod.rs`, keeping the feature behavior to avoid a text conflict where main added catalog tests at the module entry point. After the move, reran all-targets Clippy in both feature configurations and the full no-default suite. No global lint allowance or failing assertion was removed. Main had advanced to `44e06df` (#77 merged) when this round began. These three minimal fixes match main, without merging its UI or #78 diagnostics into this branch.

Local results for Linux / Rust 1.98.0 (only documentation will be supplemented later):

| Check | Result |
| --- | --- |
| `cargo clippy --locked --no-default-features --all-targets -j 2 -- -D warnings` | PASS |
| `cargo clippy --locked --all-targets -j 2 -- -D warnings` | PASS |
| `cargo test --locked --no-default-features -j 2 --no-fail-fast` | PASS: 135 lib + 2 protocols + 92 local; 5 real backend cases remain ignored |
| `cargo test --locked --lib retrieval` | PASS: 14 items, including rank/publication/identity/return contract |
| `cargo test --locked --test local graph` | PASS: 4 items; graph publication recovery, one-hop/withdraw, precise identity of evidence, workspace isolation |
| `cargo build --locked -j 2` | PASS; new products are used for the following MCP verification |
| Fixed real AnySeek with `tools/anyseek_smoke.py --anyseek-binary /workspace/anyseek-fixture/target/debug/anyseek_server --run python3 tools/mcp_smoke.py --binary /workspace/Origence/target/debug/origence` | PASS: The same complete entry as the failed CI; both host-forwarding and offline paths passed |
| `python3 -m unittest discover -s tools -p 'test_*.py' -v` | PASS: 8 items |
| The existing `tools/test_mcp_schema.py` in main `44e06df` | Retrieved and run in the temporary directory, 3 PASS; empty objects, missing non-empty fields, unknown field rejection, no new duplicate UT added |
| `cargo fmt --package origence -- --check`、`git diff --check` | PASS |

CI/UT Audit: **0** items were deleted this time, and the workflow remains unchanged.

- The old linux-native no-default `memory_identity` subset and the complete no-default suite of fast-check use the same Rust/Ubuntu, features, push/PR trigger scope; the new main has removed this duplicate step, so no cleanup is needed in #79.
- The complete default/no-default suite, MCP complete offline/forwarding checks, HTTP smoke, and fixed real AnySeek ignored contracts are retained: their features, entry points, and fixtures are not equivalent and cannot be substituted for each other.
- The publication/EvidenceBundle/Source withdrawal/Isolation cases are retained; checks for old library rejections, old key conflicts, and legacy graph.db are still applicable to current read-only rejections and data retention contracts. The "legacy" in the name does not indicate test failure.
- The syscall fault UT is retained: `.lance` is just a synthetic file name, and the test still checks the sentinel/path limitations, counting, writev, pause/termination behavior of the C injector. It cannot be judged as deprecated based on the extension.
- The `manual-diagnostics` layout is diagnosed as an explicit feature + ignored. Regular CI does not execute it; its further retention or removal does not affect this access control and does not expand into historical tool cleanup.

The full default integration, Windows, or real model/production performance is not rerun locally; the new remote CI needs to be evaluated independently.

## 2026-11-17: Independent retrieval sorting and authoritative review are split.

Baseline main `dcde761ba11b34d88ce5da5f9025a22076571dfa`; implementation and local checkpoint `552989e3dc251a97dd75174348342d36084e80e8`. The following is the Linux / Rust 1.98.0 results of this code tree (submissions in the future will only supplement this section and STATUS). The independent branch does not include #77, #78.

| Command / Check | Result |
| --- | --- |
| `cargo test --locked --offline --lib retrieval::rank` | PASS: 2 items; no AnySeek, model, or database IO, covering split deduplication/upper limits, score/UUID parallel order, original score and RRF60 |
| `cargo test --locked --lib retrieval::publication_tests` | PASS: There are 6 items; delayed retraction, pending/orphan/precise publication identities, text changes, return stoppoints/hidden candidates, semantic errors, and public future stack size |
| `cargo test --locked --test local evidence_bundle` | PASS: 13 items (including Learning bundle regression); independent routing top-k, historical/retraction/permissions/budget/conflicts followed by review |
| `cargo test --locked --test local production_storage` | PASS: 8 items; replaying a single vote, conflict generation, error source candidates, projection failure/loss, and retraction |
| `cargo clippy --locked --all-targets -- -D warnings` | PASS |
| `cargo test --locked --no-default-features --lib` | PASS: 135 items; there are dead_code warnings for existing graph-based methods |
| `cargo fmt --package origence -- --check`、`git diff --check` | PASS |

No default features, strict Clippy **FAIL**: `cargo clippy --locked --no-default-features --all-targets -- -D warnings` and `cargo clippy --locked --no-default-features --lib -- -D warnings` both result in `graph_evidence_for_publication` dead_code at `src/storage/sqlite/app.rs:288`. The same error was reproduced after re-running the command in the unmodified main `dcde761` working tree; this method has not been modified in this branch. The complete integration suite without default features was not run, so the library tests were not considered a complete pass.

The actual AnySeek checkout is clean and fixed to `6614bbf29bad0041c65738831bc1a16da4c69660`. The existing `tools/anyseek_smoke.py` is used to create independent temporary directories, collections, and test credentials

```sh
python3 tools/anyseek_smoke.py \
  --anyseek-binary /workspace/anyseek-fixture/target/debug/anyseek_server \
  --cargo-tests --binary /workspace/Origence/target/debug/origence
```

PASS: 8 items of actual engine contracts, as well as retrieval, reading, referencing, updating, history, revocation, and reopening of AnySeek → Origence HTTP/stdio MCP. The Origence built using this code is used; no modifications or relaxations of fixtures were made. The targeted integration tests for EvidenceBundle/production_storage still use the repository's protocol fixtures, which are not considered true AnySeek or true model quality acceptance.

Manual inspection: The migration method still calls the same batch authority read method, with no new or modified SQL, dynamic SQL, or execution entry points; the sorting and review function bodies remain equivalent except for receiver/format. Ultimately, all native ranking participants are first fully reviewed, and then the return hits are verified at the original response stoppoints; the snapshot opening and closing, external IO order, graph seed filtering, and error order remain unchanged. The new Turso module follows the `local-storage` cfg, without introducing Service or sorting module dependencies. No Windows was run, no full integration suite was used, production performance was not tested, and no real client/model tasks were conducted.

## 2026-11-17: PR #78 synchronizes the main and conflict handling

Incorporate the main `44e06df` (including the PR #77 interface) into the retrieval diagnostic branch `0bf9748`. Resolve conflicts in CI, STATUS, and test entry points; retain Node UI build, real UI access, and fixed fixture caching. The caching key is shared with the checked-out version of AnySeek `d813b915b7f12e7139ca316adc15699688493196`. Also retain directory tests, retrieval diagnostic tests, Run list interfaces, and private preparation replay logic.

| Check | Result |
| --- | --- |
| Default Rust full test suite | PASS: lib 214, protocol 4, integration 202 |
| No default features in Rust full test suite | PASS: lib 136, protocol 2, integration 92 |
| Strict Clippy, format, and default build for two feature sets | PASS: Rust 1.98.0, all-targets / -D warnings |
| Node UI `npm ci --ignore-scripts`, `npm test` | PASS: Node 24.19.0, build and 15 tests |
| Python tools / evals | PASS: 11 / 42 items |
| Real Node UI → Origence → AnySeek | PASS: storage, directory, history, retrieval, context, private Run isolation, and source retraction |
| Real AnySeek contracts and HTTP/stdio MCP | PASS: 8 contracts, Run diagnosis, original result retry, corpus update, and restart |

All use isolated temporary data; Node accesses services via HTTP only. No modifications to the main UI source code, original evidence, dependency locks, or evaluation results. Local Linux checks do not represent real browser layout, Windows, production capacity, or model effectiveness acceptance.

## 2026-11-17: Retry and embedding space review fixes

Based on Origence `3d74879`, the backend is AnySeek [`d813b91`](https://github.com/TheLudlows/anyseek/commit/d813b915b7f12e7139ca316adc15699688493196). Linux; Origence Rust 1.98.0, AnySeek Rust 1.99.1.

- Successfully prepared to save private bundle snapshots, verifying events and request summaries before retrieval; reviewed current key/ownership, precise historical references, and transfer dependencies in replay and concurrent submission. Run reading/prefix synchronization completes the verification of the complete source of ordinary assets, avoiding only verifying Learning dependencies. Paged traces do not copy internal snapshots.
- Query diagnosis v2 checks the current embedding space's SHA256 sequentially; the same dimension and analysis digest cannot replace this verification.
- Realistic isolation reproduction: Initially 200, after the backend query changes to 503, the replay with the same ID still results in 200, with exactly the same response. Run has only one event, and the replay does not access the backend. When replaced with a different set of spaces, the vector query changes from 200 to 503.

| Check | Result |
| --- | --- |
| Default full set `cargo test --locked -j 2 --no-fail-fast` | PASS: lib 214, protocol 4, integration 201 |
| Full suite without default features | PASS: 136 library, 2 protocol, 92 integration tests. The command also used --no-default-features |
| Two feature sets with strict Clippy, default build and format | PASS: all-targets / -D warnings, Rust 1.98.0 |
| Targeted HTTP and storage regressions | PASS: replay during backend failure, reopen, conflicting requests, concurrent success followed by failure, cross-key and revocation isolation, blocking replay/trace/prefix on asset revocation, and rejection of embedding-space changes |
|Real AnySeek contract and HTTP/stdio MCP | PASS: 8 contracts and updated corpus/replay with unchanged original context and receipts |
|Python tools / evals | PASS: 8 / 42 items |

New SQL queries are all single-table queries with scope/run/event conditions; referenced related storage adapters are reused. Source checks and replays are in the same transaction, with no models or AnySeek IO. Historical evidence, dependencies, and frozen evaluation artifacts remain unchanged. This round does not declare Windows, production performance, real model effects, real S3, or power failure acceptance; previous CI results are only their respective SHA.

## 2026-11-17: Initial verification of retrieval configuration, diagnosis, and private Runs

Based on the main `dcde761`, the real engine is AnySeek [`88ab7c1`](https://github.com/TheLudlows/anyseek/commit/88ab7c154d1345c646b02a56b4dcc82e73995d0d). Local Linux, Origence uses Rust 1.98.0, AnySeek uses Rust 1.99.1.

| Check | Result |
| --- | --- |
| Default test `cargo test --locked --no-fail-fast` | PASS: lib 214, protocol 4, integration 201; 8 real backend tests run separately |
| No default feature full test | PASS: lib 136, protocol 2, integration 92; 5 real backend tests ignored according to this feature set |
| With and without defaults, `cargo clippy --locked --all-targets -- -D warnings` | PASS. The no-default command also used --no-default-features |
| Real AnySeek contract | PASS: 8 items, including full text/vector/graphs, replay, unknown writes, cleanup, and recovery |
| Real HTTP/stdio MCP, Run | PASS: configuration verification, request correlation, preparation logging, idempotent response, diagnostic consistency after rerun |
| Complete MCP smoke test | PASS: host forwarding/offline protocol, schema, security errors, revocation, EOF, and restart |
| Python tools / evals | PASS: 8 / 42 items |

New targeted regressions cover rejection of different embedding spaces with equal dimensions, verifying the analysis digest after reopen without overwriting the binding, concurrent request isolation and a 128-entry cap, successful and failed Run diagnostics, preserving original observations on same-ID replay, discarding malformed diagnostics, isolation of private reads, and reopening at the same version. Existing determinism checks now ignore only the new request identifiers and timings. They still compare content, citations, conflicts and budgets in full.

This fix gates test helper modules by feature, gates the graph verification method for local use only, and defaults missing properties in MCP empty-object schemas. Permissions, source, index, and publication checks were preserved. The v4 binding targets fresh directories. Old bindings are explicitly rejected without automatic data conversion.

Server progress is sampled separately after querying; diagnostics do not prove cross-system transactions, delivered items, or model usage. The real engine contract uses isolation test data, which does not represent the actual embedding quality, Claude Code/Codex task benefits, Windows, production capacity, real S3, or power failure acceptance. Historical segments are retained according to their respective submissions.

## 2026-11-17: Removal of independent Turso graph storage

The local `42c6e8f` is based on one-hop adaptation (same tree as `e281142` from [PR #74](https://github.com/TheLudlows/Origence/pull/74)). Local Linux / Rust version 1.98.0, code header `f0caae4c75df01c9e8e98f2c515caccbab0d032f`. Useless test re-exports found during full build have been removed, and the final Clippy pass was successfully achieved.

- `cargo test --locked --no-fail-fast`: 213 library tests, 199 integration tests, and 4 protocol tests passed; tests specific to the old graph storage have been removed.
- Application regression: New libraries do not create `graph.db`; old files are not read or modified; frozen graphs that have been written remotely and not committed can be cleaned up and replayed after a restart. The shared edges are retained with one source retained while the other is removed; neither the unpublished nor the removed evidence is disclosed.
- The actual local AnySeek `6614bbf`: one-hop direction/source/ substitution, BM25 sorting, and score comparison; HTTP/stdio MCP smoke test passed.
- Formatting, `git diff --check`, and `cargo clippy --locked --all-targets -- -D warnings` passed.
- No modification to the `context.db` schema, AnySeek code, or protocol; no GitHub Actions, Windows, or production acceptance tests conducted; no migration of old libraries provided.

## 2026-11-17: AnySeek one-hop candidate and original sorting

The baseline is `0a1a56c` from [PR #73](https://github.com/TheLudlows/Origence/pull/73); the verification version is `1094887725fe903fe1eaf0019e9e4ebf8b153842`. Local Linux, Rust 1.98.0; the actual AnySeek `6614bbf` uses a separate temporary directory.

| Inspection | Current Results |
| --- | --- |
| `cargo test --locked --no-fail-fast` | 222 library tests, 212 local integration tests, and 4 protocol tests passed; default real backend cases are recorded separately |
| Actual backend graph cases | Pass: 13 one-hop neighbors from the same source, in-and-out edges, Unicode substrings, scope/version/generation, cleanup and replay; same chunk before and after adding graphs, after clearing the graph, correlation sorting and scores are consistent |
| Actual AnySeek + Origence HTTP/stdio MCP smoke test | Pass: retrieval, reading, referencing, updating, history, key revocation and reopening; this general smoke test is not equivalent to native client acceptance tests |
| Formatting, Clippy (`--all-targets -- -D warnings`) and diff checking | Pass |
| Python tools and evaluation assistance UT | 8 + 42 Pass |

Independent engine comparison used 24 fixed chunks and the same query. Adding 40 graph-only Records without full-text fields changed BM25 ranking. Updating only graph metadata on existing Records instead produced identical ranks and scores across the 24 hits. The limited sample provides regression evidence. Public graph retrieval candidates still need exact publication proof from Turso. Stale index entries deliberately left after source updates and revoked entries stayed invisible before and after cleanup. No GitHub Actions, Windows, production-scale or actual client tasks were run. The deployment scope covered only fresh stores and the v3 collection.

## #73 Local run results for baseline

| Inspection | Result | Range |
| --- | --- | --- |
| `cargo test --locked --no-fail-fast` | PASS | lib 218, AnySeek protocol 4, integration 211; 433 items in total, with 7 items ignored by default running separately |
| Real AnySeek contract testing | PASS | 7 items, covering vectors, scope, response loss, replay, cleanup, and public service reopening |
| Real AnySeek → HTTP / stdio MCP contract | PASS | Search, reading, reference, version update/history, credential revocation, and reopening |
| `cargo fmt --package origence -- --check` | PASS | Current Rust package |
| `python -m unittest discover -s tools -p 'test_*.py'` | PASS | 8 items |
| `python -m unittest discover -s evals -p 'test_*.py'` | PASS | 42 items |
| `cargo clippy --locked --no-default-features --all-targets -j 2 -- -D warnings` | FAIL | Testing auxiliary modules with unconditional import of Services controlled by local-storage |
| `tools/mcp_smoke.py` for real AnySeek | FAIL | Empty parameter schema lacks properties, script triggers KeyError during inspection |

The actual AnySeek is fixed as [`6614bbf29bad0041c65738831bc1a16da4c69660`](https://github.com/TheLudlows/anyseek/tree/6614bbf29bad0041c65738831bc1a16da4c69660), using a isolated new collection. The vector is a contract fixture, not the semantic quality result of the actual embedding model. It can be reviewed according to the current tool interface (binary path replaced by the environment):

```sh
cargo build --locked
python3 tools/anyseek_smoke.py --anyseek-binary PATH_TO_ANYSEEK --cargo-tests --binary target/debug/origence
python3 tools/anyseek_smoke.py --anyseek-binary PATH_TO_ANYSEEK --run python3 tools/mcp_smoke.py --binary target/debug/origence
```

The failure location of MCP is [schema_object](../tools/mcp_smoke.py#L299). The diagnostic run treats properties missing from an empty object schema as an empty object, and then the host forwards the result, which is similar to an offline MCP check. **This diagnostic does not modify the repository script, and does not count as an original smoke pass. It also does not prove that the actual Claude Code/Codex task has been accepted.** The failure location without default properties is [Service import](../tests/support/mod.rs#L12); consistent with local and CI.

## Historical main CI (0a1a56c)

[Origence CI · run 43998026090](https://github.com/TheLudlows/Origence/actions/runs/43998026090) corresponds to the above exact main commit, overall **FAIL**.

| Job | Result | Failure Location or Boundary |
| --- | --- | --- |
| fast-check | FAIL | Authority-only Clippy, did not proceed to the full set of checks without default features |
| linux-native | FAIL | Default Clippy/testing, build, and HTTP smoke passed; MCP smoke reported KeyError, subsequent actual AnySeek full set and retrieval evaluation not run |
| windows | PASS | Only this commit, this workflow has executed Windows checks |

## No acceptance conclusions have been formed yet

- The actual Claude Code/Codex client is the same as the key archive query, Skill selection/loading, tool collection, and full task traceability.
- Candidate product processes generated from memory/execution experience, actual review by users, and development/operational benefits.
- Retrieval/factuality quality of the actual model, production capacity and latency, production backup recovery, and behavior in case of power failure.
- A new security audit of the current Cargo.lock. Audits of older dependencies do not establish current results.

## Historical Evidence

Phased acceptance, earlier implementation status and dependency decisions moved out of active documentation. See [VALIDATION before cleanup](https://github.com/TheLudlows/Origence/blob/0a1a56c1da74e78be0118782b04a3f5a37251060/docs/VALIDATION.md), [historical dependency audit](https://github.com/TheLudlows/Origence/blob/0a1a56c1da74e78be0118782b04a3f5a37251060/docs/DEPENDENCY_AUDIT.md) and [original artifacts](https://github.com/TheLudlows/Origence/tree/0a1a56c1da74e78be0118782b04a3f5a37251060/docs/evidence) for the original text, failures, commits and artifacts. Historical results apply to the stated commits and backends. See [STATUS](STATUS.en.md) for current progress.

## Historical Document Organization Review (PR #75)

Only Markdown has been modified; the implementation source code, configuration, dependencies, original evidence, and frozen evaluation results remain unchanged. Historical articles are retained through the fixed Git version mentioned above, without altering the original verification facts.

| Inspection | Result |
| --- | --- |
| Local Markdown destinations, anchors, UTF-8 and code fences across the repository | PASS: 24 documents, 138 local links and 30 fragment anchors |
| `git diff --check`, document change scope inspection | PASS |
| Old implementation/reviews directory and invalid activity links | Removed; current domain contracts can be accessed from the documentation entrance |
| Rust / Python execution checks | This document reorganization did not rerun; previous results were based on the same code baseline |

## 2026-11-17: Pre-merging verification of Node.js management interface (Issue #76)

This section corresponds to `3fc320ef9983aa844ae517e5a661c5045a758cac`, which is the evidence before merging the new main. Post-merging verification is listed separately, and the number of different code headers is not mixed together.

The implementation baseline is `0a1a56c1da74e78be0118782b04a3f5a37251060`. Tests were run within this change tree; precise release submissions are recorded in the PR. The environment includes Linux, Rust 1.98.0, Node.js 24.22.1, npm 11.9.0; the real AnySeek test dependency is fixed to `6614bbf29bad0041c65738831bc1a16da4c69660`. All behavior tests use newly created temporary libraries and test credentials, without invoking external models or accessing existing user data.

Passed:

- `cd ui && npm test` passed 12 tests, including 6 page-flow subtests. Coverage includes same-origin HTTP relay, concurrent user credential isolation, raw binary uploads, draft retention on 409, path/Origin/redirect rejection, timeout, UTF-8 locations for Chinese characters, emoji and combining characters, pinned-version diffs, idempotent form retry, five-page navigation and cleanup on 401. The command includes strict TypeScript compilation. happy-dom verifies only DOM and request contracts. Browser layout needs a browser.
- `cargo test --locked -j 2 --no-fail-fast`: 218 libraries, 4 AnySeek local protocols, 212 local integrations passed; 7 individually configured real AnySeek contract tests were kept ignored in this command, and no changes were made to make them pass.
- `cargo test --locked --no-default-features -j 2 --no-fail-fast`: 141 libraries, 2 AnySeek local protocols, 105 local integrations passed; 4 real backend tests were kept ignored.
- `cargo test --locked --test local catalog::catalog_pages -j 2` passed the 1 catalog case. Covers paging and cursor progress after filtering invalid sources, metadata without bodies, workspace isolation, denying other admins access to private Runs, authorized rotation retaining logical ownership, and rejecting old credentials.
- Default settings along with `--no-default-features` in `cargo clippy --locked --all-targets -j 2 -- -D warnings` and `cargo fmt --all -- --check` passed.
- `python3 tools/anyseek_smoke.py --anyseek-binary /workspace/anyseek-fixture/target/debug/anyseek_server --run python3 tools/ui_smoke.py --binary target/debug/origence --ui-entry ui/dist/server.js` passed for the real Node UI → Origence → AnySeek HTTP chain: authentication, file upload, asynchronous publishing, two types of directories, fixed version, keyword search, upper and lower text segment budgets, preparation of receipts, cross-key Run rejection, and source withdrawal. This real engine acceptance did not use a real model, so it does not prove the quality of retrieval or the benefits of Agent tasks.
- `python3 -m py_compile tools/ui_smoke.py` and `git diff --check` passed.

Correction in verification: The expected_version of the newly created knowledge request must be left empty, not 0; for idempotent deletion tests, the request key must be provided. Without a default feature, the full target check exposes the issue of unconditional loading of the Service fixture from `tests/local.rs`; only the feature gate corresponding to the caller has been added to this fixture module, without deleting any tests without a default feature.

Manual review of SQL: Added two-parameterized single-table SELECTs, reading Run for scoped asset candidates and the current logical key. The associated/visibility reuse is done using the original storage adapter within the same authorized read-only transaction; no JOINs, cross-table subqueries, additional commits, model/file/AnySeek I/O, schema changes, or migrations. The asset directory scans up to 100 candidates per page, and Run does not return events or expand the private read range. Windows behavior has not been verified in this environment.

Pending are real browser layout, keyboard, touchscreen and accessibility acceptance. The admin preview recognized standard host and port options, then reached the relay stage, where `sites-preview` reported `relay could not open browser port 4173`. Shared Chrome received a connection refusal at that address. DOM tests were not counted as browser evidence. Online deployment, production metering and alerts, real models and Claude Code/Codex tasks were also outside acceptance. Missing metering remains unknown.

## 2026-11-17: Node UI synchronization after main revision (PR #77)

Integrated with the main branch `dcde761ba11b34d88ce5da5f9025a22076571dfa`, retaining the implementation of the #74 diagram projection and the convergence with the #75 documentation. Only UI records are merged in the current document, without restoring old diagram storage or deleting the long-standing history. The final submission is identified by PR #77; the following numbers refer only to the code tree after this integration.

- `cd ui && npm test`: 12 items passed; additional coverage on knowledge pages includes file selection, raw Blob upload, format selection, and file_id storage requests. These still occur within the same page flow sub-test, without inflating the test count.
- `cargo test --locked -j 2 --no-fail-fast`: 213 libraries + 4 protocols + 200 integrations, totaling 417 passed; 8 real backend contracts remain ignored. The difference in quantity compared to the previous section comes from upstream graph implementation and test convergence. UI regression has not been removed.
- `cargo test --locked --no-default-features -j 2 --no-fail-fast`: 135 libraries + 2 protocols + 92 integrations, totaling 229 passed; 5 remain ignored.
- Strict Clippy and Rust format checking with no default features, along with `git diff --check`, are passed.
- The real AnySeek `6614bbf` is rerun on Node UI → Origence HTTP full-link smoke test, passed.
- The original `tools/mcp_smoke.py` is run on the same real engine. Both host-forwarding and offline paths are passed, covering version negotiation, schema, tools, controlled errors, active revocation, EOF/reboot; this is not a memory diagnostic substitute for the previous one.
- `python3 -m unittest discover -s tools -p 'test_*.py' -v`: 11 passed items.

For empty-argument schemas, only a missing optional properties object defaults to empty. Missing fields, changed fields and relaxed additionalProperties are still rejected. The 3 new unit tests retain these assertions. The graph helper compiles only with its caller's local-storage feature, without suppressing checks with allow(dead_code) or changing default graph search. The earlier historical FAIL remains intact.

Windows, real browser, and production/client acceptance boundaries are the same as before; still not verified. New GitHub CI results can be found in PR; local passes are claimed to be fully passed by remote CI.

## 2026-11-17: UI code review and CI duplication (PR #77)

The review baseline is `bb0e6d9876ac1d5e5c303e55368e016ee1e0bf27`. The [GitHub Actions #360](https://github.com/TheLudlows/Origence/actions/runs/44013075805) for this baseline has been completed: `node-ui`, `fast-check`, `linux-native` passed; `windows` is skipped according to the existing main-only strategy. The following modifications and local verifications belong to subsequent work trees. Exact commits and modified remote results can be found in PR #77.

Code review and correction of three asynchronous interface behaviors: After canceling credentials/routing, responses that are still decoding cannot be returned; old retrievals cannot override new queries; exiting the waiting state after canceling context preview allows re-previewing. First, two API regression tests were conducted to reproduce decodes that removed effects (all failed due to no response being rejected). After correction, the tests were run as follows:

- `cd ui && npm test`: All 15 items passed, including strict TypeScript compilation, two decodes canceled by regression, disordered retrievals, and re-previewing after cancellation, as well as the original HTTP/page contracts.
- Copy `ui/dist/` to a temporary directory separately, and start `tools/ui_smoke.py` with `server.js` in that directory, using the real Node → Origence → fixed AnySeek `6614bbf` link. This verifies that the integration job only requires UI build artifacts, without installing npm dependencies or recompiling the UI.
- Official `actionlint 1.7.7 .github/workflows/ci.yml` and `git diff --check` passed. The binary SHA-256 was verified against its official release. No application dependency was added.

CI adjustments based on log #360, rather than reducing independent acceptance:

- Removal of Ubuntu native tool installation (about 7.5 seconds, log shows 0 newly installed), toolchain version duplication assertions, and a subset of `memory_identity` that has been fully tested without default features by `fast-check` (about 12.8 seconds).
- Sharing Rust debug/incremental configurations; four job names remain unchanged. Maintain the full test with default/without default features, strict Clippy, dependency tree checks, original full MCP, real backend contracts, evaluation evidence, and Windows policies.
- Keep `cargo build --locked -j 2`: Testing Turso features with dev-dependencies cannot be replaced by test artifacts with normal service builds.
- AnySeek binary uses independent cache keys for exact source code, Rust version, Ubuntu/architecture, and build configuration, without using loose fallback keys. #360 recompiles the fixture in about 58.6 seconds, with another 6 seconds for toolchain preparation; the cache only contains executables, and all behavior acceptance still uses newly created temporary data. Measured cache hit times are available in PR.
- `node-ui` uploads the build once. `linux-native` reuses it and adds the actual UI HTTP contract gate, which previously had local evidence only. DOM tests were not counted as browser layout acceptance.

This TypeScript and workflow change did not modify Rust source, schema or SQL or rerun the full local Rust suite. The remote workflow still runs the complete Rust checks above. Windows, real-browser and production acceptance boundaries remain as recorded.
## 2026-11-17: Full SQLite replacement and metadata reduction

Baseline main `01d4f82b20c986278b077e8660f9bbc0538e8d6c`. Validation ran in the SQLite replacement worktree, with the exact commit and remote results identified by this PR's head. Linux, Rust 1.98.0, rusqlite 0.43.0 and bundled SQLite 3.54.1. Live AnySeek was pinned at `d813b915b7f12e7139ca316adc15699688493196` and built with its required Rust 1.99.1. All behavioral checks used fresh temporary databases and test credentials, without external model calls.

The replacement covers all relation and queue adapters, Service/CLI/error boundaries, tests and manual diagnostics, Cargo lockfile, CI, containers and current docs. Old engine modules and aliases were removed. Historical evidence and actual failures are preserved. Cargo generated a new lockfile with 370 packages, down from 482: 116 removed and 4 added, net −112. Versions of retained packages stayed unchanged. rusqlite disables default features and enables only bundled. No ORM, async database or third-party pool was added. The all-features production dependency tree excludes every retired storage engine. Removed the unused direct `futures` declaration. rmcp still pulls it transitively. Resolved packages and features were identical before and after this removal, and the final `cargo check --all-features --all-targets -j 2` passed.

Removed metadata columns `oc_versions.content_hash` and `oc_artifact_ledger.idempotency_key`, with redundant caller fields, parameters and string helpers. Compute content digests from the immutable body as read. The ledger uses ON CONFLICT idempotency over the existing full primary key. External frozen plans and operation epoch semantics are preserved. Tests still verify command idempotency, Run and Skill snapshot digests, authorization, sources, versions and independent owner/index/ledger states.

Passed checks

- `cargo clippy --locked --all-features --all-targets -j 2 -- -D warnings` and `cargo clippy --locked --no-default-features --all-targets -j 2 -- -D warnings` passed. The former compiles manual diagnostic targets. Running those diagnostics does not count as production acceptance.
- `cargo test --locked -j 2 --no-fail-fast` passed **424 tests**: 218 library, 4 protocol and 202 local. The 8 live backend contract tests still run separately and are ignored by the regular command.
- `cargo test --locked --no-default-features -j 2 --no-fail-fast` passed **232 tests**: 138 library, 2 protocol and 92 local. The 5 live backend tests stay ignored in that configuration.
- `cargo build --locked -j 2`, formatting, `git diff --check`, actionlint 1.7.7, Cargo metadata and the all-features retired-engine dependency check passed. The regular service binary contains only the new SQLite format marker. Linux `ldd` shows no dynamic SQLite or libgomp dependency.
- `npm --prefix ui test` passed 15 tests. Python tooling passed 11 and evaluation adapters passed 42.
- Ran `tools/smoke.py`, `tools/ui_smoke.py` and the original full `tools/mcp_smoke.py` individually against the regular service binary and pinned live AnySeek. HTTP, UI, and host-forwarding and offline MCP passed.
- `tools/anyseek_smoke.py --cargo-tests` passed **8 live engine contract tests**. Subsequent HTTP/stdio MCP, citations, version updates, revocation, reopening, Run diagnostic correlation, retry and persistence also passed.
- `evals/run.py` ran 24 keyword cases with errors=0 and resolve_errors=0. Document recall, MRR and NDCG were each approximately 0.63636. This synthetic engineering check does not establish model or real Agent task gains.

New regressions verify WAL, FULL, foreign keys and busy timeout on every connection, a five-lease cap, cancellation and FIFO rollback on real files, draining RETURNING, continuing-commit refusal after errors, read snapshots, cross-pool release, host lock lifetime, direct SQLite integrity and foreign-key checks, removed metadata columns, original Chinese byte digests and same-version reopen. Read-only tests separately cover a nonempty committed WAL that must be readable and a checkpointed path with Chinese characters, spaces and special URI characters that creates no sidecar. They do not use immutable to ignore a WAL needing recovery.

Early regressions exposed assumptions from the old engine. SQLite converts large JSON integers to REAL, keeps independent per-connection DDL caches, and can update SHM read marks during read-only access. Use original SQLite results as the oracle and retain invalid identity, decode order, authorization and evidence budget assertions. No compatibility branches for retired engines were added. Corrupt-schema fixtures reopen their deliberately changed DDL. Active-store checks compare the database and WAL, without treating ephemeral SHM coordination bits as durable business bytes.

Manual SQL review confirmed removal of two metadata columns and their bindings and reads. Version digests are computed in the same authorized read transaction. There are no JOINs, cross-table subqueries, extra business commits or model, file or AnySeek I/O inside transactions. Database I/O runs on the dedicated blocking FIFO connection. Cancellation does not forcibly stop SQL. An unknown outcome after COMMIT was issued still requires checking the original idempotency key. The change targets fresh stores. Existing files are neither migrated nor rewritten or automatically converted. Older formats are rejected read-only before opening for writes.

This CI extends Windows checks to PRs. See the PR for remote results. Linux evidence does not apply to Windows. The first standard Docker build failed fetching registry/config.json because of this environment's self-signed CA chain. The same Dockerfile resumed with a temporary build-time CA secret added to the trust chain. TLS verification stayed enabled. See the PR for the final container result. Browser layout, live models and dual-client tasks, and production performance were outside this acceptance.

## 2026-11-17: Core library without a metadata database and on-demand access (PR #81)

Synchronized main `593e8fa` on SQLite replacement baseline `01c0d4c` and kept #80's Run source UI fix. The following results apply to this worktree. The PR head and run links identify the exact commit and new Windows/Linux CI. Previous #372 success and container images do not establish this round's results.

Actual dependency and access reductions

- `rusqlite` and `fs2` are enabled only by the optional `sqlite` feature. With defaults disabled, the core library has no SQLite implementation or SQLite error type. Full host `local-storage` enables SQLite automatically, and a standalone authority explicitly enables it.
- Split Blob/PDF core integration tests so they always run. Core and host share the PDF-byte fixture. No existing tests were deleted or run twice in the same configuration. Manual diagnostics depend on `sqlite` when their actual callers need it.
- Service entry points reuse identity reads from the same transaction for authorization. Commit rechecks authorization. Keyword candidates share the initial authorization snapshot, which closes before external I/O. Vector and Hybrid retain separate authorization snapshots before and after model calls.
- An empty read set, relation lookup or summary query does not prepare unrelated tables. Learning stops unrelated queries when data is absent, a prerequisite is false, or a parent job is canceled. Required data and nonempty evidence failures still reject operations. Opening the store and explicit health checks validate the full schema. The change narrows which empty operations consume data without suppressing required query errors.
- Pure vector requests skip the lexical path. Other tokenization runs in the blocking pool outside transactions.

Passed on Linux Rust 1.98.0

| Configuration / command | Result |
| --- | --- |
| `cargo test --locked --no-default-features -j 2 --no-fail-fast` | 71 library + 2 protocol + 14 core = **87 tests**. The 5 live engine checks remain ignored as configured |
| `cargo test --locked --no-default-features --features sqlite -j 2 --no-fail-fast` | 138 library + 2 protocol + 14 core + 78 local = **232 tests**. 5 ignored |
| `cargo test --locked -j 2 --no-fail-fast` | 221 library + 4 protocol + 14 core + 188 local = **427 tests**. 8 ignored |
| All-targets Clippy across three configurations (all features in the full configuration) | All passed with warnings denied |
| Regular service build, format and diff checks, actionlint 1.7.7 and Cargo metadata | Passed |
| `cargo tree --locked --no-default-features --edges normal,build --prefix none` | No rusqlite, libsqlite3-sys or fs2. CI adds the same gate |
| Node UI | 15 tests passed, including source distinctions after merging #80 |

New resource regressions use per-test store counters compiled only into unit tests, with no production metadata or latency threshold. An empty read set on a store without application tables yields **0 client driver calls**. Actual evidence requests still return a storage error there. A keyword query with an empty corpus uses **3 authorized read transactions** (previously 4) and at most 20 client driver calls. This path needs neither the index/Summary tables nor reachable AnySeek, while explicit `check` still rejects an incomplete schema. Transaction entry needs only BEGIN and key and workspace reads (3 driver calls), without duplicate identity reads. Revoking its own key within the transaction rejects commit and rolls back. An authorization object from before external revocation cannot start a new transaction.

With pinned live AnySeek `d813b915`, the regular service binary passed HTTP, Node UI and full MCP host-forwarding and offline smoke checks. Separately passed 8 live backend contract tests and their HTTP/stdio, revocation, reopen and Run diagnostics persistence acceptance. All data was created in temporary fresh stores, with no external model calls.

Manual SQL review confirmed that parameterized single-table SQL for nonempty queries stayed unchanged and association still occurs in the same adapter transaction. Only empty batches, predetermined branches and duplicate initial authorization reads were reduced. No JOIN, extra commits, cross-request authorization cache, model/file/AnySeek I/O in a transaction or business metadata was added. DDL and format were unchanged. The container release build was not rerun. Existing SQLite container interoperability evidence stays tied to its original commit. See the PR for remote results.

## 2026-11-17 · PR #83 synchronization with merged SQLite #81

Merged main `f62168b4cbedfbe6a3a97dbb3161f9e6375fb2df` into the existing #83
head `537fdbd982740c1283f3ef0e01dc47ef6a651347` without rewriting history.
Coordinated Run storage with SqliteTx/sqlite_db/sqlite_err and updated the tests'
old driver paths. Client events and server-prepared events both retain the reverse
projection insert in their existing write transaction. Fresh-only schema admission,
first-reference coverage and current-logical-key/source guards are unchanged.

Promoted the narrowly scoped combination diagnostic into the existing catalog
regression: an injected projection-insert failure rolls back the client event and
server-prepared event, then retrying the same server event ID succeeds and yields
the exact v2 association. Withdrawing independent v1 leaves that v2 association
visible. This proves ordinary transaction failure handling, not power-loss durability.

Executed on the actual synchronized worktree, Linux / Rust 1.98.0 / Node 24.22.1:

- `cargo test --locked --test local asset_run_references_are_exact_bounded_private_and_withdrawal_gated`:
  1 passed, 189 filtered (fixed version, other-admin/key/workspace isolation,
  rotation, pagination/limits, authoritative proof recheck, reopen, withdrawal,
  client/prepared projection rollback and successful retry).
- `cargo test --locked --test local workspace_schema_rejection`:
  5 passed, 185 filtered.
- `cargo test --locked --no-default-features --features sqlite --test local workspace_schema_rejection`:
  5 passed, 74 filtered; includes missing reverse table and old-layout rejection
  without repair. These integration tests use the existing protocol peer for
  AnySeek and are not real-engine ranking acceptance.
- `cargo build --locked`: passed.
- `cargo clippy --locked --all-targets -- -D warnings`: passed.
- `cargo clippy --locked --no-default-features --features sqlite --all-targets -- -D warnings`: passed.
- `cargo clippy --locked --no-default-features --all-targets -- -D warnings`: passed.
- `cargo fmt --all -- --check`, `git diff --check`: passed.
- `npm --prefix ui run check`; `npm --prefix ui test`: passed, 16 UI tests.

Real AnySeek pin `d813b915b7f12e7139ca316adc15699688493196`, models disabled,
fresh temporary v4 data, disposable keys, rebuilt synchronized Origence binary:

- `python3 tools/anyseek_smoke.py --anyseek-binary "$ANYSEEK_BINARY" --run python3 tools/mcp_smoke.py --binary "$ORIGENCE_BINARY"`:
  passed both host-forwarding and offline MCP (protocol/schema/tools, safe errors,
  live/invalid/revoked credentials, EOF and reopen).
- Reused the real Chromium fixture via the same AnySeek launcher with the
  synchronized UI/server. Chromium 156.0.8078.79 passed Run -> fixed v1 after v2
  publication -> recorded association -> same Run; v2 and another same-workspace
  admin cannot enumerate v1-owned associations. Browser source withdrawal,
  association refresh, stale citation re-click, URL reload and Run reopen all
  deny old content; server preparation failure remains server-observed/not-prepared.
  No route interception, production data, paid models, screenshots or credentials
  were added to this commit.

Windows and full combined CI were not run locally. GitHub results must be checked
on the new pushed HEAD; the old separate PR green runs and the earlier temporary
combination tree are not evidence that this new HEAD passed remote CI. No complete
#76/native Claude Code/Codex task or production acceptance is claimed.

## 2026-11-17 · Windows-native development launcher (local)

Independent branch based on main `c70a1aaa0b3cb75872109406dc17b1b461d1f771`
(includes SQLite #81 and reverse references #83); no older feature branches included.
`tools/start-dev.ps1` targets foreground PowerShell 7.4+ and prebuilt native executables.
It requires already provisioned separate data directories, ordinary Tenant key and
collection; no startup provisioning, migrations, directory creation, overwrite,
remote writes, secret arguments or persistent logs. Loopback only, models disabled.
AnySeek readiness reads the authorized collection metadata; Origence's own full
backend admission and /health/ready gate the optional UI. Startup/HTTP/grace waits
are bounded. Only owned Process handles are stopped; no process-name/port killing.

Commands and results:

- PowerShell 7.4.6 Linux parser check of start-dev.ps1: passed. Initial pwsh startup
  could not create its default cache on the read-only home; XDG_CACHE_HOME,
  XDG_CONFIG_HOME and XDG_DATA_HOME were set to disposable paths for validation.
- `ORIGENCE_TEST_PWSH=/path/to/pwsh python3 -m unittest discover -s tools -p test_start_dev.py -v`:
  7 passed on Linux pwsh. Fake HTTP subprocesses verify ready/API/UI ordering,
  early exit, not-ready timeout, auth denial, redirect refusal, missing-data refusal,
  occupied-port noninterference, owned-process cleanup, spaced argument paths,
  credential separation and suppression of deliberately secret-bearing child output.
  These are process/HTTP contract fixtures, not real backend or Windows results.
- `python3 -m unittest discover -s tools -p 'test_*.py'`: 11 passed, 7 opt-in launcher
  cases skipped without ORIGENCE_TEST_PWSH. No CI scope/configuration changed.
- `cargo build --locked`, `cargo clippy --locked --all-targets -- -D warnings`,
  `cargo fmt --all -- --check`, `git diff --check`: passed under Rust 1.98.0.
- `npm ci --ignore-scripts --prefix ui` (disposable cache), `npm --prefix ui run build`:
  passed with Node 24.22.1.

Real local validation used pwsh 7.4.6 on Linux, actual AnySeek built at
`d813b915b7f12e7139ca316adc15699688493196`, Origence rebuilt from this worktree,
and the built Node UI. A separate fixture explicitly created a temporary Tenant,
ordinary key/collection and offline workspace, stopped bootstrap AnySeek, then
invoked the unmodified launcher with paths containing spaces. Twice it observed
all readiness gates, authenticated /v1/whoami retaining the same workspace, UI
HTTP 200, group SIGINT shutdown without force warnings, closed ports and retained
context.db; the second start reused the first data. Captured parent output was
checked not to contain master secret, master key, ordinary key or workspace token.
No production data, paid model/provider calls, Windows emulation or WSL was used.
The local real-service harness is external to the repository; the reproducible
manual setup/commands and Windows checklist are in WINDOWS-DEV.md.

Validation found and corrected a PowerShell case-insensitive variable collision
that replaced the component display name with an environment variable name.
The real bootstrap fixture also initially precreated an empty AnySeek directory:
the pinned engine interpreted that as recovery and exited. Documentation now uses
an absent path for explicit first initialization, while the launcher requires an
existing nonempty initialized directory. No automatic repair was added.

Not executed: native Windows/MSVC/Windows Terminal Ctrl+C, ready-stage interruption
on Windows, Windows process-reuse races, production recovery or power-loss tests.
Shared-console Ctrl+C is best effort until verified there. If signal delivery fails
or grace expires, owned-process termination is explicitly a forced stop; closing
or killing the parent terminal may bypass finally and leave children alive. The
launcher is not a production service supervisor. No remote PR/push/deployment.

## 2026-11-17 — #87 minimal MCP Run host adapter (local only)

Base and read-only latest-main check: `293e2bf6af3b180d43c8050731047b552ac07519`.
Independent branch `p0/mcp-host-adapter`, worktree `/workspace/origence-mcp`.
Read repository AGENTS.md, current status/design, Run contract and client/API
implementation; no repository `.agents/skills` exists and workspace `.agents`
is empty. Interface and two-host observation boundaries are frozen in
[the host contract example](https://github.com/TheLudlows/Origence/blob/377a02663b9306f1198a06cb9a332d7ec4dedcee/examples/run-host-contract.md).

Four MCP tools delegate through typed HostClient methods to existing Run HTTP
routes. Shared DTOs, Run storage, authentication, SQL, navigation, CI and STATUS
are unchanged. Manual execution-input review found no added SQL or storage calls;
all authority/source/version/replay decisions stay on the existing HTTP path.
Embedded local MCP explicitly rejects these new Run operations with a server-URL
requirement; the documented remote CLI/MCP path is covered.

Linux, Rust `1.98.0 (88d9e12ae 2026-08-18)`, rmcp `1.8.0`, models disabled,
fresh temporary SQLite, synthetic content and loopback AnySeek protocol fixture:

- `cargo fmt --all -- --check`: passed.
- `cargo clippy --all-targets --all-features -- -D warnings`: passed.
- `cargo test --test local mcp_runs -- --nocapture`: 1 passed.
- `cargo test --test local foundation_http -- --nocapture`: 1 passed.
- `cargo test --test local retrieval_diagnostics -- --nocapture`: 2 passed.
- `git diff --check`: passed.

The new test launches two actual Origence stdio processes and verifies tool
listing, same-logical-key archive and turn readback, independent Run IDs, other
writer/admin denial, unchanged retries and changed-payload conflicts, all seven
existing report variants, explicit unknown, rejection of forged server events,
HTTP preparation success/replay/failure, source withdrawal, credential rotation
and revocation of the replacement credential on an already-open MCP connection.
Initial test failure was a fixture mistake: it revoked the old credential ID
after rotation. The corrected test revokes the returned new credential ID;
server key semantics were not changed. Final rerun passed.

These synthetic peers are not Claude Code/Codex task evidence. Claude Code is
not installed in this environment; no real host/model task was invoked. Actual
two-host/version-frozen task observations, native Windows and enterprise task
outcomes remain unaccepted. No production credentials/data, paid model calls,
migration, push, PR, Issue update, merge or deployment was performed.

### #87 publication follow-up — explicit HTTP feedback/Improve and MCP gates

Continues local implementation `3877322753ff8bd2b921f5fe1a43e6a33352b108`.
Read #87 and #89: the four Run tools do not replace explicit turn archival,
session/evidence feedback or Improve, and do not add independent verification.
[Runnable synthetic HTTP commands](https://github.com/TheLudlows/Origence/blob/377a02663b9306f1198a06cb9a332d7ec4dedcee/examples/run-host-contract.md#explicit-archive--feedback--improve-over-existing-http)
use the same logical-key session and preserve explicit opt-in for Improve.
Run feedback remains a report; helpful feedback is not verified task success.
No service API, persistence, generic DTO, CI, navigation or STATUS change.

New protocol coverage: MCP archive → HostClient HTTP feedback → readback,
idempotent feedback and changed-payload conflict, other writer/admin denial,
explicit Improve with disabled models returning unavailable and leaving no accepted
improvement. The existing 20 local synthetic-model Learning regressions cover
positive Improve HTTP acceptance, processing, exact citations, recovery and source
withdrawal. No real provider or paid model is used.

The old exact seven-tool gates were updated to the exact eleven-tool contract,
including required fields and nested context schema. Report is now explicitly an
object in the adapter schema and still decoded into the existing strict Run DTO.
The first full smoke found a second stale assumption: revoked calls defaulted to
retrieval `{query}` arguments. Valid per-Run-tool arguments now exercise the same
strict unauthenticated error assertion for every tool; no error gate was relaxed.

Final local results (Linux, declared Origence Rust 1.98.0):

- `cargo test --test local mcp_runs -- --nocapture`: 1 passed.
- `cargo test --test local local_host_api_cli_mcp_models_and_recovery -- --nocapture`: 1 passed.
- `cargo test --test local learning_loop -- --nocapture`: 20 passed (local synthetic model fixture).
- `cargo clippy --all-targets --all-features -- -D warnings`: passed.
- `cargo build --locked`, `cargo fmt --all -- --check`, `git diff --check`: passed.
- `PYTHONPATH=tools python3 -m unittest discover -s tools -p test_mcp_schema.py`: 3 passed.
- Actual stdio eleven-tool schema check with a temporary synthetic auth stub: passed.
- `python3 tools/anyseek_smoke.py --anyseek-binary /workspace/anyseek-fixture/target/debug/anyseek_server --run python3 tools/mcp_smoke.py --binary target/debug/origence`: passed host-forwarding and offline modes, all protocol negotiations, exact schemas/tool lists, sanitized errors, live revocation, EOF and reopen.

The smoke used a clean checkout of the CI-pinned real AnySeek source
`6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a`, rebuilt with Rust 1.99.1,
`--locked --no-default-features --bin anyseek_server -j 2`. Binary SHA256:
`8e9eb15edd86fb38b4a837476ed219bc6c7bc85a89d9f7460bb4c18316a57beb`.
Upstream build warnings were not changed. All databases, collections, content and
credentials were disposable synthetic fixtures. This is real service/protocol
coverage, not real Claude Code/Codex task or independent business-result evidence.

Immediately before publication, remote main remained
`293e2bf6af3b180d43c8050731047b552ac07519`; no branch-matching PR existed.
No rebase or force push is needed. User authorization now permits a normal push
and independent draft PR with Refs #87; the earlier local-only record above is
historical. Exact published HEAD and CI state are recorded in the PR/handoff.
Real two-host/version-frozen tasks and Windows remain unaccepted. No Issue update,
merge or deployment is authorized by this follow-up.

## 2026-11-17 — #89 External Run verification records (local P0 slice)

- Fetch confirmed main/base at `293e2bf6af3b180d43c8050731047b552ac07519`. Commit `5965f50848a17a6206c91110ffee8d2636efd32c` contains the implementation corresponding to the tests below. Separate branch `p0/run-verification` and worktree `/workspace/Origence-run-verification`.
- See the [run-verification contract](contracts/run-verification.md). Only the owner transcribes external conclusions. `reporter=user/test`, external verifier labels, self-reported success and prepared states do not establish certified roles or platform verification. Prefix digest, recording credential, server time, claimed verifier and time, conclusion, evidence sequences and digests, and revocation state are stored separately. Unknown versions do not default to latest. A verifier role grants no Run body access. MCP and integration-tool APIs stayed unchanged.
- Linux, Rust `1.98.0 (88d9e12ae 2026-08-18)` and Node `v24.22.1`. Used `CARGO_HOME=/workspace/.cargo RUSTUP_HOME=/workspace/.rustup CARGO_TARGET_DIR=/workspace/target-run-verification`, fresh tempdir stores, synthetic text and identities, Models::disabled and loopback AnySeek protocol fixtures. No production credentials, real tasks or paid model calls.
- `cargo test --lib run --features sqlite` passed 8 tests. Covers strict DTO rejection of forged roles, exact-prefix conflicts, failed external verdict with self-reported success, unknown and exact claimed versions, retry and conflict, revocation, pagination, same-schema reopen, denial for another admin key, and read/write/replay denial after credential revocation.
- `cargo test --test local run_verification --features sqlite` passed 2 tests. Public Service and HTTP verified prepared asset v2, self-reported success, an owner-transcribed failure and unknown actual Skill version. Subsequent Run appends preserve the verified prefix. Source revocation blocks verification reads, replay and revocation calls. Exact schema validation rejects missing tables without changing the original database bytes, migrating or backfilling.
- `npm --prefix ui test` passed 17 tests, including tsc and build. Verified external verification display, revocation, unknown versions, untrusted text not rendered as HTML, clearing stale verification after a failed refresh and subsequent recovery, and exact GET relay credential forwarding. The relay adds only the `/v1/runs/{UUID}/verifications` GET allowlist. Shared navigation, generic DTOs, CI and STATUS are unchanged.
- `cargo fmt --check` and `git diff --check` passed.
- `cargo clippy --all-targets --all-features -- -D warnings` passed. The first run found a `collapsible_if` in a new DTO. The equivalent conditions were combined as suggested and checked again at the final implementation commit.
- Manual SQL review found only single-table SELECT/COUNT/INSERT/UPDATE in the verification module, test database setup and credential revocation. No JOINs, comma FROM, cross-table subqueries or CTEs. Prefix links, sources and logical owner are rechecked in the existing authorized transaction, with the existing live authorization check before commit. No external I/O or intermediate commit.
- Pending acceptance includes Windows behavior, actual browsers and accessibility, dual-client and enterprise tasks, real model quality, and independent verifier sign-off. Current UI is read-only with refresh. Writes and revocation use separate HTTP/Service APIs. This slice does not complete #89 or provide tracing, cost measurement or production alerts. Integration and pilot owners still need to use the separate contract. Release follows confirmation of the joint contract.
- Local commits only. No push, PR, issue update, merge or deployment.

## 2026-11-17 — #89 Targeted recheck before draft publication

- Continued from local `87b284c8fa3b9c324db2aa039af69a026b2c1dd5`. After fetching again main was still `293e2bf6af3b180d43c8050731047b552ac07519`. Test and contract commit for this round: `ddca4c52b3d71b2650f0ad13ce1e613089a42858`.
- Comparing with the published Issue #87, the collection contract has been explicitly archived, with separation of prepare and verification processes. There are no changes to `src/run.rs` or the MCP integration interface. No public implementation PRs for joint operation in #87 were found, so joint acceptance is not declared. This path only corresponds to the "Run Owner Record External Verification Basis" in the PRD; no independent verification, platform verification status, or business acceptance rate is generated. Users cannot elevate themselves to verification authorities using the owner function; #89 is not closed.
- Running `cargo test --lib run --features sqlite` again: 8 passed; `cargo test --test local run_verification --features sqlite`: 2 passed. Strengthening the real Service/HTTP readback assertions: separation of prepared, self-reported success, failed transcription, `platform_verification:not_performed`, `verifier_authentication:unverified_claim`. Non-owner reviewers have no right to revoke; after source withdrawal, both verification and Run text return NotFound/Forbidden.
- `npm --prefix ui test`: 17 passed; `cargo fmt --check`, `git diff --check`, `cargo clippy --all-targets --all-features -- -D warnings` all passed.
- Chromium `156.0.8078.79`: Running `node ui/scripts/check-run-verification-browser.mjs` after `npm --prefix ui run build` passed. Real Chromium DOM, built UI, and relay were used to synthesize HTTP responses. Covering preparation/report/external conclusions showed different versions, revocation, untrusted text encoding, refresh to clear old verification content when source was unavailable, and text/verification not displayed after another Key refusal. This browser fixture does not replace the real SQLite/Service verification, nor does it represent real dual-client/production task acceptance.
- The schema difference only adds `oc_run_verifications`, continuing the precise fresh-only admission. This round passed again, with table refusal and unchanged database bytes tested. The application SQL remains single-table, while cross-table associations and authorization/review remain in the original transaction.
- It is allowed to push this branch normally and create a draft PR for main (Refs #89). No changes to the issue, no rejection, no deployment. Windows, full accessibility, real dual clients/mission tasks, and external independent verification are still not accepted.

## 2026-11-17: #88 Additional verification for Learning source (draft #94)

`a709dfe2702efcb223d7765fc9ae0b7a71a838c9` adds deterministic tests only. Another writer in the same workspace selects exact published Learning v1 over the real CLI and HTTP. Reading private supporting evidence is denied. After revoking the supporting source archive, both the candidate awaiting publication and the published package return NOT_FOUND, while cleanup remains pending. The 21 Learning regressions, existing Run CLI regressions, formatting and Clippy passed. See the [#88 follow-up record](https://github.com/TheLudlows/Origence/blob/a56246406a0688f646a45a85cc2954fb14a8d28a/docs/validation/issue-88-skill.md#learning-source-follow-up-2026-11-17-draft-pr-94). Product code stayed unchanged. Results do not establish live client or business acceptance.

## 2026-11-18 — #95 coordinated integration after #93/#94

Merged main `a56246406a0688f646a45a85cc2954fb14a8d28a` into original #95
`dfbaade8eb8848d6085cf5b9f61f986f2c8b9428` without rewriting history. Only this
validation history conflicted; both entries remain. Automatic module/UI-test
merges preserve the existing source, exact-prefix, logical-key and fresh-only
schema contracts; no implementation change was needed.
Linux Rust 1.98.0: fmt and diff checks, `cargo test --locked --lib run_verification`
(2), `cargo test --locked --test local run_verification` (2),
`cargo test --locked --test local workspace_schema_rejection` (6), and
`cargo clippy --locked --all-targets --all-features -- -D warnings` passed.
Node UI build/tests: 19 passed. All database fixtures were newly created temporary
stores, not old stores converted to the new schema. No external model or production
material was used. New exact-HEAD CI is required before merging; full pilot remains NOT_RUN.

## 2026-11-18 — #96 coordinated integration after #93–#95

Merged main `e78b6ba5f3d6fcb4730789981a092c85cdc4c12a` into original #96
`07ddb1640c652bdd82c8ba168fe86bac9563cfa9` without history rewriting. Only this
validation history conflicted; all records remain. No MCP/HTTP, storage, DTO or
CI behavior changed during resolution.
Linux Rust 1.98.0: fmt/diff checks, `cargo test --locked --test local mcp_runs::`
(1), `cargo test --locked --test local foundation_http::` (2), full-feature
all-target strict Clippy, and `cargo build --locked --bins` passed.
`PYTHONPATH=tools python3 -m unittest discover -s tools -p test_mcp_schema.py`:
3 passed. Databases and protocol/model fixtures were fresh and synthetic. These
checks do not certify real native clients or business outcomes. The new exact-HEAD
CI must pass before merge; actual final main will be independently retested.

## 2026-11-18 — #76 Routing focus and dialog name (local)

Based on main `48cfa7c643b8c077ad33c55981def51979afde05`. When switching pages, focus is placed on the new main area. Invalid addresses or versions focus on incorrect content, and the target does not enter the Tab order. Focus moves once during page replacement, and the user-selected controls are retained after subsequent requests are completed. The shared edit and extract dialogs provide accessible names based on existing titles, and the behavior when closing follows the native dialog. Interface layout, routing structure, and API remain unchanged.

- Linux, Node 24.22.1. `npm --prefix ui run check` and `npm --prefix ui test` passed, 19 items. Reusing the page DOM process asserts the association between the main area focus and the dialog title.
- Chromium 156.0.8078.79, built UI, actual Node forwarding, and synthetic loopback HTTP. Both 1024px and 320px passed keyboard page switches, repeated navigation, browser back/forward, invalid paths, focus and input retention during slow directory calls, accessible names for edit/extract dialogs, focus restoration on Escape and close button, and no whole-page overflow with a dialog open. Run `ui/scripts/check-navigation-focus-browser.cjs` separately using Node 24, Playwright 1.62.1, and Chromium. Run below from repository root with local Chromium path. Playwright is installed under a temporary directory.

  ```sh
  browser_deps=$(mktemp -d)
  npm install --prefix "$browser_deps" --ignore-scripts playwright@1.62.1
  npm --prefix ui ci --ignore-scripts
  npm --prefix ui run build
  NODE_PATH="$browser_deps/node_modules" CHROMIUM=/usr/bin/chromium \
    node ui/scripts/check-navigation-focus-browser.cjs
  ```
- `node ui/scripts/check-run-verification-browser.mjs` passed. `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets --all-features -- -D warnings`, and `git diff --check` passed.

This round of testing is limited to the aforementioned UI regression. Screen readers, physical touch screens, other browsers, the complete #76, and the actual product client tasks are still pending acceptance. Recordings and implementations are submitted locally.

## 2026-11-18 — Fixed version of #76 private Run within PDF pages

- The latest main verification is `48cfa7c643b8c077ad33c55981def51979afde05`. Independent local branch `fix/issue76-pdf-page`. The local object library did not find candidate `56989af`, which is not considered a deliverable. Refer to the repository AGENTS.md and the source/Run contract. There are no applicable `.agents/skills` in the repository and workspace.
- Linux x86_64, Rust/Cargo 1.98.0, Node 24.22.1, Chromium 156.0.8078.79. Testing uses only synthesized PDFs, new temporary SQLite, dynamic loopback ports, and AnySeek protocol fixtures. The model is disabled. Testing of Codex/Claude Code product clients is suspended.
- `cargo test --locked --offline --test local run_pdf_source`: 1 passed. Verified page 2 of v1 using authorized origin and published fragment hashes. Still returns v1 origin bytes after v2 publication; returns page numbers and no spans when the same text is repeated. The origin can still be authorized to open. Rejection is applied according to the contract for duplicate acquisitions across Key, reader, unrelated evidence ID, requesting specified version, and source withdrawal. Overlapping public Services, upload/publish/search pipelines, and actual HTTP requests are also considered.
- `cargo test --locked --offline --lib pdf_page_span`: 1 passed. Overlapping UTF-8 multi-byte boundaries, fragment hashes, unknown parsers, duplicate matches, and pure grid pages without highlights. Non-ASCII fixtures without declared character encoding were not declared in the first round. The fixture with WinAnsi encoding was corrected and passed again. Existing `cargo test --locked --offline --no-default-features --test core pdf_`: 9 passed, including multilingual, pagination, corruption, operator truncation, file/page/total text limits, and rejection of partial publications.
- `npm --prefix ui test` passed 19 tests. Then `node ui/scripts/check-run-pdf-browser.mjs` passed from the repository root. Actual Chromium and the built UI/relay used synthetic HTTP responses to check the v1 in-page text mark, original bytes, actual new-tab Blob URLs for pages 2 and 3, fallback without highlighting and denial of a new open after revocation. No fallback to the latest asset version or raw file URL. The initial browser behavior assertions passed before a profile-directory cleanup race. Normal browser shutdown with cleanup retry made the complete run pass. `node ui/scripts/check-run-verification-browser.mjs` passed the existing Run verification browser regression.
- `cargo fmt --all -- --check`, `cargo clippy --locked --offline --all-targets --all-features -- -D warnings`, and `git diff --check` passed. Reused existing single-table queries without new SQL, dependencies, permissions, schema or migrations. New responses after revocation require fresh authorization and source checks. Already-open files follow existing download semantics.
- Highlights appear in verified text extracted from the relevant page, while the browser opens the original on that page. Coordinate overlays and OCR were not added. Browser behavior and live HTTP backend behavior were checked separately. Windows and complete #76 acceptance did not run. This slice was committed locally on a separate branch with no push or PR.

### #76 Combined PDF verification with the real service and Chromium

After synchronizing main `8cdf88f709d708b75689768e6caada45fde56155`, reverified at `47b73234de9d57bb3b996b1a244421a06276e4f2`. Rust, Cargo, test tools and CI are identical to the original PDF commit `a95b931642372211575f7a11c57668208ffe43c1`. Rebuilt the UI to include #98's page changes on main. This follow-up affects only the verification docs.

Live AnySeek was built with Rust 1.99.1 from the CI-pinned source `6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a`. AnySeek binary SHA256 `ef581925d9afa44ce7be3694144ef010354925304e63ca737fc7b33d1687cc3a` and Origence Rust 1.98.0 test binary SHA256 `e05e5f930d94bd003fa337d0ba8fe01c24375f504d8e61810496ce6eaf678f52` both matched before and after the run. Node 24.22.1, Chromium 156.0.8078.79, dynamic loopback ports and temporary synthetic data, with models disabled.

- The same Run `a1d2cca4-f58b-4bac-a378-cf036fa218db` pinned a v1 citation with real AnySeek, then published v2. Following normal workspace sign-in, the built UI used the relay and real authorized HTTP API to read v1 page 2. Highlighted extracted text was `NeedleUnique historical fixed PDF page`. The original file opened in the native viewer at page 2/2 with SHA256 `0604486708bf7f3959dcdd53b5af8d4817b32cd1b738beb06d9fb8461bc69fc7`, matching v1 bytes. No pixel overlay was added to the original PDF page.
- Duplicate snippets fell back to page 1 and the authorized original without highlighting. The existing rules rejected publication of a raster-only PDF, with authorized download still supported. A missing evidence ID returned 404, reader access to the original returned 403, and another admin reading the private Run or source got 404.
- After v1 revocation the browser still showed the old button. Clicking again returned a real 404 and removed the button and highlight. v2 remained current. Retained original-file hashes, a native viewer screenshot and HTTP statuses.
- Local formatting, Clippy, 1 PDF unit test, 1 Service/HTTP case, 9 no-default PDF core tests, and 19 UI tests passed. The synthetic Chromium regression and combined live service check above both passed.

## 2026-11-18 — #76 Run creation counts and trends (local)

Based on main `3c66b5b06fbf40cc22641b373f892da1b617aff0`. Overview counts creation for the current logical key using one server cutoff and one authorized read snapshot. Half-open rolling UTC windows return 24 one-hour buckets or 7 buckets of 24 hours, with 0 for empty buckets. The Run catalog still pages by UUID. Duplicate creation requests and evidence revocations do not change creation counts, and creation does not establish business outcomes.

SQLite adds one tenant/workspace/owner/created_at covering index. The existing exact schema admission rejects older directories without the index before writing. It does not add indexes or migrate them. The actual EXPLAIN in tests was `SEARCH oc_runs USING COVERING INDEX oc_runs_owner_created_at (tenant_id=? AND workspace_id=? AND owner_key_id=? AND created_at>? AND created_at<?)`. Each bucket runs one single-table scalar count, for at most 24 nonoverlapping range queries, without reading Run or event bodies.

- Linux / Rust 1.98.0. `cargo test --locked --no-fail-fast` passed 450 tests, excluding 8 engine-specific tests ignored by default. Reran `cargo test --locked --test local run_creation_ -- --nocapture` for query plans, fixed-time bucket boundaries and sums, idempotency, scope and logical-key isolation, read permissions, rotation, invalid window and range parameters, counts beyond the first page and empty counts. Existing Run verification and evidence revocation tests separately confirm that detail access is denied while the Run still appears in the catalog and creation counts.
- `cargo fmt --all -- --check` and `cargo clippy --locked --all-targets -- -D warnings` passed on full default and all-feature configurations, authority-only and core-only. In authority-only, `cargo test --locked --no-default-features --features sqlite --test local missing_run_creation_index_is_rejected_without_repair` verified old file bytes were preserved.
- Node 24.22.1. `npm --prefix ui run check` and `npm --prefix ui test` passed 19 tests covering both windows, independent listing, errors and retry. Existing Chromium route focus regressions passed.
- Chromium 156.0.8078.79 with actual Node relay, Origence/SQLite, and pinned AnySeek `6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a`. Both windows correctly showed 30 Runs from temporary synthetic data while the directory first page had 25. Another administrator and reader both showed 0. Empty buckets, sums, UTC boundaries, and 320px layout passed. Browser runner uses `tools/anyseek_smoke.py` for an isolated engine.

Business success, end-to-end P95, tokens and costs remained uncollected. This slice provides no alerts, production capacity acceptance, Windows execution evidence or actual client verification. Local commits only.

Before draft publication, verified schema rejection both ways. Built Origence from baseline `3c66b5b` and indexed `a43c270`, created one temporary database in each with `--offline workspace-create`, then ran the same open operation from the other binary. The new version rejected the store without the index, and the old one rejected the store with the new index. Both opens returned incompatible schema and kept the SQLite bytes unchanged. Implementation and tests stayed identical to `a43c270`. Draft preparation only added compatibility boundaries to the docs.

## 2026-11-18 — #76 Keyboard navigation for asset detail tabs (local)

Based on `origin/main` at `3c66b5b`. Arrow keys and Home/End move tab focus. Enter, Space or clicking activates the tab. Tab leaves the group for the current panel, and subsequent Tab navigation reaches version comparison. Readers can view body text and still compare versions. Original sources are fetched only on activation. Leaving the source tab or asset route cancels pending source requests. The comparison has its own region, showing only the latest request. Existing APIs and role boundaries are retained.

- Linux, Node 24.22.1. `npm --prefix ui run check` and `npm --prefix ui test` (19 tests) passed.
- Headless Chromium 156.0.8078.79, Playwright 1.62.1, the built UI, and the actual Node relay used a synthetic loopback HTTP fixture. All 16 combinations passed at 1024/736/375/320 px, light and dark, writer and reader. Verified Tab and Shift+Tab, wrapping with left and right arrow keys, focus outline, activation by keyboard and click, the tab/panel relationship in the accessibility tree, and no horizontal overflow. Readers sent 0 requests for original files. Delayed original and historical-version responses confirmed cancellation when returning to the body, comparing again quickly or switching to another pinned version. Interleaved original and comparison responses rendered independently, and the comparison preserved pinned versions, additions and deletions.
- #98 route and dialog browser regressions at 1024/320 px, the existing run verification script and PDF source script all passed.
- Rust 1.98.0 `cargo fmt --all -- --check`, `cargo clippy --locked --offline --all-targets --all-features -- -D warnings` and `git diff --check` passed.

Rerun from the repository root. Install Playwright in a temporary directory and adjust the Chromium path for the host.

```sh
browser_deps=$(mktemp -d)
npm install --prefix "$browser_deps" --cache "$browser_deps/npm-cache" --ignore-scripts playwright@1.62.1
npm --prefix ui ci --cache "$browser_deps/npm-cache" --ignore-scripts
npm --prefix ui run check
npm --prefix ui test
NODE_PATH="$browser_deps/node_modules" CHROMIUM=/usr/bin/chromium \
  node ui/scripts/check-asset-tabs-browser.cjs
```

Browser evidence covers keyboard, mouse and Chromium's accessibility tree. Screen readers, physical touchscreens, real business accounts and Codex/Claude Code product-client tasks were not used. #76 stays open.

### Recheck before merge

Synchronized main `63bdcdf4691c9ba761e4581b4aa62e94c89e94f1` with #100 and retained both verification entries above. Existing asset page and script changes stayed the same. Reran UI type checks, 19 tests, 16 Chromium asset-tab checks, #98 at two widths, and the existing Run verification and PDF source browser scripts. All passed. Rust 1.98.0 formatting, offline all-targets/all-features Clippy (warnings denied) and diff checks passed.

## 2026-11-18 — #76 Asset version comparison status and text contrast (local)

Based on `origin/main` at `6dcd03336c1d0605032a9083e9a4a2a02a972f1c`. Version comparison has a persistent `role=status`, `aria-atomic=true` node mounted in advance. Loading and completion notices share the same polite status region. Diff text displays separately. When the current request fails, loading text clears and an error appears in the results. Replacing the request or leaving details cancels it. Stale successes and errors never update the status or diff.

Chromium 156.0.8078.79 composites foreground and background using calculated styles and computes contrast from sRGB relative luminance. Thresholds use unrounded values. In light mode the only color changes are the three detail elements below, with foreground moving from `#137f6d` to `#106f60`. Dark values, theme colors and background definitions stay at baseline.

| Element | Light background | Light before | Light after | Dark |
| --- | --- | ---: | ---: | ---: |
| Selected body / original-source tab | `#f1f5f6` | 4.4656:1 | 5.5219:1 | 7.0595:1 |
| Added diff text | `#eef6f5` | 4.4666:1 | 5.5232:1 | 7.2363:1 |
| Positive version status badge | `#eaf3f2` | 4.3417:1 | 5.3687:1 | 6.9543:1 |

Light theme loading, completion, and difference summary reach 4.7429:1, and error/delete text reach 5.0615:1. Node 24.22.1 and Playwright 1.62.1 reran the same synthetic loopback fixture with the command above. All 16 combinations passed. The status node exists before request. Loading and completion share one Chromium AX node, with completion separate from differences. Tested delayed 503 and retry, same-version repeats, stale responses after switching versions, and comparison button focus. Writer tab keyboard navigation and original-text request behavior passed. Reader made 0 original-text requests.

UI type checking, 19 tests, #98's two widths, Run verification and PDF source browser regressions, Rust 1.98.0 formatting and offline all-targets/all-features Clippy passed. Chromium covers accessibility semantics and focus. Actual screen-reader announcements require a screen reader that can be observed, and no physical touchscreen was authorized for the test. Both remain pending. #76 stays open.

## 2026-11-18 · Data foundation documentation alignment

Used main `4160fd5` to cross-check product docs, public APIs and implementation for memory, knowledge, Skill and Trace. Changes cover documentation and the Cargo package description.

- Windows / Rust 1.98.0 `cargo +1.98.0 fmt --all -- --check` and `cargo +1.98.0 clippy --locked --offline --all-targets --all-features -- -D warnings` passed.
- `cargo +1.98.0 test --locked --offline --no-fail-fast --target-dir target/doc-positioning-check --quiet` passed, with 449 passed, 0 failed and 8 tests requiring an isolated real AnySeek ignored by default. The first attempt used the default build directory, where a running `origence.exe` locked the target file and caused Windows error 5. The rerun passed in a separate build directory.
- Checked 125 local links and their anchor targets across 12 active Markdown files. No repository link referenced a removed anchor. `git diff --check` passed.

This round covers documentation consistency and the Rust default suite. Actual dual-client, two-scenario pilot and independent sign-off remain tracked in [#91](https://github.com/TheLudlows/Origence/issues/91).

## 2026-11-18 · Remove the AML protocol adapter

Based on `4160fd5`, removed the protocol module, HTTP routes, startup switches, and UUIDv5 and `sha1_smol` used only for protocol-derived IDs. Message batches, owning workspace and original-source locations still use generic interfaces. SQLite's existing full schema validation rejects extra objects. Reviewed the executed single-table catalog queries and test DDL/DML. No association queries were added. Existing-store rejection tests cover both check and reopen and compare bytes before and after rejection.

- Windows / Rust 1.98.0 `cargo +1.98.0 fmt --all -- --check` and `cargo +1.98.0 clippy --locked --offline --all-targets --all-features -- -D warnings` passed.
- `cargo +1.98.0 test --locked --offline --no-fail-fast --target-dir target/doc-positioning-check --quiet` passed 448 tests, with 8 live AnySeek tests ignored by default.
- `cargo +1.98.0 test --locked --offline --no-default-features --target-dir target/doc-positioning-check --quiet` passed 90 tests, with 5 ignored by default.
- `cargo +1.98.0 test --locked --offline --no-default-features --features sqlite --test local --target-dir target/doc-positioning-check --quiet workspace_schema_rejection` passed 6 tests.
- In a fresh temporary directory, ran `tools/anyseek_smoke.py --test-executable` against pinned AnySeek `6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a`. All 8 live engine checks passed. The real HTTP host verified old routes return 404, the CLI rejects old switches, and normal publication and full-text search pass.
- `docker compose --env-file .env.example config --quiet` passed. The machine had only Docker Desktop's WSL distribution. A Linux Docker engine was unavailable and Linux tests were not run in this check. Existing CI still covers Linux and Windows.

## 2026-11-18 · CI deduplication

Preserved all four jobs and existing test, Clippy and live-engine commands. `fast-check` owns the shared format check. Windows CI skips duplicate formatting, while local Windows `Validate` still checks formatting by default. `linux-native` reuses the host built by default-feature integration tests and checks that it is executable before smoke tests.

- Windows / Rust 1.98.0 `cargo +1.98.0 fmt --all -- --check` passed.
- In fresh `target/ci-binary-check` set `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0` and `CARGO_INCREMENTAL=0`, then ran `cargo +1.98.0 test --locked --offline -j 2 --no-fail-fast --quiet`. 448 tests passed and 8 live AnySeek tests stayed ignored by default. There was no separate `cargo build`. `serve --help` verified the integration-test `debug/origence.exe`.
- Local Windows PowerShell 5.1 `powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File tools/build.ps1 -Action Validate -Jobs 1 -SkipFormatCheck` passed. Clippy passed. 448 default tests passed and 8 stayed ignored. Workflow Linux and GitHub runner evidence remained pending CI.

## 2026-11-18 — #76 Run creation trend retry focus (local)

Baseline `origin/main` was `e024b78eb2ecbf1aa1851783c89be8238ca819a1` with #98–102. Before the fix, at 1024 px in real Chromium, Tab moved from “Statistics range” to Retry after the first 503. Enter removed the button immediately and focus fell to `body`. After a second 503 another button appeared and focus remained at `body`. Refocusing it and pressing Space on a successful retry still moved focus to `body`.

After the fix, the initial failure still shows an error and retry button. While the request is pending the same button keeps focus and its visible outline. `aria-disabled` indicates that retry cannot be triggered again yet. Failure reenables the button. Success hides it and moves focus to “Statistics range” in the same region only if that button still held focus. Focus moved away with Shift+Tab remains where the user left it.

- Linux, Node 24.22.1, Playwright 1.62.1, and Chromium 156.0.8078.79. `ui/scripts/check-navigation-focus-browser.cjs` passed at 1024/320 px. The built UI and Node relay used a synthetic loopback HTTP fixture. It controlled response order and checked the initial failure, keyboard retry, repeated input while waiting, a second failure, two focus paths on success, and the existing #98 route and dialog focus behavior. All 16 asset-tab browser regressions passed.
- `npm --prefix ui run check`, `npm --prefix ui test` (19 tests), `git diff --check`, and Rust 1.98.0 `cargo fmt --all -- --check` and `cargo clippy --locked --offline --all-targets --all-features -- -D warnings` passed.

Rerun from the repository root with the UI build and Playwright installation steps above.

```sh
NODE_PATH="$browser_deps/node_modules" CHROMIUM=/usr/bin/chromium \
  node ui/scripts/check-navigation-focus-browser.cjs
```

### Actual screen-reader and physical touchscreen acceptance pending

Start the same fixture in manual mode from the repository root. Use the printed local address and synthetic key `synthetic-key`. The service listens only on loopback. Restart the fixture before each acceptance run. HTTP checks confirmed five manual-mode responses in order, 503, 503, 200, 503, 200, each delayed about 1.2 seconds.

```sh
npm --prefix ui run build
ORIGENCE_FIXTURE_PORT=43176 node ui/scripts/check-navigation-focus-browser.cjs --serve
```

1. Connect to the fixture in a screen-reader session that can record actual announcements. Record the initial failure announcement, then Tab to “Retry creation counts” and press Enter. Record loading, repeated failure and button focus. Retry with Space, record the success announcement and confirm focus moves to “Statistics range”. Then switch to “Last 7 days” and move focus away before the next retry completes. Confirm focus stays there after success. Record the device, screen reader, browser version and actual announcements.
2. On an authorized physical touchscreen that can reach the fixture through the existing local connection, rerun failure, retry, repeated failure and recovery. Use actual taps and verify readable status during the wait, no duplicate action on repeated taps, reachable results after recovery, and working scrolling. Record the device, browser, viewport and gesture results.

This round did not run screen-reader software or a physical touchscreen. The formal pilot, live models and product-client Codex/Claude Code tests remained paused. #76 stayed open.

## 2026-11-18 — #76 Run detail collection declarations (local)

Based on `origin/main` at `e024b78eb2ecbf1aa1851783c89be8238ca819a1`. The baseline showed `coverage` only in the selected event's raw JSON. Run details now use structured events from existing Trace pages to display sequence, component, declared status and reporting source in evidence order. Later reports for the same component preserve prior gaps. Declarations are unverified and overall Run coverage remains unknown. If more events exist, the view explicitly limits its claims to loaded events. When a successful read contains no declaration, the view says “No declaration in the loaded events. Coverage unknown.”

Existing routes, authorization, and raw event details are retained. Read failures such as 403 clear old declarations and show the original error. Retry fetches the first event page. Switching Runs and 401 logout clear private views using the existing route and credential lifecycles.

- Linux, Node 24.22.1, `npm --prefix ui run check` and `npm --prefix ui test` (20 tests) passed. Synthetic HTTP regressions cover ordering of repeated components, four declaration states, escaping untrusted text, pagination scope, invalidation and retry after 403, clearing old content while waiting for another Run, and clearing private views on 401.
- Chromium 156.0.8078.79 and Playwright 1.62.1 used the built UI, actual Node relay and isolated loopback fixture. At 1024 and 320 px the browser checked sign-in, pagination, 403, retry, switching Runs and 401 logout. #98 route focus and 16 asset-tab regressions passed. The old Run verification CDP script occasionally produced `ERR_ABORTED`, also reproducible on main with the original script. The separate Playwright check below verified declaration behavior.
- Rust 1.98.0 `cargo fmt --all -- --check`, `cargo clippy --locked --offline --all-targets --all-features -- -D warnings`, and `git diff --check` all passed.

Rerun from the repository root using the UI build and Playwright installation steps above.

```sh
NODE_PATH="$browser_deps/node_modules" CHROMIUM=/usr/bin/chromium \
  node ui/scripts/check-run-coverage-browser.cjs
```

This round used synthetic data for Chromium and DOM verification. Actual screen-reader and physical touchscreen checks remain pending. Live clients, models and the formal pilot remained paused. #76 stayed open.

### #76 Selected event and pinned Run prefix digest (Chromium)

Based on main `56682df8613f8cd19c91ef2f7751eee931600f14`. On baseline, reading the pinned prefix of event 1 then switching to event 2 could show event 1's late digest in event 2's details. The fix binds each request to the selected event and cancels it when selection changes. Responses must match Run ID, event sequence and SHA-256 digest format. Reread clears the old result. Authorization denials or mismatches never leave the old digest visible. Server ownership, permission checks, the pinned-prefix digest algorithm and interpretation of client reports are unchanged.

- Extended the existing Run Chromium script. The actual UI and proxy accessed a synthetic loopback HTTP fixture. The baseline reproduced late attribution to the wrong event. Both 1024/320 px passed on Chromium 153.0.8010.0 after the fix. Coverage included late success and 403 for an old selection, clearing old values while rereading, active 403, incorrect response sequence, retained button focus, deduplication and successful retry.
- Node 24.22.3 type checks and 21 UI tests, existing pinned-version PDF Chromium checks, and `git diff --check` passed. Live Agent clients, screen-reader speech, physical touch, models and the pilot were not run.

### #76 Run event pagination and recovery of external verification

Based on main `2fcde29eabdf5a5ed67c56ad5fd7a5d0baf31501`. On baseline, loading page three reset the selection from page two to event 1. Authorized retry after 403 did not restore external verification reads. The fix appends events without reconstructing the selected detail view and preserves the pinned prefix and focus. The final page moves focus to new events only if focus is still on “Load more events”. Pagination failures clear old evidence and cancel in-flight verification. An authorized retry fetches page one again. Server permissions, digest rules and the evidence scope of external verification are unchanged.

- Node 24.22.3 `npm test` (21 tests) and Chromium 153.0.8010.0 `ui/scripts/check-run-coverage-browser.cjs` (1024/320 px) passed. The same new regression reproduced both baseline failures, missing verification after retry and selection reset on page three.
- Fixtures checked clearing after 403, cancellation of old verification requests so a late 401 cannot log out the retried session, logout on a current 401, and preserving focus and the pinned prefix. All cases were synthetic. Live clients, screen readers, touchscreens and the pilot were not run.

## 2026-11-19 — #76 Main navigation keyboard regressions at intermediate widths

Based on `origin/main` at `5c3a423f013fec0141fb8278612fa305e3805612`. Historical layout checks and asset tabs already had evidence at 736/375 px. The reproducible main navigation and focus script previously covered 1024/320 px. Added four cases for 736/375 px in light and dark themes to the existing script.

- From “Run Overview”, navigate in both directions with Shift+Tab and Tab through all five navigation entries and adjacent logout/theme controls. Check focus order, `focus-visible`, outlines, and controls staying in the viewport. Press Enter on “Context Workbench”. Verify focus moves to the main region, only one `aria-current` remains, and the next Tab enters “Task and query”.
- Measure real elements on the overview and workbench. At 736 px the main navigation is beside the workspace. At 375 px it is above the workspace. Neither page has whole-page horizontal overflow.
- Linux and Node 24.22.1, with Playwright 1.62.1 driving actual headless Chromium 156.0.8078.79. The built UI and Node relay used a synthetic loopback HTTP fixture. The four new cases passed twice consecutively. Original 1024/320 px route, dialog and overview retry focus regressions passed in the same run.
- UI type checks, 20 UI tests, Rust 1.98.0 formatting, strict all-targets/all-features Clippy and `git diff --check` passed. All four [mainline CI jobs](https://github.com/TheLudlows/Origence/actions/runs/44441569348) passed for the baseline. Run the Chromium script separately with the command below.

Rerun from the repository root using the UI build and Playwright installation steps above.

```sh
NODE_PATH="$browser_deps/node_modules" CHROMIUM=/usr/bin/chromium \
  node ui/scripts/check-navigation-focus-browser.cjs
```

This round verified keyboard interaction and browser layout. Screen-reader software and physical touchscreens still need acceptance. Live clients, models and the formal pilot were not run. #76 remains open.

During #110 review, strengthened two rendering assertions. At each width, compare the workbench's computed background in both color schemes, and check at every keyboard focus that the outline width is above zero and the outline lies within the viewport. The delayed knowledge catalog fixture keeps the 4-second request deadline and fails explicitly if the request is absent. The old script passed when temporarily forced to light mode and stripped of the focus outline. The new script detects both regressions and a missing knowledge catalog request. All four actual Chromium scenarios without injection, and the original 1024/320 px regressions, passed in two consecutive runs. UI type checks and 20 UI tests passed.

GitHub CI's `node-ui` job runs `npm test`, which builds the UI and runs Node tests. The Chromium focus script runs separately locally using the command above. The `node-ui` results cover only the build and Node tests it ran.

## 2026-11-19 — #76 Pinned context knowledge versions and source byte verification

Based on main `1c5e00297b5074a420acfcf70a84db103ab38a86`. In baseline Chromium, context workbench links could open specific asset versions, but the original text of ordinary Text/Markdown knowledge evidence could not be highlighted. Verification uses existing HTTP permissions for source events and original files. Highlighting requires a `source-ranges-v1` UTF-8 byte slice that matches the evidence text. If a range splits a character or the quotation differs, the UI shows a notice. Asset links continue to read the version in the reference.

- Linux, Node 24.22.1, Playwright 1.62.1 and headless Chromium 156.0.8078.79. The built UI used its Node relay against a loopback synthetic HTTP fixture. Main timed out waiting for inline source highlighting. After the fix, both runs passed. Tests opened v1 while v2 was current, and checked nonzero byte ranges for inline and uploaded sources, Chinese characters, emoji, combining characters, UTF-8 BOM, both cases that must decline highlighting, and that a reader did not request the original source.
- UI type checks, 20 UI tests, strict all-targets/all-features Clippy and Rust formatting passed. Existing synthetic Chromium regressions for asset tabs and private Run PDFs passed. This knowledge source verification covers Text/Markdown. See the original Run verification record for in-page PDF locations.
- The same Chromium release, built Node UI, same source built with Rust 1.98.0, and CI-pinned AnySeek `6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a` (Rust 1.99.1) also passed together. Inline Text and uploaded Markdown each used fresh SQLite/AnySeek data, a temporary workspace and a synthetic document. After the browser previewed v1, v2 was published through the actual API. The v1 evidence came from actual `/v1/context`, with a nonzero range beginning at byte 2400. Highlighting exactly matched Chinese characters, emoji and combining characters. The evidence link opened v1 and the body omitted v2 content. HTTP was not intercepted. The role and invalid-range assertions come from the synthetic HTTP regression above.

To rerun browser verification, use the UI build and Playwright installation steps above from the repository root.

```sh
NODE_PATH="$browser_deps/node_modules" CHROMIUM=/usr/bin/chromium \
  node ui/scripts/check-context-knowledge-browser.cjs
```

Screen-reader software and physical touchscreens were not tested. Live product clients, models and the formal pilot remained paused.

### #76 Original citation verification status and focus (Chromium)

Based on main `2ad69260522676ecf70f9cd86fc3e3e47d453c8a`. For text source verification, fetch, location, unavailable highlight and failure states enter a short status region mounted in advance. The original document and location details remain ordinary page content. Refetch clears the previous result. Stale responses cannot replace the current result. Focus stays on the verify button.

- Chromium 153.0.8010.0 used the built UI, same-origin relay and loopback synthetic sources. The extended context knowledge script could not find the pre-activation status region on baseline and passed after the fix. The Chromium AX tree confirmed the `status` node, `polite` and `atomic` attributes, updates to the same node after activation, retry after 403, and focus. A new authorization denial during download clears the old source preview. Both unverifiable UTF-8 cases remain unhighlighted, and the reader does not request the original file.
- Node 24.22.3 type checks and 21 tests passed. Built-browser regressions for asset detail tabs, contrast and private Run PDFs passed. Pinned-version handling, permissions and in-page PDF verification contracts were unchanged.
- This captures browser accessibility tree evidence. It does not establish screen-reader behavior or audio announcements. The cloud environment had no Orca or speech dispatcher, and it could not open the local D-Bus socket. Physical touchscreen and actual screen-reader checks remain pending.

## 2026-11-19 — #76 Refresh and retry ingestion jobs (local)

Based on main `df330cf`. Manual refresh cancels a previous pending status request. Stale responses cannot update the page or decide when polling stops. Explicit retry after a failure resumes polling for the same job. Repeated clicks during an in-flight operation do not send another retry. The server determines the current version. Closing the dialog leaves the background job running.

- With Node 24.22.3, `npm --prefix ui run check`, `npm --prefix ui test` (21 tests), and `git diff --check` passed.
- With Chromium 153.0.8010.0, build and run `CHROMIUM=<浏览器路径> node ui/scripts/check-knowledge-job-browser.cjs` (requires Playwright). The actual UI relay connects to a loopback HTTP fixture. A failure still shows v1. After retry, automatic polling shows publication complete and opens v2. A deliberately delayed old processing request is canceled and does not overwrite completion. Escape returns focus to the trigger, and forward/backward navigation does not reopen the old dialog. Both baseline regressions failed on unpatched main.

These local synthetic HTTP/browser results are separate from the actual service checks above. Production, live clients, physical touchscreen and screen-reader acceptance remain outside their scope. Server APIs, storage, permissions and deployment remained unchanged.

## 2026-11-19 — #76 Traceable input tokens for the context query embedding

Based on main `df330cfdf389eaefec463d745e0aeca779eaf4fe`. The existing context preparation retrieval diagnostics record provider-reported query embedding input tokens and the configuration digest. No model calls, tables or pricing logic were added. The UI shows only a single preparation event. Successful replay preserves the original receipt and pinned prefix. Standalone preview does not write to the Run.

- Rust 1.98.0 passed 3 retrieval diagnostics integration tests, 2 diagnostic unit tests, formatting and strict all-targets/all-features Clippy. A loopback model protocol fixture and real local SQLite verify attribution and spoofing protection, one shared call, replay with no request, correct attribution of rejection or failure, previews with no Run, explicit 0, omitted or invalid counts, and serialization of old evidence.
- Node 24.22.3 type checks and 20 UI tests passed. DOM assertions preserve explicit 0 in server events, leave absent or null counts unknown, and do not display client reports as model server receipts. Existing Run capture and navigation regressions passed in Chromium 153.0.8010.0 against the built UI and loopback fixtures, at widths of 1024/320px and navigation widths of 736/375px.
- Live models and product clients were not run. End-to-end or Agent token counts, costs, business success rates, end-to-end P95, alerts and the formal pilot were not assessed. These counts do not calculate charges or populate overview metrics.

## 2026-11-22 — #76 Pinned-version links for archived client citations

Based on main `66a1720624af64ff939a958a7e893cbcaee09a94`. Client-reported non-PDF citations from `context_reported` were previously shown as JSON only. An archived reference returned by Run reads now opens the pinned version. Unarchived client claims do not create links. Access is rechecked by the existing asset read endpoint, with no fallback to the current version and no added raw source entry point. The “client-reported, not independently verified” label and PDF verification behavior are preserved.

With Node 24.22.3, the new DOM regression failed on unpatched code because the pinned link was absent. After the fix `npm --prefix ui run check`, `npm --prefix ui test` (22 tests) and `git diff --check` passed. Fixtures open v1 when v2 is current, omit a link when the reference is unarchived, and after revocation deny v1 without displaying either body. The run used synthetic HTTP and DOM checks. It did not involve live clients, models, a formal pilot or production deployment.

## 2026-11-23 — #91 Context replay for public reimbursement samples

Based on main `41cb852b468d1eba2574f27e6f355687043c9a70`, using a fresh local Origence database and pinned AnySeek `6a46fc791c9c425e0f94fea3d04be4c1fb84dc3a`. Before the fix, initial preparation succeeded and repeated replay of the same event ID reproduced HTTP 503. Decoding original snapshot bytes read search score `1.9766286611557007` as `1.976628661155701`, changing the serialization digest. Enable round-trip float parsing in `serde_json` and verify with the existing digest rules. The new regression covers snapshot serialization and parsing of this score.

- The public seed generated 16 cases and 32 observation rows. The 8 reimbursement prompts are separate from the policies and answers.
- The real AnySeek/HTTP/MCP paths published 16 versions of 8 policies. For every case, retrieval found v2, exact v1/v2 could be read, Run citations and identical request replay matched, and another logical key was denied access to the Run. v2 remained readable after v1 revocation. After revoking v2, the version and original preparation receipt were both inaccessible.
- With Rust 1.98.0, 231 library tests and formatting passed. The repository's live AnySeek HTTP/MCP smoke and restart checks passed. With Python 3.12.14, 58 pilot tests and 42 evaluation tests passed. The public P6 evidence index check returned `INDEX_LINKAGE_ONLY`.

This was a public synthetic engineering preflight. No live clients or models were called, and the formal pilot and independent sign-off remain `NOT_RUN`.

## 2026-11-23 — Origence MCP plugin installation and retrieval

Based on main `8226b4c1492c2a8f480977f10fbddc7379aaca18`. The real Claude Code
**2.1.330** and Codex CLI **0.171.0** installed from a local marketplace on Linux.
Codex CLI **0.167.0-alpha.4** also passed. Origence was built with Rust 1.98.0 and
published a synthetic item with embedded AnySeek before issuing a `reader` key.

- Claude Code used `claude plugin install origence --marketplace <REPO>`.
  Codex used `codex plugin marketplace add <REPO>` and
  `codex plugin add origence@origence-tools`. Both used fresh projects and
  isolated settings. The binary directory contained spaces and the host used a
  dynamic loopback port.
- Both called `context_session`, `context_search`, and `context_get`. The session
  matched the reader key's binding and `/v1/whoami` confirmed the workspace.
  Search found published v1 and the exact hit ID and version returned the expected
  content. Codex used its real app-server and Claude Code used a synthetic local
  Messages response to drive its real tool calls. Uninstall passed for both.
- The packages contain no Hook definitions and the private Run list stayed empty.
  A missing executable was detected by PATH lookup. Direct MCP launch diagnostics
  distinguished missing and invalid keys and an unreachable API. The fixture
  checked that output did not contain the test keys.
- `cargo build --locked --offline --bin origence`, formatting, strict
  all-targets/all-features Clippy, and `git diff --check` passed.

For a native Windows rerun, install the CLI executables and run from PowerShell:

```powershell
cargo build --locked --bin origence
python tools/plugin_smoke.py --binary .\target\debug\origence.exe --claude (Get-Command claude.exe).Source --codex (Get-Command codex.exe).Source
```

Native Windows execution is pending. The available executor ran Linux; remote
marketplace fetching, desktop GUI, real model providers, and the formal pilot
were outside this validation.

## 2026-11-23 — Separate embedding and extraction model configuration

Based on main `9cc1e929bc0c657f8b9e7408461eda25374ac2e6`. Each model route can
use its own URL and API key. Models on the shared URL retain legacy configuration
behavior. Dedicated URLs receive only their own keys. The embedding profile
still uses the original embedding URL, model name, and dimension. The extraction
job fingerprint uses the selected extraction endpoint.

- Linux with Rust 1.98.0 passed all-features `cargo check`, formatting, strict
  all-targets/all-features Clippy, and `git diff --check`. The 4 `models::tests`
  passed against two loopback HTTP fixtures. They verify request routing and
  credentials, preserve the legacy profile, and preserve the embedding profile
  when only the extraction URL changes.
- All 8 `semantic_capture::` tests, 21 `learning_loop::` tests, and
  `local_host_api_cli_mcp_models_and_recovery` passed. The last test injected
  invalid dedicated URLs and synthetic keys into the parent environment and
  verified that the child used the fixture's legacy settings.
- Docker Compose v2.40.3 `config` confirmed that the fixture `.env` passes both
  URLs and keys to the host service. Model calls used synthetic loopback fixtures.
  Live providers and container deployment were outside this validation.

## 2026-11-28 — Removal of obsolete Workspace Key endpoints (local)

Main base `d8dd128f2dcc5a7551f439a464318ff1ae40d270`, implementation commit
`ab99049f3c8de4ad303f9f15a91a293f25dbd981`. Linux x86_64 with Rust 1.98.0, fresh databases, and synthetic data.

- `cargo test --locked --offline --no-fail-fast -j 3` passed 468 tests with 11 ignored. The old `/admin/keys`
  endpoints return 404. After administrator rotation, HTTP and MCP reject the old Key, and the new Key retains
  the logical ownership of sessions and Runs.
- Strict all-targets Clippy passed for all features and for SQLite only. Formatting and `git diff --check` passed.
  The SQLite-only archive isolation and rotation unit test passed.
- `npm --prefix ui run check` and all 33 UI tests passed. Chromium against the local service verified workspace
  creation, Key rotation, administrator review, historical version restoration, original citations, and source withdrawal.
- `tools/mcp_smoke.py --local` passed. `tools/private_archive_smoke.py` passed with embedded and standalone AnySeek,
  covering credential isolation, body integrity, replay, recovery, and restore. The Python suite passed 11 tests with 5 skipped.

SQLite and permission checks still recognize the old roles. Windows, vendor clients, and live models were outside this validation.

Before opening the PR, rebased onto main `4f69478b0cb68211adef40920f7926641a565777`, yielding implementation
commit `98b9c6cde3068d64e887f539231e84e40b71de6e`. `git range-diff` confirmed an identical implementation patch.
Main removed two old Python suites. All 3 remaining Python tests passed after the rebase.

## 2026-11-28 — Accepted jobs across administrator credential rotation

Main base `4f69478b0cb68211adef40920f7926641a565777`, implementation commit
`9895f4e8636c18c28e6063610dc2dcbf75c2d196`. Linux with Rust 1.98.0, a fresh database, and synthetic content.
The HTTP regression verified automatic completion of pending jobs and retry of a previously cancelled job
with the replacement credential. Requests using the replaced credential were rejected. Job submitters
were preserved and output was visible only in its original workspace. Formatting, strict all-targets
all-features Clippy, and the full Rust suite passed (468 passed, 11 ignored). Windows was not run locally.

## 2026-11-28 — Administrator and Workspace Key authorization (local)

Main base `dc17b783e3afb9ee3a52577d20b29aad57254b32`, tested implementation
`86c1eecec5bb0c751ae84c7ec370bffc0864d8e5`. Linux x86_64, Rust 1.98.0, fresh databases, and synthetic data.

- The full Rust suite passed 468 tests with 11 ignored. Strict all-targets Clippy passed for all features and SQLite only. Formatting and `git diff --check` passed.
- SQLite rejected a second active Key in one workspace. HTTP and MCP rejected a replaced Key, while the new Key could still read existing sessions, Runs, memories, and knowledge.
- Accepted jobs finished in the original workspace across administrator credential rotation. The new credential could retry jobs, and the job record retained the original submitter.
- UI type checks, 33 UI tests, 15 Node tool tests, 3 Python tests, and Chromium workspace rotation and source verification passed. HTTP MCP and archive recovery with embedded and standalone AnySeek passed.

Archived turns support append and read. The obsolete archive deletion endpoints were removed. Windows and vendor clients were not run locally.

## 2026-11-28 — Installer archive project state fix

Main base `877c515cb94e2c4f3e447d1764d63c5472ed886c`, implementation `ce184192c9e2e92bf17036bf35058a9d0bfe6b10`. Codex and Claude Code plugin checks passed in PR #195's Windows plugin workflow. The installer failed while saving state because `turnSync` was undefined.

The Linux installer ran in a disposable directory against synthetic HTTP MCP and client fixtures. The default project, an explicit project path, archive pause, and uninstall passed. The persisted project matched the installation receipt. `node --check tools/install.mjs`, all 15 Node tool tests, and the diff check passed. Native Windows verification of the fix is pending.
