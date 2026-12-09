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
    BootState, CPTR_VFS_ENDPOINT, CPTR_VFS_TCB, GUEST_SERVER_CONSTRUCTIBLE,
    GUEST_TRANSPORT_PRESENT, PLAN, Route, SHELL_VFS_ENDPOINT_SLOT, Step, StepOutcome,
    VFS_CLIENT_PID, VFS_DRIVER_ID, VFS_MOUNT_PATH, VFS_SHELL_GRANT_RIGHTS, advance, guest_route,
    route,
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
    assert_ne!(CPTR_VFS_TCB, CPTR_VFS_ENDPOINT);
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
    // Wave39 grant landing: the executor retypes the reply endpoint
    // (mirroring the request-endpoint retype), mints WRITE-only into
    // shell slot 12 then READ-only into slot 13 through the proven
    // cnode_mint child-cspace shape, maps every refusal to
    // SeamBlocked for the grant step, and MarkReady succeeds only
    // behind the grant (advance guarantees CapGranted there).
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
    let retype_pos = grant
        .find("retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT)")
        .expect("reply endpoint retype missing in grant arm");
    let mint12_pos = grant
        .find("vfs_boot::SHELL_VFS_ENDPOINT_SLOT")
        .expect("slot 12 mint missing in grant arm");
    let mint13_pos = grant
        .find("vfs_boot::SHELL_VFS_REPLY_SLOT")
        .expect("slot 13 mint missing in grant arm");
    assert!(
        retype_pos < mint12_pos && mint12_pos < mint13_pos,
        "grant order must be reply retype, slot 12 mint, slot 13 mint"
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
