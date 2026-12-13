//! Lane 8 Wave-41 (Lane 7 sec39, spec only): F1 dedicated server
//! cspace audit. Locks the CURRENT census (the retained VFS server
//! task still inherits the init cspace) and pins the body-proven
//! kernel path a future wave would use to give it its own minimal
//! cspace. No production code changed this wave; these pins pass
//! at base by design and must be flipped deliberately by the wave
//! that lands the change. QEMU absent: TESTED only.
//!
//! The derived next-wave shape (from bodies read this wave):
//! (1) Build: `retype_cnode_into(CPTR_VFS_SERVER_CSPACE_ROOT, radix)`
//! in the init root (new const, slot 2103 is free in
//! `init/src/vfs_boot.rs` today), source
//! `CPTR_BOOTSTRAP_UNTYPED` (init root slot 1); retype grants the
//! new CNode cap `CapRights::ALL` and bounds radix to [4..12].
//! (2) Fill: `cnode_mint` the request endpoint parent (init slot
//! 2101, ALL) into the server root at a server-local recv slot
//! with READ only, and the reply endpoint parent (init slot 2102,
//! ALL, retyped in the grant step today) into a server-local send
//! slot with WRITE only, badge 0. Mint needs GRANT + a CDT node
//! on each source and WRITE on the destination CNode cap; the
//! child rights are parent-intersect-requested, so READ / WRITE
//! are exact. `cnode_copy` must NOT be used for the endpoints
//! (it copies full rights). Sequencing: the reply object does
//! not exist until its retype, and CONFIGURE refuses an active
//! thread, so the reply retype must move before the spawn's
//! configure (today spawn precedes the grant-step retype).
//! (3) Configure: pass the server root cap as the nonzero R8
//! cspace argument with vspace kept zero (`tcb_configure(tcb,
//! entry, 0, 0, server_root)`), exactly the shape the cross-root
//! worker already exercises (`CPTR_AUX_CNODE`, radix 6). The
//! kernel arm READ-checks the R8 CNode in the caller's cspace,
//! the funnel assigns the kept vspace always and the override
//! cspace only under `Some`, before `tcb_start`. Isolation
//! passes at spawn because CREATE installed the caller's root
//! on the target (`caller_root == target_root`); a later
//! reconfigure from init would additionally need REVOKE on the
//! 2100 TCB cap (init holds ALL) and an inactive thread.
//! Refusals on the R8 leg all return `u64::MAX` with the serial
//! prefix `[SYSCALL] SYS_TCB_CONFIGURE: ` before any allocation
//! or identity commit: absent slot "invalid capability
//! pointer", wrong type "capability has unexpected type",
//! missing READ "capability rights check failed". The server
//! vspace stays the init vspace (kept leg), so statics and the
//! retained server remain reachable; only cspace reachability
//! to slot 1 and slot 2100 closes. Serve-side need by body is
//! 2101 READ (two `recv_word` calls) and 2102 WRITE (two
//! `send_words` sites: reply loop + Read trailer); slot 0 self
//! is not read by the kernel (stored root cap governs) and the
//! cross-root worker runs without one.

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
// (1) Current census: the server task still inherits the init
// cspace. Spawn shape in the boot window is retype 2101 (plan
// step), create, zero-root configure, start; the reply retype
// binds late in the grant step after spawn. No server cspace
// root const exists in vfs_boot.rs and slot 2103 is unused.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave41_server_cspace_current_census_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let boot = source_pins::read_anchor("init/src/vfs_boot.rs");
    let win = window(&main, "fn boot_vfs_server() {", "fn sender_loop(");

    assert!(
        idx(&win, "retype_endpoint(vfs_boot::CPTR_VFS_ENDPOINT)")
            < idx(&win, "tcb_create(vfs_boot::CPTR_VFS_TCB, 7)"),
        "order: endpoint retype before server create (wave41 census)"
    );
    assert!(
        idx(&win, "tcb_create(vfs_boot::CPTR_VFS_TCB, 7)")
            < idx(&win, "tcb_configure("),
        "order: create before configure (wave41 census)"
    );
    assert!(
        idx(&win, "tcb_configure(") < idx(&win, "tcb_start(vfs_boot::CPTR_VFS_TCB)"),
        "order: configure before start (wave41 census)"
    );
    assert!(
        idx(&win, "retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT)")
            < idx(&win, "tcb_create(vfs_boot::CPTR_VFS_TCB, 7)"),
        "order: reply retype in SpawnTask before create (wave46 flip)"
    );

    let cfg_at = idx(&win, "tcb_configure(");
    let cfg_flat = flat(&win[cfg_at..(cfg_at + 400).min(win.len())]);
    // Wave47 lane6: explicit VFS stack (setup_vfs_server_stack
    // retypes/maps VFS_STACK_PAGES frames at VFS_STACK_BASE), so
    // stack_top is the stack end, not the auto-provisioned 0;
    // vspace stays 0 (keep init vspace), cspace is the F1 root.
    assert!(
        cfg_flat.contains("vfs_server_thread_entryas*const()asu64,vfs_boot::VFS_STACK_BASE+(vfs_boot::VFS_STACK_PAGESasu64)*4096,0,vfs_boot::CPTR_VFS_SERVER_CSPACE_ROOT"),
        "server configure passes explicit stack end, zero vspace and the dedicated server cspace root (wave46 flip, wave47 stack)"
    );
    assert!(
        main.contains("CPTR_VFS_SERVER_CSPACE_ROOT"),
        "dedicated server cspace root named in main.rs (wave46)"
    );
    assert!(
        boot.contains("pub const CPTR_VFS_SERVER_CSPACE_ROOT: u64 = 2103;"),
        "server cspace root const at slot 2103 (wave46)"
    );
    for needle in [
        "pub const CPTR_VFS_TCB: u64 = 2100;",
        "pub const CPTR_VFS_ENDPOINT: u64 = 2101;",
        "pub const CPTR_VFS_REPLY_ENDPOINT: u64 = 2102;",
        "pub const CPTR_VFS_SERVER_CSPACE_ROOT: u64 = 2103;",
    ] {
        assert!(boot.contains(needle), "boot slot const: {needle} (wave41 census; wave46 root)");
    }

    // Serve need by body: two receives on 2101, two send sites on
    // 2102 (reply loop + Read trailer), no cap-management calls,
    // and neither slot 1 nor slot 2100 is touched.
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
        !serve.contains("CPTR_VFS_TCB")
            && !serve.contains("CPTR_VFS_ENDPOINT")
            && !serve.contains("CPTR_VFS_REPLY_ENDPOINT")
            && !serve.contains("CPTR_BOOTSTRAP_UNTYPED"),
        "serve touches neither init slot 2100, the 2101/2102 parents, nor bootstrap slot 1 (wave46)"
    );
    assert!(
        !serve.contains("tcb_configure")
            && !serve.contains("cnode_copy")
            && !serve.contains("cnode_mint")
            && !serve.contains("retype_"),
        "serve performs no cap management (wave41 census)"
    );
}

