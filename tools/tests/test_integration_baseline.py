"""Negative cases for accepting source-bound component boot evidence."""
import importlib.util
from pathlib import Path
import unittest
import re
import subprocess
import json
import shutil
import tempfile
from types import SimpleNamespace
from unittest import mock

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


class CampaignIsolation(unittest.TestCase):
    def test_campaigns_never_consume_the_requested_parent_as_a_build_target(self):
        with tempfile.TemporaryDirectory() as name:
            directory = Path(name)
            parent = directory / "shared-target"
            parent.mkdir()
            poison = parent / "foreign-artifact"
            poison.write_bytes(b"preserve old worktree output")
            targets = []
            for checkout in ["a", "b"]:
                root = directory / checkout
                root.mkdir()
                (root / "rust-toolchain.toml").write_text('[toolchain]\nchannel="nightly-2026-09-02"\n')
                args = SimpleNamespace(output=directory / (checkout + "-output"), target_dir=parent)
                def git(*args, **kwargs):
                    return SimpleNamespace(stdout="abc\n" if args[0] in {"rev-parse", "branch"} else "")
                with mock.patch.multiple(baseline, ROOT=root, git=git,
                        compare=lambda: dict(refs={"solo-integration": "abc"}),
                        sources=lambda: {"input": "1" * 64}):
                    campaign = baseline.Campaign(args)
                self.assertNotEqual(campaign.target, parent)
                self.assertEqual(campaign.target.parent, parent)
                self.assertEqual(campaign.env["CARGO_TARGET_DIR"], str(campaign.target))
                self.assertEqual(campaign.data["build_cache"]["checkout"], str(root))
                self.assertEqual(campaign.target.stat().st_mode & 0o777, 0o700)
                targets.append(campaign.target)
            self.assertNotEqual(*targets)
            self.assertEqual(poison.read_bytes(), b"preserve old worktree output")


