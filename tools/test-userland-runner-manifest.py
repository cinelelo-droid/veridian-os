#!/usr/bin/env python3
"""Run the actual userland runner through manifest preflight, without a build."""

import os
import shlex
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parent.parent
RUNNER = ROOT / "tools" / "run-userland-tcg.sh"
MANIFEST = ROOT / "manifest" / "userland.toml"

EXTRA_PROGRAM = '''
[[member]]
name = "local"
kind = "program"
elf = "user-local.elf"
package = "local"
run = "local"
'''

BUILD_STOP = 81


class RunnerManifestTest(unittest.TestCase):
    runner = RUNNER

    def setUp(self):
        self.directory = tempfile.TemporaryDirectory(prefix="veridian-runner-manifest-")
        self.addCleanup(self.directory.cleanup)
        self.cwd = Path(self.directory.name)
        self.bin = self.cwd / "bin"
        self.bin.mkdir()
        self.artifacts = self.cwd / "artifacts"
        self.cargo_trace = self.cwd / "cargo-called.txt"
        self.env = os.environ.copy()
        self.env.pop("USERLAND_MANIFEST", None)
        self.env.pop("RUN_ROOT", None)
        self.env["PATH"] = str(self.bin) + os.pathsep + self.env["PATH"]
        self.env["RUNNER_CARGO_TRACE"] = str(self.cargo_trace)
        # The first actual build is a deliberate stop, never a Cargo run.
        self.executable("cargo", '''#!/bin/sh
printf '%s\\n' "$*" >> "$RUNNER_CARGO_TRACE"
exit 81
''')
        for name in ["rustc", "qemu-system-x86_64"]:
            self.executable(name, "#!/bin/sh\nexit 82\n")

    def executable(self, name, text):
        path = self.bin / name
        path.write_text(text, encoding="utf-8")
        path.chmod(0o755)

    def profile(self, text=None, name="profile.toml"):
        path = self.cwd / name
        path.write_text(
            MANIFEST.read_text(encoding="utf-8") + EXTRA_PROGRAM if text is None else text,
            encoding="utf-8",
        )
        return path

    def run_runner(self, *args, env=None):
        return subprocess.run(
            ["bash", str(self.runner), "--run-root", str(self.artifacts), *map(str, args)],
            cwd=self.cwd,
            env=self.env if env is None else env,
            text=True,
            encoding="utf-8",
            capture_output=True,
            timeout=10,
        )

    def assert_build_started(self, result, count):
        self.assertEqual(result.returncode, BUILD_STOP, result.stderr)
        self.assertIn(f"declares {count} members", result.stdout)
        self.assertEqual(
            self.cargo_trace.read_text(encoding="utf-8"),
            "build -p veridian-bootloader --target x86_64-unknown-uefi --release\n",
        )

    def assert_preflight_error(self, result, diagnostic):
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn(diagnostic, result.stderr)
        self.assertNotIn("[BUILD]", result.stdout)
        self.assertFalse(self.cargo_trace.exists(), result.stdout)
        self.assertFalse(self.artifacts.exists(), "Invalid manifest created artifact directories")

    def members_fault(self, payload, status):
        # check still executes the real Python tool. Only the members
        # subprocess is replaced, to test Bash's handling of its status.
        self.executable("python3", f'''#!/bin/sh
case "$1" in
    */manifest.py)
        if [ "$2" = "members" ]; then
            printf '%s' {shlex.quote(payload)}
            printf '%s\\n' 'fixture members status {status}' >&2
            exit {status}
        fi
        ;;
esac
exec {shlex.quote(sys.executable)} "$@"
''')

    def test_default_manifest_from_another_working_directory(self):
        self.assert_build_started(self.run_runner(), 21)

    def test_explicit_absolute_profile_selects_its_roster(self):
        profile = self.profile()
        result = self.run_runner("--manifest", profile)
        self.assert_build_started(result, 22)
        self.assertIn(str(profile), result.stdout)

    def test_explicit_relative_profile_with_spaces_uses_caller_directory(self):
        profile = self.profile(name="profile with spaces.toml")
        self.assert_build_started(self.run_runner("--manifest", profile.name), 22)

    def test_relative_environment_profile_uses_caller_directory(self):
        profile = self.profile()
        env = {**self.env, "USERLAND_MANIFEST": profile.name}
        self.assert_build_started(self.run_runner(env=env), 22)

    def test_absolute_environment_profile_selects_its_roster(self):
        profile = self.profile()
        env = {**self.env, "USERLAND_MANIFEST": str(profile)}
        self.assert_build_started(self.run_runner(env=env), 22)

    def test_explicit_profile_overrides_a_missing_environment_profile(self):
        profile = self.profile()
        env = {**self.env, "USERLAND_MANIFEST": str(self.cwd / "missing.toml")}
        self.assert_build_started(self.run_runner("--manifest", profile, env=env), 22)

    def test_bad_grammar_stops_before_build_and_artifacts(self):
        profile = self.profile('schema = "userland-1"\n[[member]]\nname = 123\n')
        self.assert_preflight_error(self.run_runner("--manifest", profile), "non-string value")

    def test_incomplete_member_stops_before_build_and_artifacts(self):
        text = MANIFEST.read_text(encoding="utf-8").replace('kind = "init"\n', '', 1)
        profile = self.profile(text)
        self.assert_preflight_error(self.run_runner("--manifest", profile), "missing keys ['kind']")

    def test_empty_package_stops_before_build_and_artifacts(self):
        text = MANIFEST.read_text(encoding="utf-8").replace('package = "init"', 'package = ""', 1)
        self.assert_preflight_error(
            self.run_runner("--manifest", self.profile(text)), "empty required values ['package']",
        )

    def test_invalid_optional_stops_before_build_and_artifacts(self):
        text = MANIFEST.read_text(encoding="utf-8").replace('optional = "yes"\n', 'optional = "maybe"\n', 1)
        self.assert_preflight_error(self.run_runner("--manifest", self.profile(text)), "bad optional")

    def test_staging_delimiter_stops_before_build_and_artifacts(self):
        text = MANIFEST.read_text(encoding="utf-8").replace(
            'features = "blk-conf-profile"', 'features = "blk-conf-profile|extra-column"', 1,
        )
        self.assert_preflight_error(
            self.run_runner("--manifest", self.profile(text)), "unrepresentable staging value for 'features'",
        )

    def test_staging_nul_stops_before_build_and_artifacts(self):
        text = MANIFEST.read_text(encoding="utf-8").replace(
            'features = "blk-conf-profile"', 'features = "blk-conf-profile\x00suffix"', 1,
        )
        self.assert_preflight_error(
            self.run_runner("--manifest", self.profile(text)), "unrepresentable staging value for 'features'",
        )

    def test_duplicate_schema_stops_before_build_and_artifacts(self):
        text = 'schema = "ignored"\n' + MANIFEST.read_text(encoding="utf-8")
        self.assert_preflight_error(self.run_runner("--manifest", self.profile(text)), "duplicate schema")

    def test_missing_expected_member_stops_before_build_and_artifacts(self):
        text = MANIFEST.read_text(encoding="utf-8").replace('name = "echo"', 'name = "renamed"')
        profile = self.profile(text)
        self.assert_preflight_error(self.run_runner("--manifest", profile), "expected member 'echo'")

    def test_wrong_program_staging_name_stops_before_build_and_artifacts(self):
        text = MANIFEST.read_text(encoding="utf-8").replace('run = "echo"', 'run = "different"')
        profile = self.profile(text)
        self.assert_preflight_error(self.run_runner("--manifest", profile), "run='different'")

    def test_missing_profile_stops_before_build_and_artifacts(self):
        profile = self.cwd / "does-not-exist.toml"
        self.assert_preflight_error(self.run_runner("--manifest", profile), "manifest not found")

    def test_non_utf8_profile_stops_before_build_and_artifacts(self):
        profile = self.cwd / "non-utf8.toml"
        profile.write_bytes(b'\xffschema = "userland-1"\n')
        self.assert_preflight_error(self.run_runner("--manifest", profile), "utf-8")

    def test_failed_members_command_cannot_stage_its_partial_output(self):
        self.members_fault("init|init|EFI/veridian/init.elf|init|||no\n", 9)
        self.assert_preflight_error(self.run_runner(), "cannot read manifest members")

    def test_empty_members_command_stops_before_artifacts(self):
        self.members_fault("", 0)
        self.assert_preflight_error(self.run_runner(), "manifest declared no members")

    def test_empty_environment_override_is_reported(self):
        self.assert_preflight_error(
            self.run_runner(env={**self.env, "USERLAND_MANIFEST": ""}),
            "manifest path must not be empty",
        )

    def test_help_does_not_read_a_profile_or_start_a_build(self):
        result = self.run_runner("--help", env={**self.env, "USERLAND_MANIFEST": "absent.toml"})
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("--manifest", result.stdout)
        self.assertFalse(self.cargo_trace.exists())
        self.assertFalse(self.artifacts.exists())


if __name__ == "__main__":
    unittest.main()
