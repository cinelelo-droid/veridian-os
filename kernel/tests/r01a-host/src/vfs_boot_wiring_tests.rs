//! Lane 1 (Wave-5): host pins for the init VFS boot wiring.
//!
//! The production logic under test is `init/src/vfs_boot.rs` (mounted by
//! path as `init_vfs_boot`), driven in the guest by the `boot_vfs_server`
//! executor in `main.rs`'s boot section. These pins cover the wiring
//! contract only:
//!
//! * the task-table entry (root TCB/endpoint slots, shell grant slot,
//!   minimal rights, client pid / driver id / mount);
//! * the boot plan order and the fail-closed state machine (any
//!   failure or seam stop lands in `Fallback` and routes `Conditional`);
//! * the routing decision (`Server` only from `Ready` with a transport);
//! * source pins on the guest call site (boot runs after console/shell
//!   validation, never spins, and the shell's explicit conditional
//!   fallback is untouched).
//!
//! Guest end-to-end transport present (wave39): both seam flags are
//! pinned `true` (B1 cleared: dep linked, heap initialized,
//! construction call site in guest boot; B2 cleared: entry loop,
//! drain-all shell reply door, grant step mints both shell caps,
//! readiness after grant). `guest_route(Ready)` returns `Server` on
//! this build and every non-Ready state stays `Conditional`. The
//! grant executor shapes are pinned in `shell_filecmds_vfs_tests.rs`;
//! guest end-to-end evidence itself stays with the serial suite.

use super::init_shell_filecmds::write_conditional;
use super::init_vfs_boot::{
    BootState, CPTR_VFS_ENDPOINT, CPTR_VFS_REPLY_ENDPOINT, CPTR_VFS_SERVER_CSPACE_ROOT,
    CPTR_VFS_TCB, GUEST_SERVER_CONSTRUCTIBLE, GUEST_TRANSPORT_PRESENT, PLAN, Route,
    SHELL_VFS_ENDPOINT_SLOT, Step, StepOutcome, VFS_CLIENT_PID, VFS_DRIVER_ID,
    VFS_MOUNT_PATH, VFS_SERVER_RECV_SLOT, VFS_SERVER_SEND_SLOT, VFS_SHELL_GRANT_RIGHTS,
    advance, guest_route, route,
};
use crate::syscall_abi::{CAP_RIGHT_GRANT, CAP_RIGHT_READ, CAP_RIGHT_WRITE};

fn run_outcomes(outcomes: &[StepOutcome]) -> BootState {
    let mut state = BootState::Unwired;
    for (step, outcome) in PLAN.iter().zip(outcomes.iter()) {
        state = advance(state, *step, *outcome);
    }
    state
}

#[test]
fn task_table_entry_slots_are_pinned_and_disjoint() {
    assert_eq!(CPTR_VFS_TCB, 2100);
    assert_eq!(CPTR_VFS_ENDPOINT, 2101);
    assert_eq!(CPTR_VFS_REPLY_ENDPOINT, 2102);
    // Wave46 F1: dedicated server cspace root at the next free
    // init slot, with server-local recv/send slots 1/2.
    assert_eq!(CPTR_VFS_SERVER_CSPACE_ROOT, 2103);
    assert_eq!(VFS_SERVER_RECV_SLOT, 1);
    assert_eq!(VFS_SERVER_SEND_SLOT, 2);
    assert_ne!(CPTR_VFS_TCB, CPTR_VFS_ENDPOINT);
    assert_ne!(CPTR_VFS_SERVER_CSPACE_ROOT, CPTR_VFS_REPLY_ENDPOINT);
    assert_ne!(VFS_SERVER_RECV_SLOT, VFS_SERVER_SEND_SLOT);
    // Clear of the shell root block in main.rs: 2000 TCB, 2001 cspace,
    // 2002 notif, 2003 shmem frame, code base 2010 (max 10 pages),
    // rodata base 2030 (max 64 pages -> last slot 2093).
    assert!(CPTR_VFS_TCB > 2030 + 64);
    // Shell cspace is radix 6; slot 12 must avoid self (0) and the
    // CHILD_SRV wait/signal pair (10/11).
    assert_eq!(SHELL_VFS_ENDPOINT_SLOT, 12);
    assert!(SHELL_VFS_ENDPOINT_SLOT < 64);
    for used in [0u64, 10, 11] {
        assert_ne!(SHELL_VFS_ENDPOINT_SLOT, used);
    }
}

