#!/usr/bin/env python3
"""Verify retained BOOT-02 Files artifacts at a clean delivery HEAD; do not rerun gates."""
import gzip
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[4]
OUT = Path(__file__).resolve().parent


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


def main():
    assert not git("status", "--porcelain"), "requires clean delivery HEAD"
    head = git("rev-parse", "HEAD").decode().strip()
    manifest = json.loads((OUT / "manifest.json").read_text())
    assert manifest["verdict"] == "PASS"
    assert sha((OUT / "collect.py").read_bytes()) == manifest["collector_sha256"]
    for name, receipt in manifest["artifacts"].items():
        raw = (ROOT / name).read_bytes()
        assert len(raw) == receipt["bytes"] and sha(raw) == receipt["sha256"], name
        decoded = gzip.decompress(raw) if receipt["gzip"] else raw
        assert len(decoded) == receipt["source_bytes"] and sha(decoded) == receipt["source_sha256"]
    spec = importlib.util.spec_from_file_location("baseline", ROOT / "tools/check-integration-baseline.py")
    baseline = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(baseline)
    data = json.loads((OUT / "receipt.json").read_text())
    assert data["source_sha256"] == baseline.sources()
    assert not data["dirty"] and data["verdict"] == "PASS"
    for name, digest in data["source_sha256"].items():
        assert sha(git("show", data["head"] + ":" + name)) == digest
    for cycle in data["native"]:
        raw = gzip.decompress((OUT / ("tcg-" + str(cycle["cycle"])) / "serial.log.gz").read_bytes())
        assert sha(raw) == cycle["serial_sha256"]
        assert baseline.validate_serial(raw.decode(errors="replace")) == cycle["metrics"]
    negative = json.loads((OUT / "refusals/receipt.json").read_text())
    assert negative["verdict"] == "PASS" and len(negative["cases"]) == 2
    observer = ROOT / "tools/run-boot-file-refusals.py"
    assert sha(observer.read_bytes()) == negative["observer_sha256"]
    assert sha(git("show", negative["head"] + ":tools/run-boot-file-refusals.py")) == negative["observer_sha256"]
    for case in negative["cases"]:
        raw = gzip.decompress((OUT / "refusals" / case["case"] / "serial.log.gz").read_bytes())
        assert sha(raw) == case["serial_sha256"] and not case["kernel_started"] and case["verdict"] == "PASS"
        text = raw.decode(errors="replace")
        diagnostic = "[BOOT] Failed to load kernel file" if case["case"] == "kernel" else "[BOOT] Optional boot image rejected"
        assert diagnostic in text and "TooLarge" in text and "[KERN]" not in text
    report = dict(head=head, verdict="PASS", artifacts=len(manifest["artifacts"]),
                  source_pins=len(data["source_sha256"]), native_cycles=len(data["native"]), native_refusals=2,
                  scope=manifest["scope"])
    Path("/workspace/scratch/boot02-file-loading/delivery-receipt.json").write_text(json.dumps(report, indent=2) + "\n")
    print("BOOT-02 Files delivery", head, "PASS;", len(manifest["artifacts"]), "artifacts")


if __name__ == "__main__":
    main()
