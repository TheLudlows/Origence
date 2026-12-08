-- Optional, per-library policies. A changed policy starts a new epoch.
CREATE TABLE oc_derived_policies (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL, library BLOB NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('wiki','graph')), enabled INTEGER NOT NULL,
    revision INTEGER NOT NULL, recipe TEXT NOT NULL,
    PRIMARY KEY(tenant_id,workspace_id,library,kind),
    FOREIGN KEY(tenant_id,workspace_id,library) REFERENCES oc_knowledge_bases(tenant_id,workspace_id,id)
);
-- The generation UUID is also the durable job id. A manifest is written once.
CREATE TABLE oc_derived_builds (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL, generation BLOB NOT NULL,
    library BLOB NOT NULL, kind TEXT NOT NULL, revision INTEGER NOT NULL,
    recipe TEXT NOT NULL, asset BLOB NOT NULL, version INTEGER NOT NULL, source BLOB NOT NULL,
    cause BLOB NOT NULL, manifest TEXT, digest TEXT,
    PRIMARY KEY(tenant_id,workspace_id,generation),
    UNIQUE(tenant_id,workspace_id,library,kind,revision,asset,cause),
    CHECK ((manifest IS NULL) = (digest IS NULL)),
    FOREIGN KEY(tenant_id,workspace_id,library,kind) REFERENCES oc_derived_policies(tenant_id,workspace_id,library,kind),
    FOREIGN KEY(tenant_id,workspace_id,generation) REFERENCES oc_jobs(tenant_id,workspace_id,id)
);
CREATE TABLE oc_derived_slots (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL, library BLOB NOT NULL, kind TEXT NOT NULL,
    asset BLOB NOT NULL, desired BLOB NOT NULL, active BLOB,
    PRIMARY KEY(tenant_id,workspace_id,library,kind,asset),
    FOREIGN KEY(tenant_id,workspace_id,desired) REFERENCES oc_derived_builds(tenant_id,workspace_id,generation),
    FOREIGN KEY(tenant_id,workspace_id,active) REFERENCES oc_derived_builds(tenant_id,workspace_id,generation)
);
-- Only the active shard's lookup rows are indexed, replaced with its pointer.
CREATE TABLE oc_derived_lookup (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL, library BLOB NOT NULL, kind TEXT NOT NULL,
    revision INTEGER NOT NULL, term TEXT NOT NULL, generation BLOB NOT NULL, unit INTEGER NOT NULL, asset BLOB NOT NULL,
    PRIMARY KEY(tenant_id,workspace_id,library,kind,revision,term,generation,unit),
    FOREIGN KEY(tenant_id,workspace_id,generation) REFERENCES oc_derived_builds(tenant_id,workspace_id,generation)
);
CREATE INDEX oc_derived_lookup_retire ON oc_derived_lookup(tenant_id,workspace_id,generation);
CREATE TABLE oc_derived_dependencies (
    tenant_id BLOB NOT NULL, workspace_id BLOB NOT NULL, library BLOB NOT NULL, kind TEXT NOT NULL,
    target TEXT NOT NULL, dependency BLOB NOT NULL, owner BLOB NOT NULL, revision INTEGER NOT NULL,
    PRIMARY KEY(tenant_id,workspace_id,target,dependency,library,kind,owner),
    FOREIGN KEY(tenant_id,workspace_id,library,kind) REFERENCES oc_derived_policies(tenant_id,workspace_id,library,kind)
);
CREATE INDEX oc_derived_dependencies_owner ON oc_derived_dependencies(tenant_id,workspace_id,library,kind,owner);

-- Only queued work incurs the priority index. Existing original jobs keep their
-- created_at order; planners and compilers are considered after ordinary work.
CREATE INDEX oc_jobs_derived_priority ON oc_jobs((operation IN ('build_derived','replan_derived')), created_at)
WHERE state IN ('pending','retry_wait') AND NOT cancel_requested;
