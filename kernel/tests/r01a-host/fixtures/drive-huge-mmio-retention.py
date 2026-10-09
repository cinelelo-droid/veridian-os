"""Drive live huge/gigantic/MMIO mapping bodies with host-only adapters."""

import argparse
import re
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
args = parser.parse_args()
vmm = (args.root / "kernel/src/mm/vmm.rs").read_text()
flags_start = vmm.index("#[derive(Clone, Copy, PartialEq, Eq)]\npub struct PageFlags")
flags_end = vmm.index("impl core::fmt::Debug for PageFlags") + len(
    item(vmm, "impl core::fmt::Debug for PageFlags")
)
journal_start = vmm.index("#[derive(Clone, Copy)]\nstruct TableCreate")
journal_end = vmm.index("/// F-VMM-4:", journal_start)
globals_start = vmm.index("const MMIO_SHOOTDOWN_CHUNK:")
globals_end = vmm.index("/// Manages the kernel's page tables.", globals_start)
methods = [
    "    pub const fn empty(",
    "    pub fn new_for_process(",
    "    pub fn with_color(",
    "    unsafe fn table_at(",
    "    unsafe fn table_at_mut(",
    "    fn map_page_install<",
    "    pub fn map_page(",
    "    fn map_huge_install(",
    "    fn map_gigantic_install(",
    "    pub fn map_huge_page(",
    "    pub fn map_gigantic_page(",
    "    pub(crate) fn unmap_page_no_flush(",
    "    fn rollback_install<",
    "    fn restore_install<",
    "    fn reclaim_install_tables<",
    "    fn alloc_table_journaled<",
    "    fn alloc_zeroed_table(",
]
if "    fn rollback_large_install<" in vmm:
    methods.append("    fn rollback_large_install<")
values = {
    "@@FLAGS@@": vmm[flags_start:flags_end],
    "@@TABLE@@": "#[repr(C, align(4096))]\n" + item(vmm, "pub struct PageTable {"),
    "@@TABLE_IMPL@@": item(vmm, "impl PageTable {"),
    "@@JOURNAL@@": vmm[journal_start:journal_end].replace("heapless::Vec", "BoundedVec"),
    "@@GLOBALS@@": vmm[globals_start:globals_end].replace("Mutex", "Lock"),
    "@@MANAGER@@": item(vmm, "pub struct PageTableManager {"),
    "@@METHODS@@": "\n".join(item(vmm, method) for method in methods),
    "@@MMIO@@": item(vmm, "pub fn map_mmio_region("),
    "@@MMIO_ROLLBACK@@": item(vmm, "fn rollback_mmio_installs("),
}
# The base has four inline invlpg blocks. Replace only the privileged
# operation; journal writes, error arms and shootdown calls remain live.
privileged = re.compile(
    r'unsafe \{\s*core::arch::asm!\("invlpg \[\{\}\]", in\(reg\) '
    r'(virt|v)\.as_u64\(\), options\(nostack\)\);\s*\}'
)
values["@@METHODS@@"] = privileged.sub(r"Self::invlpg(\1);", values["@@METHODS@@"])
values["@@MMIO_ROLLBACK@@"] = privileged.sub(
    r"PageTableManager::invlpg(\1);", values["@@MMIO_ROLLBACK@@"]
)
source = Path(__file__).with_name("huge-mmio-retention.rs.in").read_text()
for key, value in values.items():
    assert source.count(key) == 1, key
    source = source.replace(key, value)
assert "@@" not in source
assert "core::arch::asm!" not in source, "unadapted privileged operation"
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
