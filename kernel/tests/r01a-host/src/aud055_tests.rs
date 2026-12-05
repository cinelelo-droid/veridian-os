//! AUD-055 lifetime regressions.
//!
//! Every scenario is a deterministic sequence of linearization points. The
//! legacy model encodes the pre-fix scheduler order (Ready before context
//! save); the production `lifetime` policy is the fixed state machine.

use crate::lifetime::{
    identity_is_current, LifecycleError, LifecycleModel, TcbIdentity, ThreadState, WakeDisposition,
};
use crate::placement::{self, SmpOwnershipModel, SmpOwnershipState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LegacyWindowReport {
    claimed_by_second_cpu: bool,
    deleted_before_context_save: bool,
    late_write_into_reused_slot: bool,
}

/// Faithful model of the base scheduler transition order (AUD-055).
fn legacy_window() -> LegacyWindowReport {
    let mut slot = LegacySlot::running();
    // reschedule_current_inner: mark Ready + enqueue while still executing.
    slot.state = ThreadState::Ready;

    // Interleaving A: delete_thread accepts Ready (it only refuses Running),
    // erases the slot, and a new TCB reuses the same index. The source CPU
    // then reaches switch_to and writes into the reused slot.
    let deleted_before_context_save = slot.try_delete();
    slot.reuse(2);
    let late_write_into_reused_slot = !slot.context_saved;

    // Interleaving B: another CPU claims the now-Ready TCB before switch_to
    // runs, so the same context executes on two CPUs.
    let mut slot = LegacySlot::running();
    slot.state = ThreadState::Ready;
    let claimed_by_second_cpu = slot.try_claim(1);

    LegacyWindowReport {
        claimed_by_second_cpu,
        deleted_before_context_save,
        late_write_into_reused_slot,
    }
}

struct LegacySlot {
    generation: u64,
    live: bool,
    state: ThreadState,
    active_on_cpu: Option<u8>,
    context_saved: bool,
}

impl LegacySlot {
    fn running() -> Self {
        Self {
            generation: 1,
            live: true,
            state: ThreadState::Running,
            active_on_cpu: Some(0),
            context_saved: true,
        }
    }

    fn try_claim(&mut self, cpu: u8) -> bool {
        if !self.live || self.state != ThreadState::Ready {
            return false;
        }
        self.state = ThreadState::Running;
        self.active_on_cpu = Some(cpu);
        self.context_saved = false;
        true
    }

    fn try_delete(&mut self) -> bool {
        if self.state == ThreadState::Running {
            return false;
        }
        self.live = false;
        true
    }

    fn reuse(&mut self, generation: u64) {
        self.generation = generation;
        self.live = true;
        self.state = ThreadState::Ready;
        self.active_on_cpu = None;
        self.context_saved = false;
    }
}

fn running_model(cpu: u8) -> LifecycleModel {
    let mut model = LifecycleModel::ready(4, 1, cpu);
    model.claim(cpu).expect("initial claim");
    model
}

#[test]
fn aud055_legacy_early_ready_window_is_reproducible() {
    let report = legacy_window();
    assert!(report.claimed_by_second_cpu);
    assert!(report.deleted_before_context_save);
    assert!(report.late_write_into_reused_slot);
}

#[test]
fn aud055_switch_out_blocks_claim_and_delete_until_context_save() {
    let mut model = running_model(0);
    let epoch = model.begin_preempt(0).expect("begin switch");
    assert_eq!(model.state, ThreadState::SwitchingOut);
    assert!(model.active_on_cpu.is_some());
    assert!(!model.context_saved);

    assert!(model.claim(0).is_err(), "switching-out TCB must not be claimable");
    assert!(model.claim(1).is_err(), "no second CPU may claim it");
    assert!(matches!(
        model.begin_delete(),
        Err(LifecycleError::DeleteBusy)
    ));
    assert!(model.erase().is_err());

    let identity = model.current_identity();
    assert_eq!(model.complete(identity, epoch), Ok(ThreadState::Ready));
    assert!(model.context_saved);
    assert_eq!(model.active_on_cpu, None);
    assert!(model.complete(identity, epoch).is_err(), "duplicate completion");

    model.assigned_cpu = 1;
    model.claim(1).expect("claim after acknowledged switch");
    assert!(matches!(
        model.begin_delete(),
        Err(LifecycleError::DeleteBusy)
    ));

    let epoch = model.begin_preempt(1).expect("second switch");
    let identity = model.current_identity();
    assert_eq!(model.complete(identity, epoch), Ok(ThreadState::Ready));
    model.begin_delete().expect("quiescent delete");
    model.erase().expect("erase quiescent slot");
}

#[test]
fn aud055_stale_completion_cannot_touch_a_reused_slot() {
    let mut model = running_model(0);
    let epoch = model.begin_preempt(0).expect("begin switch");
    let old_identity = model.current_identity();
    assert_eq!(
        model.complete(old_identity, epoch),
        Ok(ThreadState::Ready)
    );
    model.begin_delete().expect("delete");
    model.erase().expect("erase");
    let new_identity = model.reuse(2);
    assert_ne!(old_identity, new_identity);
    assert!(matches!(
        model.complete(old_identity, epoch),
        Err(LifecycleError::StaleGeneration)
    ));
    assert!(!identity_is_current(
        old_identity,
        model.live,
        new_identity.index,
        new_identity.generation,
        model.dying
    ));
}

#[test]
fn aud055_wake_during_switch_out_is_deferred_exactly_once() {
    let mut model = running_model(0);
    let epoch = model.begin_block(0, ThreadState::BlockedOnReceive).unwrap();
    assert_eq!(model.wake(), WakeDisposition::Deferred);
    assert_eq!(model.wake(), WakeDisposition::Duplicate);
    let identity = model.current_identity();
    assert_eq!(model.complete(identity, epoch), Ok(ThreadState::Ready));
    assert_eq!(model.wake(), WakeDisposition::Duplicate);
    model.begin_delete().expect("woken thread is quiescent");
}

#[test]
fn aud055_timeout_and_delivery_have_one_observable_result() {
    // Quiescent blocked receiver: delivery and timeout both attempt the same
    // wake linearization; exactly one wins and the other is a duplicate.
    let mut model = running_model(0);
    let epoch = model.begin_block(0, ThreadState::BlockedOnReceive).unwrap();
    let identity = model.current_identity();
    assert_eq!(model.complete(identity, epoch), Ok(ThreadState::BlockedOnReceive));
    assert_eq!(model.wake(), WakeDisposition::Woke);
    assert_eq!(model.wake(), WakeDisposition::Duplicate);
    assert_eq!(model.state, ThreadState::Ready);

    // Early endpoint publication before block_current: both events defer, and
    // only one pending wake reaches completion.
    let mut model = running_model(0);
    model.state = ThreadState::BlockedOnReceive;
    assert_eq!(model.wake(), WakeDisposition::Deferred);
    assert_eq!(model.wake(), WakeDisposition::Duplicate);
    let epoch = model.begin_block(0, ThreadState::BlockedOnReceive).unwrap();
    assert!(model.switch_out.unwrap().wake_pending);
    let identity = model.current_identity();
    assert_eq!(model.complete(identity, epoch), Ok(ThreadState::Ready));
}

#[test]
fn aud055_delete_refuses_while_a_transient_user_is_pinned() {
    let mut model = LifecycleModel::ready(4, 1, 0);
    model.acquire_user().expect("pin");
    assert!(matches!(
        model.begin_delete(),
        Err(LifecycleError::UsersActive)
    ));
    assert!(!model.dying);
    model.release_user();
    model.begin_delete().expect("unpinned delete");
    model.erase().expect("erase");
}

#[test]
fn aud055_sibling_exit_waits_for_switching_out_sibling() {
    let mut self_model = running_model(0);
    let mut sibling = running_model(0);

    assert!(sibling.begin_delete().is_err());
    let epoch = sibling.begin_preempt(0).expect("sibling starts switch");
    assert!(sibling.begin_delete().is_err(), "SwitchingOut is active");
    let identity = sibling.current_identity();
    assert_eq!(sibling.complete(identity, epoch), Ok(ThreadState::Ready));
    sibling.begin_delete().expect("quiescent sibling delete");
    sibling.erase().expect("sibling slot erased");

    let epoch = self_model.begin_exit(0).expect("exit");
    let identity = self_model.current_identity();
    assert_eq!(self_model.complete(identity, epoch), Ok(ThreadState::Inactive));
    self_model.dying = true;
    self_model.begin_delete().expect("dying exit record");
    self_model.erase().expect("self slot erased");
}

#[test]
fn aud055_migration_cancel_keeps_exactly_one_placement() {
    let mut ownership = SmpOwnershipModel::new(4);
    ownership.make_runnable(0).unwrap();
    ownership.begin_running(0).unwrap();
    ownership.yield_running().unwrap();
    ownership.request_migration(1).unwrap();
    let message = ownership.begin_transit().unwrap();
    ownership.rollback_to_source().unwrap();
    assert_eq!(ownership.state(), SmpOwnershipState::Runnable(0));
    assert!(ownership.receive_message(message).is_err(), "late delivery rejected");
    assert_eq!(ownership.state(), SmpOwnershipState::Runnable(0));

    let generation_7 = placement::MigrationMessage::for_tcb(4, 7, 0, 1, 3);
    let generation_8 = placement::MigrationMessage::for_tcb(4, 8, 0, 1, 3);
    assert!(generation_7.checksum_is_valid());
    assert!(generation_8.checksum_is_valid());
    assert_ne!(generation_7, generation_8);
    assert_ne!(generation_7.checksum, generation_8.checksum);
}

#[test]
fn aud055_queued_peer_and_notification_identities_survive_slot_reuse() {
    let _guard = crate::HARNESS_TEST_LOCK.lock().expect("test lock poisoned");
    use crate::ipc::endpoint::IpcEndpoint;
    use crate::ipc::notification::Notification;
    use crate::sched::scheduler::{TestTcb, ThreadEntry, THREADS};
    use crate::sched::tcb::ThreadState as HostThreadState;

    fn install(idx: usize, generation: u64, state: HostThreadState) {
        let mut tcb = TestTcb::new();
        tcb.generation = generation;
        tcb.state = state;
        *THREADS[idx].lock() = Some(ThreadEntry { tcb });
    }

    for slot in &THREADS {
        *slot.lock() = None;
    }

    install(1, 11, HostThreadState::BlockedOnReceive);
    let mut endpoint = IpcEndpoint::new();
    endpoint.push_recv(1);
    let peer = endpoint.pop_recv().expect("queued receiver");
    let peer_identity = TcbIdentity::new(peer.idx, peer.generation);
    assert!(identity_is_current(
        peer_identity,
        true,
        1,
        11,
        false
    ));

    install(1, 12, HostThreadState::Ready);
    assert!(!identity_is_current(
        peer_identity,
        true,
        1,
        12,
        false
    ));

    install(2, 21, HostThreadState::BlockedOnNotification);
    let mut notification = Notification::new();
    assert!(notification.wait(2).is_none());
    let waiter = notification.signal(0b1).expect("waiting thread");
    assert_eq!(waiter, TcbIdentity::new(2, 21));
    install(2, 22, HostThreadState::Ready);
    assert!(!identity_is_current(waiter, true, 2, 22, false));
}

#[test]
fn aud055_concurrent_switch_delete_claim_with_barriers() {
    use std::sync::{Arc, Barrier, Mutex};
    use std::thread;

    struct Shared {
        model: LifecycleModel,
        epoch: u64,
        identity: TcbIdentity,
    }

    let mut model = running_model(0);
    let epoch = model.begin_preempt(0).expect("switch begins");
    let identity = model.current_identity();
    let shared = Arc::new(Mutex::new(Shared {
        model,
        epoch,
        identity,
    }));
    let barrier = Arc::new(Barrier::new(3));
    let results = Arc::new(Mutex::new(Vec::new()));

    let mut handles = Vec::new();
    for role in 0..3u8 {
        let shared = Arc::clone(&shared);
        let barrier = Arc::clone(&barrier);
        let results = Arc::clone(&results);
        handles.push(thread::spawn(move || {
            // Phase 1: claim and delete must both be refused while switching.
            barrier.wait();
            let first = {
                let mut s = shared.lock().unwrap();
                match role {
                    0 => format!("claim:{:?}", s.model.claim(1)),
                    1 => format!("delete:{:?}", s.model.begin_delete()),
                    _ => "wait".to_string(),
                }
            };
            results.lock().unwrap().push(first);

            // Phase 2: the incoming-context completion publishes Ready.
            barrier.wait();
            if role == 2 {
                let mut s = shared.lock().unwrap();
                let identity = s.identity;
                let epoch = s.epoch;
                s.model.complete(identity, epoch).unwrap();
            }

            // Phase 3: only the completing actor may claim.
            barrier.wait();
            if role == 0 {
                let mut s = shared.lock().unwrap();
                s.model.assigned_cpu = 1;
                assert!(s.model.claim(1).is_ok());
            }

            // Phase 4: delete observes Running and refuses.
            barrier.wait();
            if role == 1 {
                let mut s = shared.lock().unwrap();
                assert!(matches!(
                    s.model.begin_delete(),
                    Err(LifecycleError::DeleteBusy)
                ));
            }
            barrier.wait();
        }));
    }
    for handle in handles {
        handle.join().expect("barrier worker");
    }

    let results = results.lock().unwrap();
    assert!(results.iter().any(|r| r.starts_with("claim:Err")));
    assert!(results.iter().any(|r| r.starts_with("delete:Err")));
}

#[test]
fn aud055_concurrent_wake_race_has_one_winner() {
    use std::sync::{Arc, Barrier, Mutex};
    use std::thread;

    let mut model = running_model(0);
    let epoch = model.begin_block(0, ThreadState::BlockedOnReceive).unwrap();
    let identity = model.current_identity();
    model.complete(identity, epoch).unwrap();
    let model = Arc::new(Mutex::new(model));
    let barrier = Arc::new(Barrier::new(9));
    let outcomes = Arc::new(Mutex::new(Vec::new()));

    let mut handles = Vec::new();
    for _ in 0..8 {
        let model = Arc::clone(&model);
        let barrier = Arc::clone(&barrier);
        let outcomes = Arc::clone(&outcomes);
        handles.push(thread::spawn(move || {
            barrier.wait();
            let outcome = model.lock().unwrap().wake();
            outcomes.lock().unwrap().push(outcome);
        }));
    }
    barrier.wait();
    for handle in handles {
        handle.join().unwrap();
    }

    let outcomes = outcomes.lock().unwrap();
    assert_eq!(
        outcomes
            .iter()
            .filter(|o| **o == WakeDisposition::Woke)
            .count(),
        1
    );
    assert_eq!(
        outcomes
            .iter()
            .filter(|o| **o == WakeDisposition::Duplicate)
            .count(),
        7
    );
}

#[test]
fn aud055_seeded_interleavings_preserve_lifetime_invariants() {
    fn next(state: &mut u64) -> u64 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        *state
    }

    for seed in [1u64, 0x9e37_79b9, 0xdead_beef, 0x1234_5678] {
        let mut rng = seed;
        let mut model = LifecycleModel::ready(4, 1, 0);
        let mut epoch = 0u64;
        for _ in 0..400 {
            match next(&mut rng) % 11 {
                0 => {
                    let _ = model.claim(0);
                }
                1 => {
                    if let Ok(e) = model.begin_preempt(0) {
                        epoch = e;
                    }
                }
                2 => {
                    if let Ok(e) = model.begin_block(0, ThreadState::BlockedOnReceive) {
                        epoch = e;
                    }
                }
                3 => {
                    let identity = model.current_identity();
                    let _ = model.complete(identity, epoch);
                }
                4 => {
                    let _ = model.wake();
                }
                5 => {
                    let _ = model.begin_delete();
                }
                6 => {
                    let _ = model.erase();
                }
                7 => {
                    if !model.live {
                        model.reuse(model.reused_generation + 1);
                    }
                }
                8 => {
                    let _ = model.acquire_user();
                }
                9 => model.release_user(),
                _ => {
                    if let Ok(e) = model.begin_exit(0) {
                        epoch = e;
                    }
                }
            }

            if model.state.is_active() {
                assert!(
                    model.active_on_cpu.is_some(),
                    "seed {seed:#x}: active state without CPU"
                );
            }
            if model.state == ThreadState::Ready {
                assert!(
                    model.active_on_cpu.is_none(),
                    "seed {seed:#x}: Ready while owned by a CPU"
                );
                assert!(
                    model.context_saved,
                    "seed {seed:#x}: Ready before context save"
                );
            }
            if model.state.is_blocked() {
                assert!(
                    model.context_saved,
                    "seed {seed:#x}: blocked before context save"
                );
            }
            if model.deletion_linearized {
                assert!(model.dying, "seed {seed:#x}: delete without dying");
            }
            if !model.live {
                assert!(
                    !model.state.is_active(),
                    "seed {seed:#x}: dead slot still active"
                );
            }
        }
    }
}

