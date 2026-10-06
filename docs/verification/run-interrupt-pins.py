#!/usr/bin/env python3
"""Own-pin-only fallback after full-suite SIGKILL; never a full red-set gate.

Compile the original assertion file and exact successor-admit function.
Production modules and extracted delivery bodies execute in the pin engine.
No other host-suite module or facade is substituted or claimed to have run.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess

p = argparse.ArgumentParser()
p.add_argument("--repo", type=Path, required=True)
p.add_argument("--out", type=Path, required=True)
p.add_argument("--ignored", action="store_true")
p.add_argument("--siblings", action="store_true")
p.add_argument("--timer", action="store_true")
a = p.parse_args()
repo, out = a.repo.resolve(), a.out.resolve()
out.mkdir(parents=True, exist_ok=True)
src = repo / "kernel/tests/r01a-host/src"
original = (src / "lib.rs").read_text()
# The admit table contains literal '{' labels. Its top-level closing
# brace is a line delimiter, so quoted labels never affect extraction.
start = original.index("pub fn successor_admits(")
successor = original[start:original.index("\n}", start) + 2]
modules = ["r_ext_timer" if a.timer else "r_ext_interrupt_correctness"]
code = successor + '\n'
if a.siblings:
    modules = ["r_w10_guest_tick", "r_corr_w10_guest_tick", "r_w11_hpet_ioapic", "r_corr_w11_hpet_ioapic", "r_w12_pit_rtc", "r_corr_w12_pit_rtc", "r_w13_self_ipi", "r_corr_w13_self_ipi", "r_w24_guest_tick", "r_corr_w24_guest_tick"]
    if a.timer:
        modules += ["r_rev_w10_guest_tick", "r_w25_rtc_wallclock", "r_rev_w25_rtc_wallclock", "r_corr_w25_rtc_wallclock", "r_ext_interrupt_correctness"]
    code += '#[path="' + str(src / "source_pins.rs") + '"] pub mod source_pins;\n'
    code += '#[path="' + str(repo / "vmm_smoke/src/boot/mod.rs") + '"] pub mod vmm_boot;\n'
for module in modules:
    code += '#[path="' + str(src / (module + ".rs")) + '"] pub mod ' + module + ';\n'
assert successor in code
(out / "lib.rs").write_text(code)
(out / "Cargo.toml").write_text('[package]\nname="interrupt-own-pin-fallback"\nversion="0.0.0"\nedition="2024"\n[workspace]\n[lib]\npath="lib.rs"\n[profile.test]\ndebug=0\n')
rels = ["lib.rs"] + [m + ".rs" for m in modules]
if not a.siblings:
    rels += ["interrupt_products.rs", "interrupt_witnesses.rs", "pm_tests/virtq_graph_products.rs"]
    if a.timer:
        rels += ["timer_products.rs"]
inputs = {str(src / rel): hashlib.sha256((src / rel).read_bytes()).hexdigest() for rel in rels}
inputs["exact_successor_body_sha256"] = hashlib.sha256(successor.encode()).hexdigest()
inputs["bound"] = "selected pins only; every unrelated host module omitted; full paired red sets unavailable"
inputs["selected_modules"] = modules
(out / "inputs.json").write_text(json.dumps(inputs, indent=2, sort_keys=True) + "\n")
env = dict(os.environ, RUST_MIN_STACK="16777216", CARGO_BUILD_JOBS="1", R01A_HOST_REPO_ROOT=str(repo))
command = ["cargo", "+nightly-2026-09-02", "test", "-j1", "--manifest-path", str(out / "Cargo.toml"), "--lib"]
if not a.siblings:
    command.append("r_ext_timer" if a.timer else "r_ext_interrupt_correctness")
command.extend(["--", "--nocapture"])
if a.ignored:
    command.append("--ignored")
raise SystemExit(subprocess.run(command, cwd="/tmp", env=env).returncode)
