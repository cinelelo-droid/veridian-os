#!/usr/bin/env python3
"""Retain F-BH2-7 evidence for the selected solo producer, including the red witness."""
import gzip
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[4]
OUT = Path(__file__).resolve().parent
SCRATCH = Path("/workspace/scratch/sec01-bootinfo")
RUN = SCRATCH / "campaign"
BASE = "6e4619a86df030f595506ae7a240e898e5806dd9"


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
    assert changed == ["bootloader/src/main.rs", "shared/src/boot_info.rs"]
    old = git("show", BASE + ":shared/src/boot_info.rs").decode()
    new = (ROOT / "shared/src/boot_info.rs").read_text()
    for name in ["MemoryRegion", "MemoryRegionKind", "MemoryMap", "FramebufferInfo", "PixelFormat", "BootInfo"]:
        def declaration(source):
            a = source.find("pub struct " + name + " {")
            if a == -1:
                a = source.index("pub enum " + name + " {")
            return source[source.rfind("#[repr(", 0, a):source.index("\n}", a) + 2]
        assert declaration(old) == declaration(new), name
    host = next(s["test_results"] for s in data["steps"] if s["name"] == "host")
    assert host == [dict(passed=950, failed=0, ignored=19), dict(passed=0, failed=0, ignored=1), dict(passed=19, failed=0, ignored=0)]
    builds = [s for s in data["steps"] if s["name"].startswith("build-")]
    assert len(builds) == 8 and all(s["exit"] == 0 for s in data["steps"])
    for step in data["steps"]:
        assert sha((RUN / step["log"]).read_bytes()) == step["log_sha256"]
    for name in baseline.PROFILES:
        step = next(s for s in builds if s["name"] == "build-" + name)
        assert sha((RUN / "elf" / (name + ".elf")).read_bytes()) == step["elf_sha256"]
    for name, digest in data["image_sha256"].items():
        assert sha((RUN / "esp" / name).read_bytes()) == digest
    prior = read(ROOT / "kernel/logs/solo-integration/base01/receipt.json")
    image_changes = [n for n, h in data["image_sha256"].items() if prior["image_sha256"][n] != h]
    assert image_changes == ["EFI/BOOT/BOOTX64.EFI"]
    assert len(data["native"]) == 3
    for cycle in data["native"]:
        assert cycle["verdict"] == "PASS" and cycle["smp"] == 1 and cycle["backend"] == "TCG"
        raw = (RUN / ("tcg-" + str(cycle["cycle"])) / "serial.log").read_bytes()
        assert sha(raw) == cycle["serial_sha256"]
        assert baseline.validate_serial(raw.decode(errors="replace")) == cycle["metrics"]
    before = read(SCRATCH / "before-source.json")
    assert before["head"] == BASE and before["dirty"]
    for name, digest in before["source_sha256"].items():
        assert sha(git("show", BASE + ":" + name)) == digest
    assert sha((SCRATCH / "regression-before.rs").read_bytes()) == before["test_sha256"]
    assert sha((ROOT / "kernel/tests/r01a-host/src/lib.rs").read_bytes()) == before["registry_sha256"]
    red = (SCRATCH / "before.log").read_text()
    assert "F-BH2-7: a BootInfo reference is formed over uninitialized firmware pages" in red
    assert "0 passed; 1 failed;" in red and read(SCRATCH / "before-command.json")["exit"] == 101
    assert (SCRATCH / "layout-before.txt").read_bytes() == (SCRATCH / "layout-after.txt").read_bytes()
    assert read(SCRATCH / "layout-receipt.json")["equal"]
    fmt = read(SCRATCH / "format-receipt.json")
    assert fmt["exit"] == 0
    for name, digest in fmt["source_sha256"].items():
        assert sha((ROOT / name).read_bytes()) == digest
    def ignored(text):
        return sorted(line for line in text.splitlines() if line.endswith(": test"))
    assert ignored((RUN / "ignored-inventory.log").read_text()) == ignored(gzip.decompress((ROOT / "kernel/logs/solo-integration/base01/gates/ignored-inventory.log.gz").read_bytes()).decode())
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
    for name in ["before-source.json", "before-command.json", "regression-before.rs", "layout.rs", "layout-before.txt", "layout-after.txt", "layout-receipt.json", "existing-work.json", "existing-work-refresh.json", "format-receipt.json", "format-final.log"]:
        keep(SCRATCH / name, "checks/" + name)
    keep(SCRATCH / "registry-before.diff", "checks/registry-before.diff.gz", True)
    for name in ["before.log", "after-targeted.log"]:
        keep(SCRATCH / name, "checks/" + name + ".gz", True)
    patch = SCRATCH / "correction.diff"
    patch.write_bytes(git("diff", BASE, "--", "bootloader/src/main.rs", "shared/src/boot_info.rs", "kernel/tests/r01a-host/src/lib.rs", "kernel/tests/r01a-host/src/sec01_boot_info.rs"))
    keep(patch, "checks/correction.diff.gz", True)
    report = dict(verdict="PASS", finding="F-BH2-7", starting_base=BASE, tested_head=data["head"],
        scope="Typed BootInfo producer initialization on solo, unchanged handoff layout; no other SEC-01/RUN-01 closure or hardware claim.",
        disposition="Corrected and validated in fix/sec01-bootinfo-initialization; integration and other branch dispositions pending.",
        source_pins=len(data["source_sha256"]), host=host,
        component_host=next(s["test_results"] for s in data["steps"] if s["name"] == "component-host"),
        kernel_release_profiles=list(baseline.PROFILES), native_cycles=3, image_members_changed=image_changes,
        structural_regression=dict(before_passed=0, before_failed=1, after_passed=6, invalid_reference_executed=False),
        collector_sha256=sha(Path(__file__).read_bytes()), artifacts=artifacts)
    (OUT / "manifest.json").write_text(json.dumps(report, indent=2) + "\n")
    print("SEC-01 BootInfo evidence PASS:", len(artifacts), "artifacts")


if __name__ == "__main__":
    main()
