//! Lane-04 (linux-boot) — SYS_CALL stale-pop repair must be
//! frame-gated: a wiped-frame receive-queue entry is dropped
//! permanently, never re-linked.
//!
//! Runtime signature (kernel/logs/lane04/wsl2-kvm-l04diag-20261017-153020):
//! the registry thread (idx 6) sat `BlockedOnReceive`, `generation`
//! stable, `dying=false`, `timed_out=false`, `pending=false`,
//! `syscall_frame = kernel_stack_top - 0x80` — the canonical parked
//! `SyscallFrame` slot — while the frame decoded `rax = 0`, `rsi = 0`,
//! `rip = 0`. That is a frame that was *wiped* (or never completed a
//! write): the debug SYS_TCB_CREATE chain (~130 KiB) underflows the
//! contiguous unguarded `KERNEL_STACKS` slot into the lower neighbour's
//! parked frame (see lane04_kernel_stack.rs — the 256 KiB headroom fix).
//!
//! The kernel-side amplification was the SYS_CALL stale-pop repair: the
//! pop loop correctly classified the entry `reason = 3` (frame-decode)
//! and dropped it, but the repair's `live_wait` recheck — generation +
//! state only — passed for the still-parked thread and `push_recv`
//! re-linked the frame-dead entry. Every subsequent SYS_CALL re-popped
//! the same head, re-linked it again, and spun until the MAX_THREADS
//! bound, so `SYS_CALL` returned `u64::MAX` and the agent printed
//! "Failed to register!".
//!
//! The fix routes the relink through `requeue_ipc_receiver`, which is
//! the same wait-identity contract as the pop gate (generation + state
//! + !dying + !timed_out + links-clear + `recv_wait_frame_live`): a
//! frame-dead entry can never satisfy it, so the drop is permanent.
//!
//! These tests pin: (1) the wiped-frame `rax = 0` signature is not a
//! receive wait; (2) a replica of the gated pop+repair loop drops the
//! poisoned head and still reaches the live waiter behind it — and a
//! second sweep finds the queue empty (the residue cannot resurrect);
//! (3) the production source no longer contains the unconditional
//! `ep.push_recv(peer.idx)` relink — the repair goes through the gated
//! helper.

#[cfg(test)]
mod tests {
    use crate::ipc::endpoint::{IpcEndpoint, PoppedPeer, ReceiveResult};
    use crate::sched::scheduler::{TestTcb, ThreadEntry, MAX_THREADS, THREADS};
    use crate::sched::tcb::ThreadState;

    use crate::test_sync::SHARED_STATE as TEST_LOCK;

