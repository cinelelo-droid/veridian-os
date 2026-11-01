#!/usr/bin/env python3
"""Retain private-target, real Cargo and image-input provenance evidence."""
import gzip
import hashlib
import json
from pathlib import Path
from runpy import run_path
import subprocess

ROOT = Path(__file__).resolve().parents[4]
OUT = Path(__file__).resolve().parent
SCRATCH = Path("/workspace/scratch/val01-build-provenance")
RUN = SCRATCH / "campaign"
BASE = "9b796a25d43b0c065a85bf4a9817cf1dbc65ffe0"
BASELINE = run_path(str(ROOT / "tools/check-integration-baseline.py"))
BUILD = BASELINE["build_inputs"]
LOCAL_IO = run_path(str(ROOT / "tools/verify-local-ioport.py"))


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def read(path):
    return json.loads(path.read_text())


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


def verify_probe(data, blob):
    assert data["verdict"] == "PASS" and len(data["cold"]) == 2
    assert data["cold"][0]["build_cache"]["directory"] != data["cold"][1]["build_cache"]["directory"]
    for command in data["commands"]:
        assert command["exit"] == 0 and sha(blob(command["log"])) == command["log_sha256"]
    for label, case in zip(["a", "b"], data["cold"]):
        cache = case["build_cache"]
        BUILD.verify_owner(cache, blob("cold-" + label + "/build-target.json"))
        assert cache["source_sha256"] == BUILD.source_digest(case["source_sha256"])
        for name, digest in case["source_sha256"].items():
            assert sha(blob("inputs/" + label + "/" + name)) == digest
        provenance = case["provenance"]
        log = blob(case["log"])
        assert sha(log) == case["log_sha256"]
        assert BUILD.primary_artifact(log.decode(), cache, provenance["spec"]) == provenance["cargo"]
        assert sha(blob("cold-" + label + "/" + provenance["snapshot"])) == provenance["sha256"]
        assert provenance["source_sha256"] == cache["source_sha256"] and case["stdout"] == label.upper()
    legacy = data["legacy"]
    assert legacy[0]["stdout"] == "A"
    assert data["legacy_wrong_binary_observed"] == (legacy[1]["stdout"] != "B")
    if data["legacy_wrong_binary_observed"]:
        assert legacy[1]["stdout"] == "A" and legacy[1]["fresh"] is True
        assert legacy[0]["sha256"] == legacy[1]["sha256"]
    case = data["cold"][1]
    for log, cache, diagnostic in [
        (blob("warm-b.log"), case["build_cache"], "reused from cache"),
        (blob(case["log"]), data["cold"][0]["build_cache"], "another checkout")]:
        try:
            BUILD.primary_artifact(log.decode(), cache, case["provenance"]["spec"])
        except ValueError as error:
            assert diagnostic in str(error)
        else:
            raise AssertionError("negative Cargo artifact was accepted")


