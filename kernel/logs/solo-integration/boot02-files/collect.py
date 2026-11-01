#!/usr/bin/env python3
"""Retain F-BH2-6 bounded-file evidence, real firmware refusals and original witness."""
import gzip
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[4]
OUT = Path(__file__).resolve().parent
SCRATCH = Path("/workspace/scratch/boot02-file-loading")
RUN = SCRATCH / "campaign"
BASE = "21ea0e44b6306085831bc21d340013d0a05ef902"


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def read(path):
    return json.loads(path.read_text())


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


def main():
    spec = importlib.util.spec_from_file_location("baseline", ROOT / "tools/check-integration-baseline.py")
    baseline = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(baseline)
    data = read(RUN / "receipt.json")
    assert data["verdict"] == "PASS" and not data["dirty"]
    assert data["source_sha256"] == baseline.sources()
    for name, digest in data["source_sha256"].items():
        assert sha(git("show", data["head"] + ":" + name)) == digest, name
    protected = ["kernel/src", "shared", "bootloader", "init", "crates", "libveridian", "Cargo.toml", "Cargo.lock", "agent.ld"]
    changed = git("diff", "--name-only", BASE, "--", *protected).decode().splitlines()
    assert changed == ["bootloader/src/file_load.rs", "bootloader/src/main.rs"]
    host = next(s["test_results"] for s in data["steps"] if s["name"] == "host")
    assert host == [dict(passed=960, failed=0, ignored=19), dict(passed=0, failed=0, ignored=1), dict(passed=19, failed=0, ignored=0)]
    builds = [s for s in data["steps"] if s["name"].startswith("build-")]
    assert len(builds) == 8 and all(s["exit"] == 0 for s in data["steps"])
    for step in data["steps"]:
        assert sha((RUN / step["log"]).read_bytes()) == step["log_sha256"]
    for name in baseline.PROFILES:
        step = next(s for s in builds if s["name"] == "build-" + name)
        assert sha((RUN / "elf" / (name + ".elf")).read_bytes()) == step["elf_sha256"]
    for name, digest in data["image_sha256"].items():
        assert sha((RUN / "esp" / name).read_bytes()) == digest
    prior = read(ROOT / "kernel/logs/solo-integration/sec01-bootinfo/receipt.json")
    image_changes = [n for n, h in data["image_sha256"].items() if prior["image_sha256"][n] != h]
    assert image_changes == ["EFI/BOOT/BOOTX64.EFI"]
    assert len(data["native"]) == 3
    for cycle in data["native"]:
        assert cycle["verdict"] == "PASS" and cycle["smp"] == 1 and cycle["backend"] == "TCG"
        raw = (RUN / ("tcg-" + str(cycle["cycle"])) / "serial.log").read_bytes()
        assert sha(raw) == cycle["serial_sha256"]
        assert baseline.validate_serial(raw.decode(errors="replace")) == cycle["metrics"]
    before = read(SCRATCH / "before.json")
    assert before["head"] == BASE and before["exit"] == 101
    assert sha(git("show", BASE + ":bootloader/src/main.rs")) == before["source_sha256"]
    assert sha((SCRATCH / "before-witness.rs").read_bytes()) == before["witness_sha256"]
    red = (SCRATCH / "before.log").read_text()
    assert "F-BH2-6: firmware file size reaches an unbounded allocation" in red
    assert "0 passed; 1 failed;" in red
    assert "10 passed; 0 failed;" in (SCRATCH / "targeted.log").read_text()
    fmt = read(SCRATCH / "format.json")
    assert fmt["exit"] == 0
    for name, digest in fmt["source_sha256"].items():
        assert sha((ROOT / name).read_bytes()) == digest
    negative = read(SCRATCH / "refusals/receipt.json")
    assert negative["verdict"] == "PASS" and len(negative["cases"]) == 2
    assert negative["image_head"] == data["head"] and negative["campaign_sha256"] == sha((RUN / "receipt.json").read_bytes())
    observer = "tools/run-boot-file-refusals.py"
    assert sha((ROOT / observer).read_bytes()) == sha(git("show", negative["head"] + ":" + observer)) == negative["observer_sha256"]
    for case in negative["cases"]:
        folder = SCRATCH / "refusals" / case["case"]
        raw = (folder / "serial.log").read_bytes()
        assert sha(raw) == case["serial_sha256"] and case["verdict"] == "PASS" and not case["kernel_started"]
        text = raw.decode(errors="replace")
        diagnostic = "[BOOT] Failed to load kernel file" if case["case"] == "kernel" else "[BOOT] Optional boot image rejected"
        assert diagnostic in text and "TooLarge" in text and "[KERN]" not in text
        expected = (32 if case["case"] == "kernel" else 64) * 1024 * 1024 + 1
        target = folder / "esp/EFI/veridian" / case["fixture_name"]
        assert case["fixture_bytes"] == target.stat().st_size == expected
        assert sha(target.read_bytes()) == case["fixture_sha256"]
        for name, digest in data["image_sha256"].items():
            if name != "EFI/veridian/" + case["fixture_name"]:
                assert sha((folder / "esp" / name).read_bytes()) == digest
    def ignored(text):
        return sorted(line for line in text.splitlines() if line.endswith(": test"))
    old_ignored = ROOT / "kernel/logs/solo-integration/sec01-bootinfo/logs/ignored-inventory.log.gz"
    assert ignored((RUN / "ignored-inventory.log").read_text()) == ignored(gzip.decompress(old_ignored.read_bytes()).decode())
    artifacts = {}
    def keep(source, name, compress=False):
        raw = source.read_bytes()
        stored = gzip.compress(raw, compresslevel=9, mtime=0) if compress else raw
        target = OUT / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(stored)
        artifacts[str(target.relative_to(ROOT))] = dict(bytes=len(stored), sha256=sha(stored), gzip=compress, source_bytes=len(raw), source_sha256=sha(raw))
    keep(RUN / "receipt.json", "receipt.json")
    for step in data["steps"]:
        keep(RUN / step["log"], "logs/" + step["log"] + ".gz", True)
    for name in baseline.PROFILES:
        keep(RUN / "elf" / (name + ".elf"), "elf/" + name + ".elf.gz", True)
    for name in data["image_sha256"]:
        keep(RUN / "esp" / name, "image/" + name + ".gz", True)
    for cycle in data["native"]:
        for name in ["serial.log", "qemu.log"]:
            keep(RUN / ("tcg-" + str(cycle["cycle"])) / name, "tcg-" + str(cycle["cycle"]) + "/" + name + ".gz", True)
    for name in ["before.json", "before-witness.rs", "existing-work.json", "format.json", "format.log"]:
        keep(SCRATCH / name, "checks/" + name)
    for name in ["before.log", "targeted.log", "bootloader-preflight.log"]:
        keep(SCRATCH / name, "checks/" + name + ".gz", True)
    keep(SCRATCH / "refusals/receipt.json", "refusals/receipt.json")
    keep(ROOT / "tools/run-boot-file-refusals.py", "refusals/observer.py.gz", True)
    for case in negative["cases"]:
        for name in ["serial.log", "qemu.log"]:
            keep(SCRATCH / "refusals" / case["case"] / name, "refusals/" + case["case"] + "/" + name + ".gz", True)
    patch = SCRATCH / "correction.diff"
    patch.write_bytes(git("diff", BASE, "--", "bootloader/src/main.rs", "bootloader/src/file_load.rs", "kernel/tests/r01a-host/src/lib.rs", "kernel/tests/r01a-host/src/boot02_files.rs"))
    keep(patch, "checks/correction.diff.gz", True)
    report = dict(verdict="PASS", finding="F-BH2-6", starting_base=BASE, tested_head=data["head"],
        scope="Bounded boot file allocation and complete advertised reads on solo; no image-format/authenticity, aggregate RAM or F-BH2-1 closure.",
        disposition="Corrected and validated in fix/boot02-bounded-file-loading; integration pending.",
        source_pins=len(data["source_sha256"]), host=host,
        component_host=next(s["test_results"] for s in data["steps"] if s["name"] == "component-host"),
        kernel_release_profiles=list(baseline.PROFILES), native_cycles=3, image_members_changed=image_changes,
        structural_regression=dict(before_passed=0, before_failed=1, after_passed=10, huge_allocation_attempted=False),
        native_refusals=2, limits_mib=dict(kernel=32, initrd=32, initramfs=64), collector_sha256=sha(Path(__file__).read_bytes()), artifacts=artifacts)
    (OUT / "manifest.json").write_text(json.dumps(report, indent=2) + "\n")
    print("BOOT-02 files evidence PASS:", len(artifacts), "artifacts")


if __name__ == "__main__":
    main()
