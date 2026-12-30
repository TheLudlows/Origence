"""Check smoke entry points and the archive client's tool contract without a model."""
from pathlib import Path
import subprocess
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

import live_archive_smoke as smoke


class SmokeEntrypointTests(unittest.TestCase):
    def test_optimized_python_is_rejected_before_starting_services(self):
        tools = Path(__file__).resolve().parent
        for name, options in (
            ("private_archive_smoke.py", ["--hook-recovery", "--anyseek-binary", tools]),
            ("directory_sync_smoke.py", []),
            ("knowledge_review_smoke.py", []),
        ):
            with self.subTest(script=name):
                result = subprocess.run(
                    [sys.executable, "-O", tools / name, "--binary", tools, *options],
                    capture_output=True, text=True, timeout=10,
                )
                self.assertEqual(result.returncode, 2, result.stderr)
                self.assertIn("without optimization", result.stderr)


class ArchiveScenarioTests(unittest.TestCase):
    def test_client_prompts_fit_the_archive_only_tool_list(self):
        turns = [smoke.archive_case(), smoke.archive_case()]
        host = Mock()
        host.request.side_effect = [
            {"answer": turn["answer"], "question": "Synthetic archive check"} for turn in turns
        ]
        report = {"sessions": []}
        with patch.object(smoke, "run_client", return_value={}) as client:
            smoke.round_trip(SimpleNamespace(), Path("."), host, "session", turns, 0, report)
        self.assertEqual([call.args[5] for call in client.call_args_list], [
            ["context_turn_archive"],
            ["context_turn_get", "context_turn_archive"],
            ["context_turn_get"],
        ])
        for call in client.call_args_list:
            prompt = call.args[4]
            self.assertNotIn("Create Run", prompt)
            self.assertNotIn("Prepare it", prompt)
            if call.args[6]:
                self.assertNotIn(call.args[6], prompt)
        self.assertEqual([call.args[0] for call in host.request.call_args_list], [
            f"/v1/sessions/session/turns/{turn['turn_id']}" for turn in turns
        ])
