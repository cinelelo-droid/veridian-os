//! Lane 8 Wave-6 (fresh verification of integrated tip `7635120f6`):
//! independent pins for the three Wave-6 production changes in scope.
//! Test-only: these pins observe production sources and exercise the
//! pure helpers the production doors call; they change no L1/L3/L7 code.
//!
//! (1) `SYS_TCB_CONFIGURE` entry-window admission (Lane 3, merge
//! `39ebbc0d2`): the `vspace_thread_admission` guard taken at the door
//! is balanced on every exit — between the successful `begin` and the
//! `end` there is exactly the read-only `inspect_page` walk and no
//! early `return u64::MAX` leak path (the single refusal return sits
//! in the `!begin` branch, before any count is taken). Failure order
//! is unchanged: validate -> auto-provision/commit (Lane 3 pin).
//! Admitted path: guest init links at `0x400000` in an `R E` PT_LOAD
//! (`init/linker.ld`); the kernel ELF loader maps text pages
//! USER+present+accessed with NX only when `PF_X` is absent, and
//! `map_page` creates intermediate levels with `TABLE_FLAGS`
//! (present|writable|user|accessed, no NX) — so every walked level of
//! the init entry page is present+user+executable and
//! `exec_window_for_pte_walk` admits it. Pinned behaviorally through
//! the production helpers over `TABLE_FLAGS`-shaped levels.
//!
//! (2) Heap-once VFS construction (Lane 1, merge `e589b2842`):
//! `INIT_HEAP_READY.swap(true, ..)` in `init_heap_once` is safe
//! against concurrent callers only because there is exactly one call
//! site (`boot_vfs_server`, itself called exactly once from
//! `sender_loop`) and because allocations serialize on the
//! `LockedHeap` mutex held across `init_heap`. Both counts are pinned
//! here so a future second caller fails this suite loudly. A failed
//! configure closure maps to `StepOutcome::Failed` -> `Fallback`,
//! and the post-seam steps stay `SeamBlocked` in the guest executor,
//! so `Ready` (and thus `Route::Server`) is unreachable on this build
//! (`GUEST_TRANSPORT_PRESENT` is also `false`).
//!
//! (3) Stored-plan usercopy capacity (Lane 7, merge `e8a213cb5`):
//! `MAX_VSPACE_PLAN_CHUNKS` is 8; the sole production caller of
//! `copy_to_user_in_vspace` is `write_recv_output_to_vspace`, passing
//! `size_of::<RecvOutput>()` = 128 bytes (5 scalar `u64` fields +
//! `words[8]` + `cap_slots[3]`, all `u64`), which spans at most 2
//! page chunks at any alignment — so the capacity `BufferOverrun`
//! (there is no distinct `PlanOverflow` variant) is unreachable from
//! production. Also tightens the Wave-5 source pin: pass-2a
//! `validate_vspace_plan` is positioned before the first write.
//!
//! (4) Integrator-flagged caveat (Wave-6 pin update `9923f06fb`): the
//! production-only `VfsError` sweep stops at `#[cfg(test)] mod tests`;
//! pinned here that the test module is terminal in every
//! `veridian-vfs-core` source file (no production code after it can
//! escape the sweep).

use crate::init_vfs_boot::{
    BootState, GUEST_TRANSPORT_PRESENT, Route, Step, StepOutcome, advance, guest_route,
};
use crate::mm::address::{DIRECT_MAP_OFFSET, PAGE_SIZE};
use crate::mm::usercopy::{MAX_VSPACE_PLAN_CHUNKS, UserCopyError, build_vspace_plan};
use crate::source_pins;
use crate::spawn::{
    PTE_NO_EXECUTE, PTE_PRESENT, PTE_USER, exec_window_for_pte_walk, validate_entry_mapped,
};

/// Byte window of `src` starting at `needle`, for order pins.
fn arm_window<'a>(src: &'a str, needle: &str, end_needle: &str) -> &'a str {
    let start = src.find(needle).expect("arm anchor must exist");
    let rest = &src[start..];
    let end = rest
        .find(end_needle)
        .expect("arm end anchor must exist after arm start");
    &rest[..end]
}

// ---------------------------------------------------------------------
// (1) SYS_TCB_CONFIGURE admission guard balance + admitted path
// ---------------------------------------------------------------------

