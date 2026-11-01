#!/usr/bin/env python3
"""Reject misleading, partial or unrelated Ring 3 native evidence."""
from pathlib import Path
from runpy import run_path
import unittest

P = run_path(str(Path(__file__).resolve().parents[1] / "run-ioport-ring3.py"))
validate = P["validate_serial"]
GOOD = "\n".join([P["START"], P["ALLOWED"],
    "[#GP DEBUG] RIP=0x400007 CS=0x23 err=0x0 RSP=0x7ffefffe3fe0", P["DENIED"],
    "[IO3] counters before=0x0000000000000006 at_fault=0x0000000000000006 receiver=0x0000000000000007",
    P["RECOVERED"], P["CLEANED"], P["PASS"]])
BAD_OLD = "\n".join([P["START"], P["ALLOWED"], P["UNSAFE"]])


class Evidence(unittest.TestCase):
    def refused(self, text, before=False):
        with self.assertRaises(ValueError):
            validate(text, 0x400007, before)

    def test_complete_native_chain(self):
        result = validate(GOOD.replace("\n", "\r\n"), 0x400007)
        self.assertEqual((result["before"], result["receiver"]), (6, 7))

    def test_wrong_fault_instruction_privilege_error_or_stack(self):
        for a, b in [("RIP=0x400007", "RIP=0x400008"), ("CS=0x23", "CS=0x8"),
                     ("err=0x0", "err=0x1"), ("RSP=0x7ffefffe3fe0", "RSP=0xffff800000000000")]:
            with self.subTest(b=b):
                self.refused(GOOD.replace(a, b))

    def test_missing_or_multiple_gp(self):
        gp = GOOD.splitlines()[2]
        self.refused(GOOD.replace(gp, ""))
        self.refused(GOOD + "\n" + gp)

    def test_switch_before_and_after_sample(self):
        self.refused(GOOD.replace("at_fault=0x0000000000000006", "at_fault=0x0000000000000008"))
        self.refused(GOOD.replace("receiver=0x0000000000000007", "receiver=0x0000000000000009"))

    def test_truncated_or_missing_recovery_and_cleanup(self):
        for marker in [P["RECOVERED"], P["CLEANED"], P["PASS"]]:
            self.refused(GOOD.replace(marker, ""))

    def test_late_failure_and_panic(self):
        for extra in ["[IO3] FAIL late", "KERNEL PANIC", "[USERFAULT]", "[#PF-EMERG]"]:
            self.refused(GOOD + "\n" + extra)

    def test_quoted_duplicate_or_out_of_order_markers(self):
        self.refused(GOOD.replace(P["PASS"], "echo " + P["PASS"]))
        self.refused(GOOD + "\n" + P["PASS"])
        self.refused(GOOD.replace(P["RECOVERED"], P["CLEANED"]).replace(P["CLEANED"] + "\n" + P["CLEANED"],
                      P["CLEANED"] + "\n" + P["RECOVERED"]))

    def test_negative_control_requires_unsafe_return(self):
        self.assertEqual(validate(BAD_OLD, 0x400007, True), dict(unsafe_return=True))
        for text in ["", "QEMU launch failed", BAD_OLD.replace(P["UNSAFE"], "[IO3] FAIL self revoke failed"),
                     GOOD, BAD_OLD + "\n" + GOOD.splitlines()[2]]:
            self.refused(text, True)


if __name__ == "__main__":
    unittest.main()
