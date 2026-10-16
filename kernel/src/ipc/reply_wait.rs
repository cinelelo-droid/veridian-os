use crate::sched::tcb::ThreadState;

/// Publish both sides of the caller's reply-wait authority while its TCB
/// is locked. Changing only the state leaves a queued caller unauthenticated.
pub fn begin(state: &mut ThreadState, peer: &mut Option<usize>, server: usize) {
    *state = ThreadState::BlockedOnReceive;
    *peer = Some(server);
}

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
        // The old chained-receive arm changed only this state.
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
    }
}
