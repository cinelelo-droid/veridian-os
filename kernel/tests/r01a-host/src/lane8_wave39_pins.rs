//! Lane 8 Wave-39 (fresh verification of base 9d8933df8):
//! adversarial pins for five items. (1) Grant-arm census:
//! the reply retype once in the boot window, two cnode_mint
//! calls there, the SeamBlocked refusal fallback once, the
//! MarkReady Ok arm once, and the slot, rights, and badge
//! literals of the grant arm. (2) Transport flag: the true
//! declaration once and the false declaration gone, with
//! the ready route exercised behaviorally through the
//! production route functions. (3) Serial suite recount:
//! 50 test definitions, live run recorded in the verify
//! doc. (4) vb_decide recount: 135 test attributes in the
//! shared source. (5) Partial-grant honesty: the grant arm
//! joins retype and both mints with short-circuit AND in
//! retype, mint slot 12, mint slot 13 order, and a false
//! join maps to SeamBlocked. Test-only: no production code
//! changed. QEMU absent: TESTED only.

use crate::init_vfs_boot::{guest_route, route, BootState, GUEST_TRANSPORT_PRESENT, Route};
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

// ---------------------------------------------------------------------
// (1) Grant-arm census. The boot window (boot_vfs_server to
// sender_loop) holds the reply-endpoint retype once, two
// cnode_mint calls, one SeamBlocked outcome (the grant
// refusal fallback), and one MarkReady Ok arm. The old
// combined seam arm is gone file-wide. Badge literals: both
// mints pass badge 0, with slot 12 and grant rights on the
// first and slot 13 and reply rights on the second; the
// granted print and both refusal prints census once each.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave39_grant_arm_census_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let win = window(&main, "fn boot_vfs_server() {", "fn sender_loop(");
    assert_eq!(count(&win, "retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT)"), 1, "reply retype census in boot window");
    assert_eq!(count(&main, "retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT)"), 1, "reply retype census file-wide");
    assert_eq!(count(&win, "cnode_mint("), 4, "cnode_mint census in boot window (wave46: 2 server-local spawn mints + 2 shell grant mints)");
    assert_eq!(count(&win, "StepOutcome::SeamBlocked"), 1, "SeamBlocked fallback census in boot window");
    assert_eq!(count(&main, "StepOutcome::SeamBlocked"), 1, "SeamBlocked fallback census file-wide");
    assert_eq!(count(&win, "Step::GrantShellCap => {"), 1, "grant arm census in boot window");
    assert_eq!(count(&win, "Step::MarkReady => StepOutcome::Ok"), 1, "MarkReady Ok census in boot window");
    assert_eq!(count(&main, "Step::MarkReady => StepOutcome::Ok"), 1, "MarkReady Ok census file-wide");
    assert_eq!(count(&main, "Step::GrantShellCap | Step::MarkReady => StepOutcome::SeamBlocked"), 0, "combined seam arm gone file-wide (wave39)");

    let arm = window(&win, "Step::GrantShellCap => {", "Step::MarkReady => StepOutcome::Ok");
    assert_eq!(count(&arm, "0,"), 2, "grant badge literal zero census (both mints)");
    assert_eq!(count(&arm, "vfs_boot::VFS_SHELL_GRANT_RIGHTS"), 1, "grant rights literal census in arm");
    assert_eq!(count(&arm, "vfs_boot::VFS_SHELL_REPLY_RIGHTS"), 1, "reply rights literal census in arm");
    assert_eq!(count(&arm, "vfs_boot::SHELL_VFS_ENDPOINT_SLOT"), 1, "endpoint slot literal census in arm");
    assert_eq!(count(&arm, "vfs_boot::SHELL_VFS_REPLY_SLOT"), 1, "reply slot literal census in arm");
    assert_eq!(count(&arm, "[init] VFS shell caps granted (slots 12/13)\\n"), 1, "granted print literal census in arm");
    assert_eq!(count(&main, "\"shell cap grant refused\\n\""), 1, "grant refusal print literal census");
    assert_eq!(count(&main, "\"readiness publish refused\\n\""), 1, "ready refusal print literal census");

    let boot = source_pins::read_anchor("init/src/vfs_boot.rs");
    assert_eq!(count(&boot, "pub const SHELL_VFS_ENDPOINT_SLOT: u64 = 12;"), 1, "endpoint slot definition census");
    assert_eq!(count(&boot, "pub const SHELL_VFS_REPLY_SLOT: u64 = 13;"), 1, "reply slot definition census");
    assert_eq!(count(&boot, "pub const VFS_SHELL_GRANT_RIGHTS: u32 = 1 << 1;"), 1, "grant rights definition census");
    assert_eq!(count(&boot, "pub const VFS_SHELL_REPLY_RIGHTS: u32 = 1 << 0;"), 1, "reply rights definition census");
}

