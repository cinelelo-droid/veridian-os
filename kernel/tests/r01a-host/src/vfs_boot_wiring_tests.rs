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
        flat.contains("tcb_configure(vfs_boot::CPTR_VFS_TCB,vfs_server_thread_entryas*const()asu64,vfs_boot::VFS_STACK_BASE+(vfs_boot::VFS_STACK_PAGESasu64)*4096,0,vfs_boot::CPTR_VFS_SERVER_CSPACE_ROOT,)"),
        "configure passes the explicit VFS stack top, keeps vspace zero and installs the server root as cspace (wave46 root, wave47 stack)"
    );
    assert!(
        spawn.contains("setup_vfs_server_stack()"),
        "explicit VFS stack provisioned inside the spawn chain before configure (wave47)"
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
// --------------------------------------------------------------------
// Wave47 lane3: F1 runtime-leg headroom / refusal pins.
//
// Wave46 landed the dedicated server cspace; its runtime legs
// (untyped/pool headroom at the boot instant, refusal paths) stayed
// code-proven only. These pins bound them from the production
// bodies: the nine-leg short-circuit census (explicit VFS stack
// leg included), the worst-case
// untyped/pool/CDT consumption arithmetic, and the kernel retype
// refusal cleanup (watermark rollback + registry free) that keeps
// a refused spawn leg from permanently draining admission
// resources. TESTED only; nothing here is guest-observed.
// --------------------------------------------------------------------

fn wave47_spawn_arm() -> String {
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
    spawn[..spawn
        .find("Step::GrantShellCap =>")
        .expect("grant arm missing")]
        .to_string()
}

#[test]
fn wave47_spawn_chain_nine_legs_one_short_circuit_join() {
    // Admission order is load-bearing and total: reply-parent
    // retype, server-root retype, recv mint, send mint, explicit
    // VFS stack setup (wave47 lane6: the server no longer rides
    // the auto-provisioned stack), TCB retype, TCB create,
    // configure with the explicit stack top, start. One `&&`
    // join means the first refusal short-circuits every later
    // leg — in particular configure/start can never run on a
    // half-built root or an unprovisioned stack, and no leg
    // runs twice.
    let spawn = wave47_spawn_arm();
    let legs = [
        "retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT)",
        "retype_cnode_into(",
        "vfs_boot::VFS_SERVER_RECV_SLOT",
        "vfs_boot::VFS_SERVER_SEND_SLOT",
        "setup_vfs_server_stack()",
        "retype_tcb(vfs_boot::CPTR_VFS_TCB)",
        "tcb_create(vfs_boot::CPTR_VFS_TCB, 7)",
        "tcb_configure(",
        "tcb_start(vfs_boot::CPTR_VFS_TCB)",
    ];
    let mut cursor = 0usize;
    for leg in legs {
        let pos = spawn[cursor..]
            .find(leg)
            .unwrap_or_else(|| panic!("spawn leg missing or out of order: {leg}"))
            + cursor;
        cursor = pos + leg.len();
    }
    // Nine legs, eight short-circuit joins, eight refusal
    // comparisons against the u64::MAX sentinel — the stack leg
    // returns bool, so it is refusal-checked by the join itself
    // rather than a ninth sentinel comparison.
    assert_eq!(spawn.matches("&&").count(), 8, "spawn join census (wave47)");
    assert_eq!(
        spawn.matches("!= u64::MAX").count(),
        8,
        "every sentinel spawn leg refusal-checked; stack leg is bool (wave47)"
    );
    // The retained server is published before the chain runs, so a
    // started entry always finds it; on refusal the plan is
    // terminal Fallback (state machine pins above) and the shell
    // grant below never runs — no client authority is minted for
    // a server that did not start.
    let retained = spawn
        .find("VFS_SERVER_RETAINED")
        .expect("retained server publish missing");
    let first_leg = spawn
        .find("retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT)")
        .expect("first spawn leg missing");
    assert!(
        retained < first_leg,
        "server retained before spawn chain (wave47)"
    );
    assert!(
        spawn.contains("StepOutcome::Failed"),
        "spawn refusal maps to Failed, never Ok (wave47)"
    );
    // No init-side cleanup on refusal, by design: the chain does
    // not track which legs landed, and revoking a slot whose
    // retype refused as occupied would destroy a pre-existing
    // cap. Partial objects stay inert in the init root (no shell
    // grant, task never configured/started past the refusal
    // point); resource reclamation on refusal is the kernel
    // retype rollback pinned below.
    for absent in ["cnode_revoke", "tcb_delete", "cnode_delete"] {
        assert!(
            !spawn.contains(absent),
            "spawn arm must not blind-revoke on refusal: {absent} (wave47)"
        );
    }
}

#[test]
fn wave47_spawn_untyped_pool_cdt_headroom_arithmetic() {
    // Worst-case admission consumption of the F1 spawn chain,
    // derived from the production size constants: reply endpoint
    // 2^6 B, server root CNode radix 6 (2^6 B of untyped, 64 pool
    // slots), TCB 2^11 B. The kernel aligns the watermark up to
    // each object size, so simulate every starting residue modulo
    // the largest object (TCB) for the true worst-case delta.
    use crate::syscall_abi::{ENDPOINT_SIZE_BITS, TCB_SIZE_BITS};
    let endpoint = 1u64 << ENDPOINT_SIZE_BITS;
    let root = 1u64 << 6;
    let tcb = 1u64 << TCB_SIZE_BITS;
    assert_eq!((endpoint, root, tcb), (64, 64, 2048));
    let align = |w: u64, size: u64| (w + size - 1) & !(size - 1);
    let mut worst = 0u64;
    for start in 0..tcb {
        let mut w = start;
        for size in [endpoint, root, tcb] {
            w = align(w, size) + size;
        }
        worst = worst.max(w - start);
    }
    // 64 + 64 + alignment padding to 2048 + 2048, bounded by
    // 4223 B worst case — about 0.101% of the 4 MiB bootstrap
    // untyped (order 10). Spawn admission therefore fails on
    // untyped only if earlier boot legs already consumed all but
    // the last ~4 KiB, which is runtime state, not F1 cost.
    assert_eq!(worst, 4223, "spawn untyped worst-case delta (wave47)");
    assert!(
        worst * 100 < (4 << 20),
        "spawn delta under 1% of bootstrap untyped"
    );
    // Pool/registry/CDT legs: 64 of 65536 CNode pool slots, one
    // registry entry each in the endpoint/CNode/TCB tables (256
    // each), three CDT roots (one per retype insert) plus two
    // derived nodes (server-local mints) of 2048. The shell grant
    // behind a successful spawn adds two more derived nodes.
    assert_eq!(1u64 << 6, 64);
    assert!(64 * 100 < 65536, "server root under 0.1% of slot pool");
    assert_eq!(
        3 + 2 + 2,
        7,
        "CDT nodes: 3 roots + 2 server mints + 2 shell mints"
    );
    assert!(7 * 100 < 2048, "spawn+grant CDT use under 0.4% of CDT pool");
    // Source anchors for the pool constants used above.
    let space = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
    for needle in [
        "const BOOTSTRAP_UNTYPED_ORDER: usize = 10;",
        "const MAX_REGISTRY_ENDPOINTS: usize = 256;",
        "const MAX_REGISTRY_CNODES: usize = 256;",
        "const MAX_REGISTRY_TCBS: usize = 256;",
    ] {
        assert!(
            space.contains(needle),
            "pool constant anchor: {needle} (wave47)"
        );
    }
    let cnode = crate::source_pins::read_anchor("kernel/src/cap/cnode.rs");
    assert!(cnode.contains("const CNODE_POOL_SIZE: usize = 65536;"));
    let cdt = crate::source_pins::read_anchor("kernel/src/cap/cdt.rs");
    assert!(cdt.contains("pub const MAX_CDT_NODES: usize = 2048;"));
}

#[test]
fn wave47_retype_refusal_rolls_back_watermark_and_registry() {
    // Kernel admission cleanup: retype_into_slot consumes the
    // untyped watermark before the fallible registry/slot-pool
    // allocation and the CDT-root-assigning insert. A refusal
    // there must restore the watermark and free the allocated
    // registry object; otherwise each refused spawn leg leaks
    // untyped bytes (and possibly a dead registry entry aliasing
    // the leaked range) with no capability published.
    let space = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
    let retype_start = space
        .find("fn retype_into_slot(")
        .expect("retype_into_slot missing");
    let retype_end = space[retype_start..]
        .find("fn resolve_dest_cnode(")
        .map(|o| retype_start + o)
        .expect("resolve_dest_cnode missing");
    let retype = &space[retype_start..retype_end];
    let snapshot = retype
        .find("watermark_before")
        .expect("watermark snapshot missing (wave47)");
    let consume = retype
        .find("untyped.retype(object_type, object_size_bits, count)")
        .expect("untyped consumption missing");
    let rollback = retype
        .find("untyped.watermark = watermark_before;")
        .expect("watermark rollback missing (wave47)");
    assert!(
        snapshot < consume && consume < rollback,
        "snapshot, consume, rollback ordering (wave47)"
    );
    assert!(
        retype.contains("if constructed.is_err()"),
        "rollback gated on construction refusal (wave47)"
    );
    assert!(
        retype.contains("self.free_retyped_object(new_cap.cap_type, new_cap.object_ref);"),
        "insert refusal frees the registry object (wave47)"
    );
    // The insert still goes through the CDT-root-assigning path,
    // exactly once.
    assert_eq!(
        retype
            .matches("insert_cap_slot(root_cnode_id, dest_slot, new_cap.clone())")
            .count(),
        1,
        "retype insert census (wave47)"
    );
    // free_retyped_object covers every retypeable registry table.
    let free_start = space
        .find("fn free_retyped_object(")
        .expect("free_retyped_object missing (wave47)");
    let free_end = space[free_start..]
        .find("fn get_object<")
        .map(|o| free_start + o)
        .expect("get_object missing");
    let free = &space[free_start..free_end];
    for table in [
        "self.endpoints",
        "self.notifications",
        "self.cnodes",
        "self.tcbs",
        "self.frames",
    ] {
        assert!(free.contains(table), "free covers {table} (wave47)");
    }
}

// --------------------------------------------------------------------
// Wave47 lane3, second task: leak-on-refusal in the admission
// paths adjacent to retype. Findings, all fixed in production:
// (1) create_root_cspace orphaned the root CNode, PMM blocks,
//     untyped registry entries, and CDT roots on any mid-sequence
//     refusal; MMIO/framebuffer insert refusals leaked registry
//     entries even on the success path.
// (2) Both frame-map doors installed the PTE before recording
//     mapping metadata, and add_mapping silently dropped the
//     record when the 4-slot table was full — an unrecorded
//     mapping invisible to unmap/teardown.
// (3) copy/mint leaked the derived CDT node on insert refusal;
//     move dropped the removed cap if the destination vanished;
//     IPC deposit leaked derived nodes on a mid-loop refusal.
//     (Prechecks under CAP_SPACE made these unreachable; the
//     rollback is now structural.)
// (4) SYS_VSPACE_MAP_ANON left the partial range mapped on a
//     mid-range refusal, frames named by no metadata.
// (5) TCB_CONFIGURE reconfigure provisioned over the live
//     previous stack mapping at the deterministic VA, then
//     releasing the previous stack unmapped the new one and
//     leaked its frame; it also overwrote any other live
//     mapping at that VA without checking.
// Clean dispositions, no change: endpoint/notification retype
// variants share the rolled-back retype_into_slot; component
// consumer spawn rolls back CSpace/VSpace/stack on every refusal;
// TCB start allocates nothing; map_page intermediate-table growth
// on OOM stays linked and reusable by the owning VSpace.
// --------------------------------------------------------------------

fn wave47_window<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
    let s = src.find(start).expect("wave47 window start missing");
    let rest = &src[s..];
    let e = rest.find(end).expect("wave47 window end missing");
    &rest[..e]
}

