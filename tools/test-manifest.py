#!/usr/bin/env python3
"""Exercise the manifest CLI as a developer or staging script would use it."""

import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parent.parent
TOOL = ROOT / "tools" / "manifest.py"
MANIFEST = ROOT / "manifest" / "userland.toml"

EXTRA_PROGRAM = '''
[[member]]
name = "local"
kind = "program"
elf = "user-local.elf"
package = "local"
run = "local"
'''


class ManifestCLITest(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory(prefix="veridian-manifest-")
        self.addCleanup(self.directory.cleanup)
        self.cwd = Path(self.directory.name)
        self.env = os.environ.copy()
        self.env.pop("USERLAND_MANIFEST", None)

    def run_tool(self, *args, env=None, cwd=None):
        return subprocess.run(
            [sys.executable, str(TOOL), *map(str, args)],
            cwd=self.cwd if cwd is None else cwd,
            env=self.env if env is None else env,
            text=True,
            encoding="utf-8",
            capture_output=True,
            timeout=10,
        )

    def write_profile(self, text=None, name="profile.toml"):
        path = self.cwd / name
        path.write_text(
            MANIFEST.read_text(encoding="utf-8") if text is None else text,
            encoding="utf-8",
        )
        return path

    def assert_manifest_error(self, result, needle):
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertEqual(result.stdout, "")
        self.assertIn(needle, result.stderr)
        self.assertIn("manifest.py:", result.stderr)
        self.assertNotIn("Traceback", result.stderr)

    def test_default_check_works_outside_the_repository(self):
        # No manifest directory exists in this fresh working directory.
        for args in [(), ("check",)]:
            with self.subTest(args=args):
                result = self.run_tool(*args)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertIn("all 21 expected members declared", result.stdout)
                self.assertEqual(result.stderr, "")

    def test_members_remains_a_seven_column_stream(self):
        result = self.run_tool("members")
        self.assertEqual(result.returncode, 0, result.stderr)
        rows = result.stdout.splitlines()
        self.assertEqual(len(rows), 21)
        self.assertTrue(all(len(row.split("|")) == 7 for row in rows))
        self.assertEqual(rows[0].split("|")[:4], [
            "init", "init", "EFI/veridian/init.elf", "init",
        ])
        self.assertEqual(result.stderr, "")

    def test_relative_environment_override_uses_the_working_directory(self):
        profile = self.write_profile(MANIFEST.read_text(encoding="utf-8") + EXTRA_PROGRAM)
        env = {**self.env, "USERLAND_MANIFEST": profile.name}
        check = self.run_tool("check", env=env)
        self.assertEqual(check.returncode, 0, check.stderr)
        members = self.run_tool("members", env=env)
        self.assertEqual(members.returncode, 0, members.stderr)
        self.assertIn("local|program|user-local.elf|local|local||no\n", members.stdout)

    def test_absolute_environment_override_is_supported(self):
        profile = self.write_profile(MANIFEST.read_text(encoding="utf-8") + EXTRA_PROGRAM)
        result = self.run_tool("members", env={**self.env, "USERLAND_MANIFEST": str(profile)})
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("local|program|user-local.elf|local|local||no\n", result.stdout)

    def test_explicit_path_takes_precedence_over_the_environment(self):
        profile = self.write_profile()
        env = {**self.env, "USERLAND_MANIFEST": str(self.cwd / "absent.toml")}
        for command in ["check", "members"]:
            with self.subTest(command=command):
                result = self.run_tool(command, "--manifest", profile, env=env)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(result.stderr, "")

    def test_relative_explicit_path_with_spaces_and_option_order(self):
        profile = self.write_profile(name="profile with spaces.toml")
        for args in [
            ("check", "--manifest", profile.name),
            ("--manifest", profile.name, "check"),
            ("--manifest", profile.name),
        ]:
            with self.subTest(args=args):
                result = self.run_tool(*args)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertIn("all 21 expected members declared", result.stdout)

    def test_members_preserves_order_features_and_optional_defaults(self):
        # members is a grammar reader, not a full-roster validator.
        profile = self.write_profile('''schema = "userland-1"
[[member]]
name = "first"
kind = "service"
elf = "first.elf"
package = "first-package"
features = "one,two"
optional = "yes"
note = "a note is not a staging column"
[[member]]
name = "second"
kind = "program"
elf = "user-second.elf"
package = "second-package"
run = "second"
''')
        result = self.run_tool("members", "--manifest", profile)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout, (
            "first|service|first.elf|first-package||one,two|yes\n"
            "second|program|user-second.elf|second-package|second||no\n"
        ))
        self.assertEqual(result.stderr, "")

    def test_missing_file_reports_an_error_without_a_traceback(self):
        path = self.cwd / "does-not-exist.toml"
        env = {**self.env, "USERLAND_MANIFEST": str(path)}
        for command in ["check", "members"]:
            with self.subTest(command=command):
                self.assert_manifest_error(self.run_tool(command, env=env), path.name)

    def test_directory_instead_of_file_reports_an_error(self):
        env = {**self.env, "USERLAND_MANIFEST": str(self.cwd)}
        for command in ["check", "members"]:
            with self.subTest(command=command):
                self.assert_manifest_error(self.run_tool(command, env=env), str(self.cwd))

    def test_empty_environment_override_does_not_silently_use_the_default(self):
        result = self.run_tool("check", env={**self.env, "USERLAND_MANIFEST": ""}, cwd=ROOT)
        self.assert_manifest_error(result, "No such file")

    def test_non_utf8_manifest_reports_a_decode_error(self):
        path = self.cwd / "bad-encoding.toml"
        path.write_bytes(b'\xffschema = "userland-1"\n')
        env = {**self.env, "USERLAND_MANIFEST": str(path)}
        for command in ["check", "members"]:
            with self.subTest(command=command):
                self.assert_manifest_error(self.run_tool(command, env=env), "utf-8")

    def test_bad_grammar_reports_the_file_and_line(self):
        path = self.write_profile('schema = "userland-1"\n[[member]]\nname = 123\n')
        env = {**self.env, "USERLAND_MANIFEST": str(path)}
        for command in ["check", "members"]:
            with self.subTest(command=command):
                self.assert_manifest_error(self.run_tool(command, env=env), f"{path}:3:")

    def test_incomplete_member_before_a_complete_duplicate_does_not_crash(self):
        original = MANIFEST.read_text(encoding="utf-8")
        incomplete = '\n[[member]]\nname = "init"\nelf = "broken.elf"\npackage = "init"\n'
        path = self.write_profile(original.replace('\n[[member]]\n', incomplete + '\n[[member]]\n', 1))
        result = self.run_tool("check", env={**self.env, "USERLAND_MANIFEST": str(path)})
        self.assert_manifest_error(result, "member init: missing keys ['kind']")

    def test_wrong_roster_and_program_operand_are_still_rejected(self):
        original = MANIFEST.read_text(encoding="utf-8")
        for text, diagnostic in [
            (original.replace('name = "echo"', 'name = "renamed"'), "expected member 'echo'"),
            (original.replace('run = "echo"', 'run = "different"'), "run='different'"),
        ]:
            with self.subTest(diagnostic=diagnostic):
                profile = self.write_profile(text)
                self.assert_manifest_error(
                    self.run_tool("check", env={**self.env, "USERLAND_MANIFEST": str(profile)}),
                    diagnostic,
                )

    def test_help_does_not_try_to_read_the_manifest(self):
        env = {**self.env, "USERLAND_MANIFEST": str(self.cwd / "absent.toml")}
        for flag in ["--help", "-h"]:
            with self.subTest(flag=flag):
                result = self.run_tool(flag, env=env)
                self.assertEqual(result.returncode, 0, result.stderr)
                for option in ["--manifest", "USERLAND_MANIFEST", "check", "members"]:
                    self.assertIn(option, result.stdout)
                self.assertEqual(result.stderr, "")

    def test_invalid_invocations_are_not_ignored(self):
        for args in [("unknown",), ("check", "extra"), ("--manifest",), ("--unknown",)]:
            with self.subTest(args=args):
                result = self.run_tool(*args, cwd=ROOT)
                self.assertEqual(result.returncode, 2, result.stderr)
                self.assertEqual(result.stdout, "")
                self.assertIn("usage:", result.stderr)
                self.assertNotIn("Traceback", result.stderr)

    def test_quickstart_program_example_is_accepted_verbatim(self):
        doc = (ROOT / "docs" / "QUICKSTART.md").read_text(encoding="utf-8")
        section = doc.split("## Adding a program to the image", 1)[1].split("\n## ", 1)[0]
        example = re.search(r"```toml\n(.*?)```", section, re.S).group(1)
        profile = self.write_profile(MANIFEST.read_text(encoding="utf-8") + "\n" + example)
        result = self.run_tool("check", env={**self.env, "USERLAND_MANIFEST": str(profile)})
        self.assertEqual(result.returncode, 0, result.stderr)
        members = self.run_tool("members", env={**self.env, "USERLAND_MANIFEST": str(profile)})
        self.assertEqual(members.returncode, 0, members.stderr)
        self.assertIn("mine|program|user-mine.elf|mine|mine||no\n", members.stdout)


if __name__ == "__main__":
    unittest.main()
