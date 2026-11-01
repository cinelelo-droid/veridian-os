#!/usr/bin/env python3
"""Source-bound BASE-01 checks for solo-integration on a Linux/POSIX host.

This is a kernel/component baseline, not a native-shell or hardware gate.
Outputs and build caches must be outside the checkout. A failed step is retained
and stops the campaign; use a new output directory for a subsequent campaign.
"""
import argparse
import ast
import hashlib
import io
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import sys
import tarfile
import time
import tomllib
from datetime import datetime, timezone

ROOT = Path(__file__).resolve().parents[1]
_build_spec = importlib.util.spec_from_file_location("baseline_build", ROOT / "tools/baseline_build.py")
build_inputs = importlib.util.module_from_spec(_build_spec)
_build_spec.loader.exec_module(build_inputs)
REFERENCES = {
    "solo-integration": "cb528d97a1648ce30521f2f763d418d82de4fc8b",
    "integration/native-alpha": "be9d07cb693ccc5a4baa11d00f6313b115d3d305",
    "wave1-integration": "c1c46da607a1bdfb5a3d015860be15412c201089",
}
PROFILES = {
    "default": "",
    "component-lifecycle": "component-manifest,bringup-self-tests",
    "storage-d1": "storage-d1",
    "migration": "r01c2-smp-migration",
    "linearizable": "r02b-i3ar2-linearizable",
    "tlb-ack": "r01d-tlb-ack",
}
SOURCE_PATHS = [
    "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".cargo", "agent.ld",
    "kernel/src", "kernel/linker.ld", "kernel/Cargo.toml", "shared",
    "bootloader", "init", "crates", "libveridian",
    "kernel/tests/r01a-host", "kernel/tests/phase5-component-manifest",
    "kernel/payloads/roottask_exit", "tools/check-integration-baseline.py",
    "tools/tests/test_integration_baseline.py",
    "tools/baseline_build.py",
    "tools/tests/probe_build_isolation.py",
    "tools/run-ioport-ring3.py", "tools/tests/test_ioport_ring3.py",
    "tools/test-verify-r02b-ilc-log.sh", "tools/test-verify-r02bi3af-log.sh",
    "tools/test-verify-r02bi3ar2-log.sh", "tools/verify-r02b-ilc-log.sh",
    "tools/verify-r02bi3af-log.sh", "tools/verify-r02bi3ar2-log.sh",
]
COMPARE_PATHS = [
    "Cargo.toml", "shared/src/syscall_abi.rs", "kernel/src/syscall/abi.rs",
    "kernel/src/sched/lifetime.rs", "kernel/tests/r01a-host/src/aud055_tests.rs",
    "tools/ci-boot-smoke.ps1", "shell/Cargo.toml", "pm/Cargo.toml",
    "crates/veridian-vfs-core/Cargo.toml", "conformance/abi-freeze-1.0.manifest.txt",
]
AGENT_FLAGS = (
    "-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start "
    "-C link-arg=-z -C link-arg=max-page-size=4096 "
    "-C relocation-model=static -C code-model=small "
    "-C link-arg=-static -C link-arg=--no-dynamic-linker"
)
MARKERS = [
    "[KERN] VeridianOS boot", "[KERN] BootInfo validated",
    "[A1] vspace destroy: PASS", "[A2] cspace destroy: PASS",
    "[CM] booted 1 component(s)", "[RX] alive tid=", "[RX] retype ok:",
    "[RX] exiting", "[A3] process exit: PASS", "[AUD055] lifetime:",
]
REJECT = re.compile(r"\bPANIC\b|panicked at|\[USERFAULT\]|"
                    r"\[#PF-EMERG\]|\[CM\] rejected|\[A[123]\].*FAIL")


def now():
    return datetime.now(timezone.utc).isoformat()


def sha(path):
    h = hashlib.sha256()
    with Path(path).open("rb") as f:
        for block in iter(lambda: f.read(1024 * 1024), b""):
            h.update(block)
    return h.hexdigest()


def git(*args, check=True):
    return subprocess.run(["git", *args], cwd=ROOT, check=check,
                          capture_output=True, text=True)


def sources():
    names = git("ls-files", "-z", "--", *SOURCE_PATHS).stdout.split("\0")
    return {n: sha(ROOT / n) for n in names if n}