#[test]
fn wave47_create_root_cspace_rolls_back_on_refusal() {
    let space = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
    let root = wave47_window(&space, "fn create_root_cspace(", "fn retype_into_slot(");
    // Every PMM allocation is tracked before the next fallible
    // step: bootstrap + frame + five agent blocks = 7 tracked
    // pushes into an 8-slot table.
    assert_eq!(
        root.matches("pmm_blocks[pmm_count] =").count(),
        3,
        "bootstrap, frame, and agent-loop PMM tracking sites (wave47)"
    );
    assert!(root.contains("let mut pmm_blocks = [(PhysAddr::ZERO, 0usize); 8];"));
    // Rollback gated on refusal, in ownership order: slot clear
    // + CDT revoke, untyped registry, PMM, root CNode.
    let gate = root
        .find("if constructed.is_err()")
        .expect("rollback gate missing (wave47)");
    let rollback = &root[gate..];
    let order = [
        "cdt.revoke(cap.cdt_node);",
        "self.untypeds[(id - 1) as usize] = None;",
        "crate::mm::pmm::PMM.lock().free(base, order);",
        "self.cnodes[(root_cnode_id - 1) as usize] = None;",
    ];
    let mut cursor = 0usize;
    for leg in order {
        let pos = rollback[cursor..]
            .find(leg)
            .unwrap_or_else(|| panic!("rollback leg missing or out of order: {leg}"))
            + cursor;
        cursor = pos + leg.len();
    }
    // MMIO/framebuffer insert refusals free the registry entry
    // immediately (success-path leak), and reserved phys is
    // never PMM-freed: the only PMM free in the function is the
    // tracked-block rollback.
    assert_eq!(
        root.matches("self.untypeds[(ut_id - 1) as usize] = None;")
            .count(),
        2,
        "MMIO and framebuffer insert-refusal registry frees (wave47)"
    );
    assert_eq!(
        root.matches("PMM.lock().free(").count(),
        1,
        "only tracked PMM blocks are freed (wave47)"
    );
}