#[test]
fn task_table_entry_identity_matches_host_stack() {
    assert_eq!(VFS_CLIENT_PID, 1);
    assert_eq!(VFS_DRIVER_ID, 10);
    assert_eq!(VFS_MOUNT_PATH, b"/");
}

#[test]
fn shell_grant_is_send_only_and_minimal() {
    assert_eq!(VFS_SHELL_GRANT_RIGHTS, CAP_RIGHT_WRITE);
    assert_eq!(VFS_SHELL_GRANT_RIGHTS & CAP_RIGHT_READ, 0);
    assert_eq!(VFS_SHELL_GRANT_RIGHTS & CAP_RIGHT_GRANT, 0);
}

#[test]
fn plan_order_is_pinned_readiness_last() {
    assert_eq!(
        PLAN,
        [
            Step::RetypeEndpoint,
            Step::ConstructServer,
            Step::SpawnTask,
            Step::GrantShellCap,
            Step::MarkReady,
        ]
    );
}

#[test]
fn all_ok_walk_reaches_ready_and_routes_to_server_with_transport() {
    let state = run_outcomes(&[StepOutcome::Ok; 5]);
    assert_eq!(state, BootState::Ready);
    assert_eq!(route(state, true), Route::Server);
    // Without a transport even Ready must not claim server dispatch.
    assert_eq!(route(state, false), Route::Conditional);
}

#[test]
fn failure_at_every_step_falls_back_and_routes_conditional() {
    for fail_at in 0..PLAN.len() {
        let mut outcomes = [StepOutcome::Ok; 5];
        outcomes[fail_at] = StepOutcome::Failed;
        let state = run_outcomes(&outcomes);
        assert_eq!(state, BootState::Fallback(PLAN[fail_at]));
        assert_eq!(route(state, true), Route::Conditional);
        assert_eq!(guest_route(state), Route::Conditional);
    }
}

#[test]
fn seam_stop_is_terminal_and_preserves_first_step() {
    // Logic pin (state machine unchanged by wave39): a seam stop at
    // spawn is terminal, and the remaining steps (grant, ready)
    // must not resurrect the plan.
    let state = run_outcomes(&[
        StepOutcome::Ok,
        StepOutcome::Ok,
        StepOutcome::SeamBlocked,
        StepOutcome::Ok,
        StepOutcome::Ok,
    ]);
    assert_eq!(state, BootState::Fallback(Step::SpawnTask));
    assert_eq!(guest_route(state), Route::Conditional);
    // A seam stop at any earlier step is likewise terminal and keeps
    // naming that first stopping step.
    let state = run_outcomes(&[
        StepOutcome::Ok,
        StepOutcome::SeamBlocked,
        StepOutcome::Ok,
        StepOutcome::Ok,
        StepOutcome::Ok,
    ]);
    assert_eq!(state, BootState::Fallback(Step::ConstructServer));
    assert_eq!(guest_route(state), Route::Conditional);
}

#[test]
fn out_of_order_ok_is_fail_closed() {
    assert_eq!(
        advance(BootState::Unwired, Step::SpawnTask, StepOutcome::Ok),
        BootState::Fallback(Step::SpawnTask)
    );
    assert_eq!(
        advance(BootState::EndpointReady, Step::MarkReady, StepOutcome::Ok),
        BootState::Fallback(Step::MarkReady)
    );
}

#[test]
fn guest_seam_flags_pin_b1_b2_cleared_wave39() {
    // B1 cleared (wave-6): construction compiles, links, and runs in
    // guest boot behind the heap init. B2 cleared (wave39): entry
    // loop plus drain-all reply door landed earlier, and the grant
    // step now mints both shell caps with MarkReady after it, so
    // the transport flag flips true in the same commit. Ready
    // routes to the server; every other state stays Conditional
    // (pinned by the failure walks above).
    assert!(GUEST_SERVER_CONSTRUCTIBLE);
    assert!(GUEST_TRANSPORT_PRESENT);
    assert_eq!(guest_route(BootState::Ready), Route::Server);
    assert_eq!(guest_route(BootState::CapGranted), Route::Conditional);
    assert_eq!(
        guest_route(BootState::Fallback(Step::GrantShellCap)),
        Route::Conditional
    );
}

