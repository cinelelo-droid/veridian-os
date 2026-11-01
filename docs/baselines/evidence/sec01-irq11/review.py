#!/usr/bin/env python3
"""Source checks and manual-model receipts for a documentary IRQ-11 review.

--record compiles both models in a fresh temporary directory and saves their
output. The default verifies the committed records without running a guest.
Neither mode certifies a kernel fix or concurrent hardware behavior.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[4]
OUT = Path(__file__).resolve().parent
SOLO = "2a974c4c30c524f1dbc5ecf680e3e345892cf0ce"
DEFAULT = "cb528d97a1648ce30521f2f763d418d82de4fc8b"
WAVE = "c1c46da607a1bdfb5a3d015860be15412c201089"
ALPHA = "be9d07cb693ccc5a4baa11d00f6313b115d3d305"
ORIGINAL = "kernel/logs/w25-intx-latemask-records/intx_late_mask_model.rs"
TOOLCHAIN = "nightly-2026-09-02"
ABI, DISPATCH = "kernel/src/syscall/abi.rs", "kernel/src/syscall/mod.rs"
NAMES = ["reap_dead_bound_interrupts", "drain_pending_irq_deliveries", "irq_line_still_bound", "unbind_irq_lines_for_claim"]
GUARD_LINES = [
    "[guard-gap] binding=2 acked=true masked=true",
    "[before-consult] binding=2 acked=true masked=false",
    "[drain-evicted] binding=2 acked=true masked=true",
    "[mask-before-rebind] binding=2 acked=true masked=false",
    "[without-ack] binding=2 acked=false masked=true",
    "[serialized-shape-model-only] binding=2 acked=true masked=false",
]


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


def source(commit, path):
    return git("show", commit + ":" + path)


def anchors(text, token):
    return [i for i, line in enumerate(text.splitlines(), 1) if token in line]


def assessment():
    inventory = {}
    paths = [ABI, DISPATCH, "kernel/src/cap/space.rs", "kernel/src/arch/x86_64/ioapic.rs", "kernel/src/arch/x86_64/idt.rs"]
    for label, commit in [("solo", SOLO), ("default", DEFAULT), ("wave", WAVE), ("alpha", ALPHA)]:
        members = paths if label != "wave" else paths + ["kernel/src/arch/x86_64/syscall.rs",
            "docs/tracku/AUDIT_INTX_LATEMASK.md", "docs/tracku/AUDIT_FINDINGS.md", ORIGINAL]
        inventory[label] = dict(commit=commit, kernel_tree=git("rev-parse", commit + ":kernel/src").decode().strip(), files={})
        for path in members:
            raw = source(commit, path)
            inventory[label]["files"][path] = dict(blob=git("rev-parse", commit + ":" + path).decode().strip(),
                sha256=sha(raw), bytes=len(raw))
        if label != "wave":
            absent = subprocess.run(["git", "grep", "-n", "-E", "|".join(NAMES), commit,
                "--", "kernel/src"], cwd=ROOT, capture_output=True, text=True)
            assert absent.returncode == 1 and not absent.stdout and not absent.stderr
            inventory[label]["canonical_reaper_symbols_absent"] = True
    abi = source(WAVE, ABI).decode()
    dispatch = source(WAVE, DISPATCH).decode()
    loops = anchors(dispatch, "for dead_irq in abi::reap_dead_bound_interrupts() {")
    masks = anchors(dispatch, "ioapic::mask(dead_irq)")
    guards = anchors(dispatch, "&& !abi::irq_line_still_bound(dead_irq)")
    assert len(loops) == len(masks) == len(guards) == 4
    sites = []
    for loop, guard, mask in zip(loops, guards, masks):
        assert loop < guard < mask < loop + 30
        previous = dispatch.splitlines()[:loop - 1]
        arm = next(line.strip() for line in reversed(previous) if line.strip().endswith("=> {") and "SYS_" in line)
        sites.append(dict(arm=arm, loop=loop, guard=guard, mask=mask))
    assert [site["arm"] for site in sites] == ["SYS_CNODE_REVOKE => {", "SYS_INTERRUPT_BIND => {",
        "crate::syscall::abi::SYS_INTERRUPT_MSI_BIND => {", "abi::SYS_IRQ_CONTROL => {"]
    consult = abi[abi.index("pub fn irq_line_still_bound("):]
    consult = consult[:consult.index("\n}") + 2]
    assert "let registry = BOUND_INTERRUPTS.lock();" in consult and "without_interrupts(&mut scan)" in consult
    assert anchors(abi, "ioapic::mask(entry.irq)") == [1413]
    assert anchors(abi, "ioapic::mask(bound.irq)") == [1477]
    assert "| F-IRQ-11 |" in source(WAVE, "docs/tracku/AUDIT_FINDINGS.md").decode()
    assert source(WAVE, ORIGINAL) == (OUT / "intx_late_mask_model.rs").read_bytes()
    for path in paths:
        assert source(SOLO, path) == (ROOT / path).read_bytes(), "OS source changed since documentary baseline"
    return dict(kind="source-review-and-manual-models", inventory=inventory, wave_caller_sites=sites,
        wave_drain_mask=1413, wave_claim_unbind_mask=1477,
        scope="F-IRQ-11 remains OPEN in Wave 1; canonical reaper absent in surveyed other kernel trees. Source inspection and manual models only; no kernel fix, syscall execution, native IRQ/MMIO, SMP or hardware validation.")


def record():
    data = assessment()
    env = dict(os.environ, RUSTUP_TOOLCHAIN=TOOLCHAIN)
    data["env"] = dict(RUSTUP_TOOLCHAIN=TOOLCHAIN)
    data["reviewer_sha256"] = sha(Path(__file__).read_bytes())
    data["rustc"] = subprocess.check_output(["rustc", "-Vv"], env=env, text=True)
    data["models"] = []
    with tempfile.TemporaryDirectory(prefix="sec01-irq11-model-") as directory:
        for name in ["intx_late_mask_model", "guard_window"]:
            model = OUT / (name + ".rs")
            binary = Path(directory) / name
            argv = ["rustc", "-O", str(model), "-o", str(binary)]
            built = subprocess.run(argv, cwd=directory, env=env, capture_output=True, timeout=60)
            (OUT / (name + ".build.log")).write_bytes(built.stdout + built.stderr)
            assert built.returncode == 0
            ran = subprocess.run([str(binary)], cwd=directory, capture_output=True, timeout=10)
            assert ran.returncode == 0 and not ran.stderr
            (OUT / (name + ".log")).write_bytes(ran.stdout)
            data["models"].append(dict(name=name, source_sha256=sha(model.read_bytes()),
                build_argv=argv, build_exit=built.returncode, cwd=directory,
                build_log_sha256=sha(built.stdout + built.stderr), argv=[str(binary)], exit=ran.returncode,
                stdout_sha256=sha(ran.stdout), source_kind="manual abstraction, not kernel source"))
    (OUT / "review.json").write_text(json.dumps(data, indent=2) + "\n")
    verify()


def verify():
    data = json.loads((OUT / "review.json").read_text())
    expected = assessment()
    assert all(data[key] == value for key, value in expected.items())
    assert data["reviewer_sha256"] == sha(Path(__file__).read_bytes())
    assert data["env"] == dict(RUSTUP_TOOLCHAIN=TOOLCHAIN)
    assert [model["name"] for model in data["models"]] == ["intx_late_mask_model", "guard_window"]
    for model in data["models"]:
        name = model["name"]
        assert sha((OUT / (name + ".rs")).read_bytes()) == model["source_sha256"]
        assert sha((OUT / (name + ".build.log")).read_bytes()) == model["build_log_sha256"]
        assert sha((OUT / (name + ".log")).read_bytes()) == model["stdout_sha256"]
        assert model["build_exit"] == model["exit"] == 0
    assert (OUT / "guard_window.log").read_text().splitlines() == GUARD_LINES
    original = (OUT / "intx_late_mask_model.log").read_text()
    assert original.count("\n") == 6
    assert "[A]" in original and "[E]" in original and "heal shape modeled only" in original
    print("SEC-01 IRQ-11: source review verified; five inherited and six focused model scenarios; finding remains OPEN")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--record", action="store_true")
    args = parser.parse_args()
    record() if args.record else verify()