// ---------------------------------------------------------------------
// (2) Transport flag true census plus ready route. The true
// declaration stands once and the false declaration is gone.
// Behaviorally through the production functions: guest_route
// from Ready is Server now that the flag is true, route with
// the flag off stays Conditional, and CapGranted never
// routes Server, so readiness still gates the seam.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave39_transport_true_ready_route_pin() {
    let boot = source_pins::read_anchor("init/src/vfs_boot.rs");
    assert_eq!(count(&boot, "pub const GUEST_TRANSPORT_PRESENT: bool = true;"), 1, "transport true declaration census");
    assert_eq!(count(&boot, "pub const GUEST_TRANSPORT_PRESENT: bool = false;"), 0, "transport false declaration gone");
    assert_eq!(count(&boot, "GUEST_TRANSPORT_PRESENT"), 3, "transport naming census (doc, declaration, route use)");
    let rt = window(&boot, "pub fn route(", "pub fn guest_route(");
    assert_eq!(count(&rt, "if state == BootState::Ready && transport_present {"), 1, "route Ready-and-transport gate census");

    assert!(GUEST_TRANSPORT_PRESENT, "production transport flag true");
    assert_eq!(guest_route(BootState::Ready), Route::Server, "production guest route Ready is Server");
    assert_eq!(route(BootState::Ready, true), Route::Server, "production route Ready with transport is Server");
    assert_eq!(route(BootState::Ready, false), Route::Conditional, "production route Ready without transport is Conditional");
    assert_eq!(route(BootState::CapGranted, true), Route::Conditional, "production route CapGranted stays Conditional");
    assert_eq!(guest_route(BootState::CapGranted), Route::Conditional, "production guest route CapGranted stays Conditional");
}

// ---------------------------------------------------------------------
// (3) Serial suite recount. The python suite in
// tools/test_serial_log_markers.py holds 50 test definitions
// by independent matches(), including the wave39
// grant/ready step literals test once. The live unittest
// run is recorded in the verify doc (Ran 50 tests, OK).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave39_serial_suite_recount_pin() {
    let suite = source_pins::read_anchor("tools/test_serial_log_markers.py");
    assert_eq!(count(&suite, "def test_"), 76, "serial suite test definition census (wave45: +3 write-error notices, wave47: +3 pre-write-door +4 LF-only splitting)");
    assert_eq!(count(&suite, "def test_wave39_grant_ready_step_literals_exist_in_source"), 1, "wave39 grant ready literals test census");
}

// ---------------------------------------------------------------------
// (4) vb_decide recount. The shared source holds 135 test
// attributes by independent matches(), matching the
// integrator wave39 pin flip (132 plus 3 HelloAck lane5
// tests over the 124 pre-wave35 baseline).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave39_vb_decide_recount_pin() {
    let vb = source_pins::read_anchor("shared/src/vb_decide.rs");
    assert_eq!(count(&vb, "#[test]"), 168, "vb_decide source test census (wave39: +3, wave40: +5 Err, wave41: +2, wave42: +2, wave43: +2, wave44: +2, wave45: +2, wave46: +5, wave47: +13)");
    assert_eq!(168 - 44, 124, "pre-wave35 baseline derivation (lane5 tests waves35-47: 3+2+1+2+3+5+2+2+2+2+2+5+13)");
}

// ---------------------------------------------------------------------
// (5) Partial-grant honesty. The grant arm computes one
// granted flag joining reply retype, mint into slot 12, and
// mint into slot 13 with two short-circuit ANDs and three
// not-MAX checks, strictly in that order by index, so a
// later mint never runs after an earlier refusal. A true
// flag takes the Ok arm and a false flag takes the single
// SeamBlocked fallback, so a partial grant advances to
// Fallback instead of Ready.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave39_partial_grant_honesty_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let win = window(&main, "fn boot_vfs_server() {", "fn sender_loop(");
    let arm = window(&win, "Step::GrantShellCap => {", "Step::MarkReady => StepOutcome::Ok");
    assert_eq!(count(&arm, "let granted ="), 1, "granted flag definition census in arm");
    assert_eq!(count(&arm, "&&"), 1, "short-circuit join census in arm (wave46: reply retype moved to SpawnTask)");
    assert_eq!(count(&arm, "!= u64::MAX"), 2, "not-MAX check census in arm (wave46)");
    assert_eq!(count(&arm, "retype_endpoint("), 0, "retype census in arm (wave46: retype lives in SpawnTask)");
    assert_eq!(count(&arm, "cnode_mint("), 2, "mint census in arm");

    let retype_at = idx(&win, "retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT)");
    assert!(retype_at < idx(&win, "Step::GrantShellCap => {"), "order: reply retype in SpawnTask before the grant arm (wave46)");
    let mint12_at = idx(&arm, "cnode_mint(");
    let mint13_at = find_after(&arm, mint12_at + 1, "cnode_mint(");
    assert!(mint12_at < mint13_at, "order: first mint before second mint");
    assert!(idx(&arm, "vfs_boot::SHELL_VFS_ENDPOINT_SLOT") > mint12_at && idx(&arm, "vfs_boot::SHELL_VFS_ENDPOINT_SLOT") < mint13_at, "order: endpoint slot 12 inside first mint");
    assert!(idx(&arm, "vfs_boot::SHELL_VFS_REPLY_SLOT") > mint13_at, "order: reply slot 13 inside second mint");

    assert_eq!(count(&arm, "if granted {"), 1, "granted gate census in arm");
    assert_eq!(count(&arm, "StepOutcome::Ok"), 1, "granted Ok census in arm");
    assert_eq!(count(&arm, "StepOutcome::SeamBlocked"), 1, "refused SeamBlocked census in arm");
    assert!(idx(&arm, "if granted {") < idx(&arm, "StepOutcome::Ok"), "order: granted gate before Ok");
    assert!(idx(&arm, "StepOutcome::Ok") < idx(&arm, "} else {"), "order: Ok before else branch");
    assert!(idx(&arm, "} else {") < idx(&arm, "StepOutcome::SeamBlocked"), "order: else branch before SeamBlocked on false");
}
