//! Lane 8 Wave-42 (Lane 3 proc41, readiness audit): F1 dedicated
//! server cspace IMPLEMENTATION-READINESS. Fresh body verification
//! of every step in the Lane 7 wave41 spec
//! (`lane8_wave41_f1_pins.rs` header) against the kernel/guest
//! bodies at base 019465fad. Spec only: no production change lands
//! this wave, because every functional sub-step is entangled with
//! the `SpawnTask`/`GrantShellCap` step order or the serve slot
//! numbers (see the verdict below); none is a single inert
//! callsite. QEMU absent: TESTED only, never BOOTED.
//!
//! Step table (verdict per spec step, file+symbol in the pins):
//! S1 slot 2103 free for a future SERVER_CSPACE root const:
//!     PROVEN (census pin 1; no `2103` in init/kernel/libveridian).
//! S2 retype the server root in the init root from the bootstrap
//!     untyped (slot 1), radix in [4..12], new cap ALL: PROVEN
//!     shape (`runtime::retype_cnode_into`; `space` retype
//!     validation + CNode branch). Untyped free-space sufficiency
//!     at the boot point is runtime state, not body-derivable:
//!     UNPROVEN, implementer must fail closed on `u64::MAX`.
//! S3 mint 2101 READ-only and 2102 WRITE-only (badge 0) into the
//!     server root: PROVEN legs (`space::resolve_source_grantable`
//!     GRANT+CDT, `resolve_dest_cnode` WRITE, insert bounds,
//!     `capability::mint` mask, `SYS_CNODE_MINT` arm resolves both
//!     caps in the caller root). Local slot numbers and the radix
//!     covering them are unspecified by the spec: implementer
//!     choice, `insert_cap_slot` bounds-checks against the radix.
//! S4 sequencing (reply retype must precede CONFIGURE): PROVEN
//!     constraint (pin 4 arm order). Moving the reply retype out
//!     of `GrantShellCap` into/before `SpawnTask` changes the
//!     PLAN step semantics and the partial-grant cleanup arm:
//!     NOT minimal, no landing this wave.
//! S5 configure arg semantics `tcb_configure(tcb, entry, 0, 0,
//!     server_root)`: PROVEN (pin 2: guest 5th param ->
//!     `syscall7` arg5 -> R8; kernel R10 keep-vspace leg, R8
//!     READ-checked CNode override leg; stack_top 0 auto-provisions).
//! S6 root install + stored-root governance: PROVEN (pin 3:
//!     CREATE installs caller roots via
//!     `create_managed_user_thread::set_cspace`, so spawn-time
//!     isolation passes same-root; the funnel assigns vspace
//!     always and cspace only under `Some` via `set_cspace`;
//!     `helpers::current_cspace_root` reads the stored
//!     `tcb.cspace_root`, slot 0 is never consulted).
//! S7 precedent (zero vspace, nonzero cspace) runs in-tree:
//!     PROVEN (pin 5, cross-root aux worker, radix 6).
//! S8 minimal server rights: PROVEN (pin 5 census + kernel
//!     SYS_RECV READ / SYS_SEND WRITE legs: serve needs 2101 READ
//!     and 2102 WRITE only; yield needs no cap; slots 0/1/2100
//!     untouched). Serve call sites hardcode 2101/2102 today, so
//!     landing S3/S5 must renumber them to the server-local
//!     slots: spawn-shape change, bundled with S4 next wave.
//! Refusals on the R8 leg (absent/wrong-type/missing-READ all
//! return `u64::MAX` before allocation or identity commit) are
//! pinned at their sources in pin 2/3, as in wave41.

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

fn count(src: &str, needle: &str) -> usize {
    src.matches(needle).count()
}

fn idx(src: &str, needle: &str) -> usize {
    src.find(needle)
        .unwrap_or_else(|| panic!("anchor must exist"))
}