#[test]
fn guest_boot_calls_vfs_wiring_after_console_shell_without_spinning() {
    let src = crate::source_pins::read_anchor("init/src/main.rs");
    assert!(
        src.contains("mod vfs_boot;"),
        "vfs_boot module not declared"
    );
    let sender_pos = src
        .find("fn sender_loop")
        .expect("sender_loop missing from main.rs");
    let tail = &src[sender_pos..];
    let validate_pos = tail
        .find("if !validate_console_and_shell()")
        .expect("console/shell validation call missing in sender_loop");
    let boot_pos = tail
        .find("boot_vfs_server();")
        .expect("boot_vfs_server call missing in sender_loop");
    assert!(
        validate_pos < boot_pos,
        "VFS boot must run after console/shell validation"
    );
    // Executor body (definition sits directly before sender_loop):
    // non-fatal by contract — no spin/yield loop, seam-arm present.
    let boot_start = src
        .find("fn boot_vfs_server()")
        .expect("boot_vfs_server definition missing");
    let body = &src[boot_start..sender_pos];
    assert!(
        body.contains("StepOutcome::SeamBlocked"),
        "seam arm missing"
    );
    assert!(!body.contains("yield_now"), "VFS boot must never spin");
    assert!(!body.contains("loop {"), "VFS boot must never spin");
    // B1 cleared: heap initialized before the server is constructed,
    // and construction is a real call site, not a seam arm.
    let heap_pos = body
        .find("init_heap_once();")
        .expect("heap init call missing in boot_vfs_server");
    let construct_pos = body
        .find("VfsServer::new();")
        .expect("server construction missing in boot_vfs_server");
    assert!(
        heap_pos < construct_pos,
        "heap must be initialized before server construction"
    );
    let heap_def = src
        .find("fn init_heap_once()")
        .expect("init_heap_once definition missing");
    assert!(
        heap_def < boot_start,
        "heap helper must be defined before the boot executor"
    );
    // Dependency pinned in the form the workspace uses everywhere.
    let cargo = crate::source_pins::read_anchor("init/Cargo.toml");
    assert!(
        cargo.contains("veridian-vfs-proto = { path = \"../crates/veridian-vfs-core\" }"),
        "init must depend on veridian-vfs-core (veridian-vfs-proto)"
    );
}

