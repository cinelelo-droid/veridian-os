"""Run production stack zeroing and map/unwind bodies against bounded host adapters."""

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
syscall = (args.root / "kernel/src/syscall/mod.rs").read_text()
consumer = (args.root / "kernel/src/component/consumer.rs").read_text()
pmm = (args.root / "kernel/src/mm/pmm.rs").read_text()
flags_start = vmm.index("#[derive(Clone, Copy, PartialEq, Eq)]\npub struct PageFlags")
flags_end = vmm.index("impl core::fmt::Debug for PageFlags") + len(
    item(vmm, "impl core::fmt::Debug for PageFlags")
)
journal_start = vmm.index("#[derive(Clone, Copy)]\nstruct TableCreate")
journal_end = vmm.index("/// F-VMM-4:", journal_start)
auto_start = syscall.index("                    let stack_phys =", syscall.index("        SYS_TCB_CONFIGURE =>"))
auto_end = syscall.index("                    let provisioned_top =", auto_start)
spawn_start = consumer.index("        let stack_start = STACK_TOP - STACK_PAGES * 4096;")
spawn_end = consumer.index("        // 4e: load the ELF", spawn_start)
methods = [
    "    pub fn new_for_process(", "    pub fn with_color(",
    "    unsafe fn table_at(", "    unsafe fn table_at_mut(",
    "    fn map_page_install<", "    pub fn map_page(",
    "    fn rollback_install<", "    fn restore_install<",
    "    fn reclaim_install_tables<", "    fn alloc_table_journaled<",
    "    fn alloc_zeroed_table(", "    pub fn translate(",
]
classifier_start = syscall.index("    const MAP_ERR_SHOOTDOWN_UNPROVEN:")
classifier_end = syscall.index("    fn map_page_err_unproven_shootdown(") + len(
    item(syscall, "    fn map_page_err_unproven_shootdown(")
)
reclaim_classifier = ""
if "pub(crate) fn map_page_error_allows_frame_reclaim(" in vmm:
    reclaim_classifier = item(vmm, "pub(crate) fn map_page_error_allows_frame_reclaim(")
values = {
    "@@FLAGS@@": vmm[flags_start:flags_end],
    "@@TABLE@@": "#[repr(C, align(4096))]\n" + item(vmm, "pub struct PageTable {"),
    "@@TABLE_IMPL@@": item(vmm, "impl PageTable {"),
    "@@JOURNAL@@": vmm[journal_start:journal_end].replace("heapless::Vec", "BoundedVec"),
    "@@MANAGER@@": item(vmm, "pub struct PageTableManager {"),
    "@@METHODS@@": "\n".join(item(vmm, method) for method in methods),
    "@@RECLAIM_CLASSIFIER@@": reclaim_classifier,
    "@@ANON_CLASSIFIER@@": syscall[classifier_start:classifier_end],
    "@@POLICY_TEST@@": "" if not reclaim_classifier else r'''
#[test]
fn shared_classifier_matches_anon_and_denies_future_errors() {
    for error in [
        "physical address is not page-aligned",
        "user page may not map into the kernel half",
        "present 1 GiB PDPT leaf (unsupported)",
        "2 MiB region already mapped",
        "page table OOM",
        "install journal exhausted",
        "map shootdown failed; mapping rolled back",
        "map rollback invalidation unproven; table frames retained",
        "future unknown map error",
    ] {
        assert_eq!(mm::vmm::map_page_error_allows_frame_reclaim(error),
                   !map_page_err_unproven_shootdown(error), "classification drift: {error}");
    }
}
''',
    "@@AUTO_STACK@@": syscall[auto_start:auto_end],
    "@@ZERO_GUARDS@@": "" if "    pub(crate) fn allocate_zeroed_page(" not in pmm else r'''
#[test]
fn private_allocator_clears_the_whole_page_before_return() {
    let _root = setup();
    let frame = PMM.lock().allocate_zeroed_page().unwrap();
    let bytes = unsafe { std::slice::from_raw_parts(frame.as_u64() as *const u8, 4096) };
    assert!(bytes.iter().all(|b| *b == 0));
    assert!(CALLS.lock().is_empty());
}
#[test]
fn address_conversion_refusal_returns_no_page_and_never_maps() {
    let root = setup();
    DIRECT_MAP_OK.store(false, Ordering::Relaxed);
    assert_eq!(auto_stack(root, VirtAddr::new(AUTO_VA)), u64::MAX);
    assert_eq!(PMM.lock().live.len(), 2);
    assert!(PMM.lock().freed.is_empty());
    assert_eq!(PMM.lock().free_attempts, 0);
    assert!(CALLS.lock().is_empty());
}
#[test]
fn component_conversion_refusal_retains_unpublished_page_and_never_maps() {
    let root = setup();
    DIRECT_MAP_OK.store(false, Ordering::Relaxed);
    PMM.lock().refuse_free = true;
    assert!(spawn_stack(root).is_err());
    assert_eq!(PMM.lock().live.len(), 2);
    assert!(PMM.lock().freed.is_empty());
    assert_eq!(PMM.lock().free_attempts, 0);
    assert!(CALLS.lock().is_empty());
    assert_eq!(DESTROYS.lock().len(), 1);
}
''',
    "@@ALLOC_ZEROED@@": item(pmm, "    pub(crate) fn allocate_zeroed_page(")
        if "    pub(crate) fn allocate_zeroed_page(" in pmm else "",
    "@@SPAWN_STACK@@": consumer[spawn_start:spawn_end],
    "@@UNWIND@@": item(consumer, "    fn unwind_spawn("),
}
privileged = re.compile(
    r'unsafe \{\s*core::arch::asm!\("invlpg \[\{\}\]", in\(reg\) '
    r'(virt|v)\.as_u64\(\), options\(nostack\)\);\s*\}'
)
values["@@METHODS@@"] = privileged.sub(r"Self::invlpg(\1);", values["@@METHODS@@"])
source = Path(__file__).with_name("stack-zero-publication.rs.in").read_text()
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
