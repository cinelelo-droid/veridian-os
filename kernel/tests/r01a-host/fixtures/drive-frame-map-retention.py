"""Drive production VMM, map error hooks and frame teardown with host adapters."""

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


def map_tail(source, anchor, start, end):
    offset = source.index(anchor)
    begin = source.index(start, offset)
    return source[begin:source.index(end, begin)]


parser = argparse.ArgumentParser()
parser.add_argument("root", type=Path)
parser.add_argument("out", type=Path)
args = parser.parse_args()
vmm = (args.root / "kernel/src/mm/vmm.rs").read_text()
space = (args.root / "kernel/src/cap/space.rs").read_text()
syscall = (args.root / "kernel/src/syscall/mod.rs").read_text()
flags_start = vmm.index("#[derive(Clone, Copy, PartialEq, Eq)]\npub struct PageFlags")
flags_end = vmm.index("impl core::fmt::Debug for PageFlags") + len(
    item(vmm, "impl core::fmt::Debug for PageFlags")
)
journal_start = vmm.index("#[derive(Clone, Copy)]\nstruct TableCreate")
journal_end = vmm.index("/// F-VMM-4:", journal_start)
methods = [
    "    pub const fn empty(", "    pub fn new_for_process(",
    "    pub fn with_color(", "    unsafe fn table_at(",
    "    unsafe fn table_at_mut(", "    fn map_page_install<",
    "    pub fn map_page(", "    fn map_huge_install(",
    "    fn map_gigantic_install(", "    pub fn map_huge_page(",
    "    pub fn map_gigantic_page(", "    pub(crate) fn unmap_page_no_flush(",
    "    fn rollback_install<", "    fn restore_install<",
    "    fn reclaim_install_tables<", "    fn alloc_table_journaled<",
    "    fn alloc_zeroed_table(", "    fn rollback_large_install<",
    "    pub fn translate(", "    pub fn unmap_page(",
    "    pub fn retry_vspace_shootdown(",
]
frame_literal = """FrameObject {
    phys_base: PhysAddr::new(DATA_PHYS), size_bits,
    owner_cspace_root: ObjectHandle::NONE, mappings: [None; MAX_MAPPINGS],
    dma_ref_count: 0, pmm_order: Some(size_bits - 12),
    @@LATCH_INIT@@
}"""
frame_literal = frame_literal.replace(
    "@@LATCH_INIT@@",
    "map_failure_quarantined: false," if "map_failure_quarantined: bool" in space else "",
)
values = {
    "@@FLAGS@@": vmm[flags_start:flags_end],
    "@@TABLE@@": "#[repr(C, align(4096))]\n" + item(vmm, "pub struct PageTable {"),
    "@@TABLE_IMPL@@": item(vmm, "impl PageTable {"),
    "@@JOURNAL@@": vmm[journal_start:journal_end].replace("heapless::Vec", "BoundedVec"),
    "@@MANAGER@@": item(vmm, "pub struct PageTableManager {"),
    "@@METHODS@@": "\n".join(item(vmm, method) for method in methods),
    "@@UNMAP_ERROR@@": "#[derive(Debug)]\n" + item(vmm, "pub enum UnmapError {"),
    "@@FRAME_MAPPING@@": "#[derive(Debug, Clone, Copy, PartialEq, Eq)]\n" + item(space, "pub(crate) struct FrameMapping {"),
    "@@FRAME_OBJECT@@": "#[derive(Clone)]\n" + item(space, "pub struct FrameObject {") + "\n" + item(space, "impl FrameObject {"),
    "@@FRAME_LITERAL@@": frame_literal,
    "@@FRAME_MAP@@": map_tail(syscall, "        SYS_FRAME_MAP =>", "                if frame_obj.size_bits() == FRAME_OBJECT_SIZE_BITS_2M {\n                    vmm.map_huge_page", "            });"),
    "@@VSPACE_MAP@@": map_tail(syscall, "        SYS_VSPACE_MAP_FRAME =>", "                if frame_obj.size_bits() == FRAME_OBJECT_SIZE_BITS_2M {\n                    vmm.map_huge_page", "            });"),
    "@@SHARED_MAP@@": map_tail(space, "    pub(crate) fn sharedframe_map(", "        if gigantic {\n            //", "\n        let vspace_generation ="),
    "@@FREE_FRAME@@": item(space, "    fn free_frame_object("),
    "@@UNMAP_FRAME@@": item(space, "    fn unmap_frame_translations("),
    "@@PIN_REASON@@": "#[derive(Debug, Clone, Copy, PartialEq, Eq)]\n" + item(space, "pub(crate) enum PinReason {"),
    "@@PIN_FRAME@@": map_tail(space, "    pub(crate) fn reclaim_pins(", "            CapType::Frame | CapType::IoMem =>", "            CapType::Untyped =>"),
}
privileged = re.compile(
    r'unsafe \{\s*core::arch::asm!\("invlpg \[\{\}\]", in\(reg\) '
    r'(virt|v)\.as_u64\(\), options\(nostack\)\);\s*\}'
)
values["@@METHODS@@"] = privileged.sub(r"Self::invlpg(\1);", values["@@METHODS@@"])
source = Path(__file__).with_name("frame-map-retention.rs.in").read_text()
for key, value in values.items():
    assert source.count(key) == 1, key
    source = source.replace(key, value)
assert "@@" not in source
assert "core::arch::asm!" not in source
args.out.mkdir(parents=True, exist_ok=True)
source_path = args.out / "injected.rs"
binary_path = args.out / "injected-tests"
source_path.write_text(source)
build = subprocess.run(
    ["rustc", "--edition=2024", "--test", "-O", str(source_path), "-o", str(binary_path)],
    capture_output=True, text=True,
)
assert build.returncode == 0, build.stderr
run = subprocess.run(
    [str(binary_path), "--test-threads=1", "--nocapture"], capture_output=True, text=True,
)
output = run.stdout + run.stderr
(args.out / "result.log").write_text(output)
print(output)
raise SystemExit(run.returncode)
