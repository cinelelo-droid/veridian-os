#!/usr/bin/env python3
"""BSP Ring 3 IOPB revocation evidence, using a verified normal baseline.

Builds a dedicated init profile in a private target. Optional --with-before
substitutes only the historical recompute function in an isolated worktree.
This is local TCG evidence; it does not certify a remote-CPU revoke protocol.
"""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
OLD = "a88f6200cb8706f51e341ceac18011fd5c1ce463"
MODULE = "kernel/src/syscall/mod.rs"
START = "[IO3] controller started"
ALLOWED = "[IO3] permitted IN returned CPL=3 port=0x80"
DENIED = "[IO3] denied IN confirmed vector=13 error=0 CPL=3 IOPL=0 no-switch=1"
RECOVERED = "[IO3] recovery IN returned after regrant"
CLEANED = "[IO3] worker deleted and probe grants revoked"
PASS = "[IO3] PASS local Ring 3 revoke, fault and recovery"
UNSAFE = "[IO3] FAIL denied IN returned after revoke"
GP = re.compile(r"^\[#GP DEBUG\] RIP=0x([0-9a-f]+) CS=0x([0-9a-f]+) err=0x([0-9a-f]+) RSP=0x([0-9a-f]+)$")
COUNTERS = re.compile(r"^\[IO3\] counters before=0x([0-9a-f]{16}) at_fault=0x([0-9a-f]{16}) receiver=0x([0-9a-f]{16})$")
FATAL = re.compile(r"\bPANIC\b|panicked at|\[USERFAULT\]|\[#PF|\[CM\] rejected")


