//! Reply-wait pairing primitives (SEC-15 / lane15).
//!
//! A `SYS_CALL` (or chained `SYS_SEND`-frame caller) parked for a reply is
//! `BlockedOnReceive` but NOT queued on the endpoint — its only wake edge
//! is the server's reply, authenticated by the *paired* fields on both
//! sides:
//!
//! - server side: `server.reply_thread == Some(client)` ("I owe this
//!   client a reply"), installed when the call is delivered and consumed
//!   by `SYS_REPLY_RECV`'s `reply_thread.take()`;
//! - caller side: `client.reply_server == Some(server) && client.state ==
//!   BlockedOnReceive` ("I am waiting for THIS server's reply"),
//!   established atomically with the state write.
//!
//! Lane-07: the two roles live in SEPARATE TCB fields — the multiplexed
//! single slot let a server's own nested SYS_CALL overwrite the reply it
//! owed a client (the reply-pin clobber). `begin`/`belongs_to` take the
//! caller-side field by reference; callers pass `reply_server`.
//!
//! Both halves must be written inside the same `THREADS` hold as the
//! state transition. A caller left `BlockedOnReceive` with
//! `reply_server` unset (the pre-pairing chained arm) can never satisfy a
//! later `belongs_to` check — the server's reply then fails `!tx_ok`
//! forever and the caller wedges in a receive-shaped block no queue owns.
//! Symmetrically, a server-side `reply_thread` naming a caller whose own
//! pin no longer points back is a DEAD pairing: re-publishing it makes
//! every later `SYS_REPLY_RECV` take the same dead entry and fail — the
//! registry-unreachable wedge — so dead pairings are dropped, never
//! restored.

use crate::sched::tcb::ThreadState;

/// Publish the caller's reply-wait authority while its TCB is locked.
/// `peer` is the caller's `reply_server` field — passed by reference so
/// the server-side `reply_thread` pin (a live obligation owed to some
/// OTHER client when the caller is itself mid-service) is never touched.
/// Changing only the state leaves a queued caller unauthenticated.
pub fn begin(state: &mut ThreadState, peer: &mut Option<usize>, server: usize) {
    *state = ThreadState::BlockedOnReceive;
    *peer = Some(server);
}

/// True while `peer`/`state` still prove the caller is reply-waiting on
/// `server`. `peer` is the caller's `reply_server` field. Fails closed
/// for a caller that already left the wait — timed out (`Ready` again),
/// suspended, faulted, or re-parked on a different server.
/// `dying`/generation liveness stay the caller's responsibility at the
/// site (the generation receipt pins the slot).
pub fn belongs_to(state: ThreadState, peer: Option<usize>, server: usize) -> bool {
    state == ThreadState::BlockedOnReceive && peer == Some(server)
}

/// IPC-LR (late reply): may a popped send-queue waiter be converted into
/// a reply wait on the server that popped it?
///
/// `call_queued` is the explicit wait-kind mark the `SYS_CALL` slowpath
/// stamps in the SAME `CAP_SPACE` hold as its `ep.send` push (cleared by
/// `begin_ipc_wait` on every new wait), so it is set exactly for a send
/// wait a SYS_CALL queued. That wait is pairable even while its owner is
/// still RUNNING on its own core (`running`): on SMP the caller is visible
/// on the send queue from the push until its switch-out completes
/// (deadline arm, `block_current`, deferred save), and a server on another
/// core can pop it inside that window. The old gate refused every running
/// waiter, so a mid-park CALL was classified as a plain SEND: the message
/// was consumed with no reply pin (the server's reply then went nowhere and
/// the caller hit its full deadline -> `SYS_ERR_IPC_TIMEOUT`), or — when
/// the caller finished switching out before the wake — it was woken as a
/// delivered SEND and returned its own input `rax` (`SYS_CALL` = 33).
///
/// Without the mark the legacy frame-based proof still applies, and only
/// to a switched-out waiter: a running `BlockedOnSend` thread with no mark
/// is the fault-report mid-park window or residual linkage, never a call.
pub fn queued_call_pairable(
    state: ThreadState,
    call_queued: bool,
    running: bool,
    frame_is_call: bool,
) -> bool {
    state == ThreadState::BlockedOnSend && (call_queued || (!running && frame_is_call))
}

/// IPC-LR: the state a `SYS_CALL` caller parks in after queueing on the
/// send queue. A server may already have upgraded the queued send into a
/// reply wait (`reply_wait::begin` -> `BlockedOnReceive` + `peer`) while the
/// caller was still running; parking as `BlockedOnSend` would overwrite
/// that pairing and every later reply would fail `belongs_to`. Every other
/// current state keeps the historical `BlockedOnSend` park.
pub fn call_park_state(current: ThreadState, peer: Option<usize>) -> ThreadState {
    if current == ThreadState::BlockedOnReceive && peer.is_some() {
        ThreadState::BlockedOnReceive
    } else {
        ThreadState::BlockedOnSend
    }
}

