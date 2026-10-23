//! C2 donation-core bringup self-tests — PLAN-PHASE11 11.2 (A2).
//!
//! Compiled only under `pi-inheritance,bringup-self-tests`. Each test
//! drives REAL TCBs through the production donation paths — the same
//! `pub(crate)` functions the syscall fast/slow paths and the endpoint
//! queue operations call — and emits one `[PI]` serial marker per
//! sub-test. Nothing here weakens a check: every assertion observes the
//! live `THREADS` slots.

use super::sc;
use super::scheduler;
use super::tcb::{Tcb, ThreadState};
use crate::ipc::endpoint::IpcEndpoint;

const BASE_LO: u8 = 60;
const DONOR_HI: u8 = 200;
const BASE_MID: u8 = 50;

/// Allocate a real thread slot and install a minimal live entry, the
/// AUD-055 self-test pattern. `base_pri` seeds both `priority` and the
/// feature-gated `effective_priority` exactly as `create_user_thread` /
/// `create_managed_user_thread` do.
fn new_test_tcb(name: &str, base_pri: u8) -> usize {
    let slot = scheduler::alloc_slot().expect("alloc_slot in PI self-test");
    let mut tcb = Tcb::new(name);
    tcb.priority = base_pri;
    tcb.effective_priority = base_pri;
    *scheduler::THREADS[slot].lock() = Some(scheduler::ThreadEntry {
        tcb,
        switch_ctx: crate::arch::Context::zero(),
        sched_ctx: sc::SchedContext::default(),
    });
    slot
}

/// `(effective_priority, donated_by, pi_donated_to)` snapshot.
fn pi_fields(idx: usize) -> (u8, Option<(usize, u8)>, Option<usize>) {
    let g = scheduler::THREADS[idx].lock();
    let e = g.as_ref().expect("test TCB must exist");
    (
        e.tcb.effective_priority,
        e.tcb.donated_by,
        e.tcb.pi_donated_to,
    )
}

fn free_test_tcb(idx: usize) {
    let _ = scheduler::delete_thread(idx);
}

/// L03-IPC: `push_send`/`push_recv` now refuse anything `is_live_waiter`
/// rejects — fixture TCBs must enter the matching wait state before the
/// queue op, exactly like a real blocked thread.
fn park_as_waiter(idx: usize, state: ThreadState) {
    let mut g = scheduler::THREADS[idx].lock();
    g.as_mut().expect("test TCB must exist").tcb.state = state;
}

/// (a) Donation established: a high-priority caller reply-waits on a
/// low-priority server — the exact `pi_note_reply_wait` call the pairing
/// sites (slowpath dispatch and both arch fastpaths) issue.
fn test_donation_established() {
    let server = new_test_tcb("pi_t1_srv", BASE_LO);
    let client = new_test_tcb("pi_t1_cli", DONOR_HI);
    {
        let mut g = scheduler::THREADS[client].lock();
        let e = g.as_mut().unwrap();
        e.tcb.reply_server = Some(server);
        e.tcb.state = ThreadState::BlockedOnReceive;
    }

    scheduler::pi_note_reply_wait(client, server);

    let (eff, record, _) = pi_fields(server);
    assert_eq!(eff, DONOR_HI, "donated effective priority must be the donor's");
    assert_eq!(
        record,
        Some((client, DONOR_HI)),
        "single-donor record must name the client"
    );
    let (_, _, edge) = pi_fields(client);
    assert_eq!(edge, Some(server), "donor edge must record the server");

    free_test_tcb(client);
    free_test_tcb(server);
    crate::serial_println!("[PI] donation established: PASS");
}

/// (b) Donation removed on delivery/wake — driven through the REAL
/// endpoint queue operations: a receiver pop makes it the endpoint's
/// engaged counterpart, a queued send head donates to it, and the
/// delivery `pop_send` releases the donation in the same critical path.
fn test_donation_removed_on_delivery() {
    let server = new_test_tcb("pi_t2_srv", BASE_LO);
    let client = new_test_tcb("pi_t2_cli", DONOR_HI);
    let mut ep = IpcEndpoint::new();

    park_as_waiter(server, ThreadState::BlockedOnReceive);
    ep.push_recv(server);
    assert_eq!(
        ep.pop_recv().map(|p| p.idx),
        Some(server),
        "receiver pop must deliver the waiting server"
    );
    park_as_waiter(client, ThreadState::BlockedOnSend);
    ep.push_send(client);
    let (eff, record, edge) = pi_fields(server);
    assert_eq!(eff, DONOR_HI, "send-head donation must raise the counterpart");
    assert_eq!(record, Some((client, DONOR_HI)));
    let (_, _, cedge) = pi_fields(client);
    assert_eq!(cedge, Some(server));

    assert_eq!(
        ep.pop_send().map(|p| p.idx),
        Some(client),
        "delivery pop must return the queued sender"
    );
    let (eff, record, _) = pi_fields(server);
    assert_eq!(eff, BASE_LO, "released donation restores base effective");
    assert!(record.is_none(), "peer record must clear at delivery pop");
    let (_, _, cedge) = pi_fields(client);
    assert!(cedge.is_none(), "donor edge must clear at delivery pop");

    free_test_tcb(client);
    free_test_tcb(server);
    crate::serial_println!("[PI] donation removed on delivery/wake: PASS");
}

