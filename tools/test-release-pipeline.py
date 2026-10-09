#!/usr/bin/env python3
"""Run real release packaging with synthetic compiler/Linux outputs.

Bash, Python, tar, sha256sum, flock, snapshotting, validation and publication
are real. Cargo, objcopy, firmware and Linux/QEMU version inputs are fixtures;
these tests make no native build, guest boot or reproducibility claim.
"""

import fcntl
import json
import os
import shlex
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import build_d1_disk as d1
import release_artifacts as release
import release_test_fixtures as fixture


class ReleasePipelineTest(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix="veridian-release-pipeline-")
        self.addCleanup(self.temporary.cleanup)
        self.cwd = Path(self.temporary.name)
        self.repo = self.cwd / "source repository with spaces"
        for directory in ("tools/linux-guest", "manifest", "target/ovmf", "assist_engine/fixtures"):
            (self.repo / directory).mkdir(parents=True, exist_ok=True)
        for relative in ("tools/release.sh", "tools/manifest.py", "tools/manifest-roster.sh",
                         "tools/release_artifacts.py", "tools/build_d1_disk.py", "tools/release_test_fixtures.py",
                         "manifest/userland.toml", "rust-toolchain.toml", "Cargo.lock"):
            shutil.copy2(fixture.TOOLS.parent / relative, self.repo / relative)
        # Baseline replay replaces only the actual shell script; all test
        # inputs and recording stubs remain byte-identical.
        if os.environ.get("RELEASE_PIPELINE_BASELINE_SCRIPT"):
            shutil.copy2(os.environ["RELEASE_PIPELINE_BASELINE_SCRIPT"], self.repo / "tools/release.sh")
        (self.repo / "target/ovmf/OVMF.fd").write_bytes(b"fixture firmware\n")
        (self.repo / "assist_engine/fixtures/stories260k.gguf").write_bytes(d1.model_gguf())
        self.output = self.cwd / "release output with spaces"
        self.trace = self.cwd / "cargo trace.jsonl"
        self.bin = self.cwd / "bin"
        self.bin.mkdir()
        self.env = {**os.environ, "PATH": str(self.bin) + os.pathsep + os.environ["PATH"],
                    "RELEASE_CARGO_TRACE": str(self.trace), "RELEASE_FIXTURE_TOOLS": str(self.repo / "tools")}
        for key in ("USERLAND_MANIFEST", "BASH_ENV", "RUSTFLAGS", "CARGO_TARGET_DIR"):
            self.env.pop(key, None)
        self.executable("cargo", f"#!{sys.executable}\n" + '''import json, os, sys
from pathlib import Path
sys.path.insert(0, os.environ["RELEASE_FIXTURE_TOOLS"])
from release_test_fixtures import pe_image
args = sys.argv[1:]
package = args[args.index("-p") + 1]
target = args[args.index("--target") + 1]
with open(os.environ["RELEASE_CARGO_TRACE"], "a") as trace:
    trace.write(json.dumps({"args": args, "rustflags": os.environ.get("RUSTFLAGS", ""),
                            "target_dir": os.environ["CARGO_TARGET_DIR"]}) + "\\n")
if os.environ.get("RELEASE_FAIL_PACKAGE") == package:
    sys.exit(81)
if package == "veridian-bootloader":
    for variable in ("RELEASE_MUTATE_COMPOSITION", "RELEASE_MUTATE_MODEL"):
        if os.environ.get(variable):
            Path(os.environ[variable]).write_bytes(b"changed after snapshot\\n")
path = Path(os.environ["CARGO_TARGET_DIR"]) / target / "release"
path.mkdir(parents=True, exist_ok=True)
if package == "veridian-bootloader":
    data = b"invalid PE" if os.environ.get("RELEASE_BAD_PE") else pe_image(int(os.environ.get("RELEASE_PE_STAMP", "12345")))
    (path / "veridian-bootloader.efi").write_bytes(data)
else:
    data = b"\\x7fELF fixture " + package.encode()
    if package == "veridian-kernel":
        data += os.environ.get("RELEASE_KERNEL_VARIANT", "stable").encode()
    (path / package).write_bytes(data)
''')
        self.executable("llvm-objcopy", f"#!{sys.executable}\nimport shutil,sys\nshutil.copyfile(sys.argv[-2], sys.argv[-1])\n")
        self.executable("git", '''#!/bin/sh
case "$*" in
    'rev-parse HEAD') printf '%s\\n' "${RELEASE_SOURCE_COMMIT:-0000000000000000000000000000000000000001}" ;;
    'status --porcelain') [ "${RELEASE_SOURCE_DIRTY:-no}" = no ] || printf '%s\\n' ' M fixture' ;;
    *) exit 82 ;;
esac
exit 0
''')
        self.executable("rustc", '''#!/bin/sh
[ "$*" = '--version' ] || exit 82
printf '%s\\n' "${RELEASE_RUSTC_VERSION:-rustc fixture}"
''')
        self.executable("qemu-system-x86_64", '''#!/bin/sh
[ "$*" = '--version' ] || exit 82
printf '%s\\n' 'QEMU fixture'
''')
        self.executable("make", '''#!/bin/sh
printf '%s\\n' 'LINUX_VERSION=7.1.13'
''')
        linux = self.repo / "tools/linux-guest/build.sh"
        linux.write_text('''#!/usr/bin/env bash
set -euo pipefail
BUILDROOT_VERSION="2026.08"
BUILDROOT_SHA256="4444444444444444444444444444444444444444444444444444444444444444"
[[ "${RELEASE_FAIL_LINUX:-0}" == 0 ]] || exit 83
mkdir -p target/linux-guest/buildroot-2026.08/output
printf '%s\\n' 'fixture linux kernel' > target/linux-guest/bzImage
printf '%s\\n' 'fixture initramfs' > target/linux-guest/initramfs.cpio
''')
        linux.chmod(0o755)

    def executable(self, name, content):
        path = self.bin / name
        path.write_text(content)
        path.chmod(0o755)

    def run_release(self, *args, **environment):
        return subprocess.run(["bash", str(self.repo / "tools/release.sh"), "--out", str(self.output),
                               "--jobs", "2", *map(str, args)], cwd=self.cwd,
                              env={**self.env, **environment}, text=True, capture_output=True, timeout=30)

    def build(self, *args, **environment):
        result = self.run_release(*args, **environment)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        return result

    def calls(self):
        return [json.loads(line) for line in self.trace.read_text().splitlines()] if self.trace.exists() else []

    def profile(self, text=None):
        path = self.cwd / "selected profile with spaces.toml"
        path.write_bytes(fixture.DEFAULT_COMPOSITION if text is None else text.encode())
        return path

    def assert_no_temporary_outputs(self):
        self.assertFalse(list(self.cwd.glob("*.stage.*")))
        self.assertFalse(list(self.cwd.glob("*.previous.*")))

    def cache_marker(self, root):
        (root / "cargo-target").mkdir(exist_ok=True)
        (root / "cargo-target/keep").write_bytes(b"previous private cache")

    def test_full_default_packaging_validates_every_shipped_byte(self):
        self.build()
        result, pins, _ = release.check(self.output)
        self.assertEqual(result["artifacts"], 29)
        self.assertEqual(pins["composition_sha256"], release.digest(fixture.DEFAULT_COMPOSITION))
        self.assertEqual((self.output / "metadata/userland.toml").read_bytes(), fixture.DEFAULT_COMPOSITION)
        self.assertEqual(len(self.calls()), 24)
        self.assert_no_temporary_outputs()

    def test_full_no_assistant_profile_has_no_model_or_assistant_build(self):
        self.build("--no-assistant")
        result, pins, _ = release.check(self.output)
        self.assertEqual(result["artifacts"], 28)
        self.assertEqual(pins["model_sha256"], "none")
        self.assertFalse(any("assistant" in call["args"] for call in self.calls()))

    def test_custom_member_with_spaces_and_backslashes_is_packed_and_hashed(self):
        text = fixture.DEFAULT_COMPOSITION.decode() + '\n[[member]]\nname = "local"\nkind = "service"\nelf = "-local é\\name.elf"\npackage = "local"\n'
        self.build("--manifest", self.profile(text))
        self.assertEqual(release.check(self.output)[0]["artifacts"], 30)
        checksum = subprocess.run(["sha256sum", "-c", "--quiet", "MANIFEST.sha256"], cwd=self.output, capture_output=True)
        self.assertEqual(checksum.returncode, 0, checksum.stderr)

    def test_two_complete_builds_verify_with_normalized_pe_and_clean_linux(self):
        self.build()
        linux_marker = self.repo / "target/linux-guest/buildroot-2026.08/output/old"
        linux_marker.write_bytes(b"must clean before rebuild")
        result = self.build("--verify", RELEASE_PE_STAMP="98765")
        rebuilt = Path(str(self.output) + ".verify")
        self.assertIn("[VERIFY] PASS", result.stdout)
        self.assertFalse(linux_marker.exists())
        self.assertFalse(release.compare(self.output, rebuilt)["source_changed"])
        self.assertNotEqual(self.calls()[0]["target_dir"], self.calls()[24]["target_dir"])

    def test_source_only_change_is_allowed_during_full_verify(self):
        self.build()
        result = self.build("--verify", RELEASE_SOURCE_COMMIT="a" * 40, RELEASE_SOURCE_DIRTY="yes")
        self.assertIn("source_changed': True", result.stdout)
        self.assertIn("[VERIFY] PASS", result.stdout)

    def test_artifact_drift_keeps_completed_rebuild_and_reference(self):
        self.build()
        reference = fixture.tree_bytes(self.output)
        result = self.run_release("--verify", RELEASE_KERNEL_VARIANT="different")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("DRIFT", result.stderr)
        self.assertIn("kernel.bin", result.stderr)
        self.assertEqual(fixture.tree_bytes(self.output), reference)
        release.check(Path(str(self.output) + ".verify"))

    def test_input_pin_drift_is_not_hidden_by_source_commit_substring(self):
        self.build(RELEASE_RUSTC_VERSION="source_commit=compiler one")
        result = self.run_release("--verify", RELEASE_RUSTC_VERSION="source_commit=compiler two")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("rustc_version", result.stderr)
        self.assertIn("DRIFT", result.stderr)

    def test_corrupt_reference_is_refused_before_any_build_or_rebuild_cleanup(self):
        self.build()
        rebuilt = Path(str(self.output) + ".verify")
        fixture.bundle(rebuilt)
        self.cache_marker(rebuilt)
        before = fixture.tree_bytes(rebuilt)
        calls = len(self.calls())
        (self.output / "linux-guest/bzImage").write_bytes(b"corrupt reference")
        result = self.run_release("--verify")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("checksum mismatch", result.stderr)
        self.assertEqual(len(self.calls()), calls)
        self.assertEqual(fixture.tree_bytes(rebuilt), before)

    def test_compile_failure_keeps_existing_release_byte_for_byte(self):
        self.build()
        self.cache_marker(self.output)
        before = fixture.tree_bytes(self.output)
        result = self.run_release(RELEASE_FAIL_PACKAGE="shell", RELEASE_KERNEL_VARIANT="failed update")
        self.assertEqual(result.returncode, 81, result.stderr)
        self.assertEqual(fixture.tree_bytes(self.output), before)
        self.assert_no_temporary_outputs()

    def test_linux_failure_keeps_existing_release_byte_for_byte(self):
        self.build()
        before = fixture.tree_bytes(self.output)
        result = self.run_release(RELEASE_FAIL_LINUX="1", RELEASE_KERNEL_VARIANT="failed update")
        self.assertEqual(result.returncode, 83, result.stderr)
        self.assertEqual(fixture.tree_bytes(self.output), before)
        self.assert_no_temporary_outputs()

    def test_invalid_pe_keeps_existing_release_byte_for_byte(self):
        self.build()
        before = fixture.tree_bytes(self.output)
        result = self.run_release(RELEASE_BAD_PE="1")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("DOS/PE", result.stderr)
        self.assertEqual(fixture.tree_bytes(self.output), before)
        self.assert_no_temporary_outputs()

    def test_failed_verify_keeps_previous_completed_rebuild(self):
        self.build()
        self.build("--verify")
        rebuilt = Path(str(self.output) + ".verify")
        self.cache_marker(rebuilt)
        before = fixture.tree_bytes(rebuilt)
        result = self.run_release("--verify", RELEASE_FAIL_PACKAGE="init")
        self.assertEqual(result.returncode, 81, result.stderr)
        self.assertEqual(fixture.tree_bytes(rebuilt), before)
        self.assert_no_temporary_outputs()

    def test_profile_replacement_removes_old_optional_artifacts_and_private_caches(self):
        self.build()
        self.cache_marker(self.output)
        self.build("--no-assistant")
        self.assertFalse((self.output / "userland/assistant.elf").exists())
        self.assertFalse((self.output / "cargo-target/keep").exists())
        self.assertEqual(release.check(self.output)[0]["artifacts"], 28)

    def test_unknown_nonempty_output_is_never_removed(self):
        self.output.mkdir()
        (self.output / "keep").write_bytes(b"unrelated output")
        result = self.run_release()
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertFalse(self.calls())
        self.assertEqual((self.output / "keep").read_bytes(), b"unrelated output")

    def test_unknown_previous_verify_output_is_preserved(self):
        self.build()
        rebuilt = Path(str(self.output) + ".verify")
        rebuilt.mkdir()
        (rebuilt / "keep").write_bytes(b"unrelated rebuild")
        calls = len(self.calls())
        result = self.run_release("--verify")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertEqual(len(self.calls()), calls)
        self.assertEqual((rebuilt / "keep").read_bytes(), b"unrelated rebuild")

    def test_missing_model_is_refused_before_output_or_build(self):
        (self.repo / "assist_engine/fixtures/stories260k.gguf").unlink()
        result = self.run_release()
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("requires stories260k.gguf", result.stderr)
        self.assertFalse(self.calls())
        self.assertFalse(self.output.exists())

    def test_no_assistant_build_does_not_require_host_model(self):
        (self.repo / "assist_engine/fixtures/stories260k.gguf").unlink()
        self.build("--no-assistant")
        release.check(self.output)

    def test_noncanonical_init_and_nested_member_are_refused_before_build(self):
        original = fixture.DEFAULT_COMPOSITION.decode()
        for text, message in ((original.replace('features = "blk-conf-profile"', 'features = "other"', 1), "unsupported init"),
                              (original.replace('elf = "registry.elf"', 'elf = "nested/registry.elf"', 1), "member name")):
            with self.subTest(message=message):
                result = self.run_release("--manifest", self.profile(text))
                self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
                self.assertIn(message, result.stderr)
                self.assertFalse(self.calls())
                self.assertFalse(self.output.exists())

    def test_required_assistant_cannot_be_dropped_before_build(self):
        text = fixture.DEFAULT_COMPOSITION.decode().replace('optional = "yes"\n', 'optional = "no"\n', 1)
        result = self.run_release("--no-assistant", "--manifest", self.profile(text))
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("optional assistant", result.stderr)
        self.assertFalse(self.calls())

    def test_bad_parallelism_is_refused_before_output_or_build(self):
        for jobs in ("0", "-1", "words", "2.5"):
            with self.subTest(jobs=jobs):
                result = self.run_release("--jobs", jobs)
                self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
                self.assertIn("positive integer", result.stderr)
                self.assertFalse(self.calls())
                self.assertFalse(self.output.exists())

    def test_source_repository_cannot_be_the_output(self):
        result = self.run_release("--out", self.repo)
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("source repository", result.stderr)
        self.assertFalse(self.calls())

    def test_shared_cache_lock_refuses_concurrent_build_before_cargo(self):
        with open(self.repo / "target/.release.lock", "w") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            result = self.run_release()
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("another release build", result.stderr)
        self.assertFalse(self.calls())
        self.assertFalse(self.output.exists())

    def test_build_consumes_snapshot_despite_later_manifest_and_model_edits(self):
        path = self.profile()
        model = self.repo / "assist_engine/fixtures/stories260k.gguf"
        self.build("--manifest", path, RELEASE_MUTATE_COMPOSITION=str(path), RELEASE_MUTATE_MODEL=str(model))
        _, pins, _ = release.check(self.output)
        self.assertEqual((self.output / "metadata/userland.toml").read_bytes(), fixture.DEFAULT_COMPOSITION)
        self.assertEqual(pins["model_sha256"], release.digest(d1.model_gguf()))
        self.assertEqual(path.read_bytes(), b"changed after snapshot\n")
        self.assertEqual(model.read_bytes(), b"changed after snapshot\n")

    def test_linker_and_feature_recipes_remain_canonical(self):
        self.build()
        calls = self.calls()
        self.assertIn(release.KERNEL_FEATURES, calls[1]["args"])
        self.assertIn(release.INIT_FEATURES, calls[2]["args"])
        self.assertIn("-Tinit/linker.ld", calls[2]["rustflags"])
        self.assertTrue(all("-Tagent.ld" in call["rustflags"] for call in calls[3:]))


if __name__ == "__main__":
    unittest.main()
