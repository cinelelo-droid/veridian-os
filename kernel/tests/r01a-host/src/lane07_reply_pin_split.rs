// lane07_reply_pin_split.rs — lane-07 round-2: the reply-pin clobber.
//
// QEMU/lane-02 finding (`[SYSCALL] SYS_REPLY_RECV: reply target N not
// waiting for server`): `Tcb::reply_thread` was ONE field carrying TWO
// logical edges:
//
//   * server-side: "this server owes a reply to client C"  — set on
//     SEND/CALL conversion, consumed+authenticated by SYS_REPLY_RECV;
//   * client-side: "this caller waits on server S"         — set by
//     SYS_CALL pairing, checked by reply_wait::belongs_to().
//
// A mid-service server that makes its OWN nested SYS_CALL (spawn-srv's
// registry LOOKUP during the idle sweep was the avoidable instance; the
// mechanism is general) had begin() overwrite the owed client idx with
// the nested server idx — the reply pin was lost, the shell's reply
// never came, and the caller wedged on its deadline.
//
// Fix (kernel layer — the multiplexed field was the bug, not the
// endpoint topology and not a userspace sequencing rule): split the
// edges into `reply_thread` (server-side owed pin) and `reply_server`
// (client-side wait pin). These tests pin the separation end-to-end:
// the clobber sequence cannot clobber anymore, every lifecycle path
// drains the right field, and nothing still writes a caller pin into
// the owed-pin field.

use crate::ipc::endpoint::{IpcEndpoint, ReceiveResult};
use crate::ipc::reply_wait;
use crate::sched::scheduler::{TestTcb, ThreadEntry, MAX_THREADS, THREADS};
use crate::sched::tcb::ThreadState;
use crate::test_sync::SHARED_STATE as TEST_LOCK;

/// Fresh thread table — every slot a live `TestTcb` (Ready, not dying,
/// generation 0). Same convention as sec15_ipc_wait_residue.
fn reset_all() {
    for idx in 0..MAX_THREADS {
        *THREADS[idx].lock() = Some(ThreadEntry {
            tcb: TestTcb::new(),
        });
    }
}

fn tcb<R>(idx: usize, f: impl FnOnce(&mut TestTcb) -> R) -> R {
    let mut g = THREADS[idx].lock();
    f(&mut g.as_mut().expect("installed thread").tcb)
}

fn tcb_read<R>(idx: usize, f: impl FnOnce(&TestTcb) -> R) -> R {
    let g = THREADS[idx].lock();
    f(&g.as_ref().expect("installed thread").tcb)
}

/// A fresh endpoint object — the tests drive `receive` directly (the
/// production `ep.receive` park path runs `begin_ipc_wait`, which is
/// exactly the drain under test).
fn endpoint(_slot: usize) -> Result<IpcEndpoint, &'static str> {
    Ok(IpcEndpoint::new())
}

fn kernel_src(rel: &str) -> String {
    std::fs::read_to_string(format!("{}/../../src/{}", env!("CARGO_MANIFEST_DIR"), rel))
        .unwrap_or_else(|e| panic!("read {rel}: {e}"))
        .replace("\r\n", "\n")
}

fn fn_body<'a>(src: &'a str, name: &str) -> &'a str {
    let at = src.find(name).unwrap_or_else(|| panic!("fn {name}"));
    let rest = &src[at..];
    let end = rest
        .find("\n}")
        .map(|i| at + i)
        .unwrap_or_else(|| panic!("fn {name} end"));
    &src[at..end]
}

