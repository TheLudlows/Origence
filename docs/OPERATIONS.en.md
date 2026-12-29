# Local operations guide

**English** · [简体中文](OPERATIONS.md)

Applies to a single host using SQLite as the authority, Blob storage, and AnySeek retrieval. Jump to [startup and credentials](#initialization-and-credentials) · [AnySeek](#anyseek-full-text-and-vector-retrieval) · [models](#local-embedding-service) · [failure recovery](#failures-and-recovery) · [backup](#backup-and-restore). See [STATUS](STATUS.en.md) and [VALIDATION](VALIDATION.md) for progress and tested boundaries.

## Current scope

Memories and structured identity slots belong to stable logical keys; internal index commits do not share them. The existing serialized durable worker extracts candidates from archived turns and registers save jobs only after explicit confirmation without another worker or retry loop. Extraction and searchable storage are separate job stages, each retryable by its own ID. Original turns and independent memory sources are preserved; restart, rotation, and archive replay reuse receipts. Only knowledge promotion requires review and publication. See below for cancellation and in-flight requests.

This layout supports fresh databases. Startup rejects the previous workspace-wide identity indexes and ownerless long-term memory schema without changing tables, converting memories, or replaying old candidates. Existing data directories remain untouched. Preserve paired SQLite, Blob, and AnySeek backups before switching; data conversion requires separate authorization.

Startup requires the complete current schema. Open existing data directories with the version
that created them. Use a fresh data directory for the schema with named knowledge bases.
SQLite backups capture the base catalog and document membership. Restore them with the Blob and AnySeek backups from the same cut.
See [storage invariants](contracts/storage.en.md) for transaction queries,
identity reservations, and publication plans.

## Directories and processes

`OC_DATA_DIR` defaults to `.data` and contains the following.

| Path | Contents |
| --- | --- |
| `context.db` and SQLite WAL | Permissions, sources, versions and hashes, locators, retrieval terms, jobs, ledger, audit, and private archive numbering, command receipts, and downstream proofs |
| `context.db.lock` | OS lock file for exclusive host access. The file can exist when the lock is no longer held. |
| `anyseek/` | Default local AnySeek Catalog and shared and private collections, including text, summaries, and full-text, vector, and graph indexes. A standalone deployment is backed up separately according to AnySeek's rules. |
| `full-text-backend.json` | AnySeek endpoint, automatic tenant/workspace routing rules, and embedding profile and dimension binding. Contains no key and is backed up with the entire directory. |
| `blobs/<tenant>/<workspace>/uploads/<hash>` | Original file contents, located by scope and content hash |

Lock file names and database paths follow the configured startup implementation. Never edit business records directly in either database. Vector and graph indexes are not authoritative for source state. Grant data directory access only to the host OS identity. API keys cannot restrict users who already have local file access.

`origence serve` runs HTTP and a single Worker. Ctrl+C requests graceful shutdown. HTTP stops accepting requests, and storage closes after the Worker finishes its current job. After a forced exit, the OS releases the lock automatically. The next startup advances the run_token and replays unfinished jobs. Do not remove lock files to bypass a running host.

`/health/live` indicates process liveness. `/health/ready` requires a running Worker and successful storage checks. Model services do not affect readiness. Individual model failures appear in job state. Business endpoints stay closed if startup reconciliation or storage checks fail.

The single Worker rotates across ready tenant and workspace pairs within a priority class. It claims one job per turn, ordered by creation time and then enqueue order within each workspace. Ordinary jobs take precedence over derived work. Each class tracks its own last workspace and advances only on a committed claim. A continuous stream of ready ordinary jobs can keep derived work waiting indefinitely. Restart resets both cursors. Scheduling does not interrupt a running parser or request, or guarantee equal wall time. Reduce submission concurrency if the backlog keeps growing. Check storage, free disk space and model latency. There is no hard quota per workspace.

Check state and error code with `GET /v1/jobs/{id}`. Each model HTTP request has a 45-second limit. A job with multiple chunks can take longer. For `DEPENDENCY_UNAVAILABLE`, set `RUST_LOG=warn,origence::models=debug` before startup to correlate model operations, timeouts, connection failures or HTTP status with the failure time. Other dependencies can produce the same code. After recovery use `POST /v1/jobs/{id}/retry` for retryable failed jobs. Knowledge ingestion rechecks job, authorization and source before each embedding, summary or graph request. Ordinary archive extraction repeats this check after reading the turn and before calling the model. Cancellation visible at this check blocks the request. A race remains between the check and dispatch. Cancellation or withdrawal cannot recall requests already sent. Saving candidates and publishing still require a final check.

## PDF parsing

Text PDFs use pdf_oxide 0.3.78. Each PDF is opened once and text is extracted page by page. The single Worker waits serially for synchronous I/O and parsing in spawn_blocking. Library callers can invoke the parsing module directly.

| Check | Boundary |
| --- | --- |
| Input and output | Actual bytes read ≤10 MiB, 1–200 pages, and total extracted text ≤1,000,000 UTF-8 bytes. These are input/output bounds, independent of parser memory use. |
| Completeness | Each page must contain at least 3 letters or digits. Blank pages, scanned pages without text, encryption, excess content operands, or premature object EOF fail the entire document. Partial text is never published. |
| Features and errors | No OCR or password decryption. I/O failures are internal errors, and unsupported or invalid PDFs are input errors. |
| Source location | Page numbers start at 1. Byte and line numbers refer to extracted text within a page, not PDF binary offsets. The new parser marker is pdf-oxide-0.3.78-v1. Keep old versions and markers unchanged. Only re-imports and updates use the new parser. |
| Logs | Raw library logs remain disabled even at higher RUST_LOG verbosity. The Worker logs only job IDs and safe error codes. |

Cargo.lock pins compatible office_oxide 0.1.9. The DocumentIR field change in 0.1.13 prevents pdf_oxide 0.3.78 from compiling. Run locked builds and parser regressions before upgrading. Keep the lockfile.

The old implementation used a subprocess to terminate parsing after a hard 30-second timeout. That hard deadline has been removed. Cancelling the future or JoinHandle cannot stop the synchronous closure in `spawn_blocking`, and input/output bounds do not impose hard limits on the parser's internal memory or CPU. Graceful shutdown waits for the current job. Cancelling a job prevents late publication but cannot immediately stop parsing. If untrusted documents later require hard time or memory limits or crash isolation, use a dedicated constrained parser process with its own lifecycle, outside `main`. The current version makes no guarantee about parsing time for arbitrary PDFs.

## Initialization and credentials

On first `origence serve`, a database with no deployment administrator uses `OC_DEPLOYMENT_ADMIN_KEY` or generates a random key in `OC_DATA_DIR/deployment-admin.key`. A supplied key uses `oc_admin_` followed by 64 lowercase hexadecimal characters. SQLite stores the digest. Later starts retain that administrator, and the environment variable applies only to initial registration. Keep the local key file or injected secret private. Use the console or the [deployment API](API.en.md#deployment-administrator) to create workspaces and rotate workspace keys.

`origence` automatically loads `.env` from its working directory at startup, without searching parent directories. Explicit command arguments take precedence over existing process environment variables, then `.env`, then built-in defaults. A missing file is optional; an unreadable or malformed file stops startup without printing configuration contents. Loading happens before the async runtime starts and does not change worker, cancellation, or shutdown semantics. Compose also reads `.env`. Keep model credentials, API tokens, and `.env` out of Git. See origence --help for command arguments and the next section for local model setup.

Keep `OC_DATA_DIR` in `.env` fixed across ordinary starts and restarts. Launching from the repository root makes relative paths relative to that root. The UI also reads the root `.env`. If the configured database is incompatible with the current code, stop and report the issue instead of automatically choosing an empty directory or an old executable.

## Remote MCP

`origence serve` exposes `/mcp` on the same listener. The endpoint accepts loopback Host values by
default. For remote use, terminate TLS at a reverse proxy, preserve the external `Host`, and set
`OC_MCP_PUBLIC_ORIGIN=https://origence.example.com`. Include a non-default HTTPS port in both the
origin and the forwarded Host. Restrict the upstream listener to the trusted proxy. Native clients
normally omit `Origin`. A request that carries one must match the configured HTTPS origin exactly.

The Streamable HTTP endpoint is stateless. Every POST rechecks the bearer key and workspace and
has a 1 MiB request-body limit. It returns JSON and does not allocate transport session IDs. GET and
DELETE return 405. Origence's `context_session` archive remains scoped to the workspace and logical
key. See [client commands](CLIENTS.en.md#direct-http-mcp).

## AnySeek full-text and vector retrieval

The embedded SDK and standalone CI service both pin AnySeek revision `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`. This revision retains private-session group reads and rejects local cold opens when the Catalog configuration differs from the partition on disk. Use a fresh Origence data directory for a new deployment. Remote mode also needs a fresh AnySeek storage root. This release does not provide upgrades or data migration.

Full-text, summary, vector, and one-hop graph candidates come only from AnySeek. SQLite decides versions, permissions, sources, and visibility. Published text and summary text are persisted in the same AnySeek collection. Claude Code and Codex need only an Origence key. See [client integration](CLIENTS.en.md).

### Origence local mode

```sh
origence serve --local
```

Origence opens `OC_DATA_DIR/anyseek` in its own process through the AnySeek Rust SDK. AnySeek uses local disk and creates workspace collections on first use. Origence exposes its own HTTP API after startup recovery and storage verification. Local mode uses a distinct backend binding and a fresh Origence data directory. An existing embedded binding with a missing Catalog prevents startup.

On shutdown, Origence stops accepting requests, lets the Worker finish, and waits for the SDK to drain accepted AnySeek operations and release the directory lock. SDK queries share the process and use AnySeek admission control and resource budgets. After an abnormal exit, the next startup recovers from the durable log. Forced termination can interrupt graceful shutdown. HTTP request timeouts apply only to the standalone service connection.

### Cloud deployment with standalone AnySeek

The cloud image builds only the remote AnySeek client. Its default entry point, `origence serve`, connects to standalone AnySeek using `OC_ANYSEEK_URL` and `OC_ANYSEEK_API_KEY`. Startup fails if either setting is missing. Use an HTTPS origin reachable from the Origence container. The deployment environment injects the service-to-service credential.

```sh
export OC_ANYSEEK_URL=https://anyseek.example.internal
# 通过部署环境注入 OC_ANYSEEK_API_KEY。
docker compose up --build -d host
```

On bare-metal cloud hosts, build the remote-only binary with `cargo build --release --locked --no-default-features --features host --bin origence`.

#### Freeze Linux artifacts

Use clean, detached checkouts of the selected Origence commit and the pinned AnySeek source (`ANYSEEK_SRC`), and an existing external directory `ARTIFACT_DIR` for retained manifests. Run a full build. The Docker metadata stage alone cannot detect every missing example target. Record toolchain, architecture and CPU flags. AnySeek's build configuration can select native CPU instructions.

This recipe selects Rust 1.98.0 and the standalone default features (`zh`, `vb`, `ordered-json`). Origence disables default features for the embedded dependency. The CI fixture uses Rust 1.99.1 and `--no-default-features`. These are different builds of the same revision. The standalone checkout sets `target-cpu=native`. Build on the target CPU class or select an explicit CPU baseline and retest the resulting package. Repeat Chinese natural-language queries, scope, main rule with exception, and withdrawal checks on the exact packages to be distributed.

```sh
set -eu
git rev-parse HEAD
git -C "$ANYSEEK_SRC" rev-parse HEAD
test "$(git -C "$ANYSEEK_SRC" rev-parse HEAD)" = 8b535a7e8d305b1b6c3fbe81070b7c4589690eba || exit 1
cargo +1.98.0 build --release --locked --bins
(cd "$ANYSEEK_SRC" && cargo +1.98.0 build --release --locked --bin anyseek_server)
peer="$ANYSEEK_SRC/target/release/anyseek_server"
{
  rustc +1.98.0 -Vv
  rustc +1.98.0 --print target-cpus | grep 'native '
  git rev-parse HEAD
  git -C "$ANYSEEK_SRC" rev-parse HEAD
  cargo +1.98.0 tree --locked --depth 0 -p anyseek --format '{p} features={f}'
  (cd "$ANYSEEK_SRC" && cargo +1.98.0 tree --locked --depth 0 -p anyseek --format '{p} features={f}')
} > "$ARTIFACT_DIR/build.txt"
sha256sum Cargo.lock "$ANYSEEK_SRC/Cargo.lock" target/release/origence target/release/origence-skill "$peer" > "$ARTIFACT_DIR/SHA256SUMS"
sha256sum -c "$ARTIFACT_DIR/SHA256SUMS"
docker build -t "origence:$(git rev-parse HEAD)" .
docker image inspect --format '{{.Id}}' "origence:$(git rev-parse HEAD)"
```

Retain the source commits, base image digests, checksums and image ID outside the checkout. Verify the artifact hashes before deployment. The service image contains only the remote server. Distribute the matching `origence-skill` separately. Recreate only the host on the same data volume, verify readiness, the current version, a withdrawn source and MCP, then resume traffic.

For a private CA, install the trusted public certificate in the service trust store. On Linux a Compose override can mount a read-only PEM bundle and set `SSL_CERT_FILE` to its container path. Host builds load native roots alongside built-in roots, including for model HTTPS clients. Never mount the CA private key. Confirm that the same endpoint fails with an untrusted chain. Configure TLS termination for the private AnySeek network separately from public MCP access.

Each request takes `tenant_id` from the authenticated server-side Scope and sends it as `X-AnySeek-Tenant`. The `workspace_id` maps to `ws_<去掉连字符的 UUID>` (the UUID without hyphens). Each workspace has one collection. Separate workspaces within one tenant use different collections and separate tenants use different namespaces. Clients and models cannot set AnySeek routing or service credentials. Origence user keys, private sessions, candidate scope filtering, and final authorization, source, and version checks still apply.

At startup, the host validates the service credential and version through `/api/v1/live`. It creates no placeholder collections. At first retrieval or publication, the host reads the workspace collection and creates it from the fixed schema only if absent. After concurrent creation or a lost creation response, strict readback verifies the schema, tokenizer implementation, stop-word digest, capacity, dimensions, and embedding_space_id. An incompatible collection is never overwritten.

`OC_ANYSEEK_URL` must be an HTTPS origin, with HTTP allowed on loopback. It must not contain paths, credentials, or query parameters. Container loopback refers to the container itself. The `origence-content-backend-v2` binding records the endpoint, routing, and fixed model profile and dimensions. It stores no service credential. On first collection use, persist the analysis digest before remote publication. Only empty directories with no published full text may lack an initialized digest. On reopening, validate collections associated with authoritative publications. A missing committed collection or configuration drift fails explicitly and never triggers silent recreation. Credential rotation for the same target leaves the binding intact. Older binding formats are not converted automatically. Backups must include the full Origence directory and each tenant/workspace collection according to AnySeek's procedures.

Each publication is limited to 64 chunks and 2 MiB of encoded request data. Text and vectors are written together as one Record group. SQLite publishes the authoritative version only after the remote commit. After an unknown timeout outcome, inspect the current group and recover eligible jobs from the original durable plan. Keep evidence for unresolved outcomes beyond the original operation window instead of guessing with a new ID. Retrieval filters by authorized identity, verifies index candidates, and then uses SQLite for a final visibility check. Withdrawal blocks reads first, then removes index data asynchronously. Local unit tests do not establish real model quality, production capacity, or online cross-system snapshots.

The embedded point read waits up to 30 seconds for the SDK, matching the query deadline. Expiry returns a temporary read error. AnySeek work already running on a blocking thread can finish after the caller's wait ends.

## Local embedding service

Set `OC_ENABLE_MODELS=true` and configure the model names you need. Origence
reads its process environment at startup. Both direct binary startup and Compose
can use `.env`; existing process environment variables take precedence.

| Purpose | Base URL | API key | Model name |
| --- | --- | --- | --- |
| Embedding | `OC_EMBEDDING_BASE_URL` | `OC_EMBEDDING_API_KEY` | `OC_EMBEDDING_MODEL` |
| Automatic conversation extraction, explicit extraction, summaries, graph extraction, and Improve | `OC_EXTRACTION_BASE_URL` | `OC_EXTRACTION_API_KEY` | `OC_EXTRACTION_MODEL` |

Automatic extraction sends the archived question and answer to the configured extraction endpoint. The original stays in the private AnySeek archive. SQLite stores the job, source proof, and up to 128 KiB of serialized candidates per turn. The owning member Key and the deployment administrator can read those candidates through their respective endpoints. A separate publication job indexes a candidate after explicit Retain confirmation. If the receipt is lost after the AnySeek commit, replay the archive request to ensure the extraction job is queued and recover its receipt.

A model with a blank dedicated URL uses `OC_MODEL_BASE_URL` and falls back to
`OC_MODEL_API_KEY` if its dedicated key is blank. A dedicated URL uses only its
own key. A blank key on that route sends no Authorization header. Base URLs may
include `/v1` and require HTTPS or loopback HTTP. The extraction model needs
`chat/completions` with JSON output. Embedding also needs `OC_EMBEDDING_DIMENSION`.
Changes to the extraction URL or key alone preserve the embedding profile.

This example uses Ollama's BGE-M3 to provide OpenAI-compatible embeddings.

```powershell
$env:OC_ENABLE_MODELS = 'true'
$env:OC_EMBEDDING_BASE_URL = 'http://127.0.0.1:11434/v1'
$env:OC_EMBEDDING_API_KEY = 'ollama'
$env:OC_EMBEDDING_MODEL = 'bge-m3'
$env:OC_EMBEDDING_DIMENSION = '1024'
```

ollama serves as a placeholder key for the local service. The commands configure the current PowerShell session. Repeat them in a new terminal or configure persistent environment variables. A running host does not refresh automatically. Download bge-m3 first and keep Ollama running. The endpoint is POST /v1/embeddings. This configuration supplies no extraction or generation model.

Changing the embedding URL, model, or dimension does not rebuild old vectors. Use a separate temporary data directory for evaluation. Re-import or republish business data under the existing profile constraints. See [evaluation instructions](../evals/README.en.md) for entry points. Historical experiments on an old backend are not current AnySeek quality measurements.

## Memory identity checks

Startup validates the complete SQLite schema. It accepts the current layout and its exact predecessor without the derived tables and indexes. On the predecessor, ordinary jobs continue to run and derived Wiki and graph features are unavailable. Startup rejects partial derived schemas and other layout differences without migrating or repairing the database. Library callers may use `SqliteStore::check_memory_identity(path)` to check either supported layout read-only under the exclusive lock. The method creates or repairs no files.

## Failures and recovery

| Symptom | Action |
| --- | --- |
| The lock is held | Use the HTTP CLI or MCP. For offline administration, first stop the host gracefully. |
| Model or parsing failure | Fix the configuration or input. A failed or cancelled job with valid sources can be retried explicitly. |
| Transient storage error | Retryable failures enter retry_wait for at most 5 attempts including the first execution. The error is persisted and the job becomes failed if attempts are exhausted. |
| Worker or host exits | Fix the storage error and restart. A processing job is recovered on exclusive startup without waiting for lease expiration. |
| Cancellation or deletion during model processing | Late commits revalidate generation, authorization, and source state. They cannot overwrite or revive data. Serial cleanup removes external orphans. |
| Native write completed before SQLite publication committed | Replay using the stored publication plan and ledger. On startup, first remove artifacts with no owner, then write and publish idempotently. |
| cleanup failed | The tombstone still blocks reads. Fix storage and retry the failed cleanup, or restart to reconcile the full scope. |
| Published text is missing or its hash or locator differs | Stop relying on the data, preserve evidence, and restore a matching complete backup. Do not automatically reparse the source or fall back to empty text. |
| Incompatible schema | Stop and preserve evidence. The host does not run automatic ALTER. Use the matching version or a new directory without overwriting existing data. |

The accepted job's embedding profile must match the Worker configuration. Changing models does not rebuild existing vectors. A forced exit before saving the publication plan can repeat a model call. Publication is idempotent, but exactly-once external provider billing is not guaranteed.

## Graph storage and source boundaries

External hybrid search expands only one hop. AnySeek's `origence-content-sha256-v1` collection provides entity and edge candidates. They attach by source version to an existing chunk Record and publish atomically with that group. The limit remains 64 chunks and the full request byte budget. Oversized requests are rejected without partial publication.

The owner and publication ledger in `context.db` remain the evidence authority. Withdrawing a source immediately blocks its evidence. Residual AnySeek projections cannot revive relationships. A relationship can still be retrieved through another valid source. Graph projections are cleaned up with their source's chunk group. The host no longer creates, opens, or maintains a separate `graph.db`. Existing graph files are not read, migrated, or deleted. Legacy upgrade is unavailable. Do not clear the ledger or index by hand in an attempt to migrate.

## Backup and restore

SQLite is compiled into the program, so a separate SQLite service or client library is unnecessary. Writable connections use WAL, `synchronous=FULL`, and foreign-key enforcement. Graceful shutdown waits for the connection thread to finish SQL, roll back, and close the database. Request cancellation may not immediately stop in-flight SQL. A cancelled lease cannot continue subsequent business operations. An already issued COMMIT may complete without acknowledgment. Reuse the original command's idempotency key when retrying to confirm the result. See [storage contract](contracts/storage.en.md#sqlite-and-minimal-metadata) for metadata reduction, format, and read-only WAL checks.

1. Stop the host gracefully. Confirm the process has exited and no offline client holds the data directory. Keep every writer out of SQLite, Blob storage, and AnySeek throughout the backup window.
2. Copy the **entire** `OC_DATA_DIR`, including SQLite and its WAL, the AnySeek binding, blobs and related files. Record the backup identifiers, file checksums, binary versions and non-sensitive model configuration for that quiescent window. Include `anyseek/` in embedded mode. In standalone mode, save a same-window service archive under AnySeek's procedures and record its backup ID with the Origence directory.
3. Restore the recorded set to fresh directories. Verify the backup identifiers, file integrity and original binding, then run the same-version offline check. After startup check readiness and sample pinned versions, source locators, original files, permissions, withdrawals and job state.

`/health/ready` reports current dependency readiness. Use the quiescent window and backup records to verify that SQLite, AnySeek and attachments came from the same cut. No online cross-database snapshot protocol is available. Backups retain the original bytes from logically deleted sources.

### Same-version drill

The [#251 deployment exercise](https://github.com/TheLudlows/Origence/issues/251) restores synthetic data in the same deployment mode on Linux. It verifies two pinned versions, completed publication jobs, original file bytes, source events and search locators, and rejection of a foreign workspace, the old Key after rotation, and a withdrawn source. The drill checks the startup refusal reason with the paired AnySeek data missing and readiness with the full pair. It supplies a different bootstrap key at restore and verifies that the original deployment administrator can still authenticate.

```sh
cargo build --locked --bin origence
python3 tools/private_archive_smoke.py --paired-backup --binary target/debug/origence

python3 tools/private_archive_smoke.py --paired-backup --binary target/debug/origence \
  --anyseek-binary /path/to/pinned/anyseek_server
```

Add `--backup-parent /mnt/test-backup` to put the temporary export on a separate test filesystem. Both copies check SHA-256 per file. The fixture removes temporary data on exit.

With writes stopped, call `POST /api/v1/service-backups` on the original local service using the [pinned AnySeek backup API](https://github.com/TheLudlows/anyseek/blob/8b535a7e8d305b1b6c3fbe81070b7c4589690eba/anyseek/src/server/README.en.md#backup-and-restore). Save `backup_id`, each operation ID, the complete `service-backup-<backup_id>` directory and the paired Origence directory together. Store service credentials separately. After stopping the original service, start a clean, isolated staging service with its own credential. Copy only the verified service archive under its root, preserving its directory name, then call `POST /api/v1/service-restores` with that backup ID. Resolve unknown outcomes with the original operation ID and body. Check `started=false` and the returned snapshot's `restored_from`. Stop staging and start the returned root on the original bound endpoint, then open the restored Origence copy. Keep the originals offline and intact.

For a manual Windows drill, follow the [native build instructions](WINDOWS-DEV.en.md#start-the-api-and-embedded-anyseek). Start the synthetic instance from a clean checkout in PowerShell.

```powershell
$root = Join-Path $env:TEMP ("origence-backup-" + [guid]::NewGuid())
$env:OC_DATA_DIR = "$root\source"
$env:OC_ENABLE_MODELS = "false"
.\target\debug\origence.exe serve --local
```

From a second terminal, use the [HTTP API](API.en.md) to upload two revisions of one document. Once their jobs finish, record the file hashes, version receipts, and search locator. Confirm that a second workspace's Key is denied, rotate the first Key, then publish and withdraw a separate document source. Keep the original synthetic deployment administrator Key for the restore check. Stop with Ctrl+C in the host terminal and wait for the process to exit.

```powershell
& {
    $ErrorActionPreference = 'Stop'
    function Get-TreeManifest([string]$directory) {
        $base = (Get-Item -LiteralPath $directory).FullName
        $entries = Get-ChildItem -LiteralPath $base -Recurse -Force -File | ForEach-Object {
            $relative = $_.FullName.Substring($base.Length + 1)
            $hash = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash
            "$hash  $relative"
        } | Sort-Object
        return ($entries -join [Environment]::NewLine)
    }

    foreach ($destination in @("$root\backup", "$root\restored")) {
        if (Test-Path -LiteralPath $destination) { throw "Destination already exists: $destination" }
    }
    if (-not (Test-Path -LiteralPath "$root\source\context.db" -PathType Leaf)) {
        throw 'Source database missing'
    }
    $manifest = Get-TreeManifest "$root\source"
    Copy-Item -LiteralPath "$root\source" -Destination "$root\backup" -Recurse -Force
    if ((Get-TreeManifest "$root\backup") -cne $manifest) { throw 'Backup files differ from source' }
    Copy-Item -LiteralPath "$root\backup" -Destination "$root\restored" -Recurse -Force
    if ((Get-TreeManifest "$root\restored") -cne $manifest) { throw 'Restored files differ from source' }
    $env:OC_DATA_DIR = "$root\restored"
    $env:OC_DEPLOYMENT_ADMIN_KEY = 'oc_admin_' + [guid]::NewGuid().ToString('N') + [guid]::NewGuid().ToString('N')
    .\target\debug\origence.exe serve --local
}
```

Compare `/health/ready`, downloaded originals with `Get-FileHash`, both pinned versions, and the same allowed and denied requests after restore. `GET /admin/deployment/me` should accept the original administrator Key and return 401 for the new bootstrap Key and a workspace Key. For standalone use the pinned `anyseek_server.exe` and the service archive API above. Start the restored AnySeek at the bound address, then run `origence.exe serve`. See the [validation record](VALIDATION.md#paired-backup-recovery) for the exercised scope. Windows, production, S3, online cross-database snapshots and power-loss recovery remain unverified.

### Across deployment modes

Embedded binds to the in-process Catalog. Standalone binds to the AnySeek endpoint, tenant/workspace routing and embedding configuration. Keep `full-text-backend.json` with the matched data. Startup rejects an incompatible binding or missing paired data. If restore fails, retain the source and backups, stop the failed target, and retry from the same set in a fresh path. Resume service with the original configuration and directory while the target is unverified.

Cross-mode migration needs a separate import and binding workflow. A minimal protocol would stop writes and record a manifest binding the Origence/AnySeek versions, SQLite and Blob digests, and the AnySeek collections and commit cuts. The destination would need an import entry point preserving tenants, workspaces, logical Keys, document versions, original bytes and source locators, withdrawals, index groups, and embedding configuration. Verify the manifest, permissions and citations in the isolated destination before switching traffic. On failure, resume with the original configuration.

## Common message batches

Callers use the Key for their workspace. The batch, its job, and retrieval remain scoped to that workspace. See the [Rust API](API.en.md#message-batch-rust-library-apis).

Message batch submissions require an embedding profile that matches the accepted specification. Batches are indexed using vectors of the original text. The accepted specification is persisted with the job. Parsing and external calls stay outside storage transactions and the existing single Worker performs ingestion. Accepted workspace jobs continue in their original workspace after Workspace Key rotation.

Library callers specify an observation deadline via `wait_message_batch`. After the deadline, the Worker continues processing the durable job. The HTTP host no longer implements long waits for the old evaluation endpoint. Graceful shutdown still waits for the current Worker job and in-flight HTTP requests.

## Retrieval stage diagnostics

Set RUST_LOG=error,origence::search_timing=debug to log authorization_ms, embedding_ms, eligibility_ms, vector_ms, branches_ms, verification_ms, total_ms, and vector_batches/native_count/returned_count for successful searches. Logs omit queries, evidence, user and content item IDs, paths, and credentials. The default info level does not emit these debug events.

branches_ms covers candidate loading, fusion, and enabled auxiliary branches. verification_ms measures the final fresh authorization snapshot and identity check. total_ms covers the period after input validation through part of result serialization. It excludes outer HTTP encoding and network time. Measure end-to-end HTTP latency separately. Failures and early returns for unknown identities produce no completion event, so these events cannot measure error rates. This change adds timing only and preserves Worker, timeout, cancellation, shutdown, isolation, and read-permission guarantees.

## Memory and controlled extraction limits

Administrators register properties before assigning the first related identity. Definitions are immutable, and editing tables cannot be used to bypass the contract. Semantic writes reuse the single Worker, persisted plans, version conflicts, and source checks. Withdrawing any support source removes the entire version from reads. Generic restore cannot bypass that rule. See the [memory contract](contracts/memory.en.md).

`semantic_extract` uses the existing extraction configuration. Each model request is capped at 45 seconds. Model calls, JSON validation, and tokenization run outside transactions. The plan is persisted before embedding. A stored plan reuses its original provenance. Failures before plan commit can repeat model calls, with no exactly-once external billing guarantee. Without a stored plan, the extraction configuration fingerprint must match what was accepted. The embedding profile must always match.

The caller explicitly supplies target identities. Admission saves the current published version. Capture uses the existing Worker. Recovery and final commit revalidate creator, generation/run_token, version, and all sources. Cancellation prevents late publication, but may not stop model calls or blocking work already issued. Graceful shutdown waits for the current job. An empty candidate list or duplicate can complete successfully. A superseded job requires a new version read before resubmission. See [controlled extraction](contracts/semantic-capture.en.md) and [API](API.en.md#semantic-conversation-capture) for input and output limits.

## Query diagnostics

Compare the binding's analysis_fingerprint with the AnySeek collection's analysis.fingerprint. Use x-anyseek-request-id from the new API response to correlate with the server's response_prepared debug log. HTTP errors provide a safe x-anyseek-error-code. The log indicates response preparation only, without confirming body delivery. Query diagnostics v2 must return the configured embedding_space_sha256. A space change is rejected even if dimensions match. Backend indexing progress is sampled after the query. Handle AnySeek health first if it reports lag, failure, or recovery flags. Do not advance the consumer sequence by hand or mask the failure with empty retrieval. See [API](API.en.md#retrieval-diagnostics) for fields and collection boundaries.

## Native Windows development launcher

Run `origence.exe serve --local` to start the API and local AnySeek. To start the API and console together, use `.\bin\origence-deploy.cmd install`. See [Windows development](WINDOWS-DEV.en.md).

## Private archive and paired recovery

Private archive recovery requires paired SQLite and AnySeek backups. Workspace and administrator APIs retain the archived turns.
[AnySeek backup retention](#anyseek-full-text-and-vector-retrieval) · [Archive API](API.en.md#session-archiving-and-idempotent-feedback)

The client's `Stop` hook saves the local queue and starts background upload before returning. The uploader saves verified receipts separately from hook writes. The next hook in that scope removes confirmed turns from the local queue. The queue holds at most 16 paired turns, including any waiting for that cleanup. `SessionEnd` can also start the uploader, which can continue after a normal client exit. The prompt hook uses a 2-second online identity check when it first binds the queue. One process sends each queue in order. A batch sends up to four turns and shares an 8-second HTTP budget across identity and archive requests. Temporary failures retry up to five times, after 250 milliseconds, 1 second, 4 seconds, 15 seconds and 30 seconds. After repeated failures or worker termination, a later prompt can resume paired turns with their original IDs and idempotency keys. The next hook can report a definitive archive conflict or unavailable source.

For cold archive diagnostics, set `RUST_LOG=warn,origence::archive_timing=debug,origence::anyseek=debug` on the server. The `private archive completed` event measures collection preparation, terms and embeddings, AnySeek writes, source proofs, and extraction job registration in milliseconds. `archive_initialized` identifies an already initialized archive, and `job_reused` identifies a reused extraction job. The event records server timings for completed calls. Measure client hook latency and server read-back latency separately.

For a 503, check `AnySeek temporarily unavailable` for operation, upstream status, allowlisted error code and validated request ID. A `create` with 429 `busy` points to shared provisioning pressure. Stagger first writes across hosts. Keep the same turn and idempotency key, and let the existing uploader drain. For transport errors, inspect connectivity, trust roots and readiness. For an acknowledged archive, check the extraction job at `GET /v1/jobs/{memory_job_id}` before retrying any work.

On Linux check `/proc/$pid/limits` (Max open files) and `ls -U /proc/$pid/fd | wc -l` on the **index owner**. That is Origence in embedded mode and AnySeek in standalone mode. Segment rotation can transiently open more files than a sample shows. When the service reports EMFILE, pause new submissions, retain pending uploads, and check disk space and process limits. Set a measured `LimitNOFILE` for that unit, or `ulimits.nofile` in its container, restart it, check readiness, then replay the original input. In a test shell whose hard limit permits it, repeat the same load with `ulimit -Sn 4096`. Size for concurrent active collections and leave headroom. See the [measured case](VALIDATION.md#archive-operations).

1. Stop Origence and AnySeek, record both versions, and back up the complete Origence data directory.
   A standalone AnySeek uses a separate data directory. Embedded AnySeek lives inside the Origence
   directory. Retain the original backup.
2. Restore both directories and the backend binding in an isolated environment using the same versions. Use the API to verify ordered reads, keyword and vector search, and key isolation.
3. To compare exact manifests, library callers may use `archive_maintenance::run` or `run_embedded` on stopped copies and compare counts and `directory_sha256` before and after restoration.

Online snapshots, cross-version restoration, and physical erasure are outside this verification.

## Linux private archive endurance

Use an isolated Linux test machine with Python 3.11+, Node 24 for the plugin test, and the binaries verified above. Run one command per machine or use separate directories. A persistent supervisor must run from the checkout root and retain the private fixture directory. The Node test first rejects collection creation with a local 429 and checks that the real uploader stops after its fifth backoff. It then restarts the host, wakes the uploader and verifies a single HTTP/MCP turn.

```sh
python3 tools/private_archive_smoke.py --hook-recovery --binary target/release/origence --anyseek-binary "$peer"
python3 tools/archive_soak.py --binary target/release/origence --directory "$ARTIFACT_DIR/embedded"
python3 tools/archive_soak.py --binary target/release/origence --anyseek-binary "$peer" --directory "$ARTIFACT_DIR/standalone"
```

Each invocation starts isolated processes on loopback. Only synthetic questions and a local 200 ms fixed extraction response are used. Before timing starts, the runner kills the test host during extraction and verifies restart, replay and job recovery. The default burst submits four concurrent HTTP turns per minute, replays and reads one via MCP and checks every extraction job. A retry wait is recorded. An unexpected HTTP status, terminal job failure, burst over 60 seconds or sampling gap over the interval plus 60 seconds fails the run. Use `--seconds 120 --interval 3` for a short check. No model quality or production throughput is inferred.

Keep `fixture.json`, the test credentials and the databases private. Retain and hash `observations.jsonl` externally. Compare the binary hashes with the release manifest. Group by `segment`, check UTC timestamps, consecutive ticks, latencies, pending jobs, retries, drainage, CPU seconds, RSS (KiB), descriptors and free disk. For each final build mode, require a single segment with the recovery probe, `requested_duration_s=7200` (the default) at start and finish, continuous samples covering at least 7200 seconds of `elapsed_s`, clean shutdown and `completed_requested_duration=true`. Shorter checks only verify their requested duration. If interrupted, stop remaining fixture processes, then repeat the command with `--resume`. The runner verifies the binary and load profile, reopens the same directories and starts a new window. Never add separate segments.
