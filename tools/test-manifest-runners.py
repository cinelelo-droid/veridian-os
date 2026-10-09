#!/usr/bin/env python3
"""Apply the preflight contract to every TCG runner advertising --manifest."""

import importlib.util
import re
import subprocess
import tempfile
import unittest
from pathlib import Path


TOOLS = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location(
    "runner_contract", TOOLS / "test-userland-runner-manifest.py"
)
runner_contract = importlib.util.module_from_spec(spec)
spec.loader.exec_module(runner_contract)


def manifest_runners():
    return tuple(
        path for path in sorted(TOOLS.glob("run-*-tcg.sh"))
        if re.search(r"^\s+--manifest\s+PATH\b", path.read_text(encoding="utf-8"), re.M)
    )


def load_tests(loader, tests, pattern):
    runners = manifest_runners()
    if not runners or TOOLS / "run-userland-tcg.sh" not in runners:
        raise RuntimeError("The manifest runner matrix must include the composition runner")
    suite = tests
    for path in runners:
        case = type(
            path.stem.replace("-", "_"),
            (runner_contract.RunnerManifestTest,),
            {"runner": path, "__module__": __name__},
        )
        suite.addTests(loader.loadTestsFromTestCase(case))
    return suite


class RosterFunctionTest(unittest.TestCase):
    def test_failure_preserves_previously_published_roster(self):
        with tempfile.TemporaryDirectory(prefix="veridian-roster-function-") as directory:
            result = subprocess.run(
                ["bash", "-c", '''
set -eu
source "$1"
manifest_path=previous.toml
manifest_rows=('previous|service|previous.elf|previous|||no')
if manifest_roster_read "$2" "$3" missing.toml; then exit 99; fi
printf '%s\\n' "$manifest_path" "${manifest_rows[@]}"
''', "roster-test", str(TOOLS / "manifest-roster.sh"), str(TOOLS.parent), directory],
                cwd=directory, text=True, capture_output=True, timeout=10,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(result.stdout, "previous.toml\nprevious|service|previous.elf|previous|||no\n")
            self.assertIn("manifest not found", result.stderr)

    def test_shared_reader_works_without_changing_to_the_repository(self):
        with tempfile.TemporaryDirectory(prefix="veridian-roster-function-") as directory:
            profile = Path(directory) / "profile with spaces.toml"
            profile.write_text(
                (TOOLS.parent / "manifest/userland.toml").read_text(encoding="utf-8"),
                encoding="utf-8",
            )
            result = subprocess.run(
                ["bash", "-c", '''
set -eu
source "$1"
manifest_roster_read "$2" "$3" "$4"
printf '%s\\n' "$manifest_path" "${manifest_rows[@]}"
''', "roster-test", str(TOOLS / "manifest-roster.sh"), str(TOOLS.parent), directory, profile.name],
                cwd=directory, text=True, capture_output=True, timeout=10,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            rows = result.stdout.splitlines()
            self.assertEqual(rows[0], str(profile))
            self.assertEqual(len(rows[1:]), 21)
            self.assertEqual(result.stderr, "")


if __name__ == "__main__":
    unittest.main()
