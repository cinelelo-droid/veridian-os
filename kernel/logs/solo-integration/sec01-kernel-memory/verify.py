#!/usr/bin/env python3
"""Verify retained source, images and observations at a clean delivery HEAD."""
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
        raw = gzip.decompress(stored) if pin["gzip"] else stored
        assert len(raw) == pin["source_bytes"] and sha(raw) == pin["source_sha256"], name

    def raw(name):
        path = OUT / name
        pin = manifest["artifacts"][str(path.relative_to(ROOT))]
        stored = path.read_bytes()
        return gzip.decompress(stored) if pin["gzip"] else stored

    definitions = run_path(str(OUT / "collect.py"))
    baseline, probes = definitions["BASELINE"], definitions["PROBES"]
    data = json.loads(raw("receipt.json"))
    assert data["verdict"] == "PASS" and not data["dirty"]
    assert data["source_sha256"] == baseline["sources"]()
    assert len(data["source_sha256"]) == manifest["source_pins"]
    for name, digest in data["source_sha256"].items():
        assert sha(git("show", data["head"] + ":" + name)) == digest, name
    for step in data["steps"]:
        assert step["exit"] == 0 and not step["timed_out"]
        assert sha(raw("logs/" + step["log"] + ".gz")) == step["log_sha256"]
    for name, digest in data["image_sha256"].items():
        assert sha(raw("image/" + name + ".gz")) == digest
    for name, span in manifest["linked_memory_spans"].items():
        elf = raw("elf/" + name + ".elf.gz")
        step = next(s for s in data["steps"] if s["name"] == "build-" + name)
        assert sha(elf) == step["elf_sha256"]
        assert definitions["elf_extent"](elf) == span
    assert len(data["native"]) == 3
    positive = []
    for cycle in data["native"]:
        serial = raw("tcg-" + str(cycle["cycle"]) + "/serial.log.gz")
        assert sha(serial) == cycle["serial_sha256"] and cycle["verdict"] == "PASS"
        case = probes["validate_owned_serial"](serial.decode(errors="replace"))
        assert case["relocated"] and case["metrics"] == cycle["metrics"]
        positive.append(case)
    assert positive == manifest["positive"]
    for folder, script in [("memory-probes", "run-kernel-memory-probes.py"), ("file-refusals", "run-boot-file-refusals.py")]:
        refusal = json.loads(raw(folder + "/receipt.json"))
        assert refusal["verdict"] == "PASS" and refusal["image_head"] == data["head"]
        assert refusal["campaign_sha256"] == sha(raw("receipt.json"))
        assert sha((ROOT / "tools" / script).read_bytes()) == refusal["observer_sha256"]
        assert sha(git("show", refusal["head"] + ":tools/" + script)) == refusal["observer_sha256"]
        assert len(refusal["cases"]) == (1 if folder == "memory-probes" else 2)
        if folder == "memory-probes":
            assert refusal["positive"] == positive
        for case in refusal["cases"]:
            serial = raw(folder + "/" + case["case"] + "/serial.log.gz")
            assert sha(serial) == case["serial_sha256"] and case["verdict"] == "PASS"
            text = serial.decode(errors="replace")
            assert "[KERN]" not in text and not case["kernel_started"]
            if folder == "memory-probes":
                assert not case["copied"] and case["ram_mib"] == 96
                assert "[BOOT] Kernel placed" not in text and probes["DIAGNOSTIC"] in text
                assert "Unavailable" in text and "Kernel claim Preferred" in text and "Kernel claim Below" in text
            else:
                diagnostic = "[BOOT] Failed to load kernel file" if case["case"] == "kernel" else "[BOOT] Optional boot image rejected"
                assert diagnostic in text and "TooLarge" in text
    before = json.loads(raw("checks/before.json"))
    assert before["exit"] == 101 and "0 passed; 1 failed;" in raw("checks/before.log.gz").decode()
    assert sha(git("show", before["head"] + ":bootloader/src/main.rs")) == before["source_sha256"]
    assert sha(raw("checks/before-witness.rs")) == before["witness_sha256"]
    oversized = json.loads(raw("checks/oversized.json"))
    assert oversized["exit"] != 0 and "kernel exceeds owned 64 MiB boot window" in raw("checks/oversized.log.gz").decode()
    assert sha((ROOT / "kernel/linker.ld").read_bytes()) == oversized["linker_sha256"]
    assert sha(raw("checks/oversized.rs")) == oversized["fixture_sha256"]
    report = dict(head=git("rev-parse", "HEAD").decode().strip(), verdict="PASS",
                  artifacts=len(manifest["artifacts"]), source_pins=manifest["source_pins"],
                  native_cycles=3, native_refusals=3, scope=manifest["scope"])
    target = Path("/workspace/scratch/sec01-kernel-ownership/delivery-receipt.json")
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(json.dumps(report, indent=2) + "\n")
    print("SEC-01 kernel ownership delivery", report["head"], "PASS;", report["artifacts"], "artifacts")


if __name__ == "__main__":
    main()
