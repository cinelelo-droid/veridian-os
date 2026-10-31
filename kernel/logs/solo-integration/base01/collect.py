#!/usr/bin/env python3
"""Retain the BASE-01 campaign without promoting its scope to OS acceptance."""
import difflib
import gzip
import hashlib
import importlib.util
import json
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[4]
OUT = Path(__file__).resolve().parent
RUN = Path("/workspace/scratch/base01-campaign-native")
BUILD = Path("/workspace/scratch/base01-campaign-final")
FAILED = Path("/workspace/scratch/base01-campaign")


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
    assert not git("diff", data["comparison"]["refs"]["solo-integration"], "--", "kernel/src", "shared", "bootloader", "init", "crates", "libveridian")
    assert len(data["native"]) == 3 and all(c["verdict"] == "PASS" and c["smp"] == 1 and c["backend"] == "TCG" for c in data["native"])
    gates = read(BUILD / "receipt.json")
    assert data["gates_dependency"]["head"] == gates["head"]
    assert data["gates_dependency"]["receipt_sha256"] == sha((BUILD / "receipt.json").read_bytes())
    assert data["gates_dependency"]["unchanged_gate_definitions"]
    assert gates["verdict"] == "FAIL" and gates["native"][0]["exit"] == 1
    assert "Block node is read-only" in (BUILD / "tcg-1/qemu.log").read_text()
    for name, digest in gates["source_sha256"].items():
        assert sha(git("show", gates["head"] + ":" + name)) == digest
        if name != "tools/check-integration-baseline.py":
            assert digest == data["source_sha256"][name], name
    assert gates["image_sha256"] == data["image_sha256"]
    builds = [s for s in gates["steps"] if s["name"].startswith("build-")]
    assert len(builds) == 8 and all(s["exit"] == 0 for s in data["steps"] + gates["steps"])
    for step in data["steps"]:
        assert sha((RUN / step["log"]).read_bytes()) == step["log_sha256"]
    for name in baseline.PROFILES:
        step = next(s for s in builds if s["name"] == "build-" + name)
        assert sha((BUILD / "elf" / (name + ".elf")).read_bytes()) == step["elf_sha256"]
    for name, digest in data["image_sha256"].items():
        assert sha((RUN / "esp" / name).read_bytes()) == digest
    for cycle in data["native"]:
        raw = (RUN / ("tcg-" + str(cycle["cycle"])) / "serial.log").read_bytes()
        assert sha(raw) == cycle["serial_sha256"]
        assert baseline.validate_serial(raw.decode(errors="replace")) == cycle["metrics"]
    failed = read(FAILED / "receipt.json")
    assert failed["verdict"] == "FAIL" and failed["steps"][-1]["name"] == "verifier-r02b-ilc"
    assert "Permission denied" in (FAILED / "verifier-r02b-ilc.log").read_text()
    assert "pass=10 fail=5" in (FAILED / "verifier-r02b-ilc.log").read_text()
    preboot = Path("/workspace/scratch/base01-campaign-corrected")
    preboot_data = read(preboot / "receipt.json")
    assert preboot_data["verdict"] == "FAIL" and preboot_data["native"][0]["exit"] == 1
    assert "Block node is read-only" in (preboot / "tcg-1/qemu.log").read_text()
    assert preboot_data["image_sha256"] == data["image_sha256"]
    abi = read(FAILED / "abi-comparison.json")
    for line, receipt in abi["sources"].items():
        raw = git("show", receipt["commit"] + ":" + receipt["path"])
        assert receipt["commit"] == data["comparison"]["refs"][line] and sha(raw) == receipt["sha256"]
        actual = {n: int(v) for n, v in re.findall(r"^pub const (SYS_(?!ERR)[A-Z0-9_]+): u64 = (\d+);", raw.decode(), re.MULTILINE)}
        assert actual == receipt["literal_decimal_definitions"]
    native_map = abi["sources"]["integration/native-alpha"]["literal_decimal_definitions"]
    wave_map = abi["sources"]["wave1-integration"]["literal_decimal_definitions"]
    conflicts = []
    for number in sorted(set(native_map.values()) & set(wave_map.values())):
        left = [n for n, v in native_map.items() if v == number and "_RESERVED_" not in n]
        right = [n for n, v in wave_map.items() if v == number and "_RESERVED_" not in n]
        if left and right and left != right:
            conflicts.append(dict(number=number, native_alpha=left, wave1=right))
    assert conflicts == abi["active_literal_number_conflicts"]
    assert [c["number"] for c in abi["active_literal_number_conflicts"]] == list(range(70, 78))
    files = {}

    def keep(source, name, compress=False):
        raw = source.read_bytes()
        stored = gzip.compress(raw, compresslevel=9, mtime=0) if compress else raw
        p = OUT / name
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(stored)
        files[str(p.relative_to(ROOT))] = dict(bytes=len(stored), sha256=sha(stored),
            gzip=compress, source_bytes=len(raw), source_sha256=sha(raw))

    keep(RUN / "receipt.json", "receipt.json")
    for step in data["steps"]:
        keep(RUN / step["log"], "logs/" + step["log"] + ".gz", True)
    for name in baseline.PROFILES:
        keep(BUILD / "elf" / (name + ".elf"), "elf/" + name + ".elf.gz", True)
    for name in data["image_sha256"]:
        keep(RUN / "esp" / name, "image/" + name + ".gz", True)
    for cycle in data["native"]:
        for name in ["serial.log", "qemu.log"]:
            keep(RUN / ("tcg-" + str(cycle["cycle"])) / name, "tcg-" + str(cycle["cycle"]) + "/" + name + ".gz", True)
    for name in ["receipt.json", "finding.json", "test-verify-r02b-ilc-original.sh", "abi-comparison.json"]:
        keep(FAILED / name, "initial/" + name)
    for step in failed["steps"]:
        raw = (FAILED / step["log"]).read_bytes()
        assert sha(raw) == step["log_sha256"]
        keep(FAILED / step["log"], "initial/" + step["log"] + ".gz", True)
    for name in ["receipt.json", "finding.json"]:
        keep(preboot / name, "preboot/" + name)
    for name in ["serial.log", "qemu.log"]:
        keep(preboot / "tcg-1" / name, "preboot/" + name + ".gz", True)
    for step in preboot_data["steps"]:
        raw = (preboot / step["log"]).read_bytes()
        assert sha(raw) == step["log_sha256"]
        keep(preboot / step["log"], "preboot/" + step["log"] + ".gz", True)
    keep(BUILD / "receipt.json", "gates/receipt.json")
    for step in gates["steps"]:
        assert sha((BUILD / step["log"]).read_bytes()) == step["log_sha256"]
        keep(BUILD / step["log"], "gates/" + step["log"] + ".gz", True)
    for name in ["serial.log", "qemu.log"]:
        keep(BUILD / "tcg-1" / name, "gates/failed-launch-" + name + ".gz", True)
    refusals = Path("/workspace/scratch/base01-reuse-refusals.json")
    for refusal in read(refusals):
        rejected = read(Path(refusal["receipt"]))
        assert refusal["exit"] != 0 and not rejected["native"] and refusal["expected_error"] in rejected["error"]
        for field in ["receipt", "input", "log"]:
            keep(Path(refusal[field]), "reuse-refusals/" + refusal["name"] + "-" + field + ".gz", True)
    keep(refusals, "reuse-refusals/results.json")
    for name in ["rw", "ro-virtio"]:
        for file in ["command.json", "qemu.log"]:
            keep(Path("/workspace/scratch/base01-qemu-preflight") / name / file, "preflight/" + name + "/" + file)
    names = ["tools/check-integration-baseline.py", "tools/tests/test_integration_baseline.py", "tools/test-verify-r02b-ilc-log.sh"]
    patch = "".join("".join(difflib.unified_diff(git("show", failed["head"] + ":" + name).decode().splitlines(keepends=True), (ROOT / name).read_text().splitlines(keepends=True), fromfile="initial/" + name, tofile="corrected/" + name)) for name in names)
    temp = RUN / "correction.diff"
    temp.write_text(patch)
    keep(temp, "initial/correction.diff.gz", True)
    summary = dict(verdict="PASS", scope=data["scope"], starting_base=data["comparison"]["refs"]["solo-integration"],
        tested_head=data["head"], gates_head=gates["head"], host=next(s["test_results"] for s in gates["steps"] if s["name"] == "host"),
        component_host=next(s["test_results"] for s in gates["steps"] if s["name"] == "component-host"),
        kernel_release_profiles=list(baseline.PROFILES), native_cycles=3, source_pins=len(data["source_sha256"]),
        active_numeric_abi_conflicts=list(range(70, 78)), backlog_status="BASE-01 scoped execution evidenced; cross-line integration and RUN-01/SEC-01 remain open.",
        collector_sha256=sha(Path(__file__).read_bytes()), artifacts=files)
    (OUT / "manifest.json").write_text(json.dumps(summary, indent=2) + "\n")
    print("BASE-01 evidence PASS:", len(files), "artifacts")


if __name__ == "__main__":
    main()