fn flat(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

// ---------------------------------------------------------------------
// (1) S1 census: slot 2103 free, no server cspace root const, the
// spawn still configures with zero roots, and the reply retype
// still binds late in the grant step.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave42_f1_current_census_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let boot = source_pins::read_anchor("init/src/vfs_boot.rs");
    let runtime = source_pins::read_anchor("init/src/runtime.rs");

    for needle in [
        "pub const CPTR_VFS_TCB: u64 = 2100;",
        "pub const CPTR_VFS_ENDPOINT: u64 = 2101;",
        "pub const CPTR_VFS_REPLY_ENDPOINT: u64 = 2102;",
    ] {
        assert!(boot.contains(needle), "boot slot const: {needle} (wave42 census)");
    }
    assert!(
        boot.contains("pub const CPTR_VFS_SERVER_CSPACE_ROOT: u64 = 2103;"),
        "server cspace root const at slot 2103 in vfs_boot (wave46 flip)"
    );
    assert!(
        main.contains("CPTR_VFS_SERVER_CSPACE_ROOT"),
        "dedicated server cspace root named in main (wave46 flip)"
    );
    assert!(
        !runtime.contains("2103"),
        "slot 2103 free in runtime (wave42 census)"
    );

    // Arm-local sequencing: the F1-root configure sits inside
    // the SpawnTask arm; the reply retype sits inside the later
    // GrantShellCap arm. Any future move must flip this pin.
    let spawn_at = idx(&main, "Step::SpawnTask =>");
    let grant_at = idx(&main, "Step::GrantShellCap =>");
    let cfg_at = find_after(&main, spawn_at, "tcb_configure(");
    let reply_at = idx(&main, "retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT)");
    assert!(
        spawn_at < cfg_at && cfg_at < grant_at,
        "F1-root configure inside SpawnTask arm (wave42 census, wave46 flip)"
    );
    assert!(
        reply_at < cfg_at && cfg_at < grant_at,
        "reply retype inside SpawnTask arm before spawn configure (wave46 flip)"
    );

    let cfg_flat = flat(&main[cfg_at..(cfg_at + 400).min(main.len())]);
    // Wave47 lane6: stack_top is the explicit stack end
    // (VFS_STACK_BASE + VFS_STACK_PAGES*4096, frames mapped by
    // setup_vfs_server_stack), vspace 0, cspace the F1 root.
    assert!(
        cfg_flat.contains("vfs_server_thread_entryas*const()asu64,vfs_boot::VFS_STACK_BASE+(vfs_boot::VFS_STACK_PAGESasu64)*4096,0,vfs_boot::CPTR_VFS_SERVER_CSPACE_ROOT"),
        "server configure passes explicit stack end, vspace 0, dedicated cspace root (wave46 flip, wave47 stack)"
    );
}

// ---------------------------------------------------------------------
// (2) S5 arg semantics: guest helper param order, syscall7 asm
// register map (arg4 -> R10, arg5 -> R8), and the kernel legs
// (R10 keep-vspace, R8 READ-checked CNode override resolved
// before stack provisioning, all refusals u64::MAX + prefix).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave42_f1_configure_arg_semantics_pin() {
    let runtime = source_pins::read_anchor("init/src/runtime.rs");
    let libv = source_pins::read_anchor("libveridian/src/syscalls.rs");
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");

    let helper = window(
        &runtime,
        "pub(crate) fn tcb_configure(\n    tcb_cptr: u64,",
        "pub(crate) fn tcb_start(",
    );
    for needle in [
        "entry: u64,",
        "user_stack_top: u64,",
        "vspace_root: u64,",
        "cspace_root_cptr: u64,",
    ] {
        assert!(helper.contains(needle), "guest tcb_configure param: {needle} (wave42 args)");
    }
    let hflat = flat(helper);
    assert!(
        hflat.contains("syscall7(SYS_TCB_CONFIGURE,tcb_cptr,entry,user_stack_top,vspace_root,cspace_root_cptr,0,0"),
        "guest helper forwards vspace as arg4, cspace as arg5, zero args pair (wave42 args)"
    );

    let s7 = window(&libv, "pub unsafe fn syscall7(", "/// Send an IPC message to an endpoint.");
    assert!(s7.contains("inout(\"r10\") arg4"), "syscall7 arg4 -> R10 (wave42 args)");
    assert!(s7.contains("inout(\"r8\") arg5"), "syscall7 arg5 -> R8 (wave42 args)");
    assert!(s7.contains("inout(\"r12\") arg7"), "syscall7 arg7 -> R12 (wave42 args)");

    let arm = window(&sys, "SYS_TCB_CONFIGURE => {", "SYS_TCB_START => {");
    assert!(
        arm.contains("keep target current vspace") && arm.contains("keep target current cspace root"),
        "kernel R10/R8 keep-leg comments (wave42 args)"
    );
    assert!(
        arm.contains("if frame.r10 == 0 {"),
        "zero vspace selects the keep leg (wave42 args)"
    );
    assert!(
        arm.contains("if frame.r8 == 0 {"),
        "zero cspace selects the None override (wave42 args)"
    );
    assert!(
        arm.contains("lookup_typed_cptr(frame.r8, CapType::CNode, CapRights::READ)"),
        "nonzero cspace override is READ-checked CNode (wave42 args)"
    );
    assert!(
        idx(&arm, "ensure_tcb_target_isolation(caller_root, target_root, &tcb_cap)")
            < idx(&arm, "let cspace_root_override"),
        "order: isolation before cspace override resolution (wave42 args)"
    );
    assert!(
        idx(&arm, "let cspace_root_override")
            < idx(&arm, "let (final_stack_top, provisioned, reused_previous_stack)"),
        "order: override resolved before stack provisioning (wave42 args)"
    );
    assert!(
        idx(&arm, "let (final_stack_top, provisioned, reused_previous_stack)")
            < idx(&arm, "configure_user_thread_identity_checked("),
        "order: provisioning before identity commit (wave42 args)"
    );
    assert!(
        arm.contains("[SYSCALL] SYS_TCB_CONFIGURE: {}"),
        "arm serial refusal prefix (wave42 args)"
    );
}

