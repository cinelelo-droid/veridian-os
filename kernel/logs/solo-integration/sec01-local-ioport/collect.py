#!/usr/bin/env python3
"""Retain local IOPB evidence, the native before witness and cache failure."""
import gzip
import hashlib
import json
from pathlib import Path
from runpy import run_path
import struct
import subprocess

ROOT = Path(__file__).resolve().parents[4]
OUT = Path(__file__).resolve().parent
SCRATCH = Path("/workspace/scratch/sec01-local-ioport")
RUN = SCRATCH / "campaign-exclusive"
BASE = "a88f6200cb8706f51e341ceac18011fd5c1ce463"
BASELINE = run_path(str(ROOT / "tools/check-integration-baseline.py"))
OBSERVER = run_path(str(ROOT / "tools/verify-local-ioport.py"))


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def read(path):
    return json.loads(path.read_text())


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


def pe_metadata_changes(old, new):
    """Allow only COFF/debug timestamps and the CodeView GUID to differ."""
    def fields(raw):
        pe = struct.unpack_from("<I", raw, 0x3c)[0]
        assert raw[:2] == b"MZ" and raw[pe:pe + 4] == b"PE\0\0"
        sections = struct.unpack_from("<H", raw, pe + 6)[0]
        optional = pe + 24
        assert struct.unpack_from("<H", raw, optional)[0] == 0x20b
        size = struct.unpack_from("<H", raw, pe + 20)[0]
        debug_rva, debug_size = struct.unpack_from("<II", raw, optional + 112 + 6 * 8)
        offset = None
        for i in range(sections):
            section = optional + size + i * 40
            virtual_size, rva, raw_size, raw_offset = struct.unpack_from("<IIII", raw, section + 8)
            if rva <= debug_rva < rva + raw_size:
                offset = raw_offset + debug_rva - rva
        assert offset is not None and debug_size % 28 == 0
        ranges = [(pe + 8, pe + 12)]
        for i in range(debug_size // 28):
            entry = offset + i * 28
            kind, length, _, pointer = struct.unpack_from("<IIII", raw, entry + 12)
            ranges.append((entry + 4, entry + 8))
            if kind == 2:
                assert length >= 24 and raw[pointer:pointer + 4] == b"RSDS"
                ranges.append((pointer + 4, pointer + 20))
        return ranges
    assert len(old) == len(new)
    ranges = fields(old)
    assert ranges == fields(new)
    differences = [i for i, (a, b) in enumerate(zip(old, new)) if a != b]
    assert differences and all(any(start <= i < end for start, end in ranges) for i in differences)
    return dict(old_sha256=sha(old), new_sha256=sha(new),
                differing_offsets=differences, allowed_metadata_ranges=[list(pair) for pair in ranges],
                other_bytes_identical=True)


def main():
    data = read(RUN / "receipt.json")
    assert data["verdict"] == "PASS" and not data["dirty"]
    assert data["source_sha256"] == BASELINE["sources"]()
    for name, digest in data["source_sha256"].items():
        assert sha(git("show", data["head"] + ":" + name)) == digest, name
    changed = git("diff", "--name-only", BASE, "--", "kernel/src", "bootloader", "shared", "init", "crates", "libveridian", "Cargo.toml", "Cargo.lock", "kernel/linker.ld").decode().splitlines()
    assert changed == ["kernel/src/arch/x86_64/io_bitmap.rs", "kernel/src/arch/x86_64/mod.rs", "kernel/src/arch/x86_64/tss.rs", "kernel/src/sched/scheduler.rs", "kernel/src/syscall/mod.rs"]
    host = next(s["test_results"] for s in data["steps"] if s["name"] == "host")
    assert host == [dict(passed=981, failed=0, ignored=19), dict(passed=0, failed=0, ignored=1), dict(passed=19, failed=0, ignored=0)]
    observed = read(SCRATCH / "observed/receipt.json")
    assert observed["verdict"] == "PASS" and observed["image_head"] == data["head"]
    assert observed["campaign_sha256"] == sha((RUN / "receipt.json").read_bytes())
    script = "tools/verify-local-ioport.py"
    assert sha((ROOT / script).read_bytes()) == sha(git("show", observed["head"] + ":" + script)) == observed["observer_sha256"]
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
    for name in BASELINE["PROFILES"]:
        path = RUN / "elf" / (name + ".elf")
        step = next(s for s in data["steps"] if s["name"] == "build-" + name)
        assert sha(path.read_bytes()) == step["elf_sha256"]
        keep(path, "elf/" + name + ".elf.gz", True)
    prior = read(ROOT / "kernel/logs/solo-integration/sec01-kernel-memory/receipt.json")
    image_changes = [n for n, h in data["image_sha256"].items() if prior["image_sha256"][n] != h]
    assert image_changes == ["EFI/BOOT/BOOTX64.EFI", "EFI/veridian/kernel.bin"]
    old_efi = gzip.decompress((ROOT / "kernel/logs/solo-integration/sec01-kernel-memory/image/EFI/BOOT/BOOTX64.EFI.gz").read_bytes())
    assert sha(old_efi) == prior["image_sha256"]["EFI/BOOT/BOOTX64.EFI"]
    metadata = pe_metadata_changes(old_efi, (RUN / "esp/EFI/BOOT/BOOTX64.EFI").read_bytes())
    (SCRATCH / "image-buildmetadata.json").write_text(json.dumps(metadata, indent=2) + "\n")
    keep(SCRATCH / "image-buildmetadata.json", "checks/image-buildmetadata.json")
    for name, digest in data["image_sha256"].items():
        assert sha((RUN / "esp" / name).read_bytes()) == digest
        keep(RUN / "esp" / name, "image/" + name + ".gz", True)
    positive = []
    assert len(data["native"]) == 3
    for cycle in data["native"]:
        folder = RUN / ("tcg-" + str(cycle["cycle"]))
        raw = (folder / "serial.log").read_bytes()
        assert sha(raw) == cycle["serial_sha256"] and cycle["verdict"] == "PASS"
        positive.append(OBSERVER["validate_positive"](raw.decode(errors="replace")))
        for name in ["serial.log", "qemu.log"]:
            keep(folder / name, folder.name + "/" + name + ".gz", True)
    assert positive == observed["positive"]
    before = read(SCRATCH / "native-before/receipt.json")
    assert before["verdict"] == "EXPECTED_FAILURE_OBSERVED" and before["build"]["exit"] == 0
    assert observed["before_sha256"] == sha((SCRATCH / "native-before/receipt.json").read_bytes())
    assert set(before["source_sha256"]) == set(data["source_sha256"])
    changed = [n for n, h in before["source_sha256"].items() if data["source_sha256"][n] != h]
    assert changed == ["kernel/src/syscall/mod.rs"]
    snapshot = (SCRATCH / "native-before/witness-syscall.rs").read_bytes()
    assert sha(snapshot) == before["source_sha256"]["kernel/src/syscall/mod.rs"]
    old = git("show", BASE + ":kernel/src/syscall/mod.rs").decode()
    assert OBSERVER["recompute"](snapshot.decode()) == OBSERVER["recompute"](old)
    raw = (SCRATCH / "native-before/serial.log").read_bytes()
    assert sha(raw) == before["serial_sha256"]
    OBSERVER["validate_before"](raw.decode(errors="replace"))
    assert sha((SCRATCH / "native-before/witness.elf").read_bytes()) == before["elf_sha256"]
    for name, digest in before["image_sha256"].items():
        assert sha((SCRATCH / "native-before/esp" / name).read_bytes()) == digest
        if name == "EFI/BOOT/BOOTX64.EFI":
            assert digest == prior["image_sha256"][name]
        elif name != "EFI/veridian/kernel.bin":
            assert digest == data["image_sha256"][name]
    failed = read(SCRATCH / "campaign/receipt.json")
    assert failed["verdict"] == "FAIL" and failed["source_sha256"] == data["source_sha256"]
    bad_build = next(s for s in failed["steps"] if s["name"] == "build-component-lifecycle")
    good_build = next(s for s in data["steps"] if s["name"] == "build-component-lifecycle")
    assert bad_build["elf_sha256"] == before["elf_sha256"] != good_build["elf_sha256"]
    assert failed["image_sha256"] == before["image_sha256"]
    assert len(failed["native"]) == 1 and failed["native"][0]["verdict"] == "FAIL"
    raw = (SCRATCH / "campaign/tcg-1/serial.log").read_bytes()
    assert sha(raw) == failed["native"][0]["serial_sha256"]
    OBSERVER["validate_before"](raw.decode(errors="replace"))
    red = read(SCRATCH / "before.json")
    assert red["head"] == BASE and red["exit"] == 101
    assert sha(git("show", BASE + ":kernel/src/syscall/mod.rs")) == red["source_sha256"]
    assert sha((SCRATCH / "before-witness.rs").read_bytes()) == red["witness_sha256"]
    assert "0 passed; 1 failed;" in (SCRATCH / "before.log").read_text()
    assert "9 passed; 0 failed;" in (SCRATCH / "targeted.log").read_text()
    formatting = read(SCRATCH / "format.json")
    assert formatting["exit"] == 0
    for name, digest in formatting["source_sha256"].items():
        assert sha((ROOT / name).read_bytes()) == digest
    old_ignored = gzip.decompress((ROOT / "kernel/logs/solo-integration/sec01-kernel-memory/logs/ignored-inventory.log.gz").read_bytes()).decode()
    def ignored(text):
        return sorted(line for line in text.splitlines() if line.endswith(": test"))
    assert ignored(old_ignored) == ignored((RUN / "ignored-inventory.log").read_text())
    keep(SCRATCH / "observed/receipt.json", "observed/receipt.json")
    keep(ROOT / script, "observed/observer.py.gz", True)
    for name in ["receipt.json", "build.log", "serial.log", "qemu.log", "witness.elf", "witness.diff", "witness-syscall.rs"]:
        keep(SCRATCH / "native-before" / name, "native-before/" + name + ".gz", True)
    keep(SCRATCH / "native-before/esp/EFI/veridian/kernel.bin", "native-before/kernel.bin.gz", True)
    keep(SCRATCH / "run-native-before.py", "native-before/runner.py.gz", True)
    keep(SCRATCH / "native-before-setup.json", "native-before/setup.json")
    keep(SCRATCH / "campaign/receipt.json", "cache-failure/receipt.json")
    for step in failed["steps"]:
        assert sha((SCRATCH / "campaign" / step["log"]).read_bytes()) == step["log_sha256"]
        keep(SCRATCH / "campaign" / step["log"], "cache-failure/logs/" + step["log"] + ".gz", True)
    for name in ["serial.log", "qemu.log"]:
        keep(SCRATCH / "campaign/tcg-1" / name, "cache-failure/" + name + ".gz", True)
    for name in ["before.json", "before-witness.rs", "existing-work.json", "format.json", "format.log"]:
        keep(SCRATCH / name, "checks/" + name)
    for name in ["before.log", "targeted.log", "targeted-path-error.log"]:
        keep(SCRATCH / name, "checks/" + name + ".gz", True)
    patch = SCRATCH / "correction.diff"
    patch.write_bytes(git("diff", BASE, "--", "kernel/src", "kernel/tests/r01a-host/src"))
    keep(patch, "checks/correction.diff.gz", True)
    manifest = dict(verdict="PASS", finding="F-GC-2 local phase; remote path open", starting_base=BASE,
        tested_head=data["head"], source_pins=len(data["source_sha256"]), host=host,
        component_host=next(s["test_results"] for s in data["steps"] if s["name"] == "component-host"),
        scope=observed["scope"], integration="pending", native_cycles=3, native_expected_failures=1,
        cache_failure="Foreign worktree ELF reused in the shared target; failed receipt and logs retained. Complete campaign repeated in an exclusive target.",
        image_members_changed=image_changes, efi_metadata_only=metadata, positive=positive,
        collector_sha256=sha(Path(__file__).read_bytes()), artifacts=artifacts)
    (OUT / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print("SEC-01 local IOPB evidence PASS:", len(artifacts), "artifacts")


if __name__ == "__main__":
    main()
