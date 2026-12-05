-- Base schema for a NEW native SQLite database, including asset-level identities.
--
-- Encodings are fixed here (A5):
--   UUID        -> BLOB (16 bytes, native adapter UUID encoding)
--   JSON        -> TEXT (serialised JSON)
--   boolean     -> INTEGER (0/1, native adapter boolean encoding)
--   timestamp   -> INTEGER (unix epoch milliseconds, bound from Rust)
--   text        -> TEXT
--
-- Scope isolation is enforced by the adapter binding tenant_id/workspace_id on
-- every statement (A2.4): SQLite has no row-level security. `foreign_keys` and
-- `busy_timeout` are set per connection; WAL and synchronous=FULL are explicit on every writable connection.

CREATE TABLE oc_workspaces (
    tenant_id BLOB NOT NULL,
    id BLOB PRIMARY KEY,
    name TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    UNIQUE (tenant_id, id)
);

CREATE TABLE oc_api_keys (
    id BLOB PRIMARY KEY,
    logical_key_id BLOB NOT NULL,
    tenant_id BLOB NOT NULL,
    workspace_id BLOB NOT NULL,
    token_hash TEXT NOT NULL UNIQUE,
    revoked INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    UNIQUE (tenant_id, id),
    FOREIGN KEY (tenant_id, workspace_id) REFERENCES oc_workspaces(tenant_id, id)
);

CREATE INDEX oc_api_keys_logical ON oc_api_keys(tenant_id, logical_key_id);
CREATE UNIQUE INDEX oc_one_active_member_key ON oc_api_keys(tenant_id, workspace_id, logical_key_id)
WHERE NOT revoked;

CREATE TABLE oc_deployment_admin (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    token_hash TEXT NOT NULL
);

CREATE TABLE oc_knowledge_bases (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL, id BLOB NOT NULL,
    name TEXT NOT NULL,
    PRIMARY KEY (tenant_id, workspace_id, id),
    UNIQUE (tenant_id, workspace_id, name),
    FOREIGN KEY (tenant_id, workspace_id) REFERENCES oc_workspaces(tenant_id, id)
);

CREATE TABLE oc_files (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL, id BLOB NOT NULL,
    name TEXT NOT NULL, media_type TEXT NOT NULL, hash TEXT NOT NULL, size INTEGER NOT NULL,
    deleted INTEGER NOT NULL DEFAULT 0,
    created_by BLOB NOT NULL, created_at INTEGER NOT NULL,
    PRIMARY KEY (tenant_id, workspace_id, id),
    FOREIGN KEY (tenant_id, workspace_id) REFERENCES oc_workspaces(tenant_id, id)
);

CREATE TABLE oc_events (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL, id BLOB NOT NULL,
    content TEXT NOT NULL, kind TEXT NOT NULL, file_id BLOB,
    state TEXT NOT NULL DEFAULT 'active' CHECK (state IN ('active','retracted')),
    created_by BLOB NOT NULL, created_at INTEGER NOT NULL,
    CHECK (kind <> 'session_turn' OR (content = '' AND file_id IS NULL)),
    PRIMARY KEY (tenant_id, workspace_id, id),
    FOREIGN KEY (tenant_id, workspace_id) REFERENCES oc_workspaces(tenant_id, id),
    FOREIGN KEY (tenant_id, workspace_id, file_id) REFERENCES oc_files(tenant_id, workspace_id, id)
);

CREATE TABLE oc_assets (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL, id BLOB NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('memory','knowledge')),
    title TEXT NOT NULL, fact_key TEXT, current_version INTEGER,
    deleted INTEGER NOT NULL DEFAULT 0, created_at INTEGER NOT NULL,
    identity_key TEXT, identity_json TEXT, created_by BLOB, knowledge_base_id BLOB,
    CHECK (knowledge_base_id IS NULL OR kind = 'knowledge'),
    CHECK ((identity_key IS NULL AND identity_json IS NULL) OR
           (identity_key IS NOT NULL AND identity_json IS NOT NULL AND kind = 'memory')),
    PRIMARY KEY (tenant_id, workspace_id, id),
    FOREIGN KEY (tenant_id, workspace_id) REFERENCES oc_workspaces(tenant_id, id),
    FOREIGN KEY (tenant_id, workspace_id, knowledge_base_id)
        REFERENCES oc_knowledge_bases(tenant_id, workspace_id, id)
);
CREATE INDEX oc_assets_knowledge_base ON oc_assets(tenant_id, workspace_id, knowledge_base_id, id)
WHERE knowledge_base_id IS NOT NULL;
CREATE UNIQUE INDEX oc_memory_fact_slot ON oc_assets(tenant_id, workspace_id, created_by, fact_key)
WHERE kind = 'memory';
-- Tombstones retain their identity slot; deletion must not release this key.
CREATE UNIQUE INDEX oc_memory_identity_slot ON oc_assets(tenant_id, workspace_id, created_by, identity_key)
WHERE identity_key IS NOT NULL;

