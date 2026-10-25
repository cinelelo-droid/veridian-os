//! # System Call Dispatcher
//!
//! Handles system calls from user mode and routes them to the appropriate subsystem.

// L13-2: `abi` is crate-visible so `cap::space`'s reclaim drain points
// (`drain_pending_reclaim`, `destroy_cspace{,_handle}` tails) can run the
// BOUND_INTERRUPTS owner-death sweep without pub-ing the ABI surface.
pub(crate) mod abi;
mod helpers;
#[cfg(feature = "r01b-runtime-ipc")]
pub(crate) mod r01b3_trace;
mod telemetry;

pub use abi::*;
pub(crate) use helpers::write_recv_output;
use helpers::*;
pub use telemetry::*;

use veridian_shared::syscall_abi::PolicyRules;

use crate::cap::capability::{CapRights, CapType, Capability};
use crate::ipc::endpoint::{ReceiveResult, SendResult};
use crate::ipc::message::MessageRegisters;
use crate::mm::address::{PhysAddr, VirtAddr, DIRECT_MAP_OFFSET, PAGE_SIZE};
use crate::mm::vmm::{PageFlags, PageTableManager};
use crate::sched::scheduler;
use crate::sched::tcb::{PendingIpc, ThreadState};

#[unsafe(no_mangle)]
pub extern "C" fn dispatch(frame: &mut SyscallFrame) -> u64 {
    record_syscall();
    crate::mm::tlb::synchronize_current_vspace(crate::mm::tlb::current_cpu_index());

    let current_idx = scheduler::current_thread_idx();
    if let Some(idx) = current_idx {
        let frame_ptr = frame as *mut SyscallFrame as u64;
        scheduler::with_tcb_mut(idx, |tcb| {
            tcb.syscall_frame = frame_ptr;
            // IPC-LR: a committed-reply mark belongs to exactly one
            // syscall's reply wait; never let it reach a later wait's
            // `arm_ipc_timeout` (e.g. a resume path that never ran
            // `take_ipc_timeout`), where it would leave that wait unarmed.
            tcb.ipc_wait_committed = false;
        });
        scheduler::r01e_note_user_entry(idx);
    }

    let syscall_num = frame.rax;

    /// C1 (PLAN-PHASE7 7.4): arm the R15 timeout before a blocking IPC
    /// wait; 0 (the pre-C1 contract) blocks forever.
    ///
    /// LANE-09 (heap-side exhaustion hardening): returns `false` when the
    /// per-core timer queue cannot take the event even after a stale-entry
    /// purge — the wait's bound cannot be honoured, so the caller must NOT
    /// `block_current`; it returns `SYS_ERR_TIMER_EXHAUSTED` instead.
    /// `arm_ipc_timeout` has already stamped `ipc_timed_out` on the
    /// already-committed waiter, which makes its queue link stale to every
    /// `is_live_waiter` gate; this arm then runs the same
    /// generation-pinned `remove_timed_out_thread_from_ipc_queues` sweep
    /// the deferred timeout purge uses (CAP_SPACE is legal here — no
    /// CORE_QUEUES lock is held at dispatch level), so the refused wait
    /// leaves no live link behind. `take_ipc_timeout` then CONSUMES the
    /// mark — same dead-wait drain the real timeout resume runs (raced
    /// `pending_ipc`/`reply_thread`/bit stores die with the wait) — so a
    /// later unbounded wait cannot misread the leftover flag as a real
    /// timeout.
    fn arm_ipc_timeout_from_frame(frame: &SyscallFrame) -> bool {
        if frame.r15 == 0 {
            return true;
        }
        if scheduler::arm_ipc_timeout(frame.r15) {
            return true;
        }
        if let Some(idx) = scheduler::current_thread_idx() {
            let generation =
                scheduler::with_tcb_mut(idx, |tcb| tcb.generation).unwrap_or(0);
            crate::cap::space::remove_timed_out_thread_from_ipc_queues(idx, generation);
        }
        scheduler::take_ipc_timeout();
        crate::serial_println!(
            "[MM] bounded wait refused: timer queue exhausted (SYS_ERR_TIMER_EXHAUSTED)"
        );
        false
    }

    /// C1: after a blocking wait resumes — true means the deadline fired:
    /// typed error, never an ambiguous success.
    fn ipc_timed_out() -> bool {
        scheduler::take_ipc_timeout()
    }

    /// L03-IPC (stale-frame drop): requeue a popped receiver only while it
    /// is still the same *receive* waiter — generation and state alone
    /// cannot distinguish this endpoint's wait from a same-generation
    /// re-block into a reply wait or another endpoint, so the saved frame
    /// must still decode SYS_RECV / SYS_REPLY_RECV. A residual-link thread
    /// that fails the check is never re-linked (the SYS_CALL pop loop
    /// already dropped it); re-linking was the head-of-line poison.
    fn requeue_ipc_receiver(
        endpoint: &Capability,
        receiver: crate::ipc::endpoint::PoppedPeer,
    ) -> bool {
        crate::cap::space::with_endpoint_mut(endpoint, |ep| {
            let valid = scheduler::with_tcb_mut(receiver.idx, |tcb| {
                if !(tcb.generation == receiver.generation
                    && tcb.state == ThreadState::BlockedOnReceive
                    && !tcb.dying
                    && !tcb.ipc_timed_out
                    && tcb.pending_ipc.is_none()
                    && tcb.prev_blocked.is_none()
                    && tcb.next_blocked.is_none())
                {
                    return false;
                }
                let rax = if tcb.syscall_frame == 0 {
                    None
                } else {
                    Some(unsafe { (*(tcb.syscall_frame as *const SyscallFrame)).rax })
                };
                crate::sched::placement::recv_wait_frame_live(rax, SYS_RECV, SYS_REPLY_RECV)
            })
            .unwrap_or(false);
            if !valid
                || ep.recv_head() == Some(receiver.idx)
                || ep.send_head() == Some(receiver.idx)
            {
                return false;
            }
            ep.push_recv(receiver.idx);
            scheduler::with_tcb_mut(receiver.idx, |tcb| {
                tcb.generation == receiver.generation
                    && tcb.state == ThreadState::BlockedOnReceive
                    && !tcb.dying
                    && !tcb.ipc_timed_out
                    && (ep.recv_head() == Some(receiver.idx) || tcb.prev_blocked.is_some())
            })
            .unwrap_or(false)
        })
        .unwrap_or(false)
    }

    // L03-IPC (apex residual): send-queue twin of `requeue_ipc_receiver`
    // — a popped sender is requeued only while its slot still names the
    // same live send waiter (generation + `is_live_waiter`: BlockedOnSend
    // or the fault arm's parked Faulted, not dying, not timed out). A
    // turned-over or woken slot is never re-linked. The gate and the
    // gated push run under the same CAP_SPACE hold — atomic.
    fn requeue_ipc_sender(endpoint: &Capability, sender: crate::ipc::endpoint::PoppedPeer) -> bool {
        crate::cap::space::with_endpoint_mut(endpoint, |ep| {
            // L03-IPC (send-side stale-frame drop): the requeue gate is
            // extended with `queued_sender_frame_live` — a `BlockedOnSend`
            // entry whose saved frame no longer decodes a send-family
            // syscall is residual linkage and is never re-linked (the
            // same poison class the recv-side frame gate closed).
            let valid = scheduler::with_tcb_mut(sender.idx, |tcb| {
                tcb.generation == sender.generation
                    && !tcb.dying
                    && !tcb.ipc_timed_out
                    && tcb.prev_blocked.is_none()
                    && tcb.next_blocked.is_none()
                    && queued_sender_frame_live(tcb)
            })
            .unwrap_or(false);
            // L07: a dead-latched endpoint's drain already ran — a stale-pop
            // repair must never re-link a sender it will never serve.
            if ep.server_dead()
                || !valid
                || ep.send_head() == Some(sender.idx)
                || ep.recv_head() == Some(sender.idx)
            {
                return false;
            }
            ep.push_send_if_waiter(sender)
        })
        .unwrap_or(false)
    }

    /// L03-IPC (send-side stale-frame drop): wait-identity gate for a
    /// thread linked on an endpoint send queue — the symmetric twin of
    /// the recv-side `recv_wait_frame_live` composition. Runs under the
    /// caller's THREADS hold.
    ///
    /// A `BlockedOnSend` waiter parked inside SYS_SEND/SYS_CALL must
    /// still hold a saved frame decoding a send-family wait — which the
    /// ABI makes `{0, SYS_SEND, SYS_CALL}`: the SYS_SEND blocked arm
    /// pre-writes the default wake result (`rax = 0`) over the queued
    /// waiter's frame before it parks (PLAN-PHASE10 10.2), while a
    /// queued CALL client keeps `SYS_CALL`. Any other `rax` — or no
    /// frame at all — proves the wait ended on another edge (timeout
    /// purge losing the pop race, a stale wake, a same-generation
    /// re-block) and the intrusive link is residual: the pop must drop
    /// it permanently, never re-link it, never deliver it, and never
    /// reply-pair it.
    ///
    /// `Faulted` is the documented exception: the fault arm parks a
    /// queued fault-report sender as `Faulted`, which is not a syscall
    /// wait — its saved frame is pre-fault residue and not
    /// authoritative — so the frame gate is skipped for it (a parked
    /// Faulted thread cannot re-park elsewhere without running, so its
    /// link is not residual). Its delivery must still never be
    /// reply-paired — `queued_sender_is_call` below carries that half.
    ///
    /// `BlockedOnSend` has a second documented exception, the fault
    /// arm's mid-park window: `handle_user_fault`'s queued arm installs
    /// `BlockedOnSend` + the report link BEFORE `block_current(Faulted)`
    /// flips the state, so a racing pop on another CPU can observe a
    /// still-RUNNING thread (`active_on_cpu` set) whose saved frame is
    /// pre-fault residue. That entry is a live fault-report send —
    /// delivering it is correct (the payload comes from `ipc_message`,
    /// not the frame); dropping it would strand the report. Only a
    /// genuinely-blocked waiter (`active_on_cpu == None`) owes frame
    /// evidence — a blocked thread's frame can only move on without its
    /// state when the wait ended elsewhere and the link is leftover.
    fn queued_sender_frame_live(tcb: &crate::sched::tcb::Tcb) -> bool {
        match tcb.state {
            ThreadState::BlockedOnSend => {
                if tcb.active_on_cpu.is_some() {
                    return true;
                }
                let rax = if tcb.syscall_frame == 0 {
                    None
                } else {
                    Some(unsafe { (*(tcb.syscall_frame as *const SyscallFrame)).rax })
                };
                crate::sched::placement::send_wait_frame_live(rax, SYS_SEND, SYS_CALL)
            }
            ThreadState::Faulted => true,
            _ => false,
        }
    }

    /// L03-IPC (send-side stale-frame drop): the reply-pair gate. Only a
    /// genuinely-blocked `BlockedOnSend` waiter whose saved frame still
    /// decodes `SYS_CALL` may be transitioned into a reply wait:
    ///   * a `Faulted` fault-report sender can carry a stale `SYS_CALL`
    ///     frame (its last pre-fault syscall) — pairing it would destroy
    ///     the fault park and re-arm it to a server it never called;
    ///   * a running `BlockedOnSend` entry (`active_on_cpu` set) is the
    ///     same fault-arm mid-park window or a residual link — a queued
    ///     CALL client is blocked by definition, so no running thread is
    ///     ever pairable.
    /// Sites that used to test `frame.rax == SYS_CALL` alone must go
    /// through this so the state half can never be forgotten.
    fn queued_sender_is_call(tcb: &crate::sched::tcb::Tcb) -> bool {
        // IPC-LR: the explicit `ipc_call_queued` wait-kind mark (stamped
        // with the SYS_CALL push) makes a still-RUNNING caller pairable —
        // on SMP a server on another core pops it inside the window
        // between `ep.send` and the completed switch-out. Refusing it
        // classified the CALL as a plain SEND: the message was consumed
        // with no reply pin (reply lost -> full-deadline
        // SYS_ERR_IPC_TIMEOUT) or the caller was woken as a delivered SEND
        // and returned its own `rax` (SYS_CALL = 33). Unmarked running
        // waiters (fault-arm mid-park, residue) stay unpairable.
        let frame_is_call = tcb.syscall_frame != 0
            && unsafe { (*(tcb.syscall_frame as *const SyscallFrame)).rax } == SYS_CALL;
        crate::ipc::reply_wait::queued_call_pairable(
            tcb.state,
            tcb.ipc_call_queued,
            tcb.active_on_cpu.is_some(),
            frame_is_call,
        )
    }

    /// IPC-RR: the pop gate for a send-queue waiter — generation, !dying,
    /// !timed_out, send-family wait identity — AND, in the same `THREADS`
    /// hold, the delivery commit of a plain `SYS_SEND` wait
    /// (`reply_wait::send_delivery_commits`): its deadline is disarmed and
    /// `ipc_wait_committed` stamped, so a timer can no longer turn a
    /// message the receiver is consuming into a `SYS_ERR_IPC_TIMEOUT` for
    /// the sender (and a not-yet-run `arm_ipc_timeout` of a mid-park sender
    /// consumes the mark instead of arming). A claimed plain-SEND waiter is
    /// never re-linked afterwards (its bound is gone): a later refusal
    /// fails it with an error wake (`requeue_or_fail_popped_sender`).
    fn claim_popped_sender(tcb: &mut crate::sched::tcb::Tcb, generation: u64) -> bool {
        let live = tcb.generation == generation
            && !tcb.dying
            && !tcb.ipc_timed_out
            && queued_sender_frame_live(tcb);
        if live
            && crate::ipc::reply_wait::send_delivery_commits(
                tcb.state,
                tcb.ipc_send_queued,
                tcb.ipc_timed_out,
            )
        {
            tcb.ipc_deadline = 0;
            tcb.ipc_wait_committed = true;
        }
        live
    }

    /// IPC-RR: the running-waiter half of every receiver-side release /
    /// error-wake confirm (`reply_wait::queued_wait_wakeable`). Replaces the
    /// bare `active_on_cpu.is_none()` pin, which refused a popped plain
    /// SEND (or marked CALL) waiter still mid-park on its own core — it then
    /// parked with no link and no wake edge and slept past its delivery.
    fn queued_sender_wakeable(tcb: &crate::sched::tcb::Tcb) -> bool {
        crate::ipc::reply_wait::queued_wait_wakeable(
            tcb.active_on_cpu.is_some(),
            tcb.ipc_send_queued,
            tcb.ipc_call_queued,
        )
    }

    /// IPC-RR: a popped sender the receiver could not take (capability
    /// deposit refused). An unclaimed waiter (queued CALL, fault report) is
    /// re-linked exactly as before. A CLAIMED plain-SEND waiter
    /// (`ipc_send_queued`: its deadline was disarmed by
    /// `claim_popped_sender`) must not be re-linked — it would sit on the
    /// queue with no bound — so it is failed instead with the same typed
    /// error wake SYS_RECV's deposit refusal uses (`pending_send_error`).
    fn requeue_or_fail_popped_sender(
        endpoint: &Capability,
        sender: crate::ipc::endpoint::PoppedPeer,
    ) -> bool {
        let claimed = scheduler::with_tcb_mut(sender.idx, |tcb| {
            if tcb.generation == sender.generation && tcb.ipc_send_queued {
                if !tcb.ipc_timed_out {
                    tcb.pending_send_error = Some(u64::MAX);
                }
                true
            } else {
                false
            }
        })
        .unwrap_or(false);
        if !claimed {
            return requeue_ipc_sender(endpoint, sender);
        }
        scheduler::unblock_thread_at(sender.idx, Some(sender.generation), |e| {
            e.tcb.pending_send_error.is_some()
                && e.tcb.prev_blocked.is_none()
                && e.tcb.next_blocked.is_none()
                && queued_sender_wakeable(&e.tcb)
        });
        false
    }

    let ret = match syscall_num {
        SYS_SEND => {
            // RDI = endpoint CPtr
            // RSI = word0
            // RDX = label
            // R10 = number of extra words (0..7)
            // R8  = user pointer to extra words [u64; extra]
            // R9  = number of extra caps (0..3)
            // R12 = user pointer to cap CPtrs [u64; extra_caps]
            let endpoint_cap =
                match lookup_typed_cptr(frame.rdi, CapType::Endpoint, CapRights::WRITE) {
                    Ok(cap) => cap,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_SEND: {}", err);
                        return u64::MAX;
                    }
                };

            #[cfg(feature = "r01b-runtime-ipc")]
            r01b3_trace::event("SEND_ENTER", &endpoint_cap, None, None);

            #[cfg(feature = "r01b-runtime-ipc")]
            if frame.rdx == crate::cap::ipc_test::ARM_LABEL {
                if frame.r10 != 0 || frame.r8 != 0 || frame.r9 != 0 || frame.r12 != 0 {
                    crate::serial_println!(
                        "[R01B3] fault arm rejected: control message must not carry payload"
                    );
                    return u64::MAX;
                }
                // Fail-closed (Lane-12): the fault point is a scalar operand —
                // `rsi as u8` would map e.g. 0x101 onto valid point 1 and arm
                // a fault the caller never asked for. Reject, don't truncate.
                let Some(point) = narrow_arg::<u8>(frame.rsi) else {
                    crate::serial_println!("[R01B3] fault arm rejected: point out of u8 range");
                    return u64::MAX;
                };
                return match crate::cap::ipc_test::arm(point) {
                    Ok(()) => 0,
                    Err(err) => {
                        crate::serial_println!("[R01B3] fault arm rejected: {}", err);
                        u64::MAX
                    }
                };
            }

            let sender_idx = match scheduler::current_thread_idx() {
                Some(idx) => idx,
                None => {
                    crate::serial_println!("[SYSCALL] SYS_SEND: no current thread");
                    return u64::MAX;
                }
            };
            let Some(sender_tid) = thread_tid(sender_idx) else {
                return u64::MAX;
            };

            #[cfg(feature = "r01b-runtime-ipc")]
            r01b3_trace::event("SEND_RESOLVE", &endpoint_cap, Some(sender_idx), None);

            // L15 (sec-syscall-ipc): `frame.<reg> as <type>` is banned at the
            // syscall boundary — every register narrowing goes through a
            // checked conversion. usize is 64-bit on x86_64 so this cannot
            // fail here, but the fail-closed form keeps the rule uniform.
            let extra_words = match usize::try_from(frame.r10) {
                Ok(v) => v,
                Err(_) => {
                    crate::serial_println!("[SYSCALL] SYS_SEND: extra_words out of usize range");
                    return u64::MAX;
                }
            };
            if extra_words > 7 {
                crate::serial_println!("[SYSCALL] SYS_SEND: extra_words must be <= 7");
                return u64::MAX;
            }

            let mut msg = MessageRegisters::one_word(frame.rdx, frame.rsi);
            if extra_words > 0 {
                if frame.r8 == 0 {
                    crate::serial_println!("[SYSCALL] SYS_SEND: extra words pointer is null");
                    return u64::MAX;
                }
                let dst_words = &mut msg.words[1..(1 + extra_words)];
                let dst_bytes = unsafe {
                    core::slice::from_raw_parts_mut(
                        dst_words.as_mut_ptr().cast::<u8>(),
                        core::mem::size_of::<u64>() * extra_words,
                    )
                };
                if let Err(err) = crate::mm::usercopy::copy_from_user(frame.r8, dst_bytes) {
                    crate::serial_println!("[SYSCALL] SYS_SEND: {}", err);
                    return u64::MAX;
                }
                msg.info.length = 1 + extra_words;
            }

            // Capability transfer
            let extra_caps = match usize::try_from(frame.r9) {
                Ok(v) => v,
                Err(_) => {
                    crate::serial_println!("[SYSCALL] SYS_SEND: extra_caps out of usize range");
                    return u64::MAX;
                }
            };
            if extra_caps > 0 {
                let root = match current_cspace_root() {
                    Ok(cap) => cap,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_SEND: {}", err);
                        return u64::MAX;
                    }
                };
                match resolve_send_caps(&root, extra_caps, frame.r12) {
                    Ok(caps) => {
                        msg.cap_transfer = caps;
                        msg.info.extra_caps = extra_caps;
                    }
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_SEND: {}", err);
                        return u64::MAX;
                    }
                }
            }

            // L03-IPC (stale-frame drop): bounded stale-pop retry. A popped
            // receiver that fails revalidation — generation/state, or the
            // wait-identity frame check (SYS_RECV / SYS_REPLY_RECV only) —
            // is already unlinked; drop it and retry against the next
            // waiter instead of failing the send on a dead slot. Each drop
            // permanently unlinks one entry, so MAX_THREADS bounds the loop.
            let mut stale_pops = 0usize;
            loop {
                let (result, delivered) =
                    match crate::cap::space::with_endpoint_mut(&endpoint_cap, |ep| {
                        let result = ep.send(sender_idx, msg.clone(), endpoint_cap.badge);
                        if matches!(result, SendResult::Blocked) {
                            // IPC-RR: mark the queued wait as a plain SEND in
                            // the SAME CAP_SPACE hold as the push (twin of the
                            // SYS_CALL `ipc_call_queued` mark) — every pop
                            // takes CAP_SPACE, so no receiver can see this
                            // waiter without it. `ep.send` ran
                            // `begin_ipc_wait`, so a fault-report park never
                            // carries it.
                            scheduler::with_tcb_mut(sender_idx, |tcb| {
                                tcb.ipc_send_queued = true;
                            });
                        }
                        let delivered = ep.take_last_delivered();
                        (result, delivered)
                    }) {
                        Some(pair) => pair,
                        None => {
                            crate::serial_println!(
                                "[SYSCALL] SYS_SEND: invalid endpoint object {}",
                                endpoint_cap.object_ref
                            );
                            return u64::MAX;
                        }
                    };

                match result {
                    SendResult::Delivered {
                        receiver_idx,
                        delivered_msg,
                    } => {
                        let Some(receiver) = delivered else {
                            crate::serial_println!("[SYSCALL] SYS_SEND: lost popped peer");
                            return u64::MAX;
                        };
                        if receiver.idx != receiver_idx {
                            crate::serial_println!(
                                "[SYSCALL] SYS_SEND: popped peer index mismatch"
                            );
                            return u64::MAX;
                        }
                        #[cfg(feature = "r01b-runtime-ipc")]
                        r01b3_trace::event(
                            "ENDPOINT_MATCH",
                            &endpoint_cap,
                            Some(sender_idx),
                            Some(receiver.idx),
                        );
                        #[cfg(feature = "r01b-runtime-ipc")]
                        r01b3_trace::event(
                            "TRANSFER_PREPARE",
                            &endpoint_cap,
                            Some(sender_idx),
                            Some(receiver.idx),
                        );

                        // T4c.1 + wait-identity: revalidate the popped receiver
                        // before any deposit or state write — generation, live
                        // receive-wait state, no committed delivery, and a saved
                        // frame still decoding the receive that queued it. A
                        // residual-link entry is dropped (already unlinked) and
                        // the send retries; the waiter's real wait completes on
                        // its own edge.
                        let revalidated = scheduler::with_tcb_mut(receiver.idx, |tcb| {
                            if tcb.generation != receiver.generation
                                || tcb.dying
                                || tcb.ipc_timed_out
                                || tcb.state != ThreadState::BlockedOnReceive
                                || tcb.pending_ipc.is_some()
                            {
                                return false;
                            }
                            let rax = if tcb.syscall_frame == 0 {
                                None
                            } else {
                                Some(unsafe { (*(tcb.syscall_frame as *const SyscallFrame)).rax })
                            };
                            crate::sched::placement::recv_wait_frame_live(
                                rax,
                                SYS_RECV,
                                SYS_REPLY_RECV,
                            )
                        })
                        .unwrap_or(false);
                        if !revalidated {
                            stale_pops += 1;
                            // L15-IPC (wake-free stale-pop repair): relink a
                            // still-live same-generation wait the gate refused
                            // only for residue/mid-transition; dead verdicts
                            // (gen/state/dying) still take the drop.
                            let _ = requeue_ipc_receiver(&endpoint_cap, receiver);
                            crate::serial_println!(
                                "[SYSCALL] SYS_SEND: dropped stale receiver slot {} (pop #{})",
                                receiver.idx,
                                stale_pops
                            );
                            if stale_pops > scheduler::MAX_THREADS {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_SEND: stale-pop retry bound exceeded"
                                );
                                return u64::MAX;
                            }
                            continue;
                        }

                        #[cfg(feature = "r01b-runtime-ipc")]
                        r01b3_trace::event(
                            "TRANSFER_COMMIT",
                            &endpoint_cap,
                            Some(sender_idx),
                            Some(receiver.idx),
                        );
                        #[cfg(feature = "r01b-runtime-ipc")]
                        r01b3_trace::event(
                            "PENDING_BEFORE_SET",
                            &endpoint_cap,
                            Some(sender_idx),
                            Some(receiver.idx),
                        );
                        // IPC-CC: the caps are deposited inside the store's
                        // commit (`deposit_received_caps_at_commit`): a
                        // receiver whose wait ended between the pop gate and
                        // this store gets NO caps (prepared children revoked
                        // in the same CAP_SPACE hold) before the retry picks
                        // the next waiter — no orphan slots, no double
                        // charge. Lock order: ipc/reply_wait.rs.
                        let deposit = deposit_received_caps_at_commit(
                            receiver.idx,
                            &delivered_msg,
                            |cap_slots, cap_count| {
                                let cap_slots = *cap_slots;
                                let stored = scheduler::with_tcb_mut(receiver.idx, |tcb| {
                                    // L15-IPC: `ipc_timed_out` joins the gate -- the flag
                                    // can land between the pop-side liveness check and
                                    // this store (timeout purge runs on another lock
                                    // set). Committing `pending_ipc` to a waiter whose
                                    // resume will take the timeout early-return would
                                    // leave an unconsumed receipt that reads the slot
                                    // STALE at every later pop -- the wedge class.
                                    if tcb.generation != receiver.generation
                                        || tcb.state != ThreadState::BlockedOnReceive
                                        || tcb.dying
                                        || tcb.ipc_timed_out
                                        || tcb.pending_ipc.is_some()
                                    {
                                        return false;
                                    }
                                    tcb.set_pending_ipc(PendingIpc {
                                        sender_idx,
                                        sender_tid,
                                        message: delivered_msg.clone(),
                                        cap_slots,
                                        cap_count,
                                    });
                                    true
                                });
                                (stored == Some(true), stored)
                            },
                        );
                        let stored = match deposit {
                            Ok(stored) => stored,
                            Err(err) => {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_SEND: capability transfer rejected: {}",
                                    err
                                );
                                if !requeue_ipc_receiver(&endpoint_cap, receiver) {
                                    crate::serial_println!(
                                        "[SYSCALL] SYS_SEND: failed to requeue receiver"
                                    );
                                }
                                return u64::MAX;
                            }
                        };
                        if stored != Some(true) {
                            stale_pops += 1;
                            crate::serial_println!(
                                "[SYSCALL] SYS_SEND: receiver {} changed before pending store, dropping (pop #{})",
                                receiver.idx,
                                stale_pops
                            );
                            if stale_pops > scheduler::MAX_THREADS {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_SEND: stale-pop retry bound exceeded"
                                );
                                return u64::MAX;
                            }
                            continue;
                        }
                        #[cfg(feature = "r01b-runtime-ipc")]
                        r01b3_trace::event(
                            "PENDING_AFTER_SET",
                            &endpoint_cap,
                            Some(sender_idx),
                            Some(receiver.idx),
                        );
                        #[cfg(feature = "r01b-runtime-ipc")]
                        r01b3_trace::event(
                            "RECEIVER_BEFORE_WAKE",
                            &endpoint_cap,
                            Some(sender_idx),
                            Some(receiver.idx),
                        );
                        // L03-IPC (dequeue→wake sweep): the wake rides on the
                        // pop receipt's generation; `pending_ipc` (installed
                        // under the same gate just above) is the wait-instance
                        // pin — a same-generation slot that consumed the
                        // delivery and re-blocked is never spuriously resumed.
                        scheduler::unblock_thread_at(
                            receiver.idx,
                            Some(receiver.generation),
                            |e| {
                                e.tcb.state == ThreadState::BlockedOnReceive
                                    && e.tcb.pending_ipc.is_some()
                            },
                        );
                        #[cfg(feature = "r01b-runtime-ipc")]
                        r01b3_trace::event(
                            "RECEIVER_AFTER_WAKE",
                            &endpoint_cap,
                            Some(sender_idx),
                            Some(receiver.idx),
                        );
                        break 0;
                    }
                    SendResult::Blocked => {
                        // PLAN-PHASE10 10.2 (review-by-boot, the 9.2 #3 class):
                        // pre-write the default wake result (0 = delivered); a
                        // later reply delivery to this queued sender (the arch
                        // chained arm makes it reply-blocked) overwrites the
                        // frame with the reply result — the wake must return
                        // what the frame carries, never discard it.
                        unsafe { core::ptr::write_volatile(&mut frame.rax, 0) };
                        if !arm_ipc_timeout_from_frame(frame) {
                            return SYS_ERR_TIMER_EXHAUSTED;
                        }
                        scheduler::block_current(ThreadState::BlockedOnSend);
                        if ipc_timed_out() {
                            return SYS_ERR_IPC_TIMEOUT;
                        }
                        let resumed_idx = match scheduler::current_thread_idx() {
                            Some(idx) => idx,
                            None => return u64::MAX,
                        };
                        break match scheduler::with_tcb_mut(resumed_idx, |tcb| {
                            tcb.pending_send_error.take()
                        })
                        .flatten()
                        {
                            Some(err) => err,
                            None => unsafe { core::ptr::read_volatile(&frame.rax) },
                        };
                    }
                    // L07: a send to a dead-latched endpoint fails fast with
                    // the typed error instead of queueing a dead letter.
                    SendResult::PeerDead => break SYS_ERR_IPC_PEER_DEAD,
                }
            }
        }
        SYS_RECV => {
            // RDI = endpoint CPtr, RSI = optional out buffer, RDX = receive window
            let endpoint_cap =
                match lookup_typed_cptr(frame.rdi, CapType::Endpoint, CapRights::READ) {
                    Ok(cap) => cap,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_RECV: {}", err);
                        return u64::MAX;
                    }
                };
            #[cfg(feature = "r01b-runtime-ipc")]
            r01b3_trace::event("RECV_ENTER", &endpoint_cap, None, None);
            let out_ptr = frame.r14;
            let recv_window = frame.rdx;

            if let Err(err) = crate::mm::usercopy::validate_optional_user_output(
                out_ptr,
                core::mem::size_of::<RecvOutput>(),
            ) {
                crate::serial_println!("[SYSCALL] SYS_RECV: {}", err);
                return u64::MAX;
            }
            #[cfg(feature = "r01b-runtime-ipc")]
            r01b3_trace::event("RECV_VALIDATE_OUTPUT", &endpoint_cap, None, None);

            if recv_window != 0 {
                if recv_window % crate::mm::address::PAGE_SIZE != 0
                    || recv_window >= 0x8000_0000_0000
                {
                    crate::serial_println!(
                        "[SYSCALL] SYS_RECV: invalid receive window {:#x}",
                        recv_window
                    );
                    return u64::MAX;
                }
            }

            let receiver_idx = match scheduler::current_thread_idx() {
                Some(idx) => idx,
                None => {
                    crate::serial_println!("[SYSCALL] SYS_RECV: no current thread");
                    return u64::MAX;
                }
            };

            // Lane-10 audit: `recv_window` is validated above (fail-closed ABI
            // contract) but intentionally not staged — no zero-copy deposit
            // consumer exists; all delivery goes through the R14 out_ptr
            // copyout below or register return. The dead `ipc_receive_window`
            // TCB field was removed (write-only since introduction e34950b).

            // L03-IPC (send-side stale-frame drop): bounded stale-pop
            // retry — symmetric with the SYS_SEND/SYS_CALL receive-side
            // loops. `pop_send` (inside `ep.receive`) evaluates liveness at
            // unlink time and cannot see wait-identity: a same-generation
            // thread whose send wait ended on another edge (timeout purge
            // losing the pop race, a stale wake, a re-block into a
            // different wait) while its intrusive link was left behind
            // still passes every slot gate. A `BlockedOnSend` waiter must
            // therefore also hold a saved frame decoding a send-family
            // syscall — anything else is residual linkage: DROP it (the
            // pop already unlinked it, never re-link) and retry the next
            // queued sender instead of failing the receive on a dead slot.
            // Each drop permanently unlinks one entry, so MAX_THREADS
            // bounds the loop. `Faulted` (the fault-report park) stays
            // exempt — its saved frame is pre-fault residue, not wait
            // identity.
            let mut stale_pops = 0usize;
            let (result, sender) = loop {
                let pair = match crate::cap::space::with_endpoint_mut(&endpoint_cap, |ep| {
                    let result = ep.receive(receiver_idx);
                    let sender = ep.take_last_received();
                    (result, sender)
                }) {
                    Some(pair) => pair,
                    None => {
                        crate::serial_println!(
                            "[SYSCALL] SYS_RECV: invalid endpoint object {}",
                            endpoint_cap.object_ref
                        );
                        return u64::MAX;
                    }
                };

                let stale = match &pair.0 {
                    ReceiveResult::Received { sender_idx, .. } => {
                        match pair.1 {
                            Some(peer) if peer.idx == *sender_idx => {
                                // T4c.4 + wait-identity: generation, !dying,
                                // a send-queue wait-state, AND (for
                                // BlockedOnSend) a frame still decoding the
                                // send-family syscall that queued it.
                                // IPC-RR: gate + plain-SEND delivery commit
                                // in one hold.
                                !scheduler::with_tcb_mut(*sender_idx, |tcb| {
                                    claim_popped_sender(tcb, peer.generation)
                                })
                                .unwrap_or(false)
                            }
                            _ => {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_RECV: lost or mismatched popped sender"
                                );
                                return u64::MAX;
                            }
                        }
                    }
                    _ => false,
                };
                if !stale {
                    break pair;
                }
                stale_pops += 1;
                crate::serial_println!(
                    "[SYSCALL] SYS_RECV: dropped stale sender slot (pop #{})",
                    stale_pops
                );
                if stale_pops > scheduler::MAX_THREADS {
                    crate::serial_println!("[SYSCALL] SYS_RECV: stale-pop retry bound exceeded");
                    return u64::MAX;
                }
            };

            match result {
                ReceiveResult::Received {
                    sender_idx,
                    message,
                } => {
                    let Some(sender) = sender else {
                        crate::serial_println!("[SYSCALL] SYS_RECV: lost popped sender");
                        return u64::MAX;
                    };
                    if sender.idx != sender_idx {
                        crate::serial_println!("[SYSCALL] SYS_RECV: popped sender index mismatch");
                        return u64::MAX;
                    }

                    // T4c.4: revalidate the popped sender before any deposit or
                    // state write. Lane-03: a fault-report send parks the
                    // sender as Faulted (handle_user_fault's queued arm), so
                    // Faulted is also a legitimate queued-sender state — the
                    // generation match still proves the slot was not reused.
                    // unblock_thread below is a no-op on Faulted, so the
                    // sender stays parked for the fault supervisor.
                    // L03-IPC: the pop-loop gate covered wait-identity at
                    // pop time; this repeats it under a fresh hold so a
                    // mid-window frame shift (same-generation stale wake +
                    // re-block) is still refused — never delivered.
                    let revalidated = scheduler::with_tcb_mut(sender_idx, |tcb| {
                        tcb.generation == sender.generation
                            && !tcb.dying
                            && !tcb.ipc_timed_out
                            && queued_sender_frame_live(tcb)
                    })
                    .unwrap_or(false);
                    if !revalidated {
                        crate::serial_println!(
                            "[SYSCALL] SYS_RECV: sender slot {} reused before delivery",
                            sender_idx
                        );
                        return u64::MAX;
                    }

                    let (cap_slots, cap_count) =
                        match try_deposit_received_caps(sender_idx, receiver_idx, &message) {
                            Ok(result) => result,
                            Err(err) => {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_RECV: capability transfer rejected: {}",
                                    err
                                );
                                // L03-IPC (dequeue→wake sweep): post the
                                // error only while the slot still names the
                                // popped sender; the wake rides on the
                                // receipt's generation with the posted error
                                // as the wait-instance pin.
                                scheduler::with_tcb_mut(sender_idx, |tcb| {
                                    if tcb.generation == sender.generation && !tcb.ipc_timed_out {
                                        tcb.pending_send_error = Some(u64::MAX)
                                    }
                                });
                                scheduler::unblock_thread_at(
                                    sender_idx,
                                    Some(sender.generation),
                                    |e| {
                                        e.tcb.pending_send_error.is_some()
                                            && queued_sender_wakeable(&e.tcb)
                                    },
                                );
                                #[cfg(feature = "r01b-runtime-ipc")]
                                r01b3_trace::event(
                                    "SEND_ERROR_WAKE",
                                    &endpoint_cap,
                                    Some(sender_idx),
                                    Some(receiver_idx),
                                );
                                return u64::MAX;
                            }
                        };
                    // L03-IPC (send-side stale-frame drop): reply-pair
                    // only a BlockedOnSend waiter whose frame still
                    // decodes SYS_CALL — a Faulted fault-report sender can
                    // carry a stale SYS_CALL frame and must never be
                    // re-paired to a server it never called.
                    // L03-IPC + SEC-15 (union): the reply-wait conversion
                    // re-proves the popped sender is the same LIVE send
                    // waiter — generation, not timed out, and
                    // `queued_sender_is_call` (BlockedOnSend + mid-park +
                    // a saved frame still decoding SYS_CALL).
                    let is_syscall = scheduler::with_tcb_mut(sender_idx, |tcb| {
                        tcb.generation == sender.generation
                            && !tcb.ipc_timed_out
                            && queued_sender_is_call(tcb)
                    })
                    .unwrap_or(false);

                    if is_syscall {
                        // SEC-15: pair the CALLER side first under its own
                        // lock; pin the receiver only once the caller-side
                        // reply authority provably exists — an unpaired
                        // server-side pin is a dead pairing the next
                        // SYS_REPLY_RECV takes and fails.
                        let paired = scheduler::with_tcb_mut(sender_idx, |tcb| {
                            if tcb.generation == sender.generation
                                && tcb.state == ThreadState::BlockedOnSend
                                && !tcb.ipc_timed_out
                            {
                                crate::ipc::reply_wait::begin(
                                    &mut tcb.state,
                                    &mut tcb.reply_server,
                                    receiver_idx,
                                );
                                true
                            } else {
                                false
                            }
                        })
                        .unwrap_or(false);
                        if paired {
                            scheduler::with_tcb_mut(receiver_idx, |tcb| {
                                tcb.reply_thread = Some(sender_idx)
                            });
                            // C2-D3 (feature `pi-inheritance`): the caller now
                            // reply-waits on the receiver — publish the donation.
                            #[cfg(feature = "pi-inheritance")]
                            scheduler::pi_note_reply_wait(sender_idx, receiver_idx);
                        } else {
                            // The send wait ended between the frame read and
                            // the pairing write — release whatever it is now
                            // (links pin refuses a same-generation re-block).
                            scheduler::unblock_thread_at(
                                sender_idx,
                                Some(sender.generation),
                                |e| {
                                    e.tcb.prev_blocked.is_none()
                                        && e.tcb.next_blocked.is_none()
                                        && queued_sender_wakeable(&e.tcb)
                                },
                            );
                        }
                    } else {
                        // L03-IPC (dequeue→wake sweep): receipt-pinned wake;
                        // the links pin refuses a same-generation thread that
                        // re-blocked into a fresh queued wait after the pop,
                        // and active_on_cpu refuses the fault arm's mid-park
                        // running thread (delivered, never woken early).
                        scheduler::unblock_thread_at(sender_idx, Some(sender.generation), |e| {
                            e.tcb.prev_blocked.is_none()
                                && e.tcb.next_blocked.is_none()
                                && queued_sender_wakeable(&e.tcb)
                        });
                    }

                    let Some(sender_tid) = thread_tid(sender_idx) else {
                        crate::serial_println!(
                            "[SYSCALL] SYS_RECV: sender TCB {} not found",
                            sender_idx
                        );
                        return u64::MAX;
                    };
                    // C3 (PLAN-PHASE7 7.4) copyout-after-commit contract:
                    // the message (and any deposited caps) already
                    // committed — the caps REMAIN in the receiver's
                    // CSpace; the message is lost; the receiver gets the
                    // typed error instead of a silent drop.
                    if let Err(err) =
                        write_recv_output(out_ptr, sender_tid, &message, &cap_slots, cap_count)
                    {
                        crate::serial_println!(
                            "[SYSCALL] SYS_RECV: copyout failed after commit: {}",
                            err
                        );
                        return SYS_ERR_IPC_COPYOUT;
                    }
                    message.words[0]
                }
                ReceiveResult::Blocked => {
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event("RECV_ENQUEUE", &endpoint_cap, None, Some(receiver_idx));
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event("RECV_BLOCK", &endpoint_cap, None, Some(receiver_idx));
                    if !arm_ipc_timeout_from_frame(frame) {
                        return SYS_ERR_TIMER_EXHAUSTED;
                    }
                    scheduler::block_current(ThreadState::BlockedOnReceive);
                    if ipc_timed_out() {
                        return SYS_ERR_IPC_TIMEOUT;
                    }
                    let resumed_idx = match scheduler::current_thread_idx() {
                        Some(idx) => idx,
                        None => {
                            crate::serial_println!(
                                "[SYSCALL] SYS_RECV: resumed without current thread"
                            );
                            return u64::MAX;
                        }
                    };

                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event("RECV_RESUME", &endpoint_cap, None, Some(resumed_idx));
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event(
                        "PENDING_BEFORE_TAKE",
                        &endpoint_cap,
                        None,
                        Some(resumed_idx),
                    );

                    let pending =
                        scheduler::with_tcb_mut(resumed_idx, |tcb| tcb.take_pending_ipc())
                            .and_then(|v| v);
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event(
                        "PENDING_AFTER_TAKE",
                        &endpoint_cap,
                        None,
                        Some(resumed_idx),
                    );
                    let Some(pending) = pending else {
                        // Woken up without pending IPC. Might be fastpath direct copy
                        // or other valid wake up. Preserve the frame.
                        return unsafe { core::ptr::read_volatile(&frame.rax) };
                    };

                    // The producer completed delivery; the sender may already be in another wait.
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event(
                        "COPYOUT_BEGIN",
                        &endpoint_cap,
                        Some(pending.sender_idx),
                        Some(resumed_idx),
                    );
                    // C3 (PLAN-PHASE7 7.4): typed copyout-after-commit
                    // error (contract documented in shared/src/syscall_abi.rs).
                    if let Err(err) = write_recv_output(
                        out_ptr,
                        pending.sender_tid,
                        &pending.message,
                        &pending.cap_slots,
                        pending.cap_count,
                    ) {
                        crate::serial_println!(
                            "[SYSCALL] SYS_RECV: copyout failed after commit: {}",
                            err
                        );
                        return SYS_ERR_IPC_COPYOUT;
                    }
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event(
                        "COPYOUT_END",
                        &endpoint_cap,
                        Some(pending.sender_idx),
                        Some(resumed_idx),
                    );
                    pending.message.words[0]
                }
            }
        }
        SYS_RETYPE => {
            // RDI = source Untyped CPtr
            // RSI = destination slot CPtr (root CNode slot index for now)
            // RDX = object type (CapType discriminant)
            // R10 = object size bits
            // R8  = count
            let source = match lookup_typed_cptr(frame.rdi, CapType::Untyped, CapRights::WRITE) {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_RETYPE: {}", err);
                    return u64::MAX;
                }
            };

            let Some(object_type) = parse_cap_type(frame.rdx) else {
                crate::serial_println!("[SYSCALL] SYS_RETYPE: invalid object type {}", frame.rdx);
                return u64::MAX;
            };

            // Checked narrowing (L15): no `as` on a raw frame register.
            // validate_retype_request bounds the count per object type, but
            // the conversion itself must not silently truncate.
            let count = match usize::try_from(frame.r8) {
                Ok(v) => v,
                Err(_) => {
                    crate::serial_println!("[SYSCALL] SYS_RETYPE: count out of usize range");
                    return u64::MAX;
                }
            };
            if count == 0 {
                crate::serial_println!("[SYSCALL] SYS_RETYPE: count must be > 0");
                return u64::MAX;
            }

            // Reject rather than silently truncate an out-of-`u8` size_bits —
            // `as u8` would map e.g. 0x10C to 12 and mint a different object
            // size than the caller requested.
            let object_size_bits = match u8::try_from(frame.r10) {
                Ok(v) => v,
                Err(_) => {
                    crate::serial_println!("[SYSCALL] SYS_RETYPE: size_bits out of range");
                    return u64::MAX;
                }
            };

            let root = match current_cspace_root() {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_RETYPE: {}", err);
                    return u64::MAX;
                }
            };

            match crate::cap::space::retype_into_slot(
                &root,
                &source,
                frame.rsi,
                object_type,
                object_size_bits,
                count,
            ) {
                Ok(_cap) => 0,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_RETYPE: {}", err);
                    u64::MAX
                }
            }
        }
        SYS_CNODE_COPY => {
            // RDI = source cap CPtr
            // RSI = destination CNode CPtr
            // RDX = destination slot index
            let dest_slot = match usize::try_from(frame.rdx) {
                Ok(slot) => slot,
                Err(_) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_COPY: invalid destination slot");
                    return u64::MAX;
                }
            };

            let root = match current_cspace_root() {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_COPY: {}", err);
                    return u64::MAX;
                }
            };

            match crate::cap::space::copy_cap_to_cnode_slot(&root, frame.rdi, frame.rsi, dest_slot)
            {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_COPY: {}", err);
                    u64::MAX
                }
            }
        }
        SYS_FRAME_MAP => {
            // RDI = frame CPtr
            // RSI = user virtual address (page-aligned)
            // RDX = map flags (WRITE/EXEC)
            let frame_cap = match lookup_typed_cptr(frame.rdi, CapType::Frame, CapRights::READ) {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_FRAME_MAP: {}", err);
                    return u64::MAX;
                }
            };

            let user_vaddr = match validate_user_page_vaddr(frame.rsi) {
                Ok(vaddr) => vaddr,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_FRAME_MAP: {}", err);
                    return u64::MAX;
                }
            };

            let page_flags = match decode_frame_page_flags(&frame_cap, frame.rdx) {
                Ok(flags) => flags,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_FRAME_MAP: {}", err);
                    return u64::MAX;
                }
            };

            let vspace_root = match current_vspace_root() {
                Ok(vspace) => vspace,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_FRAME_MAP: {}", err);
                    return u64::MAX;
                }
            };
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_FRAME_MAP: {}", err);
                    return u64::MAX;
                }
            };

            let mapped = crate::cap::space::with_frame_mut(&frame_cap, |frame_obj| {
                if frame_obj.size_bits() != FRAME_OBJECT_SIZE_BITS_4K {
                    return Err("unsupported frame object size");
                }
                if frame_obj.owner_cspace_root() != caller_root
                    && !frame_cap.has_right(CapRights::REVOKE)
                {
                    return Err("frame mapping across CSpace roots requires REVOKE share right");
                }
                if frame_obj
                    .mappings()
                    .iter()
                    .flatten()
                    .any(|m| m.vspace_root == vspace_root && m.user_vaddr == user_vaddr.as_u64())
                {
                    return Err("frame already mapped at target virtual address");
                }
                // SEC-15: a PTE the mappings table cannot record would be
                // invisible to SYS_FRAME_UNMAP and the reclaim sweeps — a
                // stale translation outliving the frame's own reclamation.
                // Reject while full; the check is atomic against other
                // mapping mutations under this CAP_SPACE hold.
                if frame_obj.mappings_table_full() {
                    return Err("frame mapping table full");
                }

                // L13-2: no walk pin needed - `vspace_root` is the running
                // caller's own address space: its per-CPU affinity bit and
                // live thread reference refuse every destroy/orphan-sweep
                // for the whole syscall.
                let mut vmm = PageTableManager::new_for_process(vspace_root);
                if vmm.translate(user_vaddr).is_some() {
                    return Err("virtual address already mapped");
                }

                match vmm.map_page(user_vaddr, frame_obj.phys_base(), page_flags) {
                    Ok(()) => {}
                    Err(crate::mm::vmm::MapError::Refused(_)) => {
                        return Err("page table allocation failed")
                    }
                    Err(crate::mm::vmm::MapError::ShootdownFailed(err)) => {
                        // The leaf was rolled back inside map_page; the
                        // frame stays cap-owned, so R0.1D's retain rule
                        // needs nothing more here — the syscall just
                        // refuses.
                        crate::serial_println!(
                            "[SYSCALL] SYS_FRAME_MAP: TLB shootdown failed ({:?}); mapping rolled back",
                            err
                        );
                        return Err("TLB shootdown failed; mapping rolled back");
                    }
                }
                if !frame_obj.add_mapping(vspace_root, user_vaddr.as_u64(), frame.rdx, caller_root)
                {
                    // Unreachable (capacity proven above under the same
                    // hold) — but never leave an untracked PTE behind.
                    let _ = vmm.unmap_page(user_vaddr);
                    return Err("frame mapping table full");
                }
                Ok(())
            });

            match mapped {
                Some(Ok(())) => 0,
                Some(Err(err)) => {
                    crate::serial_println!("[SYSCALL] SYS_FRAME_MAP: {}", err);
                    u64::MAX
                }
                None => {
                    crate::serial_println!("[SYSCALL] SYS_FRAME_MAP: invalid frame object");
                    u64::MAX
                }
            }
        }
        SYS_FRAME_UNMAP => {
            // RDI = frame CPtr
            let frame_cap = match lookup_typed_cptr(frame.rdi, CapType::Frame, CapRights::WRITE) {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_FRAME_UNMAP: {}", err);
                    return u64::MAX;
                }
            };

            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_FRAME_UNMAP: {}", err);
                    return u64::MAX;
                }
            };

            let unmapped = crate::cap::space::with_frame_mut(&frame_cap, |frame_obj| {
                if frame_obj.size_bits() != FRAME_OBJECT_SIZE_BITS_4K {
                    return Err("unsupported frame object size");
                }
                let owner_root = frame_obj.owner_cspace_root();

                // Snapshot the mappings table first — the walk below mutates
                // `frame_obj` (remove_mapping_exact), so it cannot iterate the
                // live array. Copying the whole fixed-size table instead of
                // collecting into a separate `[None; N]` buffer keeps this
                // correct for any MAX_MAPPINGS without an overflow-capable
                // index.
                let snapshot = *frame_obj.mappings();
                let mut sel_count = 0usize;
                for opt_m in snapshot.iter().copied() {
                    if let Some(m) = opt_m {
                        if caller_root == owner_root
                            || (frame_cap.has_right(CapRights::REVOKE)
                                && m.mapper_cspace_root == caller_root)
                        {
                            sel_count += 1;
                        }
                    }
                }

                if sel_count == 0 {
                    return Err("frame is not mapped");
                }

                let mut first_unmapped_vaddr = None;
                for mapping in snapshot.iter().copied().flatten() {
                    if !(caller_root == owner_root
                        || (frame_cap.has_right(CapRights::REVOKE)
                            && mapping.mapper_cspace_root == caller_root))
                    {
                        continue;
                    }
                    // SEC-15 (C2-N1 residual): a record naming an
                    // UNREGISTERED VSpace is stale bookkeeping —
                    // `destroy_vspace` may already have freed those page
                    // tables, so `new_for_process` would walk reclaimed
                    // frames. Drop the record; teardown's own sweep
                    // (`drop_dead_vspace_records`) tolerates the record
                    // already being gone.
                    if !crate::mm::vmm::vspace_is_registered(mapping.vspace_root) {
                        frame_obj.remove_mapping_exact(mapping);
                        continue;
                    }
                    let mapped_virt = VirtAddr::new(mapping.user_vaddr);
                    // L13-2: pin the target VSpace for the unmap walk -
                    // `mapping.vspace_root` may name a foreign (cross-CSpace
                    // shared) VSpace, so nothing here otherwise stops an
                    // owner-death sweep from freeing its PML4 between the
                    // liveness check and `unmap_page`'s page-table walk.
                    // A refused pin means the VSpace is already dead or
                    // tearing down: its PTEs belong to the destroyer now,
                    // so only the stale mapping bookkeeping is dropped.
                    if !crate::mm::vmm::pin_vspace_walk(mapping.vspace_root) {
                        if !frame_obj.remove_mapping_exact(mapping) {
                            return Err("frame mapping metadata missing");
                        }
                        if first_unmapped_vaddr.is_none() {
                            first_unmapped_vaddr = Some(mapping.user_vaddr);
                        }
                        continue;
                    }
                    let mut vmm = PageTableManager::new_for_process(mapping.vspace_root);
                    // SEC-15 (C2-N2 residual): translate before unmap — a
                    // stale record may name a live VSpace whose PML4 phys
                    // was recycled; only a PTE that still maps THIS frame's
                    // page is ours to clear. Anything else is bookkeeping
                    // lying about reality: drop the record without touching
                    // the tables. The walk pin MUST be released before
                    // continuing — a `continue` past it would leak the
                    // observer count and pin the VSpace against destroy.
                    match vmm.translate(mapped_virt) {
                        Some(p) if p == frame_obj.phys_base() => {}
                        _ => {
                            crate::mm::vmm::unpin_vspace_walk(mapping.vspace_root);
                            frame_obj.remove_mapping_exact(mapping);
                            continue;
                        }
                    }
                    let unmapped_phys = match vmm.unmap_page(mapped_virt) {
                        Ok(phys) => phys,
                        Err(crate::mm::vmm::UnmapError::NotMapped) => {
                            crate::mm::vmm::unpin_vspace_walk(mapping.vspace_root);
                            return Err("frame mapping missing in page tables");
                        }
                        Err(crate::mm::vmm::UnmapError::ShootdownFailed(err)) => {
                            crate::mm::vmm::unpin_vspace_walk(mapping.vspace_root);
                            crate::serial_println!(
                                "[SYSCALL] SYS_FRAME_UNMAP: TLB shootdown failed ({:?}); frame not reclaimed",
                                err
                            );
                            return Err("TLB shootdown failed; frame not reclaimed");
                        }
                    };
                    crate::mm::vmm::unpin_vspace_walk(mapping.vspace_root);
                    if unmapped_phys != frame_obj.phys_base() {
                        return Err("unmapped physical frame does not match capability");
                    }
                    if !frame_obj.remove_mapping_exact(mapping) {
                        return Err("frame mapping metadata missing");
                    }
                    if first_unmapped_vaddr.is_none() {
                        first_unmapped_vaddr = Some(mapping.user_vaddr);
                    }
                }

                Ok(first_unmapped_vaddr.unwrap_or(0))
            });

            match unmapped {
                Some(Ok(vaddr)) => vaddr,
                Some(Err(err)) => {
                    crate::serial_println!("[SYSCALL] SYS_FRAME_UNMAP: {}", err);
                    u64::MAX
                }
                None => {
                    crate::serial_println!("[SYSCALL] SYS_FRAME_UNMAP: invalid frame object");
                    u64::MAX
                }
            }
        }
        SYS_FRAME_PROTECT => {
            // RDI = frame CPtr
            // RSI = new map flags (WRITE/EXEC)
            let frame_cap = match lookup_typed_cptr(frame.rdi, CapType::Frame, CapRights::READ) {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_FRAME_PROTECT: {}", err);
                    return u64::MAX;
                }
            };

            let page_flags = match decode_frame_page_flags(&frame_cap, frame.rsi) {
                Ok(flags) => flags,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_FRAME_PROTECT: {}", err);
                    return u64::MAX;
                }
            };

            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_FRAME_PROTECT: {}", err);
                    return u64::MAX;
                }
            };

            let protected = crate::cap::space::with_frame_mut(&frame_cap, |frame_obj| {
                if frame_obj.size_bits() != FRAME_OBJECT_SIZE_BITS_4K {
                    return Err("unsupported frame object size");
                }
                let owner_root = frame_obj.owner_cspace_root();

                // Snapshot the mappings table before the mutating walk — see
                // SYS_FRAME_UNMAP for why a fixed `[None; N]` scratch buffer
                // must not be coupled to MAX_MAPPINGS.
                let snapshot = *frame_obj.mappings();
                let mut sel_count = 0usize;
                for opt_m in snapshot.iter().copied() {
                    if let Some(m) = opt_m {
                        if caller_root == owner_root
                            || (frame_cap.has_right(CapRights::REVOKE)
                                && m.mapper_cspace_root == caller_root)
                        {
                            sel_count += 1;
                        }
                    }
                }

                if sel_count == 0 {
                    return Err("frame is not mapped");
                }

                for mapping in snapshot.iter().copied().flatten() {
                    if !(caller_root == owner_root
                        || (frame_cap.has_right(CapRights::REVOKE)
                            && mapping.mapper_cspace_root == caller_root))
                    {
                        continue;
                    }
                    // SEC-15 (C2-N1 residual, see SYS_FRAME_UNMAP): never
                    // walk the tables of a VSpace the registry calls dead —
                    // its frames may be reclaimed or reused. Stale records
                    // are dropped; teardown tolerates them already gone.
                    if !crate::mm::vmm::vspace_is_registered(mapping.vspace_root) {
                        frame_obj.remove_mapping_exact(mapping);
                        continue;
                    }
                    let mapped_virt = VirtAddr::new(mapping.user_vaddr);
                    // L13-2: pin the target VSpace across unmap+remap -
                    // same freed-PML4 race as SYS_FRAME_UNMAP. A refused pin
                    // means the destroyer owns the PTEs now: drop the stale
                    // mapping bookkeeping, there is nothing to re-protect.
                    if !crate::mm::vmm::pin_vspace_walk(mapping.vspace_root) {
                        if !frame_obj.remove_mapping_exact(mapping) {
                            return Err("frame mapping metadata missing");
                        }
                        continue;
                    }
                    let mut vmm = PageTableManager::new_for_process(mapping.vspace_root);
                    let protect_result: Result<(), &'static str> = (|| {
                        // SEC-15 (C2-N2 residual): the record must still
                        // describe reality — only unmap+re-protect a PTE
                        // that maps THIS frame's page. A mismatch is stale
                        // bookkeeping: drop the record, skip the mapping
                        // (the pin is released by the caller on Ok).
                        match vmm.translate(mapped_virt) {
                            Some(p) if p == frame_obj.phys_base() => {}
                            _ => {
                                frame_obj.remove_mapping_exact(mapping);
                                return Ok(());
                            }
                        }
                        let unmapped_phys = match vmm.unmap_page(mapped_virt) {
                            Ok(phys) => phys,
                            Err(crate::mm::vmm::UnmapError::NotMapped) => {
                                return Err("frame mapping missing in page tables");
                            }
                            Err(crate::mm::vmm::UnmapError::ShootdownFailed(err)) => {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_FRAME_PROTECT: TLB shootdown failed ({:?}); page left unmapped until re-map",
                                    err
                                );
                                return Err("TLB shootdown failed; page not re-mapped");
                            }
                        };
                        if unmapped_phys != frame_obj.phys_base() {
                            return Err("unmapped physical frame does not match capability");
                        }

                        match vmm.map_page(mapped_virt, frame_obj.phys_base(), page_flags) {
                            Ok(()) => {}
                            Err(crate::mm::vmm::MapError::Refused(_)) => {
                                return Err("page table allocation failed")
                            }
                            Err(crate::mm::vmm::MapError::ShootdownFailed(err)) => {
                                // The leaf was rolled back inside
                                // map_page — the page is left unmapped,
                                // same end state as the shootdown-failed
                                // unmap arm above. The stale mapping
                                // record is dropped lazily by the
                                // translate-mismatch check on the next
                                // pass.
                                crate::serial_println!(
                                    "[SYSCALL] SYS_FRAME_PROTECT: TLB shootdown failed ({:?}); page not re-mapped",
                                    err
                                );
                                return Err("TLB shootdown failed; page not re-mapped");
                            }
                        }
                        if !frame_obj.update_mapping_flags(mapping, frame.rsi) {
                            return Err("frame mapping metadata missing");
                        }
                        Ok(())
                    })();
                    crate::mm::vmm::unpin_vspace_walk(mapping.vspace_root);
                    protect_result?;
                }
                Ok(())
            });

            match protected {
                Some(Ok(())) => 0,
                Some(Err(err)) => {
                    crate::serial_println!("[SYSCALL] SYS_FRAME_PROTECT: {}", err);
                    u64::MAX
                }
                None => {
                    crate::serial_println!("[SYSCALL] SYS_FRAME_PROTECT: invalid frame object");
                    u64::MAX
                }
            }
        }
        SYS_CSPACE_ROOT_RADIX => {
            let root = match current_cspace_root() {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_CSPACE_ROOT_RADIX: {}", err);
                    return u64::MAX;
                }
            };
            crate::cap::space::cnode_radix_bits(&root)
                .map(|bits| bits as u64)
                .unwrap_or(u64::MAX)
        }
        SYS_TCB_CREATE => {
            // RDI = TCB CPtr (must be unbound)
            // RSI = initial user arg0
            // RDX = packed argv descriptor: (len << 48) | page_va;
            //       0 = no args (the pre-L03-argv reserved-zero contract,
            //       so every extant caller is already compliant).
            let user_argv = frame.rdx;
            if veridian_shared::syscall_abi::unpack_user_argv(user_argv).is_none() {
                crate::serial_println!(
                    "[SYSCALL] SYS_TCB_CREATE: malformed argv descriptor {:#x}",
                    user_argv
                );
                return u64::MAX;
            }

            // R10/R8 = optional debug-name copyin (LANE-09 thread
            // naming): decoded inside `create_managed_user_thread`
            // (bounded caller-VSpace UTF-8 copy — contract in the
            // shared ᵇ note); R8 == 0 keeps "tcb-child".
            let tcb_cap = match lookup_typed_cptr(frame.rdi, CapType::Tcb, CapRights::WRITE) {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_CREATE: {}", err);
                    return u64::MAX;
                }
            };
            let cspace_root = match current_cspace_root() {
                Ok(root) => root,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_CREATE: {}", err);
                    return u64::MAX;
                }
            };
            let vspace_root = match current_vspace_root() {
                Ok(vspace) => vspace,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_CREATE: {}", err);
                    return u64::MAX;
                }
            };

            let priority = match crate::cap::space::with_tcb_object_mut(&tcb_cap, |tcb_obj| {
                // L13-5: a stale binding (dead/recycled target) is
                // tombstoned and counts as unbound — the TCB object is
                // re-issuable.
                if tcb_obj.bound_thread_live_idx().is_some() {
                    return Err("TCB object already bound to a thread");
                }
                Ok(tcb_obj.priority())
            }) {
                Some(Ok(priority)) => priority,
                Some(Err(err)) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_CREATE: {}", err);
                    return u64::MAX;
                }
                None => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_CREATE: invalid TCB object");
                    return u64::MAX;
                }
            };

            let thread_idx = match scheduler::create_managed_user_thread(
                frame.r10,
                frame.r8,
                priority,
                cspace_root,
                vspace_root,
                frame.rsi,
                user_argv,
            ) {
                Ok(idx) => idx,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_CREATE: {}", err);
                    return u64::MAX;
                }
            };

            let bind_result = crate::cap::space::with_tcb_object_mut(&tcb_cap, |tcb_obj| {
                if tcb_obj.bound_thread_live_idx().is_some() {
                    return Err("TCB object became bound during creation");
                }
                tcb_obj.bind_thread(thread_idx);
                Ok(())
            });
            match bind_result {
                Some(Ok(())) => {}
                Some(Err(err)) => {
                    let _ = scheduler::delete_thread(thread_idx);
                    crate::serial_println!("[SYSCALL] SYS_TCB_CREATE: {}", err);
                    return u64::MAX;
                }
                None => {
                    let _ = scheduler::delete_thread(thread_idx);
                    crate::serial_println!("[SYSCALL] SYS_TCB_CREATE: invalid TCB object");
                    return u64::MAX;
                }
            }

            scheduler::with_tcb_mut(thread_idx, |tcb| tcb.tid).unwrap_or(u64::MAX)
        }
        SYS_PROCESS_EXIT => {
            // A3 (PLAN-PHASE7 7.3): self process exit. Ordering is
            // threads -> CSpace -> (block/switch) -> VSpace+TCB by the
            // post-switch reaper. On success this NEVER returns to ring 3:
            // block_current switches away inside this call and an Inactive
            // thread is never scheduled again.
            // R-19-3 §3.5/ruling 5: opportunistic drain of retained domains
            // BEFORE this arm takes CAP_SPACE. Never from an IRQ handler.
            crate::cap::space::drain_pending_reclaim();
            let Some(self_idx) = scheduler::current_thread_idx() else {
                return u64::MAX;
            };
            let own_vspace = match current_vspace_root() {
                Ok(r) => r,
                Err(_) => return u64::MAX,
            };
            let own_cspace = match current_cspace_root() {
                Ok(c) => c,
                Err(_) => return u64::MAX,
            };

            // Siblings first: every OTHER thread sharing this CSpace root OR
            // this VSpace root must be stopped before the CSpace is destroyed
            // (B-4: the CSpace is the destroyed object, so a cross-VSpace
            // sharer must not escape the scan).  A Running sibling refuses the
            // exit fail-closed; the caller may retry after the sibling blocks.
            if let Err(err) = crate::cap::space::process_exit_shared_sibling_gate(
                self_idx,
                own_cspace.object_ref,
                own_vspace,
            ) {
                crate::serial_println!("[SYSCALL] SYS_PROCESS_EXIT: refused — {}", err);
                return u64::MAX;
            }

            // Record the teardown intent BEFORE destroying anything: a
            // full pending table refuses with the process fully intact.
            // LANE-03: the generation stamps the exact dying thread - a
            // recycled index can never have its teardown reaped under a
            // new-generation occupant.
            let self_gen =
                scheduler::with_tcb_mut(self_idx, |tcb| tcb.generation).unwrap_or(0);
            if !scheduler::record_pending_exit(self_idx, self_gen, own_vspace) {
                crate::serial_println!(
                    "[SYSCALL] SYS_PROCESS_EXIT: refused — pending-exit table full"
                );
                return u64::MAX;
            }

            // CSpace teardown. A TCB-bearing CSpace refuses (the process
            // must release its TCB caps first — A3 documented contract).
            // LANE-03: `destroy_cspace_self_exit` — a root CNode still
            // named by a FOREIGN cap (the supervisor's mint root at
            // init slot 250+row*10, held precisely so it can revoke the
            // subtree later) is retained instead of refusing the exit:
            // the dying process cannot drop a cap it does not own, and a
            // refusal would leave an immortal LIVE zombie the spawn row
            // could never reap. The empty root object frees when the
            // supervisor's sweep revokes that cap.
            if let Err(err) = crate::cap::space::destroy_cspace_self_exit(&own_cspace) {
                // R-19-3 §3.10: the pending-exit record was speculative —
                // a failed destroy must release it, not leak the slot.
                scheduler::release_pending_exit(self_idx, self_gen);
                crate::serial_println!("[SYSCALL] SYS_PROCESS_EXIT: cspace destroy: {}", err);
                return u64::MAX;
            }

            // Mark dying + block permanently. block_current performs the
            // context switch here; nothing after it runs in this context.
            scheduler::with_tcb_mut(self_idx, |tcb| tcb.dying = true);
            // L03-IPC (apex residual): the exiting thread may still be
            // linked on endpoint/notification wait-queues — unlink it NOW
            // (the same contract delete_thread follows). The post-switch
            // reaper would reach it via delete_thread, and the pop-side
            // stale-drop would skip it — but neither runs before the
            // reaper's VSpace destroy, so a linked-dying window could
            // otherwise span arbitrarily many sends. CAP_SPACE is taken
            // with no scheduler lock held — the mandated order.
            crate::cap::space::remove_thread_from_ipc_queues(self_idx);
            crate::serial_println!("[A3] process exit: thread {} exiting", self_idx);
            scheduler::block_current(ThreadState::Inactive);
            // Unreachable in practice: an Inactive thread never resumes.
            u64::MAX
        }
        SYS_TCB_DELETE => {
            // RDI = TCB CPtr (bound target)
            let tcb_cap = match lookup_typed_cptr(frame.rdi, CapType::Tcb, CapRights::WRITE) {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_DELETE: {}", err);
                    return u64::MAX;
                }
            };
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_DELETE: {}", err);
                    return u64::MAX;
                }
            };
            let target_idx = match bound_tcb_thread_idx(&tcb_cap) {
                Ok(idx) => idx,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_DELETE: {}", err);
                    return u64::MAX;
                }
            };
            let target_root = match thread_cspace_root_handle(target_idx) {
                Ok(root) => root,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_DELETE: {}", err);
                    return u64::MAX;
                }
            };
            if let Err(err) = ensure_tcb_target_isolation(caller_root, target_root, &tcb_cap) {
                crate::serial_println!("[SYSCALL] SYS_TCB_DELETE: {}", err);
                return u64::MAX;
            }

            if let Err(err) = scheduler::delete_thread(target_idx) {
                crate::serial_println!("[SYSCALL] SYS_TCB_DELETE: {}", err);
                return u64::MAX;
            }

            // LANE-11 + L13-5: `delete_thread` already ran the
            // generation-exact unbind sweep — the dead (idx, generation)
            // pair is gone, so an unbound object is the normal
            // post-delete state, not a failure. A binding that still
            // resolves live names a NEW-generation rebind that arrived
            // mid-delete through a second cap to this object (the slot
            // recycled before the sweep ran): a valid live binding,
            // never this delete's residue — keep it. The probe
            // tombstones any dead pair it finds.
            let post_delete = crate::cap::space::with_tcb_object_mut(&tcb_cap, |tcb_obj| {
                let _ = tcb_obj.bound_thread_live_idx();
            });
            match post_delete {
                Some(()) => 0,
                None => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_DELETE: invalid TCB object");
                    u64::MAX
                }
            }
        }
        SYS_TCB_BIND_CURRENT => {
            // RDI = TCB CPtr
            let tcb_cap = match lookup_typed_cptr(frame.rdi, CapType::Tcb, CapRights::WRITE) {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_BIND_CURRENT: {}", err);
                    return u64::MAX;
                }
            };
            let current_idx = match scheduler::current_thread_idx() {
                Some(idx) => idx,
                None => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_BIND_CURRENT: no current thread");
                    return u64::MAX;
                }
            };

            let result = crate::cap::space::with_tcb_object_mut(&tcb_cap, |tcb_obj| match tcb_obj
                .bound_thread_live_idx()
            {
                Some(existing)
                    if existing != current_idx && !tcb_cap.has_right(CapRights::REVOKE) =>
                {
                    Err("TCB object already bound; REVOKE right required to rebind")
                }
                _ => {
                    tcb_obj.bind_thread(current_idx);
                    Ok(tcb_obj.priority())
                }
            });

            match result {
                Some(Ok(priority)) => match scheduler::set_thread_priority(current_idx, priority) {
                    Ok(()) => 0,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_TCB_BIND_CURRENT: {}", err);
                        u64::MAX
                    }
                },
                Some(Err(err)) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_BIND_CURRENT: {}", err);
                    u64::MAX
                }
                None => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_BIND_CURRENT: invalid TCB object");
                    u64::MAX
                }
            }
        }
        SYS_TCB_BIND_THREAD => {
            // RDI = TCB CPtr
            // RSI = target thread TID
            let tcb_cap = match lookup_typed_cptr(frame.rdi, CapType::Tcb, CapRights::WRITE) {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_BIND_THREAD: {}", err);
                    return u64::MAX;
                }
            };
            if frame.rsi == 0 {
                crate::serial_println!(
                    "[SYSCALL] SYS_TCB_BIND_THREAD: target tid must be non-zero"
                );
                return u64::MAX;
            }

            let target_idx = match scheduler::thread_idx_by_tid(frame.rsi) {
                Some(idx) => idx,
                None => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_BIND_THREAD: target tid not found");
                    return u64::MAX;
                }
            };

            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_BIND_THREAD: {}", err);
                    return u64::MAX;
                }
            };
            let target_root = match thread_cspace_root_handle(target_idx) {
                Ok(root) => root,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_BIND_THREAD: {}", err);
                    return u64::MAX;
                }
            };
            if let Err(err) = ensure_tcb_target_isolation(caller_root, target_root, &tcb_cap) {
                crate::serial_println!("[SYSCALL] SYS_TCB_BIND_THREAD: {}", err);
                return u64::MAX;
            }

            let result = crate::cap::space::with_tcb_object_mut(&tcb_cap, |tcb_obj| match tcb_obj
                .bound_thread_live_idx()
            {
                Some(existing)
                    if existing != target_idx && !tcb_cap.has_right(CapRights::REVOKE) =>
                {
                    Err("TCB object already bound; REVOKE right required to rebind")
                }
                _ => {
                    tcb_obj.bind_thread(target_idx);
                    Ok(tcb_obj.priority())
                }
            });

            match result {
                Some(Ok(priority)) => match scheduler::set_thread_priority(target_idx, priority) {
                    Ok(()) => 0,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_TCB_BIND_THREAD: {}", err);
                        u64::MAX
                    }
                },
                Some(Err(err)) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_BIND_THREAD: {}", err);
                    u64::MAX
                }
                None => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_BIND_THREAD: invalid TCB object");
                    u64::MAX
                }
            }
        }
        SYS_TCB_SET_PRIORITY => {
            // RDI = TCB CPtr
            // RSI = new priority [0..255]
            let tcb_cap = match lookup_typed_cptr(frame.rdi, CapType::Tcb, CapRights::WRITE) {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SET_PRIORITY: {}", err);
                    return u64::MAX;
                }
            };
            let new_priority = match decode_priority(frame.rsi) {
                Ok(p) => p,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SET_PRIORITY: {}", err);
                    return u64::MAX;
                }
            };
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SET_PRIORITY: {}", err);
                    return u64::MAX;
                }
            };
            let target_idx = match bound_tcb_thread_idx(&tcb_cap) {
                Ok(idx) => idx,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SET_PRIORITY: {}", err);
                    return u64::MAX;
                }
            };
            let target_root = match thread_cspace_root_handle(target_idx) {
                Ok(root) => root,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SET_PRIORITY: {}", err);
                    return u64::MAX;
                }
            };
            if let Err(err) = ensure_tcb_target_isolation(caller_root, target_root, &tcb_cap) {
                crate::serial_println!("[SYSCALL] SYS_TCB_SET_PRIORITY: {}", err);
                return u64::MAX;
            }

            if let Err(err) = scheduler::set_thread_priority(target_idx, new_priority) {
                crate::serial_println!("[SYSCALL] SYS_TCB_SET_PRIORITY: {}", err);
                return u64::MAX;
            }

            let result = crate::cap::space::with_tcb_object_mut(&tcb_cap, |tcb_obj| {
                tcb_obj.set_priority(new_priority);
            });
            match result {
                Some(()) => 0,
                None => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SET_PRIORITY: invalid TCB object");
                    u64::MAX
                }
            }
        }
        SYS_TCB_SUSPEND => {
            // RDI = TCB CPtr (bound target)
            let tcb_cap = match lookup_typed_cptr(frame.rdi, CapType::Tcb, CapRights::WRITE) {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SUSPEND: {}", err);
                    return u64::MAX;
                }
            };
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SUSPEND: {}", err);
                    return u64::MAX;
                }
            };
            let target_idx = match bound_tcb_thread_idx(&tcb_cap) {
                Ok(idx) => idx,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SUSPEND: {}", err);
                    return u64::MAX;
                }
            };
            let target_root = match thread_cspace_root_handle(target_idx) {
                Ok(root) => root,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SUSPEND: {}", err);
                    return u64::MAX;
                }
            };
            if let Err(err) = ensure_tcb_target_isolation(caller_root, target_root, &tcb_cap) {
                crate::serial_println!("[SYSCALL] SYS_TCB_SUSPEND: {}", err);
                return u64::MAX;
            }

            // T3: cancel any in-flight blocking IPC before the thread is
            // suspended. This is safe because no THREADS/CORE_QUEUES lock is
            // held here (lock order: CAP_SPACE -> THREADS).
            crate::cap::space::remove_thread_from_ipc_queues(target_idx);

            match scheduler::suspend_thread(target_idx) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SUSPEND: {}", err);
                    u64::MAX
                }
            }
        }
        SYS_TCB_RESUME => {
            // RDI = TCB CPtr (bound target)
            let tcb_cap = match lookup_typed_cptr(frame.rdi, CapType::Tcb, CapRights::WRITE) {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_RESUME: {}", err);
                    return u64::MAX;
                }
            };
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_RESUME: {}", err);
                    return u64::MAX;
                }
            };
            let target_idx = match bound_tcb_thread_idx(&tcb_cap) {
                Ok(idx) => idx,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_RESUME: {}", err);
                    return u64::MAX;
                }
            };
            let target_root = match thread_cspace_root_handle(target_idx) {
                Ok(root) => root,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_RESUME: {}", err);
                    return u64::MAX;
                }
            };
            if let Err(err) = ensure_tcb_target_isolation(caller_root, target_root, &tcb_cap) {
                crate::serial_println!("[SYSCALL] SYS_TCB_RESUME: {}", err);
                return u64::MAX;
            }

            match scheduler::resume_thread(target_idx) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_RESUME: {}", err);
                    u64::MAX
                }
            }
        }
        SYS_TCB_CONFIGURE => {
            // RDI = TCB CPtr (bound target)
            // RSI = entry point
            // RDX = user stack top
            // R10 = vspace root phys (0 => keep target current vspace)
            // R8  = cspace root CPtr (0 => keep target current cspace root)
            let tcb_cap = match lookup_typed_cptr(frame.rdi, CapType::Tcb, CapRights::WRITE) {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_CONFIGURE: {}", err);
                    return u64::MAX;
                }
            };
            let entry_point = match validate_user_thread_entry(frame.rsi) {
                Ok(v) => v,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_CONFIGURE: {}", err);
                    return u64::MAX;
                }
            };
            let user_stack_top = match validate_user_stack_top(frame.rdx) {
                Ok(v) => v,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_CONFIGURE: {}", err);
                    return u64::MAX;
                }
            };

            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_CONFIGURE: {}", err);
                    return u64::MAX;
                }
            };
            let target_idx = match bound_tcb_thread_idx(&tcb_cap) {
                Ok(idx) => idx,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_CONFIGURE: {}", err);
                    return u64::MAX;
                }
            };
            let target_root = match thread_cspace_root_handle(target_idx) {
                Ok(root) => root,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_CONFIGURE: {}", err);
                    return u64::MAX;
                }
            };
            if let Err(err) = ensure_tcb_target_isolation(caller_root, target_root, &tcb_cap) {
                crate::serial_println!("[SYSCALL] SYS_TCB_CONFIGURE: {}", err);
                return u64::MAX;
            }

            let vspace_root = if frame.r10 == 0 {
                match scheduler::with_tcb_mut(target_idx, |tcb| tcb.vspace_root) {
                    Some(vspace) if vspace != PhysAddr::ZERO => vspace,
                    Some(_) => {
                        crate::serial_println!(
                            "[SYSCALL] SYS_TCB_CONFIGURE: target thread has no VSpace root"
                        );
                        return u64::MAX;
                    }
                    None => {
                        crate::serial_println!("[SYSCALL] SYS_TCB_CONFIGURE: thread not found");
                        return u64::MAX;
                    }
                }
            } else {
                match decode_vspace_root_for_caller(frame.r10, caller_root) {
                    Ok(vspace) => vspace,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_TCB_CONFIGURE: {}", err);
                        return u64::MAX;
                    }
                }
            };

            // LANE-09: the resolved VSpace must be live. In the reaper
            // window (destroy_vspace ran, delete_thread pending) the
            // target's current VSpace can already be dead — the registry
            // record is gone — and neither the keep-current path nor the
            // TCB-cap-authorized explicit path above proves liveness.
            // Auto-provisioning a stack would map a leaf into freed page
            // tables (UAF write through the direct map), and adopting the
            // root in configure_user_thread makes the next context switch
            // load a freed PML4 into CR3. Unregistered roots are dead by
            // the same model delete_thread uses (NEW-2): boot/component
            // VSpaces are never registered and are configured at spawn,
            // not through this syscall.
            // L13-2: the liveness check is now a held WALK PIN - a bare
            // `vspace_is_registered` verdict went stale the instant the
            // registry lock dropped, letting an owner-death sweep free
            // the PML4 before the stack map below walked it. The pin is
            // held across stack provisioning AND `configure_user_thread`;
            // on success the target TCB's own `vspace_root` reference
            // takes over as the liveness guard.
            if !crate::mm::vmm::pin_vspace_walk(vspace_root) {
                crate::serial_println!(
                    "[SYSCALL] SYS_TCB_CONFIGURE: refused — VSpace {:#x} is not registered or is tearing down",
                    vspace_root.as_u64()
                );
                return u64::MAX;
            }

            let cspace_root_override = if frame.r8 == 0 {
                None
            } else {
                match lookup_typed_cptr(frame.r8, CapType::CNode, CapRights::READ) {
                    Ok(cap) => Some(cap),
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_TCB_CONFIGURE: {}", err);
                        return u64::MAX;
                    }
                }
            };

            // ── Auto-provision user stack when stack_top == 0 ────────
            let (final_stack_top, provisioned) = if user_stack_top == 0 {
                // Deterministic per-thread stack VA: descending from 0x7FFE_FFFF_0000
                // Each thread gets 2 pages of VA spacing (1 page stack + 1 page guard).
                let stack_va_base =
                    0x7FFE_FFFF_0000u64.wrapping_sub((target_idx as u64) * 2 * PAGE_SIZE);
                let stack_va = VirtAddr::new(stack_va_base - PAGE_SIZE);

                // Allocate a physical frame for the stack.
                let stack_phys = {
                    let mut pmm = crate::mm::pmm::PMM.lock();
                    match pmm.allocate(0) {
                        Some(phys) => phys,
                        None => {
                            crate::serial_println!(
                                "[SYSCALL] SYS_TCB_CONFIGURE: out of memory for auto-provisioned stack"
                            );
                            crate::mm::vmm::unpin_vspace_walk(vspace_root);
                            return u64::MAX;
                        }
                    }
                };

                // Map into the target's VSpace.
                let mut vmm = PageTableManager::new_for_process(vspace_root);
                match vmm.map_page(
                    stack_va,
                    stack_phys,
                    PageFlags::PRESENT
                        | PageFlags::WRITABLE
                        | PageFlags::USER
                        | PageFlags::NO_EXECUTE,
                ) {
                    Ok(()) => {}
                    Err(crate::mm::vmm::MapError::Refused(_)) => {
                        crate::serial_println!("[SYSCALL] stack map: page table OOM");
                        let _ = crate::mm::pmm::PMM.lock().free(stack_phys, 0);
                        crate::mm::vmm::unpin_vspace_walk(vspace_root);
                        return u64::MAX;
                    }
                    Err(crate::mm::vmm::MapError::ShootdownFailed(err)) => {
                        // The leaf was rolled back inside map_page, but a
                        // remote CPU may still hold a stale translation:
                        // R0.1D forbids reclaiming the frame — retain it
                        // (bounded one-frame leak) rather than free it.
                        crate::serial_println!(
                            "[SYSCALL] SYS_TCB_CONFIGURE: stack map shootdown failed ({:?}); stack frame {:#x} NOT reclaimed",
                            err,
                            stack_phys.as_u64()
                        );
                        crate::mm::vmm::unpin_vspace_walk(vspace_root);
                        return u64::MAX;
                    }
                }

                // Zero the page via direct map. Checked conversion even for
                // the constant (L15): the module-wide `as`-ban on primitive
                // integer targets admits no exceptions.
                unsafe {
                    let ptr = (stack_phys.as_u64() + DIRECT_MAP_OFFSET) as *mut u8;
                    let page_len = usize::try_from(PAGE_SIZE).unwrap_or(0);
                    core::ptr::write_bytes(ptr, 0, page_len);
                }

                let provisioned_top = stack_va.as_u64() + PAGE_SIZE; // top of the 4 KiB page
                crate::serial_println!(
                    "[SYSCALL] SYS_TCB_CONFIGURE: auto-provisioned stack at VA {:#x}, top {:#x}",
                    stack_va.as_u64(),
                    provisioned_top,
                );
                (provisioned_top, Some((stack_phys, stack_va.as_u64())))
            } else {
                (user_stack_top, None)
            };

            let previous_provisioned = scheduler::with_tcb_mut(target_idx, |tcb| {
                tcb.provisioned_user_stack
                    .map(|phys| (tcb.vspace_root, phys, tcb.provisioned_user_stack_va))
            })
            .unwrap_or(None);

            let configure_result = scheduler::configure_user_thread(
                target_idx,
                entry_point,
                final_stack_top,
                vspace_root,
                cspace_root_override,
            );
            // L13-2: the walk pin spans stack provisioning AND the TCB
            // adoption. On success the configured thread's own
            // `vspace_root` reference is the liveness guard; on failure
            // nothing references the tables and the claim releases here.
            crate::mm::vmm::unpin_vspace_walk(vspace_root);

            match configure_result {
                Ok(()) => {
                    if let Some((old_vspace, old_phys, old_va)) = previous_provisioned {
                        let replaced = provisioned
                            .map(|(new_phys, new_va)| new_phys == old_phys && new_va == old_va)
                            .unwrap_or(false);
                        if !replaced {
                            release_provisioned_user_stack(old_vspace, old_phys, old_va);
                        }
                    }

                    scheduler::with_tcb_mut(target_idx, |tcb| {
                        if let Some((phys, va)) = provisioned {
                            tcb.provisioned_user_stack = Some(phys);
                            tcb.provisioned_user_stack_va = va;
                        } else {
                            tcb.provisioned_user_stack = None;
                            tcb.provisioned_user_stack_va = 0;
                        }
                    });

                    // Return provisioned stack top (or 0 for manually-specified stacks).
                    if user_stack_top == 0 {
                        final_stack_top
                    } else {
                        0
                    }
                }
                Err(err) => {
                    // Clean up provisioned stack on configure failure.
                    if let Some((phys, va)) = provisioned {
                        release_provisioned_user_stack(vspace_root, phys, va);
                    }
                    crate::serial_println!("[SYSCALL] SYS_TCB_CONFIGURE: {}", err);
                    return u64::MAX;
                }
            }
        }
        SYS_TCB_START => {
            // RDI = TCB CPtr (bound target)
            let tcb_cap = match lookup_typed_cptr(frame.rdi, CapType::Tcb, CapRights::WRITE) {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_START: {}", err);
                    return u64::MAX;
                }
            };
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_START: {}", err);
                    return u64::MAX;
                }
            };
            let target_idx = match bound_tcb_thread_idx(&tcb_cap) {
                Ok(idx) => idx,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_START: {}", err);
                    return u64::MAX;
                }
            };
            let target_root = match thread_cspace_root_handle(target_idx) {
                Ok(root) => root,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_START: {}", err);
                    return u64::MAX;
                }
            };
            if let Err(err) = ensure_tcb_target_isolation(caller_root, target_root, &tcb_cap) {
                crate::serial_println!("[SYSCALL] SYS_TCB_START: {}", err);
                return u64::MAX;
            }

            match scheduler::start_thread(target_idx) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_START: {}", err);
                    u64::MAX
                }
            }
        }
        SYS_THREAD_ID => {
            let Some(idx) = scheduler::current_thread_idx() else {
                return u64::MAX;
            };
            scheduler::with_tcb_mut(idx, |tcb| tcb.tid).unwrap_or(u64::MAX)
        }
        SYS_THREAD_ARG0 => {
            let Some(idx) = scheduler::current_thread_idx() else {
                return u64::MAX;
            };
            scheduler::with_tcb_mut(idx, |tcb| tcb.user_arg0).unwrap_or(u64::MAX)
        }
        SYS_PRINT => {
            // Read string from user memory: RDI = pointer, RSI = length
            // Checked narrowing (L15): no `as` on a raw frame register.
            let len = match usize::try_from(frame.rsi) {
                Ok(v) => v,
                Err(_) => {
                    crate::serial_println!("[SYSCALL] SYS_PRINT: length out of usize range");
                    return u64::MAX;
                }
            };

            // Defensive upper bound for debug printing syscall.
            if len > 4096 {
                crate::serial_println!("[SYSCALL] SYS_PRINT: invalid user pointer/length");
                return u64::MAX;
            }
            if len == 0 {
                return 0;
            }

            let mut remaining = len;
            let mut current_ptr = frame.rdi;
            let mut buf = [0u8; 256];
            let mut r01e_llm_booted = false;
            let mut r01e_vision_booted = false;
            while remaining > 0 {
                let chunk_len = core::cmp::min(remaining, buf.len());
                let chunk = &mut buf[..chunk_len];
                if let Err(err) = crate::mm::usercopy::copy_from_user(current_ptr, chunk) {
                    crate::serial_println!("[SYSCALL] SYS_PRINT: {}", err);
                    return u64::MAX;
                }
                if let Ok(s) = core::str::from_utf8(chunk) {
                    crate::serial_print!("{}", s);
                } else {
                    for &b in chunk.iter() {
                        crate::serial_print!("{}", b as char);
                    }
                }
                #[cfg(feature = "r01e-tcb-pf-diagnostic")]
                {
                    r01e_llm_booted |= chunk
                        .windows(b"[llm_agent] Booting...".len())
                        .any(|window| window == b"[llm_agent] Booting...");
                    r01e_vision_booted |= chunk
                        .windows(b"[vision_agent] Booting...".len())
                        .any(|window| window == b"[vision_agent] Booting...");
                }
                current_ptr += chunk_len as u64;
                remaining -= chunk_len;
            }
            scheduler::r01e_note_user_print(r01e_llm_booted, r01e_vision_booted);
            0
        }
        SYS_YIELD => {
            scheduler::yield_now();
            0
        }
        SYS_CNODE_MINT => {
            // RDI = source cap CPtr
            // RSI = destination CNode CPtr
            // RDX = destination slot index
            // R10 = new rights bits
            // R8  = badge value
            let dest_slot = match usize::try_from(frame.rdx) {
                Ok(slot) => slot,
                Err(_) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_MINT: invalid destination slot");
                    return u64::MAX;
                }
            };
            // Reject rather than silently reinterpret: `as u32` truncates
            // bits 32..64 and `from_bits` masks to ALL — either would mint
            // a rights set the caller did not write (e.g. r10=0x1_0000_0001
            // silently becomes READ-only). Anything outside the known
            // rights mask is malformed input, not a valid narrower request.
            if frame.r10 & !(CapRights::ALL.bits() as u64) != 0 {
                crate::serial_println!(
                    "[SYSCALL] SYS_CNODE_MINT: rights value has unknown bits {:#x}",
                    frame.r10
                );
                return u64::MAX;
            }
            // The known-bits gate above already proves this conversion, but
            // `frame.<reg> as <narrow>` is banned outright (L15): the checked
            // form keeps the proof load-bearing even if the mask ever drifts.
            let new_rights = CapRights::from_bits(match u32::try_from(frame.r10) {
                Ok(bits) => bits,
                Err(_) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_MINT: rights out of u32 range");
                    return u64::MAX;
                }
            });
            let badge = frame.r8;

            let root = match current_cspace_root() {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_MINT: {}", err);
                    return u64::MAX;
                }
            };

            match crate::cap::space::mint_cap_to_cnode_slot(
                &root, frame.rdi, frame.rsi, dest_slot, new_rights, badge,
            ) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_MINT: {}", err);
                    u64::MAX
                }
            }
        }
        SYS_CNODE_MOVE => {
            // RDI = source cap CPtr (root CNode slot)
            // RSI = destination CNode CPtr
            // RDX = destination slot index
            let dest_slot = match usize::try_from(frame.rdx) {
                Ok(slot) => slot,
                Err(_) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_MOVE: invalid destination slot");
                    return u64::MAX;
                }
            };

            let root = match current_cspace_root() {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_MOVE: {}", err);
                    return u64::MAX;
                }
            };

            match crate::cap::space::move_cap_between_slots(&root, frame.rdi, frame.rsi, dest_slot)
            {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_MOVE: {}", err);
                    u64::MAX
                }
            }
        }
        SYS_CNODE_REVOKE => {
            // R-19-3 §3.5/ruling 5: opportunistic drain of retained domains
            // BEFORE this arm takes CAP_SPACE. Never from an IRQ handler.
            crate::cap::space::drain_pending_reclaim();
            // RDI = target cap CPtr (root CNode slot)
            let root = match current_cspace_root() {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_REVOKE: {}", err);
                    return u64::MAX;
                }
            };

            match crate::cap::space::revoke_cap_in_slot(&root, frame.rdi) {
                Ok((removed_ioport, retained)) => {
                    if removed_ioport {
                        recompute_ioport_ranges();
                    }
                    // A-19-5: success-with-information — Phase A removed the
                    // authority either way; report a retained Phase B object.
                    if retained > 0 {
                        SYS_ERR_RECLAIM_RETAINED
                    } else {
                        0
                    }
                }
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_REVOKE: {}", err);
                    u64::MAX
                }
            }
        }
        SYS_UNTYPED_RESET => {
            // LANE-09 spawn-pool cycle reset. Same drain idiom as
            // SYS_CNODE_REVOKE: the retained-orphan sweep runs BEFORE
            // the CAP_SPACE hold so a deferred child free can land in
            // this very call — the reset then sees the pool at its
            // emptiest honest state instead of failing busy on a
            // doomed-but-not-yet-collected residual. Never from IRQ.
            crate::cap::space::drain_pending_reclaim();
            // RDI = untyped cap CPtr (root CNode slot)
            let root = match current_cspace_root() {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_UNTYPED_RESET: {}", err);
                    return u64::MAX;
                }
            };
            match crate::cap::space::untyped_pool_reset(&root, frame.rdi) {
                Ok(true) => 0,
                // Live children still parent-stamped on the pool — a
                // transient verdict, not an error line: the caller
                // retries at the next reap edge.
                Ok(false) => SYS_ERR_UNTYPED_BUSY,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_UNTYPED_RESET: {}", err);
                    u64::MAX
                }
            }
        }
        SYS_SIGNAL => {
            // RDI = notification CPtr
            // RSI = bits to signal
            let notif_cap =
                match lookup_typed_cptr(frame.rdi, CapType::Notification, CapRights::WRITE) {
                    Ok(cap) => cap,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_SIGNAL: {}", err);
                        return u64::MAX;
                    }
                };
            let bits = frame.rsi;

            let waiter = match crate::cap::space::with_notification_mut(&notif_cap, |notif| {
                notif.signal(bits)
            }) {
                Some(w) => w,
                None => {
                    crate::serial_println!("[SYSCALL] SYS_SIGNAL: invalid notification object");
                    return u64::MAX;
                }
            };

            #[cfg(feature = "r01c2-smp-migration")]
            scheduler::r01c2_note_notification_signal(waiter.map(|w| w.idx));

            if let Some(waiter) = waiter {
                // L03-IPC (dequeue→wake sweep): `signal` popped the first
                // live waiter and returned its PoppedPeer receipt. Prove the
                // slot still names that generation before draining the word;
                // a racing drain that emptied it makes wait() atomically
                // re-park the thread (linked again) — only a real drained
                // word wakes, and the bits store rides inside the wake's
                // confirm pin so it stays atomic with the state flip.
                let waiter_live = scheduler::with_tcb_mut(waiter.idx, |tcb| {
                    tcb.generation == waiter.generation
                        && !tcb.dying
                        && tcb.state == ThreadState::BlockedOnNotification
                })
                .unwrap_or(false);
                if waiter_live {
                    if let Some(val) =
                        crate::cap::space::with_notification_mut(&notif_cap, |notif| {
                            notif.wait(waiter.idx)
                        })
                        .flatten()
                    {
                        scheduler::unblock_thread_at(waiter.idx, Some(waiter.generation), |e| {
                            if e.tcb.state == ThreadState::BlockedOnNotification {
                                e.tcb.notification_bits = val;
                                true
                            } else {
                                false
                            }
                        });
                    }
                }
            }
            0
        }
        SYS_WAIT => {
            // RDI = notification CPtr
            let notif_cap =
                match lookup_typed_cptr(frame.rdi, CapType::Notification, CapRights::READ) {
                    Ok(cap) => cap,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_WAIT: {}", err);
                        return u64::MAX;
                    }
                };

            let current_idx = match scheduler::current_thread_idx() {
                Some(idx) => idx,
                None => {
                    crate::serial_println!("[SYSCALL] SYS_WAIT: no current thread");
                    return u64::MAX;
                }
            };

            let result = match crate::cap::space::with_notification_mut(&notif_cap, |notif| {
                notif.wait(current_idx)
            }) {
                Some(res) => res,
                None => {
                    crate::serial_println!("[SYSCALL] SYS_WAIT: invalid notification object");
                    return u64::MAX;
                }
            };

            match result {
                Some(bits) => bits,
                None => {
                    #[cfg(feature = "r01c2-smp-migration")]
                    scheduler::r01c2_note_notification_wait(current_idx);
                    // Lane-08 IRQ stage-1: R15 carries an optional bounded
                    // deadline (us; 0 = forever). Arming is identical to the
                    // IPC arms — a notification-timeout expiry wakes the
                    // waiter with SYS_ERR_IPC_TIMEOUT via the same
                    // generation-gated purge, and a signal that beats the
                    // deadline drains it exactly like an IPC response does.
                    // The latch + drain ordering means a completion racing
                    // the deadline is still observed: either the signal wins
                    // (word latched, waiter wakes with bits) or the expiry
                    // wins (timeout) — never both silently.
                    if !arm_ipc_timeout_from_frame(frame) {
                        return SYS_ERR_TIMER_EXHAUSTED;
                    }
                    scheduler::block_current(ThreadState::BlockedOnNotification);
                    if ipc_timed_out() {
                        return SYS_ERR_IPC_TIMEOUT;
                    }
                    let resumed_idx = match scheduler::current_thread_idx() {
                        Some(idx) => idx,
                        None => return u64::MAX,
                    };
                    let bits = scheduler::with_tcb_mut(resumed_idx, |tcb| {
                        let b = tcb.notification_bits;
                        tcb.notification_bits = 0;
                        b
                    });
                    bits.unwrap_or(0)
                }
            }
        }
        SYS_TCB_SET_FAULT_HANDLER => {
            // RDI = TCB CPtr
            // RSI = Endpoint CPtr
            let tcb_cap = match lookup_typed_cptr(frame.rdi, CapType::Tcb, CapRights::WRITE) {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SET_FAULT_HANDLER: {}", err);
                    return u64::MAX;
                }
            };
            let ep_cap = match lookup_typed_cptr(frame.rsi, CapType::Endpoint, CapRights::WRITE) {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SET_FAULT_HANDLER: {}", err);
                    return u64::MAX;
                }
            };

            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SET_FAULT_HANDLER: {}", err);
                    return u64::MAX;
                }
            };
            let target_idx = match bound_tcb_thread_idx(&tcb_cap) {
                Ok(idx) => idx,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SET_FAULT_HANDLER: {}", err);
                    return u64::MAX;
                }
            };
            let target_root = match thread_cspace_root_handle(target_idx) {
                Ok(root) => root,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SET_FAULT_HANDLER: {}", err);
                    return u64::MAX;
                }
            };
            if let Err(err) = ensure_tcb_target_isolation(caller_root, target_root, &tcb_cap) {
                crate::serial_println!("[SYSCALL] SYS_TCB_SET_FAULT_HANDLER: {}", err);
                return u64::MAX;
            }

            scheduler::with_tcb_mut(target_idx, |tcb| tcb.set_fault_handler(ep_cap));
            0
        }
        SYS_TCB_FAULT_GET_SNAPSHOT => {
            // RDI = TCB CPtr
            // RSI = user pointer to FaultSnapshotAbi output buffer
            let tcb_cap = match lookup_typed_cptr(frame.rdi, CapType::Tcb, CapRights::READ) {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_FAULT_GET_SNAPSHOT: {}", err);
                    return u64::MAX;
                }
            };
            if frame.rdx != 0 || frame.r10 != 0 || frame.r8 != 0 || frame.r9 != 0 || frame.r12 != 0
            {
                crate::serial_println!(
                    "[SYSCALL] SYS_TCB_FAULT_GET_SNAPSHOT: reserved arguments must be zero"
                );
                return u64::MAX;
            }

            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_FAULT_GET_SNAPSHOT: {}", err);
                    return u64::MAX;
                }
            };
            let target_idx = match bound_tcb_thread_idx(&tcb_cap) {
                Ok(idx) => idx,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_FAULT_GET_SNAPSHOT: {}", err);
                    return u64::MAX;
                }
            };
            let target_root = match thread_cspace_root_handle(target_idx) {
                Ok(root) => root,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_FAULT_GET_SNAPSHOT: {}", err);
                    return u64::MAX;
                }
            };
            if let Err(err) = ensure_tcb_target_isolation(caller_root, target_root, &tcb_cap) {
                crate::serial_println!("[SYSCALL] SYS_TCB_FAULT_GET_SNAPSHOT: {}", err);
                return u64::MAX;
            }

            let snapshot = match scheduler::with_tcb_mut(target_idx, |tcb| tcb.fault_snapshot) {
                Some(Some(snapshot)) => snapshot,
                Some(None) => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_TCB_FAULT_GET_SNAPSHOT: fault snapshot is not available"
                    );
                    return u64::MAX;
                }
                None => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_TCB_FAULT_GET_SNAPSHOT: target thread not found"
                    );
                    return u64::MAX;
                }
            };

            match write_fault_snapshot_output(frame.rsi, snapshot) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_FAULT_GET_SNAPSHOT: {}", err);
                    u64::MAX
                }
            }
        }
        SYS_TCB_FAULT_REPLY => {
            // RDI = TCB CPtr
            // RSI = action:
            //   0 = restart->Inactive
            //   1 = resume->Ready (retry current context)
            //   2 = restart-at->Ready (RDX = new user RIP)
            //   3 = patch-context->Ready
            //       RDX = patch mask
            //       R10 = patched RIP (if FAULT_PATCH_RIP)
            //       R8  = patched RSP (if FAULT_PATCH_RSP)
            //       R9  = patched RFLAGS (if FAULT_PATCH_RFLAGS)
            //       R12 = patched RAX (if FAULT_PATCH_RAX)
            let tcb_cap = match lookup_typed_cptr(frame.rdi, CapType::Tcb, CapRights::WRITE) {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_FAULT_REPLY: {}", err);
                    return u64::MAX;
                }
            };
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_FAULT_REPLY: {}", err);
                    return u64::MAX;
                }
            };
            let target_idx = match bound_tcb_thread_idx(&tcb_cap) {
                Ok(idx) => idx,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_FAULT_REPLY: {}", err);
                    return u64::MAX;
                }
            };
            let target_root = match thread_cspace_root_handle(target_idx) {
                Ok(root) => root,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_FAULT_REPLY: {}", err);
                    return u64::MAX;
                }
            };
            if let Err(err) = ensure_tcb_target_isolation(caller_root, target_root, &tcb_cap) {
                crate::serial_println!("[SYSCALL] SYS_TCB_FAULT_REPLY: {}", err);
                return u64::MAX;
            }

            let mut restart_entry = None;
            let mut fault_patch = None;

            match frame.rsi {
                FAULT_REPLY_RESTART_AT => {
                    restart_entry = match validate_user_thread_entry(frame.rdx) {
                        Ok(entry) => Some(entry),
                        Err(err) => {
                            crate::serial_println!("[SYSCALL] SYS_TCB_FAULT_REPLY: {}", err);
                            return u64::MAX;
                        }
                    };
                    if frame.r10 != 0 || frame.r8 != 0 || frame.r9 != 0 || frame.r12 != 0 {
                        crate::serial_println!(
                            "[SYSCALL] SYS_TCB_FAULT_REPLY: reserved arguments must be zero for restart-at"
                        );
                        return u64::MAX;
                    }
                }
                FAULT_REPLY_PATCH_CONTEXT => {
                    let patch_mask = frame.rdx;
                    if patch_mask == 0 || (patch_mask & !FAULT_PATCH_KNOWN_BITS) != 0 {
                        crate::serial_println!(
                            "[SYSCALL] SYS_TCB_FAULT_REPLY: invalid fault context patch mask"
                        );
                        return u64::MAX;
                    }

                    let patch_rip = if (patch_mask & FAULT_PATCH_RIP) != 0 {
                        match validate_user_thread_entry(frame.r10) {
                            Ok(rip) => rip,
                            Err(err) => {
                                crate::serial_println!("[SYSCALL] SYS_TCB_FAULT_REPLY: {}", err);
                                return u64::MAX;
                            }
                        }
                    } else {
                        if frame.r10 != 0 {
                            crate::serial_println!(
                                "[SYSCALL] SYS_TCB_FAULT_REPLY: patched RIP argument must be zero when mask excludes RIP"
                            );
                            return u64::MAX;
                        }
                        0
                    };

                    let patch_rsp = if (patch_mask & FAULT_PATCH_RSP) != 0 {
                        match validate_user_stack_top(frame.r8) {
                            Ok(rsp) => rsp,
                            Err(err) => {
                                crate::serial_println!("[SYSCALL] SYS_TCB_FAULT_REPLY: {}", err);
                                return u64::MAX;
                            }
                        }
                    } else {
                        if frame.r8 != 0 {
                            crate::serial_println!(
                                "[SYSCALL] SYS_TCB_FAULT_REPLY: patched RSP argument must be zero when mask excludes RSP"
                            );
                            return u64::MAX;
                        }
                        0
                    };

                    let patch_rflags = if (patch_mask & FAULT_PATCH_RFLAGS) != 0 {
                        match validate_user_rflags(frame.r9) {
                            Ok(rflags) => rflags,
                            Err(err) => {
                                crate::serial_println!("[SYSCALL] SYS_TCB_FAULT_REPLY: {}", err);
                                return u64::MAX;
                            }
                        }
                    } else {
                        if frame.r9 != 0 {
                            crate::serial_println!(
                                "[SYSCALL] SYS_TCB_FAULT_REPLY: patched RFLAGS argument must be zero when mask excludes RFLAGS"
                            );
                            return u64::MAX;
                        }
                        0
                    };

                    let patch_rax = if (patch_mask & FAULT_PATCH_RAX) != 0 {
                        frame.r12
                    } else {
                        if frame.r12 != 0 {
                            crate::serial_println!(
                                "[SYSCALL] SYS_TCB_FAULT_REPLY: patched RAX argument must be zero when mask excludes RAX"
                            );
                            return u64::MAX;
                        }
                        0
                    };

                    fault_patch = Some(scheduler::FaultPatchRequest {
                        mask: patch_mask,
                        rip: patch_rip,
                        rsp: patch_rsp,
                        rflags: patch_rflags,
                        rax: patch_rax,
                    });
                }
                _ => {
                    if frame.rdx != 0
                        || frame.r10 != 0
                        || frame.r8 != 0
                        || frame.r9 != 0
                        || frame.r12 != 0
                    {
                        crate::serial_println!(
                            "[SYSCALL] SYS_TCB_FAULT_REPLY: reserved arguments must be zero for this action"
                        );
                        return u64::MAX;
                    }
                }
            }

            // L03-IPC (apex residual): a queued fault report leaves the
            // faulted sender linked on the handler endpoint's send queue —
            // `Faulted` is a legitimate queued-sender state there. The
            // reply takes the thread OUT of Faulted; if the report was
            // never delivered the link goes stale while the thread runs,
            // and its next IPC enqueue would be refused by the dup-link
            // gate (unbounded hang — the stale head also blocks that
            // endpoint until a pop drops it). Purge while the thread is
            // still Faulted: an already-delivered report was unlinked at
            // pop, so this is a no-op then. CAP_SPACE before the
            // THREADS/CORE_QUEUES locks inside fault_reply_thread —
            // the mandated order.
            let parked_queued =
                scheduler::with_tcb_mut(target_idx, |tcb| tcb.state == ThreadState::Faulted)
                    .unwrap_or(false);
            if parked_queued {
                crate::cap::space::remove_thread_from_ipc_queues(target_idx);
            }

            match scheduler::fault_reply_thread(target_idx, frame.rsi, restart_entry, fault_patch) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_FAULT_REPLY: {}", err);
                    u64::MAX
                }
            }
        }
        SYS_VSPACE_CREATE => {
            // No arguments required — creates a fresh VSpace with kernel mappings.
            // Returns: PML4 physical address (used as vspace_root in tcb_configure).
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_VSPACE_CREATE: {}", err);
                    return u64::MAX;
                }
            };
            let color = crate::sched::scheduler::current_thread_cache_color();
            match crate::mm::vmm::create_new_vspace(color) {
                Some(pml4_phys) => {
                    // C2-N1: a live VSpace MUST be registered — an
                    // untracked one lets frame reclaim free pages it
                    // still maps. On a full registry OR a per-owner
                    // quota breach (L13-T3: one CSpace may not starve
                    // the shared 128-slot registry), tear the new
                    // VSpace back down instead of succeeding.
                    if !register_created_vspace(pml4_phys, caller_root) {
                        crate::serial_println!(
                            "[SYSCALL] SYS_VSPACE_CREATE: VSpace registry full or owner quota reached"
                        );
                        let _ = crate::mm::vmm::destroy_vspace(pml4_phys);
                        return u64::MAX;
                    }
                    pml4_phys.as_u64()
                }
                None => {
                    crate::serial_println!("[SYSCALL] SYS_VSPACE_CREATE: out of memory");
                    u64::MAX
                }
            }
        }
        SYS_VSPACE_MAP_FRAME => {
            // RDI = frame CPtr
            // RSI = target VSpace PML4 phys address (from SYS_VSPACE_CREATE)
            // RDX = user vaddr to map at
            // R10 = map flags (FRAME_MAP_WRITE, FRAME_MAP_EXEC)
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_VSPACE_MAP_FRAME: {}", err);
                    return u64::MAX;
                }
            };
            let frame_cap = match lookup_cptr(frame.rdi) {
                Ok(cap)
                    if (cap.cap_type == CapType::Frame || cap.cap_type == CapType::IoMem)
                        && cap.has_right(CapRights::WRITE) =>
                {
                    cap
                }
                Ok(_) => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_VSPACE_MAP_FRAME: capability is not a Frame or IoMem cap with WRITE rights"
                    );
                    return u64::MAX;
                }
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_VSPACE_MAP_FRAME: {}", err);
                    return u64::MAX;
                }
            };

            // If RSI == 0, use the caller's own VSpace (from TCB)
            let target_vspace = if frame.rsi == 0 {
                match scheduler::current_thread_idx() {
                    Some(idx) => match scheduler::with_tcb_mut(idx, |tcb| tcb.vspace_root) {
                        Some(root) if root != PhysAddr::ZERO => root,
                        _ => {
                            crate::serial_println!(
                                "[SYSCALL] SYS_VSPACE_MAP_FRAME: caller has no VSpace root"
                            );
                            return u64::MAX;
                        }
                    },
                    None => {
                        crate::serial_println!("[SYSCALL] SYS_VSPACE_MAP_FRAME: no current thread");
                        return u64::MAX;
                    }
                }
            } else {
                match decode_vspace_root_for_caller(frame.rsi, caller_root) {
                    Ok(v) => v,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_VSPACE_MAP_FRAME: {}", err);
                        return u64::MAX;
                    }
                }
            };

            let user_vaddr = frame.rdx;
            if user_vaddr == 0 || user_vaddr > USER_CANONICAL_TOP || user_vaddr >= DIRECT_MAP_OFFSET
            {
                crate::serial_println!("[SYSCALL] SYS_VSPACE_MAP_FRAME: vaddr outside user range");
                return u64::MAX;
            }
            if (user_vaddr & 0xFFF) != 0 {
                crate::serial_println!("[SYSCALL] SYS_VSPACE_MAP_FRAME: vaddr not page-aligned");
                return u64::MAX;
            }

            let map_flags = frame.r10;
            // Decode through the shared frame-map gate (same as
            // SYS_FRAME_MAP/SYS_FRAME_PROTECT): rejects unknown bits,
            // enforces W^X, requires READ on the cap for any readable
            // mapping, WRITE for a writable one, and — the gap closed
            // here — EXECUTE on the cap for an executable mapping. The
            // inline decoder it replaces honored FRAME_MAP_EXEC without
            // ever consulting the cap's EXECUTE right, so a rights-reduced
            // (e.g. minted R|W) Frame cap could still mint an executable
            // PTE.
            let pte_flags = match decode_frame_page_flags(&frame_cap, map_flags) {
                Ok(flags) => flags,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_VSPACE_MAP_FRAME: {}", err);
                    return u64::MAX;
                }
            };

            let mapped = crate::cap::space::with_frame_mut(&frame_cap, |frame_obj| {
                if frame_obj.size_bits() != FRAME_OBJECT_SIZE_BITS_4K {
                    return Err("unsupported frame object size");
                }
                if frame_obj.owner_cspace_root() != caller_root
                    && !frame_cap.has_right(CapRights::REVOKE)
                {
                    return Err("frame mapping across CSpace roots requires REVOKE share right");
                }

                let frame_phys = frame_obj.phys_base();
                let is_ram =
                    crate::cap::space::is_address_in_usable_ram(frame_phys.as_u64(), PAGE_SIZE);
                if is_ram {
                    if frame_cap.cap_type != CapType::Frame {
                        return Err("RAM page must be mapped with Frame cap");
                    }
                } else {
                    if frame_cap.cap_type != CapType::IoMem {
                        return Err("MMIO page must be mapped with IoMem cap");
                    }
                }

                if frame_obj
                    .mappings()
                    .iter()
                    .flatten()
                    .any(|m| m.vspace_root == target_vspace && m.user_vaddr == user_vaddr)
                {
                    return Err("frame already mapped at target virtual address");
                }
                // SEC-15: same full-table gate as SYS_FRAME_MAP — an
                // unrecorded PTE would be invisible to unmap and reclaim.
                if frame_obj.mappings_table_full() {
                    return Err("frame mapping table full");
                }

                // L13-2: pin the target VSpace across translate+map -
                // `target_vspace` may name a foreign VSpace whose owner
                // can die mid-call; without the claim an owner-death
                // sweep could free the PML4 the walk is reading.
                if !crate::mm::vmm::pin_vspace_walk(target_vspace) {
                    return Err("target VSpace is dead or tearing down");
                }
                let mut vmm = PageTableManager::new_for_process(target_vspace);
                if vmm.translate(VirtAddr::new(user_vaddr)).is_some() {
                    crate::mm::vmm::unpin_vspace_walk(target_vspace);
                    return Err("virtual address already mapped");
                }

                // Adjust pte_flags for MMIO if not RAM
                let mut final_pte_flags = pte_flags;
                if !is_ram {
                    if (map_flags & FRAME_MAP_WC) != 0 {
                        final_pte_flags = final_pte_flags | PageFlags::PAT;
                    } else {
                        final_pte_flags =
                            final_pte_flags | PageFlags::NO_CACHE | PageFlags::WRITE_THROUGH;
                    }
                }

                match vmm.map_page(VirtAddr::new(user_vaddr), frame_phys, final_pte_flags) {
                    Ok(()) => {}
                    Err(crate::mm::vmm::MapError::Refused(_)) => {
                        crate::mm::vmm::unpin_vspace_walk(target_vspace);
                        return Err("page table allocation failed");
                    }
                    Err(crate::mm::vmm::MapError::ShootdownFailed(err)) => {
                        // Leaf rolled back inside map_page; the frame is
                        // cap-owned so nothing else must release it —
                        // refuse with the pin released.
                        crate::serial_println!(
                            "[SYSCALL] SYS_VSPACE_MAP_FRAME: TLB shootdown failed ({:?}); mapping rolled back",
                            err
                        );
                        crate::mm::vmm::unpin_vspace_walk(target_vspace);
                        return Err("TLB shootdown failed; mapping rolled back");
                    }
                }
                if !frame_obj.add_mapping(target_vspace, user_vaddr, map_flags, caller_root) {
                    // Unreachable (capacity proven above under the same
                    // CAP_SPACE hold) — roll back while the walk pin is
                    // still held rather than strand an untracked PTE.
                    let _ = vmm.unmap_page(VirtAddr::new(user_vaddr));
                    crate::mm::vmm::unpin_vspace_walk(target_vspace);
                    return Err("frame mapping table full");
                }
                crate::mm::vmm::unpin_vspace_walk(target_vspace);

                Ok(())
            });

            match mapped {
                Some(Ok(())) => 0,
                Some(Err(err)) => {
                    crate::serial_println!("[SYSCALL] SYS_VSPACE_MAP_FRAME: {}", err);
                    u64::MAX
                }
                None => {
                    crate::serial_println!("[SYSCALL] SYS_VSPACE_MAP_FRAME: invalid frame object");
                    u64::MAX
                }
            }
        }
        SYS_VSPACE_DESTROY => {
            // RDI = target VSpace PML4 phys address (from SYS_VSPACE_CREATE).
            // Owner-exact teardown (LANE-09 SpawnGuard residual): the
            // caller's CSpace root must still own the CREATED_VSPACES
            // record — an agent reclaims only the address spaces it
            // created. Callers run this AFTER their cap revokes unmapped
            // the leaf frames: `unmap_frame_translations` pins the live
            // record while it walks each PTE, so destroying first would
            // strand every leaf as a RETAINED orphan. Refusals (record
            // released, owner mismatch, active-CPU affinity, mid-destroy,
            // walk-pinned, active self) leave the VSpace fully intact.
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_VSPACE_DESTROY: {}", err);
                    return u64::MAX;
                }
            };
            let root = match parse_vspace_root(frame.rdi) {
                Ok(root) => root,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_VSPACE_DESTROY: {}", err);
                    return u64::MAX;
                }
            };
            match crate::mm::vmm::destroy_vspace_owned(root, caller_root) {
                Ok(_) => 0,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_VSPACE_DESTROY: {}", err);
                    u64::MAX
                }
            }
        }
        SYS_IOPORT_ENABLE => {
            // RDI = TCB CPtr of target thread
            // RSI = IoPort capability CPtr
            let tcb_cap = match lookup_typed_cptr(frame.rdi, CapType::Tcb, CapRights::WRITE) {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_IOPORT_ENABLE: TCB lookup failed: {}",
                        err
                    );
                    return u64::MAX;
                }
            };
            let ioport_cap = match lookup_typed_cptr(frame.rsi, CapType::IoPort, CapRights::READ) {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_IOPORT_ENABLE: IoPort cap lookup failed: {}",
                        err
                    );
                    return u64::MAX;
                }
            };

            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_IOPORT_ENABLE: {}", err);
                    return u64::MAX;
                }
            };
            let target_idx = match bound_tcb_thread_idx(&tcb_cap) {
                Ok(idx) => idx,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_IOPORT_ENABLE: {}", err);
                    return u64::MAX;
                }
            };
            let target_root = match thread_cspace_root_handle(target_idx) {
                Ok(root) => root,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_IOPORT_ENABLE: {}", err);
                    return u64::MAX;
                }
            };
            if let Err(err) = ensure_tcb_target_isolation(caller_root, target_root, &tcb_cap) {
                crate::serial_println!("[SYSCALL] SYS_IOPORT_ENABLE: {}", err);
                return u64::MAX;
            }

            // object_ref packs (end << 16) | start; each `& 0xFFFF` field is
            // exactly 16 bits, so these conversions cannot fail. They are
            // still checked (L15): the blanket ban on `as`-narrowing in this
            // module leaves no room for a mask to drift and silently
            // reintroduce truncation. Range sanity is enforced upstream —
            // Capability::mint only narrows within the parent's span and the
            // root IoPort cap spans 0..=0xFFFF.
            let start = match u16::try_from(ioport_cap.object_ref & 0xFFFF) {
                Ok(v) => v,
                Err(_) => return u64::MAX,
            };
            let end = match u16::try_from((ioport_cap.object_ref >> 16) & 0xFFFF) {
                Ok(v) => v,
                Err(_) => return u64::MAX,
            };

            let result = scheduler::with_tcb_mut(target_idx, |tcb| {
                let mut found_empty = None;
                for i in 0..4 {
                    let (s, e) = tcb.allowed_io_ranges[i];
                    if s == start && e == end {
                        return Ok(());
                    }
                    if s == 0 && e == 0 && found_empty.is_none() {
                        found_empty = Some(i);
                    }
                }
                if let Some(i) = found_empty {
                    tcb.allowed_io_ranges[i] = (start, end);
                    Ok(())
                } else {
                    Err("no free allowed_io_ranges slots in TCB")
                }
            });

            match result {
                Some(Ok(())) => {
                    let current_idx = scheduler::current_thread_idx();
                    if current_idx == Some(target_idx) {
                        for port in start..=end {
                            crate::arch::x86_64::tss::enable_io_port(port);
                        }
                    }
                    0
                }
                Some(Err(err)) => {
                    crate::serial_println!("[SYSCALL] SYS_IOPORT_ENABLE: {}", err);
                    u64::MAX
                }
                None => {
                    crate::serial_println!("[SYSCALL] SYS_IOPORT_ENABLE: TCB not found");
                    u64::MAX
                }
            }
        }
        SYS_INTERRUPT_BIND => {
            // RDI = Interrupt capability CPtr
            // RSI = Notification capability CPtr
            // RDX = badge
            let interrupt_cap =
                match lookup_typed_cptr(frame.rdi, CapType::Interrupt, CapRights::READ) {
                    Ok(cap) => cap,
                    Err(err) => {
                        crate::serial_println!(
                            "[SYSCALL] SYS_INTERRUPT_BIND: Interrupt cap lookup failed: {}",
                            err
                        );
                        return u64::MAX;
                    }
                };
            let notification_cap =
                match lookup_typed_cptr(frame.rsi, CapType::Notification, CapRights::WRITE) {
                    Ok(cap) => cap,
                    Err(err) => {
                        crate::serial_println!(
                            "[SYSCALL] SYS_INTERRUPT_BIND: Notification cap lookup failed: {}",
                            err
                        );
                        return u64::MAX;
                    }
                };

            // object_ref packs a (end << 16) | start IRQ range. Under the
            // mint-containment invariant every Interrupt cap derives from
            // the root range 0..=0xFF via Capability::mint, which refuses
            // a child outside the parent span (Interrupt is not retypable —
            // validate_retype_request's allowlist). The narrowing is still
            // checked, not assumed: a start above 0xFF would silently wrap
            // `as u8` (e.g. 0x100 → IRQ 0) and bind a line this cap does
            // not authorize — fail closed instead.
            let irq = match u8::try_from(interrupt_cap.object_ref & 0xFFFF) {
                Ok(irq) => irq,
                Err(_) => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_INTERRUPT_BIND: IRQ range start out of range"
                    );
                    return u64::MAX;
                }
            };
            let badge = frame.rdx;

            // Lane-08 IRQ stage-1: is this IRQ a claimed message-signalled
            // token? MSI-X deliveries write straight to the LAPIC — there is
            // no IOAPIC redirection entry behind the token, so the GSI-range
            // check and the `configure_irq` below are both skipped for it.
            // The token still occupies a BOUND_INTERRUPTS slot: that is the
            // registry `trigger_hardware_interrupt` consults on vector
            // dispatch, and the notification/badge semantics are identical
            // either way.
            let delivery = if irq_is_msix(irq) {
                IrqDelivery::Msix
            } else {
                // The Interrupt cap encodes a 0..=255 source range; only values
                // the I/O APIC actually implements may reach its register window
                // (an out-of-range index wraps the u8 `2*irq` select arithmetic).
                if !crate::arch::x86_64::ioapic::irq_in_range(irq) {
                    crate::serial_println!(
                        "[SYSCALL] SYS_INTERRUPT_BIND: IRQ {} not implemented by the I/O APIC",
                        irq
                    );
                    return u64::MAX;
                }
                IrqDelivery::IoApic
            };

            let mut registry = BOUND_INTERRUPTS.lock();
            for slot in registry.iter() {
                if let Some(bound) = slot {
                    if bound.irq == irq {
                        crate::serial_println!(
                            "[SYSCALL] SYS_INTERRUPT_BIND: IRQ {} is already bound",
                            irq
                        );
                        return u64::MAX;
                    }
                }
            }

            let mut bound_ok = false;
            for slot in registry.iter_mut() {
                if slot.is_none() {
                    *slot = Some(BoundInterrupt {
                        irq,
                        notification: notification_cap.clone(),
                        badge,
                        delivery,
                    });
                    bound_ok = true;
                    break;
                }
            }

            if bound_ok {
                match delivery {
                    IrqDelivery::Msix => {
                        // Message-signalled: the table entry was programmed
                        // at provisioning time and the vector arrives via the
                        // LAPIC — nothing to configure. A stray RTE write
                        // here would arm a GSI the device never uses.
                    }
                    IrqDelivery::IoApic => {
                        // IRQ_BASE + irq must stay a valid IDT vector — irq is
                        // already bounded to <= 0x7F by irq_in_range, so the add
                        // cannot wrap, but keep the checked form explicit.
                        let Some(vector) =
                            crate::arch::x86_64::pic::IRQ_BASE.checked_add(irq)
                        else {
                            crate::serial_println!(
                                "[SYSCALL] SYS_INTERRUPT_BIND: IRQ {} has no allocatable vector",
                                irq
                            );
                            return u64::MAX;
                        };
                        crate::arch::x86_64::ioapic::configure_irq(irq, vector, 0, true);
                    }
                }

                crate::serial_println!(
                    "[SYSCALL] SYS_INTERRUPT_BIND: Bound IRQ {} ({:?}) to Notification {} with badge {:#x}",
                    irq,
                    delivery,
                    notification_cap.object_ref,
                    badge
                );
                0
            } else {
                crate::serial_println!(
                    "[SYSCALL] SYS_INTERRUPT_BIND: BOUND_INTERRUPTS registry full"
                );
                u64::MAX
            }
        }
        SYS_CALL => {
            let endpoint_cap =
                match lookup_typed_cptr(frame.rdi, CapType::Endpoint, CapRights::WRITE) {
                    Ok(cap) => cap,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_CALL: {}", err);
                        return u64::MAX;
                    }
                };

            let sender_idx = match scheduler::current_thread_idx() {
                Some(idx) => idx,
                None => {
                    crate::serial_println!("[SYSCALL] SYS_CALL: no current thread");
                    return u64::MAX;
                }
            };
            let Some(sender_tid) = thread_tid(sender_idx) else {
                return u64::MAX;
            };

            let extra_words = match usize::try_from(frame.r10) {
                Ok(v) => v,
                Err(_) => {
                    crate::serial_println!("[SYSCALL] SYS_CALL: extra_words out of usize range");
                    return u64::MAX;
                }
            };
            if extra_words > 7 {
                crate::serial_println!("[SYSCALL] SYS_CALL: extra_words must be <= 7");
                return u64::MAX;
            }

            let mut msg = MessageRegisters::one_word(frame.rdx, frame.rsi);
            if extra_words > 0 {
                if frame.r8 == 0 {
                    crate::serial_println!("[SYSCALL] SYS_CALL: extra words pointer is null");
                    return u64::MAX;
                }
                let dst_words = &mut msg.words[1..(1 + extra_words)];
                let dst_bytes = unsafe {
                    core::slice::from_raw_parts_mut(
                        dst_words.as_mut_ptr().cast::<u8>(),
                        core::mem::size_of::<u64>() * extra_words,
                    )
                };
                if let Err(err) = crate::mm::usercopy::copy_from_user(frame.r8, dst_bytes) {
                    crate::serial_println!("[SYSCALL] SYS_CALL: {}", err);
                    return u64::MAX;
                }
                msg.info.length = 1 + extra_words;
            }

            let extra_caps = match usize::try_from(frame.r9) {
                Ok(v) => v,
                Err(_) => {
                    crate::serial_println!("[SYSCALL] SYS_CALL: extra_caps out of usize range");
                    return u64::MAX;
                }
            };
            if extra_caps > 0 {
                let root = match current_cspace_root() {
                    Ok(cap) => cap,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_CALL: {}", err);
                        return u64::MAX;
                    }
                };
                match resolve_send_caps(&root, extra_caps, frame.r12) {
                    Ok(caps) => {
                        msg.cap_transfer = caps;
                        msg.info.extra_caps = extra_caps;
                    }
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_CALL: {}", err);
                        return u64::MAX;
                    }
                }
            }

            // L03-IPC (stale-frame drop): bounded stale-pop retry — same
            // contract as SYS_SEND/SYS_RECV — extended with the wait-identity
            // check. A queued receiver entered the wait inside SYS_RECV or
            // SYS_REPLY_RECV, so a popped waiter whose saved frame decodes
            // anything else is RESIDUAL linkage: its wait already ended on a
            // different edge (timeout purge losing the pop race, a stale
            // wake, a same-generation re-block into a reply wait) and the
            // intrusive link was never removed. The pop consumed the link —
            // a residual entry is DROPPED here, never requeued: re-linking
            // cycled it back to the head where it fronted — and failed —
            // every later SYS_CALL ("stale receiver frame" spam; the storage
            // profile's "registry lookup failed" against a live registry).
            // The waiter's real wait completes on its own edge (reply link,
            // armed deadline); dropping this link strands nothing.
            // L03-IPC: the whole rendezvous attempt is retryable — a
            // receiver popped by the fallback `ep.send` (queued between the
            // drain loop's last None and the send attempt) is handed back to
            // the top, where the validated pop loop consumes it through the
            // same delivery path. Post-pop transition failures also retry
            // against the next waiter rather than failing on a dead slot.
            let mut stale_pops = 0usize;
            'rendezvous: loop {
                let receiver = loop {
                    let popped =
                        crate::cap::space::with_endpoint_mut(&endpoint_cap, |ep| ep.pop_recv())
                            .flatten();
                    let Some(peer) = popped else { break None };
                    // T4c.2 + wait-identity: revalidate the popped receiver AND
                    // read its saved frame in the same TCB hold — generation,
                    // !dying, !timed_out, still BlockedOnReceive, no committed
                    // delivery pending, and a frame that still decodes the
                    // receive syscall that queued it. Lane-04 diagnostic: a
                    // stale pop additionally emits a bounded reason-tagged
                    // record (r: 1=slot 2=noframe 3=frame-decode) so a repeated
                    // same-slot verdict proves durable-vs-transient residue.
                    let snap = scheduler::with_tcb_mut(peer.idx, |tcb| {
                        let reason: u8;
                        let mut fr_rax = u64::MAX;
                        let mut fr_rip = u64::MAX;
                        let mut fr_rsi = u64::MAX;
                        if tcb.generation != peer.generation
                            || tcb.dying
                            || tcb.ipc_timed_out
                            || tcb.state != ThreadState::BlockedOnReceive
                            || tcb.pending_ipc.is_some()
                        {
                            reason = 1;
                        } else if tcb.syscall_frame == 0 {
                            reason = 2;
                        } else {
                            let rx_frame = unsafe { &*(tcb.syscall_frame as *const SyscallFrame) };
                            fr_rax = rx_frame.rax;
                            fr_rip = rx_frame.user_rip;
                            fr_rsi = rx_frame.rsi;
                            if !crate::sched::placement::recv_wait_frame_live(
                                Some(rx_frame.rax),
                                SYS_RECV,
                                SYS_REPLY_RECV,
                            ) {
                                reason = 3;
                            } else {
                                return Some((tcb.is_migrating, tcb.syscall_frame, rx_frame.rax));
                            }
                        }
                        if stale_pops < 8 || stale_pops % 64 == 0 {
                            crate::serial_println!(
                                "[L04-DIAG] recv-stale pop#{} sender={} idx={} r={} gen{}->{} dying={} tmo={} st={:?} pend={} rt={:?} act={:?} migr={} pv={:?} nx={:?} sf={:#x} fr(rax={} rsi={} rip={:#x})",
                                stale_pops + 1,
                                sender_idx,
                                peer.idx,
                                reason,
                                peer.generation,
                                tcb.generation,
                                tcb.dying,
                                tcb.ipc_timed_out,
                                tcb.state,
                                tcb.pending_ipc.is_some(),
                                (tcb.reply_thread, tcb.reply_server),
                                tcb.active_on_cpu,
                                tcb.is_migrating,
                                tcb.prev_blocked,
                                tcb.next_blocked,
                                tcb.syscall_frame,
                                fr_rax,
                                fr_rsi,
                                fr_rip

                            );
                        }
                        None
                    })
                    .flatten();
                    match snap {
                        Some(s) => break Some((peer, s)),
                        None => {
                            stale_pops += 1;
                            // Orphaned-wait repair: a link naming a waiter that
                            // is STILL BlockedOnReceive was this wait's only
                            // queue entry — dropping it strands a live block
                            // with no remaining wake edge (every later sender
                            // finds an empty recv queue and times out; the
                            // storage-d2 "registry lookup timed out" wedge).
                            // The stale verdict came from wait-instance residue
                            // or a mid-transition window, not from the wait
                            // being over — so the correct action is to put the
                            // consumed link BACK, never to wake the waiter:
                            // waking a thread whose state reads BlockedOnReceive
                            // but whose deferred switch-out is still in flight
                            // resumes it through a frame that was never written
                            // (observed: 2/2 error-wakes followed immediately by
                            // the storage-d2 rip=0). A relinked wait completes
                            // on its own edges — transient residue clears when
                            // the waiter finishes re-arming, pending_ipc implies
                            // a delivery wake already in flight, ipc_timed_out
                            // is woken by the deferred purge — and a link that
                            // turns out residual after all is dropped by the
                            // next sender's pop. Dead verdicts (gen mismatch /
                            // dying / no longer blocked) still take the plain
                            // drop — re-linking those was the head-of-line
                            // poison.
                            // L04 RCA: the frame gate is what makes the relink
                            // safe — a popped waiter whose saved frame no longer
                            // decodes SYS_RECV/SYS_REPLY_RECV (wiped
                            // kernel_stack_top-0x80 frame: rax=0/rsi=0/rip=0)
                            // is NOT serviceable; a generation+state-only check
                            // re-linked exactly those, and every later sender
                            // re-popped the same frame-dead head to the retry
                            // bound (the durable "Failed to register!" poison).
                            // L15-IPC (wake-free stale-pop repair): relink only
                            // through the strict helper — never unblock here. —
                            // it re-proves same-generation + still-BlockedOnReceive
                            // + !timed_out + no pending delivery + clean links +
                            // a frame still decoding the receive verb, so a live
                            // wait is restored and a dead/residual one is dropped.
                            if requeue_ipc_receiver(&endpoint_cap, peer) {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_CALL: stale receiver slot {} was a live wait — link restored (pop #{})",
                                    peer.idx,
                                    stale_pops
                                );
                            } else {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_CALL: dropped stale receiver slot {} (pop #{})",
                                    peer.idx,
                                    stale_pops
                                );
                            }
                            if stale_pops > scheduler::MAX_THREADS {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_CALL: stale-pop retry bound exceeded"
                                );
                                return u64::MAX;
                            }
                        }
                    }
                };

                if let Some((
                    receiver @ crate::ipc::endpoint::PoppedPeer {
                        idx: rx_idx,
                        generation: rx_gen,
                    },
                    (rx_migrating, rx_frame_addr, rx_syscall),
                )) = receiver
                {
                    // 'rendezvous loop body
                    if rx_migrating {
                        // A migrating waiter IS a live receive waiter — requeue
                        // it through the gen+state+frame-gated helper; no caller
                        // is queued and no reply wait exists yet.
                        if !requeue_ipc_receiver(&endpoint_cap, receiver) {
                            crate::serial_println!(
                                "[SYSCALL] SYS_CALL: failed to requeue receiver"
                            );
                        }
                        break 'rendezvous u64::MAX;
                    }

                    // The loop proved rx_frame_addr != 0 and rx_syscall ∈
                    // {SYS_RECV, SYS_REPLY_RECV}; each arm re-verifies the frame
                    // pointer under its own TCB hold before touching it.
                    if rx_syscall == SYS_RECV {
                        // For SYS_RECV, we must deliver via pending_ipc because SYS_RECV resumption path
                        // expects to pull the message from pending_ipc.
                        // IPC-CC: caps deposited inside the store commit
                        // (see SYS_SEND): a refused store leaves no caps in
                        // the stale receiver before the retry.
                        let deposit = deposit_received_caps_at_commit(rx_idx, &msg, |cap_slots, cap_count| {
                        let cap_slots = *cap_slots;
                        let stored = scheduler::with_tcb_mut(rx_idx, |tcb| {
                            if tcb.generation != rx_gen
                                || tcb.state != ThreadState::BlockedOnReceive
                                || tcb.dying
                                || tcb.ipc_timed_out
                                || tcb.pending_ipc.is_some()
                                || tcb.syscall_frame != rx_frame_addr
                            {
                                return false;
                            }
                            let rx_frame = unsafe { &*(tcb.syscall_frame as *const SyscallFrame) };
                            if rx_frame.rax != SYS_RECV {
                                return false;
                            }
                            tcb.reply_thread = Some(sender_idx);
                            tcb.set_pending_ipc(PendingIpc {
                                sender_idx,
                                sender_tid,
                                message: msg.clone(),
                                cap_slots,
                                cap_count,
                            });
                            true
                        });
                        (stored == Some(true), stored)
                        });
                        let stored = match deposit {
                            Ok(stored) => stored,
                            Err(err) => {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_CALL: capability transfer rejected: {}",
                                    err
                                );
                                if !requeue_ipc_receiver(&endpoint_cap, receiver) {
                                    crate::serial_println!(
                                        "[SYSCALL] SYS_CALL: failed to requeue receiver"
                                    );
                                }
                                return u64::MAX;
                            }
                        };
                        if stored != Some(true) {
                            // The popped receiver transitioned between the
                            // pop-loop validation and this store — its wait
                            // ended on another edge. Already unlinked: relink
                            // a still-live wait (strict helper gates residue),
                            // drop a dead one, then retry the next waiter.
                            let _ = requeue_ipc_receiver(&endpoint_cap, receiver);
                            stale_pops += 1;
                            crate::serial_println!(
                                "[SYSCALL] SYS_CALL: receiver {} changed before pending store, dropping (pop #{})",
                                rx_idx,
                                stale_pops
                            );
                            if stale_pops > scheduler::MAX_THREADS {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_CALL: stale-pop retry bound exceeded"
                                );
                                return u64::MAX;
                            }
                            continue 'rendezvous;
                        }
                        // PLAN-PHASE10 10.1 (review-by-boot): the arch fastpath
                        // pairs BOTH reply-chain links; the slowpath delivery set
                        // only the receiver's — a slowpath REPLY_RECV's T4c.3
                        // revalidation could never validate this caller.
                        //
                        // Liveness: publish the reply link AND the reply-wait
                        // state atomically BEFORE waking the receiver. If a
                        // preemption landed between unblock_thread and
                        // block_current, the server could reply while this
                        // caller was still Running — the T4c.3 revalidation
                        // dropped that reply ("not waiting for server") and the
                        // next request clobbered the re-armed target, wedging
                        // the caller in reply-wait forever. With the state
                        // pre-set, an early reply instead turns this caller
                        // Ready so block_current below becomes a no-op.
                        scheduler::with_tcb_mut(sender_idx, |tcb| {
                            tcb.begin_ipc_wait();
                            crate::ipc::reply_wait::begin(
                                &mut tcb.state,
                                &mut tcb.reply_server,
                                rx_idx,
                            );
                        });
                        // L07 dead-endpoint: the server may have been
                        // deleted between the pending store above and this
                        // publish — the delete sweep only sees links that
                        // are already published. Re-validate before
                        // blocking: a dead or recycled server means the
                        // reply can never arrive; fail boundedly instead.
                        let server_live = scheduler::with_tcb_mut(rx_idx, |tcb| {
                            tcb.generation == rx_gen
                                && !tcb.dying
                                && tcb.reply_thread == Some(sender_idx)
                        })
                        .unwrap_or(false);
                        if !server_live {
                            scheduler::with_tcb_mut(sender_idx, |tcb| {
                                tcb.reply_server = None;
                                tcb.state = ThreadState::Running;
                            });
                            return SYS_ERR_IPC_PEER_DEAD;
                        }
                        if !arm_ipc_timeout_from_frame(frame) {
                            // The reply-wait pairing was already published
                            // (state + reply_thread) — roll it back exactly
                            // like the PEER_DEAD arm above before refusing.
                            // IPC-LR: roll back the CALLER-side pin
                            // (`reply_server`); `reply_thread` is this
                            // thread's own server-side obligation to a
                            // different client and must survive.
                            scheduler::with_tcb_mut(sender_idx, |tcb| {
                                tcb.reply_server = None;
                                tcb.state = ThreadState::Running;
                            });
                            return SYS_ERR_TIMER_EXHAUSTED;
                        }
                        // C2-D3 (feature `pi-inheritance`): the caller now
                        // reply-waits on the receiver — publish the donation.
                        #[cfg(feature = "pi-inheritance")]
                        scheduler::pi_note_reply_wait(sender_idx, rx_idx);
                        // L03-IPC (dequeue→wake sweep): generation-pinned
                        // wake; the installed pending_ipc is the
                        // wait-instance pin.
                        scheduler::unblock_thread_at(rx_idx, Some(rx_gen), |e| {
                            e.tcb.state == ThreadState::BlockedOnReceive
                                && e.tcb.pending_ipc.is_some()
                        });
                        scheduler::block_current(ThreadState::BlockedOnReceive);
                        if ipc_timed_out() {
                            return SYS_ERR_IPC_TIMEOUT;
                        }
                        break 'rendezvous unsafe { core::ptr::read_volatile(&frame.rax) };
                    } else {
                        // Loop invariant: rx_syscall == SYS_REPLY_RECV.
                        // Fastpath direct copy for SYS_REPLY_RECV
                        // IPC-CC: caps deposited inside the frame-write
                        // commit (see SYS_SEND).
                        let deposit = deposit_received_caps_at_commit(rx_idx, &msg, |cap_slots, cap_count| {
                        let cap_slots = *cap_slots;
                        // T5: all peer SyscallFrame writes and the user copy must run
                        // while we hold the peer's THREADS lock. L15-IPC: a
                        // waiter already judged timed-out is refused too --
                        // its resume abandons whatever this frame write and
                        // reply pairing would commit.
                        let frame_result = scheduler::with_tcb_mut(rx_idx, |tcb| {
                            if tcb.generation != rx_gen
                                || tcb.state != ThreadState::BlockedOnReceive
                                || tcb.dying
                                || tcb.ipc_timed_out
                                || tcb.pending_ipc.is_some()
                            {
                                return None;
                            }
                            if tcb.syscall_frame != rx_frame_addr || tcb.syscall_frame == 0 {
                                return Some(false);
                            }
                            let rx_frame =
                                unsafe { &mut *(tcb.syscall_frame as *mut SyscallFrame) };
                            if rx_frame.rax != SYS_REPLY_RECV {
                                return Some(false);
                            }
                            let rx_vspace = tcb.vspace_root;
                            let rx_out_ptr = rx_frame.r14;
                            let mut copyout_failed = false;
                            if rx_out_ptr != 0 {
                                if rx_vspace != PhysAddr::ZERO {
                                    if let Err(err) = write_recv_output_to_vspace(
                                        rx_vspace, rx_out_ptr, sender_tid, &msg, &cap_slots,
                                        cap_count,
                                    ) {
                                        copyout_failed = true;
                                        crate::serial_println!(
                                            "[SYSCALL] SYS_CALL copy_to_user failed: {}",
                                            err
                                        );
                                    }
                                } else {
                                    copyout_failed = true;
                                    crate::serial_println!(
                                        "[SYSCALL] SYS_CALL copy_to_user failed: receiver has no VSpace"
                                    );
                                }
                            }

                            if copyout_failed {
                                // C3 (PLAN-PHASE9 9.1): message lost, deposited
                                // caps REMAIN (no rollback of a committed
                                // transfer) — the woken thread gets the typed
                                // error, never a success shape over an
                                // unwritten buffer.
                                rx_frame.rax = SYS_ERR_IPC_COPYOUT;
                            } else {
                                rx_frame.rdx = frame.rdx;
                                rx_frame.rsi = sender_tid;
                                rx_frame.rdi = endpoint_cap.badge;
                                rx_frame.rax = frame.rsi;

                                rx_frame.r8 = frame.r8;
                                rx_frame.r9 = cap_count as u64;
                                rx_frame.r10 = frame.r10;
                                if cap_count > 0 {
                                    rx_frame.r12 = cap_slots[0];
                                } else {
                                    rx_frame.r12 = 0;
                                }
                                rx_frame.r13 = frame.r13;
                                rx_frame.r14 = frame.r14;
                            }

                            // IPC-RR: the frame write is this receive wait's
                            // commit point (the `set_pending_ipc` twin for a
                            // REPLY_RECV waiter): disarm its deadline in this
                            // same hold — the gate above already refused a
                            // timed-out wait — so the delivered request can
                            // no longer be timed out and abandoned, and stamp
                            // the mark a mid-park `arm_ipc_timeout` consumes.
                            tcb.ipc_deadline = 0;
                            tcb.ipc_wait_committed = true;
                            tcb.reply_thread = Some(sender_idx);
                            Some(true)
                        });
                        (frame_result == Some(Some(true)), frame_result)
                        });
                        let frame_result = match deposit {
                            Ok(frame_result) => frame_result,
                            Err(err) => {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_CALL: capability transfer rejected: {}",
                                    err
                                );
                                if !requeue_ipc_receiver(&endpoint_cap, receiver) {
                                    crate::serial_println!(
                                        "[SYSCALL] SYS_CALL: failed to requeue receiver"
                                    );
                                }
                                return u64::MAX;
                            }
                        };

                        match frame_result {
                            Some(Some(true)) => {
                                // PLAN-PHASE10 10.1 (review-by-boot): pair the
                                // caller-side reply link (fastpath parity).
                                //
                                // Liveness: publish the reply link AND the
                                // reply-wait state atomically BEFORE waking the
                                // receiver. A preemption between unblock and
                                // block_current would otherwise let the reply
                                // see this caller still Running — T4c.3 drops
                                // it and the re-armed target is clobbered by
                                // the next request, wedging the caller in
                                // reply-wait forever. With the state pre-set,
                                // an early reply turns the caller Ready and
                                // block_current below becomes a no-op.
                                scheduler::with_tcb_mut(sender_idx, |tcb| {
                                    tcb.begin_ipc_wait();
                                    crate::ipc::reply_wait::begin(
                                        &mut tcb.state,
                                        &mut tcb.reply_server,
                                        rx_idx,
                                    );
                                });
                                // L07 dead-endpoint: the server may have
                                // been deleted between the frame store
                                // above and this publish — the delete
                                // sweep only sees links already published.
                                // Re-validate before blocking: a dead or
                                // recycled server means the reply can
                                // never arrive; fail boundedly instead.
                                let server_live =
                                    scheduler::with_tcb_mut(rx_idx, |tcb| {
                                        tcb.generation == rx_gen
                                            && !tcb.dying
                                            && tcb.reply_thread == Some(sender_idx)
                                    })
                                    .unwrap_or(false);
                                if !server_live {
                                    scheduler::with_tcb_mut(sender_idx, |tcb| {
                                        tcb.reply_server = None;
                                        tcb.state = ThreadState::Running;
                                    });
                                    return SYS_ERR_IPC_PEER_DEAD;
                                }
                                if !arm_ipc_timeout_from_frame(frame) {
                                    // Same rollback as the PEER_DEAD arm:
                                    // the published reply-wait pairing dies
                                    // with the refused wait.
                                    // IPC-LR: caller-side pin, not the
                                    // server-side `reply_thread` obligation.
                                    scheduler::with_tcb_mut(sender_idx, |tcb| {
                                        tcb.reply_server = None;
                                        tcb.state = ThreadState::Running;
                                    });
                                    return SYS_ERR_TIMER_EXHAUSTED;
                                }
                                // C2-D3 (feature `pi-inheritance`): the caller
                                // now reply-waits on the receiver — publish
                                // the donation.
                                #[cfg(feature = "pi-inheritance")]
                                scheduler::pi_note_reply_wait(sender_idx, rx_idx);
                                // L03-IPC (dequeue→wake sweep): the reply
                                // link installed inside frame_result is the
                                // wait-instance pin for this delivery arm.
                                scheduler::unblock_thread_at(rx_idx, Some(rx_gen), |e| {
                                    e.tcb.state == ThreadState::BlockedOnReceive
                                        && e.tcb.reply_thread == Some(sender_idx)
                                });
                                scheduler::block_current(ThreadState::BlockedOnReceive);
                                if ipc_timed_out() {
                                    return SYS_ERR_IPC_TIMEOUT;
                                }
                                break 'rendezvous unsafe { core::ptr::read_volatile(&frame.rax) };
                            }
                            Some(Some(false)) => {
                                // Frame went stale between pop validation and
                                // the write hold — the wait ended on another
                                // edge, or this is a live wait caught in a
                                // mid-transition window. The strict helper
                                // re-proves gen+state+frame before relinking,
                                // so a dead entry still takes the drop.
                                let _ = requeue_ipc_receiver(&endpoint_cap, receiver);
                                stale_pops += 1;
                                crate::serial_println!(
                                    "[SYSCALL] SYS_CALL: receiver frame stale before write, dropping (pop #{})",
                                    stale_pops
                                );
                                if stale_pops > scheduler::MAX_THREADS {
                                    crate::serial_println!(
                                        "[SYSCALL] SYS_CALL: stale-pop retry bound exceeded"
                                    );
                                    return u64::MAX;
                                }
                                continue 'rendezvous;
                            }
                            _ => {
                                // Slot reused / generation moved under us —
                                // relink a still-live same-generation wait
                                // (strict helper), else drop, then retry.
                                let _ = requeue_ipc_receiver(&endpoint_cap, receiver);
                                stale_pops += 1;
                                crate::serial_println!(
                                    "[SYSCALL] SYS_CALL: receiver slot {} reused before frame write, dropping (pop #{})",
                                    rx_idx,
                                    stale_pops
                                );
                                if stale_pops > scheduler::MAX_THREADS {
                                    crate::serial_println!(
                                        "[SYSCALL] SYS_CALL: stale-pop retry bound exceeded"
                                    );
                                    return u64::MAX;
                                }
                                continue 'rendezvous;
                            }
                        }
                    }
                } else {
                    let result = crate::cap::space::with_endpoint_mut(&endpoint_cap, |ep| {
                        let r = ep.send(sender_idx, msg.clone(), endpoint_cap.badge);
                        if matches!(r, SendResult::Blocked) {
                            // IPC-LR: mark the queued wait as a CALL in the
                            // SAME CAP_SPACE hold as the push — every pop
                            // takes CAP_SPACE, so no server can see this
                            // waiter without the mark. `ep.send` ran
                            // `begin_ipc_wait`, so a plain SEND or a
                            // fault-report park never carries it.
                            scheduler::with_tcb_mut(sender_idx, |tcb| {
                                tcb.ipc_call_queued = true;
                            });
                        }
                        r
                    });
                    match result {
                        Some(SendResult::Blocked) => {
                            break 'rendezvous ({
                                if !arm_ipc_timeout_from_frame(frame) {
                                    return SYS_ERR_TIMER_EXHAUSTED;
                                }
                                // IPC-LR: a server may already have paired
                                // this still-running caller (send wait ->
                                // reply wait); park in whichever wait the
                                // TCB holds now instead of clobbering the
                                // pairing back to BlockedOnSend.
                                scheduler::block_current_call_wait();
                                if ipc_timed_out() {
                                    return SYS_ERR_IPC_TIMEOUT;
                                }
                                // L15-IPC: consume a peer-side error wake —
                                // a receiver-side cap-deposit failure stages
                                // `pending_send_error`; returning `frame.rax`
                                // unread hands back the live syscall number
                                // and strands the error for the next wait.
                                let resumed_idx = match scheduler::current_thread_idx() {
                                    Some(idx) => idx,
                                    None => break 'rendezvous u64::MAX,
                                };
                                match scheduler::with_tcb_mut(resumed_idx, |tcb| {
                                    tcb.pending_send_error.take()
                                })
                                .flatten()
                                {
                                    Some(err) => err,
                                    None => unsafe { core::ptr::read_volatile(&frame.rax) },
                                }
                            });
                        }
                        Some(SendResult::Delivered { .. }) => {
                            // A receiver queued between the drain loop's last
                            // empty pop and this send attempt — send() already
                            // consumed the pop. Hand it back to the top of the
                            // outer loop: the validated pop path re-pops it and
                            // runs the normal delivery (deposit + reply edge +
                            // wake). Dropping it here would lose the receiver's
                            // wait entirely.
                            //
                            // Lane-A4 (soak RCA): `send()` UNLINKED the
                            // receiver (pop_recv), so it must be put back
                            // before the retry — previously the receipt was
                            // taken and discarded, the top-of-loop pop found
                            // an empty queue, this CALL re-sent and queued as
                            // a sender, and the receiver stayed
                            // BlockedOnReceive with no queue link and no wake
                            // edge forever (SMP-only: the receiver must park
                            // on another CPU inside this window). Observed as
                            // the registry wedge ("[REG] ... registry
                            // unreachable", every later lookup timing out;
                            // [WATCHDOG] t7 "registry" st=4 pb=- nb=-
                            // frame rax=SYS_RECV). Relink through the strict
                            // gen+state+frame-gated helper (wake-free, the
                            // same repair the pop loop uses); a receiver
                            // whose wait already ended is dropped by it.
                            let delivered = crate::cap::space::with_endpoint_mut(
                                &endpoint_cap,
                                |ep| ep.take_last_delivered(),
                            )
                            .flatten();
                            if let Some(peer) = delivered {
                                let _ = requeue_ipc_receiver(&endpoint_cap, peer);
                            }
                            continue 'rendezvous;
                        }
                        // L07: dead-latched endpoint — fail fast, never
                        // queue a dead letter.
                        Some(SendResult::PeerDead) => {
                            break 'rendezvous SYS_ERR_IPC_PEER_DEAD;
                        }
                        _ => {
                            crate::serial_println!("[SYSCALL] SYS_CALL: send failed");
                            break 'rendezvous u64::MAX;
                        }
                    }
                }
            }
        }
        SYS_REPLY_RECV => {
            // RDI = endpoint CPtr, RSI = word0, RDX = label, R8 = receive window
            let endpoint_cap =
                match lookup_typed_cptr(frame.rdi, CapType::Endpoint, CapRights::READ) {
                    Ok(cap) => cap,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_REPLY_RECV: {}", err);
                        return u64::MAX;
                    }
                };

            let recv_window = frame.r8;
            if recv_window != 0 {
                if recv_window % crate::mm::address::PAGE_SIZE != 0
                    || recv_window >= 0x8000_0000_0000
                {
                    crate::serial_println!(
                        "[SYSCALL] SYS_REPLY_RECV: invalid receive window {:#x}",
                        recv_window
                    );
                    return u64::MAX;
                }
            }

            // SEC-15: the chained-receive copyout consumes `frame.r14`
            // (rx_out_ptr) AFTER the reply commits, and its failure is only
            // logged — the message registers would still be delivered as a
            // success shape over an unwritten buffer. Validate up front,
            // exactly like SYS_RECV, so a bad out-pointer fails the call
            // before any state change. The asm fastpath already refuses
            // r14 != 0 precisely because this slowpath owns the contract.
            let out_ptr = frame.r14;
            if let Err(err) = crate::mm::usercopy::validate_optional_user_output(
                out_ptr,
                core::mem::size_of::<RecvOutput>(),
            ) {
                crate::serial_println!("[SYSCALL] SYS_REPLY_RECV: {}", err);
                return u64::MAX;
            }

            let server_idx = match scheduler::current_thread_idx() {
                Some(idx) => idx,
                None => {
                    crate::serial_println!("[SYSCALL] SYS_REPLY_RECV: no current thread");
                    return u64::MAX;
                }
            };

            // Lane-10 audit: same as SYS_RECV — the R8 receive window is
            // validated (fail-closed) but consumed by no delivery path; the
            // dead `ipc_receive_window` TCB store was removed.

            let extra_words = match usize::try_from(frame.r10) {
                Ok(v) => v,
                Err(_) => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_REPLY_RECV: extra_words out of usize range"
                    );
                    return u64::MAX;
                }
            };
            if extra_words > 0 {
                crate::serial_println!("[SYSCALL] SYS_REPLY_RECV: reply extra words unsupported");
                return u64::MAX;
            }

            let mut msg = MessageRegisters::one_word(frame.rdx, frame.rsi);
            // In SYS_REPLY_RECV, we just assume words[1] and words[2] come from registers directly if extra_words > 0,
            // or wait, where does libveridian put extra_words for SYS_REPLY_RECV?
            // Ah, looking at `ipc_reply_recv`, it doesn't pass a pointer to extra words, it's just passing `msg.info.length` in R10.
            // Wait, no, `ipc_reply_recv` puts `msg.words[1]` in `R9` and `msg.words[2]` in `R10`!
            // Wait, the new `ipc_reply_recv` passes:
            // R8 = window, R9 = extra_caps, R10 = extra_words, R12 = cap_transfer.
            // But where are the extra words passed? They aren't!
            // `ipc_reply_recv` doesn't pass `r8` (which was extra words pointer in `SYS_SEND`).
            // So if `extra_words` > 0, `SYS_REPLY_RECV` won't be able to get them because `R8` is used for `window` and no register points to the extra words array!
            // This is a bug in the new `ipc_reply_recv` signature compared to what the kernel expects for `SYS_SEND`.

            // For now, let's just ignore extra_words for SYS_REPLY_RECV, or maybe let it copy if we pass a pointer?
            // Actually, we can use `R10` for extra_words, `R9` for extra_caps, `R12` for `cap_transfer`, BUT we don't have a register for the extra words pointer `r8` because `r8` is used for the receive window!
            // Let's just NOT support extra_words for SYS_REPLY_RECV for now. Or, we can use R11? No, R11 is destroyed by syscall.
            // What if we don't need extra_words for SYS_REPLY_RECV? The reply is usually just OP_LOOKUP response (status OK, plus capability). Capability uses `R9` and `R12`.
            // So we don't need extra words for the reply! `word0` and `label` are enough.

            let extra_caps = match usize::try_from(frame.r9) {
                Ok(v) => v,
                Err(_) => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_REPLY_RECV: extra_caps out of usize range"
                    );
                    return u64::MAX;
                }
            };
            if extra_caps > 0 {
                let root = match current_cspace_root() {
                    Ok(cap) => cap,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_REPLY_RECV: {}", err);
                        return u64::MAX;
                    }
                };
                match resolve_send_caps(&root, extra_caps, frame.r12) {
                    Ok(caps) => {
                        msg.cap_transfer = caps;
                        msg.info.extra_caps = extra_caps;
                    }
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_REPLY_RECV: {}", err);
                        return u64::MAX;
                    }
                }
            }

            let reply_idx =
                scheduler::with_tcb_mut(server_idx, |tcb| tcb.reply_thread.take()).flatten();

            if let Some(tx_idx) = reply_idx {
                // T4c.3: revalidate the reply target before any deposit or
                // frame access. `reply_server == Some(server_idx)` proves the
                // client is still waiting for this server; `generation` is
                // captured now and re-checked before the frame is touched.
                let (tx_migrating, tx_gen, tx_ok) = match scheduler::with_tcb_mut(tx_idx, |tcb| {
                    // IPC-LR: a wait the timer already judged dead
                    // (`ipc_timed_out`, still BlockedOnReceive until the
                    // deferred purge wakes it) is NOT waiting — the
                    // reply must fail here, not be deposited and then
                    // drained silently by `take_ipc_timeout`.
                    if crate::ipc::reply_wait::reply_may_commit(
                        tcb.state,
                        tcb.reply_server,
                        server_idx,
                        tcb.ipc_timed_out,
                    ) {
                        Some((tcb.is_migrating, tcb.generation))
                    } else {
                        None
                    }
                }) {
                    Some(Some((m, g))) => (m, g, true),
                    _ => (false, 0, false),
                };

                if !tx_ok {
                    crate::serial_println!(
                        "[SYSCALL] SYS_REPLY_RECV: reply target {} not waiting for server",
                        tx_idx
                    );
                    // SEC-15: the pairing is DEAD -- the client left this
                    // reply wait (timed out, re-paired, or died) or never
                    // held it. `take()` already consumed the server's pin;
                    // re-publishing a dead pin makes every later
                    // SYS_REPLY_RECV take and fail the same entry while a
                    // live caller waits behind it. Drop it.
                    return u64::MAX;
                }

                if tx_migrating {
                    scheduler::with_tcb_mut(server_idx, |tcb| {
                        tcb.reply_thread = Some(tx_idx);
                    });
                    if !arm_ipc_timeout_from_frame(frame) {
                        // The re-published reply pin stays installed — it is
                        // the correct resting state for a deferred reply a
                        // retrying SYS_REPLY_RECV can still complete.
                        return SYS_ERR_TIMER_EXHAUSTED;
                    }
                    scheduler::block_current(ThreadState::BlockedOnReceive);
                    if ipc_timed_out() {
                        return SYS_ERR_IPC_TIMEOUT;
                    }
                    return unsafe { core::ptr::read_volatile(&frame.rax) };
                }

                let tx_frame_addr = scheduler::with_tcb_mut(tx_idx, |tcb| {
                    if tcb.generation == tx_gen && tcb.state == ThreadState::BlockedOnReceive {
                        tcb.syscall_frame
                    } else {
                        0
                    }
                })
                .unwrap_or(0);

                if tx_frame_addr == 0 {
                    // SEC-15 (wake-free): either the client slot turned over
                    // (dead pairing -- fall through and serve the queue) or
                    // the client is the SAME live reply wait caught
                    // mid-transition (`syscall_frame == 0` while its
                    // deferred switch-out save is in flight). Unblocking a
                    // mid-transition waiter resumes it through a frame that
                    // was never written -- the storage-d2 rip=0 -- so for
                    // the live case the correct repair is to restore the
                    // server's pin and let a later SYS_REPLY_RECV retry.
                    let still_ours = scheduler::with_tcb_mut(tx_idx, |tcb| {
                        tcb.generation == tx_gen
                            && crate::ipc::reply_wait::belongs_to(
                                tcb.state,
                                tcb.reply_server,
                                server_idx,
                            )
                    })
                    .unwrap_or(false);
                    if still_ours {
                        scheduler::with_tcb_mut(server_idx, |tcb| tcb.reply_thread = Some(tx_idx));
                        return u64::MAX;
                    }
                }

                if tx_frame_addr != 0 {
                    let tx_frame_addr =
                        scheduler::with_tcb_mut(tx_idx, |tcb| tcb.syscall_frame).unwrap_or(0);
                    if tx_frame_addr != 0 {
                        // IPC-CC: the reply caps are deposited INSIDE the
                        // reply commit. `deposit_received_caps_at_commit`
                        // prepares the transfer under CAP_SPACE (nothing
                        // visible yet), runs the commit gate below under
                        // THREADS[tx] (CAP_SPACE -> THREADS), and publishes
                        // the caps iff the frame write committed — a reply
                        // the timeout beat leaves no orphan slot in the
                        // client; the prepared children are revoked and the
                        // server's caps are untouched. Lock order: see
                        // `ipc/reply_wait.rs` (IPC-CC lock order).
                        let deposit = deposit_received_caps_at_commit(tx_idx, &msg, |cap_slots, cap_count| {
                        let cap_slots = *cap_slots;
                        // T5: the peer SyscallFrame writes and user copy must run while
                        // we hold the peer's THREADS lock; re-verify the slot before
                        // touching the frame.
                        let frame_result = scheduler::with_tcb_mut(tx_idx, |tcb| {
                            if tcb.generation != tx_gen {
                                return None;
                            }
                            // IPC-LR: the commit point of the
                            // reply-vs-timeout race. Re-proved under the
                            // same hold as the frame write: a wait the
                            // timer marked since the pre-check is dead
                            // (the reply fails, the caller returns
                            // SYS_ERR_IPC_TIMEOUT).
                            if !crate::ipc::reply_wait::reply_may_commit(
                                tcb.state,
                                tcb.reply_server,
                                server_idx,
                                tcb.ipc_timed_out,
                            ) {
                                return None;
                            }
                            if tcb.syscall_frame != tx_frame_addr || tcb.syscall_frame == 0 {
                                return Some(false);
                            }
                            let tx_frame =
                                unsafe { &mut *(tcb.syscall_frame as *mut SyscallFrame) };
                            let tx_vspace = tcb.vspace_root;
                            let mut copyout_failed = false;
                            if tx_frame.rax != SYS_CALL {
                                let tx_out_ptr = tx_frame.rsi;
                                if tx_out_ptr != 0 {
                                    if tx_vspace != PhysAddr::ZERO {
                                        if let Err(err) = write_recv_output_to_vspace(
                                            tx_vspace, tx_out_ptr, 0, &msg, &cap_slots, cap_count,
                                        ) {
                                            copyout_failed = true;
                                            crate::serial_println!(
                                                "[SYSCALL] SYS_REPLY_RECV copy_to_user failed: {}",
                                                err
                                            );
                                        }
                                    } else {
                                        copyout_failed = true;
                                        crate::serial_println!(
                                            "[SYSCALL] SYS_REPLY_RECV copy_to_user failed: target has no VSpace"
                                        );
                                    }
                                }
                                if copyout_failed {
                                    // C3 (PLAN-PHASE9 9.1): same contract as the
                                    // SYS_CALL site — typed error, no success
                                    // shape over an unwritten buffer; caps stay.
                                    tx_frame.rax = SYS_ERR_IPC_COPYOUT;
                                } else {
                                    tx_frame.r9 = frame.r9;
                                    tx_frame.r12 = frame.r12;
                                    tx_frame.rdx = frame.rdx;
                                    tx_frame.rax = frame.rsi;
                                    tx_frame.r8 = frame.r8;
                                    tx_frame.r10 = frame.r10;
                                    tx_frame.r13 = frame.r13;
                                    tx_frame.r14 = frame.r14;
                                }
                            } else {
                                tx_frame.r9 = cap_count as u64;
                                if cap_count > 0 {
                                    tx_frame.r12 = cap_slots[0];
                                } else {
                                    tx_frame.r12 = 0;
                                }
                                tx_frame.rdx = frame.rdx;
                                tx_frame.rax = frame.rsi;
                                tx_frame.r8 = frame.r8;
                                tx_frame.r10 = frame.r10;
                                tx_frame.r13 = frame.r13;
                                tx_frame.r14 = frame.r14;
                            }

                            // IPC-LR: the reply is committed — disarm the
                            // deadline in this same hold so the expiry scan
                            // (which marks only a non-zero armed deadline,
                            // under this lock) can no longer time the call
                            // out, and stamp the mark that stops a
                            // not-yet-run `arm_ipc_timeout` (mid-park
                            // caller) from re-arming it.
                            tcb.ipc_deadline = 0;
                            tcb.ipc_wait_committed = true;
                            Some(true)
                        });
                        (
                            crate::ipc::reply_wait::reply_caps_publish(frame_result == Some(Some(true))),
                            frame_result,
                        )
                        });
                        let frame_result = match deposit {
                            Ok(frame_result) => frame_result,
                            Err(err) => {
                                // SEC-15: `server_idx` (resolved Some above) —
                                // never an unchecked unwrap on the dispatch-
                                // entry Option. The transfer itself was
                                // refused before any commit: the pairing is
                                // still live, keep the server's pin.
                                crate::serial_println!(
                                    "[SYSCALL] SYS_REPLY_RECV: capability transfer rejected: {}",
                                    err
                                );
                                scheduler::with_tcb_mut(server_idx, |tcb| {
                                    tcb.reply_thread = Some(tx_idx)
                                });
                                return u64::MAX;
                            }
                        };

                        match frame_result {
                            Some(Some(true)) => {}
                            Some(Some(false)) => {
                                // The slot still names the same live reply
                                // wait -- only the saved frame moved
                                // mid-transition. The pairing is LIVE:
                                // keep the server's pin so a later
                                // SYS_REPLY_RECV retries the delivery.
                                crate::serial_println!(
                                    "[SYSCALL] SYS_REPLY_RECV: reply target {} frame moved before write",
                                    tx_idx
                                );
                                scheduler::with_tcb_mut(server_idx, |tcb| {
                                    tcb.reply_thread = Some(tx_idx)
                                });
                                return u64::MAX;
                            }
                            _ => {
                                // `generation != tx_gen` (slot turned over)
                                // or IPC-LR: the wait timed out / ended
                                // before the commit -- the pairing is DEAD.
                                // Re-pinning it would poison every later
                                // reply attempt on this server (SEC-15).
                                // IPC-CC: the refused reply deposited
                                // NOTHING — the prepared caps were revoked
                                // inside the same CAP_SPACE hold as this
                                // refusal (no orphan slot in the client, the
                                // server keeps its caps). See
                                // tools/ci-evidence/ipc-cap-commit.md.
                                crate::serial_println!(
                                    "[SYSCALL] SYS_REPLY_RECV: reply target {} slot reused before frame write (or its wait timed out) -- dropping dead pairing",
                                    tx_idx
                                );
                                return u64::MAX;
                            }
                        }
                    }

                    // T4c.3 + wait-identity: bounded stale-pop retry. Pop
                    // the next chained client, then prove the slot still
                    // names a live send-queue waiter — generation, !dying,
                    // a send-queue wait-state, AND (for `BlockedOnSend`) a
                    // saved frame still decoding a send-family syscall. A
                    // stale entry is already unlinked by the pop: drop it
                    // permanently and continue to the next queued sender
                    // instead of treating the chain as empty — the same
                    // head-of-line poison class the receive side closed.
                    // Each drop unlinks one entry, so MAX_THREADS bounds
                    // the loop. Lane-03: a fault-report sender parks as
                    // Faulted while its send stays queued — exempt from
                    // the frame gate (its park is not a syscall wait);
                    // the delivery below still never reply-pairs it.
                    let mut stale_pops = 0usize;
                    let next_client = loop {
                        let popped =
                            crate::cap::space::with_endpoint_mut(&endpoint_cap, |ep| ep.pop_send())
                                .flatten();
                        let Some(peer) = popped else { break None };
                        // IPC-RR: gate + plain-SEND delivery commit in one
                        // hold (`claim_popped_sender`).
                        let live = scheduler::with_tcb_mut(peer.idx, |tcb| {
                            claim_popped_sender(tcb, peer.generation)
                        })
                        .unwrap_or(false);
                        if live {
                            break Some(peer);
                        }
                        stale_pops += 1;
                        crate::serial_println!(
                            "[SYSCALL] SYS_REPLY_RECV: dropped stale chained client {} (pop #{})",
                            peer.idx,
                            stale_pops
                        );
                        if stale_pops > scheduler::MAX_THREADS {
                            crate::serial_println!(
                                "[SYSCALL] SYS_REPLY_RECV: stale-pop retry bound exceeded"
                            );
                            // The reply target is still pinned on this
                            // server — restore it before failing the call.
                            scheduler::with_tcb_mut(server_idx, |tcb| {
                                tcb.reply_thread = Some(tx_idx)
                            });
                            return u64::MAX;
                        }
                    };

                    if let Some(crate::ipc::endpoint::PoppedPeer {
                        idx: next_idx,
                        generation: next_gen,
                    }) = next_client
                    {
                        // T9: read the popped client's queued message under its
                        // THREADS lock, then deposit and deliver it like any other
                        // received message.
                        let next_data = scheduler::with_tcb_mut(next_idx, |tcb| {
                            if tcb.generation != next_gen {
                                return None;
                            }
                            // L03-IPC: state+frame reply-pair gate —
                            // a Faulted fault-report sender's stale frame
                            // must never re-pair it to this server.
                            // L15-IPC: `!ipc_timed_out` — a wait already
                            // judged dead converts to no reply channel.
                            let is_syscall = !tcb.ipc_timed_out && queued_sender_is_call(tcb);
                            Some((
                                tcb.tid,
                                MessageRegisters {
                                    info: tcb.ipc_message.info,
                                    words: tcb.ipc_message.words,
                                    badge: tcb.ipc_message.badge,
                                    cap_transfer: [
                                        tcb.ipc_message.cap_transfer[0].clone(),
                                        tcb.ipc_message.cap_transfer[1].clone(),
                                        tcb.ipc_message.cap_transfer[2].clone(),
                                    ],
                                },
                                is_syscall,
                            ))
                        })
                        .flatten();

                        match next_data {
                            Some((next_tid, msg, is_syscall)) => {
                                let (cap_slots, cap_count) = match try_deposit_received_caps(
                                    next_idx, server_idx, &msg,
                                ) {
                                    Ok(result) => result,
                                    Err(err) => {
                                        crate::serial_println!(
                                            "[SYSCALL] SYS_REPLY_RECV: chained cap deposit rejected: {}",
                                            err
                                        );
                                        // L03-IPC: generation-gated
                                        // requeue — the peer receipt
                                        // from pop_send pins the slot;
                                        // a turned-over or woken slot
                                        // is never re-linked.
                                        let _ = requeue_or_fail_popped_sender(
                                            &endpoint_cap,
                                            crate::ipc::endpoint::PoppedPeer {
                                                idx: next_idx,
                                                generation: next_gen,
                                            },
                                        );
                                        // L03-IPC (dequeue→wake sweep):
                                        // reply-edge wake — the client's
                                        // reply_server pin proves the
                                        // same wait-instance.
                                        scheduler::unblock_thread_at(tx_idx, Some(tx_gen), |e| {
                                            e.tcb.reply_server == Some(server_idx)
                                        });
                                        return u64::MAX;
                                    }
                                };

                                let rx_out_ptr = frame.r14;
                                let mut copyout_failed = false;
                                if rx_out_ptr != 0 {
                                    if let Err(err) = write_recv_output(
                                        rx_out_ptr, next_tid, &msg, &cap_slots, cap_count,
                                    ) {
                                        crate::serial_println!(
                                            "[SYSCALL] SYS_REPLY_RECV chained copy_to_user failed: {}",
                                            err
                                        );
                                        copyout_failed = true;
                                    }
                                }

                                if copyout_failed {
                                    // C3 (PLAN-PHASE9 9.1, SYS_CALL-site
                                    // parity): the message is lost and the
                                    // deposited caps REMAIN — the resume
                                    // returns the typed error, never a
                                    // success shape over an unwritten
                                    // buffer. The chaining below still
                                    // commits: the popped client is already
                                    // out of the send queue, so its reply
                                    // link (or wake) must proceed exactly as
                                    // for a delivered message.
                                } else {
                                    frame.rdx = msg.info.label;
                                    frame.rsi = next_tid;
                                    frame.rdi = msg.badge;
                                    frame.r8 = if msg.info.length > 1 { 1 } else { 0 };
                                    frame.r9 = cap_count as u64;
                                    if cap_count > 0 {
                                        frame.r12 = cap_slots[0];
                                    } else {
                                        frame.r12 = 0;
                                    }
                                }

                                if is_syscall {
                                    // SEC-15: establish BOTH halves of the
                                    // pairing under the client's lock; pin
                                    // the server only once the caller-side
                                    // reply authority provably exists — an
                                    // unpaired server pin is dead on arrival.
                                    let paired = scheduler::with_tcb_mut(next_idx, |tcb| {
                                        if tcb.generation == next_gen
                                            && tcb.state == ThreadState::BlockedOnSend
                                            && !tcb.ipc_timed_out
                                        {
                                            crate::ipc::reply_wait::begin(
                                                &mut tcb.state,
                                                &mut tcb.reply_server,
                                                server_idx,
                                            );
                                            true
                                        } else {
                                            false
                                        }
                                    })
                                    .unwrap_or(false);
                                    if paired {
                                        scheduler::with_tcb_mut(server_idx, |tcb| {
                                            tcb.reply_thread = Some(next_idx)
                                        });
                                        // C2-D3 (feature `pi-inheritance`):
                                        // the chained client now reply-waits
                                        // on the server — publish the
                                        // donation.
                                        #[cfg(feature = "pi-inheritance")]
                                        scheduler::pi_note_reply_wait(next_idx, server_idx);
                                    } else {
                                        // The send wait ended between the pop
                                        // and the pairing write — release
                                        // whatever it is now (links pin
                                        // refuses a same-generation re-block).
                                        scheduler::unblock_thread_at(
                                            next_idx,
                                            Some(next_gen),
                                            |e| {
                                                e.tcb.prev_blocked.is_none()
                                                    && e.tcb.next_blocked.is_none()
                                                    && queued_sender_wakeable(&e.tcb)
                                            },
                                        );
                                    }
                                } else {
                                    // L03-IPC (dequeue→wake sweep):
                                    // generation-pinned; the links pin
                                    // refuses a same-generation re-block
                                    // into a fresh queued wait, and
                                    // active_on_cpu refuses the fault
                                    // arm's mid-park running thread.
                                    scheduler::unblock_thread_at(next_idx, Some(next_gen), |e| {
                                        e.tcb.prev_blocked.is_none()
                                            && e.tcb.next_blocked.is_none()
                                            && queued_sender_wakeable(&e.tcb)
                                    });
                                }
                                scheduler::unblock_thread_at(tx_idx, Some(tx_gen), |e| {
                                    e.tcb.reply_server == Some(server_idx)
                                });
                                if copyout_failed {
                                    SYS_ERR_IPC_COPYOUT
                                } else {
                                    msg.words[0]
                                }
                            }
                            None => {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_REPLY_RECV: chained client {} has no frame; dropping chain",
                                    next_idx
                                );
                                scheduler::unblock_thread_at(tx_idx, Some(tx_gen), |e| {
                                    e.tcb.reply_server == Some(server_idx)
                                });
                                u64::MAX
                            }
                        }
                    } else {
                        scheduler::with_tcb_mut(server_idx, |tcb| {
                            // Lane-07: same park-entry drain as
                            // `ep.receive` — a running server carries no
                            // live links/outcomes; `begin_ipc_wait` also
                            // drops the caller-side `reply_server` residue
                            // a nested SYS_CALL left armed, while the
                            // just-consumed `reply_thread` pin stays
                            // (take() already ran).
                            tcb.begin_ipc_wait();
                            tcb.state = ThreadState::BlockedOnReceive;
                        });
                        crate::cap::space::with_endpoint_mut(&endpoint_cap, |ep| {
                            ep.push_recv(server_idx);
                        });

                        scheduler::unblock_thread_at(tx_idx, Some(tx_gen), |e| {
                            e.tcb.reply_server == Some(server_idx)
                        });
                        if !arm_ipc_timeout_from_frame(frame) {
                            // The recv-queue link is already swept by the
                            // arm helper; the pre-set BlockedOnReceive state
                            // is rolled back so the refused wait leaves this
                            // server Running with nothing parked.
                            scheduler::with_tcb_mut(server_idx, |tcb| {
                                tcb.state = ThreadState::Running;
                            });
                            return SYS_ERR_TIMER_EXHAUSTED;
                        }
                        scheduler::block_current(ThreadState::BlockedOnReceive);
                        if ipc_timed_out() {
                            return SYS_ERR_IPC_TIMEOUT;
                        }
                        // L11: consume a committed pending delivery BEFORE
                        // trusting the frame — the SYS_SEND arm delivers to
                        // this pushed receiver slot exclusively through
                        // `pending_ipc`, while a SYS_CALL sender's reply_recv
                        // fastpath writes the frame directly.  Reading
                        // `frame.rax` first dropped every plain-SEND message
                        // (the exec child's EXEC_CMD_EXIT goodbye) and echoed
                        // the call's own input registers back to userspace —
                        // the '[exec] bad label=…0002 word0=34' symptom that
                        // stranded DRAINING exec banks.  Same contract as the
                        // sibling `ReceiveResult::Blocked` arm below.
                        let resumed_idx = match scheduler::current_thread_idx() {
                            Some(idx) => idx,
                            None => return u64::MAX,
                        };
                        let pending =
                            scheduler::with_tcb_mut(resumed_idx, |tcb| tcb.take_pending_ipc())
                                .flatten();
                        if let Some(pending) = pending {
                            let cap_slots = pending.cap_slots;
                            let cap_count = pending.cap_count;
                            let rx_out_ptr = frame.r14;
                            let mut copyout_failed = false;
                            if rx_out_ptr != 0 {
                                if let Err(err) = write_recv_output(
                                    rx_out_ptr,
                                    pending.sender_tid,
                                    &pending.message,
                                    &cap_slots,
                                    cap_count,
                                ) {
                                    crate::serial_println!(
                                        "[SYSCALL] SYS_REPLY_RECV chained-wait copy_to_user failed: {}",
                                        err
                                    );
                                    copyout_failed = true;
                                }
                            }
                            if copyout_failed {
                                SYS_ERR_IPC_COPYOUT
                            } else {
                                frame.rdx = pending.message.info.label;
                                frame.rsi = pending.sender_tid;
                                frame.rdi = endpoint_cap.badge;
                                frame.r8 = if pending.message.info.length > 1 {
                                    1
                                } else {
                                    0
                                };
                                frame.r9 = cap_count as u64;
                                if cap_count > 0 {
                                    frame.r12 = cap_slots[0];
                                } else {
                                    frame.r12 = 0;
                                }
                                pending.message.words[0]
                            }
                        } else {
                            unsafe { core::ptr::read_volatile(&frame.rax) }
                        }
                    }
                } else {
                    // L03-IPC (apex residual): capture the popped sender's
                    // receipt under the same CAP_SPACE hold, then
                    // generation-gate every touch below (deposit, frame
                    // read, state write, wake, requeue) — the same
                    // contract as the SYS_RECV arm's T4c.4 revalidation.
                    // L03-IPC (send-side stale-frame drop): bounded
                    // stale-pop retry — same contract as the SYS_RECV arm.
                    // A popped sender whose slot turned over, went stale,
                    // or (for `BlockedOnSend`) whose saved frame no longer
                    // decodes a send-family syscall is residual linkage:
                    // drop it and retry the next queued sender instead of
                    // failing the chained receive on a dead slot. Each
                    // drop unlinks one entry, so MAX_THREADS bounds it.
                    let mut stale_pops = 0usize;
                    let (result, popped) = loop {
                        let Some(pair) =
                            crate::cap::space::with_endpoint_mut(&endpoint_cap, |ep| {
                                (ep.receive(server_idx), ep.take_last_received())
                            })
                        else {
                            crate::serial_println!(
                                "[SYSCALL] SYS_REPLY_RECV: invalid endpoint object"
                            );
                            return u64::MAX;
                        };
                        let stale = match &pair.0 {
                            ReceiveResult::Received { sender_idx, .. } => match pair.1 {
                                Some(peer) if peer.idx == *sender_idx => {
                                    // IPC-RR: gate + plain-SEND delivery
                                    // commit in one hold.
                                    !scheduler::with_tcb_mut(*sender_idx, |tcb| {
                                        claim_popped_sender(tcb, peer.generation)
                                    })
                                    .unwrap_or(false)
                                }
                                _ => {
                                    crate::serial_println!(
                                        "[SYSCALL] SYS_REPLY_RECV: lost or mismatched popped sender"
                                    );
                                    return u64::MAX;
                                }
                            },
                            _ => false,
                        };
                        if !stale {
                            break pair;
                        }
                        stale_pops += 1;
                        crate::serial_println!(
                            "[SYSCALL] SYS_REPLY_RECV: dropped stale sender slot (pop #{})",
                            stale_pops
                        );
                        if stale_pops > scheduler::MAX_THREADS {
                            crate::serial_println!(
                                "[SYSCALL] SYS_REPLY_RECV: stale-pop retry bound exceeded"
                            );
                            // The reply target is still pinned on this
                            // server — restore it before failing the call.
                            scheduler::with_tcb_mut(server_idx, |tcb| {
                                tcb.reply_thread = Some(tx_idx)
                            });
                            return u64::MAX;
                        }
                    };
                    match result {
                        ReceiveResult::Received {
                            sender_idx,
                            message,
                        } => {
                            let Some(sender) = popped else {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_REPLY_RECV: lost popped sender"
                                );
                                return u64::MAX;
                            };
                            if sender.idx != sender_idx {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_REPLY_RECV: popped sender index mismatch"
                                );
                                return u64::MAX;
                            }
                            // Lane-03: a fault-report sender parks as Faulted
                            // while its send stays queued — a legitimate
                            // queued-sender state; the generation match still
                            // proves the slot was not reused.
                            let revalidated = scheduler::with_tcb_mut(sender_idx, |tcb| {
                                tcb.generation == sender.generation
                                    && !tcb.dying
                                    && !tcb.ipc_timed_out
                                    && queued_sender_frame_live(tcb)
                            })
                            .unwrap_or(false);
                            if !revalidated {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_REPLY_RECV: sender slot {} reused before delivery",
                                    sender_idx
                                );
                                return u64::MAX;
                            }
                            if let Err(err) =
                                try_deposit_received_caps(sender_idx, server_idx, &message)
                            {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_REPLY_RECV: capability transfer rejected: {}",
                                    err
                                );
                                let _ = requeue_or_fail_popped_sender(&endpoint_cap, sender);
                                return u64::MAX;
                            }
                            // L03-IPC: state+frame reply-pair gate —
                            // Faulted fault-report senders are never
                            // CALL clients; a stale frame must not
                            // re-pair them.
                            let is_syscall = scheduler::with_tcb_mut(sender_idx, |tcb| {
                                tcb.generation == sender.generation
                                    && !tcb.ipc_timed_out
                                    && queued_sender_is_call(tcb)
                            })
                            .unwrap_or(false);
                            if is_syscall {
                                // SEC-15: pair the caller side FIRST under
                                // its own lock; pin the server only once
                                // the caller-side authority provably exists.
                                let paired = scheduler::with_tcb_mut(sender_idx, |tcb| {
                                    if tcb.generation == sender.generation
                                        && tcb.state == ThreadState::BlockedOnSend
                                        && !tcb.ipc_timed_out
                                    {
                                        crate::ipc::reply_wait::begin(
                                            &mut tcb.state,
                                            &mut tcb.reply_server,
                                            server_idx,
                                        );
                                        true
                                    } else {
                                        false
                                    }
                                })
                                .unwrap_or(false);
                                if paired {
                                    scheduler::with_tcb_mut(server_idx, |tcb| {
                                        tcb.reply_thread = Some(sender_idx)
                                    });
                                    #[cfg(feature = "pi-inheritance")]
                                    scheduler::pi_note_reply_wait(sender_idx, server_idx);
                                } else {
                                    // Pairing failed — the send wait ended
                                    // mid-flight; release it with the links
                                    // pin (refuses a same-generation re-block).
                                    scheduler::unblock_thread_at(
                                        sender_idx,
                                        Some(sender.generation),
                                        |e| {
                                            e.tcb.prev_blocked.is_none()
                                                && e.tcb.next_blocked.is_none()
                                                && queued_sender_wakeable(&e.tcb)
                                        },
                                    );
                                }
                            } else {
                                // L03-IPC (dequeue→wake sweep):
                                // generation-pinned; the links pin refuses a
                                // same-generation re-block into a fresh
                                // queued wait after the pop, and
                                // active_on_cpu refuses the fault arm's
                                // mid-park running thread.
                                scheduler::unblock_thread_at(
                                    sender_idx,
                                    Some(sender.generation),
                                    |e| {
                                        e.tcb.prev_blocked.is_none()
                                            && e.tcb.next_blocked.is_none()
                                            && queued_sender_wakeable(&e.tcb)
                                    },
                                );
                            }

                            // NO usercopy for registers-only SYS_REPLY_RECV return!
                            message.words[0]
                        }
                        ReceiveResult::Blocked => {
                            if !arm_ipc_timeout_from_frame(frame) {
                                return SYS_ERR_TIMER_EXHAUSTED;
                            }
                            scheduler::block_current(ThreadState::BlockedOnReceive);
                            if ipc_timed_out() {
                                return SYS_ERR_IPC_TIMEOUT;
                            }
                            let resumed_idx = match scheduler::current_thread_idx() {
                                Some(idx) => idx,
                                None => return u64::MAX,
                            };
                            let pending =
                                scheduler::with_tcb_mut(resumed_idx, |tcb| tcb.take_pending_ipc())
                                    .flatten();
                            if let Some(pending) = pending {
                                // The producer completed delivery; the sender may already be in another wait.
                                let cap_slots = pending.cap_slots;
                                let cap_count = pending.cap_count;

                                let rx_out_ptr = frame.r14;
                                let mut copyout_failed = false;
                                if rx_out_ptr != 0 {
                                    if let Err(err) = write_recv_output(
                                        rx_out_ptr,
                                        pending.sender_tid,
                                        &pending.message,
                                        &cap_slots,
                                        cap_count,
                                    ) {
                                        crate::serial_println!(
                                            "[SYSCALL] SYS_REPLY_RECV copy_to_user failed: {}",
                                            err
                                        );
                                        copyout_failed = true;
                                    }
                                }

                                if copyout_failed {
                                    // C3 (PLAN-PHASE9 9.1): message lost,
                                    // caps REMAIN — typed error below, never
                                    // a success shape over an unwritten
                                    // buffer.
                                } else {
                                    frame.rdx = pending.message.info.label;
                                    frame.rsi = pending.sender_tid;
                                    frame.rdi = endpoint_cap.badge; // Wait, actually pending.message has no badge, it's just endpoint badge
                                    frame.r8 = if pending.message.info.length > 1 {
                                        1
                                    } else {
                                        0
                                    }; // We don't have extra_ptr for sender here
                                    frame.r9 = cap_count as u64;
                                    if cap_count > 0 {
                                        frame.r12 = cap_slots[0];
                                    } else {
                                        frame.r12 = 0;
                                    }
                                }

                                if copyout_failed {
                                    SYS_ERR_IPC_COPYOUT
                                } else {
                                    pending.message.words[0]
                                }
                            } else {
                                unsafe { core::ptr::read_volatile(&frame.rax) }
                            }
                        }
                    }
                }
            } else {
                // L03-IPC (apex residual): capture the popped sender's
                // receipt under the same CAP_SPACE hold, then
                // generation-gate every touch below — the same contract as
                // the SYS_RECV arm's T4c.4 revalidation.
                // L03-IPC (send-side stale-frame drop): bounded stale-pop
                // retry — same contract as the SYS_RECV arm. A popped
                // sender whose slot turned over, went stale, or (for
                // `BlockedOnSend`) whose saved frame no longer decodes a
                // send-family syscall is residual linkage: drop it and
                // retry the next queued sender instead of failing the
                // chained receive on a dead slot. Each drop unlinks one
                // entry, so MAX_THREADS bounds it.
                let mut stale_pops = 0usize;
                let (result, popped) = loop {
                    let Some(pair) = crate::cap::space::with_endpoint_mut(&endpoint_cap, |ep| {
                        (ep.receive(server_idx), ep.take_last_received())
                    }) else {
                        crate::serial_println!("[SYSCALL] SYS_REPLY_RECV: invalid endpoint object");
                        return u64::MAX;
                    };
                    let stale = match &pair.0 {
                        ReceiveResult::Received { sender_idx, .. } => match pair.1 {
                            Some(peer) if peer.idx == *sender_idx => {
                                // IPC-RR: gate + plain-SEND delivery commit
                                // in one hold.
                                !scheduler::with_tcb_mut(*sender_idx, |tcb| {
                                    claim_popped_sender(tcb, peer.generation)
                                })
                                .unwrap_or(false)
                            }
                            _ => {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_REPLY_RECV: lost or mismatched popped sender"
                                );
                                return u64::MAX;
                            }
                        },
                        _ => false,
                    };
                    if !stale {
                        break pair;
                    }
                    stale_pops += 1;
                    crate::serial_println!(
                        "[SYSCALL] SYS_REPLY_RECV: dropped stale sender slot (pop #{})",
                        stale_pops
                    );
                    if stale_pops > scheduler::MAX_THREADS {
                        crate::serial_println!(
                            "[SYSCALL] SYS_REPLY_RECV: stale-pop retry bound exceeded"
                        );
                        return u64::MAX;
                    }
                };
                match result {
                    ReceiveResult::Received {
                        sender_idx,
                        message,
                    } => {
                        let Some(sender) = popped else {
                            crate::serial_println!("[SYSCALL] SYS_REPLY_RECV: lost popped sender");
                            return u64::MAX;
                        };
                        if sender.idx != sender_idx {
                            crate::serial_println!(
                                "[SYSCALL] SYS_REPLY_RECV: popped sender index mismatch"
                            );
                            return u64::MAX;
                        }
                        // Lane-03: a fault-report sender parks as Faulted while
                        // its send stays queued — a legitimate queued-sender
                        // state; generation still proves the slot is live.
                        let revalidated = scheduler::with_tcb_mut(sender_idx, |tcb| {
                            tcb.generation == sender.generation
                                && !tcb.dying
                                && !tcb.ipc_timed_out
                                && queued_sender_frame_live(tcb)
                        })
                        .unwrap_or(false);
                        if !revalidated {
                            crate::serial_println!(
                                "[SYSCALL] SYS_REPLY_RECV: sender slot {} reused before delivery",
                                sender_idx
                            );
                            return u64::MAX;
                        }
                        let (cap_slots, cap_count) =
                            match try_deposit_received_caps(sender_idx, server_idx, &message) {
                                Ok(result) => result,
                                Err(err) => {
                                    crate::serial_println!(
                                    "[SYSCALL] SYS_REPLY_RECV: capability transfer rejected: {}",
                                    err
                                );
                                    let _ = requeue_or_fail_popped_sender(&endpoint_cap, sender);
                                    return u64::MAX;
                                }
                            };
                        // L03-IPC: state+frame reply-pair gate —
                        // Faulted fault-report senders are never CALL
                        // clients; a stale frame must not re-pair them.
                        let is_syscall = scheduler::with_tcb_mut(sender_idx, |tcb| {
                            tcb.generation == sender.generation
                                && !tcb.ipc_timed_out
                                && queued_sender_is_call(tcb)
                        })
                        .unwrap_or(false);
                        if is_syscall {
                            // SEC-15: pair the caller side FIRST under its
                            // own lock; pin the server only once the
                            // caller-side authority provably exists.
                            let paired = scheduler::with_tcb_mut(sender_idx, |tcb| {
                                if tcb.generation == sender.generation
                                    && tcb.state == ThreadState::BlockedOnSend
                                    && !tcb.ipc_timed_out
                                {
                                    crate::ipc::reply_wait::begin(
                                        &mut tcb.state,
                                        &mut tcb.reply_server,
                                        server_idx,
                                    );
                                    true
                                } else {
                                    false
                                }
                            })
                            .unwrap_or(false);
                            if paired {
                                scheduler::with_tcb_mut(server_idx, |tcb| {
                                    tcb.reply_thread = Some(sender_idx)
                                });
                                #[cfg(feature = "pi-inheritance")]
                                scheduler::pi_note_reply_wait(sender_idx, server_idx);
                            } else {
                                // Pairing failed — the send wait ended
                                // mid-flight; release it with the links pin.
                                scheduler::unblock_thread_at(
                                    sender_idx,
                                    Some(sender.generation),
                                    |e| {
                                        e.tcb.prev_blocked.is_none()
                                            && e.tcb.next_blocked.is_none()
                                            && queued_sender_wakeable(&e.tcb)
                                    },
                                );
                            }
                        } else {
                            // L03-IPC (dequeue→wake sweep):
                            // generation-pinned; the links pin refuses a
                            // same-generation re-block into a fresh queued
                            // wait after the pop, and active_on_cpu refuses
                            // the fault arm's mid-park running thread.
                            scheduler::unblock_thread_at(
                                sender_idx,
                                Some(sender.generation),
                                |e| {
                                    e.tcb.prev_blocked.is_none()
                                        && e.tcb.next_blocked.is_none()
                                        && queued_sender_wakeable(&e.tcb)
                                },
                            );
                        }

                        let rx_out_ptr = frame.r14;
                        let mut copyout_failed = false;
                        if rx_out_ptr != 0 {
                            let sender_tid =
                                scheduler::with_tcb_mut(sender_idx, |tcb| tcb.tid).unwrap_or(0);
                            if let Err(err) = write_recv_output(
                                rx_out_ptr, sender_tid, &message, &cap_slots, cap_count,
                            ) {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_REPLY_RECV copy_to_user failed: {}",
                                    err
                                );
                                copyout_failed = true;
                            }
                        }

                        if copyout_failed {
                            // C3 (PLAN-PHASE9 9.1): message lost, caps
                            // REMAIN — typed error, never a success shape
                            // over an unwritten buffer. The sender-side
                            // link/unblock above already committed, same
                            // as a delivered message.
                        } else {
                            frame.rdx = message.info.label;
                            frame.rsi =
                                scheduler::with_tcb_mut(sender_idx, |tcb| tcb.tid).unwrap_or(0);
                            frame.rdi = endpoint_cap.badge;
                            frame.r8 = if message.info.length > 1 { 1 } else { 0 };
                            frame.r9 = cap_count as u64;
                            if cap_count > 0 {
                                frame.r12 = cap_slots[0];
                            } else {
                                frame.r12 = 0;
                            }
                        }

                        if copyout_failed {
                            SYS_ERR_IPC_COPYOUT
                        } else {
                            message.words[0]
                        }
                    }
                    ReceiveResult::Blocked => {
                        if !arm_ipc_timeout_from_frame(frame) {
                            return SYS_ERR_TIMER_EXHAUSTED;
                        }
                        scheduler::block_current(ThreadState::BlockedOnReceive);
                        if ipc_timed_out() {
                            return SYS_ERR_IPC_TIMEOUT;
                        }
                        let resumed_idx = match scheduler::current_thread_idx() {
                            Some(idx) => idx,
                            None => return u64::MAX,
                        };
                        let pending =
                            scheduler::with_tcb_mut(resumed_idx, |tcb| tcb.take_pending_ipc())
                                .flatten();
                        if let Some(pending) = pending {
                            // The producer completed delivery; the sender may already be in another wait.
                            // NO usercopy for registers-only SYS_REPLY_RECV return!
                            frame.rsi = pending.sender_tid;
                            pending.message.words[0]
                        } else {
                            // C3 (PLAN-PHASE9 9.2, found by the ipc_copyout
                            // fixture): a frame-completed delivery wrote the
                            // wake result directly into the frame — including
                            // the typed SYS_ERR_IPC_COPYOUT. Return what the
                            // frame carries (the sibling arm above does the
                            // same); a generic MAX here discards the typed
                            // error and makes the loss indistinguishable.
                            unsafe { core::ptr::read_volatile(&frame.rax) }
                        }
                    }
                }
            }
        }
        SYS_POLICY_INJECT => match sys_policy_inject(frame.rdi, frame.rsi) {
            Ok(()) => 0,
            Err(err) => {
                crate::serial_println!("[SYSCALL] SYS_POLICY_INJECT error: {}", err);
                u64::MAX
            }
        },
        SYS_IRQ_ACK => {
            let _caller_idx = match current_idx {
                Some(idx) => idx,
                None => {
                    crate::serial_println!("[SYSCALL] SYS_IRQ_ACK: no current thread");
                    return u64::MAX;
                }
            };
            let interrupt_cap =
                match lookup_typed_cptr(frame.rdi, CapType::Interrupt, CapRights::READ) {
                    Ok(cap) => cap,
                    Err(err) => {
                        crate::serial_println!(
                            "[SYSCALL] SYS_IRQ_ACK: Interrupt cap lookup failed: {}",
                            err
                        );
                        return u64::MAX;
                    }
                };
            // Same (end << 16) | start packing as SYS_INTERRUPT_BIND, and
            // the same checked narrowing: lossless under the mint-
            // containment invariant (all Interrupt caps ⊆ root 0..=0xFF),
            // but a start above 0xFF must fail closed rather than wrap
            // `as u8` onto a different, unauthorized IRQ line.
            let irq = match u8::try_from(interrupt_cap.object_ref & 0xFFFF) {
                Ok(irq) => irq,
                Err(_) => {
                    crate::serial_println!("[SYSCALL] SYS_IRQ_ACK: IRQ range start out of range");
                    return u64::MAX;
                }
            };
            // Lane-08 IRQ stage-1: a claimed MSI-X token has no IOAPIC
            // line behind it — dispatch never masked anything (the
            // message-signalled write arrived at the LAPIC directly), so
            // there is nothing to unmask. The ack stays a success no-op:
            // it exists to keep the driver's drain-then-ack ordering
            // identical across delivery kinds, not to re-arm hardware.
            if irq_is_msix(irq) {
                return 0;
            }
            // Same bound as SYS_INTERRUPT_BIND: the cap can name IRQs up to
            // 255, but only entries the I/O APIC implements may be touched.
            if !crate::arch::x86_64::ioapic::irq_in_range(irq) {
                crate::serial_println!("[SYSCALL] SYS_IRQ_ACK: IRQ {} out of range", irq);
                return u64::MAX;
            }
            crate::arch::x86_64::ioapic::unmask(irq);
            0
        }
        SYS_TCB_MIGRATE => {
            let policy_cap = match crate::syscall::helpers::lookup_typed_cptr(
                frame.rdi,
                CapType::Policy,
                CapRights::WRITE,
            ) {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_TCB_MIGRATE: Policy cap lookup failed: {}",
                        err
                    );
                    return u64::MAX;
                }
            };
            let target_tid = frame.rsi;
            // Checked narrowing (L15): migrate_thread_core revalidates via
            // ThreadPlacement::enqueue / placement::valid_cpu, but the
            // register boundary itself must not `as`-truncate either.
            let target_cpu = match usize::try_from(frame.rdx) {
                Ok(cpu) => cpu,
                Err(_) => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_TCB_MIGRATE: target CPU out of usize range"
                    );
                    return u64::MAX;
                }
            };
            let target_idx = match scheduler::thread_idx_by_tid(target_tid) {
                Some(idx) => idx,
                None => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_TCB_MIGRATE: Target thread not found for TID {}",
                        target_tid
                    );
                    return u64::MAX;
                }
            };
            // L14-F2 (sec-capiso): RSI is a raw TID — a global namespace,
            // not a capability — so the Policy token alone previously let
            // any holder migrate ANY domain's thread. Gate the target to
            // the caller's CSpace root; cross-root administration needs
            // REVOKE on the Policy token (the
            // `ensure_tcb_target_isolation` idiom on the authority cap —
            // see helpers::ensure_policy_target_isolation). A target with
            // no CSpace root fails closed.
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_MIGRATE: {}", err);
                    return u64::MAX;
                }
            };
            let target_root = match thread_cspace_root_handle(target_idx) {
                Ok(root) => root,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_MIGRATE: {}", err);
                    return u64::MAX;
                }
            };
            if let Err(err) = ensure_policy_target_isolation(caller_root, target_root, &policy_cap)
            {
                crate::serial_println!("[SYSCALL] SYS_TCB_MIGRATE: {}", err);
                return u64::MAX;
            }
            let result = if scheduler::current_thread_idx() == Some(target_idx) {
                scheduler::request_current_thread_migration(target_idx, target_cpu)
            } else {
                scheduler::migrate_thread_core(target_idx, target_cpu)
            };
            match result {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_MIGRATE error: {}", err);
                    u64::MAX
                }
            }
        }
        SYS_SET_AFFINITY => {
            // T7: require a Write-right TCB capability to the target thread.
            let tcb_cap = match lookup_typed_cptr(frame.rdi, CapType::Tcb, CapRights::WRITE) {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_SET_AFFINITY: {}", err);
                    return u64::MAX;
                }
            };
            let target_idx = match bound_tcb_thread_idx(&tcb_cap) {
                Ok(idx) => idx,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_SET_AFFINITY: {}", err);
                    return u64::MAX;
                }
            };
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_SET_AFFINITY: {}", err);
                    return u64::MAX;
                }
            };
            let target_root = match thread_cspace_root_handle(target_idx) {
                Ok(root) => root,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_SET_AFFINITY: {}", err);
                    return u64::MAX;
                }
            };
            if let Err(err) = ensure_tcb_target_isolation(caller_root, target_root, &tcb_cap) {
                crate::serial_println!("[SYSCALL] SYS_SET_AFFINITY: {}", err);
                return u64::MAX;
            }

            let affinity_mask = frame.rsi;
            match scheduler::set_affinity(target_idx, affinity_mask) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_SET_AFFINITY error: {}", err);
                    u64::MAX
                }
            }
        }
        SYS_VSPACE_MAP_ANON => {
            #[cfg(feature = "vspace-map-anon")]
            {
                // RDI = user virtual address
                // RSI = size in bytes (must be page aligned)
                // RDX = map flags (e.g. FRAME_MAP_WRITE)
                let user_vaddr = frame.rdi;
                let size = frame.rsi;
                let map_flags = frame.rdx;

                // Lane-12: fail closed on flag bits this verb cannot honor --
                // the same known-bits discipline SYS_FRAME_MAP applies via
                // decode_frame_page_flags' FRAME_MAP_KNOWN_BITS gate. Only
                // WRITE/EXEC are meaningful for anonymous RAM (W^X enforced
                // below); FRAME_MAP_WC and every higher bit are rejected
                // rather than silently dropped.
                if (map_flags & !MAP_ANON_KNOWN_BITS) != 0 {
                    crate::serial_println!("[SYSCALL] SYS_VSPACE_MAP_ANON: unknown map_flags bits");
                    return u64::MAX;
                }

                if size == 0 || size % PAGE_SIZE != 0 {
                    crate::serial_println!("[SYSCALL] SYS_VSPACE_MAP_ANON: invalid size");
                    return u64::MAX;
                }
                if user_vaddr == 0 || user_vaddr % PAGE_SIZE != 0 || user_vaddr > USER_CANONICAL_TOP
                {
                    crate::serial_println!("[SYSCALL] SYS_VSPACE_MAP_ANON: invalid vaddr");
                    return u64::MAX;
                }
                // The per-page walk below adds `i * PAGE_SIZE` in u64: bound the
                // whole request inside the canonical user range so the computed
                // addresses can never wrap or land in the kernel half (whose PML4
                // entries are shared with every VSpace).
                match user_vaddr.checked_add(size) {
                    Some(end) if end <= USER_CANONICAL_TOP + 1 => {}
                    _ => {
                        crate::serial_println!(
                            "[SYSCALL] SYS_VSPACE_MAP_ANON: vaddr+size escapes user range"
                        );
                        return u64::MAX;
                    }
                }

                let caller_root = match scheduler::current_thread_idx() {
                    Some(idx) => match scheduler::with_tcb_mut(idx, |tcb| tcb.vspace_root) {
                        Some(root) if root != PhysAddr::ZERO => root,
                        _ => return u64::MAX,
                    },
                    None => return u64::MAX,
                };

                let mut pte_flags = PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE;
                if (map_flags & FRAME_MAP_WRITE) != 0 {
                    pte_flags = pte_flags | PageFlags::WRITABLE;
                }
                if (map_flags & FRAME_MAP_EXEC) != 0 {
                    if (map_flags & FRAME_MAP_WRITE) != 0 {
                        return u64::MAX;
                    }
                    pte_flags = PageFlags::PRESENT | PageFlags::USER;
                }

                let num_pages = size / PAGE_SIZE;
                // LANE-09 r7 (quota seam): the per-row mapped-page bound
                // moved to the MAP SITE — the caller's whole user-half
                // leaf count (spawn-installed pages, cap-mapped frames,
                // provisioned stacks, earlier anon growth — derived from
                // the live tables so no shadow ledger can drift) plus
                // this request must stay within MAP_ANON_VSPACE_BUDGET,
                // the kernel mirror of init's `frameut::ROW_QUOTA_PAGES`.
                // Refusal precedes the first allocation — typed edge:
                // u64::MAX + a distinct [MM] line the caller can pair
                // with its own verdict.
                let mapped_now = crate::mm::vmm::count_user_leaf_pages(caller_root);
                if num_pages > MAP_ANON_VSPACE_BUDGET.saturating_sub(mapped_now) {
                    crate::serial_println!(
                        "[MM] map-anon quota refused: vspace={:#x} mapped={} need={} cap={}",
                        caller_root.as_u64(),
                        mapped_now,
                        num_pages,
                        MAP_ANON_VSPACE_BUDGET
                    );
                    return u64::MAX;
                }
                // L13-2: no walk pin needed - `caller_root` is the running
                // caller's own VSpace (affinity + thread reference refuse
                // destroy/sweep for the whole syscall).
                let mut vmm = PageTableManager::new_for_process(caller_root);

                for i in 0..num_pages {
                    let v = user_vaddr + i * PAGE_SIZE;
                    if vmm.translate(VirtAddr::new(v)).is_some() {
                        crate::serial_println!(
                            "[SYSCALL] SYS_VSPACE_MAP_ANON: vaddr already mapped"
                        );
                        // LANE-09 atomicity: roll back the i pages this call
                        // already mapped — the syscall fails closed.
                        rollback_anon_user_pages(&mut vmm, user_vaddr, i);
                        return u64::MAX;
                    }
                    // NOTE: PMM.lock() must NOT appear in the match
                    // scrutinee — a scrutinee temporary lives until the end
                    // of the match, so the PMM would still be held when the
                    // None arm's rollback calls PMM.lock().free (deadlock
                    // on a non-reentrant lock). Bind the result first.
                    let allocated = crate::mm::pmm::PMM.lock().allocate(0);
                    let phys = match allocated {
                        Some(p) => p,
                        None => {
                            crate::serial_println!("[SYSCALL] SYS_VSPACE_MAP_ANON: OOM");
                            rollback_anon_user_pages(&mut vmm, user_vaddr, i);
                            return u64::MAX;
                        }
                    };
                    // LANE-09 r7 (info-leak hardening): the frame is a raw
                    // recycled PMM page — scrub it through the direct map
                    // BEFORE the leaf installs it into this VSpace. The
                    // spawn path zeroes through its init-side scratch
                    // window; this path has no such window, so the kernel
                    // zeroes here — otherwise the mapper reads whatever
                    // the frame's previous owner left behind.
                    unsafe {
                        let ptr = (phys.as_u64() + DIRECT_MAP_OFFSET) as *mut u8;
                        let page_len = usize::try_from(PAGE_SIZE).unwrap_or(0);
                        core::ptr::write_bytes(ptr, 0, page_len);
                    }
                    match vmm.map_page(VirtAddr::new(v), phys, pte_flags) {
                        Ok(()) => {}
                        Err(crate::mm::vmm::MapError::Refused(_)) => {
                            crate::serial_println!("[SYSCALL] SYS_VSPACE_MAP_ANON: page table OOM");
                            // Free the data frame we just allocated but couldn't
                            // map, then roll back the i pages mapped so far.
                            let _ = crate::mm::pmm::PMM.lock().free(phys, 0);
                            rollback_anon_user_pages(&mut vmm, user_vaddr, i);
                            return u64::MAX;
                        }
                        Err(crate::mm::vmm::MapError::ShootdownFailed(err)) => {
                            // The leaf was rolled back inside map_page,
                            // but a remote CPU may hold a stale
                            // translation: R0.1D forbids freeing `phys` —
                            // retain it (one-frame leak), roll the prefix
                            // back, and refuse.
                            crate::serial_println!(
                                "[SYSCALL] SYS_VSPACE_MAP_ANON: TLB shootdown failed ({:?}); frame {:#x} retained",
                                err,
                                phys.as_u64()
                            );
                            rollback_anon_user_pages(&mut vmm, user_vaddr, i);
                            return u64::MAX;
                        }
                    }
                }
                0
            }
            #[cfg(not(feature = "vspace-map-anon"))]
            {
                crate::serial_println!("[SYSCALL] SYS_VSPACE_MAP_ANON: feature disabled");
                u64::MAX
            }
        }
        #[cfg(feature = "virtio")]
        SYS_VIRTIO_SETUP_QUEUE => {
            let cap = match lookup_typed_cptr(frame.rdi, CapType::VirtioDevice, CapRights::WRITE) {
                Ok(c) => c,
                Err(_) => return u64::MAX,
            };
            let table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
            // Checked narrowing (L15): no raw `as` on the capability's
            // registry handle; the table bound still applies after it.
            let idx = match usize::try_from(cap.object_ref) {
                Ok(i) => i,
                Err(_) => return u64::MAX,
            };
            if idx >= crate::virtio::handoff::MAX_VIRTIO_DEVICES {
                return u64::MAX;
            }
            let entry = match table[idx].as_ref() {
                Some(e) if e.active => e,
                _ => return u64::MAX,
            };
            #[cfg(feature = "pci-program")]
            {
                if let Some(common) = entry.device.common_cfg {
                    use crate::virtio::queue_gate as gate;

                    // The cap-supplied common_cfg offset is untrusted: the
                    // register file must sit inside the granted BAR before
                    // any volatile access targets it.
                    if !gate::mmio_within_grant(
                        common.offset as u64,
                        gate::COMMON_CFG_EXTENT,
                        entry.bar_len,
                    ) {
                        crate::serial_println!(
                            "[SYSCALL] VIRTIO_SETUP_QUEUE: common_cfg outside BAR grant"
                        );
                        return u64::MAX;
                    }

                    // Device-reported facts (fail-closed reads). The queue
                    // max is only meaningful once the index is proven
                    // selectable; a non-decodable/out-of-range index feeds
                    // the gate a 0 max and is rejected without MMIO writes
                    // beyond the idempotent queue_select latch.
                    let num_queues = match crate::virtio::transport::mmio::read_num_queues(
                        entry.bar_phys,
                        common.offset,
                    ) {
                        Ok(n) => n,
                        Err(_) => return u64::MAX,
                    };
                    let device_max = if gate::index_selectable(frame.rsi, num_queues) {
                        // index_selectable already proves u16::try_from, but
                        // `frame.<reg> as <narrow>` is banned (L15): keep the
                        // conversion checked so the proof stays load-bearing.
                        let queue_index = match u16::try_from(frame.rsi) {
                            Ok(i) => i,
                            Err(_) => return u64::MAX,
                        };
                        match crate::virtio::transport::mmio::select_queue(
                            entry.bar_phys,
                            common.offset,
                            queue_index,
                        ) {
                            Ok(m) => m,
                            Err(_) => return u64::MAX,
                        }
                    } else {
                        0
                    };

                    let args = gate::QueueSetupArgs {
                        queue_index: frame.rsi,
                        queue_size: frame.rdx,
                        desc_iova: frame.r10,
                        avail_iova: frame.r8,
                        used_iova: frame.r9,
                    };
                    let setup = match gate::validate_queue_setup(
                        &entry.authority,
                        num_queues,
                        device_max,
                        &entry.queues,
                        &args,
                    ) {
                        Ok(v) => v,
                        Err(err) => {
                            crate::serial_println!(
                                "[SYSCALL] VIRTIO_SETUP_QUEUE rejected reason={:?}",
                                err
                            );
                            return u64::MAX;
                        }
                    };

                    // All user input is proven; from here each failure
                    // rolls back the hardware queue (enable=0 + zeroed
                    // GPAs) so a rejected/failed call leaves no armed DMA
                    // surface behind.
                    // Lane-08 IRQ stage-1: `queue_msix_vector` is written
                    // before `queue_enable` inside setup_queue — the
                    // provisioned MSI-X entry index when the boot path
                    // armed one, else the 0xFFFF no-vector sentinel.
                    let queue_notify_off = match crate::virtio::transport::mmio::setup_queue(
                        entry.bar_phys,
                        common.offset,
                        setup.index,
                        setup.size,
                        crate::virtio::msix::queue_msix_word(entry.msix_queue_vector),
                        setup.desc_iova,
                        setup.avail_iova,
                        setup.used_iova,
                    ) {
                        Ok(off) => off,
                        Err(_) => {
                            let _ = crate::virtio::transport::mmio::clear_queue(
                                entry.bar_phys,
                                common.offset,
                                setup.index,
                            );
                            return u64::MAX;
                        }
                    };
                    let notify_off = match entry.device.compute_notify_offset(queue_notify_off) {
                        Ok((_bar, off)) => off,
                        Err(_) => {
                            let _ = crate::virtio::transport::mmio::clear_queue(
                                entry.bar_phys,
                                common.offset,
                                setup.index,
                            );
                            return u64::MAX;
                        }
                    };
                    // The doorbell register itself must address inside the
                    // granted BAR — queue_notify_off and the cap multiplier
                    // are device-supplied.
                    if !gate::mmio_within_grant(notify_off, gate::NOTIFY_REG_WIDTH, entry.bar_len) {
                        let _ = crate::virtio::transport::mmio::clear_queue(
                            entry.bar_phys,
                            common.offset,
                            setup.index,
                        );
                        crate::serial_println!(
                            "[SYSCALL] VIRTIO_SETUP_QUEUE: notify offset outside BAR grant"
                        );
                        return u64::MAX;
                    }
                    drop(table);
                    return setup_queue_epilogue(
                        cap.object_ref,
                        setup.index,
                        setup.size,
                        notify_off,
                    );
                }
            }
            // L15/lane-08 residual: an MMIO verb must never report success
            // for work the kernel did not perform. Reached only when
            // `pci-program` is compiled out (every registered device has
            // `common_cfg: Some` — `register_device` requires `mmio_bar()`),
            // so the queue-select/MMIO path above cannot run: fail closed
            // instead of returning `0` for an unprogrammed queue.
            u64::MAX
        }
        #[cfg(feature = "virtio")]
        SYS_VIRTIO_NOTIFY => {
            let cap = match lookup_typed_cptr(frame.rdi, CapType::VirtioDevice, CapRights::WRITE) {
                Ok(c) => c,
                Err(_) => return u64::MAX,
            };
            let table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
            let idx = match usize::try_from(cap.object_ref) {
                Ok(i) => i,
                Err(_) => return u64::MAX,
            };
            if idx >= crate::virtio::handoff::MAX_VIRTIO_DEVICES {
                return u64::MAX;
            }
            let entry = match table[idx].as_ref() {
                Some(e) if e.active => e,
                _ => return u64::MAX,
            };
            #[cfg(feature = "pci-program")]
            {
                // The doorbell index is user input: it must decode to u16
                // and name a queue that was actually armed by SETUP_QUEUE.
                // Each armed queue carries its own doorbell offset — the
                // former single-offset model wrote EVERY index to queue
                // 0's register.
                let (queue_idx, off) =
                    match crate::virtio::queue_gate::notify_target(&entry.queues, frame.rsi) {
                        Ok(t) => t,
                        Err(_) => return u64::MAX,
                    };
                if crate::virtio::transport::mmio::notify_queue(entry.bar_phys, off, queue_idx)
                    .is_ok()
                {
                    return 0;
                }
                return u64::MAX;
            }
            // L15/lane-08: without the PCI MMIO surface the doorbell write
            // cannot run — fail closed rather than claim a notify happened.
            #[cfg(not(feature = "pci-program"))]
            u64::MAX
        }
        #[cfg(feature = "virtio")]
        SYS_VIRTIO_READ_ISR => {
            let cap = match lookup_typed_cptr(frame.rdi, CapType::VirtioDevice, CapRights::READ) {
                Ok(c) => c,
                Err(_) => return u64::MAX,
            };
            let idx = match usize::try_from(cap.object_ref) {
                Ok(i) => i,
                Err(_) => return u64::MAX,
            };
            if idx >= crate::virtio::handoff::MAX_VIRTIO_DEVICES {
                return u64::MAX;
            }
            // Copy the hardware facts out under the table lock and release it
            // before accessing the handoff table again; the spin mutex is
            // non-reentrant.
            let (bar_phys, isr_off, bar_len) = {
                let table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
                match table[idx].as_ref() {
                    Some(e) if e.active => match e.device.isr_cfg {
                        Some(isr) => (e.bar_phys, isr.offset, e.bar_len),
                        // A device registered without an ISR capability
                        // (legal — MSI-X devices need no ISR read) has no
                        // status register: "nothing pending" is a true
                        // device fact here, not an unimplemented verb.
                        _ => return 0,
                    },
                    _ => return u64::MAX,
                }
            };
            // The cap-supplied ISR offset must address inside the granted
            // BAR — a wild offset would volatile-read outside the grant.
            if !crate::virtio::queue_gate::mmio_within_grant(
                isr_off as u64,
                crate::virtio::queue_gate::ISR_REG_WIDTH,
                bar_len,
            ) {
                return u64::MAX;
            }
            #[cfg(feature = "pci-program")]
            {
                #[cfg(feature = "storage-d1")]
                if !crate::virtio::boot_selftest::D1_FAULT_LOGGED
                    .load(core::sync::atomic::Ordering::Acquire)
                {
                    if let Some((fsts, low, high)) = crate::iommu::intel_fault_snapshot() {
                        if fsts != 0 {
                            crate::virtio::boot_selftest::D1_FAULT_LOGGED
                                .store(true, core::sync::atomic::Ordering::Release);
                            crate::serial_println!(
                                "[D1] IOMMU fault fsts={:#x} frcd={:#x}:{:#x}",
                                fsts,
                                high,
                                low
                            );
                        }
                    }
                }
                return match crate::virtio::transport::mmio::read_isr_status(bar_phys, isr_off) {
                    Ok(v) => v as u64,
                    Err(_) => u64::MAX,
                };
            }
            // L15/lane-08: `pci-program` compiled out — the ISR register
            // exists but cannot be read. Fail closed; `0` would fabricate
            // a "no interrupt pending" device fact.
            #[cfg(not(feature = "pci-program"))]
            u64::MAX
        }
        #[cfg(feature = "virtio")]
        SYS_VIRTIO_GET_STATUS => {
            let cap = match lookup_typed_cptr(frame.rdi, CapType::VirtioDevice, CapRights::READ) {
                Ok(c) => c,
                Err(_) => return u64::MAX,
            };
            let table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
            let idx = match usize::try_from(cap.object_ref) {
                Ok(i) => i,
                Err(_) => return u64::MAX,
            };
            if idx >= crate::virtio::handoff::MAX_VIRTIO_DEVICES {
                return u64::MAX;
            }
            let entry = match table[idx].as_ref() {
                Some(e) if e.active => e,
                _ => return u64::MAX,
            };
            #[cfg(feature = "pci-program")]
            {
                if let Some(common) = entry.device.common_cfg {
                    if !crate::virtio::queue_gate::mmio_within_grant(
                        common.offset as u64,
                        crate::virtio::queue_gate::COMMON_CFG_EXTENT,
                        entry.bar_len,
                    ) {
                        return u64::MAX;
                    }
                    return match crate::virtio::transport::mmio::get_device_status(
                        entry.bar_phys,
                        common.offset,
                    ) {
                        Ok(v) => v as u64,
                        Err(_) => u64::MAX,
                    };
                }
            }
            // L15/lane-08: `pci-program` compiled out — the status register
            // cannot be read. Fail closed; `0` would fabricate a status.
            u64::MAX
        }
        #[cfg(feature = "virtio")]
        SYS_VIRTIO_SET_STATUS => {
            let cap = match lookup_typed_cptr(frame.rdi, CapType::VirtioDevice, CapRights::WRITE) {
                Ok(c) => c,
                Err(_) => return u64::MAX,
            };
            let table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
            let idx = match usize::try_from(cap.object_ref) {
                Ok(i) => i,
                Err(_) => return u64::MAX,
            };
            if idx >= crate::virtio::handoff::MAX_VIRTIO_DEVICES {
                return u64::MAX;
            }
            let entry = match table[idx].as_ref() {
                Some(e) if e.active => e,
                _ => return u64::MAX,
            };
            #[cfg(feature = "pci-program")]
            {
                if let Some(common) = entry.device.common_cfg {
                    if !crate::virtio::queue_gate::mmio_within_grant(
                        common.offset as u64,
                        crate::virtio::queue_gate::COMMON_CFG_EXTENT,
                        entry.bar_len,
                    ) {
                        return u64::MAX;
                    }
                    // Feature negotiation must precede DRIVER_OK: a modern
                    // (disable-legacy) device refuses to process queues until
                    // VIRTIO_F_VERSION_1 is acknowledged, and behind the
                    // intel-iommu the device also advertises
                    // VIRTIO_F_IOMMU_PLATFORM, which the driver must accept
                    // for its DMA to be translated. Accept only VERSION_1 and
                    // IOMMU_PLATFORM: in particular, accepting RING_PACKED
                    // while supplying split-ring geometry prevents completion.
                    // FEATURES_OK is added on the same write.
                    let status = match u8::try_from(frame.rsi) {
                        Ok(s) => s,
                        Err(_) => return u64::MAX,
                    };
                    if status & 0x04 != 0 {
                        let feats = match crate::virtio::transport::mmio::read_device_features(
                            entry.bar_phys,
                            common.offset,
                        ) {
                            Ok(v) => v,
                            Err(_) => return u64::MAX,
                        };
                        // The accept mask is device-class policy: blk (and
                        // every non-net device) keeps VERSION_1|IOMMU_PLATFORM
                        // only; a virtio-net entry additionally accepts
                        // MAC|STATUS so the claimer's `SYS_VIRTIO_READ_CFG`
                        // MAC/link reads carry negotiated truth.
                        let supported =
                            feats & crate::virtio::net::claim_feature_mask(&entry.device);
                        if supported & (1u64 << 32) == 0 {
                            return u64::MAX;
                        }
                        if crate::virtio::transport::mmio::write_driver_features(
                            entry.bar_phys,
                            common.offset,
                            supported,
                        )
                        .is_err()
                        {
                            return u64::MAX;
                        }
                        if crate::virtio::transport::mmio::set_device_status(
                            entry.bar_phys,
                            common.offset,
                            status | 0x08,
                        )
                        .is_err()
                        {
                            return u64::MAX;
                        }
                        return 0;
                    }
                    if crate::virtio::transport::mmio::set_device_status(
                        entry.bar_phys,
                        common.offset,
                        status,
                    )
                    .is_err()
                    {
                        return u64::MAX;
                    }
                    // Status 0 is a full virtio device reset (§2.1.2 /
                    // §4.1.4.3.1): the device forgot every programmed queue
                    // and the session's DMA window. Retire the kernel
                    // records so re-initialization can proceed — a stale
                    // armed record would wedge re-setup on
                    // AlreadyConfigured and a stale window on
                    // OrderingViolation (Lane-08 lifecycle fix).
                    if status == 0 {
                        drop(table);
                        if crate::virtio::handoff::device_reset(cap.object_ref).is_err() {
                            return u64::MAX;
                        }
                    }
                    return 0;
                }
            }
            // L15/lane-08: `pci-program` compiled out — the status write
            // cannot run. Fail closed; `0` would claim a device state
            // transition the kernel never performed.
            u64::MAX
        }
        #[cfg(feature = "virtio")]
        SYS_VIRTIO_DMA_MAP => {
            let cap = match lookup_typed_cptr(frame.rdi, CapType::VirtioDevice, CapRights::WRITE) {
                Ok(c) => c,
                Err(_) => return u64::MAX,
            };
            let table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
            let idx = match usize::try_from(cap.object_ref) {
                Ok(i) => i,
                Err(_) => return u64::MAX,
            };
            if idx >= crate::virtio::handoff::MAX_VIRTIO_DEVICES {
                return u64::MAX;
            }
            let entry = match table[idx].as_ref() {
                Some(e) if e.active => e,
                _ => return u64::MAX,
            };
            let vaddr = frame.rsi;
            let len = frame.rdx;
            let perms_raw = frame.r10;
            let perms = crate::platform::broker::DmaPermissions {
                read: (perms_raw & 1) != 0,
                write: (perms_raw & 2) != 0,
            };
            if let Err(err) = entry.authority.authorize(vaddr, len, perms) {
                crate::serial_println!(
                    "[SYSCALL] DMA_MAP: entry authority rejected vaddr {:#x} len {:#x} ({:?})",
                    vaddr,
                    len,
                    err
                );
                return u64::MAX;
            }
            // T6: validate alignment, translate every page in the caller's VSpace,
            // and reject if the physical backing is not a contiguous, mapped range.
            if vaddr % PAGE_SIZE != 0 || len == 0 || len % PAGE_SIZE != 0 {
                crate::serial_println!(
                    "[SYSCALL] DMA_MAP: vaddr {:#x} or len {:#x} not page-aligned",
                    vaddr,
                    len
                );
                return u64::MAX;
            }
            let vspace_root = match current_vspace_root() {
                Ok(r) => r,
                Err(_) => {
                    crate::serial_println!("[SYSCALL] DMA_MAP: caller has no vspace root");
                    return u64::MAX;
                }
            };
            // L13-2: no walk pin needed - the caller's own VSpace is
            // CPU-affine and thread-referenced for the whole syscall.
            let vmm = PageTableManager::new_for_process(vspace_root);
            let phys = match validate_dma_window(&vmm, vaddr, len) {
                Ok(p) => p,
                Err(reason) => {
                    crate::serial_println!(
                        "[SYSCALL] DMA_MAP: {} (vaddr {:#x}, len {:#x})",
                        reason,
                        vaddr,
                        len
                    );
                    return u64::MAX;
                }
            };
            let iommu_perms = crate::iommu::DmaPerms {
                read: perms.read,
                write: perms.write,
            };
            drop(table);
            dma_map_and_record(cap.object_ref, vaddr, phys.as_u64(), len, iommu_perms)
        }
        #[cfg(feature = "virtio")]
        SYS_VIRTIO_DMA_UNMAP => {
            // RDI = VirtioDevice cap (WRITE), RSI = iova, RDX = len.
            // Lane-08 audit closeout (L12 surface flags): the return code
            // must tell the truth about whether anything was unmapped.
            let cap = match lookup_typed_cptr(frame.rdi, CapType::VirtioDevice, CapRights::WRITE) {
                Ok(c) => c,
                Err(_) => return u64::MAX,
            };
            let table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
            let idx = match usize::try_from(cap.object_ref) {
                Ok(i) => i,
                Err(_) => return u64::MAX,
            };
            if idx >= crate::virtio::handoff::MAX_VIRTIO_DEVICES {
                return u64::MAX;
            }
            let entry = match table[idx].as_ref() {
                Some(e) if e.active => e,
                _ => return u64::MAX,
            };
            #[cfg(not(feature = "iommu-program"))]
            {
                // No IOMMU backend exists in this build and
                // SYS_VIRTIO_DMA_MAP fails closed (dma_map_and_record ->
                // u64::MAX), so nothing could ever have been mapped through
                // this verb's pair - reporting success would be a lie.
                // TYPED-STUB contract: the caller learns the operation is
                // unsupported, matching the reserved 67-69 arms.
                let _ = entry;
                crate::serial_println!(
                    "[VIRTIO] DMA_UNMAP unsupported: no IOMMU backend in this build"
                );
                crate::syscall::abi::SYS_ERR_DMA_UNSUPPORTED
            }
            #[cfg(feature = "iommu-program")]
            {
                let iova = frame.rsi;
                let len = frame.rdx;
                // A bound device with no programmed domain has no backend
                // for this verb — typed unsupported, not a silent success.
                let domain = match entry.iommu_domain {
                    Some(domain) => domain,
                    None => return crate::syscall::abi::SYS_ERR_DMA_UNSUPPORTED,
                };
                // Exact-match contract (R0.6 §2.5 parity with
                // SYS_DMA_UNMAP): the pair must name the recorded DMA
                // window; unmap-of-unmapped is a typed denial, not a
                // silent hardware no-op. Gated BEFORE any hardware write
                // so a denial leaves zero side effects.
                if crate::virtio::handoff::unmap_window_exact(entry, iova, len).is_err() {
                    crate::serial_println!(
                        "[VIRTIO] DMA_UNMAP denied: no exact recorded window iova={:#x} len={:#x}",
                        iova,
                        len
                    );
                    return crate::syscall::abi::SYS_ERR_DMA_DENIED;
                }
                if crate::iommu::unmap_domain_iova(domain, crate::iommu::Iova(iova), len)
                    .is_err()
                {
                    return u64::MAX;
                }
                // G-19-2: the global IOTLB invalidate must complete
                // BEFORE the window record retires — a failed flush
                // keeps the record as live evidence that the device
                // may still translate through a stale TLB entry.
                if crate::iommu::flush_domain_iotlb().is_err() {
                    return u64::MAX;
                }
                drop(table);
                // Backend unmap + IOTLB flush committed — retire the
                // recorded window so a repeated unmap of this range
                // reports nothing-mapped (the exact-match gate above
                // guarantees a retireable record exists).
                crate::virtio::handoff::retire_window(cap.object_ref, iova, len);
                0
            }
        }
        #[cfg(feature = "virtio")]
        crate::syscall::abi::SYS_VIRTIO_BIND => {
            // RDI = destination CNode CPtr (caller-owned), RSI = slot,
            // RDX = Policy authority CPtr (WRITE — system-manager gate),
            // R10 = device handle. Rights are fixed by policy (RW+GRANT+REVOKE).
            // L14 (sec-capiso): device claim is a root-gated op — the
            // caller must present the bootstrap-seeded Policy authority
            // token that SYS_TCB_MIGRATE / SYS_POLICY_INJECT already
            // require. Previously any CSpace could claim a registered,
            // unclaimed device (mint-once was the only latch): a non-root
            // task racing the loader could steal the virtio-blk handoff
            // and drive queues/notify/ISR plus broker-authorized DMA.
            if lookup_typed_cptr(frame.rdx, CapType::Policy, CapRights::WRITE).is_err() {
                crate::serial_println!("[SYSCALL] SYS_VIRTIO_BIND: Policy authority cap required");
                return u64::MAX;
            }
            let dest_slot = match usize::try_from(frame.rsi) {
                Ok(s) => s,
                Err(_) => return u64::MAX,
            };
            let root = match current_cspace_root() {
                Ok(r) => r,
                Err(_) => return u64::MAX,
            };
            if lookup_typed_cptr(frame.rdi, CapType::CNode, CapRights::WRITE).is_err() {
                return u64::MAX;
            }
            let rights = CapRights::READ | CapRights::WRITE | CapRights::GRANT | CapRights::REVOKE;
            let mut space = crate::cap::space::CAP_SPACE.lock();
            let outcome = space.bind_virtio_to_cnode_slot(
                root.object_ref,
                frame.rdi,
                dest_slot,
                frame.r10,
                rights,
            );
            drop(space);
            match outcome {
                Ok(()) => {
                    crate::serial_println!("[PHASE4] capability handoff complete");
                    0
                }
                Err(err) => {
                    crate::serial_println!("[PHASE4] capability handoff FAIL reason={}", err);
                    u64::MAX
                }
            }
        }
        #[cfg(feature = "virtio")]
        crate::syscall::abi::SYS_VIRTIO_READ_CFG => {
            // Lane-08 round-5 (netd seam): RDI = VirtioDevice cap (READ),
            // RSI = device_cfg-relative offset, RDX = width (1|2|4|8).
            // Read-only device-config facts — the virtio-net claimer
            // reads its MAC here; a device with no `device_cfg` window
            // (blk) or a read outside the cap's own extent / the granted
            // BAR refuses fail-closed.
            let cap = match lookup_typed_cptr(frame.rdi, CapType::VirtioDevice, CapRights::READ) {
                Ok(c) => c,
                Err(_) => return u64::MAX,
            };
            let idx = match usize::try_from(cap.object_ref) {
                Ok(i) => i,
                Err(_) => return u64::MAX,
            };
            if idx >= crate::virtio::handoff::MAX_VIRTIO_DEVICES {
                return u64::MAX;
            }
            let (bar_phys, cfg_off, cfg_len, bar_len) = {
                let table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
                match table[idx].as_ref() {
                    Some(e) if e.active => match e.device.device_cfg {
                        Some(cfg) => (e.bar_phys, cfg.offset, cfg.length, e.bar_len),
                        _ => return u64::MAX,
                    },
                    _ => return u64::MAX,
                }
            };
            let width = match frame.rdx {
                1 | 2 | 4 | 8 => frame.rdx,
                _ => return u64::MAX,
            };
            let end = match frame.rsi.checked_add(width) {
                Some(e) => e,
                None => return u64::MAX,
            };
            if end > u64::from(cfg_len)
                || !crate::virtio::queue_gate::mmio_within_grant(
                    u64::from(cfg_off).saturating_add(frame.rsi),
                    width,
                    bar_len,
                )
            {
                return u64::MAX;
            }
            #[cfg(feature = "pci-program")]
            {
                use crate::virtio::transport::mmio;
                // cfg_off is u32 and rsi+width <= cfg_len was just proven,
                // so the absolute offset can only overflow the u32 BAR
                // index space on a corrupt entry — try_from keeps it
                // fail-closed instead of truncating.
                let abs = match u64::from(cfg_off)
                    .checked_add(frame.rsi)
                    .and_then(|a| u32::try_from(a).ok())
                {
                    Some(a) => a,
                    None => return u64::MAX,
                };
                let v = match width {
                    1 => mmio::read_bar8(bar_phys, abs).map(u64::from),
                    2 => mmio::read_bar16(bar_phys, abs).map(u64::from),
                    4 => mmio::read_bar32(bar_phys, abs).map(u64::from),
                    _ => mmio::read_bar64(bar_phys, abs),
                };
                return match v {
                    Ok(v) => v,
                    Err(_) => u64::MAX,
                };
            }
            // `pci-program` compiled out — no BAR surface exists; fail
            // closed rather than fabricate a config byte.
            #[cfg(not(feature = "pci-program"))]
            u64::MAX
        }
        #[cfg(all(feature = "virtio", feature = "pci-program"))]
        crate::syscall::abi::SYS_VIRTIO_ROUNDTRIP_RESULT => virtio_roundtrip_result(frame),
        crate::syscall::abi::SYS_VM_CREATE => {
            // RDI = authority CPtr (tagged VirtioDevice grant, WRITE),
            // RSI = destination CNode CPtr, RDX = destination slot,
            // R10 = backend hint (0=auto, 1=VMX, 2=SVM).
            // RAX (out) = backend kind (1|2) or MAX. Fail-closed: a
            // probe/provision/authority failure creates nothing.
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_ref,
                Err(_) => return u64::MAX,
            };
            let dest_slot = match usize::try_from(frame.rdx) {
                Ok(s) => s,
                Err(_) => return u64::MAX,
            };
            let probe = match crate::vm::probe_backend(frame.r10) {
                Ok(p) => p,
                Err(err) => {
                    crate::serial_println!("[VM] SYS_VM_CREATE: {}", err.as_str());
                    return u64::MAX;
                }
            };
            // Provision backend payloads before taking CAP_SPACE — PMM
            // allocations run outside the lock; failure frees nothing.
            let vm_state = match crate::vm::provision_vm_state(&probe) {
                Ok(s) => s,
                Err(err) => {
                    crate::serial_println!("[VM] SYS_VM_CREATE: {}", err.as_str());
                    return u64::MAX;
                }
            };
            let gmem_state = match crate::vm::provision_gmem_state(&probe) {
                Ok(s) => s,
                Err(err) => {
                    crate::serial_println!("[VM] SYS_VM_CREATE: {}", err.as_str());
                    return u64::MAX;
                }
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.vm_create(
                caller_root,
                frame.rdi,
                frame.rsi,
                dest_slot,
                probe.backend,
                vm_state,
                gmem_state,
            ) {
                Ok(kind) => {
                    crate::serial_println!("[VM] SYS_VM_CREATE: backend kind={}", kind);
                    kind
                }
                Err(err) => {
                    crate::serial_println!("[VM] SYS_VM_CREATE: {}", err.as_str());
                    err.as_return_code()
                }
            }
        }
        crate::syscall::abi::SYS_VCPU_CREATE => {
            // RDI = Vm CPtr (WRITE), RSI = dest CNode CPtr, RDX = dest
            // slot. RAX (out) = vcpu table index or MAX.
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_ref,
                Err(_) => return u64::MAX,
            };
            let dest_slot = match usize::try_from(frame.rdx) {
                Ok(s) => s,
                Err(_) => return u64::MAX,
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.vcpu_create(caller_root, frame.rdi, frame.rsi, dest_slot) {
                Ok(idx) => idx,
                Err(err) => {
                    crate::serial_println!("[VM] SYS_VCPU_CREATE: {}", err.as_str());
                    err.as_return_code()
                }
            }
        }
        crate::syscall::abi::SYS_VM_DERIVE_GMEM => {
            // RDI = Vm CPtr (GRANT), RSI = dest CNode CPtr, RDX = dest
            // slot. The GuestMemory cap lands as a CDT child of the Vm
            // cap (§1.4/§9.8 ancestry).
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_ref,
                Err(_) => return u64::MAX,
            };
            let dest_slot = match usize::try_from(frame.rdx) {
                Ok(s) => s,
                Err(_) => return u64::MAX,
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.vm_derive_gmem(caller_root, frame.rdi, frame.rsi, dest_slot) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[VM] SYS_VM_DERIVE_GMEM: {}", err.as_str());
                    err.as_return_code()
                }
            }
        }
        crate::syscall::abi::SYS_GMEM_MAP => {
            // RDI = GuestMemory CPtr (WRITE), RSI = Frame CPtr (WRITE),
            // RDX = GPA, R10 = perms. Both capabilities must carry WRITE.
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_ref,
                Err(_) => return u64::MAX,
            };
            let perms = match crate::vm::gmap_perms_from_bits(frame.r10) {
                Ok(p) => p,
                Err(err) => {
                    crate::serial_println!("[VM] SYS_GMEM_MAP: {}", err.as_str());
                    return err.as_return_code();
                }
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.gmem_map(caller_root, frame.rdi, frame.rsi, frame.rdx, perms) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[VM] SYS_GMEM_MAP: {}", err.as_str());
                    err.as_return_code()
                }
            }
        }
        crate::syscall::abi::SYS_GMEM_UNMAP => {
            // RDI = GuestMemory CPtr (WRITE), RSI = GPA.
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_ref,
                Err(_) => return u64::MAX,
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.gmem_unmap(caller_root, frame.rdi, frame.rsi) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[VM] SYS_GMEM_UNMAP: {}", err.as_str());
                    err.as_return_code()
                }
            }
        }
        crate::syscall::abi::SYS_VM_INJECT_INTERRUPT => {
            // RDI = Vm CPtr (WRITE), RSI = vector.
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_ref,
                Err(_) => return u64::MAX,
            };
            // Fail-closed: a vector > 0xFF is rejected, never `as`-truncated
            // (0x100 would otherwise land silently on vector 0).
            let vector = match narrow_arg::<u8>(frame.rsi) {
                Some(v) => v,
                None => return crate::syscall::abi::SYS_ERR_VM_INVALID,
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.vm_inject_interrupt(caller_root, frame.rdi, vector) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[VM] SYS_VM_INJECT_INTERRUPT: {}", err.as_str());
                    err.as_return_code()
                }
            }
        }
        crate::syscall::abi::SYS_VM_SET_MSR_INTERCEPT => {
            // RDI = Vm CPtr (WRITE), RSI = MSR index, RDX = flags.
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_ref,
                Err(_) => return u64::MAX,
            };
            // Fail-closed: out-of-range MSR index / flag bits are rejected,
            // never `as`-truncated to a different intercept.
            let msr = match narrow_arg::<u32>(frame.rsi) {
                Some(m) => m,
                None => return crate::syscall::abi::SYS_ERR_VM_INVALID,
            };
            let flags = match narrow_arg::<u8>(frame.rdx) {
                Some(f) => f,
                None => return crate::syscall::abi::SYS_ERR_VM_INVALID,
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.vm_set_msr_intercept(caller_root, frame.rdi, msr, flags) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[VM] SYS_VM_SET_MSR_INTERCEPT: {}", err.as_str());
                    err.as_return_code()
                }
            }
        }
        crate::syscall::abi::SYS_VM_SET_IO_INTERCEPT => {
            // RDI = Vm CPtr (WRITE), RSI = port, RDX = flags.
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_ref,
                Err(_) => return u64::MAX,
            };
            // Fail-closed: an I/O port > 0xFFFF or flag bits > 0xFF are
            // rejected, never `as`-truncated (0x1_0000 would land on port 0).
            let port = match narrow_arg::<u16>(frame.rsi) {
                Some(p) => p,
                None => return crate::syscall::abi::SYS_ERR_VM_INVALID,
            };
            let flags = match narrow_arg::<u8>(frame.rdx) {
                Some(f) => f,
                None => return crate::syscall::abi::SYS_ERR_VM_INVALID,
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.vm_set_io_intercept(caller_root, frame.rdi, port, flags) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[VM] SYS_VM_SET_IO_INTERCEPT: {}", err.as_str());
                    err.as_return_code()
                }
            }
        }
        crate::syscall::abi::SYS_VCPU_RUN => {
            // §9.4: resolve, validate, enter the run latch, run, decode the
            // exit, and return it in RDX/R8/R9.  The runner is the current
            // scheduler thread, not a CPtr.
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_ref,
                Err(_) => return u64::MAX,
            };
            let runner = match crate::sched::scheduler::current_thread_idx() {
                Some(idx) => idx,
                None => {
                    crate::serial_println!("[VM] SYS_VCPU_RUN: no current thread");
                    return u64::MAX;
                }
            };
            // Checked narrowing (L15): the CPU index is kernel-internal and
            // bounded by MAX_CPUS upstream, but the u8 store must still be
            // proven, never `as`-truncated onto another CPU's slot.
            let cpu = match u8::try_from(crate::mm::tlb::current_cpu_index()) {
                Ok(c) => c,
                Err(_) => {
                    crate::serial_println!("[VM] SYS_VCPU_RUN: cpu index out of u8 range");
                    return u64::MAX;
                }
            };

            // Mark the runner as entering a vCPU run *before* `CAP_SPACE`.
            let mut active = match crate::sched::scheduler::enter_vcpu_run(runner) {
                Some(guard) => guard,
                None => {
                    crate::serial_println!("[VM] SYS_VCPU_RUN: runner TCB not found");
                    return u64::MAX;
                }
            };

            let ctx = {
                let mut space = crate::cap::space::CAP_SPACE.lock();
                match space.vcpu_run_prepare(caller_root, frame.rdi, &mut active) {
                    Ok(ctx) => ctx,
                    Err(err) => {
                        crate::serial_println!("[VM] SYS_VCPU_RUN: {}", err.as_str());
                        return err.as_return_code();
                    }
                }
            };
            // `CAP_SPACE` is dropped: `VcpuObject::run` takes the vCPU latch.
            match unsafe { crate::vm::VcpuObject::run(ctx.vcpu, ctx.vm, ctx.gmem, cpu, runner) } {
                Ok(exit) => {
                    let (rdx, r8, r9) = exit.encode();
                    frame.rdx = rdx;
                    frame.r8 = r8;
                    frame.r9 = r9;
                    0
                }
                Err(err) => {
                    crate::serial_println!("[VM] SYS_VCPU_RUN: {}", err.as_str());
                    err.as_return_code()
                }
            }
            // `active` drops here and clears the runner marker.
        }
        crate::syscall::abi::SYS_VCPU_PAUSE => {
            // §9.4: set the vCPU's pause marker and (SVM) HLT intercept.
            // Requires `WRITE` on the `Vcpu` cap.  Cooperative: if the guest
            // never reaches an interceptable point, pause is deferred.
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_ref,
                Err(_) => return u64::MAX,
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.vcpu_pause(caller_root, frame.rdi) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[VM] SYS_VCPU_PAUSE: {}", err.as_str());
                    err.as_return_code()
                }
            }
        }
        crate::syscall::abi::SYS_DMA_DOMAIN_CREATE => {
            // R0.6 §2.3: RDI = authority CPtr (tagged VirtioDevice grant or
            // Vm cap, WRITE), RSI = destination CNode CPtr, RDX = slot.
            // RAX (out) = 1-based DmaDomain object id / MAX.
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_ref,
                Err(_) => return u64::MAX,
            };
            let dest_slot = match usize::try_from(frame.rdx) {
                Ok(s) => s,
                Err(_) => return u64::MAX,
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.dma_domain_create(caller_root, frame.rdi, frame.rsi, dest_slot) {
                Ok(id) => {
                    crate::serial_println!("[DMA] SYS_DMA_DOMAIN_CREATE: id={}", id);
                    id
                }
                Err(err) => {
                    crate::serial_println!("[DMA] SYS_DMA_DOMAIN_CREATE: {}", err.as_str());
                    err.as_return_code()
                }
            }
        }
        crate::syscall::abi::SYS_DMA_MAP => {
            // R0.6 §2.6 (ratified order, F-6): RDI = domain_cptr,
            // RSI = iova, RDX = frame_cptr, R10 = len, R8 = perms.
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_ref,
                Err(_) => return u64::MAX,
            };
            let perms = match u8::try_from(frame.r8) {
                Ok(p) => p,
                Err(_) => return crate::syscall::abi::SYS_ERR_DMA_INVALID,
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.dma_domain_map(
                caller_root,
                frame.rdi,
                frame.rdx,
                frame.rsi,
                frame.r10,
                perms,
            ) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[DMA] SYS_DMA_MAP: {}", err.as_str());
                    err.as_return_code()
                }
            }
        }
        crate::syscall::abi::SYS_DMA_UNMAP => {
            // R0.6 §2.5: RDI = domain_cptr, RSI = iova, RDX = len.
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_ref,
                Err(_) => return u64::MAX,
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.dma_domain_unmap(caller_root, frame.rdi, frame.rsi, frame.rdx) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[DMA] SYS_DMA_UNMAP: {}", err.as_str());
                    err.as_return_code()
                }
            }
        }
        crate::syscall::abi::SYS_DMA_DOMAIN_QUIESCE => {
            // R0.6 §3.2: RDI = domain_cptr.
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_ref,
                Err(_) => return u64::MAX,
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.dma_domain_quiesce(caller_root, frame.rdi) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[DMA] SYS_DMA_DOMAIN_QUIESCE: {}", err.as_str());
                    err.as_return_code()
                }
            }
        }
        crate::syscall::abi::SYS_DMA_DOMAIN_GETFAULT => {
            // R0.6 §4.6: RDI = domain_cptr.  On a recorded fault, sets
            // RSI = reason, RDX = IOVA, R10 = device_attachment_id and
            // returns 0.  Returns u64::MAX when no fault is recorded.
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_ref,
                Err(_) => return u64::MAX,
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.dma_domain_get_fault(caller_root, frame.rdi) {
                Ok(Some(fault)) => {
                    frame.rsi = fault.reason;
                    frame.rdx = fault.iova;
                    frame.r10 = fault.device_attachment_id;
                    0
                }
                Ok(None) => u64::MAX,
                Err(err) => {
                    crate::serial_println!("[DMA] SYS_DMA_DOMAIN_GETFAULT: {}", err.as_str());
                    err.as_return_code()
                }
            }
        }
        crate::syscall::abi::SYS_DMA_ATTACH_DEVICE => {
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_ref,
                Err(_) => return u64::MAX,
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.dma_domain_attach_device(caller_root, frame.rdi, frame.r8) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[DMA] SYS_DMA_ATTACH_DEVICE: {}", err.as_str());
                    err.as_return_code()
                }
            }
        }
        crate::syscall::abi::SYS_DMA_DETACH_DEVICE => {
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_ref,
                Err(_) => return u64::MAX,
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.dma_domain_detach_device(caller_root, frame.rdi, frame.r8) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[DMA] SYS_DMA_DETACH_DEVICE: {}", err.as_str());
                    err.as_return_code()
                }
            }
        }
        crate::syscall::abi::SYS_DMA_DOMAIN_BIND_NOTIFICATION => {
            // R0.6 §4.6: RDI = domain_cptr (WRITE on the DmaDomain
            // cap), RSI = notification_cptr (WRITE — the
            // signal-authority right `SYS_INTERRUPT_BIND` also
            // requires of its notification). Both caps resolve inside
            // the caller's own CSpace — the owner can only bind a
            // Notification it already holds (ADR-0010: the bind
            // grants no new authority). The stored binding is the
            // generation-exact registry handle of the live instance
            // (R-16-D): a fault can never reach a recycled occupant.
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_ref,
                Err(_) => return u64::MAX,
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.dma_domain_bind_notification(caller_root, frame.rdi, frame.rsi) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!(
                        "[DMA] SYS_DMA_DOMAIN_BIND_NOTIFICATION: {}",
                        err.as_str()
                    );
                    err.as_return_code()
                }
            }
        }
        crate::syscall::abi::SYS_DMA_DOMAIN_INVALIDATE => {
            // Verb 68 (F-19 / contract §5): RDI = domain_cptr (WRITE on
            // the DmaDomain cap, resolved generation-exactly),
            // RSI = iova, RDX = len — both page-aligned, len > 0. The
            // domain must hold a materialized GuestCandidate IOMMU
            // domain with bound authority; the invalidation issues
            // through the real backend ops (AMD-Vi ranged/whole
            // INVALIDATE_IOMMU_PAGES; VT-d DID-selective IOTLB_IVT)
            // with bounded polls — no bookkeeping mutation precedes or
            // follows the hardware proof.
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_ref,
                Err(_) => return u64::MAX,
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.dma_domain_invalidate(caller_root, frame.rdi, frame.rsi, frame.rdx) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[DMA] SYS_DMA_DOMAIN_INVALIDATE: {}", err.as_str());
                    err.as_return_code()
                }
            }
        }
        crate::syscall::abi::SYS_DMA_DEVICE_QUIESCE => {
            // Verb 69 (contract §5): RDI = device_cptr (WRITE on the
            // VirtioDevice cap) + a live (device, domain, generation)
            // attachment record. Transport stop → armed-queue drain →
            // IOMMU event drain, THEN the armed-queue table clears — a
            // refusal mutates nothing.
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_ref,
                Err(_) => return u64::MAX,
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.dma_device_quiesce(caller_root, frame.rdi) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[DMA] SYS_DMA_DEVICE_QUIESCE: {}", err.as_str());
                    err.as_return_code()
                }
            }
        }
        SYS_TCB_STATE => {
            // Lane-07 lazy liveness (registry lookup sweep):
            // RDI = tid — the unforgeable kernel-delivered `sender_tid`
            // a REGISTER bound to the name. Read-only and cap-free: the
            // tid is the same identity the IPC receive path already
            // discloses, and the probe grants no authority over the
            // thread (contrast: minting the registry a service TCB cap
            // would hand it delete/suspend — strictly more authority).
            // RAX = schedulable ThreadState, or u64::MAX when the tid
            // names nothing live (absent slot, dying, or permanently
            // Inactive). Suspended/Faulted stay live — a supervisor can
            // still resume them, so the binding keeps resolving.
            scheduler::tid_state_if_live(frame.rdi)
                .map(|state| state as u64)
                .unwrap_or(u64::MAX)
        }
        crate::syscall::abi::SYS_KLOG_READ => {
            // Lane-01 `dmesg` surface: RDI = user dst, RSI = len,
            // RDX = flags, R10 = Policy authority CPtr (consuming modes
            // only). Returns (dropped_total << 32) | bytes_moved.
            //
            // Hark F-5 (docs/hark-security-findings-c3073c1.md):
            // * strict decode — unknown flag bits (and CLEAR|PEEK) fail
            //   closed with `u64::MAX` instead of being ignored;
            // * PEEK stays cap-free: it discloses only bytes that already
            //   leave the machine on COM1 and mutates nothing (the verb's
            //   original intent);
            // * Consume / CLEAR advance the SHARED read cursor — erasing
            //   evidence for every other reader — so they need a Policy
            //   cap with READ (any Policy token: root's bootstrap cap or a
            //   READ-attenuated mint of it, which confers no other
            //   authority since every other Policy verb demands WRITE);
            // * the cursor advances only after `copy_to_user` succeeded,
            //   so a faulting buffer no longer erases unreceived bytes.
            let mode = match crate::klog::klog_read_mode(frame.rdx) {
                Some(mode) => mode,
                None => {
                    crate::serial_println!("[SYSCALL] SYS_KLOG_READ: unknown flags");
                    return u64::MAX;
                }
            };
            if mode.requires_authority()
                && lookup_typed_cptr(frame.r10, CapType::Policy, CapRights::READ).is_err()
            {
                crate::serial_println!("[SYSCALL] SYS_KLOG_READ: Policy authority cap required");
                return u64::MAX;
            }
            if mode == crate::klog::KlogReadMode::Clear {
                // `dmesg -c`: advance the read cursor to the write head,
                // discard without copying (dst is ignored, may be null).
                let discarded = crate::klog::KLOG.drain() as u64;
                (crate::klog::KLOG.dropped_total() << 32) | discarded
            } else {
                let consume = mode == crate::klog::KlogReadMode::Consume;
                let mut total: u64 = 0;
                let len = usize::try_from(frame.rsi).unwrap_or(usize::MAX);
                let mut remaining = len.min(crate::klog::KLOG_SIZE);
                let mut dst = frame.rdi;
                // PEEK walks forward by offset; Consume commits each chunk
                // so its offset is always 0 relative to the moved cursor.
                let mut peek_off: usize = 0;
                // 512 B kernel bounce: bounds the copy_to_user window and
                // never aliases the ring across a user-fault recovery.
                let mut kbuf = [0u8; 512];
                let mut err = false;
                while remaining > 0 {
                    let want = core::cmp::min(remaining, kbuf.len());
                    let (n, start) = crate::klog::KLOG.peek(peek_off, &mut kbuf[..want]);
                    if n == 0 {
                        break;
                    }
                    if crate::mm::usercopy::copy_to_user(dst, &kbuf[..n]).is_err() {
                        // Not committed: these bytes stay unread.
                        err = true;
                        break;
                    }
                    if consume {
                        crate::klog::KLOG.commit(start, n);
                    } else {
                        peek_off += n;
                    }
                    dst += n as u64;
                    total += n as u64;
                    remaining -= n;
                }
                if err && total == 0 {
                    crate::serial_println!("[SYSCALL] SYS_KLOG_READ: bad user range");
                    return u64::MAX;
                }
                // A fault after >=1 delivered chunk reports the partial
                // count (read(2) semantics): those bytes are in the
                // caller's buffer and — for Consume — already committed;
                // returning MAX would hide them.
                (crate::klog::KLOG.dropped_total() << 32) | total
            }
        }
        crate::syscall::abi::SYS_STALLWATCH => {
            // Lane-06 stall watchdog console (docs/ring0/STALLWATCH.md):
            // RDI = op, RSI/RDX = op args. Cap-free — same precedent as
            // SYS_KLOG_READ: arming only changes diagnostic verbosity;
            // the dump bytes already leave the machine on COM1.
            match frame.rdi {
                crate::syscall::abi::STALLWATCH_OP_ARM => {
                    crate::l04_stall_dump::arm();
                    crate::stallwatch::status()
                }
                crate::syscall::abi::STALLWATCH_OP_DISARM => {
                    crate::l04_stall_dump::disarm();
                    crate::stallwatch::status()
                }
                crate::syscall::abi::STALLWATCH_OP_MUTE => {
                    // arg0 = delay ticks, arg1 = duration ticks (each
                    // clamped to stallwatch::MUTE_MAX_TICKS inside).
                    crate::l04_stall_dump::schedule_mute(frame.rsi, frame.rdx);
                    crate::stallwatch::status()
                }
                crate::syscall::abi::STALLWATCH_OP_DUMP => {
                    crate::l04_stall_dump::dump_now();
                    crate::stallwatch::status()
                }
                crate::syscall::abi::STALLWATCH_OP_STATUS => crate::stallwatch::status(),
                _ => u64::MAX,
            }
        }
        crate::syscall::abi::SYS_GET_RANDOM => {
            // Lane-08 virtio-rng surface: RDI = user dst, RSI = len,
            // RDX = flags. Returns bytes copied (drain semantics — a
            // byte is served at most once). No cap required — the
            // bytes are device entropy the kernel owns; this only
            // makes them reachable from ring 3. Hark F-6: `len` is
            // clamped to `entropy::GET_RANDOM_MAX_LEN` (a quarter of
            // the pool) so one call can never empty the shared pool.
            if !crate::entropy::get_random_flags_ok(frame.rdx) {
                crate::serial_println!("[SYSCALL] SYS_GET_RANDOM: unknown flags");
                return u64::MAX;
            }
            // Refill hook: an empty pool on a `virtio-rng` build posts
            // one fresh device request through the retained queue —
            // real entropy, bounded poll, 0 on any refusal. Without
            // the feature this compiles to nothing and an empty pool
            // simply returns 0.
            #[cfg(feature = "virtio-rng")]
            {
                if crate::entropy::ENTROPY_POOL.available() == 0 {
                    let _ = crate::virtio::rng_boot::refill_pool();
                }
            }
            let mut total: u64 = 0;
            let mut remaining = crate::entropy::get_random_len(frame.rsi);
            let mut dst = frame.rdi;
            let mut kbuf = [0u8; crate::entropy::GET_RANDOM_MAX_BYTES];
            let mut err = false;
            while remaining > 0 {
                let want = core::cmp::min(remaining, kbuf.len());
                let n = crate::entropy::ENTROPY_POOL.read(&mut kbuf[..want]);
                if n == 0 {
                    break;
                }
                if crate::mm::usercopy::copy_to_user(dst, &kbuf[..n]).is_err() {
                    err = true;
                    break;
                }
                dst += n as u64;
                total += n as u64;
                remaining -= n;
            }
            if err {
                crate::serial_println!("[SYSCALL] SYS_GET_RANDOM: bad user range");
                return u64::MAX;
            }
            total

        }

        crate::syscall::abi::SYS_GUEST_RUN => {
            // Lane-04 host-console bridge: RDI selects the op
            // (`GUEST_RUN_OP_ATTACH` resumes a `~.`-parked session or
            // boots fresh, `GUEST_RUN_OP_FRESH` retires the park then
            // boots, `GUEST_RUN_OP_KILL` tears the parked session down
            // through the §9.5 doorbell flush). An attach parks this
            // thread in kernel for the session — same critical-section
            // discipline as the boot-time smoke — and returns a packed
            // report; KILL returns a `GUEST_KILL_*` code.
            crate::guest_console::sys_guest_run(frame.rdi)
        }
        _ => {
            crate::serial_println!("[SYSCALL] Unknown syscall: {}", syscall_num);
            u64::MAX // -1
        }
    };
    ret
}