/// The exact clobber sequence, modelled on the production paths:
///
///   client(2) —SYS_CALL→ spawn-srv(5): spawn-srv's `reply_thread`
///   is pinned to 2 while it services the request.
///
///   spawn-srv(5) —SYS_CALL→ registry(7) (vfs_resolve_idle shape):
///   `reply_wait::begin` writes the caller-side pin into
///   `reply_server` — the owed pin MUST NOT move.
///
///   registry replies → spawn-srv parks back on its endpoint →
///   SYS_REPLY_RECV takes `reply_thread` → still `Some(2)` →
///   belongs_to(2 waiting on 5) → the reply reaches the shell.
///
/// Under the old single-field design the begin() in step two
/// overwrote `reply_thread` with 7: `take()` handed the server idx to
/// the reply path, the auth check then failed ("reply target 7 not
/// waiting for server"), and the reply was dropped.
#[test]
fn nested_call_preserves_the_owed_reply_pin() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_all();
    let mut ep = endpoint(0).unwrap();

    // client(2) parked on spawn-srv(5): reply-wait pin authenticates 5.
    tcb(2, |t| {
        reply_wait::begin(&mut t.state, &mut t.reply_server, 5);
    });

    // SEND/CALL conversion armed spawn-srv's server-side obligation.
    tcb(5, |t| t.reply_thread = Some(2));

    // spawn-srv makes its own nested SYS_CALL (registry lookup shape):
    // the caller-side pin goes into `reply_server`.
    tcb(5, |t| {
        reply_wait::begin(&mut t.state, &mut t.reply_server, 7);
        assert_eq!(
            t.reply_thread,
            Some(2),
            "the owed client pin must survive the nested call — \
             this is the field the old multiplexed design clobbered"
        );
        assert_eq!(t.reply_server, Some(7), "caller-side pin is separate");
        assert_eq!(t.state, ThreadState::BlockedOnReceive);
    });

    // Registry replies: spawn-srv resumes, handles the lookup result,
    // then re-parks on its service endpoint (ep.receive →
    // begin_ipc_wait). The caller-side pin is drained as wait-instance
    // residue; the owed pin survives.
    assert!(matches!(ep.receive(5), ReceiveResult::Blocked));
    tcb(5, |t| {
        assert_eq!(t.reply_server, None, "wait pin drained on re-park");
        assert_eq!(t.reply_thread, Some(2), "owed pin survives re-park");
        assert_eq!(t.state, ThreadState::BlockedOnReceive);
    });

    // The client's pin is untouched throughout.
    tcb_read(2, |t| assert_eq!(t.reply_server, Some(5)));

    // SYS_REPLY_RECV: the server takes the owed pin, then
    // authenticates the client is waiting on THIS server.
    let target = tcb(5, |t| t.reply_thread.take());
    assert_eq!(target, Some(2), "reply target is the client, not the registry");
    let still_waiting = tcb_read(2, |t| {
        reply_wait::belongs_to(t.state, t.reply_server, 5)
    });
    assert!(still_waiting, "client still waits on spawn-srv → reply lands");
}

/// The mis-target half of the old bug: after a completed nested call,
/// a stale caller pin left in the same field SYS_REPLY_RECV reads was
/// handed to the auth check as if it were a client idx
/// ("reply target 7 not waiting for server"). Now `take()` on the
/// owed pin returns None → pure receive, no misread, no dropped state.
#[test]
fn recv_after_completed_call_has_no_reply_to_misroute() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_all();
    let mut ep = endpoint(0).unwrap();

    // spawn-srv(5) just finished a registry call: caller-side residue
    // only, no owed pin. begin_ipc_wait (via ep.receive) drains it.
    tcb(5, |t| {
        t.reply_server = Some(7);
        t.reply_thread = None;
    });
    assert!(matches!(ep.receive(5), ReceiveResult::Blocked));

    let target = tcb(5, |t| t.reply_thread.take());
    assert_eq!(
        target, None,
        "no owed pin → REPLY_RECV is a pure receive, never a mis-target"
    );
}

/// begin() does not disturb a live owed pin EVEN when both pins name
/// threads — the separation is structural, not a sequencing rule.
#[test]
fn caller_wait_pin_and_owed_pin_coexist() {
    let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_all();

    tcb(5, |t| {
        t.reply_thread = Some(2); // owes client 2
        reply_wait::begin(&mut t.state, &mut t.reply_server, 7);
    });
    tcb_read(5, |t| {
        assert_eq!(t.reply_thread, Some(2));
        assert_eq!(t.reply_server, Some(7));
        assert!(reply_wait::belongs_to(t.state, t.reply_server, 7));
        assert!(!reply_wait::belongs_to(t.state, t.reply_server, 2));
    });
}

