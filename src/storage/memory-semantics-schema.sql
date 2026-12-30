CREATE TABLE oc_memory_properties (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL, predicate TEXT NOT NULL,
    definition TEXT NOT NULL, created_by BLOB NOT NULL, created_at INTEGER NOT NULL,
    PRIMARY KEY (tenant_id, workspace_id, predicate),
    FOREIGN KEY (tenant_id, workspace_id) REFERENCES oc_workspaces(tenant_id, id)
);

-- Empty preferences disable admission but retain a monotonic revocation
-- boundary. A key rotation preserves this row, a newly issued key does not.
CREATE TABLE oc_private_memory_preferences (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL, owner_logical_key_id BLOB NOT NULL,
    version INTEGER NOT NULL CHECK (version > 0), preferences TEXT NOT NULL,
    PRIMARY KEY (tenant_id, workspace_id, owner_logical_key_id),
    FOREIGN KEY (tenant_id, workspace_id) REFERENCES oc_workspaces(tenant_id, id)
);

-- Every topic belongs to a stable logical key. Authored topics use an authored:
-- identity-key namespace; derived topics retain their evidence revisions.
CREATE TABLE oc_long_term_memories (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL, id BLOB NOT NULL,
    identity_key TEXT NOT NULL, identity_json TEXT NOT NULL,
    owner_logical_key_id BLOB NOT NULL CHECK (owner_logical_key_id != x'00000000000000000000000000000000'),
    member_active INTEGER NOT NULL DEFAULT 0 CHECK (member_active IN (0, 1)),
    current_version INTEGER NOT NULL DEFAULT 0 CHECK (current_version >= 0),
    PRIMARY KEY (tenant_id, workspace_id, id),
    UNIQUE (tenant_id, workspace_id, owner_logical_key_id, identity_key),
    FOREIGN KEY (tenant_id, workspace_id) REFERENCES oc_workspaces(tenant_id, id)
);

CREATE INDEX oc_member_memory_active ON oc_long_term_memories(tenant_id, workspace_id, owner_logical_key_id, id)
    WHERE member_active=1;

CREATE TABLE oc_long_term_memory_versions (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL, memory_id BLOB NOT NULL,
    version INTEGER NOT NULL CHECK (version > 0),
    created_at INTEGER NOT NULL, member_content TEXT,
    PRIMARY KEY (tenant_id, workspace_id, memory_id, version),
    FOREIGN KEY (tenant_id, workspace_id, memory_id)
        REFERENCES oc_long_term_memories(tenant_id, workspace_id, id)
);

-- The quote and its source never change. The half-open version interval records
-- when that evidence supported a derived memory, including source withdrawal.
CREATE TABLE oc_long_term_memory_facts (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL, source_event_id BLOB NOT NULL,
    ordinal INTEGER NOT NULL CHECK (ordinal >= 0), memory_id BLOB NOT NULL,
    statement TEXT NOT NULL, effective_at_ms INTEGER, archive TEXT,
    introduced_version INTEGER NOT NULL, withdrawn_version INTEGER,
    CHECK (withdrawn_version IS NULL OR withdrawn_version > introduced_version),
    PRIMARY KEY (tenant_id, workspace_id, source_event_id, ordinal),
    FOREIGN KEY (tenant_id, workspace_id, source_event_id)
        REFERENCES oc_events(tenant_id, workspace_id, id),
    FOREIGN KEY (tenant_id, workspace_id, memory_id, introduced_version)
        REFERENCES oc_long_term_memory_versions(tenant_id, workspace_id, memory_id, version),
    FOREIGN KEY (tenant_id, workspace_id, memory_id, withdrawn_version)
        REFERENCES oc_long_term_memory_versions(tenant_id, workspace_id, memory_id, version)
);

CREATE INDEX oc_long_term_memory_fact_history ON oc_long_term_memory_facts(
    tenant_id, workspace_id, memory_id, introduced_version, source_event_id, ordinal
);
CREATE INDEX oc_long_term_memory_fact_live ON oc_long_term_memory_facts(
    tenant_id, workspace_id, memory_id, introduced_version, source_event_id, ordinal
) WHERE withdrawn_version IS NULL;

-- One entry per distinct lexical term in a current member version or live
-- fact. The source and ordinal identify a fact; authored versions have no event.
CREATE TABLE oc_memory_terms (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL, owner_logical_key_id BLOB NOT NULL,
    memory_id BLOB NOT NULL, version INTEGER NOT NULL, ordinal INTEGER NOT NULL,
    source_event_id BLOB, term TEXT NOT NULL,
    PRIMARY KEY (tenant_id, workspace_id, memory_id, version, ordinal, term),
    FOREIGN KEY (tenant_id, workspace_id, memory_id, version)
        REFERENCES oc_long_term_memory_versions(tenant_id, workspace_id, memory_id, version),
    FOREIGN KEY (tenant_id, workspace_id, source_event_id, ordinal)
        REFERENCES oc_long_term_memory_facts(tenant_id, workspace_id, source_event_id, ordinal)
) WITHOUT ROWID;
CREATE INDEX oc_memory_term_lookup ON oc_memory_terms(
    tenant_id, workspace_id, owner_logical_key_id, term, memory_id, source_event_id, ordinal
);
-- Corrections, explicit reservations and retractions all close evidence here.
CREATE TRIGGER oc_memory_fact_closed AFTER UPDATE OF withdrawn_version ON oc_long_term_memory_facts
WHEN NEW.withdrawn_version IS NOT NULL
BEGIN
    DELETE FROM oc_memory_terms WHERE tenant_id=NEW.tenant_id AND workspace_id=NEW.workspace_id
        AND memory_id=NEW.memory_id AND version=NEW.introduced_version AND ordinal=NEW.ordinal;
END;
