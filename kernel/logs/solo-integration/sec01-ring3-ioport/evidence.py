#!/usr/bin/env python3
"""Collect or verify archived SEC-01 BSP Ring 3 evidence (no live cache needed)."""
import argparse
import gzip
import hashlib
import json
from pathlib import Path
from runpy import run_path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[4]
OUT = Path(__file__).resolve().parent
SCRATCH = Path("/workspace/scratch/sec01-ring3-ioport")
BASE = "3ef376e4e010969a73e076f1b4ed5325d80b204f"


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


def definitions():
    baseline = run_path(str(ROOT / "tools/check-integration-baseline.py"))
    probe = run_path(str(ROOT / "tools/run-ioport-ring3.py"))
    return baseline, probe


def verify(decoded):
    baseline, oracle = definitions()
    build = baseline["build_inputs"]
    data = {name: json.loads(decoded[name + "/receipt.json"]) for name in ["normal", "probe", "before", "initial-normal", "tooling-failure"]}
    normal, probe, before = [data[name] for name in ["normal", "probe", "before"]]
    pins = normal["source_sha256"]
    assert len({receipt["build_cache"]["directory"] for receipt in data.values()}) == len(data)
    assert not git("diff", "--name-only", BASE, normal["head"], "--", "kernel/src", "bootloader", "shared")
    assert normal["head"] == probe["head"] and pins == probe["source_sha256"] == baseline["sources"]()
    assert probe["parent_receipt_sha256"] == sha(decoded["normal/receipt.json"])
    assert probe["historical_receipt_sha256"] == sha(decoded["before/receipt.json"])
    assert probe["observer_sha256"] == pins["tools/run-ioport-ring3.py"]
    assert before["original_head"] == normal["head"] and before["historical_commit"] == oracle["OLD"]
    assert set(before["source_sha256"]) == set(pins)
    assert [name for name in pins if pins[name] != before["source_sha256"][name]] == [oracle["MODULE"]]
    for name, digest in pins.items():
        assert sha(git("show", normal["head"] + ":" + name)) == digest, name
    historical = decoded["before/kernel-syscall.rs"]
    assert sha(historical) == before["source_sha256"][oracle["MODULE"]]
    current = (ROOT / oracle["MODULE"]).read_text()
    old = git("show", oracle["OLD"] + ":" + oracle["MODULE"]).decode()
    x, y = oracle["function"](old)
    a, b = oracle["function"](current)
    assert decoded["before/historical-function.rs"].decode() == old[x:y]
    assert historical.decode() == current[:a] + old[x:y] + current[b:]
    assert b"refresh_current_io_ports" not in decoded["before/historical-function.rs"]
    assert before["kernel_sha256"] != probe["kernel_sha256"]
    assert before["probe_init_sha256"] == probe["probe_init_sha256"] == before["parent_probe_init_sha256"]
    initial, failure = data["initial-normal"], data["tooling-failure"]
    assert initial["verdict"] == "PASS" and failure["verdict"] == "FAIL" and not failure["native"]
    assert "NoneType" in failure["error"] and b"TypeError" in decoded["tooling-failure/output.log"]
    assert failure["parent_receipt_sha256"] == sha(decoded["initial-normal/receipt.json"])
    assert failure["source_sha256"] == initial["source_sha256"]
    assert [name for name in pins if pins[name] != initial["source_sha256"][name]] == ["tools/run-ioport-ring3.py"]
    assert sha(git("show", failure["head"] + ":tools/run-ioport-ring3.py")) == failure["observer_sha256"]

    with tempfile.TemporaryDirectory(prefix="sec01-ring3-verify-") as temp:
        root = Path(temp)
        for name, raw in decoded.items():
            target = root / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(raw)
        for name, receipt in data.items():
            assert receipt["verdict"] == ("FAIL" if name == "tooling-failure" else "PASS") and not receipt["dirty"]
            directory = root / name
            for step in receipt["steps"]:
                assert step["exit"] == 0 and not step["timed_out"]
                assert sha(decoded[name + "/" + step["log"]]) == step["log_sha256"]
            if name in ["normal", "initial-normal"]:
                # Verify original paths before relocating the reconstructed
                # objcopy binding; Cargo metadata keeps its original checkout.
                adjusted = json.loads(json.dumps(receipt))
                transform = next(s for s in adjusted["steps"] if s["name"] == "objcopy-lifecycle")
                original_input, original_output = map(Path, transform["argv"][-2:])
                original_run = original_input.parent.parent
                assert original_input == original_run / "elf/component-lifecycle.elf"
                assert original_output == original_run / "esp/EFI/veridian/kernel.bin"
                transform["argv"][-2:] = [str(directory / "elf/component-lifecycle.elf"),
                                          str(directory / "esp/EFI/veridian/kernel.bin")]
                build.verify_image(directory, adjusted, baseline["build_plan"]())
            else:
                plan = {s["name"]: s["build_provenance"]["spec"] for s in receipt["steps"] if "build_provenance" in s}
                expected_name = "build-probe" if name in ["probe", "tooling-failure"] else "build-default"
                assert list(plan) == [expected_name]
                build.verify_builds(directory, receipt, plan)
                if name == "tooling-failure":
                    continue
                assert sha(decoded[name + "/kernel.elf"]) == receipt["kernel_sha256"]
                expected_kernel = decoded["normal/elf/default.elf"] if name == "probe" else decoded["before/elf/default.elf"]
                assert decoded[name + "/kernel.elf"] == expected_kernel
                assert sha(decoded[name + "/esp/EFI/veridian/init.elf"]) == receipt["probe_init_sha256"]
                assert receipt["probe_init_sha256"] == sha(decoded["probe/binaries/init-probe.elf"])
                for member in ["EFI/BOOT/BOOTX64.EFI", "EFI/veridian/initramfs.tar"]:
                    assert decoded[name + "/esp/" + member] == decoded["normal/esp/" + member]
                assert set(receipt["image_sha256"]) == set(normal["image_sha256"])
                for member, digest in receipt["image_sha256"].items():
                    assert sha(decoded[name + "/esp/" + member]) == digest
                symbol_step = next(s for s in receipt["steps"] if s["name"] == "probe-symbols")
                symbols = oracle["re"].findall(r"^([0-9a-f]+) [Tt] sec01_denied_in$",
                    decoded[name + "/" + symbol_step["log"]].decode(), oracle["re"].MULTILINE)
                assert len(symbols) == 1 and int(symbols[0], 16) == receipt["denied_in_rip"]
                transform = next(s for s in receipt["steps"] if s["name"] == "objcopy-probe")
                original_input, original_output = map(Path, transform["argv"][-2:])
                assert original_input.name == "kernel.elf"
                assert original_output == original_input.parent / "esp/EFI/veridian/kernel.bin"
    assert normal["steps"][0]["name"] == "rustc-version"
    host = next(s["test_results"] for s in normal["steps"] if s["name"] == "host")
    assert host == [dict(passed=990, failed=0, ignored=19), dict(passed=0, failed=0, ignored=1), dict(passed=19, failed=0, ignored=0)]
    assert "Ran 27 tests" in decoded["normal/baseline-verifier.log"].decode()
    assert "Ran 8 tests" in decoded["probe/probe-validator.log"].decode()
    assert b"9 passed; 0 failed" in decoded["checks/targeted.log"]
    prior = json.loads((ROOT / "kernel/logs/solo-integration/val01-build-provenance/receipt.json").read_text())
    for step in normal["steps"]:
        if "elf_sha256" in step:
            old_step = next(s for s in prior["steps"] if s["name"] == step["name"])
            assert old_step["elf_sha256"] == step["elf_sha256"]
    ignored_before = gzip.decompress((ROOT / "kernel/logs/solo-integration/val01-build-provenance/logs/ignored-inventory.log.gz").read_bytes())
    def ignored(raw):
        return sorted(line for line in raw.decode().splitlines() if line.endswith(": test"))
    assert ignored(ignored_before) == ignored(decoded["normal/ignored-inventory.log"])
    local = run_path(str(ROOT / "tools/verify-local-ioport.py"))
    metrics = {}
    for name, count in [("normal", 3), ("probe", 3), ("before", 1), ("initial-normal", 3)]:
        receipt = data[name]
        assert len(receipt["native"]) == count
        metrics[name] = []
        for run in receipt["native"]:
            prefix = name + "/tcg-" + str(run["cycle"]) + "/"
            serial = decoded[prefix + "serial.log"]
            assert sha(serial) == run["serial_sha256"] and run["verdict"] == "PASS"
            assert run["backend"] == "TCG" and run["smp"] == 1
            assert run["argv"][run["argv"].index("-smp") + 1] == "1"
            if name in ["normal", "initial-normal"]:
                baseline["validate_serial"](serial.decode())
                value = local["validate_positive"](serial.decode())
            else:
                assert sha(decoded[prefix + "qemu.log"]) == run["qemu_log_sha256"]
                value = oracle["validate_serial"](serial.decode(), receipt["denied_in_rip"], name == "before")
                assert value == run["metrics"]
            metrics[name].append(value)
    # Retain and check the independent real two-worktree cache proof too.
    prior_collector = run_path(str(ROOT / "kernel/logs/solo-integration/val01-build-provenance/collect.py"))
    cache_probe = json.loads(decoded["normal/build-isolation-probe/receipt.json"])
    prior_collector["verify_probe"](cache_probe, lambda name: decoded["normal/build-isolation-probe/" + name])
    return dict(tested_head=normal["head"], source_pins=len(pins), host=host,
        component_host=next(s["test_results"] for s in normal["steps"] if s["name"] == "component-host"),
        native=metrics, kernel_elfs_identical_to_prior=True)


