#!/usr/bin/env python3
"""Fixture-based unit tests for tools/serial_log_markers.py (stdlib only).

Run: python3 tools/test_serial_log_markers.py
Fixtures are synthetic serial logs in memory / temp files; no QEMU needed
and no boot evidence is claimed -- they pin parser semantics only.
"""

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import serial_log_markers as slm

GREEN_LOG = """\
[R02BI3B] smp=1 semantics BspOnly mask=0x1 zero AP targets
[R02BI3AF0] BSP-only before INIT
[R02BI1] topology frozen cpus=1 compatibility=BspOnly
"""
GREEN_SIDECAR = "iter1_exit_status=124\niter1_timeout_status=timed_out\n"


def verdict_of(log, sidecar_text):
    parsed = slm.parse_serial_log(log)
    sidecar = slm.parse_sidecar(sidecar_text) if sidecar_text is not None else None
    return slm.classify(parsed, sidecar), parsed, sidecar


class MarkerTests(unittest.TestCase):
    def test_all_three_markers_detected(self):
        verdict, parsed, _ = verdict_of(GREEN_LOG, GREEN_SIDECAR)
        self.assertEqual(parsed["markers_found"], 3)
        self.assertTrue(all(parsed["markers"].values()))
        self.assertEqual(verdict, "GREEN")

    def test_missing_one_marker_is_red(self):
        log = GREEN_LOG.replace("[R02BI3AF0] BSP-only before INIT\n", "")
        verdict, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertEqual(parsed["markers_found"], 2)
        self.assertFalse(parsed["markers"]["marker_r02bi3af0"])
        self.assertEqual(verdict, "RED")

    def test_unanchored_expectation_text_is_not_evidence(self):
        log = (
            "note: [R02BI3B] smp=1 semantics BspOnly mask=0x1 zero AP targets\n"
            "BSP-only before INIT\n"
            "[R02BI1] topology frozen cpus=1 compatibility=BspOnly extra\n"
        )
        _, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertEqual(parsed["markers_found"], 0)

    def test_topology_marker_requires_bsp_only_compatibility(self):
        log = GREEN_LOG.replace("compatibility=BspOnly", "compatibility=Online")
        _, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertFalse(parsed["markers"]["marker_r02bi1_topology"])


class TimeoutSemanticsTests(unittest.TestCase):
    def test_exit_124_is_timeout_idle_success(self):
        verdict, _, sidecar = verdict_of(GREEN_LOG, GREEN_SIDECAR)
        self.assertEqual(sidecar["exit_status"], 124)
        self.assertEqual(sidecar["timeout_status"], "timed_out")
        self.assertEqual(verdict, "GREEN")

    def test_non_124_exit_is_red_even_with_markers(self):
        verdict, _, sidecar = verdict_of(
            GREEN_LOG, "iter1_exit_status=1\niter1_timeout_status=not_timed_out\n"
        )
        self.assertEqual(sidecar["timeout_status"], "not_timed_out")
        self.assertEqual(verdict, "RED")

    def test_missing_sidecar_is_incomplete_never_guessed(self):
        verdict, _, sidecar = verdict_of(GREEN_LOG, None)
        self.assertIsNone(sidecar)
        self.assertEqual(verdict, "INCOMPLETE")

    def test_overall_exit_status_used_when_iter1_absent(self):
        verdict, _, sidecar = verdict_of(
            GREEN_LOG, "exit_status=124\ntimeout_status=timed_out\n"
        )
        self.assertEqual(sidecar["exit_status"], 124)
        self.assertEqual(verdict, "GREEN")

    def test_timeout_status_derived_from_exit_124(self):
        _, _, sidecar = verdict_of(GREEN_LOG, "iter1_exit_status=124\n")
        self.assertEqual(sidecar["timeout_status"], "timed_out")