def build_plan():
    plan = {"build-" + name: dict(binary="veridian-kernel", package="kernel",
                executable="x86_64-unknown-none/release/veridian-kernel",
                snapshot="elf/" + name + ".elf", features=features.split(",") if features else [])
            for name, features in PROFILES.items()}
    plan["build-bootloader"] = dict(binary="veridian-bootloader", package="bootloader",
        executable="x86_64-unknown-uefi/release/veridian-bootloader.efi",
        snapshot="binaries/bootloader.efi", features=[])
    plan["build-init"] = dict(binary="init", package="init",
        executable="x86_64-unknown-none/release/init", snapshot="binaries/init.elf", features=[])
    return plan


def compare():
    refs = {name: git("rev-parse", commit + "^{commit}").stdout.strip()
            for name, commit in REFERENCES.items()}
    pairs = []
    for a, b in [(a, b) for i, a in enumerate(refs) for b in list(refs)[i + 1:]]:
        merge = git("merge-base", "--all", refs[a], refs[b], check=False)
        counts = git("rev-list", "--left-right", "--count", refs[a] + "..." + refs[b])
        pairs.append(dict(left=a, right=b, merge_bases=merge.stdout.splitlines(),
                          unique_commits=list(map(int, counts.stdout.split()))))
    blobs = {}
    for name, commit in refs.items():
        blobs[name] = {}
        for path in COMPARE_PATHS:
            p = git("rev-parse", "--verify", commit + ":" + path, check=False)
            blobs[name][path] = p.stdout.strip() if p.returncode == 0 else None
    return dict(refs=refs, pairs=pairs, blobs=blobs,
                scope="Object identities and ancestry; not semantic equivalence or acceptance of another line.")


def validate_serial(text):
    """Require ordered real marker lines and conservation, including late faults."""
    if REJECT.search(text):
        raise ValueError("fault/rejection in serial output")
    cursor = 0
    for marker in MARKERS:
        match = re.compile("^" + re.escape(marker), re.MULTILINE).search(text, cursor)
        if match is None:
            raise ValueError("missing/out-of-order marker: " + marker)
        cursor = match.end()
    a1 = re.search(r"^\[A1\] vspace destroy: PASS leaves=\d+ tables=\d+ free_before=(\d+) free_after=(\d+)\s*$", text, re.MULTILINE)
    a2 = re.search(r"^\[A2\] cspace destroy: PASS cnodes=\d+ untypeds=\d+ frames=\d+ phys_freed=\d+ pmm_before=(\d+) pmm_after=(\d+)\s*$", text, re.MULTILINE)
    lifetime = re.search(r"^\[AUD055\] lifetime: switches=(\d+) deferred_wakes=(\d+) delete_busy=(\d+) stale_events=(\d+) stale_completions=(\d+)\s*$", text, re.MULTILINE)
    for metric in [a1, a2]:
        if metric is None or metric[1] != metric[2]:
            raise ValueError("A1/A2 frame conservation missing or unequal")
    if lifetime is None or int(lifetime[1]) < 1 or int(lifetime[4]) or int(lifetime[5]):
        raise ValueError("lifetime completion missing, zero switches or stale activity")
    if not re.search(r"^\[A3\] process exit: PASS pmm=\d+ registries restored\b", text, re.MULTILINE):
        raise ValueError("process teardown conservation missing")
    return dict(a1_free=int(a1[1]), a2_free=int(a2[1]), switches=int(lifetime[1]),
                stale_events=int(lifetime[4]), stale_completions=int(lifetime[5]))