// ---------------------------------------------------------------------
// (2) Kernel path: a nonzero R8 cspace argument replaces the
// CREATE-installed root. The CONFIGURE arm WRITE-checks the TCB
// cap, isolation-checks caller vs target root, resolves the R8
// override as a READ-checked CNode before stack provisioning,
// and the funnel installs it only under Some, after the
// unconditional vspace assignment. Refusal strings for the R8
// leg are pinned at their sources.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave41_nonzero_cspace_configure_path_pin() {
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let helpers = source_pins::read_anchor("kernel/src/syscall/helpers.rs");
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let sysarg = source_pins::read_anchor("kernel/src/syscall/sysarg.rs");

    let arm = window(&sys, "SYS_TCB_CONFIGURE => {", "SYS_TCB_START => {");
    assert!(
        arm.contains("lookup_typed_cptr(frame.rdi, CapType::Tcb, CapRights::WRITE)"),
        "configure target TCB WRITE leg (wave41 path)"
    );
    assert!(
        arm.contains("lookup_typed_cptr(frame.r8, CapType::CNode, CapRights::READ)"),
        "nonzero cspace override is READ-checked CNode (wave41 path)"
    );
    assert!(
        arm.contains("let cspace_root_override = if frame.r8 == 0 {"),
        "zero cspace selects the None override (wave41 path)"
    );
    assert!(
        idx(&arm, "ensure_tcb_target_isolation(caller_root, target_root, &tcb_cap)")
            < idx(&arm, "let cspace_root_override"),
        "order: isolation before cspace override resolution (wave41 path)"
    );
    assert!(
        idx(&arm, "let cspace_root_override")
            < idx(&arm, "let (final_stack_top, provisioned, reused_previous_stack)"),
        "order: override resolved before stack provisioning (wave41 path)"
    );
    assert!(
        idx(&arm, "let (final_stack_top, provisioned, reused_previous_stack)")
            < idx(&arm, "configure_user_thread_identity_checked("),
        "order: provisioning before identity commit (wave41 path)"
    );
    assert!(
        arm.contains("cspace_root_override,"),
        "checked funnel receives the override (wave41 path)"
    );

    // Isolation: same-root passes without REVOKE; cross-root
    // control needs REVOKE on the TCB cap.
    assert!(
        helpers.contains("caller_root == target_root || tcb_cap.has_right(CapRights::REVOKE)"),
        "isolation same-root or REVOKE leg (wave41 path)"
    );
    assert!(
        helpers.contains(
            "target thread outside caller CSpace root (REVOKE right required for cross-root control)"
        ),
        "isolation refusal string (wave41 path)"
    );

    // R8-leg refusal strings, in lookup order: pointer, type,
    // rights. All surface as u64::MAX from the arm (pinned by
    // the serial prefix in the arm window).
    assert!(
        helpers.contains("\"invalid capability pointer\""),
        "absent cptr refusal string (wave41 path)"
    );
    assert!(
        helpers.contains("\"capability has unexpected type\""),
        "wrong-type refusal string (wave41 path)"
    );
    assert!(
        sysarg.contains("\"capability rights check failed\""),
        "missing READ refusal string (wave41 path)"
    );
    assert!(
        arm.contains("[SYSCALL] SYS_TCB_CONFIGURE: {}"),
        "arm serial refusal prefix (wave41 path)"
    );

    // Funnel commit: vspace always assigned; cspace only under
    // Some, via set_cspace. None keeps the CREATE-installed root.
    let funnel = window(
        &sched,
        "fn configure_user_thread_identity_inner(\n    thread_idx: usize,",
        "/// Start thread execution.",
    );
    assert!(
        idx(&funnel, "entry_slot.tcb.vspace_root = vspace;")
            < idx(&funnel, "if let Some(root_cap) = cspace_root {"),
        "order: vspace assign before cspace Some-guard (wave41 path)"
    );
    assert!(
        funnel.contains("entry_slot.tcb.set_cspace(root_cap);"),
        "funnel installs override cspace (wave41 path)"
    );
    assert!(
        funnel.contains("cannot configure an active or dying thread"),
        "funnel refuses active or dying targets (wave41 path)"
    );

    // CREATE leg (why isolation passes at spawn): the arm reads
    // the caller roots and the managed creator installs both.
    let create_arm = window(&sys, "SYS_TCB_CREATE => {", "SYS_PROCESS_EXIT => {");
    for needle in [
        "let cspace_root = match current_cspace_root() {",
        "let vspace_root = match current_vspace_root() {",
        "scheduler::create_managed_user_thread(",
    ] {
        assert!(create_arm.contains(needle), "create arm shape: {needle} (wave41 path)");
    }
    let managed_at = idx(&sched, "pub fn create_managed_user_thread(");
    let managed = &sched[managed_at..(managed_at + 1400).min(sched.len())];
    for needle in ["tcb.vspace_root = vspace_root;", "tcb.set_cspace(cspace_root);"] {
        assert!(managed.contains(needle), "creator installs caller roots: {needle} (wave41 path)");
    }
}

