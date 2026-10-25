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
}
