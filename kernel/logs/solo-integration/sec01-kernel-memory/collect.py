#!/usr/bin/env python3
"""Retain source-bound full-window kernel ownership evidence."""
import gzip
import hashlib
import json
from pathlib import Path
from runpy import run_path
import struct
import subprocess

ROOT = Path(__file__).resolve().parents[4]
OUT = Path(__file__).resolve().parent
SCRATCH = Path("/workspace/scratch/sec01-kernel-ownership")
RUN = SCRATCH / "campaign"
BASE = "99f2ad5e00619c54ecad93eb378043c809483c72"
BASELINE = run_path(str(ROOT / "tools/check-integration-baseline.py"))
PROBES = run_path(str(ROOT / "tools/run-kernel-memory-probes.py"))


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def read(path):
    return json.loads(path.read_text())


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


def elf_extent(raw):
    assert raw[:6] == b"\x7fELF\x02\x01"
    h = struct.unpack_from("<HHIQQQIHHHHHH", raw, 16)
    assert h[3] == 0xffffffff80000000
    loads = [struct.unpack_from("<IIQQQQQQ", raw, h[4] + i * h[8]) for i in range(h[9])]
    loads = [p for p in loads if p[0] == 1]
    assert loads and all(0xffffffff80000000 <= p[3] < p[3] + p[6] <= 0xffffffff84000000 for p in loads)
    return max(p[3] + p[6] for p in loads) - 0xffffffff80000000