#[test]
fn aud055_runtime_preserves_early_wake_and_conditional_park() {
    let sched = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let unblock = sched.find("fn unblock_thread_inner").unwrap();
    let branch = unblock + sched[unblock..].find("match entry.tcb.state {").unwrap();
    let ready = branch + sched[branch..].find("entry.tcb.state = ThreadState::Ready").unwrap();
    let early = &sched[branch..ready];
    assert!(early.contains("if entry.tcb.active_on_cpu.is_some()"));
    assert!(early.contains("entry.tcb.deferred_wake = true"));
    assert!(early.contains("break true"));

    let block = sched.find("fn block_current_inner").unwrap();
    let end = block + sched[block..].find("\n}\n").unwrap();
    let block = &sched[block..end];
    let condition = block.find("unless.is_some_and(|flag| flag.load(Ordering::Acquire))").unwrap();
    let fence = block.find("begin_switch_out_locked(").unwrap();
    assert!(condition < fence);
    assert!(block[fence..].contains("if entry.tcb.deferred_wake"));
    assert!(block[fence..].contains("lifetime::note_pending_wake(switch)"));
}

#[test]
fn aud055_logical_wait_preserves_only_the_exact_blocked_target() {
    use crate::lifetime::{SwitchOut, SwitchTarget};
    use crate::sched::scheduler::TestTcb;

    let waits = [ThreadState::BlockedOnSend, ThreadState::BlockedOnReceive,
        ThreadState::BlockedOnNotification];
    for expected in waits {
        let mut tcb = TestTcb::new();
        tcb.state = expected;
        tcb.active_on_cpu = Some(0);
        assert!(tcb.is_logically_waiting_in(expected));
        tcb.state = ThreadState::SwitchingOut;
        tcb.switch_out = Some(SwitchOut {
            target: SwitchTarget::Blocked(expected), wake_pending: false,
            epoch: 1, source_cpu: 0,
        });
        for other in waits {
            assert_eq!(tcb.is_logically_waiting_in(other), other == expected);
        }
        tcb.active_on_cpu = None;
        assert!(!tcb.is_logically_waiting_in(expected));
        tcb.active_on_cpu = Some(0);
        tcb.switch_out = None;
        assert!(!tcb.is_logically_waiting_in(expected));
        for target in [SwitchTarget::Ready, SwitchTarget::Suspended, SwitchTarget::Inactive] {
            tcb.switch_out = Some(SwitchOut {
                target, wake_pending: false, epoch: 2, source_cpu: 0,
            });
            assert!(!tcb.is_logically_waiting_in(expected));
        }
        assert!(!tcb.is_logically_waiting_in(ThreadState::Ready));
    }
}

