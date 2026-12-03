import json
from contextlib import closing
from pathlib import Path
import sqlite3
from tempfile import TemporaryDirectory
import unittest
from uuid import UUID

from audit_run_skill_dependencies import inventory


TENANT = UUID(int=1).bytes
WORKSPACE = UUID(int=2).bytes
OTHER = UUID(int=3).bytes
RUN = json.dumps([{
    "kind": "run", "run_id": str(UUID(int=32)), "through_sequence": 1, "digest": "a" * 64,
}])
ASSET = json.dumps([{
    "kind": "asset", "asset_id": str(UUID(int=33)), "version": 1, "content_sha256": "b" * 64,
}])


class InventoryTests(unittest.TestCase):
    def test_counts_current_reviews_and_frozen_packages_by_workspace(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "snapshot.sqlite"
            with closing(sqlite3.connect(path)) as db, db:
                db.execute("CREATE TABLE oc_workspaces(tenant_id BLOB,id BLOB)")
                root = Path(__file__).resolve().parents[1]
                db.executescript((root / "src/storage/skill-schema.sql").read_text())
                for workspace in (WORKSPACE, OTHER):
                    db.execute("INSERT INTO oc_workspaces VALUES (?,?)", (TENANT, workspace))

                def revision(workspace, candidate, number, sources, current):
                    key = TENANT, workspace, UUID(int=candidate).bytes
                    content = json.dumps({"sources": json.loads(sources), "private_notes": "synthetic private"})
                    db.execute("INSERT INTO oc_skill_revisions VALUES (?,?,?,?,?,0)", (*key, number, content))
                    if current:
                        db.execute("INSERT INTO oc_skill_candidates VALUES (?,?,?,?,?)", (*key, TENANT, number))

                def review(candidate, number, review_id, status):
                    db.execute("INSERT INTO oc_skill_reviews VALUES (?,?,?,?,?,'{}','digest',?,NULL,0)",
                               (TENANT, WORKSPACE, UUID(int=review_id).bytes, UUID(int=candidate).bytes, number, status))

                revision(WORKSPACE, 4, 1, RUN, True)
                review(4, 1, 10, "pending")
                revision(WORKSPACE, 5, 1, RUN, True)
                review(5, 1, 11, "approved")
                revision(WORKSPACE, 6, 1, RUN, False)
                review(6, 1, 12, "approved")
                revision(WORKSPACE, 6, 2, ASSET, True)
                revision(OTHER, 4, 1, RUN, True)
                for withdrawn, review_id in ((0, 12), (1, 11)):
                    db.execute("INSERT INTO oc_skill_packages VALUES (?,?,?,1,?,?,?,'digest',?,0)",
                               (TENANT, WORKSPACE, UUID(int=20 + withdrawn).bytes,
                                UUID(int=review_id).bytes, TENANT, RUN, withdrawn))
            original = path.read_bytes()
            active, other = inventory(path)
            self.assertEqual((active["drafts_with_run"], active["pending_reviews_with_run"],
                              active["approved_reviews_with_run"], active["unwithdrawn_packages_with_run"],
                              active["withdrawn_packages_with_run"]), (0, 1, 1, 1, 1))
            self.assertEqual(other["drafts_with_run"], 1)
            self.assertEqual(other["unwithdrawn_packages_with_run"], 0)
            self.assertNotIn("synthetic private", json.dumps([active, other]))
            self.assertEqual(path.read_bytes(), original)
            self.assertEqual(list(Path(tmp).iterdir()), [path])

    def test_rejects_a_snapshot_with_sqlite_sidecars(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "live.sqlite"
            path.touch()
            path.with_name("live.sqlite-wal").touch()
            with self.assertRaisesRegex(ValueError, "standalone SQLite backup"):
                inventory(path)
