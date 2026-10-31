//! Feature-gated causal trace for the R0.1B.3A blocking IPC rendezvous.

use core::sync::atomic::{AtomicU64, Ordering};

use crate::cap::capability::Capability;
use crate::sched::scheduler;

static SEQUENCE: AtomicU64 = AtomicU64::new(1);

pub(crate) fn event(
    phase: &str,
    endpoint_cap: &Capability,
    sender: Option<usize>,
    receiver: Option<usize>,
) {
    let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let current = scheduler::current_thread_idx();
    let receiver_state = receiver
        .and_then(|idx| scheduler::with_tcb_mut(idx, |tcb| (tcb.state, tcb.pending_ipc.is_some())));
    let (send_queue, recv_queue) =
        crate::cap::space::with_endpoint_mut(endpoint_cap, |endpoint| endpoint.queue_lengths())
            .unwrap_or((0, 0));
    crate::serial_println!(
        "[R01B3A][{}] {} ep={} tx={:?}/g0 rx={:?}/g0 cur={:?} rx_state={:?} pending={:?} sq={} rq={}",
        sequence,
        phase,
        endpoint_cap.object_ref,
        sender,
        receiver,
        current,
        receiver_state.map(|state| state.0),
        receiver_state.map(|state| state.1),
        send_queue,
        recv_queue,
    );
}
