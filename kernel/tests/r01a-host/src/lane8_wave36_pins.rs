//! Lane 8 Wave-36 (fresh verification of base 9f2fa3c3f):
//! adversarial pins for five items. (1) REPLY_RECV badge
//! recount: every frame.rdi writer in the SYS_REPLY_RECV arm
//! window takes a sender-badge form, and the receiver-cap
//! badge token appears zero times in that window. (2)
//! Accessor census recount: seven with_page_table_edit_locked
//! takes, zero PageTableEditGuard namings, four guard takes
//! in syscall/mod.rs. (3) Shell recv door recount: one
//! SYS_RECV asm shape in the shell window, reply slot 13
//! single-sourced with one main use, and Sent-gated recv
//! order send then gate then recv then notice in both file
//! command arms. (4) Closed-terminal recount: a real dirty
//! session driven independently (own ids) shows HELLO from
//! Closed answering Closed pure, with the mint counter
//! derived at literal 2 from the init and mint census.
//! (5) Derivation recount: the phase4-esp fixture recount is
//! fixture-side execution (76, recorded live run in the
//! verify doc); the harness textual derivation still
//! derives 62 here as the cross-check. Test-only: no
//! production code changed. QEMU absent: TESTED only.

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
// (1) REPLY_RECV badge recount. The arm window runs from the
// SYS_REPLY_RECV match arm to the SYS_POLICY_INJECT arm. Five
// frame.rdi writers live in it: the chained completion takes
// msg.badge once, the two immediate completions take
// message.badge twice, and the two pending-resume completions
// take pending.message.badge twice. Every form is a
// sender-badge form. The receiver-cap badge token censuses
// zero times in the window. Window scoping is load-bearing:
// the SYS_CALL fastpath delivery writes the waiting frame
// badge from its own endpoint cap outside this window, so
// the file-wide token census is one and the window census
// must stay zero.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave36_reply_recv_badge_census_pin() {
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let arm = window(&sys, "SYS_REPLY_RECV => {", "SYS_POLICY_INJECT => {");
    assert_eq!(count(&arm, "frame.rdi = msg.badge;"), 1, "chained completion sender-badge writer census");
    assert_eq!(count(&arm, "frame.rdi = message.badge;"), 2, "immediate completion sender-badge writer census");
    assert_eq!(count(&arm, "frame.rdi = pending.message.badge;"), 2, "pending completion sender-badge writer census");
    assert_eq!(count(&arm, "frame.rdi = endpoint_cap.badge;"), 0, "no receiver-cap badge writer in the arm window");
    assert_eq!(count(&arm, "endpoint_cap.badge"), 0, "receiver-cap badge token zero in the arm window");
    assert_eq!(count(&sys, "rx_frame.rdi = endpoint_cap.badge;"), 1, "fastpath sender-cap writer lives outside the arm window");
}

// ---------------------------------------------------------------------
// (2) Accessor census recount. File-wide over
// kernel/src/syscall/mod.rs by independent matches(): the
// closure accessor name takes seven times (the wave-17 to
// wave-20 sites plus the two wave-36 REPLY_RECV completion
// writes), the guard type is never named, and the blocking
// guard constructor is taken four times, each spelled as a
// let _edit take.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave36_accessor_census_pin() {
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    assert_eq!(count(&sys, "with_page_table_edit_locked"), 7, "syscall accessor takes census");
    assert_eq!(count(&sys, "PageTableEditGuard"), 0, "syscall guard type naming census");
    assert_eq!(count(&sys, "lock_page_table_edit()"), 4, "syscall guard takes census");
    assert_eq!(count(&sys, "let _edit = crate::mm::vmm::lock_page_table_edit();"), 4, "guard take spelling census");
}