// ─── Source-level pins on the production paths ──────────────────────

/// The TCB carries two fields; begin_ipc_wait drains only the
/// wait-instance one.
#[test]
fn kernel_tcb_declares_split_reply_pins() {
    let tcb = kernel_src("sched/tcb.rs");
    assert!(
        tcb.contains("pub reply_thread: Option<usize>"),
        "server-side owed pin field"
    );
    assert!(
        tcb.contains("pub reply_server: Option<usize>"),
        "client-side wait pin field"
    );
    let body = fn_body(&tcb, "fn begin_ipc_wait");
    assert!(
        body.contains("self.reply_server = None"),
        "re-park drains the caller-side wait pin"
    );
    assert!(
        !body.contains("self.reply_thread = None"),
        "re-park preserves the server-side owed pin"
    );
}

/// Every caller-side begin() pairs `reply_server`; NO path may write a
/// caller pin into `reply_thread` again (that is the clobber).
#[test]
fn kernel_caller_pairing_never_touches_the_owed_pin() {
    let src = kernel_src("syscall/mod.rs");
    let begins = src.matches("reply_wait::begin(").count();
    let client_begins = src.matches("&mut tcb.reply_server").count();
    let owed_writes = src.matches("&mut tcb.reply_thread").count();
    assert!(
        client_begins >= 6,
        "all {begins} begin() sites must pair reply_server, found {client_begins}"
    );
    assert_eq!(
        owed_writes, 0,
        "no path may pair a caller wait via reply_thread — that was the clobber"
    );
    // The reply path takes the OWED pin, then authenticates via the
    // client's WAIT pin.
    assert!(src.contains("tcb.reply_thread.take()"), "REPLY_RECV consumes the owed pin");
    // IPC-LR: the reply-commit gate is `reply_may_commit` (belongs_to +
    // !ipc_timed_out) and still reads the client's wait pin.
    let flat: String = src.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(
        flat.contains("reply_wait::reply_may_commit(tcb.state,tcb.reply_server,"),
        "reply auth reads the client's wait pin"
    );
}

/// Timeout abandon drains the WAIT pin but preserves the OWED pin —
/// a thread whose nested call timed out still owes its own caller.
#[test]
fn kernel_timeout_drains_only_the_wait_pin() {
    let sched = kernel_src("sched/scheduler.rs");
    let body = fn_body(&sched, "pub fn take_ipc_timeout");
    assert!(body.contains("entry.tcb.reply_server = None"));
    assert!(
        !body.contains("entry.tcb.reply_thread = None"),
        "timeout must not cancel the thread's owed reply"
    );
}

/// The death sweep releases BOTH edges: callers waiting on the dead
/// server get their wait pin failed; servers that owed the dead client
/// drop the now-undeliverable obligation.
#[test]
fn kernel_death_sweep_clears_both_pin_roles() {
    let sched = kernel_src("sched/scheduler.rs");
    let body = fn_body(&sched, "fn fail_dead_ipc_peers");
    assert!(
        body.contains("entry.tcb.reply_server == Some(dying_idx)"),
        "callers bound to the dead server"
    );
    assert!(
        body.contains("entry.tcb.reply_thread == Some(dying_idx)"),
        "servers owing a reply to the dead client"
    );
    let del = fn_body(&sched, "pub fn delete_thread");
    assert!(del.contains("entry.tcb.reply_server = None"));
    assert!(del.contains("entry.tcb.reply_thread = None"));
}

