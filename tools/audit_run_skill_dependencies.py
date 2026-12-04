#!/usr/bin/env python3
"""Count Skill records with Run sources in an authorized, standalone SQLite snapshot."""
import argparse
from contextlib import closing
import json
from pathlib import Path
import sqlite3
from uuid import UUID


def has_run_source(value):
    sources = json.loads(value)
    if not isinstance(sources, list) or not sources:
        raise ValueError("invalid Skill source list")
    for source in sources:
        if not isinstance(source, dict) or source.get("kind") not in ("asset", "run"):
            raise ValueError("invalid Skill source kind")
    return any(source["kind"] == "run" for source in sources)


def inventory(snapshot):
    snapshot = snapshot.resolve(strict=True)
    if not snapshot.is_file() or any(
        Path(str(snapshot) + suffix).exists() for suffix in ("-wal", "-shm", "-journal")
    ):
        raise ValueError("a standalone SQLite backup without sidecars is required")
    uri = snapshot.as_uri() + "?mode=ro&immutable=1"
    with closing(sqlite3.connect(uri, uri=True)) as db:
        db.execute("PRAGMA query_only=ON")
        totals = {
            (tenant, workspace): {
                "tenant_id": str(UUID(bytes=tenant)),
                "workspace_id": str(UUID(bytes=workspace)),
                "drafts_with_run": 0,
                "pending_reviews_with_run": 0,
                "approved_reviews_with_run": 0,
                "unwithdrawn_packages_with_run": 0,
                "withdrawn_packages_with_run": 0,
            }
            for tenant, workspace in db.execute("SELECT tenant_id,id FROM oc_workspaces")
        }
        heads = {
            (tenant, workspace, candidate): revision
            for tenant, workspace, candidate, revision in db.execute(
                "SELECT tenant_id,workspace_id,id,current_revision FROM oc_skill_candidates"
            )
        }
        missing = set(heads)
        run_candidates = set()
        for tenant, workspace, candidate, revision, sources in db.execute(
            "SELECT tenant_id,workspace_id,candidate_id,revision,"
            "json_extract(content,'$.sources') FROM oc_skill_revisions"
        ):
            key = tenant, workspace, candidate
            if heads.get(key) == revision:
                missing.remove(key)
                if has_run_source(sources):
                    run_candidates.add(key)
        if missing:
            raise ValueError("Skill candidate is missing its current revision")

        reviewed = set()
        for tenant, workspace, candidate, revision, decision in db.execute(
            "SELECT tenant_id,workspace_id,candidate_id,revision,decision "
            "FROM oc_skill_reviews WHERE decision IN ('pending','approved')"
        ):
            key = tenant, workspace, candidate
            if key in run_candidates and heads[key] == revision:
                totals[(tenant, workspace)][decision + "_reviews_with_run"] += 1
                reviewed.add(key)
        for tenant, workspace, _ in run_candidates - reviewed:
            totals[(tenant, workspace)]["drafts_with_run"] += 1

        for tenant, workspace, sources, withdrawn in db.execute(
            "SELECT tenant_id,workspace_id,sources,withdrawn FROM oc_skill_packages"
        ):
            if has_run_source(sources):
                state = "withdrawn" if withdrawn else "unwithdrawn"
                totals[(tenant, workspace)][state + "_packages_with_run"] += 1
    return [totals[scope] for scope in sorted(totals)]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("snapshot", type=Path, help="authorized standalone SQLite backup copy")
    args = parser.parse_args()
    try:
        report = inventory(args.snapshot)
    except (OSError, sqlite3.Error, TypeError, ValueError, KeyError):
        parser.exit(1, "Could not audit the standalone Origence SQLite snapshot.\n")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