// ---------------------------------------------------------------------
// (3) Shell recv door recount. The shell window runs from
// the shell_syscall wrapper to shell_entry. The raw SYS_RECV
// token censuses three times (one asm use plus two doc
// mentions); the asm shape itself censuses once, inside
// shell_vfs_try_recv, whose definition censuses once. The
// reply slot constant is defined once at literal 13 in
// vfs_boot.rs and used once in main.rs, in that asm operand.
// In execute_command each Ok arm runs send, then the Sent
// gate, then the recv attempt, then the conditional notice,
// in that strict order for both ls and cat.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave36_shell_recv_door_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let shell = window(&main, "fn shell_syscall", "fn shell_entry");
    assert_eq!(count(&shell, "SYS_RECV"), 3, "shell SYS_RECV token census (asm plus doc mentions)");
    assert_eq!(count(&shell, "inout(\"rax\") SYS_RECV => word0,"), 1, "shell SYS_RECV asm shape census");
    assert_eq!(count(&shell, "fn shell_vfs_try_recv()"), 1, "shell try_recv definition census");
    assert_eq!(count(&shell, "inout(\"rdi\") vfs_boot::SHELL_VFS_REPLY_SLOT => badge,"), 1, "shell reply slot asm operand census");

    let boot = source_pins::read_anchor("init/src/vfs_boot.rs");
    assert_eq!(count(&boot, "pub const SHELL_VFS_REPLY_SLOT: u64 = 13;"), 1, "reply slot definition literal census");
    assert_eq!(count(&boot, "SHELL_VFS_REPLY_SLOT"), 3, "reply slot vfs_boot census (wave37: const + two doc links)");
    assert_eq!(count(&main, "SHELL_VFS_REPLY_SLOT"), 2, "reply slot main census (wave39: recv use + grant mint dest)");

    let exec = window(&main, "fn execute_command", "fn shell_main");
    assert_eq!(count(&exec, "shell_vfs_try_send("), 4, "send attempt census both arms (wave43: ls ReadDir + cat Open/Read/Close)");
    assert_eq!(count(&exec, "if matches!(outcome, ShellVfsSendOutcome::Sent { .. }) {"), 2, "Sent gate census both arms");
    assert_eq!(count(&exec, "let _ = shell_vfs_try_recv();"), 1, "discarded recv census (cat Close drain only; wave38 ls and wave43 cat consume decoded outcomes)");
    assert_eq!(count(&exec, "ShellVfsRecvOutcome::Decoded"), 3, "decode-consumed census (wave38 ls + wave43 cat Open/Read)");
    assert_eq!(count(&shell, "wire_transport::decode_reply"), 1, "shell reply decoder census (wave38)");
    assert_eq!(count(&exec, "write_conditional(&mut emit,"), 2, "conditional notice census both arms");

    let ls = window(&exec, "parse_ls", "parse_cat");
    assert!(idx(&ls, "shell_vfs_try_send(") < idx(&ls, "ShellVfsSendOutcome::Sent"), "ls send before Sent gate");
    assert!(idx(&ls, "ShellVfsSendOutcome::Sent") < idx(&ls, "shell_vfs_try_recv()"), "ls Sent gate before recv");
    assert!(idx(&ls, "shell_vfs_try_recv()") < idx(&ls, "write_conditional"), "ls recv before notice");

    let cat = &exec[idx(&exec, "parse_cat")..];
    assert!(idx(&cat, "shell_vfs_try_send(") < idx(&cat, "ShellVfsSendOutcome::Sent"), "cat send before Sent gate");
    assert!(idx(&cat, "ShellVfsSendOutcome::Sent") < idx(&cat, "shell_vfs_try_recv()"), "cat Sent gate before recv");
    assert!(idx(&cat, "shell_vfs_try_recv()") < idx(&cat, "write_conditional"), "cat recv before notice");
}

