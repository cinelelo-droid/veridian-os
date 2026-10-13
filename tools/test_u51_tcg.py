#!/usr/bin/env python3
"""Check raw native outcomes and exact-PID deferred completion assertions."""
import importlib
import unittest

runner = importlib.import_module("run-u51-tcg")


class Session:
    def __init__(self, *responses):
        self.responses = iter(responses)
        self.commands = []

    def command(self, text):
        self.commands.append(text)
        return next(self.responses)


class Outcomes(unittest.TestCase):
    def test_real_output_and_required_exit_code_both_must_be_present(self):
        session = Session("crc=123\nwait pid=42 exited code=0\n")
        records = []
        self.assertIn("crc=123", runner.checked_command(session, records, "run cksum x", "crc=123", 0))
        self.assertTrue(records[0]["completed"])

    def test_correct_output_with_a_wrong_exit_code_fails(self):
        with self.assertRaises(AssertionError):
            runner.checked_command(Session("crc=123\nwait pid=42 exited code=1"), [], "run cksum x", "crc=123", 0)

    def test_slow_child_is_observed_through_its_exact_pid(self):
        session = Session("wait pid=42 running", "crc=123\nwait pid=42 exited code=0")
        records = []
        runner.checked_command(session, records, "run cksum x", "crc=123", 0)
        self.assertEqual(session.commands, ["run cksum x", "wait -t 60s 42"])
        self.assertEqual(records[1]["expected_pid"], 42)
        self.assertTrue(records[1]["completed"])

    def test_a_different_child_cannot_confirm_deferred_completion(self):
        session = Session("wait pid=42 running", "crc=123\nwait pid=41 exited code=0")
        with self.assertRaises(AssertionError):
            runner.checked_command(session, [], "run cksum x", "crc=123", 0)

    def test_a_still_live_child_is_never_reported_as_success(self):
        session = Session("wait pid=42 running", "crc=123\nwait pid=42 running\nwait: deadline reached")
        with self.assertRaises(AssertionError):
            runner.checked_command(session, [], "run cksum x", "crc=123", 0)

    def test_fragmented_diagnostic_fields_require_every_provenance_field(self):
        fields = [runner.u50.raw_literal(x) for x in ("rm: err ", "read-only", "removal=not-removed")]
        good = "rm: err  pid=42 state=live\nread-only[registry] lookup\n removal=not-removed\nwait pid=42 exited code=1"
        runner.checked_command(Session(good), [], "run rm blk:x", fields, 1)
        with self.assertRaises(AssertionError):
            runner.checked_command(Session(good.replace("not-removed", "possible")), [], "run rm blk:x", fields, 1)

    def test_correct_exit_without_reference_crc_cannot_pass(self):
        with self.assertRaises(AssertionError):
            runner.checked_command(Session("crc=122\nwait pid=42 exited code=0"), [], "run cksum x", "crc=123", 0)


if __name__ == "__main__":
    unittest.main()