#[test]
fn wave47_frame_map_refuses_before_pte_when_metadata_full() {
    let space = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
    assert!(
        space.contains("pub(crate) fn has_free_mapping_slot(&self) -> bool"),
        "metadata-full precheck exists (wave47)"
    );
    assert!(
        space.contains(") -> bool {\n        let mapping = FrameMapping {"),
        "add_mapping reports refusal instead of dropping silently (wave47)"
    );
    let sys = crate::source_pins::read_anchor("kernel/src/syscall/mod.rs");
    for (door, end) in [
        ("SYS_FRAME_MAP => {", "SYS_FRAME_UNMAP => {"),
        ("SYS_VSPACE_MAP_FRAME => {", "SYS_IOPORT_ENABLE => {"),
    ] {
        let arm = wave47_window(&sys, door, end);
        let precheck = arm
            .find("if !frame_obj.has_free_mapping_slot()")
            .expect("metadata precheck missing (wave47)");
        let map = arm.find(".map_page(").expect("map_page missing");
        let record = arm
            .find("if !frame_obj.add_mapping(")
            .expect("checked add_mapping missing (wave47)");
        assert!(
            precheck < map && map < record,
            "{door}: precheck, map, checked record ordering (wave47)"
        );
        assert!(
            arm.contains("frame mapping metadata table full"),
            "{door}: typed refusal (wave47)"
        );
    }
}