/// Fast/slow path parity: the arch fastpath pairs the same way as the
/// generic path — caller wait pin into `reply_server`, owed pin into
/// `reply_thread`.
#[test]
fn kernel_fastpath_pairs_the_same_two_fields() {
    let fast = kernel_src("arch/x86_64/syscall.rs");
    assert!(
        fast.contains("current_entry.tcb.reply_server = Some(receiver_idx)"),
        "fastpath CALL pairs the caller's wait pin"
    );
    assert!(
        fast.contains("receiver_entry.tcb.reply_thread = Some(current_idx)"),
        "fastpath conversion arms the server's owed pin"
    );
    let fast_flat: String = fast.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(
        fast_flat.contains(
            "reply_wait::reply_may_commit(client_entry.tcb.state,client_entry.tcb.reply_server,"
        ),
        "fastpath reply auth reads the caller's wait pin"
    );
    // The second fastpath gate (re-parked-in-a-different-wait check)
    // must also read the caller-side pin, never the owed pin.
    assert!(
        fast.contains("client_entry.tcb.reply_server != Some(current_idx)"),
        "fastpath stale-pairing gate reads the caller's wait pin"
    );
}

/// IPC-LR (late reply): the production wiring behind the pure decisions in
/// `ipc/reply_wait.rs` (whose host tests prove the race model). A queued
/// SYS_CALL is marked in the push's CAP_SPACE hold, pairs through
/// `queued_call_pairable` even mid-park, parks without clobbering a
/// concurrent pairing, and the reply-vs-timeout commit is one TCB-lock
/// decision that disarms the deadline.
#[test]
fn kernel_late_reply_wiring() {
    let flat = |s: &str| -> String { s.chars().filter(|c| !c.is_whitespace()).collect() };
    let sys = kernel_src("syscall/mod.rs");
    let sysf = flat(&sys);
    let call_at = sys.find("SYS_CALL =>").expect("SYS_CALL arm");
    let reply_at = sys.find("SYS_REPLY_RECV =>").expect("REPLY_RECV arm");
    let call_arm = flat(&sys[call_at..reply_at]);
    assert!(
        call_arm.contains(
            "letr=ep.send(sender_idx,msg.clone(),endpoint_cap.badge);ifmatches!(r,SendResult::Blocked){"
        ),
        "the CALL mark is stamped inside the ep.send CAP_SPACE hold"
    );
    assert!(call_arm.contains("tcb.ipc_call_queued=true;"));
    assert!(call_arm.contains("scheduler::block_current_call_wait();"));
    assert!(
        !call_arm.contains("block_current(ThreadState::BlockedOnSend)"),
        "the queued CALL must not park with a clobbering BlockedOnSend"
    );
    assert!(
        !call_arm.contains("tcb.reply_thread=None;tcb.state=ThreadState::Running;"),
        "arm-refusal rollbacks drop the caller pin, not the owed pin"
    );
    let is_call = flat(fn_body(&sys, "fn queued_sender_is_call"));
    assert!(is_call.contains("reply_wait::queued_call_pairable(tcb.state,tcb.ipc_call_queued,"));
    // Commit point: gate + disarm + mark inside the frame-write hold.
    let commit_at = sys.find("let frame_result = scheduler::with_tcb_mut(tx_idx").expect("commit");
    let commit = flat(&sys[commit_at..commit_at + 6000]);
    let gate = commit.find("reply_wait::reply_may_commit(").expect("commit gate");
    let write = commit.find("tx_frame.rax=").expect("frame write");
    let disarm = commit.find("tcb.ipc_deadline=0;tcb.ipc_wait_committed=true;").expect("disarm");
    assert!(gate < write && write < disarm, "gate -> write -> disarm in one hold");
    assert!(sysf.contains("tcb.ipc_wait_committed=false;"), "per-syscall mark reset");
    // Arm and resume honour the mark.
    let sched = kernel_src("sched/scheduler.rs");
    let arm = flat(fn_body(&sched, "pub fn arm_ipc_timeout"));
    assert!(arm.contains("reply_wait::arm_may_stamp_deadline(entry.tcb.ipc_wait_committed)"));
    let take = flat(fn_body(&sched, "pub fn take_ipc_timeout"));
    assert!(take.contains("entry.tcb.ipc_wait_committed=false;"));
    let park = flat(fn_body(&sched, "pub fn block_current_call_wait"));
    assert!(park.contains("reply_wait::call_park_state("));
    // Both marks die with every new wait.
    let tcb = kernel_src("sched/tcb.rs");
    let begin = flat(fn_body(&tcb, "fn begin_ipc_wait"));
    assert!(begin.contains("self.ipc_call_queued=false;self.ipc_send_queued=false;self.ipc_wait_committed=false;"));
    // Fastpath: timed-out waits are dead; the dead pin goes back to the
    // slowpath (which drops it and fails the reply) instead of vanishing.
    let fast = flat(&kernel_src("arch/x86_64/syscall.rs"));
    let fgate = fast
        .find("reply_wait::reply_may_commit(client_entry.tcb.state,client_entry.tcb.reply_server,current_idx,client_entry.tcb.ipc_timed_out,)")
        .expect("fastpath gate");
    let fwin = &fast[fgate..fgate + 1500];
    let fret = fwin.find("return0;").expect("fastpath bail");
    assert!(fwin[..fret].contains("current_entry.tcb.reply_thread=Some(reply_idx);"));
}

