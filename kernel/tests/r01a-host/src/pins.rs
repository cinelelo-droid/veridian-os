//! Single source of truth for cross-module census pins.
//!
//! Each constant is re-derived from this tree (2026-12-07, s06/pins-migration
//! off integration-next) and every module asserts against it instead of
//! writing its own copy: one literal, one place, one sweep.
//!
//! Counting operations are exact and stated per item. `lines().count()`
//! is Rust's `str::lines`: split on `\n`; a trailing newline adds no
//! empty line (a CRLF file yields the same count).
//!
//! This migration is a **re-derivation**, not a pure refactor: of the
//! 142 migrated references the independent review checked positionally,
//! 135 replaced a literal that no longer matched the tree (the old
//! expectations had drifted across merges). The pins below are the live
//! record, so those assertions now compare against one source instead
//! of a stale copy.

/// `kernel/src` census over every `*.rs` file below the directory,
/// walked recursively:
/// - `FILES`: entries whose extension is exactly `rs`;
/// - `LOC`: total `\n` bytes;
/// - `UNSAFE`: lines containing any of `unsafe fn`, `unsafe {`,
///   `unsafe impl` (a line counts once);
/// - `ASM`: lines containing `asm!` (a line counts once).
pub const KERNEL_SRC_FILES: usize = 252;
/* Re-aim (lane14): 177_259 -> 177_389, leo7 port (7a80412e9, f1518207c) merged after the pins migration; recount verified by independent walk of kernel/src */
/* Re-aim (architect, batch3): 177_389 -> 177_458, lane7 map_page_no_flush EDIT lock + L8 follow-ups (wc -l of kernel/src/**/*.rs) */
pub const KERNEL_SRC_LOC: usize = 177_458;
/* Re-aim (lane14): 846 -> 847, leo7 zero_owned_frame_4k unsafe block in mm::usercopy */
pub const KERNEL_SRC_UNSAFE: usize = 847;
pub const KERNEL_SRC_ASM: usize = 176;
pub const KERNEL_SRC: (usize, usize, usize, usize) = (
    KERNEL_SRC_FILES,
    KERNEL_SRC_LOC,
    KERNEL_SRC_UNSAFE,
    KERNEL_SRC_ASM,
);

/// The census above, computed live with the historical algorithm.
/// Assert `kernel_src() == KERNEL_SRC`: the constants are the single
/// record, never a second opinion.
pub fn kernel_src() -> (usize, usize, usize, usize) {
    let mut files = 0usize;
    let mut loc = 0usize;
    let mut unsafe_lines = 0usize;
    let mut asm_lines = 0usize;
    let mut stack = vec![crate::source_pins::repo_root().join("kernel/src")];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            if !p.extension().is_some_and(|x| x == "rs") {
                continue;
            }
            files += 1;
            let bytes = std::fs::read(&p).expect("rs unreadable");
            loc += bytes.iter().filter(|&&b| b == b'\n').count();
            for line in bytes.split(|&b| b == b'\n') {
                let has = |n: &[u8]| line.windows(n.len()).any(|w| w == n);
                if has(b"unsafe fn") || has(b"unsafe {") || has(b"unsafe impl") {
                    unsafe_lines += 1;
                }
                if has(b"asm!") {
                    asm_lines += 1;
                }
            }
        }
    }
    (files, loc, unsafe_lines, asm_lines)
}

/// Per-file `lines().count()` for files pinned by more than one module.
pub const SPACE_RS_LOC: usize = 19_296; // Re-aim (orch4-rewind): 19_244 -> 19_323 /* Re-aim (orch4-pmut): 19_296 -> 19_323 (sub-Untyped retype arm: +27 space.rs) */ (+52 rewind_childless_sub_untypeds + hooks) // Re-aim (orch4-l14): 19_225 -> 19_244 (+19 soak_untyped_watermarks, opt-in soak-counters) // Re-aim (orch4-dev): 19_122 -> 19_225 (+103 virtio_handle_names_live_entry + stale-handle gates)
/// `cap/space.rs`: occurrences of `unsafe {`.
pub const SPACE_RS_UNSAFE: usize = 28;
/// `cap/space.rs`: occurrences of `CDT.lock()`.
pub const SPACE_RS_CDT_LOCKS: usize = 46;
pub const CDT_RS_LOC: usize = 532;
pub const UNTYPED_RS_LOC: usize = 265; // Re-aim (orch4-rewind): 255 -> 265 (+10 UntypedMemory::rewind)
pub const CAP_MOD_RS_LOC: usize = 179;
pub const CAPABILITY_RS_LOC: usize = 685;
pub const CNODE_RS_LOC: usize = 248;
pub const TRANSFER_POLICY_RS_LOC: usize = 9;
pub const INIT_LOADER_RS_LOC: usize = 5_520;
pub const LIBVERIDIAN_SYSCALLS_RS_LOC: usize = 2_370; // Re-aim (p8): 2_367 -> 2_370 (+3 vcpu_run/vm_reset r8/r10 clobbers)
/// The harness's own `lib.rs`, including the `mod pins;` declaration.
pub const R01A_LIB_RS_LOC: usize = 32_268;
/// `lib.rs`: lines starting with `pub mod r_`.
pub const R01A_LIB_RS_MODS: usize = 1_254;

#[cfg(test)]
mod tests {
    #[test]
    fn census_is_live() {
        assert_eq!(super::kernel_src(), super::KERNEL_SRC);
    }
}