/// IPC-LR: the reply-commit gate. Evaluated in the SAME `THREADS` hold as
/// the caller's frame write; on success that hold also disarms the
/// caller's deadline (`ipc_deadline = 0`) and stamps `ipc_wait_committed`.
/// The timeout side marks `ipc_timed_out` only under that lock and only
/// while the armed deadline is still non-zero, so exactly one of the two
/// edges wins: a reply into a wait the timer already judged dead is
/// refused (the server's `SYS_REPLY_RECV` fails, the caller returns
/// `SYS_ERR_IPC_TIMEOUT`); a committed reply can no longer time out.
pub fn reply_may_commit(
    state: ThreadState,
    peer: Option<usize>,
    server: usize,
    timed_out: bool,
) -> bool {
    !timed_out && belongs_to(state, peer, server)
}

/// IPC-LR: may `arm_ipc_timeout` stamp a deadline on this wait? A reply
/// committed BEFORE the caller reached its arm (the mid-park pairing
/// window) already won — arming afterwards would let the timer fire on a
/// delivered call. The arm consumes the mark instead of stamping.
pub fn arm_may_stamp_deadline(reply_committed: bool) -> bool {
    !reply_committed
}

/// IPC-RR: may the timer-queue refusal path of `arm_ipc_timeout` (heap
/// still full after the stale purge) mark this wait timed out? Not when a
/// delivery already committed into it (mid-park receiver or claimed
/// plain-SEND waiter): the delivery won, and the wait needs no deadline —
/// marking it would hand back `SYS_ERR_TIMER_EXHAUSTED` and let
/// `take_ipc_timeout` drain a message the peer was told it delivered.
pub fn arm_refusal_may_time_out(wait_committed: bool) -> bool {
    !wait_committed
}

/// IPC-RR (send side): does the pop gate that just accepted a send waiter
/// also COMMIT its delivery (disarm its deadline, stamp
/// `ipc_wait_committed`)? Only for a plain `SYS_SEND` wait
/// (`send_queued`), still `BlockedOnSend`, not yet timed out — evaluated in
/// the same `THREADS` hold as the pop-gate `!ipc_timed_out` check, so the
/// sender's result is exactly one of {delivered, timeout}. A queued CALL
/// keeps its deadline (it becomes the reply wait's bound); a fault-report
/// park carries no deadline and no mark.
pub fn send_delivery_commits(state: ThreadState, send_queued: bool, timed_out: bool) -> bool {
    state == ThreadState::BlockedOnSend && send_queued && !timed_out
}

/// IPC-RR: may a receiver's release wake (delivered SEND, error wake,
/// unpaired-call release) wake a popped send waiter? A switched-out waiter
/// always; a still-RUNNING one (`active_on_cpu` set: popped by a receiver
/// on another core between its `ep.send` push and its completed
/// switch-out) only when the wait carries an explicit syscall wait-kind
/// mark. The old confirm refused every running waiter (meant for the
/// fault arm's mid-park report, which carries no mark), so a delivered
/// plain SEND parked afterwards with no queue link and no wake edge and
/// slept to its deadline (returning a false `SYS_ERR_IPC_TIMEOUT`) or
/// forever. Waking a running waiter is the same edge the reply path
/// already uses for a mid-park CALL: the wake turns it `Ready` and its
/// own `block_current` becomes a no-op.
pub fn queued_wait_wakeable(running: bool, send_queued: bool, call_queued: bool) -> bool {
    !running || send_queued || call_queued
}

/// IPC-CC (cap deposit inside the reply commit): are the reply's
/// transferred caps made visible in the client CSpace? Exactly when the
/// reply itself committed (`reply_may_commit` held and the frame was
/// written, in the client's `THREADS` hold). The caps are prepared under
/// `CAP_SPACE` before the gate and published/aborted in that SAME hold
/// after it, so the client — which can only look at its CSpace through
/// `CAP_SPACE` — observes either {reply + caps} or {timeout, no caps},
/// never the pre-IPC-CC orphan (caps deposited, reply refused). A C3
/// copy-out failure is still a committed reply (typed error frame), so its
/// caps are published, as before.
pub fn reply_caps_publish(reply_committed: bool) -> bool {
    reply_committed
}