def collect():
    decoded = {}
    def keep(path, logical):
        decoded[logical] = path.read_bytes()
    for name, source in [("normal", SCRATCH / "campaign-v2"), ("probe", SCRATCH / "native-v2"),
                         ("before", SCRATCH / "native-v2/before"), ("initial-normal", SCRATCH / "campaign"),
                         ("tooling-failure", SCRATCH / "native")]:
        receipt = json.loads((source / "receipt.json").read_text())
        for member in ["receipt.json", "build-target.json"]:
            keep(source / member, name + "/" + member)
        for step in receipt["steps"]:
            keep(source / step["log"], name + "/" + step["log"])
            if "build_provenance" in step:
                snapshot = step["build_provenance"]["snapshot"]
                keep(source / snapshot, name + "/" + snapshot)
        for member in receipt.get("image_sha256", {}):
            keep(source / "esp" / member, name + "/esp/" + member)
        if name in ["probe", "before"]:
            keep(source / "kernel.elf", name + "/kernel.elf")
        for run in receipt["native"]:
            for member in ["serial.log", "qemu.log"]:
                logical = "tcg-" + str(run["cycle"]) + "/" + member
                keep(source / logical, name + "/" + logical)
    for member in ["historical-function.rs", "kernel-syscall.rs", "historical.patch"]:
        keep(SCRATCH / "native-v2/before" / member, "before/" + member)
    keep(SCRATCH / "native-output.log", "tooling-failure/output.log")
    cache_source = SCRATCH / "campaign-v2/build-isolation-probe"
    cache_probe = json.loads((cache_source / "receipt.json").read_text())
    cache_members = {"receipt.json"}
    cache_members.update(command["log"] for command in cache_probe["commands"])
    for label, case in zip(["a", "b"], cache_probe["cold"]):
        cache_members.update("cold-" + label + "/" + member for member in [case["provenance"]["snapshot"], "build-target.json"])
        cache_members.update("inputs/" + label + "/" + member for member in case["source_sha256"])
    for member in cache_members:
        keep(cache_source / member, "normal/build-isolation-probe/" + member)
    for member in ["existing-work.json", "targeted.log", "preflight-build.log", "run-preflight.py"]:
        keep(SCRATCH / member, "checks/" + member)
    for member in ["receipt.json", "serial.log", "qemu.log"]:
        keep(SCRATCH / "preflight-native" / member, "development-preflight/" + member)
    results = verify(decoded)
    artifacts = {}
    for logical, raw in sorted(decoded.items()):
        compressed = not logical.endswith((".json", ".py", ".toml", "Cargo.lock"))
        stored = gzip.compress(raw, compresslevel=9, mtime=0) if compressed else raw
        name = logical + (".gz" if compressed else "")
        target = OUT / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(stored)
        artifacts[name] = dict(logical=logical, gzip=compressed, bytes=len(stored), sha256=sha(stored),
                               source_bytes=len(raw), source_sha256=sha(raw))
    manifest = dict(verdict="PASS", starting_base=BASE, results=results, artifacts=artifacts,
        collector_sha256=sha(Path(__file__).read_bytes()),
        scope="Local BSP TCG Ring 3 port-0x80 IN, self revoke, exact #GP, normal fault IPC/reply, regrant recovery and probe cap cleanup. Separate shared-VSpace worker CSpace; no SMP, hardware or full resource-reclamation claim. Integration pending.")
    (OUT / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print("SEC-01 Ring 3 collected", len(artifacts), "artifacts")


def delivery():
    assert not git("status", "--porcelain"), "requires a clean delivery HEAD"
    manifest = json.loads((OUT / "manifest.json").read_text())
    assert manifest["verdict"] == "PASS" and manifest["collector_sha256"] == sha(Path(__file__).read_bytes())
    decoded = {}
    for name, pin in manifest["artifacts"].items():
        assert (OUT / name).resolve().is_relative_to(OUT)
        stored = (OUT / name).read_bytes()
        assert sha(stored) == pin["sha256"] and len(stored) == pin["bytes"]
        raw = gzip.decompress(stored) if pin["gzip"] else stored
        assert sha(raw) == pin["source_sha256"] and len(raw) == pin["source_bytes"]
        assert pin["logical"] not in decoded
        decoded[pin["logical"]] = raw
    assert verify(decoded) == manifest["results"]
    report = dict(verdict="PASS", head=git("rev-parse", "HEAD").decode().strip(),
        tested_head=manifest["results"]["tested_head"], artifacts=len(decoded), source_pins=manifest["results"]["source_pins"],
        normal_tcg=3, ring3_tcg=3, historical_control=1, scope=manifest["scope"])
    destination = SCRATCH / "delivery-receipt.json"
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_text(json.dumps(report, indent=2) + "\n")
    print("SEC-01 Ring 3 delivery", report["head"], "PASS;", report["artifacts"], "artifacts")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--collect", action="store_true")
    args = parser.parse_args()
    collect() if args.collect else delivery()