#[cfg(feature = "virtio")]
#[allow(dead_code)]
fn idx_of(handle: u64) -> u64 {
    handle
}

/// T8b: after an IoPort capability is revoked, recompute the allowed I/O
/// port ranges for every thread whose CSpace root was affected. The
/// three-phase sweep keeps the lock order: THREADS -> CAP_SPACE -> THREADS.
fn recompute_ioport_ranges() {
    // Phase 1: under THREADS locks only, collect the cspace root of every
    // occupied thread slot. REV-01: retain the full cap so the Phase-2
    // lookup revalidates generation + edge — a dead or recycled root
    // contributes no ranges.
    let mut thread_roots: [(usize, Option<Capability>); scheduler::MAX_THREADS] =
        core::array::from_fn(|_| (0, None));
    let mut thread_count = 0;
    for idx in 0..scheduler::MAX_THREADS {
        if let Some(root_cap) =
            scheduler::with_tcb_mut(idx, |tcb| tcb.cspace_root.clone()).flatten()
        {
            thread_roots[thread_count] = (idx, Some(root_cap));
            thread_count += 1;
        }
    }
    if thread_count == 0 {
        return;
    }

    // Phase 2: under CAP_SPACE only, compute the remaining IoPort ranges for
    // each distinct cspace root. The distinct key is the exact handle —
    // two caps naming the same slot at different generations are distinct.
    let mut distinct: [(crate::cap::capability::ObjectHandle, [(u16, u16); 4]);
        scheduler::MAX_THREADS] = [(
        crate::cap::capability::ObjectHandle {
            id: 0,
            generation: 0,
        },
        [(0u16, 0u16); 4],
    ); scheduler::MAX_THREADS];
    let mut distinct_count = 0;
    {
        let space = crate::cap::space::CAP_SPACE.lock();
        for i in 0..thread_count {
            let Some(root_cap) = thread_roots[i].1.as_ref() else {
                continue;
            };
            let root = root_cap.object_handle();
            let mut found = false;
            for j in 0..distinct_count {
                if distinct[j].0 == root {
                    found = true;
                    break;
                }
            }
            if !found {
                distinct[distinct_count].0 = root;
                distinct[distinct_count].1 = if space.cap_usable(root_cap) {
                    space.ioport_ranges_for_root(root.id)
                } else {
                    [(0, 0); 4]
                };
                distinct_count += 1;
            }
        }
    }

    // Phase 3: under THREADS locks only, rewrite allowed_io_ranges for each
    // thread whose root lost or changed caps.
    for i in 0..thread_count {
        let idx = thread_roots[i].0;
        let root = thread_roots[i].1.as_ref().map(|cap| cap.object_handle());
        let mut ranges = [(0, 0); 4];
        for j in 0..distinct_count {
            if Some(distinct[j].0) == root {
                ranges = distinct[j].1;
                break;
            }
        }
        let _ = scheduler::with_tcb_mut(idx, |tcb| tcb.allowed_io_ranges = ranges);
    }
}