// ---------------------------------------------------------------------
// (3) S6 root install: CREATE installs the caller roots on the
// target (so spawn-time isolation passes same-root), the funnel
// assigns vspace always and cspace only under Some, and later
// lookups read the stored tcb.cspace_root (slot 0 unread).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave42_f1_root_install_path_pin() {
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let helpers = source_pins::read_anchor("kernel/src/syscall/helpers.rs");
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let tcb = source_pins::read_anchor("kernel/src/sched/tcb.rs");

    let create_arm = window(&sys, "SYS_TCB_CREATE => {", "SYS_PROCESS_EXIT => {");
    for needle in [
        "let cspace_root = match current_cspace_root() {",
        "let vspace_root = match current_vspace_root() {",
        "scheduler::create_managed_user_thread(",
    ] {
        assert!(create_arm.contains(needle), "create arm shape: {needle} (wave42 install)");
    }
    let managed_at = idx(&sched, "pub fn create_managed_user_thread(");
    let managed = &sched[managed_at..(managed_at + 1400).min(sched.len())];
    for needle in ["tcb.vspace_root = vspace_root;", "tcb.set_cspace(cspace_root);"] {
        assert!(managed.contains(needle), "creator installs caller roots: {needle} (wave42 install)");
    }

    assert!(
        helpers.contains("caller_root == target_root || tcb_cap.has_right(CapRights::REVOKE)"),
        "isolation same-root or REVOKE leg (wave42 install)"
    );

    // Stored-root governance: current_cspace_root reads the TCB
    // field, type-checks it as CNode; set_cspace is a plain store.
    let root_fn = window(&helpers, "pub(super) fn current_cspace_root()", "pub(super) fn current_vspace_root()");
    assert!(
        root_fn.contains("tcb.cspace_root.clone()"),
        "lookups read the stored tcb.cspace_root (wave42 install)"
    );
    assert!(
        root_fn.contains("thread CSpace root is not a CNode capability"),
        "stored root CNode type check (wave42 install)"
    );
    let setter = window(&tcb, "pub fn set_cspace(&mut self, cap: Capability)", "pub fn set_pending_ipc");
    assert!(
        setter.contains("self.cspace_root = Some(cap);"),
        "set_cspace stores the override cap verbatim (wave42 install)"
    );

    let funnel = window(
        &sched,
        "fn configure_user_thread_identity_inner(\n    thread_idx: usize,",
        "/// Start thread execution.",
    );
    assert!(
        idx(&funnel, "entry_slot.tcb.vspace_root = vspace;")
            < idx(&funnel, "if let Some(root_cap) = cspace_root {"),
        "order: vspace assign before cspace Some-guard (wave42 install)"
    );
    assert!(
        funnel.contains("entry_slot.tcb.set_cspace(root_cap);"),
        "funnel installs override cspace only under Some (wave42 install)"
    );
    assert!(
        funnel.contains("cannot configure an active or dying thread"),
        "funnel refuses active or dying targets (wave42 install)"
    );
}