/// Body of a fn nested one level inside `dispatch` (4-space indent).
fn inner_fn_body<'a>(src: &'a str, name: &str) -> &'a str {
    let at = src.find(name).unwrap_or_else(|| panic!("fn {name}"));
    let rest = &src[at..];
    let end = rest
        .find("\n    }\n")
        .map(|i| at + i)
        .unwrap_or_else(|| panic!("fn {name} end"));
    &src[at..end]
}

/// IPC-RR (recv race): production wiring behind the receive-side and
/// plain-SEND decisions in `ipc/reply_wait.rs` (whose host tests model
/// every interleaving). (1) every receive-wait store disarms the deadline
/// in its gate hold; (2) a plain SEND is marked in the push hold, every
/// send-queue pop commits it through one helper, and no release wake
/// refuses a marked running waiter; the timer refusal path honours a
/// committed delivery.
#[test]
fn kernel_recv_race_wiring() {
    // Code only: `//` comments stripped per line, then whitespace.
    let flat = |s: &str| -> String {
        s.lines()
            .map(|l| l.split("//").next().unwrap_or(""))
            .flat_map(|l| l.chars())
            .filter(|c| !c.is_whitespace())
            .collect()
    };
    // (1) receive side: the store commits.
    let tcb = kernel_src("sched/tcb.rs");
    let store = flat(fn_body(&tcb, "pub fn set_pending_ipc"));
    assert!(
        store.contains("self.pending_ipc=Some(pending);self.ipc_deadline=0;self.ipc_wait_committed=true;"),
        "set_pending_ipc disarms the receive deadline in the store hold"
    );
    let sys = kernel_src("syscall/mod.rs");
    let sysf = flat(&sys);
    let irq = flat(&kernel_src("arch/x86_64/interrupts.rs"));
    for (name, src) in [("syscall/mod.rs", &sysf), ("interrupts.rs", &irq)] {
        let mut from = 0;
        let mut n = 0;
        while let Some(i) = src[from..].find("tcb.set_pending_ipc(") {
            let at = from + i;
            let window = &src[at.saturating_sub(700)..at];
            assert!(
                window.contains("||tcb.ipc_timed_out"),
                "{name}: a receive-wait store must gate on !ipc_timed_out in its hold"
            );
            n += 1;
            from = at + 1;
        }
        assert!(n >= 1, "{name}: store site not found");
    }
    let rr_write = sysf
        .find("tcb.ipc_deadline=0;tcb.ipc_wait_committed=true;tcb.reply_thread=Some(sender_idx);Some(true)")
        .expect("SYS_CALL -> REPLY_RECV frame write commits the receive wait");
    let rr_gate = sysf[..rr_write].rfind("letframe_result=scheduler::with_tcb_mut(rx_idx").expect("gate");
    assert!(sysf[rr_gate..rr_write].contains("||tcb.ipc_timed_out"));
    let fast = flat(&kernel_src("arch/x86_64/syscall.rs"));
    let ftmo = fast.find("ifreceiver_entry.tcb.ipc_timed_out{return0;}").expect("fastpath timed-out refusal");
    let fpop = fast.find(".pop_recv_already_locked(receiver_idx,receiver_entry)").expect("fastpath pop");
    assert!(ftmo < fpop, "refuse a timed-out receiver before popping it");
    assert!(fast.contains("receiver_entry.tcb.active_on_cpu=Some(cpuasu8);receiver_entry.tcb.ipc_deadline=0;"));
    // (2) plain SEND: mark in the push hold, one claiming pop gate.
    let send_at = sys.find("SYS_SEND =>").expect("SYS_SEND arm");
    let recv_at = sys.find("SYS_RECV =>").expect("SYS_RECV arm");
    let send_arm = flat(&sys[send_at..recv_at]);
    assert!(send_arm.contains(
        "letresult=ep.send(sender_idx,msg.clone(),endpoint_cap.badge);ifmatches!(result,SendResult::Blocked){scheduler::with_tcb_mut(sender_idx,|tcb|{tcb.ipc_send_queued=true;});}"
    ));
    let claim = flat(inner_fn_body(&sys, "fn claim_popped_sender"));
    assert!(claim.contains("!tcb.ipc_timed_out&&queued_sender_frame_live(tcb);"));
    assert!(claim.contains(
        "reply_wait::send_delivery_commits(tcb.state,tcb.ipc_send_queued,tcb.ipc_timed_out,)"
    ));
    assert!(claim.contains("{tcb.ipc_deadline=0;tcb.ipc_wait_committed=true;}"));
    assert_eq!(
        sysf.matches("claim_popped_sender(tcb,peer.generation)").count(),
        4,
        "SYS_RECV + three SYS_REPLY_RECV send-queue pop gates claim"
    );
    let wakeable = flat(inner_fn_body(&sys, "fn queued_sender_wakeable"));
    assert!(wakeable.contains(
        "reply_wait::queued_wait_wakeable(tcb.active_on_cpu.is_some(),tcb.ipc_send_queued,tcb.ipc_call_queued,)"
    ));
    assert!(
        !sysf.contains("e.tcb.active_on_cpu.is_none()"),
        "no release wake may refuse a marked mid-park waiter"
    );
    assert!(sysf.matches("queued_sender_wakeable(&e.tcb)").count() >= 10);
    // A claimed waiter is never re-linked without its bound.
    assert!(!sysf.contains("requeue_ipc_sender(&endpoint_cap"));
    let refail = flat(inner_fn_body(&sys, "fn requeue_or_fail_popped_sender"));
    assert!(refail.contains("tcb.generation==sender.generation&&tcb.ipc_send_queued"));
    assert!(refail.contains("tcb.pending_send_error=Some(u64::MAX);"));
    // Timer refusal honours a committed delivery.
    let sched = kernel_src("sched/scheduler.rs");
    let arm = flat(fn_body(&sched, "pub fn arm_ipc_timeout"));
    let refusal = arm.find("reply_wait::arm_refusal_may_time_out(entry.tcb.ipc_wait_committed,)").expect("refusal gate");
    let mark = arm.find("entry.tcb.ipc_timed_out=true;").expect("refusal mark");
    assert!(refusal < mark);
}