/// T6: translate every page of [vaddr, vaddr+len) in `vmm` and prove the
/// physical backing is mapped and contiguous. Returns the first HPA.
pub(crate) fn validate_dma_window(
    vmm: &PageTableManager,
    vaddr: u64,
    len: u64,
) -> Result<PhysAddr, &'static str> {
    if vaddr % PAGE_SIZE != 0 || len == 0 || len % PAGE_SIZE != 0 {
        return Err("vaddr/len not page-aligned");
    }
    // The window must live in the canonical user half — the per-page walk
    // translates in the caller's VSpace, and kernel-half PML4 entries are
    // shared, so an unchecked kernel address would translate (and then be
    // programmed as a device-visible IOVA for) kernel memory.
    match vaddr.checked_add(len) {
        Some(end) if end <= USER_CANONICAL_TOP + 1 => {}
        _ => return Err("DMA window outside canonical user range"),
    }
    let mut first_phys: Option<u64> = None;
    let mut next_phys: Option<u64> = None;
    let mut offset = 0u64;
    while offset < len {
        let va = VirtAddr::new(vaddr.checked_add(offset).ok_or("vaddr+offset overflow")?);
        let pa = match vmm.translate(va) {
            Some(p) => p.as_u64(),
            None => return Err("unmapped virtual page in DMA window"),
        };
        if offset == 0 {
            first_phys = Some(pa);
            next_phys = pa.checked_add(PAGE_SIZE);
        } else if Some(pa) != next_phys {
            return Err("non-contiguous physical backing");
        } else {
            next_phys = pa.checked_add(PAGE_SIZE);
        }
        offset += PAGE_SIZE;
    }
    first_phys.map(PhysAddr::new).ok_or("empty DMA window")
}