#[test]
fn wave47_copy_mint_move_deposit_refusal_rollback() {
    let space = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
    // Copy and mint both revoke the derived node on insert refusal.
    assert_eq!(
        space.matches("CDT.lock().revoke(derived_node);").count(),
        2,
        "copy and mint derived-node rollback (wave47)"
    );
    let mv = wave47_window(
        &space,
        "fn move_cap_between_slots(",
        "fn ioport_ranges_for_root(",
    );
    assert!(
        mv.contains("root_cnode.insert(source_slot, cap);"),
        "move restores the removed cap on destination refusal (wave47)"
    );
    let deposit = wave47_window(
        &space,
        "fn deposit_ipc_caps_transactional(",
        "fn test_create_cnode(",
    );
    assert!(
        deposit.contains("let Some(node) = derived else {"),
        "deposit derive refusal is handled, not `?`-leaked (wave47)"
    );
    assert!(
        deposit.contains("failed to derive IPC capability CDT node"),
        "deposit refusal reason preserved (wave47)"
    );
}

#[test]
fn wave47_map_anon_and_stack_reconfigure_rollback() {
    let sys = crate::source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let anon = wave47_window(&sys, "SYS_VSPACE_MAP_ANON => {", "SYS_VIRTIO_SETUP_QUEUE => {");
    assert!(
        anon.contains("let mut mapped_pages = 0u64;"),
        "map-anon tracks the partial range (wave47)"
    );
    let rollback = anon
        .find("for i in 0..mapped_pages {")
        .expect("map-anon rollback loop missing (wave47)");
    let unmap = anon[rollback..]
        .find("if let Ok(phys) = vmm.unmap_page(v) {")
        .expect("map-anon rollback unmaps before freeing (wave47)");
    assert!(unmap > 0);
    // Stack reconfigure: previous read before provisioning,
    // reuse in place, overwrite refusal, cleanup respects reuse.
    let arm = wave47_window(&sys, "SYS_TCB_CONFIGURE => {", "SYS_TCB_START => {");
    let prev = arm
        .find("let previous_provisioned =")
        .expect("previous stack read missing (wave47)");
    let provision = arm
        .find("provision_stack_frame(vspace_root, stack_va)")
        .expect("stack provisioning call missing (wave47)");
    assert!(
        prev < provision,
        "previous stack read precedes provisioning (wave47)"
    );
    assert_eq!(
        arm.matches("auto-stack VA already mapped").count(),
        2,
        "both overwrite-refusal legs (wave47)"
    );
    assert_eq!(
        arm.matches("if !reused_previous_stack {").count(),
        3,
        "re-walk, commit-Ok, and commit-Err legs respect reuse (wave47)"
    );
    let helpers = crate::source_pins::read_anchor("kernel/src/syscall/helpers.rs");
    let release = wave47_window(
        &helpers,
        "pub(super) fn release_provisioned_user_stack(",
        "pub(super) fn bound_tcb_identity(",
    );
    assert!(
        release.contains("Ok(unmapped) if unmapped == stack_phys => {}"),
        "release verifies the unmapped frame before freeing (wave47)"
    );
}