/// Guard balance: one begin/end pair per walk in the arm (two since
/// the wave-7 pre-commit re-walk; pair-2 balance and divergence
/// behaviour are pinned by the proc6 tests in
/// `spawn_validation_tests.rs`); the only `return u64::MAX` between
/// the first pair is the `!begin` refusal (no count
/// taken on that path); between the walk and `end` there is no return
/// at all, so no exit can leak a `thread_admissions` count. The guard
/// is also released before the pure validation over the copied levels.
#[test]
fn wave6_configure_guard_balanced_no_leak_exit_pin() {
    let src = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let arm = arm_window(&src, "SYS_TCB_CONFIGURE =>", "SYS_TCB_START =>");
    let begin = "vspace_thread_admission_begin(vspace_root)";
    let end = "vspace_thread_admission_end(vspace_root)";
    assert_eq!(
        arm.matches(begin).count(),
        2,
        "one admission begin per walk (first walk + wave-7 re-walk)"
    );
    assert_eq!(
        arm.matches(end).count(),
        2,
        "one admission end per walk (first walk + wave-7 re-walk)"
    );
    let begin_at = arm.find(begin).expect("begin must exist");
    let end_at = arm.find(end).expect("end must exist");
    assert!(begin_at < end_at, "end must follow begin");
    let seg = &arm[begin_at..end_at];
    assert_eq!(
        seg.matches("return u64::MAX").count(),
        1,
        "the only early return inside the guard segment is the !begin refusal"
    );
    let inspect_at = seg
        .find("let inspection = PageTableManager::new_for_process(vspace_root)")
        .expect("walk must sit between begin and end");
    assert!(
        seg.find("return u64::MAX").expect("refusal return") < inspect_at,
        "refusal return precedes the walk (begin took no count)"
    );
    assert!(
        !seg[inspect_at..].contains("return"),
        "no return between the walk and admission end (no leaked count)"
    );
    let val_at = arm
        .find("spawn::validate_entry_mapped(")
        .expect("entry validation must follow the guard");
    assert!(
        end_at < val_at,
        "guard released on copied levels before pure validation"
    );
}

/// Admitted path for the guest init entry: `TABLE_FLAGS`-shaped
/// intermediate levels (present|writable|user|accessed) over a
/// user+executable leaf admit both the literal `0x400000` aux-thread
/// entry used in `init/src/main.rs` and the linked `_start`
/// (`0x40e9d0` in the release ELF built from this tip).
#[test]
fn wave6_guest_init_entry_0x400000_admitted_pin() {
    const WRITABLE: u64 = 1 << 1;
    const ACCESSED: u64 = 1 << 5;
    let table = PTE_PRESENT | PTE_USER | WRITABLE | ACCESSED;
    let leaf = PTE_PRESENT | PTE_USER | ACCESSED;
    assert_eq!(table & PTE_NO_EXECUTE, 0, "intermediate levels carry no NX");
    let levels = [table, table, table, leaf];
    for entry in [0x400000u64, 0x40e9d0] {
        let window = exec_window_for_pte_walk(entry, &levels)
            .unwrap_or_else(|| panic!("init entry {entry:#x} must admit over user+exec walk"));
        assert!(window.covers(entry), "derived window must cover {entry:#x}");
        assert_eq!(window.base, entry & !(0xfffu64), "window is the entry page");
        assert_eq!(window.len, 0x1000, "window is one 4 KiB page");
        assert_eq!(
            validate_entry_mapped(entry, &[window]),
            Ok(()),
            "production admission must accept the init entry page"
        );
    }
    // Linker base + segment permissions, and the loader flag rule that
    // makes the text leaf user+executable (NX only without PF_X).
    let linker = source_pins::read_anchor("init/linker.ld");
    assert!(
        linker.contains(". = 0x400000;"),
        "init image base must stay 0x400000"
    );
    assert!(
        linker.contains("text PT_LOAD FLAGS(5)"),
        "text PT_LOAD must stay R+E (FLAGS(5))"
    );
    let elf = source_pins::read_anchor("kernel/src/loader/elf.rs");
    assert!(
        elf.contains("PageFlags::USER | PageFlags::PRESENT | PageFlags::ACCESSED"),
        "ELF segment pages must always map USER+present+accessed"
    );
    let nx_gate = elf
        .find("(p_flags & PF_X) == 0")
        .expect("NX must be gated on PF_X absence");
    let nx_set = elf[nx_gate..]
        .find("flags.union(PageFlags::NO_EXECUTE)")
        .expect("NX set must follow the PF_X gate");
    assert!(nx_gate < nx_gate + nx_set, "NX only when PF_X absent");
}

