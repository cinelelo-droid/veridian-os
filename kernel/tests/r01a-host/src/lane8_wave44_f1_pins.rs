//! Lane 3 Wave-44 (proc43): F1 step S4 sequencing derivation.
//! Wave-41 stated the constraint, wave-42 left S4 bundled with
//! the renumber, wave-43 closed S2 capacity. This wave derives
//! the required order for the bundled implementation (dedicated
//! server root, server-local endpoint slots 1/2) from the kernel
//! and init bodies at base 632ae66b5. Spec only: no production
//! change. QEMU absent: TESTED only, never BOOTED.
//!
//! DERIVED ORDER (bundled F1 implementation):
//!   reply retype (init slot 2102 parent) AND server-root retype
//!   (init slot 2103 cap)  <  mint server locals (READ req,
//!   WRITE reply) into the server root  <  CONFIGURE server task
//!   with R8 = server root (thread-root install)  <  START.
//!
//! CHAIN (file + symbol):
//! - Existence edges: `init/src/runtime.rs::retype_endpoint` /
//!   the GrantShellCap arm in `init/src/main.rs::boot_vfs_server`
//!   create the reply parent at 2102; before that retype the
//!   reply object does not exist, so no mint can name it as
//!   source. `runtime::retype_cnode_into` creates the server
//!   root CNode cap (ALL rights, `kernel/src/cap/space.rs`
//!   retype CNode branch); before that retype no dest CNode cap
//!   exists at 2103, so `SYS_CNODE_MINT`
//!   (`kernel/src/syscall/mod.rs`, resolves source+dest in the
//!   caller root via `space::mint_cap_to_cnode_slot`) cannot
//!   land a local. Hence: both retypes < both mints.
//! - One-shot install edge: `SYS_TCB_CONFIGURE`
//!   (`kernel/src/syscall/mod.rs`) resolves the R8 override via
//!   `lookup_typed_cptr(frame.r8, CapType::CNode,
//!   CapRights::READ)` BEFORE stack provisioning and BEFORE
//!   `scheduler::configure_user_thread_identity_checked`;
//!   the funnel `configure_user_thread_identity_inner`
//!   (`kernel/src/sched/scheduler.rs`) commits
//!   `entry_slot.tcb.set_cspace(root_cap)` only under `Some`,
//!   then sets `ThreadState::Inactive`. The same funnel refuses
//!   "cannot configure an active or dying thread", so after
//!   `tcb_start` the root can no longer be installed: the
//!   dedicated-root CONFIGURE is one-shot, before START.
//! - Reply-before-CONFIGURE: with locals minted before the
//!   one-shot CONFIGURE (the uniform precedent shape, below),
//!   the reply mint needs the reply parent, so the reply
//!   retype must move before CONFIGURE. Today it sits in
//!   GrantShellCap after the zero-root SpawnTask configure
//!   (`boot_vfs_server`, PLAN in `init/src/vfs_boot.rs`:
//!   RetypeEndpoint, ConstructServer, SpawnTask,
//!   GrantShellCap, MarkReady); the bundled wave must move it.
//!   Honest edge label: the CONFIGURE body alone does not
//!   inspect root contents, so reply<CONFIGURE is forced by
//!   the mint-before-CONFIGURE-before-START chain, not by the
//!   R8 leg in isolation. Minting after START would let the
//!   server entry (`vfs_server_thread_entry` ->
//!   `vfs_server_serve_one`, recv on the local slot) run
//!   against an unfilled root; no precedent does this.
//! - Precedents (all mint/copy locals BEFORE configure):
//!   `init/src/main.rs::setup_r01b3_echo_service` (retype
//!   cnode root, copy echo local, configure with
//!   CPTR_ECHO_CSPACE_ROOT R8, start) and
//!   `validate_shared_memory_ipc` (retype shmem root, copy
//!   notif locals, configure with CPTR_SHMEM_CSPACE_ROOT,
//!   start).
//!
//! VERDICT: S4 PROVEN as the bundled-implementation order
//! above. Body-forced edges: root-retype < mint,
//! reply-retype < reply-mint, CONFIGURE < START (one-shot,
//! active refusal), R8 resolution < identity commit.
//! Spec-fixed edge (precedent-uniform, race-free): mints <
//! CONFIGURE, hence reply retype < CONFIGURE. Current tree
//! pins the opposite (zero-root configure in SpawnTask
//! precedes the GrantShellCap reply retype); the implementing
//! wave must flip pin 2 deliberately.

use crate::source_pins;

fn find_after(src: &str, from: usize, needle: &str) -> usize {
    src[from..]
        .find(needle)
        .unwrap_or_else(|| panic!("anchor must exist after offset"))
        + from
}

fn window<'a>(src: &'a str, start_anchor: &str, end_anchor: &str) -> &'a str {
    let start = src.find(start_anchor).expect("window start anchor");
    let end = find_after(src, start, end_anchor);
    &src[start..end]
}

fn idx(src: &str, needle: &str) -> usize {
    src.find(needle)
        .unwrap_or_else(|| panic!("anchor must exist"))
}