// ---------------------------------------------------------------------
// (4) S2+S3 build doors and S4 sequencing constraint: retype
// radix bound and ALL grants, mint source/dest legs and rights
// intersection, copy-is-full-rights, dest slot bounds, and the
// SEND WRITE / RECV READ endpoint legs.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave42_f1_build_rights_pin() {
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    let capability = source_pins::read_anchor("kernel/src/cap/capability.rs");
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let runtime = source_pins::read_anchor("init/src/runtime.rs");

    assert!(
        space.contains("\"CNode retype expects size_bits in [4..12]\""),
        "cnode retype radix bound (wave42 build)"
    );
    assert!(
        space.contains("Capability::new(CapType::CNode, CapRights::ALL, cnode_id)"),
        "retyped cnode cap grants ALL (wave42 build)"
    );
    assert!(
        space.contains("Capability::new(CapType::Endpoint, CapRights::ALL, endpoint_id)"),
        "retyped endpoint caps grant ALL, so parents carry GRANT (wave42 build)"
    );

    let retype_into = window(
        &runtime,
        "pub(crate) fn retype_cnode_into(dest_cptr: u64, radix_bits: u64) -> u64 {",
        "pub(crate) fn retype_cnode() -> u64 {",
    );
    assert!(
        retype_into.contains("CPTR_BOOTSTRAP_UNTYPED")
            && retype_into.contains("CAP_TYPE_CNODE")
            && retype_into.contains("syscall("),
        "retype_cnode_into sources bootstrap untyped slot 1 (wave42 build)"
    );
    let flat_into = flat(retype_into);
    assert!(
        flat_into.contains("SYS_RETYPE,CPTR_BOOTSTRAP_UNTYPED,dest_cptr,CAP_TYPE_CNODE,radix_bits,1"),
        "retype issues count=1 from the bootstrap untyped (wave42 build)"
    );

    // Mint legs: source GRANT + CDT node, dest CNode WRITE, slot
    // empty and in range; child rights parent-intersect-requested.
    let src_leg = window(&space, "fn resolve_source_grantable(", "fn copy_cap_to_cnode_slot(");
    assert!(
        src_leg.contains("\"source capability missing GRANT right\""),
        "mint source GRANT refusal (wave42 build)"
    );
    assert!(
        src_leg.contains("source_cap.cdt_node == CDT_NODE_NONE"),
        "mint source CDT-node leg (wave42 build)"
    );
    let dst_leg = window(&space, "fn resolve_dest_cnode(", "fn resolve_source_grantable(");
    assert!(
        dst_leg.contains("\"destination CNode capability missing WRITE right\""),
        "mint dest WRITE refusal (wave42 build)"
    );
    let insert = window(&space, "fn insert_cap_slot(", "fn destination_slot_is_empty(");
    assert!(
        insert.contains("if slot >= cnode.num_slots()"),
        "dest slot bounded by dest radix (wave42 build)"
    );
    assert!(
        insert.contains("\"destination slot out of range\""),
        "out-of-range dest refusal (wave42 build)"
    );
    assert!(
        insert.contains("\"destination slot already occupied\""),
        "occupied dest refusal (wave42 build)"
    );
    assert!(
        insert.contains("Self::ensure_root_cdt_node(&mut cap)?;"),
        "inserted caps gain a CDT node, so retyped parents are mintable (wave42 build)"
    );
    assert!(
        capability.contains("rights: self.rights.mask(new_rights),"),
        "mint child rights are parent-intersect-requested (wave42 build)"
    );
    let copy_body = window(&space, "fn copy_cap_to_cnode_slot(", "fn mint_cap_to_cnode_slot(");
    assert!(
        flat(copy_body).contains("source_cap.mint(source_cap.rights,source_cap.badge)"),
        "copy would clone full rights+badge, so endpoints must mint (wave42 build)"
    );

    // The mint arm resolves source and dest in the CALLER root,
    // so the future dest cap is the server root cap at init slot
    // 2103 (resolved in init), dest_slot indexing the server root.
    let mint_arm = window(&sys, "SYS_CNODE_MINT => {", "SYS_CNODE_MOVE => {");
    assert!(
        mint_arm.contains("let root = match current_cspace_root() {"),
        "mint arm resolves caps in caller root (wave42 build)"
    );
    assert!(
        mint_arm.contains("mint_cap_to_cnode_slot("),
        "mint arm delegates to the space mint body (wave42 build)"
    );

    let send_at = idx(&sys, "SYS_SEND => {");
    let send_win = &sys[send_at..(send_at + 900).min(sys.len())];
    assert!(
        send_win.contains("lookup_typed_cptr(frame.rdi, CapType::Endpoint, CapRights::WRITE)"),
        "send WRITE leg fixes the reply-cell rights (wave42 build)"
    );
    let recv_at = idx(&sys, "SYS_RECV => {");
    let recv_win = &sys[recv_at..(recv_at + 900).min(sys.len())];
    assert!(
        recv_win.contains("lookup_typed_cptr(frame.rdi, CapType::Endpoint, CapRights::READ)"),
        "recv READ leg fixes the request-cell rights (wave42 build)"
    );
}

