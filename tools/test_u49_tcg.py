#!/usr/bin/env python3
"""Validate that the U49 observer distinguishes child status and refusal recovery."""
import importlib
import unittest
from unittest.mock import patch

runner = importlib.import_module("run-u49-tcg")


class Session:
    def __init__(self, replies):
        self.replies = iter(replies)
        self.commands = []

    def command(self, text):
        self.commands.append(text)
        return next(self.replies)


class Observer(unittest.TestCase):
    def test_verified_exit_runs_the_carried_file_lifecycle(self):
        session = Session(["help run", "wait pid=77 exited code=7", "u49-prompt-recovered"])
        records = []
        with patch.object(runner.u48, "exercise") as lifecycle:
            runner.exercise(session, records)
            lifecycle.assert_called_once_with(session, records)
        self.assertTrue(records[1]["child_completed"])
        self.assertFalse(records[1]["bounded_refusal"])

    def test_uncertain_reply_with_recovered_prompt_has_no_child_claim(self):
        session = Session(["help run", "run: launch deadline launch=possible (pid unconfirmed; no automatic retry)", "u49-prompt-recovered"])
        records = []
        with patch.object(runner.u48, "exercise") as lifecycle:
            runner.exercise(session, records)
            lifecycle.assert_not_called()
        self.assertFalse(records[1]["child_completed"])
        self.assertTrue(records[1]["bounded_refusal"])

    def test_spawn_message_without_exit_or_diagnostic_cannot_pass(self):
        with self.assertRaises(AssertionError):
            runner.exercise(Session(["help run", "spawned bye pid=77 state=live"]), [])

    def test_transport_failure_recovery_is_a_refusal_not_a_child_exit(self):
        records = []
        with patch.object(runner.u48, "exercise") as lifecycle:
            runner.exercise(Session(["help run", "run: launch transport failure launch=possible", "u49-prompt-recovered"]), records)
            lifecycle.assert_not_called()
        self.assertFalse(records[1]["child_completed"])
        self.assertTrue(records[1]["bounded_refusal"])

    def test_refusal_without_following_prompt_command_cannot_pass(self):
        with self.assertRaises(AssertionError):
            runner.exercise(Session(["help run", "run: launch deadline launch=not-started", "missing"]), [])


if __name__ == "__main__":
    unittest.main()