/// Deferred proofs (T6 DMA window, T8b IoPort recompute, usercopy window
/// hygiene) for the architect solo phase. Runs under bringup-self-tests.
#[cfg(feature = "bringup-self-tests")]
pub fn deferred_proofs_self_test() {
    test_dma_window_validation();
    test_ioport_recompute();
    crate::serial_println!("[SOLO] deferred proofs (T6, T8b, usercopy hygiene): PASS");
}

#[cfg(feature = "bringup-self-tests")]
fn test_dma_window_validation() {
    use crate::mm::pmm::PMM;

    const VA_BASE: u64 = 0x0000_4000_0000_0000;
    let active = crate::mm::vmm::active_pml4();
    let mut vmm = PageTableManager::new_for_process(active);

    // Build a non-adjacent pair: allocate three frames, free the middle.
    let mut pmm = PMM.lock();
    let a = pmm.allocate(0).expect("PMM frame for T6 test");
    let b = pmm.allocate(0).expect("PMM frame for T6 test");
    let mut second = pmm.allocate(0).expect("PMM frame for T6 test");
    let _ = pmm.free(b, 0);
    // If the allocator still handed an adjacent frame, park it (bounded)
    // and keep drawing until the pair is non-adjacent.
    let mut strays = [PhysAddr::ZERO; 16];
    let mut stray_count = 0usize;
    while second.as_u64() == a.as_u64().wrapping_add(PAGE_SIZE) && stray_count < 16 {
        strays[stray_count] = second;
        stray_count += 1;
        second = pmm.allocate(0).expect("PMM frame for T6 test");
    }
    drop(pmm);
    assert_ne!(
        second.as_u64(),
        a.as_u64().wrapping_add(PAGE_SIZE),
        "could not build a non-adjacent frame pair for T6"
    );

    let flags = PageFlags::PRESENT | PageFlags::USER | PageFlags::WRITABLE | PageFlags::NO_EXECUTE;
    vmm.map_page(VirtAddr::new(VA_BASE), a, flags)
        .expect("map T6 frame A");
    vmm.map_page(VirtAddr::new(VA_BASE + PAGE_SIZE), second, flags)
        .expect("map T6 frame B");

    // Defect-proof assertion: non-contiguous backing must be rejected.
    assert!(validate_dma_window(&vmm, VA_BASE, 2 * PAGE_SIZE).is_err());

    // Contiguous positive case: draw until two adjacent frames appear.
    let mut pmm = PMM.lock();
    let mut d = pmm.allocate(0).expect("PMM frame for T6 test");
    let mut e = pmm.allocate(0).expect("PMM frame for T6 test");
    let mut strays2 = [PhysAddr::ZERO; 16];
    let mut stray_count2 = 0usize;
    while e.as_u64() != d.as_u64().wrapping_add(PAGE_SIZE) && stray_count2 < 16 {
        strays2[stray_count2] = d;
        stray_count2 += 1;
        d = e;
        e = pmm.allocate(0).expect("PMM frame for T6 test");
    }
    drop(pmm);
    assert_eq!(
        e.as_u64(),
        d.as_u64().wrapping_add(PAGE_SIZE),
        "could not build an adjacent frame pair for T6"
    );
    vmm.map_page(VirtAddr::new(VA_BASE + 2 * PAGE_SIZE), d, flags)
        .expect("map T6 frame D");
    vmm.map_page(VirtAddr::new(VA_BASE + 3 * PAGE_SIZE), e, flags)
        .expect("map T6 frame E");
    assert_eq!(
        validate_dma_window(&vmm, VA_BASE + 2 * PAGE_SIZE, 2 * PAGE_SIZE).map(|p| p.as_u64()),
        Ok(d.as_u64())
    );

    // Unmapped page inside the window, and alignment/length rejections.
    assert!(validate_dma_window(&vmm, VA_BASE + 8 * PAGE_SIZE, 2 * PAGE_SIZE).is_err());
    assert!(validate_dma_window(&vmm, VA_BASE + 0x80, PAGE_SIZE).is_err());
    assert!(validate_dma_window(&vmm, VA_BASE, 0).is_err());
    assert!(validate_dma_window(&vmm, VA_BASE, PAGE_SIZE + 0x80).is_err());

    // B-011 end-to-end hygiene: a successful copy must clear the recovery
    // slots, and a validate-failure copy must never leave a stale window.
    let mut buf = [0u8; 16];
    assert!(crate::mm::usercopy::copy_from_user(VA_BASE + 2 * PAGE_SIZE, &mut buf).is_ok());
    {
        let cpu = crate::mm::tlb::current_cpu_index();
        let cl = unsafe { &crate::arch::x86_64::syscall::CPU_LOCAL[cpu] };
        assert_eq!(
            cl.usercopy_recover_rip, 0,
            "recover slot must clear after copy"
        );
        assert_eq!(cl.usercopy_start_rip, 0, "start slot must clear after copy");
        assert_eq!(cl.usercopy_end_rip, 0, "end slot must clear after copy");
    }
    assert!(crate::mm::usercopy::copy_from_user(VA_BASE + 8 * PAGE_SIZE, &mut buf).is_err());
    {
        let cpu = crate::mm::tlb::current_cpu_index();
        let cl = unsafe { &crate::arch::x86_64::syscall::CPU_LOCAL[cpu] };
        assert_eq!(
            cl.usercopy_recover_rip, 0,
            "no stale armed window after early-exit copy"
        );
    }

    // Cleanup: unmap test VAs (returning their frames) and free strays.
    let mut pmm = PMM.lock();
    for i in 0..4u64 {
        if let Ok(phys) = vmm.unmap_page(VirtAddr::new(VA_BASE + i * PAGE_SIZE)) {
            let _ = pmm.free(phys, 0);
        }
    }
    for i in 0..stray_count {
        let _ = pmm.free(strays[i], 0);
    }
    for i in 0..stray_count2 {
        let _ = pmm.free(strays2[i], 0);
    }
    drop(pmm);
    crate::serial_println!(
        "[T6] DMA window validation: PASS (non-contiguous rejected, contiguous accepted, unmapped/alignment rejected)"
    );
}

