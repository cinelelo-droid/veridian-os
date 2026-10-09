"""Compile live production bodies against host memory/TLB adapters."""

import argparse
import subprocess
from pathlib import Path


def item(source, signature):
    start = source.index(signature)
    indent = len(signature) - len(signature.lstrip(" "))
    marker = "\n" + " " * indent + "}"
    end = source.index(marker, start) + len(marker)
    return source[start:end]


parser = argparse.ArgumentParser()
parser.add_argument("root", type=Path)
parser.add_argument("out", type=Path)
parser.add_argument("--legacy", action="store_true")
args = parser.parse_args()
vmm = (args.root / "kernel/src/mm/vmm.rs").read_text()
syscall = (args.root / "kernel/src/syscall/mod.rs").read_text()
flags_start = vmm.index("#[derive(Clone, Copy, PartialEq, Eq)]\npub struct PageFlags")
flags_end = vmm.index("impl core::fmt::Debug for PageFlags") + len(
    item(vmm, "impl core::fmt::Debug for PageFlags")
)
journal_start = vmm.index("#[derive(Clone, Copy)]\nstruct TableCreate")
journal_end = vmm.index("/// F-VMM-4:", journal_start)
classifier_start = syscall.index("    const MAP_ERR_SHOOTDOWN_UNPROVEN:")
classifier_end = syscall.index("    fn map_page_err_unproven_shootdown(") + len(
    item(syscall, "    fn map_page_err_unproven_shootdown(")
)
anon_start = syscall.index(
    "                    if let Err(map_err) = vmm.map_page(VirtAddr::new(v), phys, pte_flags)"
)
anon_end = syscall.index("                    mapped += 1;", anon_start)
methods = [
    "    pub fn new_for_process(",
    "    pub fn with_color(",
    "    unsafe fn table_at(",
    "    unsafe fn table_at_mut(",
    "    fn map_page_install<",
    "    pub fn map_page_no_flush(",
    "    pub fn map_page(",
    "    fn rollback_install<",
    "    fn alloc_table_journaled<",
    "    fn alloc_zeroed_table(",
]
if not args.legacy:
    methods.extend(["    fn restore_install<", "    fn reclaim_install_tables<"])
values = {
    "@@FLAGS@@": vmm[flags_start:flags_end],
    "@@TABLE@@": "#[repr(C, align(4096))]\n" + item(vmm, "pub struct PageTable {"),
    "@@TABLE_IMPL@@": item(vmm, "impl PageTable {"),
    # Preserve capacity and push-before-publish; use std backing on host.
    "@@JOURNAL@@": vmm[journal_start:journal_end].replace("heapless::Vec", "BoundedVec"),
    "@@MANAGER@@": item(vmm, "pub struct PageTableManager {"),
    "@@METHODS@@": "\n".join(item(vmm, method) for method in methods),
    "@@CLASSIFIER@@": syscall[classifier_start:classifier_end],
    "@@ANON_FAILURE@@": syscall[anon_start:anon_end],
}
# The legacy body has an inline privileged invalidation rather than a
# call to invlpg. Lower only that hardware operation to the same adapter.
privileged_invalidation = (
    '            unsafe {\n'
    '                core::arch::asm!("invlpg [{}]", in(reg) virt.as_u64(), options(nostack));\n'
    '            }'
)
if args.legacy:
    assert values["@@METHODS@@"].count(privileged_invalidation) == 1
    values["@@METHODS@@"] = values["@@METHODS@@"].replace(
        privileged_invalidation, "            Self::invlpg(virt);"
    )
source = Path(__file__).with_name("map-table-retention.rs.in").read_text()
for key, value in values.items():
    assert source.count(key) == 1, key
    source = source.replace(key, value)
assert "@@" not in source
args.out.mkdir(parents=True, exist_ok=True)
source_path = args.out / "injected.rs"
binary_path = args.out / "injected-tests"
source_path.write_text(source)
build = subprocess.run(
    ["rustc", "--edition=2024", "--test", "-O", str(source_path), "-o", str(binary_path)],
    capture_output=True,
    text=True,
)
assert build.returncode == 0, build.stderr
run = subprocess.run(
    [str(binary_path), "--test-threads=1", "--nocapture"], capture_output=True, text=True
)
output = run.stdout + run.stderr
(args.out / "result.log").write_text(output)
print(output)
raise SystemExit(run.returncode)
