//! Lane 1 Wave-46: pre-F1 baseline pins for the shell cap grant.
//! TESTED only, never BOOTED; QEMU absent. No production change.
//!
//! SCOPE SPLIT (body-derived): `init/src/vfs_boot.rs` owns the
//! pure plan (`Step::GrantShellCap` in `PLAN`, the `advance`
//! state machine, slot/rights constants, seam flags); the arm
//! BODY that executes the grant lives in the `boot_vfs_server`
//! executor in `init/src/main.rs` (`Step::GrantShellCap => {..}`).
//! These pins cover both halves, but ONLY the invariants the
//! parallel F1 wave (dedicated server cspace; see the wave41-45
//! F1 pins) must NOT change:
//!   * the two shell mints: WRITE-only into shell slot 12 from
//!     the request-endpoint parent (2101), then READ-only into
//!     shell slot 13 from the reply-endpoint parent (2102),
//!     dest root `CPTR_SHELL_CSPACE_ROOT`, badge 0 both; the
//!     reply mint is short-circuit gated on the slot-12 mint
//!     landing (`endpoint_granted && cnode_mint(..reply..)`);
//!   * ordering: grant before `MarkReady` in `PLAN` and in the
//!     executor match; readiness only from `CapGranted`;
//!     `GUEST_TRANSPORT_PRESENT` true, so `Ready` routes
//!     `Server` and every earlier state routes `Conditional`;
//!   * fail-closed partial grant: any refusal maps the grant
//!     step to `SeamBlocked` -> `Fallback(GrantShellCap)`, and
//!     when slot 12 landed but slot 13 refused, the arm
//!     deliberately revokes the request parent in the init
//!     cspace (`cnode_revoke(CPTR_VFS_ENDPOINT)`), whose CDT
//!     cascade sweeps the minted shell child (no direct
//!     foreign-slot revoke exists; wave41 proc pins).
//!
//! DELIBERATELY NOT PINNED (F1 is expected to change these):
//! where the reply-parent retype sits relative to `SpawnTask`
//! (today inside the grant arm; F1 moves it before the server
//! CONFIGURE -- only the existence edge retype < reply mint,
//! in the whole `boot_vfs_server` window, is pinned), the
//! serve-side endpoint cptrs, any server-root const / slot
//! 2103 / server-local slots, the total `cnode_mint(` census
//! in the boot window (F1 adds server-local mints), the
//! `SpawnTask` configure arguments, and the `PLAN` length
//! (only relative grant-before-ready order is pinned).

use crate::init_vfs_boot::{
    BootState, CPTR_VFS_ENDPOINT, CPTR_VFS_REPLY_ENDPOINT, GUEST_TRANSPORT_PRESENT,
    PLAN, Route, SHELL_VFS_ENDPOINT_SLOT, SHELL_VFS_REPLY_SLOT, Step, StepOutcome,
    VFS_SHELL_GRANT_RIGHTS, VFS_SHELL_REPLY_RIGHTS, advance, guest_route, route,
};
use crate::source_pins;
use crate::syscall_abi::{CAP_RIGHT_GRANT, CAP_RIGHT_READ, CAP_RIGHT_WRITE};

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
    src.find(needle).unwrap_or_else(|| panic!("anchor must exist"))
}

