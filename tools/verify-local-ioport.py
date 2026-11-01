#!/usr/bin/env python3
"""Verify source-bound local IOPB observations; no remote-CPU or Ring 3 claim."""
import argparse
import hashlib
import json
from pathlib import Path
import re
from runpy import run_path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
BASELINE = run_path(str(ROOT / "tools/check-integration-baseline.py"))
OWNERSHIP = run_path(str(ROOT / "tools/run-kernel-memory-probes.py"))
GRANTED = "[FGC2] local active TSS grant confirmed: 65536 ports; sentinel valid"
COMMITTED = re.compile(r"^\[FGC2\] local revoke committed: PASS denied=65536 switches_before=(\d+) switches_after=(\d+)\s*$", re.M)


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def recompute(source):
    start = source.index("fn recompute_ioport_ranges() {")
    begin = source.index("{", start)
    depth, end = 1, begin + 1
    while depth:
        if source[end] == "{":
            depth += 1
        elif source[end] == "}":
            depth -= 1
        end += 1
    return source[start:end]


def validate_positive(text):
    result = OWNERSHIP["validate_owned_serial"](text)
    assert GRANTED in text
    committed = COMMITTED.search(text)
    assert committed and text.index(GRANTED) < committed.start()
    assert committed[1] == committed[2], "test must not rely on a context switch"
    assert committed.end() < text.index("[T8b] IoPort revocation recompute: PASS")
    assert text.index("[T8b] IoPort revocation recompute: PASS") < text.index("[A3] process exit: PASS")
    return dict(switches_before=int(committed[1]), switches_after=int(committed[2]), ownership=result)


def validate_before(text):
    assert GRANTED in text and "KERNEL PANIC" in text
    assert text.index(GRANTED) < text.index("KERNEL PANIC")
    assert "kernel/src/arch/x86_64/tss.rs:" in text
    assert "left: 0" in text and "right: 255" in text
    assert not COMMITTED.search(text) and "[A3] process exit: PASS" not in text


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--campaign", type=Path, required=True)
    p.add_argument("--before", type=Path, required=True)
    p.add_argument("--output", type=Path, required=True)
    a = p.parse_args()
    out = a.output.resolve()
    if out.is_relative_to(ROOT):
        p.error("output must be outside the checkout")
    assert not subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT)
    normal = json.loads((a.campaign / "receipt.json").read_text())
    assert normal["verdict"] == "PASS" and not normal["dirty"] and len(normal["native"]) == 3
    assert normal["source_sha256"] == BASELINE["sources"]()
    positive = []
    for cycle in normal["native"]:
        raw = (a.campaign / ("tcg-" + str(cycle["cycle"])) / "serial.log").read_bytes()
        assert sha(raw) == cycle["serial_sha256"] and cycle["verdict"] == "PASS"
        positive.append(validate_positive(raw.decode(errors="replace")))
    before = json.loads((a.before / "receipt.json").read_text())
    assert before["verdict"] == "EXPECTED_FAILURE_OBSERVED" and before["build"]["exit"] == 0
    subprocess.run(["git", "merge-base", "--is-ancestor", before["source_head"], normal["head"]], cwd=ROOT, check=True)
    built = next(step for step in normal["steps"] if step["name"] == "build-component-lifecycle")
    assert built["elf_sha256"] != before["elf_sha256"], "old witness ELF reused by build cache"
    prior = subprocess.check_output(["git", "show", before["prior_head"] + ":kernel/src/syscall/mod.rs"], cwd=ROOT, text=True)
    witness_raw = (a.before / "witness-syscall.rs").read_bytes()
    assert sha(witness_raw) == before["source_sha256"]["kernel/src/syscall/mod.rs"]
    assert set(before["source_sha256"]) == set(normal["source_sha256"])
    changed = [name for name, digest in before["source_sha256"].items()
               if normal["source_sha256"][name] != digest]
    assert changed == ["kernel/src/syscall/mod.rs"]
    witness = witness_raw.decode()
    assert recompute(prior) == recompute(witness)
    assert sha(recompute(prior).encode()) == before["recompute_sha256"]
    assert "refresh_current_io_ports" not in recompute(witness)
    raw = (a.before / "serial.log").read_bytes()
    assert sha(raw) == before["serial_sha256"]
    validate_before(raw.decode(errors="replace"))
    out.mkdir(parents=True, exist_ok=False)
    report = dict(verdict="PASS", head=subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
                  image_head=normal["head"], observer_sha256=sha(Path(__file__).read_bytes()),
                  campaign_sha256=sha((a.campaign / "receipt.json").read_bytes()),
                  before_sha256=sha((a.before / "receipt.json").read_bytes()), positive=positive,
                  scope="Local active TSS memory and descriptor identity; seeded grant, real cap revoke, no yield. No Ring 3 IN/OUT, remote CPU disarm, concurrency or global F-GC-2 closure.")
    (out / "receipt.json").write_text(json.dumps(report, indent=2) + "\n")
    print("PASS native old-bitmap failure and 3 local IOPB commits without a context switch")


if __name__ == "__main__":
    main()