/// IPC-CC lock order — the nested (blocking) acquisitions the kernel uses,
/// as `(held, then taken)`. The cap-carrying delivery commit adds only
/// edges already lawful here:
///
/// ```text
/// deposit_received_caps_at_commit (SYS_REPLY_RECV reply with caps):
///   THREADS[client]                     cspace_root read, released
///   CAP_SPACE                           prepare_ipc_deposit
///     -> CDT                            derive children, released
///     -> THREADS[client]                commit gate + frame write
///          -> CREATED_VSPACES           copy-out pin (leaf), released
///          -> copy-out window           IRQ-off, takes no lock
///        (THREADS released)
///     -> CDT                            abort_ipc_deposit only
///   (publish = CNode insert, no further lock)
/// ```
///
/// Rules: CAP_SPACE is never taken (blocking) under THREADS, CORE_QUEUES,
/// CDT, PMM or CREATED_VSPACES; CDT and THREADS are never nested in either
/// direction; the commit closure takes neither CAP_SPACE nor CDT. The arch
/// fastpaths reach CAP_SPACE under THREADS[current] only through
/// `try_lock` (no wait edge), so they add no cycle. A cap-less message
/// runs the commit with no CAP_SPACE hold, exactly as before IPC-CC.
#[allow(dead_code)]
pub const IPC_CC_LOCK_ORDER: &[(&str, &str)] = &[
    ("CAP_SPACE", "CDT"),
    ("CAP_SPACE", "THREADS"),
    ("CAP_SPACE", "CREATED_VSPACES"),
    ("CAP_SPACE", "PMM"),
    ("CAP_SPACE", "VCPU_LATCH"),
    ("THREADS", "CREATED_VSPACES"),
    ("BOUND_INTERRUPTS", "CAP_SPACE"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queued_call_is_authorized_only_after_delivery_pairs_its_server() {
        let mut state = ThreadState::BlockedOnSend;
        let mut peer = None;
        assert!(!belongs_to(state, peer, 7));
        // The pre-pairing chained arm changed only this state — an
        // unpaired BlockedOnReceive must NOT authenticate.
        state = ThreadState::BlockedOnReceive;
        assert!(!belongs_to(state, peer, 7));
        begin(&mut state, &mut peer, 7);
        assert!(belongs_to(state, peer, 7));
        assert!(!belongs_to(state, peer, 8));
    }

    #[test]
    fn an_old_server_cannot_reply_after_the_caller_enters_a_new_wait() {
        let mut state = ThreadState::BlockedOnReceive;
        let mut peer = Some(3);
        begin(&mut state, &mut peer, 7);
        assert!(!belongs_to(state, peer, 3));
        assert!(belongs_to(state, peer, 7));
        assert!(!belongs_to(ThreadState::Ready, peer, 7));
        assert!(!belongs_to(ThreadState::Faulted, peer, 7));
        // A timed-out caller re-parked as a plain receiver is not a reply
        // waiter for anyone.
        peer = None;
        assert!(!belongs_to(state, peer, 7));
    }

    #[test]
    fn mid_park_call_is_pairable_but_running_unmarked_sender_is_not() {
        use ThreadState::*;
        // The L07 first-REGISTER shape: queued by SYS_CALL, still running.
        assert!(queued_call_pairable(BlockedOnSend, true, true, true));
        // Mark alone suffices even before the frame is observable.
        assert!(queued_call_pairable(BlockedOnSend, true, true, false));
        // Legacy proof: switched-out CALL frame.
        assert!(queued_call_pairable(BlockedOnSend, false, false, true));
        // Fault-arm mid-park / residual link: running, no mark.
        assert!(!queued_call_pairable(BlockedOnSend, false, true, true));
        // Plain SEND waiter.
        assert!(!queued_call_pairable(BlockedOnSend, false, false, false));
        // Faulted park or already-converted wait never re-pairs.
        assert!(!queued_call_pairable(Faulted, true, false, true));
        assert!(!queued_call_pairable(BlockedOnReceive, true, true, true));
    }

    #[test]
    fn call_park_preserves_an_upgraded_reply_wait() {
        use ThreadState::*;
        assert_eq!(call_park_state(BlockedOnReceive, Some(7)), BlockedOnReceive);
        assert_eq!(call_park_state(BlockedOnSend, None), BlockedOnSend);
        // Unpaired receive-shaped state keeps the historical park.
        assert_eq!(call_park_state(BlockedOnReceive, None), BlockedOnSend);
        assert_eq!(call_park_state(Running, None), BlockedOnSend);
    }

    #[test]
    fn reply_commit_refuses_a_timed_out_wait() {
        use ThreadState::*;
        assert!(reply_may_commit(BlockedOnReceive, Some(7), 7, false));
        assert!(!reply_may_commit(BlockedOnReceive, Some(7), 7, true));
        assert!(!reply_may_commit(BlockedOnSend, Some(7), 7, false));
        assert!(!reply_may_commit(BlockedOnReceive, Some(8), 7, false));
        assert!(arm_may_stamp_deadline(false));
        assert!(!arm_may_stamp_deadline(true));
    }

    /// Model of one SYS_CALL that queues on the send queue, with every
    /// interleaving of the edges the late-reply race involves. Each edge
    /// mirrors one production step under its own TCB-lock hold:
    ///   C  server classifies the popped waiter (`queued_call_pairable`;
    ///      pre-fix: frame says SYS_CALL AND the owner is switched out)
    ///   P  server acts on it: pair (`begin`, only while still
    ///      BlockedOnSend and not timed out) or the non-call release, a
    ///      wake refused while the owner is still running (active_on_cpu)
    ///   A  caller arms its deadline (`arm_may_stamp_deadline`)
    ///   K  caller parks (`call_park_state`; no-op once Ready) and
    ///      finishes switching out (no longer running)
    ///   T  the deadline expires: marks only a blocked wait whose armed
    ///      deadline is still non-zero, then wakes it
    ///   R  server replies (`reply_may_commit`; a commit disarms the
    ///      deadline, stamps the committed mark, then wakes)
    /// Invariants over all orders: the caller's result is exactly one of
    /// {reply, timeout}; reply <=> the server saw its reply succeed; the
    /// caller never resumes with its own input rax (33) and never sleeps
    /// past a committed reply.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum CallerResult {
        Reply,
        Timeout,
        InputRax,
        Stuck,
    }

    struct Model {
        fixed: bool,
        state: ThreadState,
        peer: Option<usize>,
        call_queued: bool,
        running: bool,
        deadline: u64,
        timed_out: bool,
        committed: bool,
        frame_reply: bool,
        classified_call: bool,
        server_paired: bool,
        server_reply_ok: Option<bool>,
        woken: bool,
    }

    const SERVER: usize = 7;

    impl Model {
        fn new(fixed: bool) -> Self {
            // State right after ep.send pushed the caller (begin_ipc_wait
            // drained the wait fields; the fixed SYS_CALL stamps
            // call_queued in the same CAP_SPACE hold).
            Self {
                fixed,
                state: ThreadState::BlockedOnSend,
                peer: None,
                call_queued: fixed,
                running: true,
                deadline: 0,
                timed_out: false,
                committed: false,
                frame_reply: false,
                classified_call: false,
                server_paired: false,
                server_reply_ok: None,
                woken: false,
            }
        }

        fn wake(&mut self) {
            if matches!(
                self.state,
                ThreadState::BlockedOnSend | ThreadState::BlockedOnReceive
            ) {
                self.state = ThreadState::Ready;
                self.deadline = 0;
                self.woken = true;
            }
        }

        fn step(&mut self, edge: char) {
            let fixed = self.fixed;
            match edge {
                'C' => {
                    self.classified_call = if fixed {
                        queued_call_pairable(self.state, self.call_queued, self.running, true)
                    } else {
                        self.state == ThreadState::BlockedOnSend && !self.running
                    } && !self.timed_out;
                }
                'P' => {
                    if self.classified_call {
                        if self.state == ThreadState::BlockedOnSend && !self.timed_out {
                            begin(&mut self.state, &mut self.peer, SERVER);
                            self.server_paired = true;
                            return;
                        }
                    }
                    // Non-call release / "paired == false" release: the
                    // confirm pin refuses a still-running owner.
                    if !self.running {
                        self.wake();
                    }
                }
                'A' => {
                    if !fixed || arm_may_stamp_deadline(self.committed) {
                        if self.state != ThreadState::Ready {
                            self.deadline = 1;
                        }
                    } else {
                        self.committed = false;
                    }
                }
                'K' => {
                    if self.state != ThreadState::Ready {
                        self.state = if fixed {
                            call_park_state(self.state, self.peer)
                        } else {
                            ThreadState::BlockedOnSend
                        };
                    }
                    self.running = false;
                }
                'T' => {
                    let blocked = matches!(
                        self.state,
                        ThreadState::BlockedOnSend | ThreadState::BlockedOnReceive
                    );
                    if blocked && self.deadline != 0 {
                        self.timed_out = true;
                        self.deadline = 0;
                        self.wake();
                    }
                }
                'R' => {
                    if !self.server_paired {
                        return; // the server owes nobody: REPLY_RECV takes None
                    }
                    let ok = if fixed {
                        reply_may_commit(self.state, self.peer, SERVER, self.timed_out)
                    } else {
                        belongs_to(self.state, self.peer, SERVER)
                    };
                    self.server_reply_ok = Some(ok);
                    if ok {
                        self.frame_reply = true;
                        if fixed {
                            self.deadline = 0;
                            self.committed = true;
                        }
                        self.wake();
                    }
                }
                _ => unreachable!(),
            }
        }

        fn resume(&self) -> CallerResult {
            if !self.woken {
                return CallerResult::Stuck;
            }
            // `take_ipc_timeout` first, then the frame (rax).
            if self.timed_out {
                CallerResult::Timeout
            } else if self.frame_reply {
                CallerResult::Reply
            } else {
                CallerResult::InputRax
            }
        }
    }

    fn orders() -> Vec<Vec<char>> {
        // Program order: caller A before K; server C before P before R.
        // The timer edge can land anywhere.
        fn perms(rest: &mut Vec<char>, cur: &mut Vec<char>, out: &mut Vec<Vec<char>>) {
            if rest.is_empty() {
                out.push(cur.clone());
                return;
            }
            for i in 0..rest.len() {
                let e = rest.remove(i);
                cur.push(e);
                perms(rest, cur, out);
                cur.pop();
                rest.insert(i, e);
            }
        }
        let mut all = Vec::new();
        perms(&mut vec!['C', 'P', 'A', 'K', 'T', 'R'], &mut Vec::new(), &mut all);
        all.into_iter()
            .filter(|o| {
                let pos = |c| o.iter().position(|&x| x == c).unwrap();
                pos('A') < pos('K') && pos('C') < pos('P') && pos('P') < pos('R')
            })
            .collect()
    }

    fn run(order: &[char], fixed: bool) -> (CallerResult, Option<bool>) {
        let mut m = Model::new(fixed);
        for &e in order {
            m.step(e);
        }
        // An armed deadline that has not fired yet eventually does.
        if !m.woken {
            m.step('T');
        }
        (m.resume(), m.server_reply_ok)
    }

    #[test]
    fn late_reply_race_resolves_exactly_one_way_in_every_interleaving() {
        let all = orders();
        assert_eq!(all.len(), 6 * 5 * 4 * 3 * 2 / (2 * 6));
        for o in &all {
            let (res, server_ok) = run(o, true);
            match res {
                CallerResult::Reply => assert_eq!(server_ok, Some(true), "{o:?}"),
                CallerResult::Timeout => {
                    assert_ne!(server_ok, Some(true), "reply lost after commit: {o:?}")
                }
                other => panic!("invalid caller result {other:?} for {o:?}"),
            }
        }
    }

    #[test]
    fn pre_fix_model_reproduces_both_l07_symptoms() {
        // Sanity: the model is sharp enough to show the shipped bug —
        // some order loses the reply to a timeout with the server never
        // told, and some order resumes the caller with its input rax.
        let all = orders();
        let mut lost = false;
        let mut input_rax = false;
        for o in &all {
            match run(o, false) {
                (CallerResult::Timeout, None) => lost = true,
                (CallerResult::InputRax, _) => input_rax = true,
                _ => {}
            }
        }
        assert!(lost && input_rax);
    }

    // ---------------------------------------------------------------
    // IPC-RR (recv race): the receive-side and plain-SEND follow-ups of
    // the late-reply race. Same modelling style as the CALL model above:
    // each edge is one production step under its own TCB-lock hold.
    // ---------------------------------------------------------------

    #[test]
    fn plain_send_delivery_commit_and_mid_park_wake_rules() {
        use ThreadState::*;
        // Only a live, marked plain-SEND wait commits at the pop gate.
        assert!(send_delivery_commits(BlockedOnSend, true, false));
        assert!(!send_delivery_commits(BlockedOnSend, true, true));
        assert!(!send_delivery_commits(BlockedOnSend, false, false));
        assert!(!send_delivery_commits(Faulted, true, false));
        assert!(!send_delivery_commits(BlockedOnReceive, true, false));
        // Switched-out waiters are always wakeable; a running one only with
        // an explicit syscall wait-kind mark. The fault arm's mid-park
        // report (running, unmarked) stays refused.
        assert!(queued_wait_wakeable(false, false, false));
        assert!(queued_wait_wakeable(true, true, false));
        assert!(queued_wait_wakeable(true, false, true));
        assert!(!queued_wait_wakeable(true, false, false));
        // A committed delivery is never turned into a timer refusal.
        assert!(arm_refusal_may_time_out(false));
        assert!(!arm_refusal_may_time_out(true));
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum RecvResult {
        Message,
        Timeout,
        Spurious,
        Stuck,
    }

    /// One SYS_RECV with a deadline that pushed itself on the recv queue
    /// (`ep.receive`: `begin_ipc_wait` + BlockedOnReceive while still
    /// running) and one sender that pops it. Edges:
    ///   A  receiver arms its deadline (`arm_may_stamp_deadline`)
    ///   K  receiver parks (no-op once Ready) and switches out
    ///   P  sender's pop gate (`!ipc_timed_out`, state, no pending)
    ///   S  sender stores the message (fixed: re-gate + disarm + mark in
    ///      the same hold — `set_pending_ipc`; pre-fix: store only)
    ///   W  sender wakes it (confirm: still BlockedOnReceive + pending)
    ///   T  deadline expiry: marks a blocked wait with a non-zero armed
    ///      deadline and wakes it (the deferred purge)
    /// Invariants (fixed): the receiver gets exactly one of {message,
    /// timeout}; message <=> the sender was told it delivered; never a
    /// spurious resume, never stuck.
    struct RecvModel {
        fixed: bool,
        state: ThreadState,
        deadline: u64,
        timed_out: bool,
        committed: bool,
        pending: bool,
        gate_ok: bool,
        sender_delivered: bool,
        woken: bool,
    }

    impl RecvModel {
        fn new(fixed: bool) -> Self {
            Self {
                fixed,
                state: ThreadState::BlockedOnReceive,
                deadline: 0,
                timed_out: false,
                committed: false,
                pending: false,
                gate_ok: false,
                sender_delivered: false,
                woken: false,
            }
        }

        fn wake(&mut self) {
            if self.state == ThreadState::BlockedOnReceive {
                self.state = ThreadState::Ready;
                self.deadline = 0;
                self.woken = true;
            }
        }

        fn step(&mut self, edge: char) {
            match edge {
                'A' => {
                    if !self.fixed || arm_may_stamp_deadline(self.committed) {
                        if self.state != ThreadState::Ready {
                            self.deadline = 1;
                        }
                    } else {
                        self.committed = false;
                    }
                }
                'K' => {}
                'P' => {
                    self.gate_ok = self.state == ThreadState::BlockedOnReceive
                        && !self.timed_out
                        && !self.pending;
                }
                'S' => {
                    if !self.gate_ok {
                        return;
                    }
                    // Every production store re-checks state/timeout/pending
                    // under the store hold.
                    if self.state != ThreadState::BlockedOnReceive
                        || self.timed_out
                        || self.pending
                    {
                        return; // refused: the sender retries, not delivered
                    }
                    self.pending = true;
                    self.sender_delivered = true;
                    if self.fixed {
                        self.deadline = 0;
                        self.committed = true;
                    }
                }
                'W' => {
                    if self.sender_delivered && self.pending {
                        self.wake();
                    }
                }
                'T' => {
                    if self.state == ThreadState::BlockedOnReceive && self.deadline != 0 {
                        self.timed_out = true;
                        self.deadline = 0;
                        self.wake();
                    }
                }
                _ => unreachable!(),
            }
        }

        fn resume(&mut self) -> RecvResult {
            if !self.woken {
                return RecvResult::Stuck;
            }
            // `take_ipc_timeout` first (drains pending on a timeout), then
            // `take_pending_ipc`.
            if self.timed_out {
                self.pending = false;
                RecvResult::Timeout
            } else if self.pending {
                RecvResult::Message
            } else {
                RecvResult::Spurious
            }
        }
    }

    fn ordered_perms(edges: &[char], before: &[(char, char)]) -> Vec<Vec<char>> {
        fn perms(rest: &mut Vec<char>, cur: &mut Vec<char>, out: &mut Vec<Vec<char>>) {
            if rest.is_empty() {
                out.push(cur.clone());
                return;
            }
            for i in 0..rest.len() {
                let e = rest.remove(i);
                cur.push(e);
                perms(rest, cur, out);
                cur.pop();
                rest.insert(i, e);
            }
        }
        let mut all = Vec::new();
        perms(&mut edges.to_vec(), &mut Vec::new(), &mut all);
        all.into_iter()
            .filter(|o| {
                let pos = |c| o.iter().position(|&x| x == c).unwrap();
                before.iter().all(|&(a, b)| pos(a) < pos(b))
            })
            .collect()
    }

    fn recv_orders() -> Vec<Vec<char>> {
        ordered_perms(
            &['A', 'K', 'P', 'S', 'W', 'T'],
            &[('A', 'K'), ('P', 'S'), ('S', 'W')],
        )
    }

    fn run_recv(order: &[char], fixed: bool) -> (RecvResult, bool) {
        let mut m = RecvModel::new(fixed);
        for &e in order {
            m.step(e);
        }
        if !m.woken {
            m.step('T');
        }
        (m.resume(), m.sender_delivered)
    }

    #[test]
    fn recv_deadline_race_resolves_exactly_one_way_in_every_interleaving() {
        let all = recv_orders();
        assert_eq!(all.len(), 720 / (2 * 6));
        for o in &all {
            let (res, delivered) = run_recv(o, true);
            match res {
                RecvResult::Message => assert!(delivered, "{o:?}"),
                RecvResult::Timeout => {
                    assert!(!delivered, "timeout won but the sender was told delivered: {o:?}")
                }
                other => panic!("invalid receiver result {other:?} for {o:?}"),
            }
        }
    }

    #[test]
    fn pre_fix_recv_model_loses_a_delivered_message_to_the_timer() {
        // The shipped follow-up: store without disarm, the timer marks the
        // wait before the wake, `take_ipc_timeout` drains the message —
        // receiver TIMEOUT while the sender returned "delivered".
        let lost = recv_orders()
            .iter()
            .any(|o| run_recv(o, false) == (RecvResult::Timeout, true));
        assert!(lost);
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum SendOutcome {
        Delivered,
        Timeout,
        Stuck,
    }

    /// One plain SYS_SEND with a deadline that queued itself (`ep.send`:
    /// BlockedOnSend while still running; fixed: `ipc_send_queued` stamped
    /// in the same CAP_SPACE hold) and one receiver on another core that
    /// pops it. Edges:
    ///   A  sender arms its deadline
    ///   K  sender parks (no-op once Ready) and finishes switching out
    ///   P  receiver's pop gate (`!ipc_timed_out`; fixed: the same hold
    ///      commits the delivery — `claim_popped_sender`)
    ///   W  receiver's release wake (fixed: `queued_wait_wakeable`;
    ///      pre-fix: refused while the owner is still running)
    ///   T  deadline expiry (marks a blocked, armed wait and wakes it)
    /// Invariants (fixed): receiver got the message <=> sender returns
    /// delivered; the sender never sleeps past a delivery.
    struct SendModel {
        fixed: bool,
        bounded: bool,
        state: ThreadState,
        send_queued: bool,
        running: bool,
        deadline: u64,
        timed_out: bool,
        committed: bool,
        received: bool,
        woken: bool,
    }

    impl SendModel {
        fn new(fixed: bool, bounded: bool) -> Self {
            Self {
                fixed,
                bounded,
                state: ThreadState::BlockedOnSend,
                send_queued: fixed,
                running: true,
                deadline: 0,
                timed_out: false,
                committed: false,
                received: false,
                woken: false,
            }
        }

        fn wake(&mut self) {
            if self.state == ThreadState::BlockedOnSend {
                self.state = ThreadState::Ready;
                self.deadline = 0;
                self.woken = true;
            }
        }

        fn step(&mut self, edge: char) {
            match edge {
                'A' => {
                    // r15 == 0: `arm_ipc_timeout_from_frame` arms nothing.
                    if !self.bounded {
                        return;
                    }
                    if !self.fixed || arm_may_stamp_deadline(self.committed) {
                        if self.state != ThreadState::Ready {
                            self.deadline = 1;
                        }
                    } else {
                        self.committed = false;
                    }
                }
                'K' => {
                    self.running = false;
                }
                'P' => {
                    if self.state == ThreadState::BlockedOnSend && !self.timed_out {
                        self.received = true;
                        if self.fixed
                            && send_delivery_commits(self.state, self.send_queued, self.timed_out)
                        {
                            self.deadline = 0;
                            self.committed = true;
                        }
                    }
                }
                'W' => {
                    if !self.received {
                        return;
                    }
                    let ok = if self.fixed {
                        queued_wait_wakeable(self.running, self.send_queued, false)
                    } else {
                        !self.running
                    };
                    if ok {
                        self.wake();
                    }
                }
                'T' => {
                    if self.state == ThreadState::BlockedOnSend && self.deadline != 0 {
                        self.timed_out = true;
                        self.deadline = 0;
                        self.wake();
                    }
                }
                _ => unreachable!(),
            }
        }

        fn resume(&self) -> SendOutcome {
            if !self.woken {
                SendOutcome::Stuck
            } else if self.timed_out {
                SendOutcome::Timeout
            } else {
                SendOutcome::Delivered
            }
        }
    }

    fn send_orders() -> Vec<Vec<char>> {
        ordered_perms(&['A', 'K', 'P', 'W', 'T'], &[('A', 'K'), ('P', 'W')])
    }

    fn run_send(order: &[char], fixed: bool, bounded: bool) -> (SendOutcome, bool) {
        let mut m = SendModel::new(fixed, bounded);
        for &e in order {
            m.step(e);
        }
        if !m.woken {
            m.step('T');
        }
        (m.resume(), m.received)
    }

    #[test]
    fn mid_park_plain_send_resolves_exactly_one_way_in_every_interleaving() {
        let all = send_orders();
        assert_eq!(all.len(), 120 / (2 * 2));
        for bounded in [true, false] {
            for o in &all {
                let (res, received) = run_send(o, true, bounded);
                match res {
                    SendOutcome::Delivered => assert!(received, "{o:?}"),
                    SendOutcome::Timeout => {
                        assert!(bounded && !received, "message consumed but sender timed out: {o:?}")
                    }
                    SendOutcome::Stuck => panic!("sender slept past its delivery: {o:?}"),
                }
            }
        }
    }

    #[test]
    fn pre_fix_send_model_sleeps_past_a_delivery() {
        // The shipped follow-up: the release wake of a still-running SEND
        // waiter is refused, so a consumed message leaves the sender
        // sleeping to its deadline (false timeout) or — unarmed — forever.
        let all = send_orders();
        let false_timeout = all
            .iter()
            .any(|o| run_send(o, false, true) == (SendOutcome::Timeout, true));
        let stuck = all
            .iter()
            .any(|o| run_send(o, false, false) == (SendOutcome::Stuck, true));
        assert!(false_timeout && stuck);
    }

    // ---------------------------------------------------------------
    // IPC-CC: reply caps vs the timeout, every interleaving.
    // ---------------------------------------------------------------

    /// One SYS_REPLY_RECV carrying `n` caps to a client whose reply wait has
    /// an armed deadline. Edges (each atomic under the lock it names):
    ///   fixed (IPC-CC):  'P' prepare under CAP_SPACE (hold begins)
    ///                    'G' commit gate + frame write under THREADS[client]
    ///                    'F' publish / abort, CAP_SPACE released
    ///   pre-fix:         'D' deposit (publish) under CAP_SPACE
    ///                    'G' commit gate under THREADS[client]
    ///   'T' deadline expiry (marks the armed, uncommitted wait timed out)
    ///   'O' the client inspects its CSpace (needs CAP_SPACE)
    /// Invariants (fixed): at every 'O' and at the end, client caps == n
    /// iff the reply committed, else 0; exactly one of {reply, timeout};
    /// live CDT children == client caps (nothing charged, nothing leaked);
    /// the server keeps its own caps.
    struct CapModel {
        fixed: bool,
        n: usize,
        cap_space_held: bool,
        prepared: usize,
        gate: Option<bool>,
        timed_out: bool,
        committed: bool,
        client_caps: usize,
        cdt_children: usize,
        server_caps: usize,
        orphan_seen: bool,
    }

    impl CapModel {
        fn new(fixed: bool, n: usize) -> Self {
            Self {
                fixed,
                n,
                cap_space_held: false,
                prepared: 0,
                gate: None,
                timed_out: false,
                committed: false,
                client_caps: 0,
                cdt_children: 0,
                server_caps: n,
                orphan_seen: false,
            }
        }

        fn consistent(&self) -> bool {
            self.client_caps == if self.committed { self.n } else { 0 }
        }

        /// Returns false when the edge cannot run now (blocked on a lock).
        fn step(&mut self, edge: char) -> bool {
            match edge {
                'P' => {
                    self.cap_space_held = true;
                    self.prepared = self.n;
                    self.cdt_children += self.n;
                }
                'D' => {
                    self.client_caps += self.n;
                    self.cdt_children += self.n;
                }
                'G' => {
                    // `reply_may_commit` in the client's THREADS hold.
                    let ok = reply_may_commit(
                        ThreadState::BlockedOnReceive,
                        Some(1),
                        1,
                        self.timed_out,
                    );
                    if ok {
                        self.committed = true;
                    }
                    self.gate = Some(ok);
                }
                'F' => {
                    let publish = reply_caps_publish(self.gate == Some(true));
                    if publish {
                        self.client_caps += self.prepared;
                    } else {
                        self.cdt_children -= self.prepared;
                    }
                    self.prepared = 0;
                    self.cap_space_held = false;
                }
                'T' => {
                    // Marks only an armed (uncommitted) wait.
                    if !self.committed {
                        self.timed_out = true;
                    }
                }
                'O' => {
                    if self.cap_space_held {
                        return false;
                    }
                    if !self.consistent() {
                        self.orphan_seen = true;
                    }
                }
                _ => unreachable!(),
            }
            true
        }
    }

    /// Every merge of the server sequence with one 'T' and two 'O's that
    /// respects lock blocking. Returns the end states.
    fn cap_runs(fixed: bool, n: usize) -> Vec<CapModel> {
        let server: &[char] = if fixed { &['P', 'G', 'F'] } else { &['D', 'G'] };
        let others = ['T', 'O', 'O'];
        let total = server.len() + others.len();
        let mut runs = Vec::new();
        // Choose the positions of the server edges; the rest are filled
        // with each distinct arrangement of `others`.
        let arrangements = [['T', 'O', 'O'], ['O', 'T', 'O'], ['O', 'O', 'T']];
        let _ = others;
        for mask in 0u32..(1 << total) {
            if mask.count_ones() as usize != server.len() {
                continue;
            }
            for arr in arrangements.iter() {
                let mut m = CapModel::new(fixed, n);
                let (mut si, mut oi) = (0, 0);
                let mut realizable = true;
                for pos in 0..total {
                    let e = if mask & (1 << pos) != 0 {
                        si += 1;
                        server[si - 1]
                    } else {
                        oi += 1;
                        arr[oi - 1]
                    };
                    if !m.step(e) {
                        realizable = false;
                        break;
                    }
                }
                if realizable {
                    runs.push(m);
                }
            }
        }
        runs
    }

    #[test]
    fn reply_caps_arrive_with_the_reply_or_not_at_all_in_every_interleaving() {
        for n in 1..=3 {
            let runs = cap_runs(true, n);
            assert_eq!(runs.len(), 18, "realizable orders (no CSpace look inside the hold)");
            let mut replies = 0;
            let mut timeouts = 0;
            for m in &runs {
                assert!(!m.orphan_seen, "client saw caps without the reply (or vice versa)");
                assert!(m.consistent(), "end state: caps iff reply");
                assert_ne!(m.committed, m.timed_out, "exactly one of reply / timeout");
                assert_eq!(m.cdt_children, m.client_caps, "no leaked CDT child");
                assert_eq!(m.server_caps, n, "server keeps its caps");
                assert!(!m.cap_space_held);
                if m.committed {
                    replies += 1;
                } else {
                    timeouts += 1;
                }
            }
            assert!(replies > 0 && timeouts > 0, "both outcomes reachable");
        }
    }

    #[test]
    fn pre_fix_cap_model_leaves_orphan_caps_in_a_timed_out_client() {
        let runs = cap_runs(false, 3);
        // Timeout won after the deposit: the client keeps 3 slots it was
        // never told about, charged to it in the CDT.
        assert!(runs
            .iter()
            .any(|m| m.timed_out && !m.committed && m.client_caps == 3 && m.cdt_children == 3));
        // And even a reply that later commits was observable without it.
        assert!(runs.iter().any(|m| m.committed && m.orphan_seen));
    }

    #[test]
    fn reply_caps_publish_follows_the_commit_exactly() {
        assert!(reply_caps_publish(true));
        assert!(!reply_caps_publish(false));
    }

    /// IPC-CC: the documented nested-lock graph is acyclic, and the
    /// cap-carrying commit path only nests along its edges.
    #[test]
    fn ipc_cc_lock_order_is_acyclic_and_covers_the_commit_path() {
        let edges = IPC_CC_LOCK_ORDER;
        let lawful = |a: &str, b: &str| edges.iter().any(|&(x, y)| x == a && y == b);
        // Forbidden directions (would close a cycle with an existing edge).
        for (a, b) in [
            ("THREADS", "CAP_SPACE"),
            ("CDT", "CAP_SPACE"),
            ("CDT", "THREADS"),
            ("THREADS", "CDT"),
            ("CREATED_VSPACES", "CAP_SPACE"),
            ("CREATED_VSPACES", "THREADS"),
            ("PMM", "CAP_SPACE"),
        ] {
            assert!(!lawful(a, b), "{a} -> {b} must not be a nested edge");
        }
        // Acyclic: DFS from every node.
        let nodes: Vec<&str> = edges.iter().flat_map(|&(a, b)| [a, b]).collect();
        fn reaches(edges: &[(&str, &str)], from: &str, to: &str, depth: usize) -> bool {
            if depth > 16 {
                return true;
            }
            edges
                .iter()
                .filter(|&&(a, _)| a == from)
                .any(|&(_, b)| b == to || reaches(edges, b, to, depth + 1))
        }
        for n in &nodes {
            assert!(!reaches(edges, n, n, 0), "cycle through {n}");
        }
        // The commit path's nestings (held-stack at each acquisition).
        let path: &[&[&str]] = &[
            &["CAP_SPACE", "CDT"],
            &["CAP_SPACE", "THREADS", "CREATED_VSPACES"],
            &["CAP_SPACE", "CDT"],
        ];
        for stack in path {
            for i in 0..stack.len() {
                for j in (i + 1)..stack.len() {
                    assert!(
                        lawful(stack[i], stack[j]),
                        "{} -> {} not in IPC_CC_LOCK_ORDER",
                        stack[i],
                        stack[j]
                    );
                }
            }
        }
    }
}
