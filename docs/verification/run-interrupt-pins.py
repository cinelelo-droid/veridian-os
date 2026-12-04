#!/usr/bin/env python3
"""Own-pin-only fallback after full-suite SIGKILL; never a full red-set gate.

Compile the original assertion file and exact successor-admit function.
Production modules and extracted delivery bodies execute in the pin engine.
No other host-suite module or facade is substituted or claimed to have run.
"""
from _wincompat import rust_paths
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess

p = argparse.ArgumentParser()
p.add_argument("--repo", type=Path, required=True)
p.add_argument("--out", type=Path, required=True)
p.add_argument("--ignored", action="store_true")
p.add_argument("--siblings", action="store_true")
p.add_argument("--timer", action="store_true")
p.add_argument("--iommu", action="store_true")
p.add_argument("--injection", action="store_true")
a = p.parse_args()
repo, out = a.repo.resolve(), a.out.resolve()
out.mkdir(parents=True, exist_ok=True)
src = repo / "kernel/tests/r01a-host/src"
original = (src / "lib.rs").read_text(encoding="utf-8")
# The admit table contains literal '{' labels. Its top-level closing
# brace is a line delimiter, so quoted labels never affect extraction.
start = original.index("pub fn successor_admits(")
successor = original[start:original.index("\n}", start) + 2]
own = "r_ext_event_injection" if a.injection else "r_ext_iommu_dma" if a.iommu else ("r_ext_timer" if a.timer else "r_ext_interrupt_correctness")
modules = [own]
code = successor + '\n'
generated = None
if a.siblings and a.iommu:
    modules = ["r_w6_dma_bind_perms", "r_w6_sf_dma_program", "r_w7_iommu_multi_device", "r_w7_sf_dma_unbind", "r_w9_iommu_nested_shadow", "r_corr_w6_dma_bind_perms", "r_corr_w6_sf_dma_program", "r_corr_w7_iommu_multi_device", "r_corr_w7_sf_dma_unbind", "r_corr_w9_iommu_nested_shadow", "r_rev_w10_guest_tick"]
    # Reuse the native host foundation and every production mount. Only
    # unrelated lane declarations are omitted, as in the cap-rights fallback.
    def lane(m):
        name = m.group(1)
        if name in modules:
            return m.group(0)
        if name.startswith("r02") or "model" in name:
            return m.group(0)
        return ""
    code = re.sub(r'(?m)^(?:#\[[^\n]+\]\n)*pub mod (r(?:_|\d)\w+);[^\n]*', lane, original)
    generated = src / ".ext-iommu-dma-focused-lib.rs"
    if generated.exists():
        raise FileExistsError(generated)
elif a.siblings:
    modules = ["r_w10_guest_tick", "r_corr_w10_guest_tick", "r_w11_hpet_ioapic", "r_corr_w11_hpet_ioapic", "r_w12_pit_rtc", "r_corr_w12_pit_rtc", "r_w13_self_ipi", "r_corr_w13_self_ipi", "r_w24_guest_tick", "r_corr_w24_guest_tick"]
    if a.timer:
        modules += ["r_rev_w10_guest_tick", "r_w25_rtc_wallclock", "r_rev_w25_rtc_wallclock", "r_corr_w25_rtc_wallclock", "r_ext_interrupt_correctness"]
    code += '#[path="' + str(src / "source_pins.rs") + '"] pub mod source_pins;\n'
    code += '#[path="' + str(repo / "vmm_smoke/src/boot/mod.rs") + '"] pub mod vmm_boot;\n'
if generated is None:
    for module in modules:
        code += '#[path="' + str(src / (module + ".rs")) + '"] pub mod ' + module + ';\n'
assert successor in code
(out / "lib.rs").write_text(rust_paths(code), encoding="utf-8")
if generated is None:
    manifest = '[package]\nname="interrupt-own-pin-fallback"\nversion="0.0.0"\nedition="2024"\n[workspace]\n[lib]\npath="lib.rs"\n[profile.test]\ndebug=0\n'
else:
    manifest = (src.parent / "Cargo.toml").read_text(encoding="utf-8")
    for rel in ["../../../crates/microtensor-kv-cache", "../ipc-model"]:
        manifest = manifest.replace(rel, str((src.parent / rel).resolve()))
    manifest += '\n[lib]\npath="'+str(generated)+'"\n[profile.test]\ndebug=0\n'
(out / "Cargo.toml").write_text(rust_paths(manifest), encoding="utf-8")
rels = ["lib.rs"] + [m + ".rs" for m in modules]
if not a.siblings:
    rels += ["interrupt_products.rs", "interrupt_witnesses.rs", "pm_tests/virtq_graph_products.rs"]
    if a.timer:
        rels += ["timer_products.rs"]
    if a.iommu:
        rels += ["iommu_products.rs"]
    if a.injection:
        rels += ["event_injection_products.rs"]
inputs = {str(src / rel): hashlib.sha256((src / rel).read_bytes()).hexdigest() for rel in rels}
inputs["exact_successor_body_sha256"] = hashlib.sha256(successor.encode()).hexdigest()
inputs["bound"] = "selected pins only; every unrelated host module omitted; full paired red sets unavailable"
inputs["selected_modules"] = modules
(out / "inputs.json").write_text(rust_paths(json.dumps(inputs, indent=2, sort_keys=True) + "\n"), encoding="utf-8")
env = dict(os.environ, RUST_MIN_STACK="16777216", CARGO_BUILD_JOBS="1", R01A_HOST_REPO_ROOT=str(repo))
command = ["cargo", "+nightly-2026-09-02", "test", "-j1", "--manifest-path", str(out / "Cargo.toml"), "--lib"]
if not a.siblings:
    command.append(own)
elif a.iommu:
    command.append("r_")
command.extend(["--", "--nocapture"])
if a.ignored:
    command.append("--ignored")
if generated is not None:
    generated.write_text(rust_paths(code), encoding="utf-8")
try:
    result = subprocess.run(command, cwd="/tmp", env=env).returncode
finally:
    if generated is not None:
        generated.unlink()
raise SystemExit(result)