#[test]
fn wave39_grant_executor_mints_slots_12_13_after_reply_retype() {
    // Wave39 grant landing, order flipped in wave46: the executor
    // retypes the reply endpoint in the SpawnTask arm (before the
    // server-local mints and the dedicated-root configure), then
    // the grant arm mints WRITE-only into shell slot 12 then
    // READ-only into slot 13 through the proven cnode_mint
    // child-cspace shape, maps every refusal to SeamBlocked for
    // the grant step, and MarkReady succeeds only behind the
    // grant (advance guarantees CapGranted there).
    let src = crate::source_pins::read_anchor("init/src/main.rs");
    let boot_start = src
        .find("fn boot_vfs_server()")
        .expect("boot_vfs_server definition missing");
    let sender_pos = src[boot_start..]
        .find("fn sender_loop")
        .map(|off| boot_start + off)
        .expect("sender_loop missing");
    let body = &src[boot_start..sender_pos];
    let grant_pos = body
        .find("Step::GrantShellCap => {")
        .expect("grant arm missing in boot executor");
    let grant = &body[grant_pos..];
    assert!(
        !grant.contains("retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT)"),
        "reply retype must not be repeated in the grant arm (wave46: moved to SpawnTask)"
    );
    let mint12_pos = grant
        .find("vfs_boot::SHELL_VFS_ENDPOINT_SLOT")
        .expect("slot 12 mint missing in grant arm");
    let mint13_pos = grant
        .find("vfs_boot::SHELL_VFS_REPLY_SLOT")
        .expect("slot 13 mint missing in grant arm");
    assert!(
        mint12_pos < mint13_pos,
        "grant order must be slot 12 mint, slot 13 mint"
    );
    // Wave46 order pin: reply retype sits in the SpawnTask arm
    // before the grant arm (and therefore before both shell mints).
    let spawn_pos = body
        .find("Step::SpawnTask =>")
        .expect("spawn arm missing in boot executor");
    let retype_pos = body[spawn_pos..grant_pos]
        .find("retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT)")
        .expect("reply endpoint retype missing in spawn arm (wave46)");
    assert!(
        spawn_pos + retype_pos < grant_pos,
        "spawn order: reply retype in SpawnTask arm before the grant arm"
    );
    assert!(grant.contains("CPTR_SHELL_CSPACE_ROOT"), "grant must target the shell cspace root");
    assert!(grant.contains("VFS_SHELL_GRANT_RIGHTS"), "slot 12 mint must request the grant rights");
    assert!(grant.contains("VFS_SHELL_REPLY_RIGHTS"), "slot 13 mint must request the reply rights");
    assert!(grant.contains("StepOutcome::SeamBlocked"), "every grant refusal must fall back to SeamBlocked");
    assert!(
        body.contains("Step::MarkReady => StepOutcome::Ok"),
        "MarkReady must succeed only behind a successful grant"
    );
    assert!(
        !body.contains("Step::GrantShellCap | Step::MarkReady => StepOutcome::SeamBlocked"),
        "combined grant/ready seam arm must be gone"
    );
}

#[test]
fn wave46_spawn_builds_dedicated_server_cspace_before_configure() {
    // Wave46 F1 landing shape: inside SpawnTask, the reply
    // endpoint parent and the server root CNode (radix 6) are
    // retyped before any mint; the request parent is minted
    // READ-only into server-local slot 1 and the reply parent
    // WRITE-only into local slot 2 (badge 0); only then is the
    // task configured with the server root as cspace (R8) and
    // started. The whole chain is one short-circuit join, so a
    // retype or mint refusal fails the step (Fallback) and the
    // task is never configured with a half-built root. The serve
    // loop then touches only the two server locals.
    let src = crate::source_pins::read_anchor("init/src/main.rs");
    let boot_start = src
        .find("fn boot_vfs_server()")
        .expect("boot_vfs_server definition missing");
    let sender_pos = src[boot_start..]
        .find("fn sender_loop")
        .map(|off| boot_start + off)
        .expect("sender_loop missing");
    let body = &src[boot_start..sender_pos];
    let spawn = &body[body.find("Step::SpawnTask =>").expect("spawn arm missing")..];
    let spawn = &spawn[..spawn.find("Step::GrantShellCap =>").expect("grant arm missing")];
    let idx = |needle: &str| spawn.find(needle).unwrap_or_else(|| panic!("anchor must exist: {needle}"));
    let reply_retype = idx("retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT)");
    let root_retype = idx("retype_cnode_into(");
    let mint_recv = idx("vfs_boot::CPTR_VFS_ENDPOINT");
    let mint_send = idx("vfs_boot::CPTR_VFS_REPLY_ENDPOINT,\n                                vfs_boot::CPTR_VFS_SERVER_CSPACE_ROOT");
    let configure = idx("tcb_configure(");
    let start = idx("tcb_start(vfs_boot::CPTR_VFS_TCB)");
    assert!(
        reply_retype < mint_recv && root_retype < mint_recv,
        "both retypes must precede the server-local mints (wave46)"
    );
    assert!(mint_recv < mint_send, "request mint before reply mint (wave46)");
    assert!(
        mint_send < configure && configure < start,
        "mints, then configure, then start (wave46)"
    );
    assert!(
        spawn.contains("retype_cnode_into(\n                                vfs_boot::CPTR_VFS_SERVER_CSPACE_ROOT,\n                                6,"),
        "server root retyped at radix 6 (wave46)"
    );
    let flat: String = spawn.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(
        flat.contains("cnode_mint(vfs_boot::CPTR_VFS_ENDPOINT,vfs_boot::CPTR_VFS_SERVER_CSPACE_ROOT,vfs_boot::VFS_SERVER_RECV_SLOT,CAP_RIGHT_READ,0,)"),
        "request parent minted READ-only badge 0 into server local 1 (wave46)"
    );
    assert!(
        flat.contains("cnode_mint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT,vfs_boot::CPTR_VFS_SERVER_CSPACE_ROOT,vfs_boot::VFS_SERVER_SEND_SLOT,CAP_RIGHT_WRITE,0,)"),
        "reply parent minted WRITE-only badge 0 into server local 2 (wave46)"
    );
    assert!(
        flat.contains("tcb_configure(vfs_boot::CPTR_VFS_TCB,vfs_server_thread_entryas*const()asu64,0,0,vfs_boot::CPTR_VFS_SERVER_CSPACE_ROOT,)"),
        "configure keeps vspace zero and installs the server root as cspace (wave46)"
    );
    // Serve census: two receives on the recv local, two sends on
    // the send local, and no parent/root slot naming at all.
    let serve_start = src.find("fn vfs_server_serve_one()").expect("serve_one missing");
    let serve_end = src[serve_start..]
        .find("fn vfs_server_thread_entry")
        .map(|o| serve_start + o)
        .expect("server entry missing");
    let serve = &src[serve_start..serve_end];
    assert_eq!(serve.matches("recv_word(vfs_boot::VFS_SERVER_RECV_SLOT").count(), 2, "serve recv local census (wave46)");
    assert_eq!(serve.matches("send_words(vfs_boot::VFS_SERVER_SEND_SLOT").count(), 2, "serve send local census (wave46)");
    for absent in ["CPTR_VFS_TCB", "CPTR_VFS_ENDPOINT", "CPTR_VFS_REPLY_ENDPOINT", "CPTR_BOOTSTRAP_UNTYPED", "CPTR_VFS_SERVER_CSPACE_ROOT"] {
        assert!(!serve.contains(absent), "serve must not name {absent} (wave46)");
    }
}