#[test]
fn wave47_stack_reuse_verifies_live_pte_before_zeroing() {
    // Lane 8 ressalva: reuse previously trusted the provisioned
    // record alone. If the VSpace owner unmapped/remapped the
    // deterministic stack VA, zeroing old_phys could corrupt a
    // frame now serving another purpose and the delivered stack
    // top would name an unmapped/foreign page. The live
    // translation must still resolve to the recorded frame
    // before any zeroing; mismatch refuses with zero mutation.
    let sys = crate::source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let arm = wave47_window(&sys, "SYS_TCB_CONFIGURE => {", "SYS_TCB_START => {");
    assert_eq!(
        arm.matches("previous auto-stack VA no longer maps the recorded frame")
            .count(),
        1,
        "exactly one stale-PTE reuse refusal (wave47 lane8 ressalva)"
    );
    let check = arm
        .find(".translate(stack_va)\n                            != Some(old_phys)")
        .expect("live-PTE verification against recorded frame missing (wave47)");
    let zero = arm
        .find("core::ptr::write_bytes(ptr, 0, PAGE_SIZE as usize);")
        .expect("reuse zeroing missing (wave47)");
    assert!(
        check < zero,
        "PTE verification precedes zeroing the recorded frame (wave47)"
    );
    // The refusal returns before the reuse tuple is produced and
    // before any provisioning: no fresh frame is mapped over the
    // unknown state and the previous record stays untouched.
    let refusal = arm[check..]
        .find("return u64::MAX;")
        .expect("stale-PTE refusal must return u64::MAX (wave47)")
        + check;
    assert!(
        refusal < zero,
        "stale-PTE refusal returns before zeroing (wave47)"
    );
}

