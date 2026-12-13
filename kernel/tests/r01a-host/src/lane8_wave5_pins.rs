//! Lane 8 Wave-5 (fresh verification of integrated tip `9ee3371b7`):
//! independent pins for the three Wave-5 production changes in scope.
//! Test-only: these pins observe production sources and exercise the
//! pure helpers the production doors call; they change no L1/L3/L7 code.
//!
//! (1) VFS boot seam safety (Lane 1, merge `54c1376cd`):
//! * source pin: the `boot_vfs_server` executor in `init/src/main.rs`
//!   contains no blocking, spinning, or halting call (no yield loop,
//!   no IPC recv/send/wait, no fault trigger); every seam stop takes
//!   the `Fallback` print-and-return path, and boot continues to
//!   Phase 9 after the call;
//! * source pin: endpoint-retype failure (`u64::MAX`) maps to
//!   `StepOutcome::Failed`, which the state machine records as
//!   `Fallback(RetypeEndpoint)` — the non-fatal path;
//! * behavioral: slot `12` (shell cspace) and slots `2100`/`2101`
//!   (init root) are disjoint from the slot-canon sets pinned by
//!   `tools/check-cspace-slots.sh` (S1 bootstrap slots, the ADR-0005
//!   pool, S2 child slots) and from the shell root block
//!   (`2000..=2093`) and shell-cspace occupants (`0, 10, 11`).
//!
//! (2) `SYS_TCB_CREATE` cap-only admission (Lane 3, merge `f071b5633`):
//! * behavioral: the exact door pair — WRITE TCB authority plus the
//!   `CNode`/`CapRights::ALL` root `create_root_cspace` mints — passes
//!   `validate_caps`;
//! * source pins: `current_cspace_root` checks only the CNode type
//!   (helpers), so the door's `validate_caps` over BOTH caps is the
//!   rights leg, positioned after the WRITE `lookup_typed_cptr` and
//!   before `create_managed_user_thread`; inside that funnel the
//!   first commit is the `alloc_slot()` claim, so a door refusal
//!   allocates nothing (no slot, no admission, no bind).
//!
//! (3) `copy_to_user_in_vspace` two-pass copy (Lane 7, merge
//! `c80e81757`):
//! * source pin: production pass 1 (`validate_vspace_copy`) precedes
//!   every `copy_nonoverlapping` write in `copy_to_user_in_vspace`;
//! * source pin: both production callers of
//!   `write_recv_output_to_vspace` (SYS_CALL fastpath and SYS_REPLY_RECV)
//!   invoke it inside `with_tcb_mut(peer_idx, ...)` — the peer THREADS
//!   lock — with the `Ready` publish after the copy in the same closure;
//! * behavioral re-pin: a middle-page fault is `BufferOverrun` (first
//!   page `Unmapped`) through the production helpers, so the torn-write
//!   regression stays closed.

use super::init_vfs_boot::{CPTR_VFS_ENDPOINT, CPTR_VFS_TCB, SHELL_VFS_ENDPOINT_SLOT};
use crate::cap::capability::{CapRights, CapType, Capability};
use crate::mm::address::{DIRECT_MAP_OFFSET, PAGE_SIZE};
use crate::mm::usercopy::{UserCopyError, validate_vspace_copy};
use crate::source_pins;
use crate::spawn::{SpawnError, validate_caps};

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
// (1) VFS boot seam safety
// ---------------------------------------------------------------------

/// The guest executor must never block, spin, or halt on a seam stop:
/// its body holds no yield/recv/send/wait/fault call, and the Fallback
/// arm prints and returns.
#[test]
fn wave5_vfs_executor_never_blocks_spins_or_halts_pin() {
    let src = source_pins::read_anchor("init/src/main.rs");
    let body = arm_window(&src, "fn boot_vfs_server()", "fn sender_loop");
    assert!(
        body.contains("StepOutcome::SeamBlocked"),
        "seam arm must report SeamBlocked, not attempt the step"
    );
    assert!(
        body.contains("BootState::Fallback(stopped)"),
        "executor must branch on Fallback"
    );
    assert!(
        body.contains("\n            return;\n"),
        "Fallback arm must return from the executor (boot continues)"
    );
    for forbidden in [
        "yield_now",
        "loop {",
        "recv_word",
        "send_words",
        "sys_wait",
        "trigger_fault",
        "recovery_spin",
    ] {
        assert!(
            !body.contains(forbidden),
            "VFS boot executor must never call {forbidden}"
        );
    }
}

