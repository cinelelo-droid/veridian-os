#!/usr/bin/env python3
"""Exercise the actual smoke-gate manifest handling without compiling or booting."""

import importlib.util
import shlex
import shutil
import subprocess
import sys
import unittest
from pathlib import Path


TOOLS = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location(
    "runner_contract", TOOLS / "test-userland-runner-manifest.py"
)
runner_contract = importlib.util.module_from_spec(spec)
spec.loader.exec_module(runner_contract)


class SmokeManifestTest(runner_contract.RunnerManifestTest):
    def setUp(self):
        super().setUp()
        self.env.pop("BASH_ENV", None)
        self.repo = self.cwd / "smoke repository with spaces"
        for directory in ("tools", "manifest"):
            (self.repo / directory).mkdir(parents=True, exist_ok=True)
        for relative in (
            "tools/check-boot-smoke.sh", "tools/check-echo-readback.sh",
            "tools/verify-echo-readback.py", "tools/manifest-roster.sh",
            "tools/manifest.py", "tools/build_d1_disk.py", "manifest/userland.toml",
        ):
            shutil.copy2(TOOLS.parent / relative, self.repo / relative)
        self.runner = self.repo / "tools/check-boot-smoke.sh"
        self.target = self.cwd / "build target"
        self.disk = self.cwd / "fixture-disk.img"
        self.disk.write_bytes(b"fixture disk\n")
        self.env["RUN_ROOT"] = str(self.artifacts)
        self.env["CARGO_TARGET_DIR"] = str(self.target)
        for name in ("CODE", "VARS"):
            firmware = self.cwd / f"OVMF_{name}.fd"
            firmware.write_bytes(b"fixture firmware\n")
            self.env[f"OVMF_{name}"] = str(firmware)
        for name in ("llvm-objcopy", "objcopy"):
            self.executable(name, "#!/bin/sh\nexit 82\n")
        self.real_tar = shutil.which("tar")

    def run_runner(self, *args, env=None):
        return subprocess.run(
            ["bash", str(self.runner), "--disk", str(self.disk), *map(str, args)],
            cwd=self.cwd, env=self.env if env is None else env,
            text=True, encoding="utf-8", capture_output=True, timeout=10,
        )

    def assert_build_started(self, result, count):
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertIn(f"declares {count} members", result.stdout)
        self.assertIn("bootloader build failed", result.stdout)
        self.assertEqual(
            self.cargo_trace.read_text(encoding="utf-8"),
            "build --release -p veridian-bootloader --target x86_64-unknown-uefi\n",
        )

    def assert_preflight_error(self, result, diagnostic):
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertIn(diagnostic, result.stderr)
        self.assertIn("HARNESS-FAIL", result.stdout)
        self.assertFalse(self.cargo_trace.exists(), result.stdout)
        self.assertFalse(self.artifacts.exists(), "Invalid manifest created artifact directories")

    def assert_init_build(self, result, features):
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertIn("cargo build failed for init", result.stdout)
        lines = self.cargo_trace.read_text().splitlines()
        self.assertEqual(len(lines), 3)
        expected = "build --release -p init --target x86_64-unknown-none"
        if features:
            expected += f" --features {features}"
        self.assertEqual(lines[-1], expected)

    def stop_at_init(self):
        self.executable("cargo", '''#!/bin/sh
printf '%s\\n' "$*" >> "$RUNNER_CARGO_TRACE"
case " $* " in *' -p init '*) exit 81 ;; esac
exit 0
''')

    def feature_profile(self):
        return self.profile(
            runner_contract.MANIFEST.read_text().replace(
                'features = "blk-conf-profile"', 'features = "blk-conf-profile,fixture"', 1,
            )
        )

    def test_selected_manifest_features_reach_the_init_build(self):
        self.stop_at_init()
        self.assert_init_build(self.run_runner("--manifest", self.feature_profile()), "blk-conf-profile,fixture")

    def test_environment_features_override_the_manifest_row(self):
        self.stop_at_init()
        self.assert_init_build(
            self.run_runner("--manifest", self.feature_profile(), env={**self.env, "TCG_SMOKE_INIT_FEATURES": "environment"}),
            "environment",
        )

    def test_flag_features_override_environment_and_manifest(self):
        self.stop_at_init()
        self.assert_init_build(
            self.run_runner("--manifest", self.feature_profile(), "--init-features", "explicit", env={**self.env, "TCG_SMOKE_INIT_FEATURES": "environment"}),
            "explicit",
        )

    def test_empty_environment_features_keep_the_manifest_default(self):
        self.stop_at_init()
        self.assert_init_build(
            self.run_runner("--manifest", self.feature_profile(), env={**self.env, "TCG_SMOKE_INIT_FEATURES": ""}),
            "blk-conf-profile,fixture",
        )

    def test_explicit_empty_flag_features_are_kept(self):
        self.stop_at_init()
        self.assert_init_build(
            self.run_runner("--manifest", self.feature_profile(), "--init-features", "", env={**self.env, "TCG_SMOKE_INIT_FEATURES": "environment"}),
            "",
        )

    def test_help_does_not_execute_the_parser(self):
        trace = self.cwd / "python-called.txt"
        self.executable("python3", f"#!/bin/sh\nprintf '%s\\n' called >> {shlex.quote(str(trace))}\nexit 86\n")
        result = self.run_runner("--help")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(trace.exists(), "Help executed the manifest parser")
        self.assertFalse(self.artifacts.exists())

    def test_skip_build_still_rejects_a_failed_reader(self):
        self.members_fault("init|init|EFI/veridian/init.elf|init|||no\n", 9)
        self.assert_preflight_error(self.run_runner("--skip-build"), "cannot read manifest members")

    def staged_snapshot(self, with_assistant=False):
        trace = self.cwd / "parser-called.txt"
        marker = self.cwd / "members-called.txt"
        self.executable("python3", f'''#!/bin/sh
case "$1" in
    */manifest.py)
        printf '%s\\n' "$2" >> {shlex.quote(str(trace))}
        if [ "$2" = members ]; then
            [ ! -e {shlex.quote(str(marker))} ] || exit 91
            : > {shlex.quote(str(marker))}
        fi
        ;;
esac
exec {shlex.quote(sys.executable)} "$@"
''')
        self.executable("cargo", f'''#!{sys.executable}
import os
import pathlib
import sys
args = sys.argv[1:]
with open(os.environ["RUNNER_CARGO_TRACE"], "a") as output:
    output.write(" ".join(args) + "\\n")
package = args[args.index("-p") + 1]
target = args[args.index("--target") + 1]
name = package + ".efi" if target.endswith("-uefi") else package
path = pathlib.Path(os.environ["CARGO_TARGET_DIR"]) / target / "release" / name
path.parent.mkdir(parents=True, exist_ok=True)
path.write_bytes((package + "\\n").encode())
''')
        self.executable("llvm-objcopy", '''#!/bin/sh
for destination do :; done
printf '%s\\n' 'fixture kernel' > "$destination"
''')
        self.executable("tar", f'''#!/bin/sh
{shlex.quote(self.real_tar)} "$@" || exit "$?"
printf '%s\\n' 'fixture staging stop' >&2
exit 81
''')
        profile = self.profile()
        args = ("--with-assistant",) if with_assistant else ()
        result = self.run_runner(*args, env={**self.env, "USERLAND_MANIFEST": str(profile)})
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertIn("initramfs tar failed", result.stdout)
        self.assertIn("fixture staging stop", result.stderr)
        self.assertEqual(trace.read_text().splitlines(), ["check", "members"])
        archives = list(self.artifacts.glob("boot-smoke-*/esp/EFI/veridian/initramfs.tar"))
        self.assertEqual(len(archives), 1)
        entries = subprocess.check_output([self.real_tar, "-tf", str(archives[0])], text=True).splitlines()
        self.assertEqual(len(entries), 21 if with_assistant else 20)
        self.assertIn("user-local.elf", entries)
        self.assertEqual("assistant.elf" in entries, with_assistant)
        self.assertEqual(
            subprocess.check_output([self.real_tar, "-xOf", str(archives[0]), "user-local.elf"]),
            b"local\n",
        )
        self.assertIn("-p local ", self.cargo_trace.read_text())

    def test_build_and_staging_use_one_selected_snapshot(self):
        self.staged_snapshot()

    def test_with_assistant_stages_the_selected_snapshot(self):
        self.staged_snapshot(with_assistant=True)

    def test_echo_wrapper_uses_the_same_preflight(self):
        self.runner = self.repo / "tools/check-echo-readback.sh"
        profile = self.profile(name="profile with spaces.toml")
        self.assert_build_started(self.run_runner("--manifest", profile.name), 22)


if __name__ == "__main__":
    unittest.main()