def main():
    data = read(RUN / "receipt.json")
    assert data["verdict"] == "PASS" and not data["dirty"]
    assert data["source_sha256"] == BASELINE["sources"]()
    for name, digest in data["source_sha256"].items():
        assert sha(git("show", data["head"] + ":" + name)) == digest, name
    assert git("diff", "--name-only", BASE, data["head"]).decode().splitlines() == [
        "tools/baseline_build.py", "tools/check-integration-baseline.py",
        "tools/tests/probe_build_isolation.py", "tools/tests/test_integration_baseline.py"]
    assert not git("diff", "--name-only", BASE, "--", "kernel/src", "bootloader", "shared", "init", "crates", "libveridian", "Cargo.toml", "Cargo.lock", "kernel/linker.ld")
    BUILD.verify_image(RUN, data, BASELINE["build_plan"]())
    assert len([s for s in data["steps"] if "build_provenance" in s]) == 8
    host = next(s["test_results"] for s in data["steps"] if s["name"] == "host")
    assert host == [dict(passed=981, failed=0, ignored=19), dict(passed=0, failed=0, ignored=1), dict(passed=19, failed=0, ignored=0)]
    assert "Ran 27 tests" in (RUN / "baseline-verifier.log").read_text()
    artifacts = {}

    def keep(source, name, compress=False):
        raw = source.read_bytes()
        stored = gzip.compress(raw, compresslevel=9, mtime=0) if compress else raw
        target = OUT / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(stored)
        artifacts[str(target.relative_to(ROOT))] = dict(bytes=len(stored), sha256=sha(stored), gzip=compress, source_bytes=len(raw), source_sha256=sha(raw))

    keep(RUN / "receipt.json", "receipt.json")
    keep(RUN / "build-target.json", "build-target.json")
    for step in data["steps"]:
        assert step["exit"] == 0 and not step["timed_out"]
        assert sha((RUN / step["log"]).read_bytes()) == step["log_sha256"]
        keep(RUN / step["log"], "logs/" + step["log"] + ".gz", True)
        if "build_provenance" in step:
            name = step["build_provenance"]["snapshot"]
            keep(RUN / name, name + ".gz", True)
    for name, digest in data["image_sha256"].items():
        assert sha((RUN / "esp" / name).read_bytes()) == digest
        keep(RUN / "esp" / name, "image/" + name + ".gz", True)
    assert len(data["native"]) == 3
    positive = []
    for cycle in data["native"]:
        folder = RUN / ("tcg-" + str(cycle["cycle"]))
        raw = (folder / "serial.log").read_bytes()
        assert sha(raw) == cycle["serial_sha256"] and cycle["verdict"] == "PASS"
        positive.append(LOCAL_IO["validate_positive"](raw.decode(errors="replace")))
        for name in ["serial.log", "qemu.log"]:
            keep(folder / name, folder.name + "/" + name + ".gz", True)
    probe_dir = RUN / "build-isolation-probe"
    probe = read(probe_dir / "receipt.json")
    verify_probe(probe, lambda name: (probe_dir / name).read_bytes())
    assert probe["observer_sha256"] == data["source_sha256"]["tools/tests/probe_build_isolation.py"]
    assert probe["helper_sha256"] == data["source_sha256"]["tools/baseline_build.py"]
    keep(probe_dir / "receipt.json", "probe/receipt.json")
    for command in probe["commands"]:
        keep(probe_dir / command["log"], "probe/" + command["log"] + ".gz", True)
    for label, case in zip(["a", "b"], probe["cold"]):
        for name in [case["provenance"]["snapshot"], "build-target.json"]:
            keep(probe_dir / ("cold-" + label) / name, "probe/cold-" + label + "/" + name + ".gz", True)
        for name in case["source_sha256"]:
            keep(probe_dir / "inputs" / label / name, "probe/inputs/" + label + "/" + name)
    before = read(SCRATCH / "before.json")
    assert before["head"] == BASE and before["exit"] == 1
    assert sha(git("show", BASE + ":tools/check-integration-baseline.py")) == before["source_sha256"]
    assert sha((SCRATCH / "before-witness.py").read_bytes()) == before["witness_sha256"]
    assert "VAL-01: campaign directly consumes a pre-existing foreign build cache" in (SCRATCH / "before.log").read_text()
    for name in ["before.json", "before-witness.py", "existing-work.json", "parent-cache.json", "refusals.json"]:
        keep(SCRATCH / name, "checks/" + name)
    for name in ["before.log", "targeted.log"]:
        keep(SCRATCH / name, "checks/" + name + ".gz", True)
    parent = read(SCRATCH / "parent-cache.json")
    after = sha(Path(parent["path"]).read_bytes())
    assert after == parent["sha256"]
    preserved = SCRATCH / "parent-cache-preserved.json"
    preserved.write_text(json.dumps(dict(before=parent, observed_after_sha256=after, unchanged=True), indent=2) + "\n")
    keep(preserved, "checks/parent-cache-preserved.json")
    refusals = read(SCRATCH / "refusals.json")
    assert refusals["verdict"] == "PASS" and len(refusals["cases"]) == 2
    for case in refusals["cases"]:
        directory = Path(case["receipt"]).parent
        refusal = read(directory / "receipt.json")
        assert refusal["head"] == data["head"] and refusal["source_sha256"] == data["source_sha256"]
        assert case["exit"] == 1 and refusal["verdict"] == "FAIL" and not refusal["native"]
        assert not (directory / "esp").exists() and case["diagnostic"] in refusal["error"]
        assert case["diagnostic"] in (SCRATCH / case["log"]).read_text()
        keep(directory / "receipt.json", "refusals/" + case["case"] + "/receipt.json.gz", True)
        keep(SCRATCH / case["log"], "refusals/" + case["case"] + "/output.log.gz", True)
    prior = read(ROOT / "kernel/logs/solo-integration/sec01-local-ioport/receipt.json")
    old_elfs = {s["name"]: s["elf_sha256"] for s in prior["steps"] if "elf_sha256" in s}
    assert all(old_elfs[s["name"]] == s["elf_sha256"] for s in data["steps"] if "elf_sha256" in s)
    def ignored(text):
        return sorted(line for line in text.splitlines() if line.endswith(": test"))
    old_ignored = gzip.decompress((ROOT / "kernel/logs/solo-integration/sec01-local-ioport/logs/ignored-inventory.log.gz").read_bytes()).decode()
    assert ignored(old_ignored) == ignored((RUN / "ignored-inventory.log").read_text())
    patch = SCRATCH / "correction.diff"
    patch.write_bytes(git("diff", BASE, "--", *["tools/check-integration-baseline.py", "tools/baseline_build.py", "tools/tests/test_integration_baseline.py", "tools/tests/probe_build_isolation.py"]))
    keep(patch, "checks/correction.diff.gz", True)
    manifest = dict(verdict="PASS", task="VAL-01 build provenance", starting_base=BASE,
        tested_head=data["head"], source_pins=len(data["source_sha256"]), host=host,
        unit_tests=27, primary_binaries=8, native_cycles=3, positive=positive,
        component_host=next(s["test_results"] for s in data["steps"] if s["name"] == "component-host"),
        kernel_elfs_identical_to_prior=True, cli_refusals=2,
        scope="Private per-campaign targets and Cargo primary-binary provenance; declared inputs, verified snapshots and image bindings. Trusted Cargo/compiler; no hermetic or cryptographic build attestation. Integration pending.",
        collector_sha256=sha(Path(__file__).read_bytes()), artifacts=artifacts)
    (OUT / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print("VAL-01 build provenance evidence PASS:", len(artifacts), "artifacts")


if __name__ == "__main__":
    main()