#[cfg(feature = "bringup-self-tests")]
fn test_ioport_recompute() {
    // Fresh process root: bootstrap inserts an IoPort(0..65535) cap at slot 2.
    let root_cap = crate::cap::space::create_process_root_cspace().expect("root cspace for T8b");
    // (0, 0) = no name copyin — a kernel-context caller holds no
    // user-VSpace buffer, so the placeholder stands (its label was
    // cosmetic only; the test keys on the returned idx).
    let idx = scheduler::create_managed_user_thread(
        0,
        0,
        128,
        root_cap.clone(),
        crate::mm::vmm::active_pml4(),
        0,
        0,
    )
    .expect("managed thread for T8b");

    // With the cap present, the sweep must derive the 0..65535 range.
    recompute_ioport_ranges();
    let ranges = scheduler::with_tcb_mut(idx, |tcb| tcb.allowed_io_ranges).expect("TCB for T8b");
    assert_eq!(ranges[0], (0, 0xFFFF));
    assert_eq!(ranges[1], (0, 0));

    // Remove the IoPort cap through the REAL revocation path (CDT root
    // revoke + global sweep — the bootstrap cap carries a CDT root node,
    // so SYS_CNODE_REVOKE's machinery applies) and re-run the sweep.
    match crate::cap::space::revoke_cap_in_slot(&root_cap, 2) {
        Ok(_) => {}
        Err(err) => {
            crate::serial_println!("[T8b] real revoke path failed: {}", err);
            panic!("T8b: real revoke path must work for a bootstrap IoPort cap");
        }
    }
    recompute_ioport_ranges();
    let ranges = scheduler::with_tcb_mut(idx, |tcb| tcb.allowed_io_ranges).expect("TCB for T8b");
    assert_eq!(ranges, [(0, 0); 4]);

    let _ = scheduler::delete_thread(idx);
    crate::serial_println!("[T8b] IoPort revocation recompute: PASS (cap->range, revoke->empty)");
}

