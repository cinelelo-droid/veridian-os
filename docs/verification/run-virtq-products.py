#!/usr/bin/env python3
"""Compile production-bound virtqueue products; never rewrite transition bodies."""
from _wincompat import rust_paths
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess


def item(source, needle):
    start = source.index(needle)
    body = source.index("{", start)
    depth = 0
    for end in range(body, len(source)):
        if source[end] == "{":
            depth += 1
        elif source[end] == "}":
            depth -= 1
            if depth == 0:
                return source[start:end + 1]
    raise ValueError("unclosed production item: " + needle)


def build(repo, out):
    out.mkdir(parents=True, exist_ok=True)
    inputs = {}
    for area in ("virtio", "boot"):
        destination = out / area
        if destination.exists():
            shutil.rmtree(destination)
        shutil.copytree(repo / "vmm_smoke/src" / area, destination)
        for path in sorted(destination.rglob("*.rs")):
            rel = Path("vmm_smoke/src") / path.relative_to(out)
            inputs[str(rel)] = hashlib.sha256(path.read_bytes()).hexdigest()
    # Snapshot copying adds Clone solely for BFS forks. No production method
    # is changed. Existing fields (including private state) are all cloned.
    for name, structs in {
        "queue": ["SplitQueue"],
        "pci": ["QueueSlot", "VirtioPciDevice"],
        "console": ["VirtioConsole"],
        "blk": ["VirtioBlk"],
        "net": ["VirtioNet"],
        "rng": ["VirtioRng"],
    }.items():
        path = out / "virtio" / (name + ".rs")
        source = path.read_text(encoding="utf-8")
        for struct in structs:
            needle = "#[derive(Debug)]\npub struct " + struct
            assert source.count(needle) == 1, needle
            source = source.replace(needle, "#[derive(Debug, Clone)]\npub struct " + struct)
        path.write_text(rust_paths(source), encoding="utf-8")
    queue = out / "virtio/queue.rs"
    queue.write_text(rust_paths(queue.read_text(encoding="utf-8") + """
impl SplitQueue {
    pub fn proof_seed(&mut self, origin: u16) {
        self.last_avail = origin;
        self.used_published = origin;
        self.used_at_last_irq_eval = origin;
    }
}
"""), encoding="utf-8")
    console = out / "virtio/console.rs"
    console.write_text(rust_paths(console.read_text(encoding="utf-8") + """
impl<'a> VirtioConsole<'a> {
    pub fn proof_device(&mut self) -> &mut VirtioPciDevice<'a, CONSOLE_NQ> {
        &mut self.dev
    }
    pub fn proof_key(&self) -> String {
        let pending: Vec<_> = self.rx_pending.iter().copied().enumerate()
            .filter(|(_, byte)| *byte != 0).collect();
        format!("{:?}/{:?}/{:?}", self.dev, pending, (self.rx_len, self.mem_gap))
    }
}
"""), encoding="utf-8")
    consumer = out / "boot/consumer.rs"
    consumer.write_text(rust_paths(consumer.read_text(encoding="utf-8").replace(
        "pub struct Lapic {", "#[derive(Debug)]\npub struct Lapic {")), encoding="utf-8")
    for name, struct, nq in [("blk", "VirtioBlk", "BLK_NQ"),
                             ("net", "VirtioNet", "NET_NQ"),
                             ("rng", "VirtioRng", "RNG_NQ")]:
        path = out / "virtio" / (name + ".rs")
        path.write_text(rust_paths(path.read_text(encoding="utf-8") + f"""
impl<'a> {struct}<'a> {{
    pub fn proof_device(&mut self) -> &mut VirtioPciDevice<'a, {nq}> {{
        &mut self.dev
    }}
}}
"""), encoding="utf-8")
    # Extract the vCPU-facing MSI carrier functions and census exactly.
    leg = (repo / "vmm_smoke/src/linux_leg.rs").read_text(encoding="utf-8")
    inputs["vmm_smoke/src/linux_leg.rs"] = hashlib.sha256(leg.encode()).hexdigest()
    projected = """
pub mod leg_projection {
use crate::boot::consumer as con;
use crate::virtio::pci::{InjectDecision, MSIX_VECTOR_NONE};
fn print(_: &str) {} fn print_hex(_: u64) {} fn print_u64(_: u64) {}
"""
    for constant in ["W14_SHADOW_DWORDS", "W24_REIRQ_MAX", "W24_REIRQ_STRIDE"]:
        needle = "const " + constant + ":"
        if needle in leg:
            start = leg.index(needle)
            projected += leg[start:leg.index(";", start) + 1] + "\n"
    projected += "#[derive(Default, Debug)]\n" + item(leg, "struct W14Msix {") + "\n"
    for name in ["fn w14_msix(", "fn w14_deliver(", "fn w24_reirq("]:
        projected += item(leg, name) + "\n"
    projected += """
pub fn trace(actions: &[u8]) -> (u32, u64, u64, String, Vec<u8>) {
    let mut lapic = con::Lapic::new();
    let mut census = w14_msix();
    let mut isr = 0;
    let mut delivered = Vec::new();
    for &action in actions {
        match action {
            0 | 1 => {
                isr = crate::virtio::pci::ISR_QUEUE;
                w14_deliver(&mut lapic, &mut census,
                    Some(InjectDecision::Inject {addr:0xfee00000, data:0x50+u32::from(action)}));
            }
            2 => w24_reirq(isr, census.last_inject, &mut lapic, &mut census, "proof"),
            3 => isr = 0,
            4 => if let Some(vector) = lapic.take_ipi() { delivered.push(vector); },
            _ => panic!("bad leg action"),
        }
    }
    (lapic.msi_tally().seen, census.inj, census.reirq,
        format!("{lapic:?}/{census:?}/{isr}"), delivered)
}
}
"""
    (out / "leg_projection.rs").write_text(rust_paths(projected), encoding="utf-8")
    source = (Path(__file__).parent / "virtq-products.rs").read_text(encoding="utf-8")
    machinery = Path(__file__).parents[2] / "kernel/tests/r01a-host/src/pm_tests/virtq_graph_products.rs"
    shutil.copyfile(machinery, out / "virtq_graph_products.rs")
    (out / "products.rs").write_text(rust_paths(source), encoding="utf-8")
    (out / "inputs.json").write_text(rust_paths(json.dumps(inputs, indent=2, sort_keys=True) + "\n"), encoding="utf-8")
    subprocess.run(["rustc", "--edition=2024", "-O", str(out / "products.rs"),
                    "-o", str(out / "products")], check=True)
    return out / "products"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--repo", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--scenario", default="all")
    args = parser.parse_args()
    executable = build(args.repo.resolve(), args.out.resolve())
    raise SystemExit(subprocess.run([str(executable), args.scenario]).returncode)


if __name__ == "__main__":
    main()