class Campaign:
    def __init__(self, args):
        self.args = args
        self.out = args.output.resolve()
        self.target_parent = args.target_dir.resolve()
        for path in [self.out, self.target_parent]:
            if path.is_relative_to(ROOT):
                raise ValueError("outputs/build cache must be outside the checkout")
        self.out.mkdir(parents=True, exist_ok=False)
        self.env = dict(os.environ, CARGO_INCREMENTAL="0")
        self.env["RUSTUP_TOOLCHAIN"] = tomllib.loads((ROOT / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
        self.env.pop("RUSTFLAGS", None)
        self.data = dict(started=now(), head=git("rev-parse", "HEAD").stdout.strip(),
                         branch=git("branch", "--show-current").stdout.strip(),
                         dirty=bool(git("status", "--porcelain").stdout),
                         comparison=compare(), source_sha256=sources(), steps=[], native=[],
                         scope="solo kernel/component baseline; no native shell, VFS E2E, KVM or hardware certification",
                         verdict="RUNNING")
        self.save()
        try:
            if self.data["dirty"]:
                raise ValueError("campaign requires a clean checkout")
            git("merge-base", "--is-ancestor", self.data["comparison"]["refs"]["solo-integration"], "HEAD")
            self.target, cache = build_inputs.allocate_target(self.target_parent, ROOT,
                self.data["source_sha256"], self.env["RUSTUP_TOOLCHAIN"])
            self.env["CARGO_TARGET_DIR"] = str(self.target)
            self.data["build_cache"] = cache
            shutil.copyfile(self.target / build_inputs.OWNER, self.out / cache["owner_snapshot"])
            self.save()
        except Exception as error:
            self.data.update(verdict="FAIL", error=str(error), finished=now())
            self.save()
            raise

    def save(self):
        (self.out / "receipt.json").write_text(json.dumps(self.data, indent=2) + "\n")

    def step(self, name, argv, cwd=ROOT, extra_env=None, timeout=600):
        env = dict(self.env, **(extra_env or {}))
        record = dict(name=name, argv=list(map(str, argv)), cwd=str(cwd),
                      env={k: env[k] for k in ["CARGO_TARGET_DIR", "CARGO_INCREMENTAL", "RUSTUP_TOOLCHAIN"]},
                      extra_env=extra_env or {}, started=now())
        log = self.out / (name + ".log")
        print("START", name, flush=True)
        with log.open("wb") as f:
            process = subprocess.Popen(record["argv"], cwd=cwd, env=env, stdout=f,
                                       stderr=subprocess.STDOUT, start_new_session=True)
            try:
                rc = process.wait(timeout=timeout)
                record["timed_out"] = False
            except subprocess.TimeoutExpired:
                os.killpg(process.pid, signal.SIGKILL)
                rc = process.wait()
                record["timed_out"] = True
        record.update(exit=rc, finished=now(), log=log.name, log_sha256=sha(log))
        self.data["steps"].append(record)
        self.save()
        if rc or record["timed_out"]:
            raise RuntimeError("step failed (original log retained): " + name)
        print("PASS", name, flush=True)
        return log

    def host(self):
        self.step("baseline-verifier", [sys.executable, "-B", ROOT / "tools/tests/test_integration_baseline.py"])
        self.step("build-isolation-probe", [sys.executable, "-B", ROOT / "tools/tests/probe_build_isolation.py",
                  "--output", self.out / "build-isolation-probe"])
        extra = dict(RUST_MIN_STACK="16777216", CARGO_PROFILE_TEST_DEBUG="0",
                     CARGO_PROFILE_TEST_OPT_LEVEL="1", CARGO_PROFILE_TEST_DEBUG_ASSERTIONS="true",
                     CARGO_PROFILE_TEST_OVERFLOW_CHECKS="true",
                     R01A_HOST_REPO_ROOT=str(ROOT))
        for name, path in [("host", "r01a-host"), ("component-host", "phase5-component-manifest")]:
            log = self.step(name, ["cargo", "test", "--locked", "--manifest-path",
                            ROOT / "kernel/tests" / path / "Cargo.toml", "--", "--test-threads=1"],
                      cwd=self.out, extra_env=extra)
            results = re.findall(r"test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored", log.read_text())
            if not results or not sum(int(passed) for passed, _, _ in results):
                raise RuntimeError("empty host evidence: " + name)
            self.data["steps"][-1]["test_results"] = [dict(passed=int(p), failed=int(f), ignored=int(i)) for p, f, i in results]
            self.save()
        self.step("ignored-inventory", ["cargo", "test", "--locked", "--manifest-path",
                  ROOT / "kernel/tests/r01a-host/Cargo.toml", "--lib", "--", "--ignored", "--list"],
                  cwd=self.out, extra_env=extra)
        for name in ["r02b-ilc", "r02bi3af", "r02bi3ar2"]:
            self.step("verifier-" + name, ["bash", ROOT / ("tools/test-verify-" + name + "-log.sh")])

    def builds(self):
        plan = build_plan()
        for name, features in PROFILES.items():
            argv = ["cargo", "build", "--locked", "-p", "veridian-kernel",
                    "--target", "x86_64-unknown-none", "--release"]
            if features:
                argv += ["--features", features]
            self.build("build-" + name, argv, plan["build-" + name])
        self.build("build-bootloader", ["cargo", "build", "--locked", "-p", "veridian-bootloader",
                                       "--target", "x86_64-unknown-uefi", "--release"], plan["build-bootloader"])
        self.build("build-init", ["cargo", "build", "--locked", "-p", "init",
                                 "--target", "x86_64-unknown-none", "--release"],
                  plan["build-init"],
                  extra_env=dict(RUSTFLAGS=AGENT_FLAGS))

    def build(self, name, argv, spec, extra_env=None):
        build_inputs.verify_live_owner(self.data["build_cache"])
        log = self.step(name, [*argv, "--message-format=json-render-diagnostics"], extra_env=extra_env)
        provenance = build_inputs.capture(log, self.data["build_cache"], spec, self.out)
        self.data["steps"][-1]["build_provenance"] = provenance
        if name.startswith("build-") and name not in {"build-bootloader", "build-init"}:
            self.data["steps"][-1]["elf_sha256"] = provenance["sha256"]
        self.save()

    def stage(self):
        build_inputs.verify_live_owner(self.data["build_cache"])
        snapshots = build_inputs.verify_builds(self.out, self.data, build_plan())
        esp = self.out / "esp"
        boot, files = esp / "EFI/BOOT", esp / "EFI/veridian"
        boot.mkdir(parents=True)
        files.mkdir()
        shutil.copyfile(snapshots["build-bootloader"], boot / "BOOTX64.EFI")
        shutil.copyfile(snapshots["build-init"], files / "init.elf")
        sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
        objcopy = next(Path(sysroot).glob("lib/rustlib/*/bin/llvm-objcopy"))
        self.step("objcopy-lifecycle", [objcopy, "-O", "binary", self.out / "elf/component-lifecycle.elf", files / "kernel.bin"])
        payload = ROOT / "kernel/payloads/roottask_exit"
        expected = "b37a7570ac4cedb2de2b884784046aea6d40d6c5acc2ca4b50d0101162c8b554"
        if sha(payload / "roottask_exit") != expected:
            raise ValueError("sealed A3 payload hash mismatch; do not change the kernel allowlist")
        with tarfile.open(files / "initramfs.tar", "w", format=tarfile.USTAR_FORMAT) as tar:
            for name in ["roottask_exit", "manifest.vcmf"]:
                raw = (payload / name).read_bytes()
                member = tarfile.TarInfo(name)
                member.size = len(raw)
                member.mode = 0o644
                tar.addfile(member, io.BytesIO(raw))
        self.data["image_sha256"] = {str(p.relative_to(esp)): sha(p) for p in sorted(esp.rglob("*")) if p.is_file()}
        self.data["image_build_inputs"] = {
            member: dict(step=step, snapshot_sha256=sha(snapshots[step]), transform=transform)
            for member, step, transform in [
                ("EFI/BOOT/BOOTX64.EFI", "build-bootloader", "copy"),
                ("EFI/veridian/init.elf", "build-init", "copy"),
                ("EFI/veridian/kernel.bin", "build-component-lifecycle", "objcopy")]
        }
        self.data["payload_scope"] = "Fresh kernel, bootloader and init; sealed checked-in A3 fixture. Manifest profile executes the fixture, not init or a shell."
        self.save()

    def use_image(self, previous):
        """Reuse passed gates after a pre-guest launch error, with the same inputs."""
        previous = previous.resolve()
        old = json.loads((previous / "receipt.json").read_text())
        build_inputs.verify_image(previous, old, build_plan())
        if set(old["source_sha256"]) != set(self.data["source_sha256"]):
            raise ValueError("image source inventory changed")
        runner = "tools/check-integration-baseline.py"
        for name, digest in old["source_sha256"].items():
            if name != runner and digest != self.data["source_sha256"][name]:
                raise ValueError("image source changed: " + name)
        before = git("show", old["head"] + ":" + runner).stdout
        if hashlib.sha256(before.encode()).hexdigest() != old["source_sha256"][runner]:
            raise ValueError("original runner source mismatch")
        def definitions(source):
            tree = ast.parse(source)
            names = {"validate_serial", "build_plan", "MARKERS", "REJECT", "PROFILES", "AGENT_FLAGS", "SOURCE_PATHS"}
            result = {}
            for node in tree.body:
                if getattr(node, "name", None) in names:
                    result[node.name] = ast.dump(node)
                if isinstance(node, ast.Assign) and isinstance(node.targets[0], ast.Name) and node.targets[0].id in names:
                    result[node.targets[0].id] = ast.dump(node)
                if isinstance(node, ast.ClassDef) and node.name == "Campaign":
                    for method in node.body:
                        if getattr(method, "name", None) in {"__init__", "step", "host", "build", "builds", "stage", "verify_image_provenance"}:
                            result[method.name] = ast.dump(method)
            return result
        if definitions(before) != definitions(Path(__file__).read_text()):
            raise ValueError("gate, verifier or packaging definitions changed; run the full campaign")
        required = {"host", "component-host", "ignored-inventory", "baseline-verifier", "build-isolation-probe"}
        required |= {"build-" + n for n in PROFILES} | {"build-bootloader", "build-init"}
        required |= {"verifier-" + n for n in ["r02b-ilc", "r02bi3af", "r02bi3ar2"]}
        if not required.issubset({s["name"] for s in old["steps"]}) or any(s["exit"] for s in old["steps"]):
            raise ValueError("not all prerequisite gates passed")
        for step in old["steps"]:
            if sha(previous / step["log"]) != step["log_sha256"]:
                raise ValueError("prerequisite log changed")
        for cycle in old["native"]:
            if cycle["exit"] != 1 or cycle["serial_sha256"] != hashlib.sha256(b"").hexdigest():
                raise ValueError("guest execution/failure requires a new complete campaign")
        for name, digest in old["image_sha256"].items():
            if sha(previous / "esp" / name) != digest:
                raise ValueError("built image changed")
        for name in PROFILES:
            step = next(s for s in old["steps"] if s["name"] == "build-" + name)
            if sha(previous / "elf" / (name + ".elf")) != step["elf_sha256"]:
                raise ValueError("built ELF changed")
        shutil.copytree(previous / "esp", self.out / "esp")
        self.data.update(image_sha256=old["image_sha256"], payload_scope=old["payload_scope"],
                         image_build_inputs=old["image_build_inputs"],
                         gates_dependency=dict(directory=str(previous), head=old["head"],
                             receipt_sha256=sha(previous / "receipt.json"),
                             unchanged_gate_definitions=True,
                             scope="Passed host/build gates reused after pre-guest launch error. All inputs except runner unchanged; gate/verifier/packaging AST unchanged."))
        self.save()

    def verify_image_provenance(self):
        dependency = self.data.get("gates_dependency")
        if dependency:
            previous = Path(dependency["directory"])
            if sha(previous / "receipt.json") != dependency["receipt_sha256"]:
                raise ValueError("prerequisite receipt changed")
            old = json.loads((previous / "receipt.json").read_text())
            build_inputs.verify_image(previous, old, build_plan())
            for key in ["image_sha256", "image_build_inputs"]:
                if self.data[key] != old[key]:
                    raise ValueError("reused image provenance changed")
            for name, digest in self.data["image_sha256"].items():
                if sha(self.out / "esp" / name) != digest:
                    raise ValueError("reused image changed: " + name)
        else:
            build_inputs.verify_image(self.out, self.data, build_plan())

    def native(self):
        args = self.args
        if "image_sha256" not in self.data:
            self.stage()
        self.verify_image_provenance()
        version = self.step("qemu-version", [args.qemu, "--version"])
        self.data["qemu_version"] = version.read_text().splitlines()[0]
        self.data["firmware_sha256"] = {str(p): sha(p) for p in [args.ovmf_code, args.ovmf_vars]}
        for cycle in range(1, args.tcg_runs + 1):
            run = self.out / ("tcg-" + str(cycle))
            run.mkdir()
            shutil.copyfile(args.ovmf_vars, run / "vars.fd")
            log = run / "serial.log"
            argv = [str(args.qemu), "-accel", "tcg", "-cpu", "qemu64,+nx", "-smp", "1",
                    "-machine", "q35", "-m", "256", "-display", "none", "-net", "none",
                    "-no-reboot", "-no-shutdown", "-drive", "if=pflash,format=raw,readonly=on,file=" + str(args.ovmf_code),
                    "-drive", "if=pflash,format=raw,file=" + str(run / "vars.fd"),
                    "-drive", "if=virtio,format=raw,readonly=on,file=fat:ro:" + str(self.out / "esp"),
                    "-serial", "file:" + str(log)]
            if args.qemu_data_dir:
                argv += ["-L", str(args.qemu_data_dir)]
            record = dict(cycle=cycle, argv=argv, started=now(), backend="TCG", smp=1, verdict="FAIL")
            with (run / "qemu.log").open("wb") as f:
                proc = subprocess.Popen(argv, stdout=f, stderr=f, start_new_session=True)
                start, reached = time.monotonic(), None
                try:
                    while time.monotonic() - start < args.boot_timeout:
                        text = log.read_text(errors="replace") if log.exists() else ""
                        if REJECT.search(text) or proc.poll() is not None:
                            break
                        try:
                            metrics = validate_serial(text)
                        except ValueError:
                            reached = None
                        else:
                            reached = reached or time.monotonic()
                            if time.monotonic() - reached >= 2:
                                record["verdict"] = "PASS"
                                record["metrics"] = metrics
                                break
                        time.sleep(0.1)
                finally:
                    if proc.poll() is None:
                        proc.terminate()
                        try:
                            proc.wait(timeout=5)
                        except subprocess.TimeoutExpired:
                            os.killpg(proc.pid, signal.SIGKILL)
                            proc.wait()
                    if record["verdict"] == "PASS":
                        try:
                            record["metrics"] = validate_serial(log.read_text(errors="replace"))
                        except ValueError as error:
                            record.update(verdict="FAIL", error=str(error))
                    record.update(finished=now(), exit=proc.returncode, serial_sha256=sha(log) if log.exists() else None,
                                  stop="marker chain plus 2s observation" if record["verdict"] == "PASS" else "failure or bound")
                    self.data["native"].append(record)
                    self.save()
            if record["verdict"] != "PASS":
                raise RuntimeError("TCG cycle failed; original timeout/fault evidence retained")
            print("PASS TCG cycle", cycle, flush=True)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--output", type=Path, required=True)
    p.add_argument("--target-dir", type=Path, required=True,
                   help="parent for a new private build target for this campaign; existing files are preserved")
    p.add_argument("--qemu", type=Path, required=True)
    p.add_argument("--qemu-data-dir", type=Path)
    p.add_argument("--ovmf-code", type=Path, required=True)
    p.add_argument("--ovmf-vars", type=Path, required=True)
    p.add_argument("--tcg-runs", type=int, default=3)
    p.add_argument("--boot-timeout", type=int, default=90)
    p.add_argument("--image-from", type=Path, help="reuse checked host/build gates after a pre-guest launch failure")
    a = p.parse_args()
    if not 1 <= a.tcg_runs <= 20 or not 1 <= a.boot_timeout <= 600:
        p.error("runs must be 1..20; boot timeout must be 1..600 seconds")
    campaign = Campaign(a)
    try:
        campaign.step("rustc-version", ["rustc", "-Vv"])
        if a.image_from:
            campaign.use_image(a.image_from)
            campaign.step("baseline-verifier", [sys.executable, "-B", ROOT / "tools/tests/test_integration_baseline.py"])
        else:
            campaign.host()
            campaign.builds()
        campaign.native()
        if sources() != campaign.data["source_sha256"]:
            raise RuntimeError("source changed during campaign")
        campaign.verify_image_provenance()
        campaign.data.update(verdict="PASS", finished=now())
    except Exception as error:
        campaign.data.update(verdict="FAIL", error=str(error), finished=now())
        raise
    finally:
        campaign.save()
    print("BASE-01 PASS:", campaign.out / "receipt.json", flush=True)


if __name__ == "__main__":
    main()