class BinaryProvenance(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.checkout = self.root / "checkout"
        self.checkout.mkdir()
        self.pins = {"input": "1" * 64}
        self.inputs = baseline.build_inputs
        self.target, self.cache = self.inputs.allocate_target(self.root / "targets", self.checkout, self.pins, "nightly")
        self.output = self.root / "campaign"
        self.output.mkdir()
        shutil.copyfile(self.target / self.inputs.OWNER, self.output / self.cache["owner_snapshot"])
        self.spec = dict(binary="probe", package="pkg", executable="release/probe",
                         snapshot="binaries/probe", features=["fixture"])

    def event(self, spec=None):
        spec = spec or self.spec
        path = self.target / spec["executable"]
        return dict(reason="compiler-artifact", package_id="path+file://fixture#probe@0.1.0",
            manifest_path=str(self.checkout / spec["package"] / "Cargo.toml"),
            target=dict(name=spec["binary"], kind=["bin"], src_path=str(self.checkout / spec["package"] / "src/main.rs")),
            filenames=[str(path)], executable=str(path), fresh=False, features=spec["features"],
            profile=dict(opt_level="2", test=False))

    def text(self, *events):
        return "warning: workspace profile ignored\n" + "\n".join(json.dumps(e) for e in [*events, dict(reason="build-finished", success=True)]) + "\n"

    def make_build(self, name="build-probe", spec=None):
        spec = spec or self.spec
        executable = self.target / spec["executable"]
        executable.parent.mkdir(parents=True, exist_ok=True)
        executable.write_bytes(name.encode())
        log = self.output / (name + ".log")
        log.write_text(self.text(self.event(spec)))
        provenance = self.inputs.capture(log, self.cache, spec, self.output)
        return dict(name=name, exit=0, timed_out=False, log=log.name,
                    log_sha256=self.inputs.sha(log), build_provenance=provenance)

    def test_current_primary_and_warm_dependencies_are_accepted(self):
        dependency = self.event()
        dependency["target"] = dict(name="dependency", kind=["lib"])
        dependency["fresh"] = True
        event = self.event()
        self.assertEqual(self.inputs.primary_artifact(self.text(dependency, event), self.cache, self.spec), event)

    def test_foreign_checkout_manifest_is_refused(self):
        event = self.event()
        event["manifest_path"] = str(self.root / "foreign/pkg/Cargo.toml")
        with self.assertRaisesRegex(ValueError, "another checkout"):
            self.inputs.primary_artifact(self.text(event), self.cache, self.spec)

    def test_foreign_primary_source_is_refused(self):
        event = self.event()
        event["target"]["src_path"] = str(self.root / "foreign/pkg/src/main.rs")
        with self.assertRaisesRegex(ValueError, "primary source"):
            self.inputs.primary_artifact(self.text(event), self.cache, self.spec)

    def test_cached_or_missing_freshness_is_refused(self):
        for fresh in [True, None, 0]:
            event = self.event()
            event["fresh"] = fresh
            with self.assertRaisesRegex(ValueError, "reused from cache"):
                self.inputs.primary_artifact(self.text(event), self.cache, self.spec)

    def test_output_in_parent_or_another_target_is_refused(self):
        for path in [self.target.parent / "release/probe", self.root / "foreign/probe"]:
            event = self.event()
            event.update(executable=str(path), filenames=[str(path)])
            with self.assertRaisesRegex(ValueError, "private target"):
                self.inputs.primary_artifact(self.text(event), self.cache, self.spec)

    def test_missing_relative_or_unlisted_executable_is_refused(self):
        for value in [None, "release/probe", str(self.target / "release/probe")]:
            event = self.event()
            event.update(executable=value, filenames=[])
            with self.assertRaises(ValueError):
                self.inputs.primary_artifact(self.text(event), self.cache, self.spec)

    def test_missing_required_feature_is_refused(self):
        event = self.event()
        event["features"] = []
        with self.assertRaisesRegex(ValueError, "features"):
            self.inputs.primary_artifact(self.text(event), self.cache, self.spec)

    def test_duplicate_or_missing_primary_is_refused(self):
        event = self.event()
        for text in [self.text(), self.text(event, event)]:
            with self.assertRaisesRegex(ValueError, "one primary"):
                self.inputs.primary_artifact(text, self.cache, self.spec)

    def test_missing_failed_or_duplicate_build_completion_is_refused(self):
        event = self.event()
        for text in [json.dumps(event), self.text(event).replace('"success": true', '"success": false'),
                     self.text(event) + json.dumps(dict(reason="build-finished", success=True))]:
            with self.assertRaisesRegex(ValueError, "build-finished"):
                self.inputs.primary_artifact(text, self.cache, self.spec)

    def test_capture_survives_a_later_cargo_output_overwrite(self):
        step = self.make_build()
        (self.target / self.spec["executable"]).write_bytes(b"another profile now lives here")
        data = dict(build_cache=self.cache, source_sha256=self.pins, steps=[step])
        snapshots = self.inputs.verify_builds(self.output, data, {step["name"]: self.spec})
        self.assertEqual(snapshots[step["name"]].read_bytes(), step["name"].encode())

    def test_modified_snapshot_or_log_is_refused(self):
        step = self.make_build()
        data = dict(build_cache=self.cache, source_sha256=self.pins, steps=[step])
        for path in [self.output / self.spec["snapshot"], self.output / step["log"]]:
            original = path.read_bytes()
            path.write_bytes(original + b"changed")
            with self.assertRaises(ValueError):
                self.inputs.verify_builds(self.output, data, {step["name"]: self.spec})
            path.write_bytes(original)

    def test_capture_never_overwrites_a_snapshot(self):
        self.make_build()
        with self.assertRaises(FileExistsError):
            self.make_build()

    def test_changed_owner_or_source_inventory_is_refused(self):
        step = self.make_build()
        marker = self.target / self.inputs.OWNER
        marker.write_text("{}")
        with self.assertRaisesRegex(ValueError, "owner changed"):
            self.inputs.verify_live_owner(self.cache)
        data = dict(build_cache=self.cache, source_sha256={"input": "2" * 64}, steps=[step])
        with self.assertRaisesRegex(ValueError, "source inventory"):
            self.inputs.verify_builds(self.output, data, {step["name"]: self.spec})

    def test_unscoped_legacy_receipt_is_refused(self):
        with self.assertRaisesRegex(ValueError, "no private"):
            self.inputs.verify_builds(self.output, {}, {})

    def test_snapshot_path_escape_and_target_inside_checkout_are_refused(self):
        with self.assertRaisesRegex(ValueError, "owned directory"):
            self.inputs.owned_path(self.output, "../foreign")
        with self.assertRaisesRegex(ValueError, "outside the checkout"):
            self.inputs.allocate_target(self.checkout / "target", self.checkout, self.pins, "nightly")

    def image_fixture(self):
        plan = baseline.build_plan()
        steps = [self.make_build(name, spec) for name, spec in plan.items()]
        esp = self.output / "esp"
        data = dict(build_cache=self.cache, source_sha256=self.pins, steps=steps,
                    image_sha256={}, image_build_inputs={})
        for member, name, transform in [
            ("EFI/BOOT/BOOTX64.EFI", "build-bootloader", "copy"),
            ("EFI/veridian/init.elf", "build-init", "copy"),
            ("EFI/veridian/kernel.bin", "build-component-lifecycle", "objcopy")]:
            path = esp / member
            path.parent.mkdir(parents=True, exist_ok=True)
            snapshot = self.output / plan[name]["snapshot"]
            path.write_bytes(snapshot.read_bytes() if transform == "copy" else b"raw kernel")
            data["image_sha256"][member] = self.inputs.sha(path)
            data["image_build_inputs"][member] = dict(step=name, snapshot_sha256=self.inputs.sha(snapshot), transform=transform)
        tar = esp / "EFI/veridian/initramfs.tar"
        tar.write_bytes(b"tar fixture")
        data["image_sha256"]["EFI/veridian/initramfs.tar"] = self.inputs.sha(tar)
        log = self.output / "objcopy-lifecycle.log"
        log.write_bytes(b"")
        data["steps"].append(dict(name="objcopy-lifecycle", exit=0, timed_out=False,
            log=log.name, log_sha256=self.inputs.sha(log), argv=["objcopy", "-O", "binary",
                str(self.output / plan["build-component-lifecycle"]["snapshot"]), str(esp / "EFI/veridian/kernel.bin")]))
        return data, plan

    def test_complete_image_bindings_verify(self):
        data, plan = self.image_fixture()
        self.inputs.verify_image(self.output, data, plan)

    def test_staging_foreign_binary_is_refused_even_if_image_hash_is_updated(self):
        data, plan = self.image_fixture()
        member = "EFI/BOOT/BOOTX64.EFI"
        path = self.output / "esp" / member
        path.write_bytes(b"foreign cached binary")
        data["image_sha256"][member] = self.inputs.sha(path)
        with self.assertRaisesRegex(ValueError, "verified snapshot"):
            self.inputs.verify_image(self.output, data, plan)

    def test_objcopy_from_unverified_kernel_is_refused(self):
        data, plan = self.image_fixture()
        data["steps"][-1]["argv"][-2] = str(self.target / "foreign-kernel")
        with self.assertRaisesRegex(ValueError, "verified kernel snapshot"):
            self.inputs.verify_image(self.output, data, plan)


if __name__ == "__main__":
    unittest.main()
