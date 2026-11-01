#!/usr/bin/env python3
"""Verify retained local IOPB evidence at a clean delivery HEAD."""
import gzip
import hashlib
import json
from pathlib import Path
from runpy import run_path
import subprocess

ROOT = Path(__file__).resolve().parents[4]
OUT = Path(__file__).resolve().parent


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


def main():
    assert not git("status", "--porcelain"), "requires a clean delivery HEAD"
    manifest = json.loads((OUT / "manifest.json").read_text())
    assert manifest["verdict"] == "PASS"
    assert sha((OUT / "collect.py").read_bytes()) == manifest["collector_sha256"]
    for name, pin in manifest["artifacts"].items():
        stored = (ROOT / name).read_bytes()
        assert len(stored) == pin["bytes"] and sha(stored) == pin["sha256"], name
        decoded = gzip.decompress(stored) if pin["gzip"] else stored
        assert len(decoded) == pin["source_bytes"] and sha(decoded) == pin["source_sha256"], name

    def raw(name):
        path = OUT / name
        pin = manifest["artifacts"][str(path.relative_to(ROOT))]
        stored = path.read_bytes()
        return gzip.decompress(stored) if pin["gzip"] else stored

    definitions = run_path(str(OUT / "collect.py"))
    observer = definitions["OBSERVER"]
    data = json.loads(raw("receipt.json"))
    assert data["verdict"] == "PASS" and not data["dirty"]
    assert data["source_sha256"] == definitions["BASELINE"]["sources"]()
    assert len(data["source_sha256"]) == manifest["source_pins"]
    for name, digest in data["source_sha256"].items():
        assert sha(git("show", data["head"] + ":" + name)) == digest, name
    for step in data["steps"]:
        assert step["exit"] == 0 and not step["timed_out"]
        assert sha(raw("logs/" + step["log"] + ".gz")) == step["log_sha256"]
    for name in definitions["BASELINE"]["PROFILES"]:
        step = next(s for s in data["steps"] if s["name"] == "build-" + name)
        assert sha(raw("elf/" + name + ".elf.gz")) == step["elf_sha256"]
    for name, digest in data["image_sha256"].items():
        assert sha(raw("image/" + name + ".gz")) == digest
    old_efi = gzip.decompress((ROOT / "kernel/logs/solo-integration/sec01-kernel-memory/image/EFI/BOOT/BOOTX64.EFI.gz").read_bytes())
    metadata = definitions["pe_metadata_changes"](old_efi, raw("image/EFI/BOOT/BOOTX64.EFI.gz"))
    assert metadata == manifest["efi_metadata_only"] == json.loads(raw("checks/image-buildmetadata.json"))
    assert len(data["native"]) == 3
    positive = []
    for cycle in data["native"]:
        serial = raw("tcg-" + str(cycle["cycle"]) + "/serial.log.gz")
        assert sha(serial) == cycle["serial_sha256"] and cycle["verdict"] == "PASS"
        positive.append(observer["validate_positive"](serial.decode(errors="replace")))
    assert positive == manifest["positive"]
    observation = json.loads(raw("observed/receipt.json"))
    assert observation["verdict"] == "PASS" and observation["positive"] == positive
    assert observation["campaign_sha256"] == sha(raw("receipt.json"))
    script = "tools/verify-local-ioport.py"
    assert sha((ROOT / script).read_bytes()) == sha(git("show", observation["head"] + ":" + script)) == observation["observer_sha256"]
    before = json.loads(raw("native-before/receipt.json.gz"))
    assert before["verdict"] == "EXPECTED_FAILURE_OBSERVED" and before["build"]["exit"] == 0
    assert observation["before_sha256"] == sha(raw("native-before/receipt.json.gz"))
    snapshot = raw("native-before/witness-syscall.rs.gz")
    assert sha(snapshot) == before["source_sha256"]["kernel/src/syscall/mod.rs"]
    assert set(before["source_sha256"]) == set(data["source_sha256"])
    assert [n for n, h in before["source_sha256"].items() if data["source_sha256"][n] != h] == ["kernel/src/syscall/mod.rs"]
    original = git("show", before["prior_head"] + ":kernel/src/syscall/mod.rs").decode()
    assert observer["recompute"](snapshot.decode()) == observer["recompute"](original)
    assert sha(observer["recompute"](original).encode()) == before["recompute_sha256"]
    assert sha(raw("native-before/witness.elf.gz")) == before["elf_sha256"]
    assert sha(raw("native-before/kernel.bin.gz")) == before["image_sha256"]["EFI/veridian/kernel.bin"]
    assert sha(raw("native-before/build.log.gz")) == before["build"]["log_sha256"]
    serial = raw("native-before/serial.log.gz")
    assert sha(serial) == before["serial_sha256"]
    observer["validate_before"](serial.decode(errors="replace"))
    failed = json.loads(raw("cache-failure/receipt.json"))
    assert failed["verdict"] == "FAIL" and failed["source_sha256"] == data["source_sha256"]
    bad = next(s for s in failed["steps"] if s["name"] == "build-component-lifecycle")
    good = next(s for s in data["steps"] if s["name"] == "build-component-lifecycle")
    assert bad["elf_sha256"] == before["elf_sha256"] != good["elf_sha256"]
    assert failed["image_sha256"] == before["image_sha256"]
    for step in failed["steps"]:
        assert sha(raw("cache-failure/logs/" + step["log"] + ".gz")) == step["log_sha256"]
    serial = raw("cache-failure/serial.log.gz")
    assert len(failed["native"]) == 1 and sha(serial) == failed["native"][0]["serial_sha256"]
    observer["validate_before"](serial.decode(errors="replace"))
    report = dict(head=git("rev-parse", "HEAD").decode().strip(), verdict="PASS",
                  artifacts=len(manifest["artifacts"]), source_pins=manifest["source_pins"],
                  native_cycles=3, native_expected_failures=1, scope=manifest["scope"])
    path = Path("/workspace/scratch/sec01-local-ioport/delivery-receipt.json")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(report, indent=2) + "\n")
    print("SEC-01 local IOPB delivery", report["head"], "PASS;", report["artifacts"], "artifacts")


if __name__ == "__main__":
    main()