    fn install_threads() {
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

    fn links(idx: usize) -> (Option<usize>, Option<usize>) {
        tcb(idx, |t| (t.prev_blocked, t.next_blocked))
    }

    /// Minimal saved-frame stand-in — production reads `rax` (and in the
    /// lane-04 diagnostic `rsi`/`user_rip`) off the parked thread's
    /// `SyscallFrame`; the host model needs the words the gates consult.
    #[repr(C)]
    struct FakeSavedFrame {
        rax: u64,
        rsi: u64,
        user_rip: u64,
    }

    /// The frame read under an already-held TCB lock — mirrors the
    /// kernel's `&*(tcb.syscall_frame as *const SyscallFrame)` inside the
    /// same `with_tcb_mut` hold.
    fn saved_rax_locked(t: &TestTcb) -> Option<u64> {
        if t.syscall_frame == 0 {
            None
        } else {
            Some(unsafe { (*(t.syscall_frame as *const FakeSavedFrame)).rax })
        }
    }

    /// The pop-loop gate — replica of the `snap` check the SYS_CALL arm
    /// runs under one TCB hold. The facade `TestTcb` has no
    /// `pending_ipc`, so that one sub-gate is absent here; every other
    /// predicate and the frame check are the production ones.
    fn pop_gate_live(peer: PoppedPeer) -> bool {
        tcb(peer.idx, |t| {
            if t.generation != peer.generation
                || t.dying
                || t.ipc_timed_out
                || t.state != ThreadState::BlockedOnReceive
            {
                return false;
            }
            crate::placement::recv_wait_frame_live(
                saved_rax_locked(t),
                crate::syscall::abi::SYS_RECV,
                crate::syscall::abi::SYS_REPLY_RECV,
            )
        })
    }

    /// The repair gate — replica of production `requeue_ipc_receiver`'s
    /// `valid` half (the part the stale-pop repair now runs before any
    /// re-link): same wait-identity contract as the pop gate, plus the
    /// links-clear requirement (the pop already unlinked the entry).
    /// Returns true only when the entry may be put back.
    fn repair_relink_admits(ep: &IpcEndpoint, peer: PoppedPeer) -> bool {
        let valid = tcb(peer.idx, |t| {
            if !(t.generation == peer.generation
                && t.state == ThreadState::BlockedOnReceive
                && !t.dying
                && !t.ipc_timed_out
                && t.prev_blocked.is_none()
                && t.next_blocked.is_none())
            {
                return false;
            }
            crate::placement::recv_wait_frame_live(
                saved_rax_locked(t),
                crate::syscall::abi::SYS_RECV,
                crate::syscall::abi::SYS_REPLY_RECV,
            )
        });
        valid && ep.recv_head() != Some(peer.idx) && ep.send_head() != Some(peer.idx)
    }

    /// Faithful replica of the SYS_CALL receive-pop loop after the fix:
    /// pop → pop-gate validate → on failure run the repair's relink
    /// gate (which for a genuine wait is the only thing allowed to put
    /// the link back — and which a frame-dead entry provably fails) →
    /// continue to the next waiter, bounded by MAX_THREADS.
    fn call_pop_receiver(ep: &mut IpcEndpoint) -> Option<PoppedPeer> {
        let mut stale_pops = 0usize;
        loop {
            let peer = ep.pop_recv()?;
            if pop_gate_live(peer) {
                return Some(peer);
            }
            stale_pops += 1;
            if repair_relink_admits(ep, peer) {
                ep.push_recv(peer.idx);
            }
            assert!(
                stale_pops <= MAX_THREADS,
                "stale-pop retry bound exceeded — the poison loop is back"
            );
        }
    }

    /// THE observed signature: a frame whose `rax` reads 0 — every bit
    /// of the saved frame wiped by the neighbour-slot underflow — is
    /// never a live receive wait. Also pins the surrounding classifier
    /// facts the gate relies on.
    #[test]
    fn wiped_frame_signature_is_not_a_receive_wait() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use crate::placement::recv_wait_frame_live as live;
        use crate::syscall::abi::{SYS_CALL, SYS_RECV, SYS_REPLY_RECV, SYS_SEND, SYS_YIELD};

        // The l04diag residue: rax=0 == SYS_YIELD numerically — a wiped
        // frame decodes as a syscall that was never queued on a receive
        // queue, so it must fail.
        assert!(
            !live(Some(0), SYS_RECV, SYS_REPLY_RECV),
            "rax=0 wiped frame (reads as SYS_YIELD) must not pass the recv gate"
        );
        assert_eq!(SYS_YIELD, 0, "the wiped-frame decode IS the yield number");
        assert!(live(Some(SYS_RECV), SYS_RECV, SYS_REPLY_RECV));
        assert!(live(Some(SYS_REPLY_RECV), SYS_RECV, SYS_REPLY_RECV));
        assert!(!live(Some(SYS_CALL), SYS_RECV, SYS_REPLY_RECV));
        assert!(!live(Some(SYS_SEND), SYS_RECV, SYS_REPLY_RECV));
        assert!(
            !live(None, SYS_RECV, SYS_REPLY_RECV),
            "no saved frame => residual linkage, never a live wait"
        );
    }

    /// The durable-poison regression itself: a receive-queue head whose
    /// parked frame was wiped to zeros — still `BlockedOnReceive`, same
    /// generation, not dying, not timed out — must be dropped by the
    /// pop loop and must NEVER be re-linked by the repair. The valid
    /// waiter behind it still receives the message, and a second sweep
    /// sees an empty queue (no resurrection).
    #[test]
    fn wiped_frame_head_dropped_permanently_no_resurrection() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut ep = IpcEndpoint::new();

        // Two receivers park FIFO: idx 6 (the registry, head) and idx 2.
        let f6_live = FakeSavedFrame {
            rax: crate::syscall::abi::SYS_REPLY_RECV,
            rsi: 0xdead,
            user_rip: 0x401_000,
        };
        let f2_live = FakeSavedFrame {
            rax: crate::syscall::abi::SYS_RECV,
            rsi: 0xbeef,
            user_rip: 0x402_000,
        };
        assert!(matches!(ep.receive(6), ReceiveResult::Blocked));
        tcb(6, |t| t.syscall_frame = &f6_live as *const _ as u64);
        assert!(matches!(ep.receive(2), ReceiveResult::Blocked));
        tcb(2, |t| t.syscall_frame = &f2_live as *const _ as u64);
        assert_eq!(ep.recv_head(), Some(6));

        // Neighbour-slot underflow: idx 7's stack spills into idx 6's
        // slot top and zeroes the parked frame in place — the TCB still
        // names the same address (top - 0x80), the thread is still
        // BlockedOnReceive, generation unchanged. Every slot check but
        // the frame gate still passes — which is exactly why the
        // generation+state-only `live_wait` repair re-linked it.
        static WIPED: FakeSavedFrame = FakeSavedFrame {
            rax: 0,
            rsi: 0,
            user_rip: 0,
        };
        tcb(6, |t| t.syscall_frame = &WIPED as *const _ as u64);