CREATE TABLE oc_versions (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL, asset_id BLOB NOT NULL,
    version INTEGER NOT NULL CHECK (version > 0), content_hash TEXT NOT NULL,
    source_event_id BLOB NOT NULL, restored_from INTEGER, title TEXT NOT NULL,
    created_by BLOB NOT NULL, created_at INTEGER NOT NULL,
    PRIMARY KEY (tenant_id, workspace_id, asset_id, version),
    FOREIGN KEY (tenant_id, workspace_id, asset_id) REFERENCES oc_assets(tenant_id, workspace_id, id),
    FOREIGN KEY (tenant_id, workspace_id, source_event_id) REFERENCES oc_events(tenant_id, workspace_id, id)
);

-- A global release is an independent copy of one explicitly submitted
-- knowledge version. Private source IDs are retained only for moderation.
CREATE TABLE oc_global_knowledge (
    id BLOB PRIMARY KEY,
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL, asset_id BLOB NOT NULL,
    version INTEGER NOT NULL, source_event_id BLOB NOT NULL,
    title TEXT NOT NULL, content_hash TEXT NOT NULL, chunk_manifest TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('pending','approved','rejected','withdrawn')),
    submitted_at INTEGER NOT NULL, reviewed_at INTEGER,
    UNIQUE (tenant_id, workspace_id, asset_id, version),
    FOREIGN KEY (tenant_id, workspace_id, asset_id, version)
        REFERENCES oc_versions(tenant_id, workspace_id, asset_id, version)
);
CREATE INDEX oc_global_knowledge_state ON oc_global_knowledge(state,id);
CREATE INDEX oc_global_knowledge_workspace_state ON oc_global_knowledge(tenant_id,workspace_id,state,id);

CREATE TABLE oc_jobs (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL, id BLOB NOT NULL,
    created_by BLOB NOT NULL, operation TEXT NOT NULL, payload TEXT NOT NULL,
    state TEXT NOT NULL DEFAULT 'pending'
      CHECK (state IN ('pending','processing','retry_wait','completed','failed','cancelled','superseded')),
    run_token INTEGER NOT NULL DEFAULT 0, generation INTEGER NOT NULL DEFAULT 1,
    attempt INTEGER NOT NULL DEFAULT 0, next_retry_at INTEGER,
    asset_id BLOB, source_event_id BLOB,
    cancel_requested INTEGER NOT NULL DEFAULT 0,
    outcome TEXT, result TEXT, error_code TEXT,
    created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL,
    PRIMARY KEY (tenant_id, workspace_id, id),
    FOREIGN KEY (tenant_id, workspace_id, asset_id) REFERENCES oc_assets(tenant_id, workspace_id, id),
    FOREIGN KEY (tenant_id, workspace_id, source_event_id) REFERENCES oc_events(tenant_id, workspace_id, id)
);