// ---------------------------------------------------------------------
// (4) Closed-terminal recount on a real session, driven
// independently with own ids (FUNC 41 and 42, ping tag 9
// nonce 10). The mint counter field is module-private, so
// its literal is derived, not read: the new() body inits it
// at 1, the single saturating mint in dispatch is observed
// through export_id 1, and the BYE arm, the confirm arm, and
// the Closed HELLO arm each hold zero counter writes. One
// mint from init 1 therefore stands at literal 2 through
// the dirty cycle and every later HELLO. HELLO from Closed
// answers Closed with the full observable tuple unchanged.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave36_closed_terminal_pin() {
    use crate::vb_decide::{
        VbDispatchError, VbDispatchEvent, VbDispatchOp, VbFuncCorrelation, VbHello,
        VbHelloNegotiated, VbPingOutstanding, VbReadySubState, VbSession, VbSessionEvent,
        VbSessionState, dispatch,
    };
    let granted = VbHelloNegotiated { version: 1, features: 0 };

    let mut session = VbSession::new();
    assert_eq!(session.state(), VbSessionState::AwaitingHello);
    assert_eq!(session.on_hello(VbHello::new(1, 1, u32::MAX)), VbSessionEvent::HelloAccepted(granted));
    assert_eq!(dispatch(&mut session, VbDispatchOp::Export), Ok(VbDispatchEvent::Accepted { op: VbDispatchOp::Export, negotiated: granted }));
    assert_eq!(session.export_id(), 1, "the one mint issued id 1");
    assert_eq!(dispatch(&mut session, VbDispatchOp::AttachAck), Ok(VbDispatchEvent::Accepted { op: VbDispatchOp::AttachAck, negotiated: granted }));
    assert_eq!(dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 41 }), Ok(VbDispatchEvent::Accepted { op: VbDispatchOp::FuncReq { request_id: 41 }, negotiated: granted }));
    assert_eq!(dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 42 }), Ok(VbDispatchEvent::Accepted { op: VbDispatchOp::FuncReq { request_id: 42 }, negotiated: granted }));
    assert!(session.is_func_request_outstanding(41) && session.is_func_request_outstanding(42), "own FUNC ids outstanding");
    assert_eq!(session.func_correlation().len(), 2, "own dirty FUNC census");
    assert_eq!(dispatch(&mut session, VbDispatchOp::Ping { tag: 9, nonce: 10 }), Ok(VbDispatchEvent::Accepted { op: VbDispatchOp::Ping { tag: 9, nonce: 10 }, negotiated: granted }));
    assert_eq!(session.outstanding_ping(), Some(VbPingOutstanding { tag: 9, nonce: 10 }), "own dirty ping outstanding");

    assert_eq!(dispatch(&mut session, VbDispatchOp::Bye), Ok(VbDispatchEvent::ByeAccepted { negotiated: granted }));
    assert_eq!(session.state(), VbSessionState::AwaitingByeAck { version: 1, features: 0 });
    assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY);
    assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
    assert_eq!(session.outstanding_ping(), None);
    assert_eq!(session.export_id(), 0, "BYE erased the held id");
    assert_eq!(dispatch(&mut session, VbDispatchOp::ByeAck), Ok(VbDispatchEvent::ByeAckAccepted { negotiated: granted }));
    assert_eq!(session.state(), VbSessionState::Closed);
    assert!(session.is_closed());
    assert_eq!(session.negotiated(), None);

    let snap = |s: &VbSession| (s.state(), s.ready_sub_state(), s.func_correlation(), s.outstanding_ping(), s.export_id(), s.negotiated());
    let closed_snap = snap(&session);
    assert_eq!(session.on_hello(VbHello::new(1, 1, 0)), VbSessionEvent::Closed, "good HELLO from Closed answers Closed");
    assert_eq!(snap(&session), closed_snap, "good HELLO from Closed pure");
    assert_eq!(session.on_hello(VbHello::new(2, 2, 0)), VbSessionEvent::Closed, "wrong-version HELLO from Closed answers Closed");
    assert_eq!(snap(&session), closed_snap, "wrong-version HELLO from Closed pure");
    match dispatch(&mut session, VbDispatchOp::Export) {
        Err(VbDispatchError::TerminalClosed { code }) => assert_eq!(code, 5, "Closed dispatch refusal code literal"),
        other => panic!("Closed Export must refuse terminally, got {other:?}"),
    }
    assert_eq!(snap(&session), closed_snap, "Closed Export refusal pure");
    assert_eq!(session.on_hello(VbHello::new(1, 1, 0)), VbSessionEvent::Closed, "repeated HELLO from Closed answers Closed");
    assert_eq!(snap(&session), closed_snap, "repeated HELLO from Closed pure");

    let vb = source_pins::read_anchor("shared/src/vb_decide.rs");
    let fresh = window(&vb, "pub const fn new() -> Self {", "pub const fn state");
    assert_eq!(count(&fresh, "next_export_id: 1,"), 1, "counter init literal census");
    let hello = window(&vb, "pub const fn on_hello", "pub const fn on_non_hello");
    assert_eq!(count(&hello, "VbSessionState::Closed => VbSessionEvent::Closed,"), 1, "Closed HELLO arm census");
    assert_eq!(count(&hello, "next_export_id"), 1, "HELLO counter naming is the Ready-entry re-arm only");
    assert_eq!(count(&hello, "self.next_export_id = 1;"), 1, "Ready-entry re-arm census unreachable from Closed");
    let disp = window(&vb, "pub const fn dispatch(", "pub enum VbHandler {");
    assert_eq!(count(&disp, "session.next_export_id = session.next_export_id.saturating_add(1);"), 1, "single saturating mint census");
    let bye = window(&vb, "VbDispatchOp::Bye => {", "VbDispatchOp::Export |");
    assert_eq!(count(&bye, "next_export_id"), 0, "BYE arm counter census");
    let confirm = window(&vb, "VbSessionState::AwaitingByeAck { version, features } => match op {", "pub enum VbHandler {");
    assert_eq!(count(&confirm, "next_export_id"), 0, "confirm arm counter census");
    assert_eq!(1u64 + 1, 2, "derived counter literal after one mint and zero rewrites");
}

