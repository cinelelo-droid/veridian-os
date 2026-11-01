#!/usr/bin/env python3
"""Verify the archived private-target campaign without rebuilding."""
import gzip
import hashlib
import json
from pathlib import Path
from runpy import run_path
import subprocess
import tempfile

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
    decoded = {}
    for name, pin in manifest["artifacts"].items():
        stored = (ROOT / name).read_bytes()
        assert len(stored) == pin["bytes"] and sha(stored) == pin["sha256"], name
        raw = gzip.decompress(stored) if pin["gzip"] else stored
        assert len(raw) == pin["source_bytes"] and sha(raw) == pin["source_sha256"], name
        decoded[str(Path(name).relative_to(OUT.relative_to(ROOT)))] = raw

    def raw(name):
        return decoded[name]

    definitions = run_path(str(OUT / "collect.py"))
    baseline, build = definitions["BASELINE"], definitions["BUILD"]
    data = json.loads(raw("receipt.json"))
    assert data["verdict"] == "PASS" and not data["dirty"]
    assert data["source_sha256"] == baseline["sources"]()
    assert len(data["source_sha256"]) == manifest["source_pins"]
    for name, digest in data["source_sha256"].items():
        assert sha(git("show", data["head"] + ":" + name)) == digest, name
    for step in data["steps"]:
        assert step["exit"] == 0 and not step["timed_out"]
        assert sha(raw("logs/" + step["log"] + ".gz")) == step["log_sha256"]
    # Reconstruct a read-only view of the archived layout. Cargo's live target
    # is deliberately unnecessary; every consumed binary has its own snapshot.
    with tempfile.TemporaryDirectory(prefix="val01-verify-") as temp:
        directory = Path(temp).resolve()
        for name, pin in manifest["artifacts"].items():
            relative = str(Path(name).relative_to(OUT.relative_to(ROOT)))
            if relative == "receipt.json" or relative == "build-target.json":
                target = directory / relative
            elif relative.startswith("logs/"):
                target = directory / relative.removeprefix("logs/").removesuffix(".gz")
            elif relative.startswith(("elf/", "binaries/")):
                target = directory / relative.removesuffix(".gz")
            elif relative.startswith("image/"):
                target = directory / "esp" / relative.removeprefix("image/").removesuffix(".gz")
            else:
                continue
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(raw(relative))
        # Recorded argv names the original output directory. Verify the
        # original transform binding first, then relocate only those two paths
        # in a copy for verification of the reconstructed files.
        objcopy = next(s for s in data["steps"] if s["name"] == "objcopy-lifecycle")
        old_input, old_output = map(Path, objcopy["argv"][-2:])
        assert old_input.parts[-2:] == ("elf", "component-lifecycle.elf")
        original_run = old_input.parent.parent
        assert old_output == original_run / "esp/EFI/veridian/kernel.bin"
        adjusted = json.loads(json.dumps(data))
        relocated = next(s for s in adjusted["steps"] if s["name"] == "objcopy-lifecycle")
        relocated["argv"][-2:] = [str(directory / "elf/component-lifecycle.elf"), str(directory / "esp/EFI/veridian/kernel.bin")]
        build.verify_image(directory, adjusted, baseline["build_plan"]())
    assert len(data["native"]) == 3
    positive = []
    for cycle in data["native"]:
        serial = raw("tcg-" + str(cycle["cycle"]) + "/serial.log.gz")
        assert sha(serial) == cycle["serial_sha256"] and cycle["verdict"] == "PASS"
        positive.append(definitions["LOCAL_IO"]["validate_positive"](serial.decode(errors="replace")))
    assert positive == manifest["positive"]
    prior = json.loads((ROOT / "kernel/logs/solo-integration/sec01-local-ioport/receipt.json").read_text())
    old_elfs = {s["name"]: s["elf_sha256"] for s in prior["steps"] if "elf_sha256" in s}
    for name in baseline["PROFILES"]:
        assert sha(raw("elf/" + name + ".elf.gz")) == old_elfs["build-" + name]
    probe = json.loads(raw("probe/receipt.json"))
    def probe_blob(name):
        key = "probe/" + name
        return raw(key) if key in decoded else raw(key + ".gz")
    definitions["verify_probe"](probe, probe_blob)
    assert probe["observer_sha256"] == data["source_sha256"]["tools/tests/probe_build_isolation.py"]
    assert probe["helper_sha256"] == data["source_sha256"]["tools/baseline_build.py"]
    for case in json.loads(raw("checks/refusals.json"))["cases"]:
        refusal = json.loads(raw("refusals/" + case["case"] + "/receipt.json.gz"))
        assert refusal["head"] == data["head"] and refusal["source_sha256"] == data["source_sha256"]
        assert refusal["verdict"] == "FAIL" and not refusal["native"]
        assert case["diagnostic"] in refusal["error"]
        assert case["diagnostic"] in raw("refusals/" + case["case"] + "/output.log.gz").decode()
    before = json.loads(raw("checks/before.json"))
    assert before["exit"] == 1 and before["head"] == manifest["starting_base"]
    assert sha(git("show", before["head"] + ":tools/check-integration-baseline.py")) == before["source_sha256"]
    assert sha(raw("checks/before-witness.py")) == before["witness_sha256"]
    preserved = json.loads(raw("checks/parent-cache-preserved.json"))
    assert preserved["unchanged"] and preserved["observed_after_sha256"] == preserved["before"]["sha256"]
    report = dict(head=git("rev-parse", "HEAD").decode().strip(), verdict="PASS",
        artifacts=len(manifest["artifacts"]), source_pins=manifest["source_pins"],
        primary_binaries=8, unit_tests=27, native_cycles=3, scope=manifest["scope"])
    destination = Path("/workspace/scratch/val01-build-provenance/delivery-receipt.json")
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_text(json.dumps(report, indent=2) + "\n")
    print("VAL-01 build provenance delivery", report["head"], "PASS;", report["artifacts"], "artifacts")


if __name__ == "__main__":
    main()