// ---------------------------------------------------------------------
// (5) S7 precedent + S8 serve need: the (zero vspace, nonzero
// cspace) cross-root worker already runs in-tree, and the server
// serve path touches only 2101 READ / 2102 WRITE plus cap-free
// yield.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave42_f1_precedent_and_serve_need_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let runtime = source_pins::read_anchor("init/src/runtime.rs");

    let validate_at = idx(&main, "fn validate_frame_cross_root_sharing() -> bool {");
    let validate = &main[validate_at..(validate_at + 4000).min(main.len())];
    let cfg_flat = flat(validate);
    assert!(
        cfg_flat.contains("tcb_configure(CPTR_AUX_TCB_CROSS,cross_root_frame_workeras*const()asu64,0,0,CPTR_AUX_CNODE"),
        "cross-root worker configured with zero vspace, nonzero cspace (wave42 precedent)"
    );
    assert!(
        runtime.contains("pub(crate) fn retype_cnode() -> u64 {"),
        "aux cnode retype helper exists (wave42 precedent)"
    );
    let retype_cnode = window(
        &runtime,
        "pub(crate) fn retype_cnode() -> u64 {",
        "pub(crate) fn cnode_copy(",
    );
    assert!(
        retype_cnode.contains("retype_cnode_into(CPTR_AUX_CNODE, 6)"),
        "aux cnode retyped at radix 6 from bootstrap untyped (wave42 precedent)"
    );

    let worker = window(&main, "fn cross_root_frame_worker() -> ! {", "fn cross_worker_call(");
    assert!(
        worker.contains("recv_word(AUX_CNODE_CROSS_ENDPOINT_SLOT"),
        "cross worker receives on its aux slot (wave42 precedent)"
    );
    assert!(
        worker.contains("TEST_FRAME_VADDR_CROSS"),
        "cross worker touches init vspace under dedicated cspace (wave42 precedent)"
    );

    // Serve need census: two receives on 2101, two send sites on
    // 2102, cap-free yield on every refusal path, nothing else.
    let serve = window(
        &main,
        "fn vfs_server_serve_one() {",
        "extern \"C\" fn vfs_server_thread_entry",
    );
    assert_eq!(
        count(&serve, "recv_word(vfs_boot::VFS_SERVER_RECV_SLOT"),
        2,
        "serve receives on server-local slot 1 twice (wave46 flip)"
    );
    assert_eq!(
        count(&serve, "send_words(vfs_boot::VFS_SERVER_SEND_SLOT"),
        2,
        "serve sends on server-local slot 2 twice (wave46 flip)"
    );
    assert!(
        serve.contains("yield_now()"),
        "serve yields cap-free between frames (wave42 serve)"
    );
    assert!(
        !serve.contains("CPTR_VFS_TCB")
            && !serve.contains("CPTR_VFS_ENDPOINT")
            && !serve.contains("CPTR_VFS_REPLY_ENDPOINT")
            && !serve.contains("CPTR_BOOTSTRAP_UNTYPED")
            && !serve.contains("tcb_configure")
            && !serve.contains("cnode_copy")
            && !serve.contains("cnode_mint")
            && !serve.contains("retype_"),
        "serve needs no init slot 2100/2101/2102, no bootstrap slot 1, and no cap management (wave46 flip)"
    );

    let entry = window(
        &main,
        "extern \"C\" fn vfs_server_thread_entry",
        "fn boot_vfs_server() {",
    );
    assert!(
        entry.contains("vfs_server_serve_one()") && entry.contains("yield_now()"),
        "server entry is serve+yield only (wave42 serve)"
    );
}