// ---------------------------------------------------------------------
// (1) Kernel one-shot install: R8 READ resolution precedes
// provisioning and the checked funnel commit; the funnel
// set_cspace-under-Some assigns before Inactive and refuses
// active/dying targets, so root install is one-shot pre-START.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave44_f1_configure_one_shot_install_pin() {
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");

    let arm = window(&sys, "SYS_TCB_CONFIGURE => {", "SYS_TCB_START => {");
    assert!(
        arm.contains("lookup_typed_cptr(frame.r8, CapType::CNode, CapRights::READ)"),
        "R8 leg READ-checks the override CNode (wave44 S4)"
    );
    assert!(
        idx(&arm, "let cspace_root_override") < idx(&arm, "configure_user_thread_identity_checked("),
        "order: R8 override resolved before identity commit (wave44 S4)"
    );
    assert!(
        idx(&arm, "let cspace_root_override") < idx(&arm, "Auto-provision user stack"),
        "order: R8 override resolved before stack provisioning (wave44 S4)"
    );

    let funnel = window(
        &sched,
        "fn configure_user_thread_identity_inner(",
        "/// Start thread execution.",
    );
    assert!(
        funnel.contains("cannot configure an active or dying thread"),
        "funnel refuses active/dying: root install is one-shot pre-START (wave44 S4)"
    );
    assert!(
        funnel.contains("if let Some(root_cap) = cspace_root {"),
        "funnel installs cspace only under Some override (wave44 S4)"
    );
    assert!(
        idx(&funnel, "entry_slot.tcb.set_cspace(root_cap);")
            < idx(&funnel, "entry_slot.tcb.state = ThreadState::Inactive;"),
        "order: set_cspace commit before Inactive, inside the one CONFIGURE (wave44 S4)"
    );
    assert!(
        idx(&funnel, "entry_slot.tcb.vspace_root = vspace;")
            < idx(&funnel, "if let Some(root_cap) = cspace_root {"),
        "order: kept-vspace assign before cspace Some-guard (wave44 S4)"
    );
}

// ---------------------------------------------------------------------
// (2) Current VFS census (the order the bundled wave must
// flip): PLAN spawns with zero roots before the reply retype
// binds late in GrantShellCap.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave44_f1_current_order_must_flip_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let boot = source_pins::read_anchor("init/src/vfs_boot.rs");
    let win = window(&main, "fn boot_vfs_server() {", "fn sender_loop(");

    let plan = window(&boot, "pub const PLAN: [Step; 5] = [", "];");
    assert!(
        idx(&plan, "Step::SpawnTask,") < idx(&plan, "Step::GrantShellCap,"),
        "PLAN order: SpawnTask before GrantShellCap today (wave44 S4)"
    );
    assert!(
        idx(&win, "retype_endpoint(vfs_boot::CPTR_VFS_ENDPOINT)")
            < idx(&win, "tcb_create(vfs_boot::CPTR_VFS_TCB, 7)"),
        "order: request retype before server create today (wave44 S4)"
    );
    assert!(
        idx(&win, "retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT)")
            < idx(&win, "tcb_configure("),
        "order: reply retype PRECEDES dedicated-root configure (wave46 flip of wave44 census)"
    );
    assert!(
        idx(&win, "retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT)")
            < idx(&win, "cnode_mint("),
        "order: reply retype before server-local mints in SpawnTask (wave46)"
    );
    assert!(
        idx(&win, "cnode_mint(") < idx(&win, "tcb_configure("),
        "order: server-local mints before configure (wave46)"
    );
}

// ---------------------------------------------------------------------
// (3) Precedent chain (the spec-fixed mint<CONFIGURE edge):
// echo and shmem dedicated roots retype the root, fill locals,
// then configure with the root as R8, then start.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave44_f1_precedent_mint_before_configure_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let runtime = source_pins::read_anchor("init/src/runtime.rs");

    let echo = window(&main, "fn setup_r01b3_echo_service() -> bool {", "fn r01b3_recv_with_output(");
    assert!(
        idx(&echo, "retype_cnode_into(CPTR_ECHO_CSPACE_ROOT, 6)")
            < idx(&echo, "cnode_copy(\n            CPTR_ECHO_ENDPOINT,")
            && idx(&echo, "cnode_copy(\n            CPTR_ECHO_ENDPOINT,")
                < idx(&echo, "tcb_configure("),
        "echo order: root retype < local fill < configure (wave44 S4 precedent)"
    );
    assert!(
        idx(&echo, "tcb_configure(") < idx(&echo, "tcb_start(CPTR_ECHO_TCB)"),
        "echo order: configure before start (wave44 S4 precedent)"
    );

    let shmem = window(&main, "fn validate_shared_memory_ipc() -> bool {", "fn con_srv_online_ptr()");
    assert!(
        idx(&shmem, "retype_cnode_into(CPTR_SHMEM_CSPACE_ROOT, 6)")
            < idx(&shmem, "cnode_copy(CPTR_SHMEM_NOTIF_P2C, CPTR_SHMEM_CSPACE_ROOT,")
            && idx(&shmem, "cnode_copy(CPTR_SHMEM_NOTIF_C2P, CPTR_SHMEM_CSPACE_ROOT,")
                < idx(&shmem, "tcb_configure("),
        "shmem order: root retype < local fills < configure (wave44 S4 precedent)"
    );
    assert!(
        idx(&shmem, "tcb_configure(") < idx(&shmem, "tcb_start(CPTR_SHMEM_TCB)"),
        "shmem order: configure before start (wave44 S4 precedent)"
    );

    assert!(
        runtime.contains("pub(crate) fn retype_cnode_into(dest_cptr: u64, radix_bits: u64) -> u64 {"),
        "retype_cnode_into helper is the root-retype door (wave44 S4)"
    );
    assert!(
        runtime.contains("pub(crate) fn cnode_mint("),
        "cnode_mint helper is the local-fill door (wave44 S4)"
    );
}
