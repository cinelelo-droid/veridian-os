"""Replay the actual stack cleanup consumers and conditional VMM unmap."""

import argparse
import hashlib
import json
import subprocess
import sys
from pathlib import Path


def item(source, signature):
    start = source.index(signature)
    indent = len(signature) - len(signature.lstrip(" "))
    end = source.index("\n" + " " * indent + "}", start)
    return source[start:end + indent + 2]


parser = argparse.ArgumentParser()
parser.add_argument("root", type=Path)
parser.add_argument("out", type=Path)
args = parser.parse_args()
args.out.mkdir(parents=True, exist_ok=True)
fixture_dir = Path(__file__).parent
prerequisite = args.out / "stack-zero"
prior = subprocess.run(
    [sys.executable, str(fixture_dir / "drive-stack-zero-publication.py"),
     str(args.root), str(prerequisite)],
    capture_output=True, text=True,
)
assert prior.returncode == 0, prior.stdout + prior.stderr
assert "22 passed; 0 failed" in prior.stdout, prior.stdout
source = (prerequisite / "injected.rs").read_text()
vmm = (args.root / "kernel/src/mm/vmm.rs").read_text()
helpers = (args.root / "kernel/src/syscall/helpers.rs").read_text()
scheduler = (args.root / "kernel/src/sched/scheduler.rs").read_text()
cleanup_start = scheduler.index(
    "        if let Some((vspace_root, vspace_gen, stack_phys, stack_va)) = provisioned_stack {"
)
cleanup_end = scheduler.index("\n\n        return Ok(());", cleanup_start)
cleanup = scheduler[cleanup_start:cleanup_end]
assert cleanup.rstrip().endswith("}"), "scheduler cleanup boundary"
extra = "\n".join(
    "#[derive(Clone, Copy, Debug, PartialEq, Eq)]\n" + item(vmm, signature)
    for signature in ["pub enum UnmapError {", "pub enum ExpectUnmap {",
                      "pub enum VSpaceRegistration {"]
)
extra += "\nimpl PageTableManager {\n" + "\n".join(
    item(vmm, signature) for signature in [
        "    pub(crate) fn unmap_page_no_flush(",
        "    pub fn unmap_page(", "    pub fn unmap_page_expect(",
    ]
) + "\n}\n"
if "    pub(crate) fn unmap_stack_page_expect(" in vmm:
    extra += "\nimpl PageTableManager {\n" + item(
        vmm, "    pub(crate) fn unmap_stack_page_expect("
    ) + "\n}\n"
extra += """
pub(super) fn edit_lock_held() -> bool {
    PAGE_TABLE_EDIT_LOCK.0.try_lock().is_err()
}
pub fn vspace_registration_state_at(root: PhysAddr, generation: u64) -> VSpaceRegistration {
    assert!(crate::cap::space::CAP_SPACE.0.try_lock().is_err(), "lifecycle consult outside CAP_SPACE");
    crate::CONSULTS.lock().push((root, generation));
    *crate::REGISTRATION.lock()
}
"""
needle = "    pub mod vmm {\n"
assert source.count(needle) == 1
source = source.replace(needle, needle + extra)
needle = "    pub mod space {\n"
assert source.count(needle) == 1
source = source.replace(needle, needle + "        pub(crate) static CAP_SPACE: crate::Lock<()> = crate::Lock::new(());\n")
source = source.replace("pub enum ShootdownOperation { Map }", "pub enum ShootdownOperation { Map, Unmap }")
needle = "            for va in pages {"
assert source.count(needle) == 1
source = source.replace(needle, """
            if crate::RELEASE_ACTIVE.load(crate::Ordering::Relaxed) {
                assert!(super::vmm::edit_lock_held(), "unmap ACK outside edit hold");
                if crate::RELEASE_NEEDS_CAP.load(crate::Ordering::Relaxed) {
                    assert!(crate::cap::space::CAP_SPACE.0.try_lock().is_err(), "unmap outside CAP_SPACE");
                }
            }
""" + needle)
# Geometry mutants must never make the byte adapter read across its backing.
# Normal aligned translations are unchanged; sample the owning whole page.
needle = "std::slice::from_raw_parts(phys.as_u64() as *const u8, 4096)"
assert source.count(needle) == 1
source = source.replace(needle, "std::slice::from_raw_parts((phys.as_u64() & !4095) as *const u8, 4096)")
needle = "        self.free_attempts += 1;"
assert source.count(needle) == 1
source = source.replace(needle, """
        if RELEASE_ACTIVE.load(Ordering::Relaxed) && RELEASE_NEEDS_CAP.load(Ordering::Relaxed) {
            assert!(cap::space::CAP_SPACE.0.try_lock().is_err(), "stack free outside CAP_SPACE");
        }
""" + needle)
appendix = (fixture_dir / "stack-unmap-identity.rs.in").read_text()
appendix = appendix.replace("@@HELPER@@", item(helpers, "pub(super) fn release_provisioned_user_stack("))
appendix = appendix.replace("@@DELETE_CLEANUP@@", cleanup)
assert "@@" not in appendix
if "    pub(crate) fn unmap_stack_page_expect(" in vmm:
    appendix += r'''
#[test]
fn stack_unmap_unaligned_va_refuses_without_mutation() {
    let (root, data) = release_setup();
    assert_eq!(PageTableManager::new_for_process(root).unmap_stack_page_expect(
        VirtAddr::new(AUTO_VA + 1), data), Err(mm::vmm::UnmapError::NotMapped));
    assert_eq!(PageTableManager::new_for_process(root).translate(VirtAddr::new(AUTO_VA)), Some(data));
    assert_live(data.as_u64());
    assert!(CALLS.lock().is_empty());
}
#[test]
fn stack_unmap_unaligned_frame_refuses_without_mutation() {
    let (root, data) = release_setup();
    assert_eq!(PageTableManager::new_for_process(root).unmap_stack_page_expect(
        VirtAddr::new(AUTO_VA), PhysAddr::new(data.as_u64() + 1)), Err(mm::vmm::UnmapError::NotMapped));
    assert_eq!(PageTableManager::new_for_process(root).translate(VirtAddr::new(AUTO_VA)), Some(data));
    assert_live(data.as_u64());
    assert!(CALLS.lock().is_empty());
}
'''
source += "\n" + appendix
assert "core::arch::asm!" not in source
path = args.out / "injected.rs"
path.write_text(source)
hashes = {name: hashlib.sha256((args.root / name).read_bytes()).hexdigest()
          for name in ["kernel/src/mm/vmm.rs", "kernel/src/mm/pmm.rs",
                       "kernel/src/syscall/helpers.rs", "kernel/src/sched/scheduler.rs"]}
hashes["generated_replay"] = hashlib.sha256(source.encode()).hexdigest()
(args.out / "source-hashes.json").write_text(json.dumps(hashes, indent=2) + "\n")
binary = args.out / "injected-tests"
build = subprocess.run(["rustc", "--edition=2024", "--test", "-O", str(path),
                        "-o", str(binary)], capture_output=True, text=True)
if build.returncode:
    print(build.stdout + build.stderr)
    sys.exit(build.returncode)
run = subprocess.run([str(binary), "--test-threads=1", "--nocapture"],
                     capture_output=True, text=True)
print(run.stdout + run.stderr)
sys.exit(run.returncode)