// ---------------------------------------------------------------------
// (3) Precedent: the (zero vspace, nonzero cspace) combination
// already runs in-tree. The cross-root frame worker is created
// on the init roots, configured with vspace 0 and the dedicated
// radix-6 aux cnode (slot 16), and then serves on aux slots from
// the init vspace (TEST_FRAME_VADDR_CROSS). No slot-0 self cap
// is installed in the aux cnode by that setup.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave41_zero_vspace_nonzero_cspace_precedent_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let runtime = source_pins::read_anchor("init/src/runtime.rs");

    let validate_at = idx(&main, "fn validate_frame_cross_root_sharing() -> bool {");
    let validate = &main[validate_at..(validate_at + 4000).min(main.len())];
    let cfg_flat = flat(validate);
    assert!(
        cfg_flat.contains("tcb_configure(CPTR_AUX_TCB_CROSS,cross_root_frame_workeras*const()asu64,0,0,CPTR_AUX_CNODE"),
        "cross-root worker configured with zero vspace, nonzero cspace (wave41 precedent)"
    );
    assert!(
        idx(validate, "tcb_create(CPTR_AUX_TCB_CROSS, 0)") < idx(validate, "tcb_configure("),
        "order: cross worker create before configure (wave41 precedent)"
    );
    assert!(
        idx(validate, "tcb_configure(") < idx(validate, "tcb_start(CPTR_AUX_TCB_CROSS)"),
        "order: cross worker configure before start (wave41 precedent)"
    );

    let worker = window(&main, "fn cross_root_frame_worker() -> ! {", "fn cross_worker_call(");
    assert!(
        worker.contains("recv_word(AUX_CNODE_CROSS_ENDPOINT_SLOT"),
        "cross worker receives on its aux slot (wave41 precedent)"
    );
    assert!(
        worker.contains("TEST_FRAME_VADDR_CROSS"),
        "cross worker touches init vspace under dedicated cspace (wave41 precedent)"
    );

    // Aux cnode provenance: retype_cnode() retypes CPTR_AUX_CNODE
    // (init slot 16) at radix 6 from the bootstrap untyped, and
    // setup installs it before the cross validation runs.
    assert!(runtime.contains("pub(crate) const CPTR_AUX_CNODE: u64 = 16;"), "aux cnode slot (wave41 precedent)");
    assert!(
        runtime.contains("pub(crate) const AUX_CNODE_CROSS_ENDPOINT_SLOT: u64 = 2;"),
        "aux cross endpoint slot (wave41 precedent)"
    );
    let retype_cnode = window(
        &runtime,
        "pub(crate) fn retype_cnode() -> u64 {",
        "pub(crate) fn cnode_copy(",
    );
    assert!(
        retype_cnode.contains("retype_cnode_into(CPTR_AUX_CNODE, 6)"),
        "aux cnode retyped at radix 6 (wave41 precedent)"
    );
    assert!(
        main.contains("if retype_cnode() == u64::MAX {"),
        "aux cnode retype at bootstrap setup (wave41 precedent)"
    );
}

