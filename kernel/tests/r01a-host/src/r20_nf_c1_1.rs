//! FASE 20.8 / NF-C1-1 — structurally-atomic IPC cap-deposit → commit.
//!
//! `CapabilitySpace::ipc_deposit_and_commit` is REAL production code via
//! #[path]; the THREADS table is the host mirror. Software-model evidence:
//! under the combined hold (CAP_SPACE → THREADS[peer]) a refused commit
//! can never leave deposited caps behind, and a failed deposit can never
//! leave a commit installed.
//!
//! Mutation-sensitivity: reverting to the old deposit-then-commit order
//! makes `expired_peer_*` tests fail (caps would be installed before the
//! refusal), and removing the deposit's internal all-or-nothing property
//! makes `deposit_failure_*` tests fail.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::space::{CapabilitySpace, DepositCommitError};
    use crate::cap::cdt::CDT;
    use crate::ipc::message::MessageRegisters;
    use crate::sched::scheduler::{TestTcb, ThreadEntry, THREADS};
    use crate::sched::tcb::{PendingIpc, ThreadState};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        for slot in &THREADS {
            *slot.lock() = None;
        }
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let receiver = space.test_create_cnode(5).expect("receiver CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self cap");
        (space, root, receiver)
    }

    /// Install a peer TCB wired to the given cspace root; returns its
    /// generation.
    fn install_peer(
        space: &mut CapabilitySpace,
        idx: usize,
        receiver: u64,
        state: ThreadState,
    ) -> u64 {
        let root_handle = space
            .test_handle_for(CapType::CNode, receiver)
            .expect("receiver root handle");
        let mut t = TestTcb::new();
        t.state = state;
        t.cspace_root =
            Some(Capability::for_object(CapType::CNode, CapRights::ALL, root_handle));
        *THREADS[idx].lock() = Some(ThreadEntry { tcb: t });
        THREADS[idx].lock().as_ref().unwrap().tcb.generation
    }

    /// Install a GRANT-bearing Endpoint source cap in `root` and return it.
    fn source_cap(space: &mut CapabilitySpace, root: u64, slot: usize) -> Capability {
        space
            .test_insert_cap(
                root,
                slot,
                Capability::new(
                    CapType::Endpoint,
                    CapRights::READ | CapRights::GRANT,
                    slot as u64,
                ),
            )
            .expect("source cap");
        space.test_slot_cap(root, slot).expect("fetch source cap")
    }

    fn receiver_slot_is_empty(space: &CapabilitySpace, receiver: u64, slot: usize) -> bool {
        space.test_slot_cap(receiver, slot).is_none()
    }

    fn pending_of(idx: usize) -> Option<(usize, [u64; 3], usize)> {
        THREADS[idx]
            .lock()
            .as_ref()
            .and_then(|e| {
                e.tcb
                    .pending_ipc
                    .as_ref()
                    .map(|p| (p.sender_idx, p.cap_slots, p.cap_count))
            })
    }

    #[test]
    fn fenced_receiver_commits_only_for_its_saved_wait_target() {
        use crate::lifetime::{SwitchOut, SwitchTarget};

        let _guard = TEST_LOCK.lock().expect("test lock poisoned");
        for target in [
            SwitchTarget::Blocked(ThreadState::BlockedOnReceive),
            SwitchTarget::Blocked(ThreadState::BlockedOnSend),
            SwitchTarget::Ready,
        ] {
            let (mut space, _root, receiver) = fresh_space();
            let generation = install_peer(&mut space, 4, receiver, ThreadState::SwitchingOut);
            {
                let mut slot = THREADS[4].lock();
                let tcb = &mut slot.as_mut().unwrap().tcb;
                tcb.active_on_cpu = Some(0);
                tcb.switch_out = Some(SwitchOut {
                    target, wake_pending: false, epoch: 1, source_cpu: 0,
                });
            }
            let is_receiver = target == SwitchTarget::Blocked(ThreadState::BlockedOnReceive);
            let result = space.ipc_deposit_and_commit(
                4, generation, ThreadState::BlockedOnReceive, None,
                |_| {
                    assert!(is_receiver, "wrong target reached the deposit plan");
                    Ok(([None, None, None], 0))
                },
                |tcb, cap_slots, cap_count| {
                    assert_eq!(tcb.state, ThreadState::SwitchingOut);
                    tcb.pending_ipc = Some(PendingIpc {
                        sender_idx: 0, is_call: false, sender_tid: 12, sender_gen: 1,
                        message: MessageRegisters::one_word(0, 0x7c), cap_slots, cap_count,
                    });
                },
            );
            assert_eq!(result.is_ok(), is_receiver);
            assert_eq!(pending_of(4).is_some(), is_receiver);
            assert_eq!(THREADS[4].lock().as_ref().unwrap().tcb.state, ThreadState::SwitchingOut);
        }
    }

    #[test]
    fn queued_call_advances_its_fenced_target_without_releasing_the_context() {
        use crate::lifetime::{SwitchOut, SwitchTarget};

        let _guard = TEST_LOCK.lock().expect("test lock poisoned");
        let (mut space, _root, receiver) = fresh_space();
        let generation = install_peer(&mut space, 4, receiver, ThreadState::SwitchingOut);
        {
            let mut slot = THREADS[4].lock();
            let tcb = &mut slot.as_mut().unwrap().tcb;
            tcb.active_on_cpu = Some(0);
            tcb.switch_out = Some(SwitchOut {
                target: SwitchTarget::Blocked(ThreadState::BlockedOnSend),
                wake_pending: false, epoch: 7, source_cpu: 0,
            });
        }
        space.ipc_deposit_and_commit(
            4, generation, ThreadState::BlockedOnSend, None,
            |_| Ok(([None, None, None], 0)),
            |tcb, _, _| assert!(tcb.set_ipc_wait_state(ThreadState::BlockedOnReceive)),
        ).expect("queued call pairs under the same atomic commit");
        let slot = THREADS[4].lock();
        let tcb = &slot.as_ref().unwrap().tcb;
        assert_eq!(tcb.state, ThreadState::SwitchingOut);
        assert_eq!(tcb.active_on_cpu, Some(0));
        assert_eq!(tcb.switch_out.unwrap().epoch, 7);
        assert!(tcb.is_logically_waiting_in(ThreadState::BlockedOnReceive));
        assert!(!tcb.is_logically_waiting_in(ThreadState::BlockedOnSend));
    }

    /// NF-C1-1 core: a peer that expired in the commit window refuses the
    /// whole transaction — zero caps installed, no pending_ipc, no reply
    /// link. Under the old deposit-then-commit order the caps would have
    /// been inserted before the refusal (orphaned authority).
    #[test]
    fn expired_peer_commit_refusal_leaves_no_orphan_caps() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, receiver) = fresh_space();
        let src = source_cap(&mut space, root, 3);
        let peer_gen = install_peer(&mut space, 4, receiver, ThreadState::BlockedOnReceive);
        // Model "peer expired between pop and commit": the same shape
        // drain_expired_timer_events leaves — state flipped, flag set.
        {
            let mut entry = THREADS[4].lock();
            let tcb = &mut entry.as_mut().unwrap().tcb;
            tcb.state = ThreadState::Ready;
            tcb.ipc_timed_out = true;
        }

        let result = space.ipc_deposit_and_commit(
            4,
            peer_gen,
            ThreadState::BlockedOnReceive,
            None,
            |_| Ok(([Some(src), None, None], 1)),
            |tcb, cap_slots, cap_count| {
                tcb.pending_ipc = Some(PendingIpc {
                    sender_idx: 0,
                    is_call: false,
                    sender_tid: 0xC0DE,
                    sender_gen: 0,
                    message: MessageRegisters::empty(),
                    cap_slots,
                    cap_count,
                });
            },
        );
        assert_eq!(
            result.err().map(|e| e.message()),
            Some("IPC peer expired or was recycled in the commit window")
        );
        for slot in 0..32 {
            assert!(
                receiver_slot_is_empty(&space, receiver, slot),
                "receiver slot {} must be untouched after refused commit",
                slot
            );
        }
        assert!(pending_of(4).is_none(), "no pending_ipc may be installed");
        assert_eq!(
            THREADS[4].lock().as_ref().unwrap().tcb.reply_thread,
            None,
            "no reply link may be installed"
        );
    }

    /// Same refusal via a recycled generation (slot reused mid-window).
    #[test]
    fn recycled_peer_generation_refuses_without_caps() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, receiver) = fresh_space();
        let src = source_cap(&mut space, root, 3);
        let peer_gen = install_peer(&mut space, 5, receiver, ThreadState::BlockedOnReceive);

        let result = space.ipc_deposit_and_commit(
            5,
            peer_gen.wrapping_add(1),
            ThreadState::BlockedOnReceive,
            None,
            |_| Ok(([Some(src), None, None], 1)),
            |tcb, cap_slots, cap_count| {
                tcb.pending_ipc = Some(PendingIpc {
                    sender_idx: 0,
                    is_call: false,
                    sender_tid: 0xC0DE,
                    sender_gen: 0,
                    message: MessageRegisters::empty(),
                    cap_slots,
                    cap_count,
                });
            },
        );
        assert!(matches!(
            result,
            Err(DepositCommitError::PeerGone(_))
        ));
        for slot in 0..32 {
            assert!(receiver_slot_is_empty(&space, receiver, slot));
        }
        assert!(pending_of(5).is_none());
    }

    /// Deposit failure (receiver CSpace out of free slots mid-plan) must
    /// install neither caps nor a commit — the deposit stays
    /// all-or-nothing and the commit never runs.
    #[test]
    fn deposit_failure_installs_no_caps_and_no_commit() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, receiver) = fresh_space();
        // Three good sources, only TWO free IPC slots on the receiver —
        // the slot scan fails for the third cap before any insert.
        let caps = [
            Some(source_cap(&mut space, root, 3)),
            Some(source_cap(&mut space, root, 4)),
            Some(source_cap(&mut space, root, 5)),
        ];
        for slot in 16..30 {
            space
                .test_insert_cap(
                    receiver,
                    slot,
                    Capability::new(
                        CapType::Notification,
                        CapRights::READ,
                        slot as u64,
                    ),
                )
                .expect("occupy receiver slot");
        }
        // receiver has 32 slots; 16..30 occupied → only 30,31 free.
        let peer_gen = install_peer(&mut space, 6, receiver, ThreadState::BlockedOnReceive);

        let mut commit_ran = false;
        let result = space.ipc_deposit_and_commit(
            6,
            peer_gen,
            ThreadState::BlockedOnReceive,
            None,
            |_| Ok((caps.clone(), 3)),
            |tcb, cap_slots, cap_count| {
                commit_ran = true;
                tcb.pending_ipc = Some(PendingIpc {
                    sender_idx: 0,
                    is_call: false,
                    sender_tid: 0xC0DE,
                    sender_gen: 0,
                    message: MessageRegisters::empty(),
                    cap_slots,
                    cap_count,
                });
            },
        );
        assert!(matches!(result, Err(DepositCommitError::Deposit(_))));
        assert!(!commit_ran, "commit must not run after a failed deposit");
        assert!(
            receiver_slot_is_empty(&space, receiver, 30)
                && receiver_slot_is_empty(&space, receiver, 31),
            "no partially-installed derived cap may remain"
        );
        assert!(pending_of(6).is_none());
    }

    /// Caller `plan` refusal aborts before any slot is written and is
    /// reported as `Rejected` — peer still a live waiter (requeueable).
    #[test]
    fn plan_rejection_is_pre_deposit_and_reports_rejected() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, _root, receiver) = fresh_space();
        let peer_gen = install_peer(&mut space, 7, receiver, ThreadState::BlockedOnReceive);

        let result = space.ipc_deposit_and_commit(
            7,
            peer_gen,
            ThreadState::BlockedOnReceive,
            None,
            |_| Err("receiver frame moved before IPC commit"),
            |_tcb, _s, _c| {},
        );
        assert!(matches!(result, Err(DepositCommitError::Rejected(_))));
        for slot in 0..32 {
            assert!(receiver_slot_is_empty(&space, receiver, slot));
        }
        assert!(pending_of(7).is_none());
    }

    /// Happy path: caps deposited at the returned slots, the commit runs
    /// in the same hold, and the receiver wakes afterwards unchanged.
    #[test]
    fn happy_path_installs_caps_pending_ipc_and_reply_link() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, receiver) = fresh_space();
        let src = source_cap(&mut space, root, 3);
        let peer_gen = install_peer(&mut space, 0, receiver, ThreadState::BlockedOnReceive);

        let (slots, count, ()) = space
            .ipc_deposit_and_commit(
                0,
                peer_gen,
                ThreadState::BlockedOnReceive,
                None,
                |_| Ok(([Some(src), None, None], 1)),
                |tcb, cap_slots, cap_count| {
                    tcb.reply_thread = Some(1);
                    tcb.pending_ipc = Some(PendingIpc {
                        sender_idx: 1,
                        is_call: false,
                        sender_tid: 0xC0DE,
                        sender_gen: 0,
                        message: MessageRegisters::empty(),
                        cap_slots,
                        cap_count,
                    });
                },
            )
            .expect("combined deposit+commit");
        assert_eq!(count, 1);
        let deposited = space
            .test_slot_cap(receiver, slots[0] as usize)
            .expect("derived cap installed");
        assert_eq!(deposited.cap_type, CapType::Endpoint);
        let (sender, pend_slots, pend_count) =
            pending_of(0).expect("pending_ipc installed in the same hold");
        assert_eq!(sender, 1);
        assert_eq!(pend_slots, slots);
        assert_eq!(pend_count, 1);
        assert_eq!(THREADS[0].lock().as_ref().unwrap().tcb.reply_thread, Some(1));

        // The wake stays outside the combined hold, as before.
        crate::sched::scheduler::unblock_thread(0);
        assert_eq!(
            THREADS[0].lock().as_ref().unwrap().tcb.state,
            ThreadState::Ready
        );
    }

    /// The combined hold also covers the SYS_RECV shape — deposit into an
    /// explicit (current-thread) root while the commit runs on the peer.
    #[test]
    fn explicit_deposit_root_targets_a_different_cspace() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, receiver) = fresh_space();
        let src = source_cap(&mut space, root, 3);
        // The peer (sender) has NO cspace_root — deposit must still land
        // in the explicit receiver root.
        let mut t = TestTcb::new();
        t.state = ThreadState::BlockedOnSend;
        *THREADS[1].lock() = Some(ThreadEntry { tcb: t });
        let peer_gen = THREADS[1].lock().as_ref().unwrap().tcb.generation;
        let target = space
            .test_handle_for(CapType::CNode, receiver)
            .expect("receiver root handle");

        let (slots, count, ()) = space
            .ipc_deposit_and_commit(
                1,
                peer_gen,
                ThreadState::BlockedOnSend,
                Some(target),
                |_| Ok(([Some(src), None, None], 1)),
                |tcb, _s, _c| {
                    tcb.reply_thread = Some(2);
                    tcb.state = ThreadState::BlockedOnReceive;
                },
            )
            .expect("explicit-root deposit+commit");
        assert_eq!(count, 1);
        assert!(space
            .test_slot_cap(receiver, slots[0] as usize)
            .is_some());
        assert_eq!(
            THREADS[1].lock().as_ref().unwrap().tcb.state,
            ThreadState::BlockedOnReceive
        );
        assert_eq!(THREADS[1].lock().as_ref().unwrap().tcb.reply_thread, Some(2));
    }
}