/// G3 DMA map: strict error propagation + window recording for the brokered
/// domain. Returns the IOVA on success (identity-VA contract).
#[cfg(all(feature = "virtio", feature = "iommu-program"))]
fn dma_map_and_record(
    handle: u64,
    vaddr: u64,
    hpa: u64,
    len: u64,
    perms: crate::iommu::DmaPerms,
) -> u64 {
    use crate::virtio::handoff::{record_window, DmaWindow};
    let domain = match crate::virtio::handoff::with_entry(handle, |e| e.iommu_domain) {
        Some(Some(d)) => d,
        _ => {
            crate::serial_println!("[SYSCALL] DMA_MAP: entry has no iommu domain");
            return u64::MAX;
        }
    };
    if let Err(err) = crate::iommu::map_domain_iova(
        domain,
        crate::iommu::Iova(vaddr),
        crate::iommu::Hpa(hpa),
        len,
        perms,
    ) {
        crate::serial_println!(
            "[SYSCALL] DMA_MAP: map_domain_iova iova={:#x} hpa={:#x} len={:#x} -> {:?}",
            vaddr,
            hpa,
            len,
            err
        );
        return u64::MAX;
    }
    // Per-device window limit: a live window may already be recorded for
    // this device. If recording is refused, roll the hardware mapping back
    // (unmap + IOTLB flush) so no device-visible translation exists that
    // the single-slot record cannot describe — map and record are atomic.
    if let Err(err) = record_window(
        handle,
        DmaWindow {
            iova: vaddr,
            hpa,
            len,
        },
    ) {
        crate::serial_println!("[SYSCALL] DMA_MAP: record_window refused ({:?})", err);
        let _ = crate::iommu::unmap_domain_iova(domain, crate::iommu::Iova(vaddr), len);
        let _ = crate::iommu::flush_domain_iotlb();
        return u64::MAX;
    }
    vaddr
}

