#!/usr/bin/env python3
"""Regression tests for GitHub event to ABI replay-bound selection."""

import unittest

from run_abi_freeze_check import REPLAY_BASE_ENV, check_environment


class ReplayBaseSelectionTest(unittest.TestCase):
    def test_new_branch_push_leaves_bound_for_guard_auto_detection(self):
        environment = check_environment(
            "push",
            {"before": "0" * 40},
            {"PATH": "/bin", REPLAY_BASE_ENV: "stale-value"},
        )
        self.assertNotIn(REPLAY_BASE_ENV, environment)

    def test_existing_branch_push_uses_before_sha(self):
        before = "1" * 40
        environment = check_environment(
            "push",
            {"before": before},
            {"PATH": "/bin", REPLAY_BASE_ENV: "stale-value"},
        )
        self.assertEqual(environment[REPLAY_BASE_ENV], before)

    def test_pull_request_uses_base_sha(self):
        base = "2" * 40
        environment = check_environment(
            "pull_request",
            {"before": "0" * 40, "pull_request": {"base": {"sha": base}}},
            {"PATH": "/bin"},
        )
        self.assertEqual(environment[REPLAY_BASE_ENV], base)

    def test_invalid_push_bound_fails_closed(self):
        with self.assertRaisesRegex(ValueError, "valid before SHA"):
            check_environment("push", {"before": "not-a-sha"}, {})

    def test_unsupported_event_fails_closed(self):
        with self.assertRaisesRegex(ValueError, "unsupported GitHub event"):
            check_environment("workflow_dispatch", {}, {})


if __name__ == "__main__":
    unittest.main()