fn flat(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

fn boot_window(main: &str) -> &str {
    window(main, "fn boot_vfs_server() {", "fn sender_loop(")
}

fn grant_window(boot: &str) -> &str {
    window(boot, "Step::GrantShellCap => {", "Step::MarkReady =>")
}

// ---------------------------------------------------------------------
// (1) The two shell mints, exact tuples: source parent, shell
//     root dest, slot, single-bit rights, badge 0; slot 12
//     before slot 13; reply mint gated on `endpoint_granted`.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave46_shell_grant_mint_tuples_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let boot = boot_window(&main);
    let grant = grant_window(boot);
    let flat_grant = flat(grant);

    let mint12 = "cnode_mint(vfs_boot::CPTR_VFS_ENDPOINT,CPTR_SHELL_CSPACE_ROOT,vfs_boot::SHELL_VFS_ENDPOINT_SLOT,vfs_boot::VFS_SHELL_GRANT_RIGHTS,0,)!=u64::MAX";
    let mint13 = "cnode_mint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT,CPTR_SHELL_CSPACE_ROOT,vfs_boot::SHELL_VFS_REPLY_SLOT,vfs_boot::VFS_SHELL_REPLY_RIGHTS,0,)!=u64::MAX";
    assert_eq!(count(&flat_grant, mint12), 1, "slot12 WRITE mint tuple census");
    assert_eq!(count(&flat_grant, mint13), 1, "slot13 READ mint tuple census");
    assert!(
        idx(grant, "SHELL_VFS_ENDPOINT_SLOT") < idx(grant, "SHELL_VFS_REPLY_SLOT"),
        "grant order: slot 12 mint before slot 13 mint"
    );
    // Short-circuit gating: mint13 is attempted only when the
    // slot-12 mint landed. Mint12 is attempted unconditionally
    // (F1 wave46): the reply parent retype moved into the spawn
    // arm, so reaching the grant arm proves the parent exists.
    assert_eq!(count(&flat_grant, "endpoint_granted&&cnode_mint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT"), 1, "reply mint gated on endpoint_granted census");
    assert_eq!(count(&flat_grant, "reply_ready&&cnode_mint(vfs_boot::CPTR_VFS_ENDPOINT"), 0, "slot12 mint reply_ready gate removed by F1 census");
    // Dest root is the shell cspace root cap, defined once.
    assert_eq!(count(&main, "const CPTR_SHELL_CSPACE_ROOT: u64 = 2001;"), 1, "shell cspace root const census");
}

// ---------------------------------------------------------------------
// (2) Grant constants from the mounted pure module: parents
//     stay 2101/2102 (F1 mint sources), slots 12/13, WRITE /
//     READ single bits with no GRANT and no cross bit.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave46_shell_grant_constants_pin() {
    assert_eq!(CPTR_VFS_ENDPOINT, 2101, "request parent slot value");
    assert_eq!(CPTR_VFS_REPLY_ENDPOINT, 2102, "reply parent slot value");
    assert_eq!(SHELL_VFS_ENDPOINT_SLOT, 12, "shell request slot value");
    assert_eq!(SHELL_VFS_REPLY_SLOT, 13, "shell reply slot value");
    assert_eq!(VFS_SHELL_GRANT_RIGHTS, CAP_RIGHT_WRITE, "slot12 rights are WRITE");
    assert_eq!(VFS_SHELL_REPLY_RIGHTS, CAP_RIGHT_READ, "slot13 rights are READ");
    assert_eq!(VFS_SHELL_GRANT_RIGHTS & CAP_RIGHT_READ, 0, "slot12 carries no READ");
    assert_eq!(VFS_SHELL_REPLY_RIGHTS & CAP_RIGHT_WRITE, 0, "slot13 carries no WRITE");
    assert_eq!(VFS_SHELL_GRANT_RIGHTS & CAP_RIGHT_GRANT, 0, "slot12 child holds no GRANT");
    assert_eq!(VFS_SHELL_REPLY_RIGHTS & CAP_RIGHT_GRANT, 0, "slot13 child holds no GRANT");

    // Source literals in the pure module, once each.
    let boot_src = source_pins::read_anchor("init/src/vfs_boot.rs");
    for lit in [
        "pub const CPTR_VFS_ENDPOINT: u64 = 2101;",
        "pub const CPTR_VFS_REPLY_ENDPOINT: u64 = 2102;",
        "pub const SHELL_VFS_ENDPOINT_SLOT: u64 = 12;",
        "pub const SHELL_VFS_REPLY_SLOT: u64 = 13;",
        "pub const VFS_SHELL_GRANT_RIGHTS: u32 = 1 << 1;",
        "pub const VFS_SHELL_REPLY_RIGHTS: u32 = 1 << 0;",
    ] {
        assert_eq!(count(&boot_src, lit), 1, "vfs_boot literal census {lit}");
    }
}

// ---------------------------------------------------------------------
// (3) Existence edge only (F1 may move the retype earlier):
//     the reply parent must be retyped before the slot-13
//     mint that names it as source, somewhere in the boot
//     executor window. Its arm-relative position is NOT pinned.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave46_shell_grant_reply_retype_precedes_reply_mint_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let boot = boot_window(&main);
    assert_eq!(count(boot, "retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT)"), 1, "reply retype census in boot window");
    let flat_boot = flat(boot);
    assert!(
        idx(&flat_boot, "retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT)")
            < idx(&flat_boot, "cnode_mint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT,CPTR_SHELL_CSPACE_ROOT"),
        "reply retype precedes the reply mint naming it as source"
    );
}

