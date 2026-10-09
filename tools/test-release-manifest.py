#!/usr/bin/env python3
"""Exercise the release manifest preflight without compiling release artifacts."""

import importlib.util
import shutil
import subprocess
import unittest
from pathlib import Path

import build_d1_disk
import release_test_fixtures

TOOLS = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location(
    "runner_contract", TOOLS / "test-userland-runner-manifest.py"
)
runner_contract = importlib.util.module_from_spec(spec)
spec.loader.exec_module(runner_contract)


class ReleaseManifestTest(runner_contract.RunnerManifestTest):
    def setUp(self):
        super().setUp()
        self.env.pop("BASH_ENV", None)
        # Copy the checked script/parser bytes into an isolated repository.
        # Its firmware fallback and input metadata are fixtures; Cargo stops
        # at its first call and never compiles or packages an artifact.
        self.repo = self.cwd / "release repository with spaces"
        for directory in ("tools", "manifest", "target/ovmf", "assist_engine/fixtures"):
            (self.repo / directory).mkdir(parents=True, exist_ok=True)
        for relative in (
            "tools/release.sh", "tools/manifest-roster.sh", "tools/manifest.py",
            "tools/release_artifacts.py", "tools/build_d1_disk.py",
            "manifest/userland.toml", "rust-toolchain.toml", "Cargo.lock",
        ):
            shutil.copy2(TOOLS.parent / relative, self.repo / relative)
        (self.repo / "target/ovmf/OVMF.fd").write_bytes(b"fixture firmware\n")
        (self.repo / "assist_engine/fixtures/stories260k.gguf").write_bytes(build_d1_disk.model_gguf())
        self.runner = self.repo / "tools/release.sh"
        self.executable("git", '''#!/bin/sh
case "$*" in
    'rev-parse HEAD') printf '%s\\n' '0000000000000000000000000000000000000001' ;;
    'status --porcelain') exit 0 ;;
    *) exit 82 ;;
esac
''')
        for name, version in (("rustc", "rustc fixture"), ("qemu-system-x86_64", "QEMU fixture")):
            self.executable(name, f'''#!/bin/sh
[ "$*" = '--version' ] || exit 82
printf '%s\\n' '{version}'
''')
        self.executable("llvm-objcopy", "#!/bin/sh\nexit 82\n")

    def run_runner(self, *args, env=None):
        return subprocess.run(
            ["bash", str(self.runner), "--out", str(self.artifacts), *map(str, args)],
            cwd=self.cwd,
            env=self.env if env is None else env,
            text=True,
            encoding="utf-8",
            capture_output=True,
            timeout=10,
        )

    def previous_release(self):
        self.artifacts.mkdir()
        reference = self.artifacts / "MANIFEST.sha256"
        reference.write_bytes(b"existing release manifest\n")
        rebuild = Path(str(self.artifacts) + ".verify")
        rebuild.mkdir()
        sentinel = rebuild / "keep.bin"
        sentinel.write_bytes(b"previous rebuild\x00\xff")
        return reference, sentinel

    def assert_verify_preflight_error(self, result, diagnostic, reference, sentinel):
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn(diagnostic, result.stderr)
        self.assertFalse(self.cargo_trace.exists(), result.stdout)
        self.assertNotIn("[RELEASE] out=", result.stdout)
        self.assertEqual(reference.read_bytes(), b"existing release manifest\n")
        self.assertEqual(sentinel.read_bytes(), b"previous rebuild\x00\xff")

    def test_explicit_profile_overrides_an_existing_environment_profile(self):
        selected = self.profile()
        environment = self.profile(
            runner_contract.MANIFEST.read_text(encoding="utf-8"), name="environment.toml",
        )
        self.assert_build_started(
            self.run_runner("--manifest", selected, env={**self.env, "USERLAND_MANIFEST": str(environment)}),
            22,
        )

    def test_verify_reader_failures_preserve_previous_output(self):
        reference, sentinel = self.previous_release()
        for payload, status, diagnostic in (
            ("init|init|EFI/veridian/init.elf|init|||no\n", 9, "cannot read manifest members"),
            ("", 0, "manifest declared no members"),
        ):
            with self.subTest(status=status):
                self.members_fault(payload, status)
                self.assert_verify_preflight_error(
                    self.run_runner("--verify"), diagnostic, reference, sentinel,
                )

    def test_verify_bad_grammar_preserves_previous_output(self):
        reference, sentinel = self.previous_release()
        profile = self.profile('schema = "userland-1"\n[[member]]\nname = 123\n')
        self.assert_verify_preflight_error(
            self.run_runner("--verify", "--manifest", profile),
            "non-string value", reference, sentinel,
        )

    def test_verify_bad_staging_fields_preserve_previous_output(self):
        reference, sentinel = self.previous_release()
        original = runner_contract.MANIFEST.read_text(encoding="utf-8")
        for text, diagnostic in (
            (original.replace('package = "init"', 'package = ""', 1), "empty required values ['package']"),
            (original.replace('optional = "yes"\n', 'optional = "maybe"\n', 1), "bad optional"),
            (original.replace('features = "blk-conf-profile"', 'features = "blk-conf-profile|extra"', 1), "unrepresentable staging value"),
            (original.replace('features = "blk-conf-profile"', 'features = "blk-conf-profile\x00extra"', 1), "unrepresentable staging value"),
            ('schema = "ignored"\n' + original, "duplicate schema"),
        ):
            with self.subTest(diagnostic=diagnostic):
                profile = self.profile(text)
                self.assert_verify_preflight_error(
                    self.run_runner("--verify", "--manifest", profile),
                    diagnostic, reference, sentinel,
                )

    def test_verify_valid_profile_build_failure_preserves_previous_rebuild(self):
        release_test_fixtures.bundle(self.artifacts)
        rebuild = Path(str(self.artifacts) + ".verify")
        release_test_fixtures.bundle(rebuild)
        (rebuild / "cargo-target").mkdir()
        sentinel = rebuild / "cargo-target/keep.bin"
        sentinel.write_bytes(b"previous rebuild\x00\xff")
        reference = self.artifacts / "MANIFEST.sha256"
        before = reference.read_bytes()
        self.assert_build_started(self.run_runner("--verify", "--manifest", self.profile()), 22)
        self.assertEqual(reference.read_bytes(), before)
        self.assertEqual(sentinel.read_bytes(), b"previous rebuild\x00\xff")
        self.assertTrue(sentinel.parent.is_dir())

    def test_no_assistant_keeps_the_selected_roster_before_build(self):
        self.assert_build_started(self.run_runner("--no-assistant", "--manifest", self.profile()), 22)

    def test_help_preserves_previous_rebuild_output(self):
        reference, sentinel = self.previous_release()
        result = self.run_runner("--verify", "--help", env={**self.env, "USERLAND_MANIFEST": "absent.toml"})
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("--manifest", result.stdout)
        self.assertFalse(self.cargo_trace.exists())
        self.assertEqual(reference.read_bytes(), b"existing release manifest\n")
        self.assertEqual(sentinel.read_bytes(), b"previous rebuild\x00\xff")


if __name__ == "__main__":
    unittest.main()