#[test]
fn aud055_fastpath_completion_uses_the_aligned_incoming_frame() {
    assert_eq!(core::mem::size_of::<crate::syscall::abi::SyscallFrame>() % 16, 0);
    let src = crate::source_pins::read_anchor("kernel/src/arch/x86_64/syscall.rs");
    let stack = src.find("\"mov rsp, gs:[88]\"").unwrap();
    let complete = stack + src[stack..].find("\"call {complete_fastpath_switch}\"").unwrap();
    let restore = stack + src[stack..].find("\"mov rbp, [rsp + 40]\"").unwrap();
    assert!(stack < complete && complete < restore);
    assert!(!src[stack..restore].contains("sub rsp, 8"));
    assert!(!src[stack..restore].contains("add rsp, 8"));
}

#[test]
fn aud055_runtime_suspend_prepares_a_fenced_handoff() {
    use crate::lifetime::{begin_switch_out, complete_switch_out, SwitchTarget};
    let switch = begin_switch_out(ThreadState::Suspended, Some(0), 0,
        SwitchTarget::Suspended, 9).expect("owner acknowledges a suspension request");
    assert_eq!(complete_switch_out(switch), ThreadState::Suspended);

    let src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let suspend = src.find("pub fn suspend_thread(").unwrap();
    let running = suspend + src[suspend..].find("ThreadState::Running => {").unwrap();
    let end = running + src[running..].find("remote_suspend_kick = Some(cpu)").unwrap();
    let local = &src[running..end];
    let fence = local.find("begin_switch_out_locked(").unwrap();
    let claim = local.find("claim_next_inner(&mut q, cpu)").unwrap();
    let handoff = local.find("do_switch_inner(").unwrap();
    assert!(fence < claim && claim < handoff);
    assert!(!local.contains("pick_next_inner("));

    let reschedule = src.find("fn reschedule_current_inner(").unwrap();
    let end = reschedule + src[reschedule..].find("\n}\n").unwrap();
    let owner = &src[reschedule..end];
    assert!(owner.contains("entry.tcb.state == ThreadState::Suspended"));
    assert!(owner.contains("entry.tcb.active_on_cpu == Some(cpu as u8)"));
    assert!(owner.find("SwitchTarget::Suspended").unwrap()
        < owner.find("begin_switch_out_locked(").unwrap());
}