// ---------------------------------------------------------------------
// (4) Fail-closed partial grant: refusal -> SeamBlocked ->
//     Fallback(GrantShellCap) -> Conditional; slot-12-landed
//     cleanup revokes the request parent (CDT sweep).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave46_shell_grant_partial_fallback_revoke_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let boot = boot_window(&main);
    let grant = grant_window(boot);

    assert_eq!(count(grant, "StepOutcome::SeamBlocked"), 1, "grant refusal SeamBlocked census");
    assert_eq!(count(grant, "if endpoint_granted {"), 1, "partial-grant cleanup guard census");
    assert_eq!(count(grant, "cnode_revoke(vfs_boot::CPTR_VFS_ENDPOINT)"), 1, "parent revoke census in grant arm");
    assert!(
        idx(grant, "if endpoint_granted {") < idx(grant, "cnode_revoke(vfs_boot::CPTR_VFS_ENDPOINT)"),
        "cleanup revoke sits inside the endpoint_granted guard"
    );
    assert!(
        idx(grant, "cnode_revoke(vfs_boot::CPTR_VFS_ENDPOINT)") < idx(grant, "StepOutcome::SeamBlocked"),
        "cleanup revoke precedes the SeamBlocked outcome"
    );

    // Behavior: a refused grant (partial included, one outcome)
    // is terminal Fallback and never routes to the server.
    let stopped = advance(BootState::TaskRunning, Step::GrantShellCap, StepOutcome::SeamBlocked);
    assert_eq!(stopped, BootState::Fallback(Step::GrantShellCap), "refused grant falls back at GrantShellCap");
    assert_eq!(route(stopped, true), Route::Conditional, "fallback never routes Server");
    assert_eq!(guest_route(stopped), Route::Conditional, "guest fallback routes Conditional");
    assert_eq!(
        advance(stopped, Step::MarkReady, StepOutcome::Ok),
        BootState::Fallback(Step::GrantShellCap),
        "fallback is terminal; MarkReady cannot resurrect a refused grant"
    );
}

// ---------------------------------------------------------------------
// (5) Ordering vs MarkReady and GUEST_TRANSPORT_PRESENT:
//     PLAN and executor place grant before ready; readiness
//     only from CapGranted; transport present on this build.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave46_shell_grant_ready_ordering_pin() {
    let grant_at = PLAN.iter().position(|s| *s == Step::GrantShellCap).expect("grant step in PLAN");
    let ready_at = PLAN.iter().position(|s| *s == Step::MarkReady).expect("ready step in PLAN");
    assert!(grant_at < ready_at, "PLAN order: GrantShellCap before MarkReady");

    // State machine: grant Ok -> CapGranted (still Conditional),
    // then MarkReady Ok -> Ready (Server, transport present).
    let granted = advance(BootState::TaskRunning, Step::GrantShellCap, StepOutcome::Ok);
    assert_eq!(granted, BootState::CapGranted, "grant Ok lands CapGranted");
    assert_eq!(guest_route(granted), Route::Conditional, "CapGranted alone does not route Server");
    let ready = advance(granted, Step::MarkReady, StepOutcome::Ok);
    assert_eq!(ready, BootState::Ready, "MarkReady Ok from CapGranted lands Ready");
    assert_eq!(guest_route(ready), Route::Server, "Ready with transport routes Server");
    // Readiness cannot skip the grant out of order.
    assert_eq!(
        advance(BootState::TaskRunning, Step::MarkReady, StepOutcome::Ok),
        BootState::Fallback(Step::MarkReady),
        "MarkReady without CapGranted fails closed"
    );

    assert!(GUEST_TRANSPORT_PRESENT, "guest transport present on this build");
    let boot_src = source_pins::read_anchor("init/src/vfs_boot.rs");
    assert_eq!(count(&boot_src, "pub const GUEST_TRANSPORT_PRESENT: bool = true;"), 1, "transport flag literal census");

    // Executor match arm order mirrors PLAN order.
    let main = source_pins::read_anchor("init/src/main.rs");
    let boot = boot_window(&main);
    assert!(
        idx(boot, "Step::GrantShellCap => {") < idx(boot, "Step::MarkReady =>"),
        "executor order: grant arm before MarkReady arm"
    );
    assert_eq!(count(boot, "Step::MarkReady => StepOutcome::Ok"), 1, "MarkReady outcome census");
}