/// Endpoint retype failure is the non-fatal first-step stop: `u64::MAX`
/// maps to `Failed`, the Fallback print names the retype step, and the
/// caller proceeds into Phase 9 with no intervening spin.
#[test]
fn wave5_vfs_retype_failure_nonfatal_and_boot_continues_pin() {
    let src = source_pins::read_anchor("init/src/main.rs");
    let body = arm_window(&src, "fn boot_vfs_server()", "fn sender_loop");
    assert!(
        body.contains("retype_endpoint(vfs_boot::CPTR_VFS_ENDPOINT) == u64::MAX"),
        "retype outcome must test the u64::MAX failure sentinel"
    );
    assert!(
        body.contains("Step::RetypeEndpoint => \"endpoint retype\\n\""),
        "Fallback print must name the retype stop"
    );
    let sender = &src[src.find("fn sender_loop").expect("sender_loop exists")..];
    let call_at = sender
        .find("boot_vfs_server();")
        .expect("boot call site exists in sender_loop");
    // Wave47: the interactive path (keyboard/shmem/console/shell/VFS)
    // runs before the remaining validations, so Phase 9 no longer
    // immediately follows the VFS boot call. The non-fatal contract
    // is unchanged: boot_vfs_server returns into sender_loop, the
    // remaining validations run, and Phase 9 is reached after them.
    let after = &sender[call_at..];
    let fastpath_at = after
        .find("validate_fastpath_ipc()")
        .expect("validations continue after VFS boot");
    let phase9_at = after
        .find("[init-tx] sender online")
        .expect("boot must continue to Phase 9 after boot_vfs_server returns");
    assert!(
        fastpath_at < phase9_at,
        "remaining validations run between VFS boot and Phase 9"
    );
}

/// Slots 12/2100/2101 sit outside every slot-canon set and outside the
/// shell occupants/blocks they must not collide with. (The gate script
/// pins S1/S2/S3/pool values; these are the VFS values it does not pin,
/// following the single-source carve-out documented in vfs_boot.rs.)
#[test]
fn wave5_vfs_slots_disjoint_from_canon_shell_block_and_occupants() {
    assert_eq!((CPTR_VFS_TCB, CPTR_VFS_ENDPOINT, SHELL_VFS_ENDPOINT_SLOT), (2100, 2101, 12));
    // S1 bootstrap slots and the ADR-0005 grant pool (root cnode).
    for canon_root in [0u64, 1, 2, 3, 30, 24, 25, 26, 27, 28] {
        assert_ne!(CPTR_VFS_TCB, canon_root);
        assert_ne!(CPTR_VFS_ENDPOINT, canon_root);
    }
    // S2 child-cspace slots (loader canon) — slot 12 is none of these.
    for canon_child in [0u64, 1, 2, 3, 256, 272, 288, 320] {
        assert_ne!(SHELL_VFS_ENDPOINT_SLOT, canon_child);
    }
    // Shell root block in main.rs: code base 2010 (10 pages), rodata
    // base 2030 (64 pages, last slot 2093). 2100/2101 clear it and fit
    // the radix-12 root cnode (slots 0..=4095).
    assert!(CPTR_VFS_TCB > 2030 + 64);
    assert!(CPTR_VFS_ENDPOINT < 4096);
    // Shell cspace is radix 6 (0..=63); occupants today are self (0)
    // and the CHILD_SRV wait/signal pair (10/11).
    assert!(SHELL_VFS_ENDPOINT_SLOT < 64);
    for occupied in [0u64, 10, 11] {
        assert_ne!(SHELL_VFS_ENDPOINT_SLOT, occupied);
    }
}

// ---------------------------------------------------------------------
// (2) SYS_TCB_CREATE cap-only admission
// ---------------------------------------------------------------------

/// Admitted path: the door pair in production shape (WRITE TCB
/// authority, ALL-rights CNode root) passes cap admission.
#[test]
fn wave5_tcb_create_door_pair_shape_admitted() {
    let tcb_cap = Capability::new(CapType::Tcb, CapRights::WRITE, 0x1001);
    let root_cap = Capability::new(CapType::CNode, CapRights::ALL, 0x42);
    assert_eq!(
        validate_caps(&[tcb_cap, root_cap]),
        Ok(()),
        "production door pair must be admitted"
    );
}

/// The rights leg lives at the door: `current_cspace_root` checks only
/// the CNode type, the TCB authority is WRITE-checked by
/// `lookup_typed_cptr`, and `validate_caps` over BOTH caps runs after
/// both lookups and before managed-thread creation (allocation).
#[test]
fn wave5_tcb_create_rights_leg_at_door_before_alloc_pin() {
    let helpers = source_pins::read_anchor("kernel/src/syscall/helpers.rs");
    assert!(
        helpers.contains("root.cap_type != CapType::CNode"),
        "current_cspace_root must type-check the root"
    );
    let src = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let arm = arm_window(&src, "SYS_TCB_CREATE =>", "SYS_PROCESS_EXIT =>");
    let write_at = arm
        .find("CapType::Tcb, CapRights::WRITE")
        .expect("TCB authority WRITE lookup must exist in the arm");
    let val_at = arm
        .find("spawn::validate_caps(&[tcb_cap.clone(), cspace_root.clone()])")
        .expect("door must validate both carried caps");
    let create_at = arm
        .find("create_managed_user_thread(")
        .expect("door must create the managed thread after admission");
    assert!(
        write_at < val_at && val_at < create_at,
        "order must be WRITE lookup < cap admission < creation (allocation)"
    );
    let refuse_at = arm[val_at..]
        .find("return u64::MAX")
        .expect("cap refusal must fail closed");
    assert!(
        arm[..=val_at + refuse_at].contains("err.reason()"),
        "cap refusal must report the spn- reason before failing closed"
    );
}