def load_baseline(root):
    spec = importlib.util.spec_from_file_location("baseline", root / "tools/check-integration-baseline.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def validate_serial(text, rip, before=False):
    lines = text.splitlines()
    if FATAL.search(text):
        raise ValueError("unexpected kernel/user fault")
    if before:
        wanted = [START, ALLOWED, UNSAFE]
        # The worker may subsequently report its expected-fault failure. No
        # other failure or generic timeout constitutes a reproduction.
        failures = [line for line in lines if "[IO3] FAIL" in line]
        if any(line not in [UNSAFE, "[IO3] FAIL expected #GP did not occur",
                            "[IO3] FAIL expected #GP IPC"] for line in failures):
            raise ValueError("unrelated negative-control failure")
        if any("[#GP" in line for line in lines) or PASS in text:
            raise ValueError("negative control faulted or claimed success")
    else:
        if "[IO3] FAIL" in text:
            raise ValueError("probe rejected observation")
        faults = [line for line in lines if "[#GP" in line]
        counters = [line for line in lines if "[IO3] counters" in line]
        if len(faults) != 1 or len(counters) != 1:
            raise ValueError("need exactly one real #GP and counter record")
        fault, counter = GP.fullmatch(faults[0]), COUNTERS.fullmatch(counters[0])
        if not fault or not counter:
            raise ValueError("malformed fault/counter record")
        observed_rip, cs, error, rsp = [int(value, 16) for value in fault.groups()]
        a, b, c = [int(value, 16) for value in counter.groups()]
        if observed_rip != rip or cs & 3 != 3 or error != 0 or not 0 < rsp < 2**47:
            raise ValueError("wrong fault instruction, privilege, error or user stack")
        if not a == b or not a + 1 == c or c >= 2**64:
            raise ValueError("intervening context switch or counter overflow")
        wanted = [START, ALLOWED, faults[0], DENIED, counters[0], RECOVERED, CLEANED, PASS]
    positions = []
    for marker in wanted:
        if lines.count(marker) != 1:
            raise ValueError("missing or duplicate real marker: " + marker)
        positions.append(lines.index(marker))
    if positions != sorted(positions):
        raise ValueError("out-of-order markers")
    return dict(unsafe_return=True) if before else dict(rip=rip, cs=cs, error=error,
        before=a, at_fault=b, receiver=c, recovered=True, cleaned=True)


def function(text):
    """Locate this specific Rust function, preserving its exact source bytes."""
    start = text.index("fn recompute_ioport_ranges() {")
    depth = 0
    for position in range(text.index("{", start), len(text)):
        if text[position] == "{":
            depth += 1
        elif text[position] == "}":
            depth -= 1
            if depth == 0:
                return start, position + 1
    raise ValueError("unbalanced recompute function")


def verify_parent(base, directory):
    data = json.loads((directory / "receipt.json").read_text())
    if data["verdict"] != "PASS" or data["dirty"] or data["source_sha256"] != base.sources():
        raise ValueError("normal campaign must pass on the current declared sources")
    base.git("merge-base", "--is-ancestor", data["head"], "HEAD")
    if any(s["exit"] or s["timed_out"] for s in data["steps"]):
        raise ValueError("normal campaign contains an unsuccessful step")
    base.build_inputs.verify_image(directory, data, base.build_plan())
    snapshots = base.build_inputs.verify_builds(directory, data, base.build_plan())
    if len(data["native"]) < 3:
        raise ValueError("three normal native baseline cycles are required")
    for run in data["native"]:
        serial = directory / ("tcg-" + str(run["cycle"])) / "serial.log"
        if run["verdict"] != "PASS" or sha(serial) != run["serial_sha256"]:
            raise ValueError("normal native evidence changed or failed")
        base.validate_serial(serial.read_text(errors="replace"))
    return data, snapshots


def stage(campaign, parent_dir, kernel, probe):
    out = campaign.out
    shutil.copytree(parent_dir / "esp", out / "esp")
    shutil.copyfile(kernel, out / "kernel.elf")
    shutil.copyfile(probe, out / "esp/EFI/veridian/init.elf")
    sysroot = campaign.step("sysroot", ["rustc", "--print", "sysroot"]).read_text().strip()
    objcopy = next(Path(sysroot).glob("lib/rustlib/*/bin/llvm-objcopy"))
    campaign.step("objcopy-probe", [objcopy, "-O", "binary", out / "kernel.elf",
                                  out / "esp/EFI/veridian/kernel.bin"])
    campaign.data["kernel_sha256"] = sha(out / "kernel.elf")
    campaign.data["probe_init_sha256"] = sha(probe)
    campaign.data["image_sha256"] = {str(p.relative_to(out / "esp")): sha(p)
        for p in sorted((out / "esp").rglob("*")) if p.is_file()}
    nm = next(Path(sysroot).glob("lib/rustlib/*/bin/llvm-nm"))
    log = campaign.step("probe-symbols", [nm, "--defined-only", probe])
    symbols = re.findall(r"^([0-9a-f]+) [Tt] sec01_denied_in$", log.read_text(), re.MULTILINE)
    if len(symbols) != 1:
        raise ValueError("missing unique denied-IN symbol")
    campaign.data["denied_in_rip"] = int(symbols[0], 16)
    campaign.save()


def verify_staged(campaign):
    for name, digest in campaign.data["image_sha256"].items():
        if sha(campaign.out / "esp" / name) != digest:
            raise ValueError("staged probe image changed: " + name)
    if sha(campaign.out / "kernel.elf") != campaign.data["kernel_sha256"]:
        raise ValueError("probe kernel snapshot changed")


def native(campaign, parent_dir, parent, runs, before=False):
    firmware = parent["firmware_sha256"]
    for name, digest in firmware.items():
        if sha(name) != digest:
            raise ValueError("firmware changed")
    variables = next(Path(name) for name in firmware if "VARS" in name)
    campaign.data["firmware_sha256"] = firmware
    template = parent["native"][0]["argv"]
    campaign.data["qemu_sha256"] = sha(template[0])
    for cycle in range(1, runs + 1):
        verify_staged(campaign)
        run = campaign.out / ("tcg-" + str(cycle))
        run.mkdir()
        shutil.copyfile(variables, run / "vars.fd")
        log = run / "serial.log"
        argv = [v.replace(str(parent_dir / "esp"), str(campaign.out / "esp"))
                 .replace(str(parent_dir / "tcg-1/vars.fd"), str(run / "vars.fd"))
                 .replace(str(parent_dir / "tcg-1/serial.log"), str(log)) for v in template]
        record = dict(cycle=cycle, argv=argv, started=campaign_module.now(),
                      backend="TCG", smp=1, verdict="FAIL", before=before)
        with (run / "qemu.log").open("wb") as output:
            process = subprocess.Popen(argv, stdout=output, stderr=output, start_new_session=True)
            start, reached = time.monotonic(), None
            try:
                while time.monotonic() - start < 90:
                    text = log.read_text(errors="replace") if log.exists() else ""
                    if process.poll() is not None or FATAL.search(text):
                        break
                    try:
                        validate_serial(text, campaign.data["denied_in_rip"], before)
                    except ValueError:
                        reached = None
                        if not before and "[IO3] FAIL" in text:
                            break
                    else:
                        reached = reached or time.monotonic()
                        if time.monotonic() - reached >= 2:
                            record["verdict"] = "PASS"
                            break
                    time.sleep(.1)
            finally:
                if process.poll() is None:
                    process.terminate()
                    try:
                        process.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        os.killpg(process.pid, signal.SIGKILL)
                        process.wait()
                if record["verdict"] == "PASS":
                    try:
                        record["metrics"] = validate_serial(log.read_text(errors="replace"),
                            campaign.data["denied_in_rip"], before)
                    except ValueError as error:
                        record.update(verdict="FAIL", error=str(error))
                record.update(finished=campaign_module.now(), exit=process.returncode,
                    serial_sha256=sha(log) if log.exists() else None,
                    qemu_log_sha256=sha(run / "qemu.log"),
                    stop="validated markers plus 2s observation" if record["verdict"] == "PASS" else "failure or bound")
                campaign.data["native"].append(record)
                campaign.save()
        verify_staged(campaign)
        if record["verdict"] != "PASS":
            raise RuntimeError("native probe failed; original logs retained")
        print("PASS", "historical unsafe return" if before else "Ring 3 revoke/recovery", cycle, flush=True)


def historical(campaign, args, parent, probe):
    tree = campaign.out / "before-tree"
    campaign.step("before-worktree", ["git", "worktree", "add", "--detach", tree, "HEAD"])
    old = campaign_module.git("show", OLD + ":" + MODULE).stdout
    current = (tree / MODULE).read_text()
    a, b = function(current)
    x, y = function(old)
    witness = current[:a] + old[x:y] + current[b:]
    (tree / MODULE).write_text(witness)
    patch = subprocess.check_output(["git", "diff", "--", MODULE], cwd=tree)
    campaign.step("before-add", ["git", "-C", tree, "add", MODULE])
    campaign.step("before-commit", ["git", "-C", tree, "commit", "-m", "test: isolate historical IOPB recompute for negative control"])
    base = load_baseline(tree)
    before = base.Campaign(argparse.Namespace(output=campaign.out / "before", target_dir=args.target_dir))
    try:
        before.data.update(scope="Historical local IOPB negative control only", historical_commit=OLD,
            parent_probe_init_sha256=sha(probe), original_head=campaign.data["head"])
        (before.out / "historical-function.rs").write_text(old[x:y])
        (before.out / "kernel-syscall.rs").write_text(witness)
        (before.out / "historical.patch").write_bytes(patch)
        differences = [name for name, digest in before.data["source_sha256"].items()
                       if campaign.data["source_sha256"].get(name) != digest]
        if differences != [MODULE]:
            raise ValueError("negative control changed more than the recompute source")
        before.build("build-default", ["cargo", "build", "--locked", "-p", "veridian-kernel",
            "--target", "x86_64-unknown-none", "--release"], base.build_plan()["build-default"])
        stage(before, args.campaign, before.out / "elf/default.elf", probe)
        native(before, args.campaign, parent, 1, before=True)
        base.build_inputs.verify_builds(before.out, before.data, {"build-default": base.build_plan()["build-default"]})
        if base.sources() != before.data["source_sha256"]:
            raise ValueError("historical sources changed")
        before.data.update(verdict="PASS", finished=base.now())
        before.save()
    except Exception as error:
        before.data.update(verdict="FAIL", error=str(error), finished=base.now())
        before.save()
        raise
    campaign.data["historical_receipt_sha256"] = sha(before.out / "receipt.json")
    campaign.save()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--campaign", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--target-dir", type=Path, required=True)
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--with-before", action="store_true")
    args = parser.parse_args()
    if not 1 <= args.runs <= 20:
        parser.error("runs must be 1..20")
    args.campaign = args.campaign.resolve()
    parent, snapshots = verify_parent(campaign_module, args.campaign)
    campaign = campaign_module.Campaign(args)
    spec = dict(binary="init", package="init", executable="x86_64-unknown-none/release/init",
                snapshot="binaries/init-probe.elf", features=["sec01-ioport-ring3"])
    try:
        campaign.data.update(scope="BSP TCG Ring 3 IN/revoke/#GP/fault-reply/regrant; no SMP claim",
            parent_receipt_sha256=sha(args.campaign / "receipt.json"),
            parent_head=parent["head"], observer_sha256=sha(__file__))
        campaign.step("probe-validator", [sys.executable, "-B", ROOT / "tools/tests/test_ioport_ring3.py"])
        campaign.build("build-probe", ["cargo", "build", "--locked", "-p", "init", "--target",
            "x86_64-unknown-none", "--release", "--no-default-features", "--features", "sec01-ioport-ring3"],
            spec, extra_env=dict(RUSTFLAGS=campaign_module.AGENT_FLAGS))
        probe = campaign.out / spec["snapshot"]
        stage(campaign, args.campaign, snapshots["build-default"], probe)
        native(campaign, args.campaign, parent, args.runs)
        if args.with_before:
            historical(campaign, args, parent, probe)
        verify_parent(campaign_module, args.campaign)
        campaign_module.build_inputs.verify_builds(campaign.out, campaign.data, {"build-probe": spec})
        if campaign_module.sources() != campaign.data["source_sha256"]:
            raise ValueError("probe sources changed")
        campaign.data.update(verdict="PASS", finished=campaign_module.now())
        campaign.save()
    except Exception as error:
        campaign.data.update(verdict="FAIL", error=str(error), finished=campaign_module.now())
        campaign.save()
        raise
    print("SEC-01 Ring 3 PASS:", campaign.out / "receipt.json")


campaign_module = load_baseline(ROOT)
if __name__ == "__main__":
    main()