CREATE TABLE oc_memory_promotion_drafts (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL, id BLOB NOT NULL,
    owner_key_id BLOB NOT NULL, knowledge_base_id BLOB NOT NULL, sources TEXT NOT NULL,
    revision INTEGER NOT NULL DEFAULT 0, title TEXT, markdown TEXT,
    review_revision INTEGER, review_state TEXT, review_digest TEXT,
    publication_job_id BLOB, publication_asset_id BLOB,
    CHECK ((revision = 0 AND title IS NULL AND markdown IS NULL)
        OR (revision BETWEEN 1 AND 4294967295 AND title IS NOT NULL AND markdown IS NOT NULL)),
    CHECK ((review_state IS NULL AND review_revision IS NULL AND review_digest IS NULL)
        OR (review_state IS NOT NULL AND review_state IN ('submitted','approved','rejected','cancelled')
            AND review_revision IS NOT NULL AND review_revision BETWEEN 1 AND revision
            AND review_digest IS NOT NULL)),
    CHECK ((publication_job_id IS NULL) = (publication_asset_id IS NULL)),
    CHECK (publication_job_id IS NULL OR COALESCE(review_state IN ('approved','cancelled'),0)),
    PRIMARY KEY (tenant_id, workspace_id, id),
    UNIQUE (tenant_id, workspace_id, publication_job_id),
    UNIQUE (tenant_id, workspace_id, publication_asset_id),
    FOREIGN KEY (tenant_id, workspace_id, id) REFERENCES oc_jobs(tenant_id, workspace_id, id),
    FOREIGN KEY (tenant_id, workspace_id, publication_job_id) REFERENCES oc_jobs(tenant_id, workspace_id, id),
    FOREIGN KEY (tenant_id, workspace_id, publication_asset_id) REFERENCES oc_assets(tenant_id, workspace_id, id),
    FOREIGN KEY (tenant_id, workspace_id, knowledge_base_id)
        REFERENCES oc_knowledge_bases(tenant_id, workspace_id, id)
);

CREATE TABLE oc_chunks (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL, id BLOB NOT NULL,
    asset_id BLOB NOT NULL, version INTEGER NOT NULL, ordinal INTEGER NOT NULL,
    content_hash TEXT NOT NULL, locator TEXT NOT NULL,
    PRIMARY KEY (tenant_id, workspace_id, id),
    UNIQUE (tenant_id, workspace_id, asset_id, version, ordinal),
    FOREIGN KEY (tenant_id, workspace_id, asset_id, version) REFERENCES oc_versions(tenant_id, workspace_id, asset_id, version)
);
CREATE INDEX oc_chunks_scope ON oc_chunks(tenant_id, workspace_id, asset_id, version);
CREATE INDEX oc_versions_source ON oc_versions(tenant_id, workspace_id, source_event_id);

CREATE TABLE oc_commands (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL, principal_id BLOB NOT NULL,
    dedup_scope TEXT NOT NULL,
    operation TEXT NOT NULL, key TEXT NOT NULL, request_hash TEXT NOT NULL, response TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (tenant_id, workspace_id, dedup_scope, operation, key)
);

CREATE TABLE oc_audit (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL, id BLOB NOT NULL,
    actor BLOB NOT NULL, action TEXT NOT NULL, target BLOB NOT NULL, details TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (tenant_id, workspace_id, id)
);

CREATE INDEX oc_jobs_asset ON oc_jobs(tenant_id, workspace_id, asset_id);
CREATE INDEX oc_jobs_source ON oc_jobs(tenant_id, workspace_id, source_event_id);
CREATE INDEX oc_jobs_claim ON oc_jobs(state, next_retry_at, generation);
CREATE INDEX oc_events_file ON oc_events(tenant_id, workspace_id, file_id);

CREATE TABLE oc_artifact_owners (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL,
    source_id BLOB NOT NULL, version INTEGER NOT NULL,
    artifact_type TEXT NOT NULL CHECK (artifact_type IN ('chunk','entity','relation')),
    artifact_id BLOB NOT NULL,
    chunk_id BLOB,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (tenant_id, workspace_id, source_id, version, artifact_type, artifact_id)
);
CREATE INDEX oc_owners_artifact ON oc_artifact_owners(tenant_id, workspace_id, artifact_type, artifact_id);

CREATE TABLE oc_index_entries (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL,
    artifact_id BLOB NOT NULL,
    field TEXT NOT NULL,
    model_id TEXT NOT NULL,
    dimension INTEGER NOT NULL,
    generation INTEGER NOT NULL,
    state TEXT NOT NULL DEFAULT 'pending' CHECK (state IN ('pending','ready','removed')),
    created_at INTEGER NOT NULL,
    PRIMARY KEY (tenant_id, workspace_id, artifact_id, field, model_id, generation)
);

CREATE TABLE oc_artifact_ledger (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL,
    source_id BLOB NOT NULL, version INTEGER NOT NULL,
    artifact_type TEXT NOT NULL CHECK (artifact_type IN ('chunk','entity','relation')),
    artifact_id BLOB NOT NULL,
    surface TEXT NOT NULL CHECK (surface IN ('vector','graph','full_text')),
    generation INTEGER NOT NULL DEFAULT 1,
    state TEXT NOT NULL DEFAULT 'pending' CHECK (state IN ('pending','committed','retry_wait','orphan')),
    next_retry_at INTEGER,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (tenant_id, workspace_id, source_id, version, artifact_id, surface, generation)
);
CREATE INDEX oc_ledger_state ON oc_artifact_ledger(state, next_retry_at);