#[test]
fn wave47_policy_migrate_resolve_tid_to_identity_atomically() {
    // Lane 3 prep3 ABA defect: SYS_POLICY_INJECT and SYS_TCB_MIGRATE
    // resolved target_tid to a bare index, then acted on whoever
    // occupied the slot at mutation time. A recycled slot received
    // another thread's budget/migration; a dying occupant got the
    // budget mutated and then an error from the priority leg
    // (partial application); an emptied slot returned silent Ok.
    // The scan must capture (index, generation) under the same slot
    // lock that matched the TID, and every mutation door must
    // revalidate generation + !dying under lock before moving a
    // field.
    let sched = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let sys = crate::source_pins::read_anchor("kernel/src/syscall/mod.rs");

    // The bare-index TID resolver is gone from both files; the
    // identity resolver is the only TID door.
    assert_eq!(
        sched.matches("thread_idx_by_tid").count() + sys.matches("thread_idx_by_tid").count(),
        0,
        "bare-index TID resolver removed (wave47 ABA)"
    );
    let scan = wave47_window(
        &sched,
        "pub fn thread_identity_by_tid(",
        "fn timer_tick_inner(",
    );
    let tid_match = scan
        .find("if entry.tcb.tid == tid {")
        .expect("scan matches TID under slot lock (wave47 ABA)");
    let capture = scan
        .find("return Some(TcbIdentity::new(idx, entry.tcb.generation));")
        .expect("scan captures generation with the TID match (wave47 ABA)");
    assert!(
        tid_match < capture,
        "generation captured inside the TID-match arm (wave47 ABA)"
    );

    // Policy: one atomic scheduler door. Generation + !dying are
    // revalidated before the first sched_ctx write, and the
    // priority cap commits in the same critical section -- no
    // budget-then-priority split across locks.
    let apply = wave47_window(
        &sched,
        "pub fn apply_policy_identity(",
        "/// Suspend thread execution.",
    );
    let revalidate = apply
        .find("if !identity.matches(thread_idx, entry.tcb.generation) || entry.tcb.dying {")
        .expect("apply revalidates identity + !dying under lock (wave47 ABA)");
    let budget_write = apply
        .find("entry.sched_ctx.budget = new_budget;")
        .expect("apply writes budget (wave47 ABA)");
    let priority_write = apply
        .find("entry.tcb.priority = new_priority;")
        .expect("apply writes capped priority (wave47 ABA)");
    assert!(
        revalidate < budget_write && budget_write < priority_write,
        "revalidation precedes budget and priority commit (wave47 ABA)"
    );
    // Refusal is an error, never silent Ok, and a failed ready
    // relink rolls the fields back before refusing.
    assert!(
        apply.contains("return Err(\"stale thread identity\");"),
        "stale/dying policy target refuses (wave47 ABA)"
    );
    let rollback = apply
        .find("entry.sched_ctx.budget = old_budget;")
        .expect("relink failure rolls budget back (wave47 ABA)");
    let refuse = apply
        .find("return Err(\"thread changed while applying policy\");")
        .expect("relink failure refuses (wave47 ABA)");
    assert!(
        rollback < refuse,
        "rollback precedes the relink refusal (wave47 ABA)"
    );

    // sys_policy_inject goes through identity + the atomic door and
    // no longer touches THREADS/sched_ctx directly.
    let inject = wave47_window(&sys, "fn sys_policy_inject(", "\n}\n");
    assert_eq!(
        inject.matches("scheduler::thread_identity_by_tid(rules.target_tid)").count(),
        1,
        "policy inject resolves TID to identity once (wave47 ABA)"
    );
    assert_eq!(
        inject.matches("scheduler::apply_policy_identity(").count(),
        1,
        "policy inject uses the atomic door once (wave47 ABA)"
    );
    assert_eq!(
        inject.matches(".sched_ctx").count(),
        0,
        "policy inject never mutates sched_ctx directly (wave47 ABA)"
    );
    assert_eq!(
        inject.matches("set_thread_priority_identity").count(),
        0,
        "no separate priority leg after budget mutation (wave47 ABA)"
    );

    // Migrate: both legs take the scanned identity; the other-thread
    // leg calls the identity door, not the bare-index wrapper.
    let mig_arm = wave47_window(&sys, "SYS_TCB_MIGRATE => {", "SYS_SET_AFFINITY => {");
    assert_eq!(
        mig_arm.matches("scheduler::thread_identity_by_tid(target_tid)").count(),
        1,
        "migrate resolves TID to identity once (wave47 ABA)"
    );
    assert!(
        mig_arm.contains("scheduler::request_current_thread_migration(target_identity, target_cpu)"),
        "self-migration takes the scanned identity (wave47 ABA)"
    );
    assert!(
        mig_arm.contains("scheduler::migrate_thread_core_identity("),
        "other-thread migration uses the identity door (wave47 ABA)"
    );
    assert_eq!(
        mig_arm.matches("scheduler::migrate_thread_core(target").count(),
        0,
        "bare-index migrate wrapper not used by the syscall (wave47 ABA)"
    );

    // Self-migration revalidates generation + !dying under the slot
    // lock before recording the pending target.
    let self_mig = wave47_window(
        &sched,
        "pub fn request_current_thread_migration(",
        "/// Configure user thread execution context.",
    );
    let self_revalidate = self_mig
        .find("if !identity.matches(thread_idx, entry.tcb.generation) || entry.tcb.dying {")
        .expect("self-migration revalidates identity + !dying (wave47 ABA)");
    let record = self_mig
        .find("entry.tcb.pending_migration_target = Some(target_cpu as u8);")
        .expect("self-migration records pending target (wave47 ABA)");
    assert!(
        self_revalidate < record,
        "self-migration revalidation precedes recording (wave47 ABA)"
    );

    // SYS_TCB_BIND_THREAD shared the shape (generation re-read from
    // the bare index after the scan); it resolves identity at the
    // scan now too.
    let bind_arm = wave47_window(&sys, "SYS_TCB_BIND_THREAD => {", "SYS_TCB_SET_PRIORITY => {");
    assert_eq!(
        bind_arm.matches("scheduler::thread_identity_by_tid(frame.rsi)").count(),
        1,
        "bind-thread resolves TID to identity at the scan (wave47 ABA)"
    );
}