// ---------------------------------------------------------------------
// (5) Derivation recount, split by side. The phase4-esp
// count 76 is fixture-side execution: the script counts its
// own ok calls and prints one RESULT line, so the recount
// is running the fixture and grepping RESULT (live run
// recorded in the verify doc). Here the fixture anchors are
// pinned textually. The harness derivation stays textual
// and still derives 62 at wave36; wave47 adds 4 single-run
// --accel sites (harness bogus, harness dry-run tcg, base
// runner bogus, base runner --help), so it now derives 66:
// 29 ok sites, of which the rc-loop site runs 7 times, the
// grid site runs once per check_backend call (24), and the
// sidecar site runs once per writer case (9), leaving 26
// singles.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave36_derivation_recount_pin() {
    let esp = source_pins::read_anchor("tools/test_run_phase4_esp.sh");
    assert_eq!(count(&esp, "echo \"RESULT pass=$pass fail=$fail\""), 1, "esp RESULT line census");
    assert_eq!(count(&esp, "ok() {"), 1, "esp ok helper census");
    assert_eq!(count(&esp, "pass=0"), 1, "esp pass init census");

    let harness = source_pins::read_anchor("tools/test_first_boot_harness.sh");
    let mut ok_sites = 0usize;
    let mut rc_site = 0usize;
    let mut grid_site = 0usize;
    let mut sidecar_site = 0usize;
    let mut grid_calls = 0usize;
    for line in harness.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("ok \"") {
            ok_sites += 1;
        }
        if trimmed.starts_with("ok \"runner rc $want_rc") {
            rc_site += 1;
        }
        if trimmed.starts_with("ok \"$label (backend=$got)\"") {
            grid_site += 1;
        }
        if trimmed.starts_with("ok \"$label\"") {
            sidecar_site += 1;
        }
        if line.starts_with("check_backend \"") {
            grid_calls += 1;
        }
    }
    assert_eq!(ok_sites, 29, "textual ok site census (wave47: +4 --accel singles)");
    assert_eq!(count(&harness, "check_sidecar_case \"append_sidecar:"), 9, "sidecar writer case census");
    assert_eq!(sidecar_site, 1, "sidecar loop ok site census");
    assert_eq!(rc_site, 1, "rc loop ok site census");
    assert_eq!(grid_site, 1, "grid ok site census");
    assert_eq!(grid_calls, 24, "grid call census");

    let list_start = idx(&harness, "for want_rc in ") + "for want_rc in ".len();
    let list_end = find_after(&harness, list_start, "; do");
    let vals: Vec<&str> = harness[list_start..list_end].split_whitespace().collect();
    assert_eq!(vals, vec!["0", "1", "77", "124", "126", "127", "2"], "runner rc list literal");
    assert_eq!(vals.len(), 7, "rc loop iteration census");

    let singles = ok_sites - rc_site - grid_site - sidecar_site;
    assert_eq!(singles, 26, "single-run ok site census (wave47: 22 + 4 --accel)");
    assert_eq!(singles + vals.len() + grid_calls + 9, 66, "derived harness execution census cross-check (wave47: 62 + 4 --accel singles)");
}
