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
}