def main():
    data = read(RUN / "receipt.json")
    assert data["verdict"] == "PASS" and not data["dirty"]
    assert data["source_sha256"] == BASELINE["sources"]()
    for name, digest in data["source_sha256"].items():
        assert sha(git("show", data["head"] + ":" + name)) == digest, name
    changed = git("diff", "--name-only", BASE, "--", "bootloader", "kernel/src", "kernel/linker.ld", "shared", "init", "crates", "libveridian", "Cargo.toml", "Cargo.lock").decode().splitlines()
    assert changed == ["bootloader/src/main.rs", "bootloader/src/paging.rs", "kernel/linker.ld", "kernel/src/mm/mod.rs", "kernel/src/mm/pmm.rs", "shared/src/kernel_memory.rs", "shared/src/lib.rs"]
    host = next(s["test_results"] for s in data["steps"] if s["name"] == "host")
    assert host == [dict(passed=972, failed=0, ignored=19), dict(passed=0, failed=0, ignored=1), dict(passed=19, failed=0, ignored=0)]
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
        assert step["exit"] == 0 and not step["timed_out"]
        assert sha((RUN / step["log"]).read_bytes()) == step["log_sha256"]
        keep(RUN / step["log"], "logs/" + step["log"] + ".gz", True)
    extents = {}
    for name in BASELINE["PROFILES"]:
        path = RUN / "elf" / (name + ".elf")
        step = next(s for s in data["steps"] if s["name"] == "build-" + name)
        assert sha(path.read_bytes()) == step["elf_sha256"]
        extents[name] = elf_extent(path.read_bytes())
        keep(path, "elf/" + name + ".elf.gz", True)
    for name, digest in data["image_sha256"].items():
        assert sha((RUN / "esp" / name).read_bytes()) == digest
        keep(RUN / "esp" / name, "image/" + name + ".gz", True)
    prior = read(ROOT / "kernel/logs/solo-integration/boot02-files/receipt.json")
    image_changes = [n for n, h in data["image_sha256"].items() if prior["image_sha256"][n] != h]
    assert image_changes == ["EFI/BOOT/BOOTX64.EFI", "EFI/veridian/kernel.bin"]
    assert len(data["native"]) == 3
    positive = []
    for cycle in data["native"]:
        folder = RUN / ("tcg-" + str(cycle["cycle"]))
        raw = (folder / "serial.log").read_bytes()
        assert sha(raw) == cycle["serial_sha256"] and cycle["verdict"] == "PASS"
        owned = PROBES["validate_owned_serial"](raw.decode(errors="replace"))
        assert owned["relocated"] and owned["metrics"] == cycle["metrics"]
        assert owned["linked_bytes"] == extents["component-lifecycle"]
        positive.append(owned)
        for name in ["serial.log", "qemu.log"]:
            keep(folder / name, folder.name + "/" + name + ".gz", True)
    before = read(SCRATCH / "before.json")
    assert before["head"] == BASE and before["exit"] == 101
    assert sha(git("show", BASE + ":bootloader/src/main.rs")) == before["source_sha256"]
    assert sha((SCRATCH / "before-witness.rs").read_bytes()) == before["witness_sha256"]
    assert "0 passed; 1 failed;" in (SCRATCH / "before.log").read_text()
    assert "12 passed; 0 failed;" in (SCRATCH / "targeted.log").read_text()
    oversized = read(SCRATCH / "oversized.json")
    assert oversized["exit"] != 0
    assert sha((ROOT / "kernel/linker.ld").read_bytes()) == oversized["linker_sha256"]
    assert sha((SCRATCH / "oversized.rs").read_bytes()) == oversized["fixture_sha256"]
    assert "kernel exceeds owned 64 MiB boot window" in (SCRATCH / "oversized.log").read_text()
    formatting = read(SCRATCH / "format.json")
    assert formatting["exit"] == 0
    for name, digest in formatting["source_sha256"].items():
        assert sha((ROOT / name).read_bytes()) == digest
    old_ignored = gzip.decompress((ROOT / "kernel/logs/solo-integration/boot02-files/logs/ignored-inventory.log.gz").read_bytes()).decode()
    def ignored(text):
        return sorted(line for line in text.splitlines() if line.endswith(": test"))
    assert ignored((RUN / "ignored-inventory.log").read_text()) == ignored(old_ignored)
    for folder, script in [("memory-probes", "run-kernel-memory-probes.py"), ("file-refusals", "run-boot-file-refusals.py")]:
        negative = read(SCRATCH / folder / "receipt.json")
        assert negative["verdict"] == "PASS" and negative["image_head"] == data["head"]
        assert negative["campaign_sha256"] == sha((RUN / "receipt.json").read_bytes())
        assert sha((ROOT / "tools" / script).read_bytes()) == negative["observer_sha256"]
        assert sha(git("show", negative["head"] + ":tools/" + script)) == negative["observer_sha256"]
        if folder == "memory-probes":
            assert negative["positive"] == positive and len(negative["cases"]) == 1
        else:
            assert len(negative["cases"]) == 2
        keep(SCRATCH / folder / "receipt.json", folder + "/receipt.json")
        keep(ROOT / "tools" / script, folder + "/observer.py.gz", True)
        for case in negative["cases"]:
            run = SCRATCH / folder / case["case"]
            raw = (run / "serial.log").read_bytes()
            assert sha(raw) == case["serial_sha256"] and case["verdict"] == "PASS" and not case["kernel_started"]
            text = raw.decode(errors="replace")
            if folder == "memory-probes":
                assert case["ram_mib"] == 96 and not case["copied"]
                assert PROBES["DIAGNOSTIC"] in text and "Unavailable" in text
                assert "Kernel claim Preferred" in text and "Kernel claim Below" in text
            else:
                assert "TooLarge" in text
                assert sha((run / "esp/EFI/veridian" / case["fixture_name"]).read_bytes()) == case["fixture_sha256"]
            for name in ["serial.log", "qemu.log"]:
                keep(run / name, folder + "/" + case["case"] + "/" + name + ".gz", True)
    for name in ["before.json", "before-witness.rs", "existing-work.json", "oversized.rs", "oversized.json", "format.json", "format.log"]:
        keep(SCRATCH / name, "checks/" + name)
    for name in ["before.log", "targeted.log", "oversized.log"]:
        keep(SCRATCH / name, "checks/" + name + ".gz", True)
    patch = SCRATCH / "correction.diff"
    patch.write_bytes(git("diff", BASE, "--", "bootloader/src", "kernel/src/mm", "kernel/linker.ld", "shared/src", "kernel/tests/r01a-host/src"))
    keep(patch, "checks/correction.diff.gz", True)
    manifest = dict(verdict="PASS", findings=["F-BH2-1", "F-BH2-2"], starting_base=BASE,
        tested_head=data["head"], source_pins=len(data["source_sha256"]), host=host,
        component_host=next(s["test_results"] for s in data["steps"] if s["name"] == "component-host"),
        scope="Solo 64 MiB kernel-window ownership, relocation and PMM exclusion; integration pending. No W^X, reclamation, shell, SMP or hardware closure.",
        kernel_release_profiles=list(BASELINE["PROFILES"]), linked_memory_spans=extents,
        native_cycles=3, native_refusals=3, positive=positive, image_members_changed=image_changes,
        collector_sha256=sha(Path(__file__).read_bytes()), artifacts=artifacts)
    (OUT / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print("SEC-01 kernel ownership evidence PASS:", len(artifacts), "artifacts")


if __name__ == "__main__":
    main()