        // The pop loop must drop idx 6 permanently and reach idx 2.
        let peer = call_pop_receiver(&mut ep)
            .expect("live waiter behind the wiped head must be reached");
        assert_eq!(peer.idx, 2, "delivery must reach the live waiter");
        assert_eq!(
            ep.recv_head(),
            None,
            "wiped head dropped AND live tail consumed"
        );
        assert_eq!(
            links(6),
            (None, None),
            "the wiped entry must stay unlinked — re-linking was the poison"
        );
        assert_eq!(
            tcb(6, |t| t.state),
            ThreadState::BlockedOnReceive,
            "the wiped waiter's park is untouched — it completes on its \
             armed-deadline edge in production"
        );

        // THE regression: a second SYS_CALL sweep on the same endpoint
        // must find the queue EMPTY — before the fix the repair had
        // re-linked idx 6 and this sweep re-popped it forever.
        assert!(
            call_pop_receiver(&mut ep).is_none(),
            "the dropped wiped-frame entry must never resurrect"
        );
        assert_eq!(links(6), (None, None));
    }

    /// The repair gate's own contract, exercised directly: it admits a
    /// genuinely-live consumed link (the repair's legitimate role) and
    /// refuses every wait-identity failure — including the wiped frame.
    #[test]
    fn repair_gate_admits_only_provable_live_wait() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut ep = IpcEndpoint::new();

        let f_live = FakeSavedFrame {
            rax: crate::syscall::abi::SYS_RECV,
            rsi: 1,
            user_rip: 0x403_000,
        };
        assert!(matches!(ep.receive(1), ReceiveResult::Blocked));
        tcb(1, |t| t.syscall_frame = &f_live as *const _ as u64);

        // A still-live waiter whose link was just consumed passes the
        // gate — this is the repair's only legitimate fire.
        let peer = ep.pop_recv().expect("live waiter pops");
        assert!(
            repair_relink_admits(&ep, peer),
            "a provably-live waiter passes the relink gate"
        );

        // The same slot with a wiped frame fails — the decisive
        // difference from the generation+state-only check it replaced.
        static WIPED: FakeSavedFrame = FakeSavedFrame {
            rax: 0,
            rsi: 0,
            user_rip: 0,
        };
        tcb(1, |t| t.syscall_frame = &WIPED as *const _ as u64);
        assert!(
            !repair_relink_admits(&ep, peer),
            "a wiped frame must fail the relink gate — re-linking it was the poison"
        );

        // A reply-wait re-block (same generation, still
        // BlockedOnReceive, SYS_CALL frame) is wait-identity residue —
        // its real wait lives on `reply_server` (the caller-side pin
        // after the lane-07 split) — and must not be re-linked either.
        let f_call = FakeSavedFrame {
            rax: crate::syscall::abi::SYS_CALL,
            rsi: 0,
            user_rip: 0x404_000,
        };
        tcb(1, |t| t.syscall_frame = &f_call as *const _ as u64);
        assert!(
            !repair_relink_admits(&ep, peer),
            "a reply-wait frame is not this queue's receive waiter"
        );

        // A dying waiter fails even with a live frame.
        tcb(1, |t| {
            t.syscall_frame = &f_live as *const _ as u64;
            t.dying = true;
        });
        assert!(!repair_relink_admits(&ep, peer));
    }

    /// Source gate on the production repair: the SYS_CALL stale-pop arm
    /// must route any re-link through `requeue_ipc_receiver` (the
    /// gen+state+frame gate) and must contain no bare
    /// `ep.push_recv(peer.idx)` — the exact call that rebuilt the
    /// poisoned head.
    #[test]
    fn sys_call_repair_relink_is_frame_gated_in_source() {
        let src = std::fs::read_to_string(format!(
            "{}/../../src/syscall/mod.rs",
            env!("CARGO_MANIFEST_DIR")
        ))
        .expect("read syscall/mod.rs");

        assert!(
            !src.contains("ep.push_recv(peer.idx)"),
            "a bare `ep.push_recv(peer.idx)` relink is back in \
             syscall/mod.rs — the SYS_CALL stale-pop repair must go \
             through `requeue_ipc_receiver` so the frame gate applies"
        );
        assert!(
            src.contains("requeue_ipc_receiver(&endpoint_cap, peer)"),
            "the SYS_CALL stale-pop repair must relink through the \
             frame-gated `requeue_ipc_receiver` helper"
        );
        // The pop gate itself must still carry the wait-identity check.
        assert!(
            src.contains("recv_wait_frame_live("),
            "the receive-pop frame gate was removed — stale entries \
             would again pass identity checks"
        );
    }
}