class WxAuditTests(unittest.TestCase):
    WX_FAIL_LOG = GREEN_LOG + (
        "[PTE-AUDIT] identity 0x0-0x100000000: 2 W+X violation(s), 0 unreadable table(s)\n"
        "[PTE-AUDIT] VIOL virt=0x0 phys=0x0 entry=0x83\n"
        "[PTE-AUDIT] VIOL virt=0x200000 phys=0x200000 entry=0x200083\n"
        "[PTE-AUDIT] identity: FAIL\n"
    )
    WX_PASS_LOG = GREEN_LOG + (
        "[PTE-AUDIT] kernel 0xffffffffffff80000000-0xffffffff00000000: 0 W+X violation(s), 0 unreadable table(s)\n"
        "[PTE-AUDIT] kernel: PASS\n"
    )

    def test_wx_violations_surfaced_and_verdict_stays_marker_based(self):
        verdict, parsed, _ = verdict_of(self.WX_FAIL_LOG, GREEN_SIDECAR)
        self.assertEqual(parsed["wx_violation_total"], 2)
        self.assertEqual(parsed["wx_viol_lines"], 2)
        self.assertEqual(parsed["wx_verdicts"], {"identity": "FAIL"})
        self.assertEqual(parsed["wx_status"], "violations")
        self.assertEqual(verdict, "GREEN")

    def test_wx_clean_pass(self):
        _, parsed, _ = verdict_of(self.WX_PASS_LOG, GREEN_SIDECAR)
        self.assertEqual(parsed["wx_status"], "clean")
        self.assertEqual(parsed["wx_violation_total"], 0)
        self.assertEqual(parsed["wx_verdicts"], {"kernel": "PASS"})

    def test_wx_absent_when_no_audit_lines(self):
        _, parsed, _ = verdict_of(GREEN_LOG, GREEN_SIDECAR)
        self.assertEqual(parsed["wx_status"], "absent")
        self.assertEqual(parsed["wx_headers"], [])

    def test_wx_unreadable_tables_fail_closed(self):
        log = GREEN_LOG + (
            "[PTE-AUDIT] identity 0x0-0x100000000: 0 W+X violation(s), 1 unreadable table(s)\n"
            "[PTE-AUDIT] identity: FAIL\n"
        )
        _, parsed, _ = verdict_of(log, GREEN_SIDECAR)
        self.assertEqual(parsed["wx_unreadable_total"], 1)
        self.assertEqual(parsed["wx_status"], "unreadable")


class CliTests(unittest.TestCase):
    def run_cli(self, log_text, sidecar_text=None):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        (root / "boot.log").write_text(log_text)
        argv = [
            sys.executable,
            str(Path(__file__).with_name("serial_log_markers.py")),
            "--log",
            str(root / "boot.log"),
        ]
        if sidecar_text is not None:
            (root / "boot.cmd.txt").write_text(sidecar_text)
            argv += ["--sidecar", str(root / "boot.cmd.txt")]
        return subprocess.run(argv, capture_output=True, text=True)

    def test_cli_green_exit_0(self):
        proc = self.run_cli(GREEN_LOG, GREEN_SIDECAR)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("verdict=GREEN", proc.stdout)
        self.assertIn("markers_found=3/3", proc.stdout)
        self.assertIn("sidecar_exit_status=124", proc.stdout)
        self.assertIn("wx_status=absent", proc.stdout)

    def test_cli_red_exit_1_on_missing_marker(self):
        proc = self.run_cli(GREEN_LOG.replace("BSP-only before INIT\n", ""), GREEN_SIDECAR)
        self.assertEqual(proc.returncode, 1)
        self.assertIn("verdict=RED", proc.stdout)
        self.assertIn("marker_r02bi3af0=missing", proc.stdout)

    def test_cli_missing_log_exit_2(self):
        proc = subprocess.run(
            [
                sys.executable,
                str(Path(__file__).with_name("serial_log_markers.py")),
                "--log",
                "/nonexistent/boot.log",
            ],
            capture_output=True,
            text=True,
        )
        self.assertEqual(proc.returncode, 2)


if __name__ == "__main__":
    unittest.main(verbosity=2)
