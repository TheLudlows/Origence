CREATE TABLE oc_key_sessions (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL,
    logical_key_id BLOB NOT NULL, session_id BLOB NOT NULL,
    PRIMARY KEY (tenant_id, workspace_id, logical_key_id),
    UNIQUE (tenant_id, workspace_id, session_id)
);
CREATE TABLE oc_session_turns (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL,
    session_id BLOB NOT NULL, turn_id BLOB NOT NULL,
    source_event_id BLOB NOT NULL, request_hash TEXT NOT NULL,
    created_by BLOB NOT NULL, created_at INTEGER NOT NULL,
    archive_thread_id BLOB, archive_sequence INTEGER CHECK (archive_sequence > 0),
    archive_client TEXT CHECK (archive_client IN ('codex','claude_code')),
    CHECK ((archive_thread_id IS NULL) = (archive_sequence IS NULL)),
    CHECK (archive_thread_id IS NOT NULL OR archive_client IS NULL),
    PRIMARY KEY (tenant_id, workspace_id, session_id, turn_id),
    UNIQUE (tenant_id, workspace_id, source_event_id)
);
CREATE INDEX oc_archive_thread_turns
    ON oc_session_turns(tenant_id,workspace_id,session_id,archive_thread_id,archive_sequence)
    WHERE archive_thread_id IS NOT NULL;
CREATE INDEX oc_archive_threads
    ON oc_session_turns(tenant_id,workspace_id,archive_thread_id)
    WHERE archive_thread_id IS NOT NULL;
CREATE TABLE oc_session_turn_evidence (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL,
    session_id BLOB NOT NULL, turn_id BLOB NOT NULL,
    evidence_ref_id BLOB NOT NULL, ordinal INTEGER NOT NULL CHECK (ordinal >= 0),
    evidence TEXT NOT NULL,
    PRIMARY KEY (tenant_id, workspace_id, session_id, turn_id, evidence_ref_id),
    UNIQUE (tenant_id, workspace_id, session_id, turn_id, ordinal)
);
CREATE TABLE oc_feedback (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL,
    principal_id BLOB NOT NULL, feedback_id BLOB NOT NULL,
    session_id BLOB NOT NULL, turn_id BLOB NOT NULL,
    request_hash TEXT NOT NULL, feedback TEXT NOT NULL, created_at INTEGER NOT NULL,
    feedback_sequence INTEGER NOT NULL CHECK (feedback_sequence > 0),
    PRIMARY KEY (tenant_id, workspace_id, principal_id, feedback_id),
    UNIQUE (tenant_id, workspace_id, feedback_sequence)
);
CREATE INDEX oc_feedback_turn ON oc_feedback(tenant_id, workspace_id, session_id, turn_id);