#[test]
fn shell_conditional_fallback_is_untouched_in_main() {
    let src = crate::source_pins::read_anchor("init/src/main.rs");
    assert!(src.contains("write_conditional(&mut emit, b\"ls\")"));
    assert!(src.contains("write_conditional(&mut emit, b\"cat\")"));
}

#[test]
fn runtime_canon_points_at_vfs_boot_single_source() {
    let src = crate::source_pins::read_anchor("init/src/runtime.rs");
    assert!(src.contains("init/src/vfs_boot.rs"));
    assert!(src.contains("SHELL_VFS_ENDPOINT_SLOT"));
}

#[test]
fn conditional_route_renders_todays_explicit_notice() {
    let state = BootState::Fallback(Step::ConstructServer);
    assert_eq!(route(state, true), Route::Conditional);
    for (cmd, want) in [
        (
            &b"ls"[..],
            &b"ls: VFS unavailable in this build (guest end-to-end is conditional).\r\n"[..],
        ),
        (
            &b"cat"[..],
            &b"cat: VFS unavailable in this build (guest end-to-end is conditional).\r\n"[..],
        ),
    ] {
        let mut out = Vec::new();
        write_conditional(&mut |chunk| out.extend_from_slice(chunk), cmd);
        assert_eq!(out.as_slice(), want);
    }
}

#[test]
fn clear_screen_writes_all_seven_bytes() {
    // Lane 8 P3 nit: ESC [2J ESC [H is 7 bytes; writing 6 dropped the
    // final H (cursor home). Pin the full-length write in shell_main.
    let src = crate::source_pins::read_anchor("init/src/main.rs");
    let lit = src
        .find("\\x1b[2J\\x1b[H")
        .expect("clear-screen escape literal missing in main.rs");
    let window = &src[lit..lit + 160];
    let end = window.find(");").expect("clear-screen write missing");
    let call = &window[..end];
    assert!(
        call.contains("7,"),
        "clear-screen must write all 7 bytes: {call}"
    );
    assert!(
        !call.contains("6,"),
        "clear-screen underwrite regressed: {call}"
    );
}