// ---------------------------------------------------------------------
// (2) Heap-once: single call site + failure stays Conditional
// ---------------------------------------------------------------------

/// Concurrency proof by enumeration: `boot_vfs_server` has exactly
/// one call site and `init_heap_once` exactly one, so no second
/// thread can race the `swap(true)` guard at the boot moment; the
/// single `init_heap` call matches the `llm_agent`/`vision_agent`
/// shape (separate ELFs in separate vspaces, own allocator globals).
#[test]
fn wave6_heap_once_has_single_call_site_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    assert_eq!(
        main.matches("fn boot_vfs_server()").count(),
        1,
        "one boot executor definition"
    );
    assert_eq!(
        main.matches("boot_vfs_server();").count(),
        1,
        "exactly one boot_vfs_server call site (single-threaded boot moment)"
    );
    assert_eq!(
        main.matches("fn init_heap_once()").count(),
        1,
        "one heap-once helper"
    );
    assert_eq!(
        main.matches("init_heap_once();").count(),
        1,
        "heap helper called only from the boot executor"
    );
    assert_eq!(
        main.matches("libveridian::allocator::init_heap(").count(),
        1,
        "exactly one allocator init in the init binary"
    );
    assert!(
        main.contains("INIT_HEAP_READY.swap(true, Ordering::AcqRel)"),
        "the AtomicBool swap guard must stay the once mechanism"
    );
}

/// Construction failure leaves no partial Ready: the configure
/// closure's error maps to `Failed` (state machine `Fallback`), and
/// the post-seam grant/ready steps stay hard-wired `SeamBlocked`
/// in the guest executor (SpawnTask landed wave32; grant/ready
/// remain behind the B2/B4 seam).
#[test]
fn wave6_vfs_construction_failure_stays_conditional_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let body = arm_window(&main, "fn boot_vfs_server()", "fn sender_loop(");
    assert!(
        body.contains("if configured.is_ok()"),
        "construction outcome must gate on the configure closure result"
    );
    assert!(
        body.contains("StepOutcome::Failed"),
        "configure failure must map to Failed, never Ok"
    );
    assert!(
        body.contains("Step::GrantShellCap => {")
            && body.contains("Step::MarkReady => StepOutcome::Ok"),
        "grant/ready steps landed in the guest executor (wave39; refusal falls back to SeamBlocked)"
    );
    // Pure state-machine consequence (production vfs_boot logic).
    assert!(GUEST_TRANSPORT_PRESENT, "transport seam B2 cleared wave39");
    let failed = advance(
        BootState::EndpointReady,
        Step::ConstructServer,
        StepOutcome::Failed,
    );
    assert_eq!(failed, BootState::Fallback(Step::ConstructServer));
    assert_eq!(guest_route(failed), Route::Conditional);
    // Fallback is terminal: no later Ok resurrects the plan.
    assert_eq!(
        advance(failed, Step::SpawnTask, StepOutcome::Ok),
        BootState::Fallback(Step::ConstructServer)
    );
    assert_eq!(guest_route(BootState::Ready), Route::Server, "ready route flips to Server once grant lands (wave39)");
}

// ---------------------------------------------------------------------
// (3) Stored-plan capacity vs the sole production caller
// ---------------------------------------------------------------------