#[cfg(all(feature = "virtio", not(feature = "iommu-program")))]
fn dma_map_and_record(_handle: u64, _v: u64, _h: u64, _l: u64, _p: crate::iommu::DmaPerms) -> u64 {
    u64::MAX
}

/// SETUP_QUEUE epilogue: prove translation readback over every recorded
/// mapping (Phase-3-style leaf walk) exactly once per boot, then record the
/// queue as armed. The "dma translation verified" marker prints ONLY on
/// hardware-readback success; failures print FAIL markers, roll back the
/// just-programmed hardware queue (enable=0 + zeroed GPAs + cleared armed
/// record), and reject the setup — a failed call leaves no device-visible
/// DMA surface behind.
#[cfg(all(feature = "virtio", feature = "pci-program"))]
fn setup_queue_epilogue(handle: u64, index: u16, size: u16, notify_off: u64) -> u64 {
    use core::sync::atomic::Ordering;

    // Fail-closed rollback for every rejection below: hardware disable +
    // bookkeeping clear. Idempotent — safe even when the armed record was
    // never written.
    let unwind = || {
        let common = crate::virtio::handoff::with_entry(handle, |e| {
            (e.device.common_cfg.map(|c| c.offset), e.bar_phys)
        });
        if let Some((Some(common_off), bar_phys)) = common {
            let _ = crate::virtio::transport::mmio::clear_queue(bar_phys, common_off, index);
        }
        let _ = crate::virtio::handoff::disarm_queue(handle, index);
    };

    if !crate::virtio::boot_selftest::TRANSLATION_LOGGED.load(Ordering::Acquire) {
        #[cfg(feature = "iommu-program")]
        {
            let domain = crate::virtio::handoff::with_entry(handle, |e| e.iommu_domain).flatten();
            match domain {
                Some(dom) => match crate::iommu::verify_domain_translation(dom) {
                    Ok(()) => {
                        crate::virtio::boot_selftest::TRANSLATION_LOGGED
                            .store(true, Ordering::Release);
                        crate::serial_println!("[PHASE4] dma translation verified (IOVA != HPA)");
                    }
                    Err(err) => {
                        crate::serial_println!(
                            "[PHASE4] dma translation FAIL reason=hardware-readback {:?}",
                            err
                        );
                        unwind();
                        return u64::MAX;
                    }
                },
                None => {
                    crate::serial_println!("[PHASE4] dma translation FAIL reason=no-domain-bound");
                    unwind();
                    return u64::MAX;
                }
            }
        }
        #[cfg(not(feature = "iommu-program"))]
        {
            crate::serial_println!("[PHASE4] dma translation FAIL reason=iommu-gate-absent");
            unwind();
            return u64::MAX;
        }
    }

    if crate::virtio::handoff::mark_queue_armed(handle, index, size, notify_off).is_err() {
        unwind();
        return u64::MAX;
    }
    notify_off
}

