//! Lane-04 (linux-boot) — kernel-stack-slot headroom guard.
//!
//! The durable `recv-stale residue rx=6 zeroed frame` / "Failed to
//! register!" root cause, pinned against regression (ported from
//! lane/03-proc-ipc commit 5205ddb, which fixed the same signature):
<<<<<<< HEAD
//! `KERNEL_STACKS` is one strided static array (`[StackPage;
//! MAX_THREADS]`); since lane-06 every slot carries a 4 KiB unmapped
//! guard band below its usable bytes, and a blocked
=======
//! `KERNEL_STACKS` is ONE contiguous static array (`[StackPage;
//! MAX_THREADS]`) with no guard pages between slots, and a blocked
>>>>>>> ff944847a (merge(lane03): sync to integration fc3b4b3 + argv handoff for run <name> <args>)
//! thread's parked `SyscallFrame` lives at `kernel_stack_top - 0x80` —
//! the last 128 bytes of its own slot, which is also the FIRST memory a
//! downward underflow on the neighbouring (higher-indexed) slot touches.
//!
//! On the debug build the SYS_TCB_CREATE chain (dispatch ~76 KiB +
//! `create_managed_user_thread` ~22 KiB + `alloc_slot` ~21 KiB + `Tcb`
//! construction ~10 KiB ≈ 130 KiB) exceeded the previous 128 KiB slot
//! during the late agent spawns and zeroed the neighbour's parked frame.
//! The wiped frame (`rax = 0`, `user_rip = 0`) made a live
//! `BlockedOnReceive` registry waiter fail `recv_wait_frame_live`, and
//! the SYS_CALL stale-pop repair's unconditional re-link rebuilt the
//! poisoned head every call — the observed durable residue loop.
//!
//! The fix raises each slot to 256 KiB (~2x the measured worst chain).
<<<<<<< HEAD
//! These source gates pin the slot size, the strided guard-banded
//! layout (the property that converts a neighbour-slot underflow into a
//! #PF on the slot's own guard), and the frame-at-slot-top contract so
//! a future "optimisation" cannot silently reintroduce the underflow.
=======
//! These source gates pin the slot size, the contiguous-array layout
//! (the property that makes neighbour slots the underflow target), and
//! the frame-at-slot-top contract so a future "optimisation" cannot
//! silently reintroduce the underflow.
>>>>>>> ff944847a (merge(lane03): sync to integration fc3b4b3 + argv handoff for run <name> <args>)
//!
//! Source gates only: `sched/scheduler.rs` is not `#[path]`-mounted into
//! this host crate (the sched facade models its IPC surface), so the
//! constants are asserted on the production file itself — the same
//! `kernel_src` pattern used by the sec13/sec15 source-gate tests.

fn kernel_src(rel: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../../src/{}",
        env!("CARGO_MANIFEST_DIR"),
        rel
    ))
    .unwrap_or_else(|e| panic!("read {rel}: {e}"))
}

/// Evaluate the `STACK_SIZE` const expression: accepts `N * 1024` or a
/// plain decimal literal.
fn stack_size_bytes(src: &str) -> usize {
    let marker = "pub const STACK_SIZE: usize =";
    let at = src
        .find(marker)
        .unwrap_or_else(|| panic!("sched/scheduler.rs must define {marker}"));
    let expr_end = src[at + marker.len()..]
        .find(';')
        .map(|i| at + marker.len() + i)
        .unwrap_or_else(|| panic!("{marker} <expr>; must terminate"));
    let expr = src[at + marker.len()..expr_end].trim();
    // `N * 1024` (the documented KiB form) or a bare byte count.
    if let Some((lhs, rhs)) = expr.split_once('*') {
        lhs.trim()
            .parse::<usize>()
            .and_then(|l| rhs.trim().parse::<usize>().map(|r| l * r))
            .unwrap_or_else(|_| panic!("unparseable STACK_SIZE expr: {expr}"))
    } else {
        expr.trim_end_matches("usize")
            .trim()
            .parse::<usize>()
            .unwrap_or_else(|_| panic!("unparseable STACK_SIZE expr: {expr}"))
    }
}

/// The regression pin: 256 KiB is the measured ~2x headroom over the
/// deepest observed chain (~130 KiB through SYS_TCB_CREATE on the debug
/// build). Anything smaller reopens the neighbouring-slot frame wipe.
#[test]
fn kernel_stack_slot_has_256kib_headroom() {
    let src = kernel_src("sched/scheduler.rs");
    let size = stack_size_bytes(&src);
    assert!(
        size >= 256 * 1024,
        "STACK_SIZE regressed to {size} bytes — the debug SYS_TCB_CREATE \
         chain (~130 KiB) underflows anything < its depth and wipes the \
         lower neighbour's parked SyscallFrame at kernel_stack_top - 0x80"
    );
}