CREATE TABLE oc_knowledge_review_policies (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL, library BLOB NOT NULL,
    required INTEGER NOT NULL CHECK (required IN (0,1)), version INTEGER NOT NULL CHECK (version > 0),
    PRIMARY KEY (tenant_id, workspace_id, library),
    FOREIGN KEY (tenant_id, workspace_id, library) REFERENCES oc_knowledge_bases(tenant_id, workspace_id, id)
);
CREATE TABLE oc_knowledge_review_files (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL, id BLOB NOT NULL,
    author BLOB NOT NULL, name TEXT NOT NULL, format TEXT NOT NULL, hash TEXT NOT NULL, size INTEGER NOT NULL,
    PRIMARY KEY (tenant_id, workspace_id, id),
    FOREIGN KEY (tenant_id, workspace_id) REFERENCES oc_workspaces(tenant_id, id)
);
CREATE TABLE oc_knowledge_reviews (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL, id BLOB NOT NULL,
    library BLOB NOT NULL, author BLOB NOT NULL, target_asset BLOB,
    base_version INTEGER, base_hash TEXT, revision INTEGER NOT NULL CHECK (revision > 0),
    state TEXT NOT NULL CHECK (state IN ('draft','preparing','submitted','approved','rejected','queued','cancelled','published')),
    publish_job BLOB, publish_asset BLOB, publish_source BLOB, publish_file BLOB,
    PRIMARY KEY (tenant_id, workspace_id, id),
    UNIQUE (tenant_id, workspace_id, publish_job),
    UNIQUE (tenant_id, workspace_id, publish_source),
    UNIQUE (tenant_id, workspace_id, publish_file),
    CHECK ((target_asset IS NULL) = (base_version IS NULL) AND (base_version IS NULL) = (base_hash IS NULL)),
    CHECK ((publish_job IS NULL) = (publish_asset IS NULL) AND (publish_job IS NULL) = (publish_source IS NULL)),
    FOREIGN KEY (tenant_id, workspace_id, library) REFERENCES oc_knowledge_bases(tenant_id, workspace_id, id),
    FOREIGN KEY (tenant_id, workspace_id, target_asset) REFERENCES oc_assets(tenant_id, workspace_id, id),
    FOREIGN KEY (tenant_id, workspace_id, publish_job) REFERENCES oc_jobs(tenant_id, workspace_id, id),
    FOREIGN KEY (tenant_id, workspace_id, publish_asset) REFERENCES oc_assets(tenant_id, workspace_id, id),
    FOREIGN KEY (tenant_id, workspace_id, publish_source) REFERENCES oc_events(tenant_id, workspace_id, id),
    FOREIGN KEY (tenant_id, workspace_id, publish_file) REFERENCES oc_files(tenant_id, workspace_id, id)
);
CREATE INDEX oc_knowledge_reviews_pending ON oc_knowledge_reviews(tenant_id, workspace_id, state, id);
CREATE INDEX oc_knowledge_staged_assets ON oc_knowledge_reviews(tenant_id, workspace_id, publish_asset)
    WHERE publish_asset IS NOT NULL AND state <> 'published';
CREATE TABLE oc_knowledge_review_revisions (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL, draft BLOB NOT NULL, revision INTEGER NOT NULL,
    input TEXT NOT NULL, input_digest TEXT NOT NULL,
    policy_version INTEGER, prepare_job BLOB, prepared TEXT, digest TEXT, decision TEXT, reason TEXT,
    PRIMARY KEY (tenant_id, workspace_id, draft, revision),
    UNIQUE (tenant_id, workspace_id, prepare_job),
    CHECK ((prepare_job IS NULL) = (policy_version IS NULL)),
    CHECK ((prepared IS NULL) = (digest IS NULL)),
    CHECK ((decision IS NULL) = (reason IS NULL)),
    FOREIGN KEY (tenant_id, workspace_id, draft) REFERENCES oc_knowledge_reviews(tenant_id, workspace_id, id),
    FOREIGN KEY (tenant_id, workspace_id, prepare_job) REFERENCES oc_jobs(tenant_id, workspace_id, id)
);