/// Inside the creation funnel the first commit is the slot claim, so a
/// refusal before the call allocates nothing. The managed thread is
/// created Inactive (no entry evidence exists at CREATE).
#[test]
fn wave5_managed_creation_first_commit_is_slot_claim_pin() {
    let src = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let body = arm_window(
        &src,
        "pub fn create_managed_user_thread(",
        "pub fn with_tcb_mut",
    );
    let alloc_at = body.find("alloc_slot()").expect("slot claim must exist");
    let begin_at = body
        .find("vspace_thread_admission_begin")
        .expect("admission begin must exist");
    let store_at = body
        .find("*THREADS[idx].lock() = Some")
        .expect("thread store must exist");
    assert!(
        begin_at < alloc_at && alloc_at < store_at,
        "admission < slot claim < thread store: the claim is the first commit"
    );
    assert!(
        body.contains("ThreadState::Inactive"),
        "managed threads are created Inactive (RSI is arg0, not an entry)"
    );
    assert!(
        body.contains("tcb.set_cspace(cspace_root)"),
        "the validated root is the cap installed on the child"
    );
}

// ---------------------------------------------------------------------
// (3) copy_to_user_in_vspace two-pass copy
// ---------------------------------------------------------------------

/// Production order (wave-6 stored-plan shape, integrator-updated):
/// pass 1 builds the bounded plan and pass 2a re-validates it, both
/// before the first byte write; execution consumes the stored plan
/// verbatim and never re-walks/re-translates.
#[test]
fn wave5_usercopy_validate_pass_precedes_any_write_pin() {
    let src = source_pins::read_anchor("kernel/src/mm/usercopy.rs");
    let body = arm_window(
        &src,
        "pub fn copy_to_user_in_vspace(",
        "pub fn validate_user_window",
    );
    let build_at = body
        .find("build_vspace_plan(")
        .expect("pass-1 stored-plan build must exist");
    let write_at = body
        .find("copy_nonoverlapping")
        .expect("pass-2 write must exist");
    assert!(
        build_at < write_at,
        "the stored plan must be built before any byte is written"
    );
    assert!(
        body.contains("validate_vspace_plan(&plan"),
        "pass 2a must re-validate the stored plan before execution"
    );
    assert!(
        !body.contains("next_vspace_chunk("),
        "execution must consume the stored plan verbatim, not re-walk"
    );
}

/// Both production callers invoke the copy while holding the peer's
/// THREADS lock (`with_tcb_mut(peer_idx, ...)`), and publish Ready only
/// after the copy inside the same closure — so the peer cannot run,
/// be reaped, or be reused between the validation and copy passes.
#[test]
fn wave5_both_usercopy_callers_hold_peer_lock_pin() {
    let src = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let mut sites = src.match_indices("write_recv_output_to_vspace(");
    let first = sites.next().expect("first caller site must exist").0;
    let second = sites.next().expect("second caller site must exist").0;
    assert!(sites.next().is_none(), "exactly two production call sites");
    for (site, peer) in [(first, "with_tcb_mut(rx_idx"), (second, "with_tcb_mut(tx_idx")] {
        let back = &src[site.saturating_sub(3000)..site];
        assert!(
            back.contains(peer),
            "caller site must sit inside {peer} (peer THREADS lock)"
        );
        let fwd_end = (site + 4500).min(src.len());
        assert!(
            src[site..fwd_end].contains("ThreadState::Ready"),
            "Ready publish must follow the copy in the same locked closure"
        );
    }
}

/// Torn-write regression re-pin through the production helpers: a
/// missing first page is `Unmapped`; a missing middle page is
/// `BufferOverrun` — the labels the pre-fix loop produced only after
/// already writing the prefix.
#[test]
fn wave5_usercopy_fault_labels_at_window_edges() {
    // Virtual page 0x1000 mapped, 0x2000 missing.
    let translate = |vaddr: u64| -> Option<u64> {
        let base = vaddr & !(PAGE_SIZE - 1);
        if base == 0x1000 {
            Some(0x4000 + (vaddr & (PAGE_SIZE - 1)))
        } else {
            None
        }
    };
    assert_eq!(
        validate_vspace_copy(0x1800, 0x1000, PAGE_SIZE, DIRECT_MAP_OFFSET, &translate),
        Err(UserCopyError::BufferOverrun),
        "mapped head with unmapped tail must be BufferOverrun"
    );
    assert_eq!(
        validate_vspace_copy(0x0800, 0x1000, PAGE_SIZE, DIRECT_MAP_OFFSET, &translate),
        Err(UserCopyError::Unmapped),
        "unmapped head must be Unmapped"
    );
    // Rightless/null caps stay refused by the spawn seam that shares
    // this verification wave (guard against helper drift).
    assert_eq!(
        validate_caps(&[Capability::new(CapType::CNode, CapRights::NONE, 0x42)]),
        Err(SpawnError::InvalidCap)
    );
}
