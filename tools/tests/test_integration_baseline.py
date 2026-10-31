"""Negative cases for accepting source-bound component boot evidence."""
import importlib.util
from pathlib import Path
import unittest
import re
import subprocess

spec = importlib.util.spec_from_file_location(
    "baseline", Path(__file__).resolve().parents[1] / "check-integration-baseline.py")
baseline = importlib.util.module_from_spec(spec)
spec.loader.exec_module(baseline)

GOOD = """[KERN] VeridianOS boot
[KERN] BootInfo validated (magic=0x564552494449414e)
[A1] vspace destroy: PASS leaves=8 tables=7 free_before=19943 free_after=19943
[A2] cspace destroy: PASS cnodes=1 untypeds=1 frames=1 phys_freed=4194304 pmm_before=19943 pmm_after=19943
[CM] booted 1 component(s)
[RX] alive tid=0x15
[RX] retype ok: granted untyped authority live
[RX] exiting
[A3] process exit: PASS pmm=19943 registries restored (report)
[AUD055] lifetime: switches=1 deferred_wakes=0 delete_busy=0 stale_events=0 stale_completions=0
"""


class SerialEvidence(unittest.TestCase):
    def test_complete_conserving_boot(self):
        self.assertEqual(baseline.validate_serial(GOOD)["switches"], 1)

    def test_truncation_and_reordered_delivery(self):
        for bad in [GOOD.split("[RX] exiting")[0],
                    GOOD.replace("[RX] exiting\n", "") + "[RX] exiting\n"]:
            with self.assertRaises(ValueError):
                baseline.validate_serial(bad)

    def test_frame_loss_refuses_despite_pass_word(self):
        for field in ["free_after=19943", "pmm_after=19943"]:
            with self.assertRaises(ValueError):
                baseline.validate_serial(GOOD.replace(field, field.replace("19943", "19942")))

    def test_fault_after_markers_refuses(self):
        for fault in ["[KERN PANIC] teardown", "[USERFAULT] ring-3 fault", "[CM] rejected reason=hash"]:
            with self.assertRaises(ValueError):
                baseline.validate_serial(GOOD + fault)

    def test_stale_completion_and_no_switch_refuse(self):
        for before, after in [("switches=1", "switches=0"),
                              ("stale_events=0", "stale_events=1"),
                              ("stale_completions=0", "stale_completions=1")]:
            with self.assertRaises(ValueError):
                baseline.validate_serial(GOOD.replace(before, after))

    def test_concatenated_marker_is_not_a_new_line(self):
        bad = GOOD.replace("[RX] retype ok: granted untyped authority live\n[RX] exiting",
                           "[RX] retype ok:[RX] exiting")
        with self.assertRaises(ValueError):
            baseline.validate_serial(bad)

    def test_ilc_launch_error_is_not_a_negative_pass(self):
        source = (Path(__file__).resolve().parents[1] / "test-verify-r02b-ilc-log.sh").read_text()
        body = re.search(r"expect_fail\(\) \{.*?^}", source, re.MULTILINE | re.DOTALL)[0]
        script = ("tmpdir=$(mktemp -d)\ntrap 'rm -rf \"$tmpdir\"' EXIT\npass=0; fail=0\n"
                  + body + '\nexpect_fail launch bash -c "exit 126"\n[[ "$pass" -eq 0 && "$fail" -eq 1 ]]\n')
        result = subprocess.run(["bash", "-c", script], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_quoted_markers_are_not_execution(self):
        with self.assertRaises(ValueError):
            baseline.validate_serial("\n".join("echo " + line for line in GOOD.splitlines()))


if __name__ == "__main__":
    unittest.main()
