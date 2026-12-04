#!/usr/bin/env python3
"""Execute unchanged production EPT bodies with a host physical-memory fixture.

This does not emulate the processor's EPT permission checks, translation cache,
or A/D updates. Those remain explicit bounds, not substitute transition code.
"""
from _wincompat import rust_paths
import argparse
import hashlib
import json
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
    inputs, bodies = {}, {}

    def read(path):
        raw = (repo / path).read_bytes()
        inputs[path] = hashlib.sha256(raw).hexdigest()
        return raw.decode()

    def extract(source, needle):
        start = source.index(needle)
        brace = source.index("{", start)
        semicolon = source.find(";", start, brace)
        body = source[start:semicolon + 1] if semicolon != -1 else item(source, needle)
        bodies[needle] = hashlib.sha256(body.encode()).hexdigest()
        return body + "\n"

    vmx = read("kernel/src/arch/x86_64/vmx.rs")
    vm = read("kernel/src/vm.rs")
    run = read("kernel/src/arch/x86_64/vmxrun.rs")
    projection = "use crate::fixture::*;\n"
    for line in vmx.splitlines():
        if line.startswith("const EPT") or line.startswith("const MAX_EPT_TABLE_PAGES:"):
            projection += line + "\n"
    for name in ["VmxError", "VmxCapabilities", "EptPerms"]:
        projection += "#[derive(Debug, Clone, Copy, PartialEq, Eq)]\n"
        projection += extract(vmx, "pub " + ("enum " if name == "VmxError" else "struct ") + name)
    projection += "#[derive(Debug, Clone)]\n" + extract(vmx, "pub struct Ept {")
    # Clone is snapshot scaffolding. The entire production impl is unchanged.
    projection += extract(vmx, "impl EptPerms {")
    projection += extract(vmx, "impl Ept {")
    (out / "ept_projection.rs").write_text(rust_paths(projection), encoding="utf-8")

    projection = "use std::sync::atomic::{AtomicU64, Ordering};\n"
    projection += "use crate::ept::Ept;\n"
    for line in vm.splitlines():
        if line.startswith("pub const VM_VMX_EXIT_REASON_") or line.startswith("pub const GUEST_PHYS_LIMIT:"):
            projection += line + "\n"
    for name in ["VmExit", "MemAccess", "VmxExitRecord"]:
        projection += "#[derive(Debug, Clone, Copy, PartialEq, Eq)]\n"
        projection += extract(vm, "pub " + ("struct " if name == "VmxExitRecord" else "enum ") + name)
    projection += extract(vm, "pub fn vmx_exit_reason_to_vmexit(")
    # The body consumes only backend_state and flush_cpu_mask. The fixture
    # supplies those fields; it adds no cache and invents no flush instruction.
    projection += """
pub enum GmemBackendState { ModelOnly, Vmx { ept: Ept } }
pub struct GuestMemoryObject {
    pub backend_state: GmemBackendState,
    pub flush_cpu_mask: AtomicU64,
}
pub struct VmObject { pub run_cpu_mask: AtomicU64 }
impl GuestMemoryObject {
"""
    projection += extract(vm, "pub fn teardown(&self)") + "}\n"
    projection += extract(vm, "pub fn record_run_cpu(")
    (out / "vm_projection.rs").write_text(rust_paths(projection), encoding="utf-8")
    (out / "run_projection.rs").write_text(rust_paths(extract(run, "fn exit_advances_rip(")), encoding="utf-8")

    destination = out / "boot"
    if destination.exists():
        shutil.rmtree(destination)
    shutil.copytree(repo / "vmm_smoke/src/boot", destination)
    for path in sorted(destination.rglob("*.rs")):
        relative = "vmm_smoke/src/" + str(path.relative_to(out))
        inputs[relative] = hashlib.sha256(path.read_bytes()).hexdigest()
    for relative in ["docs/verification/ept-products.rs",
                     "docs/verification/run-ept-products.py",
                     "kernel/tests/r01a-host/src/pm_tests/virtq_graph_products.rs"]:
        read(relative)
    shutil.copyfile(repo / "docs/verification/ept-products.rs", out / "products.rs")
    shutil.copyfile(repo / "kernel/tests/r01a-host/src/pm_tests/virtq_graph_products.rs",
                    out / "virtq_graph_products.rs")
    (out / "inputs.json").write_text(rust_paths(json.dumps(inputs, indent=2, sort_keys=True) + "\n"), encoding="utf-8")
    (out / "bodies.json").write_text(rust_paths(json.dumps(bodies, indent=2, sort_keys=True) + "\n"), encoding="utf-8")
    subprocess.run(["rustc", "--edition=2024", "-O", "--cfg", 'feature="hypervisor-vmx"',
                    str(out / "products.rs"), "-o", str(out / "products")], check=True)
    return out / "products"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--repo", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    executable = build(args.repo.resolve(), args.out.resolve())
    raise SystemExit(subprocess.run([str(executable)]).returncode)


if __name__ == "__main__":
    main()