/// (c) Bounded chain depth: a six-thread donation chain must stop
/// propagating at `pi::MAX_DONATION_DEPTH` hops — silently, no panic, the
/// fifth recipient untouched.
fn test_bounded_chain_depth() {
    let n: [usize; 6] = [
        new_test_tcb("pi_t3_n0", BASE_MID),
        new_test_tcb("pi_t3_n1", BASE_MID),
        new_test_tcb("pi_t3_n2", BASE_MID),
        new_test_tcb("pi_t3_n3", BASE_MID),
        new_test_tcb("pi_t3_n4", BASE_MID),
        new_test_tcb("pi_t3_n5", BASE_MID),
    ];
    // The root donor's effective priority (e.g. itself already donated, or
    // a high base) — set directly; the chain walks recorded onward edges.
    scheduler::THREADS[n[0]]
        .lock()
        .as_mut()
        .unwrap()
        .tcb
        .effective_priority = DONOR_HI;
    // Each intermediate already reply-waits on the next link.
    for w in 1..6 {
        let next = if w + 1 < 6 { Some(n[w + 1]) } else { None };
        scheduler::THREADS[n[w]]
            .lock()
            .as_mut()
            .unwrap()
            .tcb
            .pi_donated_to = next;
    }

    // The publish call the pairing sites issue: n0's edge goes live.
    scheduler::pi_move_donation(n[0], Some(n[1]));

    // Hops applied: n0->n1, n1->n2, n2->n3, n3->n4 (four = the bound).
    for w in 1..=4 {
        let (eff, record, _) = pi_fields(n[w]);
        assert_eq!(
            eff, DONOR_HI,
            "hop {} recipient must carry the donation",
            w
        );
        assert!(
            record.is_some(),
            "hop {} recipient must hold a donor record",
            w
        );
    }
    let (eff5, rec5, _) = pi_fields(n[5]);
    assert_eq!(
        eff5, BASE_MID,
        "the hop-5 recipient must be untouched — depth bound"
    );
    assert!(rec5.is_none(), "no record past the bound");

    for idx in n {
        free_test_tcb(idx);
    }
    crate::serial_println!("[PI] bounded chain depth: PASS (stopped at hop 4)");
}

/// (d) Timeout purge: the timer_tick IPC-timeout sequence is, verbatim,
/// `pi_release_donation(idx)` followed by the endpoint-queue purge
/// (`remove_thread_from_ipc_queues` → per-endpoint `remove_thread`). This
/// test drives that same sequence against a live endpoint-edge donation —
/// a local endpoint is not cap-space-registered, so the cap-space walk is
/// a no-op here and `ep.remove_thread` is the real per-endpoint purge the
/// walk calls. `ipc_timed_out` / the typed error path are untouched.
fn test_timeout_purge() {
    let server = new_test_tcb("pi_t4_srv", BASE_LO);
    let client = new_test_tcb("pi_t4_cli", DONOR_HI);
    let mut ep = IpcEndpoint::new();
    park_as_waiter(server, ThreadState::BlockedOnReceive);
    ep.push_recv(server);
    let _ = ep.pop_recv();
    park_as_waiter(client, ThreadState::BlockedOnSend);
    ep.push_send(client);
    assert_eq!(pi_fields(server).1, Some((client, DONOR_HI)));

    // timer_tick's timeout-purge pair, verbatim order.
    scheduler::pi_release_donation(client);
    crate::cap::space::remove_thread_from_ipc_queues(client);
    assert!(
        ep.remove_thread(client),
        "the expired waiter must purge from the send queue"
    );

    let (_, record, edge) = pi_fields(client);
    assert!(edge.is_none(), "timed-out donor must drop its edge");
    let (eff, srec, _) = pi_fields(server);
    assert!(srec.is_none(), "peer record must be released");
    assert_eq!(eff, BASE_LO);
    assert!(ep.send_head().is_none(), "send queue must be empty");

    free_test_tcb(client);
    free_test_tcb(server);
    crate::serial_println!("[PI] timeout purge: PASS");
}

/// (e) Exit purge: `delete_thread` on a live donor releases its recorded
/// edge on the peer and frees the slot — a dying/exited donor leaves no
/// stale donation.
fn test_exit_purge() {
    let server = new_test_tcb("pi_t5_srv", BASE_LO);
    let client = new_test_tcb("pi_t5_cli", DONOR_HI);
    scheduler::pi_note_reply_wait(client, server);
    assert_eq!(pi_fields(server).1, Some((client, DONOR_HI)));

    assert!(
        scheduler::delete_thread(client).is_ok(),
        "exit path must delete the donor"
    );
    assert!(
        scheduler::THREADS[client].lock().is_none(),
        "deleted donor slot must be freed"
    );
    let (eff, record, _) = pi_fields(server);
    assert!(record.is_none(), "peer record must not survive the donor's exit");
    assert_eq!(eff, BASE_LO);

    free_test_tcb(server);
    crate::serial_println!("[PI] exit purge: PASS");
}