/// Capacity coverage: plan capacity is 8 chunks; a 128-byte
/// `RecvOutput` at the worst page offset spans 2 chunks, so the
/// capacity `BufferOverrun` cannot be reached by the sole production
/// caller (which passes `size_of::<RecvOutput>()`). The 128-byte
/// claim is re-derived from the production struct fields.
#[test]
fn wave6_stored_plan_capacity_covers_sole_caller_pin() {
    assert_eq!(MAX_VSPACE_PLAN_CHUNKS, 8, "stored-plan capacity canon");
    let identity = |vaddr: u64| Some(vaddr);
    let worst = build_vspace_plan(0x1fff, 128, PAGE_SIZE, DIRECT_MAP_OFFSET, &identity)
        .expect("128B at offset 4095 must fit the plan");
    assert_eq!(worst.chunks().len(), 2, "worst straddle is two chunks");
    let aligned = build_vspace_plan(0x1000, 128, PAGE_SIZE, DIRECT_MAP_OFFSET, &identity)
        .expect("aligned 128B must fit the plan");
    assert_eq!(aligned.chunks().len(), 1);

    // Re-derive 128 from the production abi struct: 5 scalar u64
    // fields + words[8] + cap_slots[3], all u64, #[repr(C)].
    let abi = source_pins::read_anchor("kernel/src/syscall/abi.rs");
    let start = abi
        .find("pub(crate) struct RecvOutput {")
        .expect("RecvOutput struct must exist");
    let rest = &abi[start..];
    let close = rest.find("\n}\n").expect("struct must close");
    let body = &rest[..close];
    let scalars = body.matches(": u64,").count();
    assert_eq!(scalars, 5, "sender_tid/label/length/badge/extra_caps_count");
    assert!(body.contains("words: [u64; 8]"), "words must stay [u64; 8]");
    assert!(
        body.contains("cap_slots: [u64; 3]"),
        "cap_slots must stay [u64; 3]"
    );
    assert_eq!((scalars + 8 + 3) * 8, 128, "RecvOutput is 128 bytes");

    // Sole production caller enumeration over the helper module.
    let helpers = source_pins::read_anchor("kernel/src/syscall/helpers.rs");
    assert_eq!(
        helpers.matches("copy_to_user_in_vspace(").count(),
        1,
        "exactly one in-VSpace copy call site in helpers"
    );
    let caller = arm_window(
        &helpers,
        "pub(crate) fn write_recv_output_to_vspace(",
        "pub(super) fn write_fault_snapshot_output(",
    );
    assert!(
        caller.contains("core::mem::size_of::<RecvOutput>()"),
        "sole caller must pass the fixed 128-byte RecvOutput length"
    );
    assert!(
        caller.contains("copy_to_user_in_vspace(vspace_root, user_ptr, bytes)"),
        "sole call must forward the RecvOutput bytes unchanged"
    );

    // Ordering tightening over the Wave-5 pin: pass-2a re-validation
    // is positioned before the first byte write.
    let usercopy = source_pins::read_anchor("kernel/src/mm/usercopy.rs");
    let copy_body = arm_window(
        &usercopy,
        "pub fn copy_to_user_in_vspace(",
        "pub fn validate_user_window",
    );
    let validate_at = copy_body
        .find("validate_vspace_plan(&plan")
        .expect("pass-2a re-validation must exist");
    let write_at = copy_body
        .find("copy_nonoverlapping")
        .expect("pass-2b write must exist");
    assert!(
        validate_at < write_at,
        "stored plan must be re-validated before any byte is written"
    );
    // A 9-chunk copy still fails closed, now with the distinct
    // PlanOverflow variant (wave-7 Lane 7 split it from BufferOverrun).
    let over = build_vspace_plan(
        0x1000,
        (MAX_VSPACE_PLAN_CHUNKS + 1) * PAGE_SIZE as usize,
        PAGE_SIZE,
        DIRECT_MAP_OFFSET,
        &identity,
    )
    .unwrap_err();
    assert_eq!(over, UserCopyError::PlanOverflow);
    assert_ne!(over, UserCopyError::BufferOverrun);
}

// ---------------------------------------------------------------------
// (4) Wave-4 sweep caveat: terminal #[cfg(test)] mod tests
// ---------------------------------------------------------------------

/// The production-only VfsError sweep stops scanning at
/// `#[cfg(test)] mod tests`; this pin proves that module is terminal
/// in every `veridian-vfs-core` file, so no production code after it
/// can escape the sweep (integrator caveat on `9923f06fb`).
#[test]
fn wave6_vfs_sweep_test_mod_is_terminal_pin() {
    let dir = source_pins::repo_root().join("crates/veridian-vfs-core/src");
    let mut files = 0usize;
    let mut with_test_mod = 0usize;
    let entries = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("wave6 pin: cannot read {}: {e}", dir.display()));
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        files += 1;
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("wave6 pin: cannot read {}: {e}", path.display()));
        let Some(mod_at) = text.rfind("\nmod tests {") else {
            continue;
        };
        with_test_mod += 1;
        // Every column-0 line after the test module opens must be its
        // closing brace (test items are indented inside the module).
        let tail = &text[mod_at + 1..];
        let col0: Vec<&str> = tail
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with(|c: char| c.is_whitespace()))
            .collect();
        assert_eq!(
            col0,
            vec!["mod tests {", "}"],
            "test module must be terminal in {}",
            path.display()
        );
    }
    assert!(files >= 15, "sweep must cover the whole vfs-core crate");
    assert!(with_test_mod >= 15, "terminal check must cover the crate");
}