// ---------------------------------------------------------------------
// (4) Build doors for the dedicated root: retype bounds and ALL
// grant, mint source GRANT + destination WRITE + empty-slot
// legs, mint rights intersection, and the recv READ / send
// WRITE endpoint legs that fix the attenuated rights.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave41_dedicated_cspace_build_rights_pin() {
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    let capability = source_pins::read_anchor("kernel/src/cap/capability.rs");
    let policy = source_pins::read_anchor("kernel/src/cap/transfer_policy.rs");
    let runtime = source_pins::read_anchor("init/src/runtime.rs");

    // Retype: CNode radix bounded [4..12]; the new cap is ALL.
    assert!(
        space.contains("\"CNode retype expects size_bits in [4..12]\""),
        "cnode retype radix bound (wave41 build)"
    );
    assert!(
        space.contains("Capability::new(CapType::CNode, CapRights::ALL, cnode_id)"),
        "retyped cnode cap grants ALL (wave41 build)"
    );
    let retype_cnode_into = window(
        &runtime,
        "pub(crate) fn retype_cnode_into(dest_cptr: u64, radix_bits: u64) -> u64 {",
        "pub(crate) fn retype_cnode() -> u64 {",
    );
    assert!(
        retype_cnode_into.contains("CPTR_BOOTSTRAP_UNTYPED")
            && retype_cnode_into.contains("CAP_TYPE_CNODE"),
        "retype_cnode_into sources the bootstrap untyped (wave41 build)"
    );

    // Mint legs: source needs GRANT (and a CDT node), the
    // destination CNode cap needs WRITE, the slot must be empty.
    assert!(
        space.contains("\"source capability missing GRANT right\""),
        "mint source GRANT refusal (wave41 build)"
    );
    assert!(
        space.contains("\"destination CNode capability missing WRITE right\""),
        "mint dest WRITE refusal (wave41 build)"
    );
    assert!(
        space.contains("\"destination slot already occupied\""),
        "mint occupied-slot refusal (wave41 build)"
    );
    let dest_policy = window(
        &policy,
        "pub fn destination_cnode_allows_insert(cap: &Capability) -> bool {",
        "}\n",
    );
    assert!(
        dest_policy.contains("cap.has_right(CapRights::WRITE)"),
        "destination insert requires WRITE (wave41 build)"
    );
    assert!(
        capability.contains("if !self.rights.contains(CapRights::GRANT) {"),
        "mint derivation requires GRANT on the source cap (wave41 build)"
    );
    assert!(
        capability.contains("rights: self.rights.mask(new_rights),"),
        "mint child rights are parent-intersect-requested (wave41 build)"
    );

    // Endpoint rights for the two cells the server needs.
    let send_at = idx(&sys, "SYS_SEND => {");
    let send_win = &sys[send_at..(send_at + 900).min(sys.len())];
    assert!(
        send_win.contains("lookup_typed_cptr(frame.rdi, CapType::Endpoint, CapRights::WRITE)"),
        "send WRITE leg (wave41 build)"
    );
    let recv_at = idx(&sys, "SYS_RECV => {");
    let recv_win = &sys[recv_at..(recv_at + 900).min(sys.len())];
    assert!(
        recv_win.contains("lookup_typed_cptr(frame.rdi, CapType::Endpoint, CapRights::READ)"),
        "recv READ leg (wave41 build)"
    );

    // Guest mint helper issues SYS_CNODE_MINT with rights+badge.
    let mint = window(&runtime, "pub(crate) fn cnode_mint(", "pub(crate) fn cnode_move(");
    assert!(mint.contains("SYS_CNODE_MINT"), "guest cnode_mint door (wave41 build)");
}