/// (f) Migration carries the donation: the DEST_INSERT site calls
/// `push_ready_back_inner(q, priority, migrated_idx)` with the captured
/// base priority; under `pi-inheritance` the insert resolves the effective
/// priority itself (`pi_placement_priority`) and records the landed level
/// in `ready_pri`. This test drives that same call with a donated thread
/// onto a scratch destination queue.
fn test_migration_effective_dest_insert() {
    let donor = new_test_tcb("pi_t6_don", DONOR_HI);
    let mig = new_test_tcb("pi_t6_mig", BASE_LO);
    scheduler::pi_note_reply_wait(donor, mig);
    assert_eq!(pi_fields(mig).0, DONOR_HI, "setup: donation must be live");

    // Same call shape as the DEST_INSERT site: base priority passed in.
    let mut dest = scheduler::CoreQueue::new(usize::MAX);
    scheduler::push_ready_back_inner(&mut dest, BASE_LO as usize, mig);

    let g = scheduler::THREADS[mig].lock();
    let e = g.as_ref().unwrap();
    assert_eq!(
        e.tcb.ready_pri, DONOR_HI,
        "DEST_INSERT must place by effective priority"
    );
    assert_eq!(
        e.tcb.donated_by,
        Some((donor, DONOR_HI)),
        "the donation record must survive migration"
    );
    drop(g);
    assert_eq!(dest.ready_count, 1);

    free_test_tcb(donor);
    free_test_tcb(mig);
    crate::serial_println!("[PI] migration effective-priority DEST_INSERT: PASS");
}

/// C2-D5 ordering fixture — three waiters at distinct EFFECTIVE
/// priorities on one endpoint observe highest-effective-first delivery.
/// The winner's advantage is a live donation (not its base), proving the
/// selection consults `effective_priority`, not `priority`.
#[cfg(feature = "pi-inheritance-order")]
fn test_pio_highest_effective_first() {
    // FIFO insert order: mid-base, hi-base, donated-low — a pure FIFO
    // queue would deliver them in exactly this order.
    let w_mid = new_test_tcb("pio_wmid", 130);
    let w_hi = new_test_tcb("pio_whi", 200);
    let w_don = new_test_tcb("pio_wdon", BASE_LO);
    let donor = new_test_tcb("pio_donor", 250);
    // A live donation lifts the low-base waiter's effective to 250.
    scheduler::pi_move_donation(donor, Some(w_don));
    assert_eq!(pi_fields(w_don).0, 250, "setup: donation must be live");

    let mut ep = IpcEndpoint::new();
    for w in [w_mid, w_hi, w_don] {
        park_as_waiter(w, ThreadState::BlockedOnSend);
    }
    ep.push_send(w_mid);
    ep.push_send(w_hi);
    ep.push_send(w_don);

    let order: [Option<usize>; 3] = [
        ep.pop_send().map(|p| p.idx),
        ep.pop_send().map(|p| p.idx),
        ep.pop_send().map(|p| p.idx),
    ];
    assert_eq!(
        order,
        [Some(w_don), Some(w_hi), Some(w_mid)],
        "delivery must follow effective priority (250 > 200 > 130)"
    );

    free_test_tcb(donor);
    free_test_tcb(w_mid);
    free_test_tcb(w_hi);
    free_test_tcb(w_don);
    crate::serial_println!("[PIO] highest-effective-first: PASS");
}

/// C2-D5 ordering fixture — two waiters at equal effective priority
/// observe FIFO delivery order.
#[cfg(feature = "pi-inheritance-order")]
fn test_pio_fifo_tie_break() {
    let w_a = new_test_tcb("pio_wa", 100);
    let w_b = new_test_tcb("pio_wb", 100);

    let mut ep = IpcEndpoint::new();
    for w in [w_a, w_b] {
        park_as_waiter(w, ThreadState::BlockedOnSend);
    }
    ep.push_send(w_a);
    ep.push_send(w_b);

    let order: [Option<usize>; 2] = [
        ep.pop_send().map(|p| p.idx),
        ep.pop_send().map(|p| p.idx),
    ];
    assert_eq!(
        order,
        [Some(w_a), Some(w_b)],
        "equal effective priorities must deliver in FIFO order"
    );

    free_test_tcb(w_a);
    free_test_tcb(w_b);
    crate::serial_println!("[PIO] fifo tie-break: PASS");
}

/// Entry point — called from `sched::self_test` under both features.
pub fn run() {
    test_donation_established();
    test_donation_removed_on_delivery();
    test_bounded_chain_depth();
    test_timeout_purge();
    test_exit_purge();
    test_migration_effective_dest_insert();
    crate::serial_println!("[PI] donation-core bringup self-tests complete");
    #[cfg(feature = "pi-inheritance-order")]
    {
        test_pio_highest_effective_first();
        test_pio_fifo_tie_break();
        crate::serial_println!("[PIO] delivery-order bringup self-tests complete");
    }
}