#[test]
fn aud055_erase_uses_one_authoritative_scheduler_hold() {
    let src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let start = src.find("// C2-D7 (feature `pi-inheritance`): capture the dying thread's").unwrap();
    let end = start + src[start..].find("// IPC-FASE3: the slot is erased").unwrap();
    let erase = &src[start..end];
    assert!(!erase.contains("THREADS["), "erase must not relock its own TCB");
    assert!(!erase.contains("CORE_QUEUES["), "erase must not relock its own queue");
    assert!(!erase.contains("cap::space::remove_thread_from_ipc_queues"));
    let stamp = erase.find("match reaping {").unwrap();
    let clear = erase.find("*thread = None").unwrap();
    let unlock_thread = erase.find("drop(thread)").unwrap();
    let unlock_queue = erase.find("drop(q)").unwrap();
    assert!(stamp < clear && clear < unlock_thread && unlock_thread < unlock_queue);
    let before = &src[..start];
    let gate = before.rfind("if entry.tcb.switch_out_pending.is_some()").unwrap();
    assert!(before[gate..].contains("entry.tcb.users != 0"));
    assert!(before[gate..].contains("entry.tcb.active_on_cpu.is_some()"));
    let deletion = &before[before.find("fn delete_thread_impl_inner(").unwrap()..];
    let cpu_guard = deletion.find("if !placement::valid_cpu(cpu)").unwrap();
    let queue = deletion.find("let mut q = CORE_QUEUES[cpu].lock()").unwrap();
    assert!(cpu_guard < queue);
    assert_eq!(deletion.matches("if !identity.matches(thread_idx, entry.tcb.generation)").count(), 2);
}

#[test]
fn aud055_deadline_call_declares_reply_side_input_register_clobbers() {
    let src = crate::source_pins::read_anchor("userland_rt/src/lib.rs");
    let start = src.find("pub fn call_deadline_us(").unwrap();
    let end = start + src[start..].find("\n}\n").unwrap();
    let body = &src[start..end];
    assert!(body.contains("inout(\"rdi\") ep => _"));
    assert!(body.contains("inout(\"rsi\") msg.words[0] => _"));
    assert!(!body.contains("in(\"rdi\")"));
    assert!(!body.contains("in(\"rsi\")"));
}