/// IPC-CC (cap deposit inside the delivery commit): production wiring
/// behind `reply_wait::reply_caps_publish` / `IPC_CC_LOCK_ORDER` (whose
/// host tests model every interleaving and the lock graph). The reply and
/// the three SYS_SEND / SYS_CALL store sites deposit through ONE helper
/// that prepares under CAP_SPACE, runs the commit gate inside that hold
/// and publishes iff it committed (else aborts); no delivery to a waiting
/// peer deposits ahead of its commit gate any more.
#[test]
fn kernel_cap_deposit_inside_commit_wiring() {
    let flat = |s: &str| -> String {
        s.lines()
            .map(|l| l.split("//").next().unwrap_or(""))
            .flat_map(|l| l.chars())
            .filter(|c| !c.is_whitespace())
            .collect()
    };
    let sys = kernel_src("syscall/mod.rs");
    let sysf = flat(&sys);
    // No pre-commit deposit into a peer whose wait can still end.
    for gone in [
        "try_deposit_received_caps(server_idx,tx_idx,&msg)",
        "try_deposit_received_caps(sender_idx,rx_idx,&msg)",
        "try_deposit_received_caps(sender_idx,receiver.idx,&delivered_msg",
    ] {
        assert!(!sysf.contains(gone), "pre-commit deposit still present: {gone}");
    }
    assert_eq!(
        sysf.matches("deposit_received_caps_at_commit(").count(),
        4,
        "SYS_REPLY_RECV reply + SYS_SEND + SYS_CALL->RECV + SYS_CALL->REPLY_RECV"
    );
    // The reply: the commit gate and the frame write run inside the deposit.
    let at = sysf
        .find("letdeposit=deposit_received_caps_at_commit(tx_idx,&msg,|cap_slots,cap_count|{")
        .expect("reply deposit at commit");
    let end = sysf[at..].find("letframe_result=matchdeposit{").expect("reply result") + at;
    let reply = &sysf[at..end];
    let gate = reply
        .find("crate::ipc::reply_wait::reply_may_commit(tcb.state,tcb.reply_server,server_idx,tcb.ipc_timed_out,)")
        .expect("reply_may_commit inside the deposit hold");
    let write = reply.find("tcb.ipc_deadline=0;tcb.ipc_wait_committed=true;Some(true)").expect("commit");
    let publish = reply
        .find("crate::ipc::reply_wait::reply_caps_publish(frame_result==Some(Some(true)))")
        .expect("publish follows the commit");
    assert!(gate < write && write < publish);
    // Store sites: the store gate is inside the deposit too.
    for (rx, gate) in [
        ("receiver.idx,&delivered_msg,", "||tcb.ipc_timed_out||tcb.pending_ipc.is_some()"),
        ("rx_idx,&msg,", "||tcb.ipc_timed_out||tcb.pending_ipc.is_some()"),
    ] {
        let at = sysf
            .find(&format!("letdeposit=deposit_received_caps_at_commit({rx}"))
            .unwrap_or_else(|| panic!("store deposit {rx}"));
        let win = &sysf[at..at + 2500];
        assert!(win.contains(gate), "{rx}: store gate inside the deposit hold");
    }
    // The helper: prepare -> commit -> publish | abort in ONE CAP_SPACE hold;
    // cap-less messages never take CAP_SPACE.
    let helpers = flat(fn_body(&kernel_src("syscall/helpers.rs"), "pub(super) fn deposit_received_caps_at_commit"));
    assert!(helpers.contains("ifextra_caps==0{returnOk(commit(&[0;3],0).1);}"));
    let lock = helpers.find("letmutspace=crate::cap::space::CAP_SPACE.lock();").expect("hold");
    let prep = helpers.find("space.prepare_ipc_deposit(receiver_root,&message.cap_transfer,extra_caps)?").expect("prepare");
    let commit = helpers.find("=commit(&slots,count);").expect("commit");
    let publ = helpers.find("let_=space.publish_ipc_deposit(prepared);").expect("publish");
    let abort = helpers.find("space.abort_ipc_deposit(prepared);").expect("abort");
    assert!(lock < prep && prep < commit && commit < publ && publ < abort);
    assert!(!helpers.contains("drop(space)"), "the hold spans the commit");
    // CapabilitySpace: abort revokes the never-visible children; the
    // one-shot transactional deposit is prepare + publish.
    let space = kernel_src("cap/space.rs");
    let abortb = flat(inner_fn_body(&space, "pub(crate) fn abort_ipc_deposit"));
    assert!(abortb.contains("letmutcdt=CDT.lock();"));
    assert!(abortb.contains("cdt.revoke(cap.cdt_node);"));
    let tx = flat(inner_fn_body(&space, "pub(crate) fn deposit_ipc_caps_transactional"));
    assert!(tx.contains(
        "letprepared=self.prepare_ipc_deposit(receiver_root,caps,count)?;Ok(self.publish_ipc_deposit(prepared))"
    ));
    // The dead-pairing arm no longer documents surviving caps.
    assert!(!sys.contains("caps the server granted with this"));
}