/// Round-trip verdict handling: driver reports its local verification; the
/// kernel independently re-verifies device-visible memory through the
/// recorded HPAs before emitting the single PASS marker, then drives the
/// broker-mediated revocation sequence.
#[cfg(all(feature = "virtio", feature = "pci-program", feature = "iommu-program"))]
fn virtio_roundtrip_result(frame: &SyscallFrame) -> u64 {
    use veridian_shared::g3_contract as g3;

    let cap = match lookup_typed_cptr(frame.rdi, CapType::VirtioDevice, CapRights::WRITE) {
        Ok(c) => c,
        Err(_) => return u64::MAX,
    };
    let idx = match usize::try_from(cap.object_ref) {
        Ok(i) => i,
        Err(_) => return u64::MAX,
    };
    if idx >= crate::virtio::handoff::MAX_VIRTIO_DEVICES
        || !crate::virtio::handoff::is_device_active(idx as u64)
    {
        return u64::MAX;
    }

    let result = crate::virtio::ROUNDTRIP_LATCHED.compare_exchange(
        false,
        true,
        core::sync::atomic::Ordering::AcqRel,
        core::sync::atomic::Ordering::Acquire,
    );
    if result.is_err() {
        crate::serial_println!("[PHASE4] round-trip FAIL reason=duplicate-result-report");
        return u64::MAX;
    }

    if frame.rsi != g3::G3_VERDICT_OK {
        crate::serial_println!(
            "[PHASE4] single round-trip FAIL reason=driver-verdict-code={:#x}",
            frame.rsi
        );
        return u64::MAX;
    }

    // Independent kernel-side verification against device-visible memory.
    let window = crate::virtio::handoff::with_entry(idx as u64, |e| e.window).flatten();
    let Some(win) = window else {
        crate::serial_println!("[PHASE4] single round-trip FAIL reason=no-recorded-window");
        return u64::MAX;
    };
    if win.len < g3::G3_DMA_WINDOW_LEN {
        crate::serial_println!("[PHASE4] single round-trip FAIL reason=window-too-small");
        return u64::MAX;
    }

    let base = win.hpa + crate::mm::address::DIRECT_MAP_OFFSET;
    let read16 = |off: u64| unsafe { core::ptr::read_volatile((base + off) as *const u16) };
    let read32 = |off: u64| unsafe { core::ptr::read_volatile((base + off) as *const u32) };
    let read8 = |off: u64| unsafe { core::ptr::read_volatile((base + off) as *const u8) };

    let used_idx = read16(g3::OFF_USED + 2);
    let elem_id = read32(g3::OFF_USED + 4);
    let elem_len = read32(g3::OFF_USED + 8);
    let status = read8(g3::OFF_STATUS);

    if used_idx != 1 {
        crate::serial_println!(
            "[PHASE4] single round-trip FAIL reason=used-idx={}",
            used_idx
        );
        return u64::MAX;
    }
    if elem_id != 0 {
        crate::serial_println!(
            "[PHASE4] single round-trip FAIL reason=used-elem-id={}",
            elem_id
        );
        return u64::MAX;
    }
    // L15: compare in the wide domain — no `as`-narrowing even on constants.
    if u64::from(elem_len) != g3::DATA_LEN + g3::STATUS_LEN {
        crate::serial_println!(
            "[PHASE4] single round-trip FAIL reason=used-len={}",
            elem_len
        );
        return u64::MAX;
    }
    if status != g3::VIRTIO_BLK_S_OK {
        crate::serial_println!(
            "[PHASE4] single round-trip FAIL reason=device-status={}",
            status
        );
        return u64::MAX;
    }

    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for i in 0..g3::DATA_LEN {
        hash ^= read8(g3::OFF_DATA + i) as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    if hash != frame.r10 {
        crate::serial_println!(
            "[PHASE4] single round-trip FAIL reason=checksum kernel={:#x} driver={:#x}",
            hash,
            frame.r10
        );
        return u64::MAX;
    }

    crate::serial_println!("[PHASE4] single round-trip PASS");

    // Broker-mediated revocation: unmap+flush precede revocation observability;
    // deterministic fault probe proves hardware enforcement of the removal.
    if let Err(err) = crate::virtio::handoff::revoke_device(idx as u64) {
        crate::serial_println!("[PHASE4] post-revoke cleanup FAIL reason={:?}", err);
        return u64::MAX;
    }
    0
}

/// Exercise the CNode syscalls through the production dispatcher.
///
/// This is intentionally gated: it allocates a disposable CSpace from the
/// bootstrap allocator and temporarily installs it on the BSP idle TCB.  It
/// must not run during ordinary boot.
#[cfg(feature = "bringup-self-tests")]
pub(crate) fn cspace_dispatch_self_test() {
    fn frame(rax: u64, rdi: u64, rsi: u64, rdx: u64, r8: u64, r10: u64) -> SyscallFrame {
        SyscallFrame {
            rax,
            rdx,
            rsi,
            rdi,
            rbx: 0,
            rbp: 0,
            r8,
            r9: 0,
            r10,
            r12: 0,
            r13: 0,
            r14: 0,
            r15: 0,
            user_rsp: 0,
            user_rflags: 0,
            user_rip: 0,
        }
    }

    const ROOT_UNTYPED_CPTR: u64 = 1;
    const SOURCE_CPTR: u64 = 4;
    const DEST_CNODE_CPTR: u64 = 5;
    const LIMITED_SOURCE_CPTR: u64 = 6;
    const ROOT_RADIX_BITS: u64 = 12;

    let current_idx = scheduler::current_thread_idx().expect("BSP idle TCB is current");
    let (previous_root, previous_frame) = scheduler::with_tcb_mut(current_idx, |tcb| {
        (tcb.cspace_root.clone(), tcb.syscall_frame)
    })
    .expect("BSP idle TCB exists");

    let root =
        crate::cap::space::create_process_root_cspace().expect("self-test CSpace root allocation");
    let root_id = root.object_ref;
    let untyped = crate::cap::space::lookup_cap(&root, ROOT_UNTYPED_CPTR)
        .expect("self-test bootstrap Untyped");
    scheduler::with_tcb_mut(current_idx, |tcb| tcb.set_cspace(root.clone()))
        .expect("install self-test CSpace");

    crate::cap::space::retype_into_slot(&root, &untyped, SOURCE_CPTR, CapType::Endpoint, 6, 1)
        .expect("self-test endpoint retype");
    crate::cap::space::retype_into_slot(&root, &untyped, DEST_CNODE_CPTR, CapType::CNode, 4, 1)
        .expect("self-test destination CNode retype");

    assert_eq!(
        dispatch(&mut frame(
            SYS_CNODE_COPY,
            SOURCE_CPTR,
            DEST_CNODE_CPTR,
            1,
            0,
            0
        )),
        0
    );
    let copied_cptr = DEST_CNODE_CPTR | (1 << ROOT_RADIX_BITS);
    assert_eq!(
        crate::cap::space::lookup_cap(&root, copied_cptr)
            .expect("copied capability")
            .cap_type,
        CapType::Endpoint
    );

    assert_eq!(
        dispatch(&mut frame(
            SYS_CNODE_MINT,
            SOURCE_CPTR,
            0,
            LIMITED_SOURCE_CPTR,
            0,
            CapRights::READ.bits() as u64,
        )),
        0
    );
    assert_eq!(
        dispatch(&mut frame(
            SYS_CNODE_COPY,
            LIMITED_SOURCE_CPTR,
            DEST_CNODE_CPTR,
            2,
            0,
            0
        )),
        u64::MAX
    );
    assert!(
        crate::cap::space::lookup_cap(&root, DEST_CNODE_CPTR | (2 << ROOT_RADIX_BITS)).is_none()
    );

    assert_eq!(
        dispatch(&mut frame(
            SYS_CNODE_MOVE,
            SOURCE_CPTR,
            DEST_CNODE_CPTR,
            3,
            0,
            0
        )),
        0
    );
    assert!(crate::cap::space::lookup_cap(&root, SOURCE_CPTR).is_none());
    let moved_cptr = DEST_CNODE_CPTR | (3 << ROOT_RADIX_BITS);
    assert!(crate::cap::space::lookup_cap(&root, moved_cptr).is_some());
    assert_eq!(
        dispatch(&mut frame(
            SYS_CNODE_REVOKE,
            LIMITED_SOURCE_CPTR,
            0,
            0,
            0,
            0
        )),
        0
    );
    assert!(crate::cap::space::lookup_cap(&root, LIMITED_SOURCE_CPTR).is_none());
    assert!(crate::cap::space::lookup_cap(&root, moved_cptr).is_some());

    scheduler::with_tcb_mut(current_idx, |tcb| {
        tcb.cspace_root = previous_root;
        tcb.syscall_frame = previous_frame;
    })
    .expect("restore BSP idle TCB");
    crate::serial_println!("[SYSCALL] CSpace dispatcher self-test passed");
}

pub fn trigger_hardware_interrupt(irq: u8) {
    // Lane-08 IRQ stage-2 (virtio-net): a delivery on a claimed MSI-X
    // token counts at the wake-path entry BEFORE the binding lookup —
    // a token with no BOUND_INTERRUPTS entry (the consumer-less net
    // bring-up) still proves its device wrote the vector to the LAPIC
    // and the CPU vectored through the IDT. Bound tokens count too.
    if abi::irq_is_msix(irq) {
        abi::note_msix_dispatch(irq);
    }
    #[cfg(feature = "lane06-irq-stack-probe")]
    crate::irq_probe::sample();
    let bound = {
        let registry = BOUND_INTERRUPTS.lock();
        registry
            .iter()
            .flatten()
            .find(|bound| bound.irq == irq)
            .cloned()
    };

    let Some(bound) = bound else { return };

    // L13-2: dead-notification fast prune. `with_notification_mut`
    // returning None means the retained handle no longer resolves -
    // owner CSpace destroyed, object reclaimed, or slot recycled -
    // which is terminal (generation mismatch can never un-happen).
    // Reclaim the slot and mask the line now rather than letting an
    // abandoned binding storm this IRQ with doomed revalidations
    // until the next reclaim drain prunes it.
    let Some(waiter) = crate::cap::space::with_notification_mut(&bound.notification, |notif| {
        notif.signal(bound.badge)
    }) else {
        let _ = abi::unbind_irq_if_dead(irq, &bound.notification);
        return;
    };

    // L03-IPC (dequeue→wake sweep): same contract as the SYS_SIGNAL arm —
    // prove the popped slot still names the receipt generation, drain the
    // word only then, and store the bits inside the generation-gated wake.
    if let Some(waiter) = waiter {
        let waiter_live = scheduler::with_tcb_mut(waiter.idx, |tcb| {
            tcb.generation == waiter.generation
                && !tcb.dying
                && tcb.state == crate::sched::tcb::ThreadState::BlockedOnNotification
        })
        .unwrap_or(false);
        if waiter_live {
            if let Some(val) =
                crate::cap::space::with_notification_mut(&bound.notification, |notif| {
                    notif.wait(waiter.idx)
                })
                .flatten()
            {
                #[cfg(feature = "lane06-irq-stack-probe")]
                crate::irq_probe::sample();
                crate::sched::scheduler::unblock_thread_at(
                    waiter.idx,
                    Some(waiter.generation),
                    |e| {
                        if e.tcb.state == crate::sched::tcb::ThreadState::BlockedOnNotification {
                            e.tcb.notification_bits = val;
                            true
                        } else {
                            false
                        }
                    },
                );
            }
        }
    }
}

fn sys_policy_inject(policy_cptr: u64, rules_ptr: u64) -> Result<(), &'static str> {
    // 1. Authenticate caller: Verify they present a valid Policy capability with WRITE right
    let policy_cap =
        crate::syscall::helpers::lookup_typed_cptr(policy_cptr, CapType::Policy, CapRights::WRITE)?;

    // 2. Safe user memory copy with recovery support. The window is
    //    canonical-user bounded and every page must be present in the
    //    caller's active VSpace; the GS recovery arm turns an
    //    unmap-race mid-copy into `Unmapped` (fail-closed). Fixed-size
    //    struct — there is no caller-controlled length to cap.
    let mut rules = PolicyRules::default();
    let size = core::mem::size_of::<PolicyRules>();
    crate::mm::usercopy::copy_from_user(rules_ptr, unsafe {
        core::slice::from_raw_parts_mut(&mut rules as *mut PolicyRules as *mut u8, size)
    })
    .map_err(|_| "Failed to copy PolicyRules from user space")?;

    // 3. Strict validation (mechanism enforcement)
    if rules.new_period == 0 {
        return Err("Policy rules period cannot be zero");
    }
    if rules.new_budget > rules.new_period {
        return Err("Policy rules budget cannot exceed period");
    }

    // 4. L14-F1 (sec-capiso): `rules.target_tid` is a raw TID — global
    //    namespace — so a minted Policy cap previously rewrote ANY
    //    domain's scheduling parameters (budget/period/priority). Scope
    //    the target to the caller's CSpace root; cross-root control
    //    needs REVOKE on the Policy token
    //    (helpers::ensure_policy_target_isolation — the
    //    ensure_tcb_target_isolation idiom on the authority cap). A
    //    target with no CSpace root fails closed.
    let target_idx =
        scheduler::thread_idx_by_tid(rules.target_tid).ok_or("Target thread not found")?;
    let caller_root = current_cspace_root()?.object_handle();
    let target_root = thread_cspace_root_handle(target_idx)?;
    ensure_policy_target_isolation(caller_root, target_root, &policy_cap)?;

    // 5. Deterministically apply changes
    let mut thread = scheduler::THREADS[target_idx].lock();
    if let Some(ref mut entry) = *thread {
        entry.sched_ctx.budget = rules.new_budget;
        entry.sched_ctx.period = rules.new_period;
        entry.sched_ctx.remaining = rules.new_budget.min(entry.sched_ctx.remaining);

        // Safely set priority with cap
        let old_pri = entry.tcb.priority;
        let new_pri = old_pri.min(rules.priority_cap);
        drop(thread); // Release thread lock before set_thread_priority because it locks it internally
        scheduler::set_thread_priority(target_idx, new_pri)?;

        crate::serial_println!(
            "[POLICY] AI policy applied to thread {} (idx {}): budget={}, period={}, priority={}",
            rules.target_tid,
            target_idx,
            rules.new_budget,
            rules.new_period,
            new_pri
        );
    }
    Ok(())
}
