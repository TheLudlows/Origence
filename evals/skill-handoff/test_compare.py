"""Synthetic structural checks only. No real model, signer or business decision."""
import unittest
from unittest.mock import patch

from compare import compare
import pilot
import test_pilot


class PairTests(unittest.TestCase):
    def setUp(self):
        fixture = test_pilot.CurrentEvidenceTests()
        fixture.setUp()
        self.addCleanup(fixture.doCleanups)
        self.fixture = fixture
        fixture.freeze["skill_pair"] = {"expense_review": {
            "controls_sha256": "1" * 64, "package_digest": "2" * 64, "instructions_sha256": "3" * 64}}
        self.freeze_hash = fixture.save("freeze.json", fixture.freeze)["sha256"]
        fixture.delivery["freeze_sha256"] = self.freeze_hash
        fixture.delivery["skill_pair"] = dict(controls_sha256="1" * 64, package_digest="2" * 64,
            native_instructions_sha256="3" * 64, session_sha256="4" * 64, order=1)
        fixture.index["skill_pair"] = dict(used=True, repeat_corrections=1, elapsed_ms=1250,
            human_ms=None, tokens=150, cost_microusd=None, judgment="FAIL")

    def report(self):
        f = self.fixture
        f.seal()
        return compare(f.path, f.options["freeze_path"], self.freeze_hash)

    def test_regression_stays_visible_and_unknown_cost_is_not_zero(self):
        f = self.fixture
        self.assertEqual(self.report()["comparison"]["expense_review"], {"NOT_RUN": 8})
        row = next(r for r in f.sheet["cases"] if r["id"] == f.row["id"] and r["arm"] == "baseline")
        row.update(outcome="COMPLETED", reviewer="fixture", evidence=["base-index.json"],
                   independent_success=True, verified_checks=row["required_checks"])
        control = dict(f.delivery["skill_pair"], session_sha256="5" * 64, package_digest=None,
                       native_instructions_sha256=None, order=2)
        baseline = dict(f.delivery, arm="baseline", skill_pair=control)
        index = dict(row, skill_pair=dict(f.index["skill_pair"], judgment="PASS", used=False),
                     delivery=f.save("base-input.json", baseline),
                     output=f.save("base-output.json", {"fixture": "answer"}),
                     independent_original=f.save("base-review.json", {"fixture": "review"}))
        row["evidence_sha256"] = f.save("base-index.json", index)["sha256"]
        with patch.object(pilot, "score", wraps=pilot.score) as score:
            report = self.report()
        self.assertEqual(score.call_count, 1)
        self.assertEqual(report["comparison"]["expense_review"], {"NOT_RUN": 7, "regression": 1})
        group = report["groups"]["expense_review/reuse"]
        self.assertEqual(group["cost_microusd"], {"total": None, "recorded": 0})
        self.assertEqual(group["repeat_corrections"], {"total": 1, "recorded": 1})
        self.assertEqual(group["reported_loads"], 1)
        self.assertEqual(group["reported_uses"], 1)
        self.assertEqual(report["groups"]["expense_review/baseline"]["reported_uses"], 0)
        self.assertIsNone(report["groups"]["database_wait/reuse"]["task_success_rate"])
        f.delivery["skill_pair"]["session_sha256"] = control["session_sha256"]
        with self.assertRaisesRegex(ValueError, "reused session"):
            self.report()

    def test_unknown_usage_preserves_the_denominator_and_unjudged_status(self):
        self.fixture.index["skill_pair"].update(used=None, judgment="UNKNOWN")
        report = self.report()
        group = report["groups"]["expense_review/reuse"]
        self.assertIsNone(group["reported_uses"])
        self.assertEqual((group["tasks"], group["judged"], group["task_success_rate"]), (8, 0, None))
        self.assertEqual(report["pairs"][self.fixture.row["id"]]["reuse"]["status"], "UNKNOWN")

    def test_comparison_checks_freeze_delivery_arm_and_independent_original(self):
        f = self.fixture
        f.seal()
        with self.assertRaisesRegex(ValueError, "freeze SHA-256"):
            compare(f.path, f.options["freeze_path"], "0" * 64)
        f.delivery["arm"] = "baseline"
        with self.assertRaisesRegex(ValueError, "delivery does not match"):
            self.report()
        f.delivery["arm"] = "reuse"
        f.index["independent_original"] = f.index["output"]
        with self.assertRaisesRegex(ValueError, "duplicate or reserved"):
            self.report()

    def test_wrong_controls_package_or_unobserved_use_is_rejected(self):
        card = self.fixture.delivery["skill_pair"]
        for key, value in (("controls_sha256", "a" * 64), ("package_digest", "b" * 64),
                           ("native_instructions_sha256", None), ("native_instructions_sha256", "c" * 64),
                           ("order", 3)):
            self.fixture.delivery["skill_pair"] = dict(card, **{key: value})
            with self.subTest(key=key), self.assertRaises(ValueError):
                self.report()
        self.fixture.delivery["skill_pair"] = card
        self.fixture.index["skill_pair"]["cost_microusd"] = -1
        with self.assertRaises(ValueError):
            self.report()