<<<<<<< HEAD
/// The structural contract, updated for lane-06 guard pages:
/// `KERNEL_STACKS` stays one strided `[StackPage; MAX_THREADS]` static,
/// but every slot now opens with a 4 KiB guard band that
/// `mm::stack_guard::install` unmaps — slot N's underflow faults on its
/// OWN band instead of landing in slot N-1's top page. The usable depth
/// (`bytes: [u8; STACK_SIZE]`, 256 KiB) is unchanged on purpose: the
/// headroom pin above is calibrated for the guarded layout.
#[test]
fn kernel_stacks_layout_is_strided_and_guarded() {
    let src = kernel_src("sched/scheduler.rs");
    assert!(
        src.contains("static mut KERNEL_STACKS: [StackPage; MAX_THREADS]"),
        "KERNEL_STACKS layout changed — if slots are no longer one array, \
         revisit lane04_kernel_stack::kernel_stack_slot_has_256kib_headroom"
    );
    // StackPage: [guard band][usable STACK_SIZE], page-aligned.
    assert!(
        src.contains("struct StackPage") && src.contains("bytes: [u8; STACK_SIZE]"),
        "StackPage no longer wraps [u8; STACK_SIZE] — the usable-depth \
         contract (one stack per array element) is broken"
    );
    assert!(
        src.contains("_guard: [u8; KERNEL_STACK_GUARD_SIZE]"),
        "StackPage lost its guard band — slot N's underflow re-opens the \
         lane-04 neighbour-frame wipe (guard must precede `bytes`)"
    );
    assert!(
        src.contains("align(4096)"),
        "StackPage lost page alignment — the guard band would no longer \
         be exactly one unmapped page per slot"
    );
    assert!(
        src.contains("offset_of!(StackPage, _guard) == 0"),
        "the guard band is no longer the first field — underflow now \
         lands in usable bytes before the guard"
    );
    assert!(
        src.contains("kernel_stack_guard_table"),
        "the KERNEL_STACKS guard table for mm::stack_guard::install was \
         removed — the bands exist but nothing unmaps them"
=======
/// The structural hazard that makes slot size a correctness property:
/// `KERNEL_STACKS` stays one contiguous `[StackPage; MAX_THREADS]`
/// static with NO guard pages, so slot N's underflow lands in slot N-1's
/// top page. If a future change adds guard pages (or sparse allocation)
/// this test must be revisited — the headroom pin above is calibrated
/// for the contiguous layout.
#[test]
fn kernel_stacks_layout_is_contiguous_and_unguarded() {
    let src = kernel_src("sched/scheduler.rs");
    assert!(
        src.contains("static mut KERNEL_STACKS: [StackPage; MAX_THREADS]"),
        "KERNEL_STACKS layout changed — if slots are no longer contiguous, \
         revisit lane04_kernel_stack::kernel_stack_slot_has_256kib_headroom"
    );
    // StackPage is the per-slot wrapper: [u8; STACK_SIZE] aligned.
    assert!(
        src.contains("struct StackPage") && src.contains("bytes: [u8; STACK_SIZE]"),
        "StackPage no longer wraps [u8; STACK_SIZE] — the slot geometry \
         assumption (one stack per array element) is broken"
>>>>>>> ff944847a (merge(lane03): sync to integration fc3b4b3 + argv handoff for run <name> <args>)
    );
}

/// The underflow victim contract: `kernel_stack_top(idx)` must remain
/// `slot_base + STACK_SIZE`, i.e. the parked `SyscallFrame` at
/// `top - 0x80` occupies the LAST bytes of the slot — exactly where a
/// neighbour's downward underflow lands first. If the frame ever moved
/// off the top (or stacks grew up), the stale-pop forensics change and
/// this pin must move with them.
#[test]
fn kernel_stack_top_is_slot_base_plus_size() {
    let src = kernel_src("sched/scheduler.rs");
    let body_at = src
        .find("fn get_kernel_stack_top")
        .unwrap_or_else(|| panic!("sched/scheduler.rs must define get_kernel_stack_top"));
    let body = &src[body_at..body_at + 400];
    assert!(
        body.contains("STACK_SIZE as u64"),
        "kernel_stack_top no longer derives from the slot base + \
         STACK_SIZE — the frame-at-top adjacency that 256 KiB guards \
         has moved; revisit the headroom pin"
    );
}

/// The compile-time floor must stay wired: `STACK_SIZE >=
/// R01E_MIN_STACK_BYTES` is the machine-checked lower bound; this source
/// gate keeps the assertion present so the 256 KiB pin cannot be
/// silently bypassed by shrinking both constants together.
#[test]
fn min_stack_compile_assertion_present() {
    let src = kernel_src("sched/scheduler.rs");
    assert!(
        src.contains("R01E_MIN_STACK_BYTES")
            && src.contains("STACK_SIZE >= R01E_MIN_STACK_BYTES"),
        "the compile-time STACK_SIZE floor (R01E_MIN_STACK_BYTES) was \
         removed — the headroom contract now rests only on this test"
    );
}
