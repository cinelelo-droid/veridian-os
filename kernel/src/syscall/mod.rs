//! # System Call Dispatcher
//!
//! Handles system calls from user mode and routes them to the appropriate subsystem.

mod abi;
mod helpers;
#[cfg(feature = "r01b-runtime-ipc")]
pub(crate) mod r01b3_trace;
mod telemetry;

pub use abi::*;
use helpers::*;
pub(crate) use helpers::{
    ipc_copyout_mitigate, write_recv_output, write_recv_output_buffered_or,
    write_recv_output_to_vspace, write_recv_output_to_vspace_buffered_or,
};
pub use telemetry::*;

use veridian_shared::syscall_abi::PolicyRules;

use crate::cap::capability::{CapRights, CapType};
use crate::ipc::endpoint::{ReceiveResult, SendResult};
use crate::ipc::message::MessageRegisters;
use crate::mm::address::{PhysAddr, VirtAddr, DIRECT_MAP_OFFSET, PAGE_SIZE};
use crate::mm::vmm::{PageFlags, PageTableManager};
use crate::sched::lifetime::TcbIdentity;
use crate::sched::scheduler;
use crate::sched::tcb::{PendingIpc, ThreadState};

// 24.8b/F-1: the declare-time bound (`platform::device_tree`) and the
// register-time bound (`arch::x86_64::ioapic`) must be the same number —
// an IRQ source admitted at declare time must be programmable by the
// layer that binds it.
const _: () = assert!(
    crate::platform::device_tree::MAX_BINDABLE_IRQ_LINE
        == crate::arch::x86_64::ioapic::MAX_IRQ_LINE
);

// SAFETY: `no_mangle` -- the symbol name is the asm/firmware entry contract.
#[unsafe(no_mangle)]
pub extern "C" fn dispatch(frame: &mut SyscallFrame) -> u64 {
    let out = dispatch_inner(frame);
    // fix-w25-fault-entry (F-FE-8): `tcb.syscall_frame` is armed at
    // dispatch entry (and by the fastpath park legs) so other threads'
    // machinery can find this frame while it is live. Once this
    // syscall completes to user the recorded frame is DEAD — clear it
    // here so the field never names a stale frame between syscalls.
    // A thread blocked mid-dispatch resumes INSIDE dispatch_inner, so
    // this clear fires only on the real exit, never under a live park.
    // The fastpath consume legs clear their own consumed frames at
    // commit time (arch/x86_64/syscall.rs).
    if let Some(idx) = scheduler::current_thread_idx() {
        let _ = scheduler::with_tcb_mut(idx, |t| {
            t.syscall_frame = 0;
        });
    }
    out
}

fn dispatch_inner(frame: &mut SyscallFrame) -> u64 {
    // F-EXPIRQ-REV-3: drain deferred IRQ deliveries first — the ISR
    // only queues; the delivery leg runs here in syscall context.
    abi::drain_pending_irq_deliveries();
    record_syscall();
    crate::mm::tlb::synchronize_current_vspace(crate::mm::tlb::current_cpu_index());

    let current_idx = scheduler::current_thread_idx();
    if let Some(idx) = current_idx {
        let frame_ptr = frame as *mut SyscallFrame as u64;
        scheduler::with_tcb_mut(idx, |tcb| {
            tcb.syscall_frame = frame_ptr;
        });
        scheduler::r01e_note_user_entry(idx);
    }

    let syscall_num = frame.rax;

    /// C1 (PLAN-PHASE7 7.4): arm the R15 deadline before a blocking IPC
    /// wait; 0 (the pre-C1 contract) blocks forever.
    ///
    /// IPC-FASE5: R15 is an ABSOLUTE instant in µs on the published
    /// scheduler clock (`TelemetryData.sched_now_us`), not a relative
    /// budget — the arm converts `deadline - sched_now()` into this
    /// core's `local_ticks` domain. A deadline already reached fails
    /// the arm: `ipc_timed_out` is marked, `IPC_TIMEOUT_LAPSED` is
    /// emitted, and the caller returns the typed error on this same
    /// syscall without ever queueing.
    ///
    /// 28.8 (28-rev F-3): `false` means the arm was refused (the core's
    /// timer queue is at MAX_TIMERS — `IPC_TIMEOUT_REFUSED` was emitted)
    /// or the deadline already lapsed (`IPC_TIMEOUT_LAPSED`)
    /// and the caller must NOT block: the wait could never lapse, so it
    /// would hang unobservably. The thread is already marked
    /// `ipc_timed_out`; the caller consumes the flag and returns the
    /// typed SYS_ERR_IPC_TIMEOUT — the same failure shape as a lapsed
    /// deadline.
    fn arm_ipc_timeout_from_frame(frame: &SyscallFrame, door: u64) -> bool {
        frame.r15 == 0
            || scheduler::arm_ipc_timeout(frame.r15, ipc_door_name(door), frame.rdi)
    }

    /// 39.8 (the `IPC_TIMEOUT_ARMED` disposition): the armed line's
    /// door tag resolved at the IPC door's own boundary — only the
    /// four IPC doors can reach the arm path; a stray number tags
    /// itself honestly rather than fabricate a name.
    fn ipc_door_name(door: u64) -> &'static str {
        match door {
            SYS_SEND => "SYS_SEND",
            SYS_RECV => "SYS_RECV",
            SYS_CALL => "SYS_CALL",
            SYS_REPLY_RECV => "SYS_REPLY_RECV",
            SYS_REPLY => "SYS_REPLY",
            _ => "IPC_DOOR",
        }
    }

    /// C1: after a blocking wait resumes — true means the deadline fired:
    /// typed error, never an ambiguous success.
    fn ipc_timed_out() -> bool {
        scheduler::take_ipc_timeout()
    }

    /// F-20-6: consume the destroyed-wake flag — the object the thread
    /// was blocked on was destroyed while it waited.
    fn ipc_object_destroyed() -> bool {
        scheduler::take_ipc_object_destroyed()
    }

    /// a-sch-corr (A-SCH-1-1): consume the suspended-IPC cancel flag —
    /// the wait was revoked by `SYS_TCB_SUSPEND`; the resumed syscall
    /// returns the typed SYS_ERR_IPC_CANCELLED.
    fn ipc_wait_cancelled() -> bool {
        scheduler::take_ipc_wait_cancelled()
    }

    /// IPC-FASE3 (ADR-IPC-FASE3): consume the reply-lost flag — the
    /// server this thread was reply-waiting on (`reply_thread`) died,
    /// was suspended, faulted, or had its reply channel torn down
    /// before replying. The resumed CALL returns the typed
    /// SYS_ERR_IPC_REPLY_LOST; checked after every IPC block, after
    /// the cancelled consume.
    fn ipc_reply_lost() -> bool {
        scheduler::take_ipc_reply_lost()
    }

    /// 28.8 (28-rev F-1): pending-consume re-pair, shared by all three
    /// `take_pending_ipc` arms. Reply-binding is decided by the
    /// DEPOSIT-time producer class (`pending.is_call`) — the producer's
    /// live `syscall_frame` is never consulted: a pending producer was
    /// running when it deposited and may have re-blocked inside a
    /// foreign SYS_CALL before the receiver consumes.
    ///
    /// The sender-side write is state-gated (28-rev F-1 sanity gate):
    /// re-pair only when the sender is still the deposit-time thread
    /// (generation match) AND either already `BlockedOnReceive` bound
    /// to this receiver (idempotent re-pair — the SYS_CALL producer
    /// self-blocks with `reply_thread` already paired) or still
    /// unqueued in its self-block window (Running/Ready with no
    /// IPC-queue links). A producer re-blocked on a foreign queue, held
    /// in a non-IPC block, or occupying a reused slot keeps its real
    /// state — the payload still delivers; no fabricated binding, no
    /// `reply_owed` on the receiver.
    fn pair_pending_call(pending: &PendingIpc, receiver_idx: usize) {
        if !pending.is_call {
            return;
        }
        let paired = scheduler::with_tcb_mut(pending.sender_idx, |tcb| {
            if tcb.generation != pending.sender_gen {
                return false;
            }
            let bound_here = tcb.state == ThreadState::BlockedOnReceive
                && tcb.reply_thread == Some(receiver_idx);
            let unqueued = tcb.prev_blocked.is_none()
                && tcb.next_blocked.is_none()
                && matches!(tcb.state, ThreadState::Running | ThreadState::Ready);
            if !bound_here && !unqueued {
                return false;
            }
            tcb.state = ThreadState::BlockedOnReceive;
            // PLAN-PHASE10 10.1: pair the caller-side reply link (T4c.3).
            tcb.reply_thread = Some(receiver_idx);
            true
        })
        .unwrap_or(false);
        if paired {
            // fix-w25-ipc-threads (F-IT-2): the debt arm is gated --
            // a free slot takes the pairing; a busy slot keeps the
            // newest pairing and the displaced client resolves
            // post-hold to the typed reply-lost error instead of an
            // indefinite wait.
            // corr-w25-ipc-pairing (F-IT-REV-4): the debt is stamped
            // with the producer's generation (the pair gate just
            // verified `tcb.generation == pending.sender_gen`).
            let displaced = scheduler::with_tcb_mut(receiver_idx, |tcb| {
                if tcb.reply_owed.is_none() {
                    tcb.reply_owed = Some(pending.sender_idx);
                    tcb.reply_owed_gen = pending.sender_gen;
                    None
                } else {
                    let prev = tcb.reply_owed.replace(pending.sender_idx);
                    let prev_gen = tcb.reply_owed_gen;
                    tcb.reply_owed_gen = pending.sender_gen;
                    match prev {
                        Some(i) if i == pending.sender_idx => None,
                        Some(i) => Some((i, prev_gen)),
                        None => None,
                    }
                }
            })
            .flatten();
            if let Some(idx) = displaced {
                resolve_displaced_reply_debt(receiver_idx, idx);
            }
            // C2-D3 (feature `pi-inheritance`): the caller now
            // reply-waits on the receiver — publish the donation.
            #[cfg(feature = "pi-inheritance")]
            scheduler::pi_note_reply_wait(pending.sender_idx, receiver_idx);
        } else {
            crate::serial_println!(
                "[SYSCALL] pending-consume: CALL producer {} failed the pair gate (dead/re-blocked/reused) — reply binding skipped",
                pending.sender_idx
            );
        }
    }

    /// fix-w25-ipc-threads (F-IT-2): `reply_owed` is a single-slot
    /// bare-index debt -- a second call's pairing must never
    /// silently overwrite a standing one. Every assign arms
    /// through this gate: a free slot takes the pairing directly;
    /// a busy slot keeps the newest pairing and reports the
    /// displaced client so `resolve_displaced_reply_debt` can
    /// resolve it post-hold to the typed SYS_ERR_IPC_REPLY_LOST
    /// instead of an indefinite wait.
    /// corr-w25-ipc-pairing (F-IT-REV-4): every install also stamps
    /// `reply_owed_gen` with the client's generation, and a debt
    /// already naming THIS client reports no displacement -- a
    /// same-idx re-pair only refreshes the stamp (tearing the
    /// just-armed pairing would be a self-hit).
    fn gate_reply_owed(
        tcb: &mut crate::sched::tcb::Tcb,
        client_idx: usize,
        client_gen: u64,
    ) -> Option<(usize, u64)> {
        if tcb.reply_owed.is_none() {
            tcb.reply_owed = Some(client_idx);
            tcb.reply_owed_gen = client_gen;
            None
        } else {
            let prev = tcb.reply_owed.replace(client_idx);
            let prev_gen = tcb.reply_owed_gen;
            tcb.reply_owed_gen = client_gen;
            match prev {
                Some(i) if i == client_idx => None,
                Some(i) => Some((i, prev_gen)),
                None => None,
            }
        }
    }

    /// The post-hold half of the F-IT-2 gate: tear the displaced
    /// client's pairing under the same identity check the reply
    /// leg's discard arm carries (`reply_thread` still naming
    /// THIS server) -- no flag on a moved-on thread, and the
    /// reply-lost arm fires only when no committed `pending_ipc`
    /// stands to deliver (a standing pending IS the reply).
    /// Never call inside a commit-hold closure: it takes its own
    /// THREADS lock.
    /// corr-w25-ipc-pairing (F-IT-REV-4): the displaced pair carries
    /// the debt's generation stamp -- the occupant's `generation`
    /// must re-verify before anything tears, so a slot reincarnated
    /// since the debt was stamped (e.g. reborn as the new caller on
    /// a pair-first arm) keeps its live pairing.
    /// corr-w25-ipc-pairing (F-IT-REV-1): a torn waiter parked in
    /// `BlockedOnReceive` is collected in-hold and unblocked
    /// post-hold -- the `wake_reply_waiters_of` collect/unblock
    /// discipline -- so its armed `ipc_reply_lost` (or a standing
    /// pending) is actually delivered instead of sleeping forever
    /// on a torn pairing.
    fn resolve_displaced_reply_debt(server_idx: usize, displaced: (usize, u64)) {
        let (displaced_idx, displaced_gen) = displaced;
        let mut woken = None;
        scheduler::with_tcb_mut(displaced_idx, |tcb| {
            if tcb.reply_thread == Some(server_idx) && tcb.generation == displaced_gen {
                tcb.reply_thread = None;
                tcb.ipc_deadline = 0;
                if tcb.pending_ipc.is_none() {
                    tcb.ipc_reply_lost = true;
                }
                if tcb.state == ThreadState::BlockedOnReceive {
                    woken = Some((displaced_idx, tcb.generation));
                }
            }
        });
        if let Some((idx, generation)) = woken {
            scheduler::unblock_thread_if_generation(idx, generation);
        }
    }

    /// w25-sys2-atomicity (F-SYS2-6): map_page error classes for the
    /// MAP_ANON data-frame retain/free decision. Errors thrown BEFORE
    /// the leaf is published (argument/shape gates, table OOM before
    /// the install journal commits) leave no live translation to the
    /// freshly allocated phys -- freeing is safe. The TLB-shootdown
    /// class rolls the leaf back but cannot prove remote cores
    /// dropped the stale TLB line to `phys` -- freeing there hands a
    /// still-translatable page to the next owner, so the frame is
    /// retained and the vspace quarantined instead (the F-DMA-1/3/4
    /// mirror: frames retained, space flagged, error returned).
    /// Unrecognized errors classify uncertain (retain) -- the set is
    /// fail-closed by construction.
    const MAP_ERR_SHOOTDOWN_UNPROVEN: &str = "map shootdown failed; mapping rolled back";
    const MAP_ERR_PROVEN_SAFE: [&str; 6] = [
        "physical address is not page-aligned",
        "user page may not map into the kernel half",
        "present 1 GiB PDPT leaf (unsupported)",
        "2 MiB region already mapped",
        "page table OOM",
        "install journal exhausted",
    ];

    fn map_page_err_unproven_shootdown(err: &'static str) -> bool {
        err == MAP_ERR_SHOOTDOWN_UNPROVEN || !MAP_ERR_PROVEN_SAFE.contains(&err)
    }

    /// IPC-FASE3 (ADR-IPC-FASE3): what the reply leg decided — shared
    /// by SYS_REPLY_RECV (deliver-then-receive) and SYS_REPLY
    /// (deliver only).
    enum ReplyLeg {
        /// `reply_owed` was empty — nothing was owed.
        Idle,
        /// The reply committed to this client index + generation —
        /// the caller decides when to unblock it (REPLY_RECV resolves
        /// its receive leg first; SYS_REPLY unblocks immediately).
        /// w25-sys2-atomicity (F-SYS2-5): the generation rides out of
        /// the commit hold so the settle wake can pin the same
        /// incarnation the commit named.
        Delivered(usize, u64),
        /// The leg consumed the reply attempt — return this word to
        /// the server now (no receive leg runs on REPLY_RECV).
        Refuse(u64),
    }

    /// IPC-FASE3 (ADR-IPC-FASE3): the reply envelope — the SYS_SEND
    /// decode verbatim: RSI=word0, RDX=label, R10 extra words (<=7),
    /// R8 unbuffered extra-words pointer, R9 caps (<=3), R12 unbuffered
    /// cptrs pointer. A bound server's `send_words`/`send_cptrs` come
    /// from its IPC buffer (R8/R12 ignored — the buffered rule).
    fn reply_envelope_msg(
        frame: &SyscallFrame,
        ipc_buffer: Option<crate::ipc::buffer::IpcBufferBinding>,
        door: &'static str,
    ) -> Result<MessageRegisters, u64> {
        let extra_words = frame.r10 as usize;
        if extra_words > crate::ipc::message::MAX_MSG_WORDS - 1 {
            crate::serial_println!(
                "[SYSCALL] {}: extra_words must be <= {}",
                door,
                crate::ipc::message::MAX_MSG_WORDS - 1
            );
            return Err(u64::MAX);
        }
        let mut msg = MessageRegisters::one_word(frame.rdx, frame.rsi);
        if extra_words > 0 {
            if let Some(binding) = ipc_buffer {
                // IPC-FASE1: `send_words` in the caller's buffer —
                // R8 is ignored on the buffered path.
                let w = crate::ipc::buffer::read_send_words(binding.phys, extra_words);
                msg.words[1..(1 + extra_words)].copy_from_slice(&w[..extra_words]);
                msg.info.length = 1 + extra_words;
            } else {
                if frame.r8 == 0 {
                    crate::serial_println!("[SYSCALL] {}: extra words pointer is null", door);
                    return Err(u64::MAX);
                }
                let dst_words = &mut msg.words[1..(1 + extra_words)];
                // SAFETY: base+len span the region sized or checked directly above.
                let dst_bytes = unsafe {
                    core::slice::from_raw_parts_mut(
                        dst_words.as_mut_ptr().cast::<u8>(),
                        core::mem::size_of::<u64>() * extra_words,
                    )
                };
                if let Err(err) = crate::mm::usercopy::copy_from_user(frame.r8, dst_bytes) {
                    crate::serial_println!("[SYSCALL] {}: {}", door, err);
                    return Err(u64::MAX);
                }
                msg.info.length = 1 + extra_words;
            }
        }

        let extra_caps = frame.r9 as usize;
        if extra_caps > 0 {
            let root = match current_cspace_root() {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] {}: {}", door, err);
                    return Err(u64::MAX);
                }
            };
            let resolved = match ipc_buffer {
                // IPC-FASE1: `send_cptrs` in the caller's buffer —
                // R12 is ignored on the buffered path.
                Some(binding) => {
                    resolve_send_caps_buffered(&root, extra_caps, binding.phys)
                }
                None => resolve_send_caps(&root, extra_caps, frame.r12),
            };
            match resolved {
                Ok(caps) => {
                    // IPC-FASE3 (ADR-IPC-FASE3): reply caps deliver the
                    // resident rights verbatim — there is no reply-leg
                    // mint; a server that wants to hand fewer rights
                    // derives a reduced cap first.
                    msg.cap_transfer = caps;
                    msg.info.extra_caps = extra_caps;
                }
                Err(err) => {
                    crate::serial_println!("[SYSCALL] {}: {}", door, err);
                    return Err(u64::MAX);
                }
            }
        }
        Ok(msg)
    }

    /// IPC-FASE3 (ADR-IPC-FASE3): the reply leg shared by SYS_REPLY_RECV
    /// and SYS_REPLY — consume the implicit `reply_owed`, revalidate the
    /// CALL-framed client (generation + BlockedOnReceive + a
    /// `reply_thread` naming THIS server, the T4c.3 identity check),
    /// and run deposit -> copyout -> frame-stamp inside ONE commit hold
    /// (CAP_SPACE -> THREADS[client]). The client's frame gets the
    /// send-leg report minus the badge (a reply carries none):
    /// rax=word0, rdx=label, rsi=server tid, rdi=0, r8=extra-words flag,
    /// r9/r12 = deposited caps, r10/r13/r14 cleared. A torn binding is
    /// discarded — and when the client's pairing still names this
    /// server it is torn down client-side too (`ipc_reply_lost` ->
    /// SYS_ERR_IPC_REPLY_LOST on resume) — never re-queued behind a
    /// caller that is not coming back.
    fn reply_leg(
        server_idx: usize,
        msg: &MessageRegisters,
        door: &'static str,
    ) -> ReplyLeg {
        let reply_idx =
            scheduler::with_tcb_mut(server_idx, |tcb| tcb.reply_owed.take()).flatten();
        let Some(tx_idx) = reply_idx else {
            return ReplyLeg::Idle;
        };

        // T4c.3: revalidate the reply target before any deposit or
        // frame access. `reply_thread == Some(server_idx)` proves the
        // client is still waiting for this server; `generation` is
        // captured now and re-checked before the frame is touched.
        let (tx_gen, tx_ok) = match scheduler::with_tcb_mut(tx_idx, |tcb| {
            if tcb.state == ThreadState::BlockedOnReceive
                && tcb.reply_thread == Some(server_idx)
            {
                Some(tcb.generation)
            } else {
                None
            }
        }) {
            Some(Some(g)) => (g, true),
            _ => (0, false),
        };

        // IPC-FASE3 discard arm: the owed binding is already consumed —
        // a non-waiting target can never accept this reply, so the
        // binding is dropped rather than restored (re-queueing it
        // would wedge every later reply behind a caller that is never
        // coming back). When the client's pairing still names this
        // server — a suspended client keeps `reply_thread` — tear it
        // down client-side too so the resume resolves the typed
        // SYS_ERR_IPC_REPLY_LOST instead of reading stale registers.
        // F-IPC3-REV-2: the loss wake arms only while the target is
        // still parked in the wait — Suspended is the only in-wait
        // state this arm can meet (a live BlockedOnReceive target
        // satisfies the revalidation above and delivers). The pairing
        // tears for every matching target; an already-exited target
        // gets no flag — a stale flag would fire on the thread's next
        // unrelated IPC wait.
        let discard = |tx_idx: usize| {
            scheduler::with_tcb_mut(tx_idx, |tcb| {
                if tcb.reply_thread == Some(server_idx) {
                    if tcb.state == ThreadState::Suspended {
                        tcb.reply_thread = None;
                        tcb.ipc_reply_lost = true;
                        tcb.ipc_deadline = 0;
                    } else {
                        tcb.reply_thread = None;
                    }
                }
            });
            crate::serial_println!(
                "[SYSCALL] {}: reply target {} not waiting for server",
                door,
                tx_idx
            );
            ReplyLeg::Refuse(u64::MAX)
        };

        if !tx_ok {
            return discard(tx_idx);
        }

        // ulib-r1-corr (F-ULIB-REV-1-2): no migrating-target
        // requeue arm is needed here — `is_migrating` is set
        // only on Ready threads (the picker's bound is
        // `Ready && !is_migrating`), so a
        // `BlockedOnReceive && is_migrating` target cannot
        // exist.
        let (tx_frame_addr, tx_is_call) = scheduler::with_tcb_mut(tx_idx, |tcb| {
            if tcb.generation == tx_gen
                && tcb.state == ThreadState::BlockedOnReceive
                && tcb.syscall_frame != 0
            {
                // a-ipc-corr (F-IPC-1-11): only a CALL-framed
                // client carries a reply contract — read the
                // waiting frame's syscall under the same
                // gen+state hold so a torn pairing is refused
                // below, never echoed server registers.
                // SAFETY: `syscall_frame` names the thread's own frame on its kernel stack; reborrow while `with_tcb_mut` holds the slot pinned.
                let f = unsafe { &*(tcb.syscall_frame as *const SyscallFrame) };
                (tcb.syscall_frame, f.rax == SYS_CALL)
            } else {
                (0, false)
            }
        })
        .unwrap_or((0, false));

        // IPC-FASE3 (ADR-IPC-FASE3): one reply semantics — every reply
        // target is a CALL-framed client with a live frame. A
        // frame-less or non-CALL target is a torn pairing: discard,
        // never deliver (the old frame-less fallthrough — the
        // "promoted by chained delivery" special case — is removed).
        if tx_frame_addr == 0 || !tx_is_call {
            return discard(tx_idx);
        }

        let server_tid =
            scheduler::with_tcb_mut(server_idx, |t| t.tid).unwrap_or(0);

        // NF-C1-1 + T5: the peer-frame write IS this leg's
        // commit — recheck, deposit, frame writes and the
        // user copy run inside ONE combined hold
        // (CAP_SPACE -> THREADS[tx]).
        match crate::cap::space::CAP_SPACE
            .lock()
            .ipc_reply_deposit_and_commit(
                tx_idx,
                tx_gen,
                ThreadState::BlockedOnReceive,
                None,
                |tcb| {
                    if tcb.syscall_frame != tx_frame_addr
                        || tcb.syscall_frame == 0
                    {
                        return Err(
                            "reply target frame moved before IPC commit"
                        );
                    }
                    // IPC-FASE3 (sweep-vs-commit): a suspend/delete of
                    // the client between the door's preflight and this
                    // hold tore the pairing — re-check `reply_thread`
                    // in-hold so the sweep's `ipc_reply_lost` owns the
                    // wake and no reply lands on a torn pairing.
                    if tcb.reply_thread != Some(server_idx) {
                        return Err("reply target pairing torn before IPC commit");
                    }
                    // a-ipc-corr (F-IPC-1-11): in-hold revalidation —
                    // a frame swapped to a non-call shape between the
                    // check and this commit is Rejected, never
                    // delivered.
                    // SAFETY: `syscall_frame` names the client's own frame; reborrow inside the commit hold that re-verified it above.
                    let f = unsafe {
                        &*(tcb.syscall_frame as *const SyscallFrame)
                    };
                    if f.rax != SYS_CALL {
                        return Err("reply target is not a call wait");
                    }
                    let deliverable = if tcb.ipc_buffer.is_some() {
                        // IPC-FASE1: a buffered client deposits through
                        // its declared window — the commit leg
                        // revalidates its capacity; the r14 out-ptr
                        // narrowing below is the unbuffered shape.
                        msg.info.extra_caps
                    } else if f.r14 == 0 {
                        msg.info.extra_caps.min(1)
                    } else {
                        msg.info.extra_caps
                    };
                    Ok((msg.cap_transfer.clone(), deliverable))
                },
                |tcb, cap_slots, cap_count| {
                    // a-ipc-corr (F-IPC-1-5): the reply delivery
                    // consumes the client's reply link — a stale
                    // `reply_thread = Some(server)` must not survive
                    // past it.
                    tcb.reply_thread = None;
                    // SAFETY: `syscall_frame` names the client's own frame; exclusive reborrow for the reply write under the commit hold.
                    let tx_frame = unsafe {
                        &mut *(tcb.syscall_frame as *mut SyscallFrame)
                    };
                    let tx_vspace = tcb.vspace_root;
                    let tx_vspace_gen = tcb.vspace_generation;
                    // IPC-FASE1: a buffered client's reply output lands
                    // in its bound buffer via phys — infallible,
                    // R14 ignored.
                    let tx_buffer = tcb.ipc_buffer.map(|b| b.phys);
                    let mut copyout_failed = false;
                    // IPC-FASE3 (ADR-IPC-FASE3): one reply shape — the
                    // CALL reply leg writes the full RecvOutput through
                    // the client's r14 pointer, so every deposited slot
                    // is reported — not just cap_slots[0]. r14 == 0
                    // keeps the register report, which the narrowed
                    // deposit above already bounded to one slot.
                    let tx_out_ptr = tx_frame.r14;
                    if tx_buffer.is_some() || tx_out_ptr != 0 {
                        if tx_buffer.is_some() || tx_vspace != PhysAddr::ZERO {
                            if let Err(err) = write_recv_output_to_vspace_buffered_or(
                                tx_buffer,
                                tx_vspace,
                                tx_vspace_gen,
                                tx_out_ptr,
                                server_tid,
                                msg,
                                &cap_slots,
                                cap_count,
                            ) {
                                copyout_failed = true;
                                crate::serial_println!(
                                    "[SYSCALL] {} copy_to_user failed: {}",
                                    door,
                                    err
                                );
                            }
                        } else {
                            copyout_failed = true;
                            crate::serial_println!(
                                "[SYSCALL] {} copy_to_user failed: target has no VSpace",
                                door
                            );
                        }
                    }
                    if copyout_failed {
                        // C3 (PLAN-PHASE9 9.1): typed error, no success
                        // shape over an unwritten buffer; caps stay.
                        ipc_copyout_mitigate(
                            tx_frame,
                            msg,
                            cap_count,
                            &cap_slots,
                        );
                        tx_frame.rax = SYS_ERR_IPC_COPYOUT;
                    } else {
                        // IPC-FASE3 (ADR-IPC-FASE3): the send-leg report
                        // verbatim minus the badge — a reply carries
                        // none, so rdi=0 and rsi reports the server's
                        // tid. r8 mirrors the receive-leg report
                        // (nonzero iff the message carried extra words);
                        // r10 is not echoed.
                        // a-ulib-corr (F-ULIB-1-4): r9 reports the
                        // DEPOSITED count, not the server's declared
                        // one — never over-report what was installed.
                        tx_frame.rax = msg.words[0];
                        tx_frame.rdx = msg.info.label;
                        tx_frame.rsi = server_tid;
                        tx_frame.rdi = 0;
                        tx_frame.r8 = if msg.info.length > 1 { 1 } else { 0 };
                        tx_frame.r9 = cap_count as u64;
                        if cap_count > 0 {
                            tx_frame.r12 = cap_slots[0];
                        } else {
                            tx_frame.r12 = 0;
                        }
                        tx_frame.r10 = 0;
                        // F-22-2 (22.4e): R13 is reserved — pass 0.
                        tx_frame.r13 = 0;
                        // a-sys-corr (F-SYS-1-2): R14 the same — pass 0,
                        // never the caller's out-ptr VA.
                        tx_frame.r14 = 0;
                    }
                },
            )
        {
            Ok(..) => ReplyLeg::Delivered(tx_idx, tx_gen),
            Err(crate::cap::space::DepositCommitError::WindowRefused(err)) => {
                // IPC-FASE1 rule 6 / F-IPC1-REV-2 (corr): the client's
                // declared window refused the reply caps — the reply
                // target is NOT consumed (`reply_owed` stands, the
                // ADR's "restaura reply_owed" and the model's
                // `reply_deliver` shape) and the server returns
                // NO_RECV_SLOTS without ever entering a receive leg.
                // fix-w25-ipc-threads (F-IT-2): gated debt restore --
                // a busy slot keeps the newest pairing; the displaced
                // client resolves post-hold to a typed error.
                let displaced = scheduler::with_tcb_mut(server_idx, |tcb| {
                    gate_reply_owed(tcb, tx_idx, tx_gen)
                })
                .flatten();
                if let Some(idx) = displaced {
                    resolve_displaced_reply_debt(server_idx, idx);
                }
                crate::serial_println!(
                    "[SYSCALL] {}: reply window refused: {}",
                    door,
                    err
                );
                ReplyLeg::Refuse(SYS_ERR_IPC_NO_RECV_SLOTS)
            }
            Err(err) => {
                crate::serial_println!(
                    "[SYSCALL] {}: reply target {} reused before frame write: {}",
                    door,
                    tx_idx,
                    err.message()
                );
                // fix-w25-ipc-threads (F-IT-2): gated debt restore --
                // a busy slot keeps the newest pairing; the displaced
                // client resolves post-hold to a typed error.
                let displaced = scheduler::with_tcb_mut(server_idx, |tcb| {
                    gate_reply_owed(tcb, tx_idx, tx_gen)
                })
                .flatten();
                if let Some(idx) = displaced {
                    resolve_displaced_reply_debt(server_idx, idx);
                }
                ReplyLeg::Refuse(u64::MAX)
            }
        }
    }

    // Phase 25.9 (P25-R8, DQ-25-7): polled VT-d fault drain at the
    // DMA-family syscall boundary — the only hardware-fault feed this
    // phase (no IRQ route, GAP-23-5 precedent). Draining here lets
    // GETFAULT/attach/quiesce observe every hardware-recorded fault
    // before they run.
    #[cfg(feature = "iommu-program")]
    if (crate::syscall::abi::SYS_DMA_DOMAIN_CREATE..=crate::syscall::abi::SYS_DMA_RESERVED_69)
        .contains(&syscall_num)
    {
        crate::iommu::drain_faults();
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
            r01b3_trace::event("SEND_ENTER", endpoint_cap, None, None);

            #[cfg(feature = "r01b-runtime-ipc")]
            if frame.rdx == crate::cap::ipc_test::ARM_LABEL {
                if frame.r10 != 0 || frame.r8 != 0 || frame.r9 != 0 || frame.r12 != 0 {
                    crate::serial_println!(
                        "[R01B3] fault arm rejected: control message must not carry payload"
                    );
                    return u64::MAX;
                }
                return match crate::cap::ipc_test::arm(frame.rsi as u8) {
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

            // IPC-FASE1: a buffered caller's envelope body comes from
            // its bound buffer frame — the counts still ride R10/R9.
            let sender_ipc_buffer =
                scheduler::with_tcb_mut(sender_idx, |t| t.ipc_buffer).flatten();

            #[cfg(feature = "r01b-runtime-ipc")]
            r01b3_trace::event(
                "SEND_RESOLVE",
                endpoint_cap,
                Some(sender_idx),
                None,
            );

            let extra_words = frame.r10 as usize;
            if extra_words > crate::ipc::message::MAX_MSG_WORDS - 1 {
                crate::serial_println!(
                    "[SYSCALL] SYS_SEND: extra_words must be <= {}",
                    crate::ipc::message::MAX_MSG_WORDS - 1
                );
                return u64::MAX;
            }

            let mut msg = MessageRegisters::one_word(frame.rdx, frame.rsi);
            if extra_words > 0 {
                if let Some(binding) = sender_ipc_buffer {
                    // IPC-FASE1: `send_words` in the caller's buffer —
                    // R8 is ignored on the buffered path.
                    let w = crate::ipc::buffer::read_send_words(binding.phys, extra_words);
                    msg.words[1..(1 + extra_words)].copy_from_slice(&w[..extra_words]);
                    msg.info.length = 1 + extra_words;
                } else {
                    if frame.r8 == 0 {
                        crate::serial_println!("[SYSCALL] SYS_SEND: extra words pointer is null");
                        return u64::MAX;
                    }
                    let dst_words = &mut msg.words[1..(1 + extra_words)];
                    // SAFETY: base+len span the region sized or checked directly above.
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
            }

            // Capability transfer
            let extra_caps = frame.r9 as usize;
            if extra_caps > 0 {
                let root = match current_cspace_root() {
                    Ok(cap) => cap,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_SEND: {}", err);
                        return u64::MAX;
                    }
                };
                let resolved = match sender_ipc_buffer {
                    // IPC-FASE1: `send_cptrs` in the caller's buffer —
                    // R12 is ignored on the buffered path.
                    Some(binding) => {
                        resolve_send_caps_buffered(&root, extra_caps, binding.phys)
                    }
                    None => resolve_send_caps(&root, extra_caps, frame.r12),
                };
                match resolved {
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

            // IPC-FASE1 rules 1/2/5: the head receiver's declared
            // window is consulted under the SAME `CAP_SPACE` hold as
            // the send pop — a refused send returns
            // SYS_ERR_IPC_NO_RECV_SLOTS without ever touching the
            // receiver queue.
            let outcome = match crate::cap::space::CAP_SPACE
                .lock()
                .ipc_endpoint_send_window_checked(
                    endpoint_cap.object_ref,
                    sender_idx,
                    msg,
                    endpoint_cap.badge,
                ) {
                Some(outcome) => outcome,
                None => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_SEND: invalid endpoint object {}",
                        endpoint_cap.object_ref
                    );
                    return u64::MAX;
                }
            };

            match outcome {
                crate::cap::space::IpcSendOutcome::WindowRefused => {
                    return crate::syscall::abi::SYS_ERR_IPC_NO_RECV_SLOTS;
                }
                // IPC-FASE2: the blocking send's checked op never
                // produces WouldBlock — `send_nb` owns that result.
                crate::cap::space::IpcSendOutcome::WouldBlock => {
                    unreachable!("blocking send reported WouldBlock")
                }
                crate::cap::space::IpcSendOutcome::Delivered {
                    receiver_idx,
                    receiver_generation,
                    delivered_msg,
                    peer,
                } => {
                    let Some(receiver) = peer else {
                        crate::serial_println!("[SYSCALL] SYS_SEND: lost popped peer");
                        return u64::MAX;
                    };
                    if receiver.idx != receiver_idx
                        || receiver.generation != receiver_generation
                    {
                        crate::serial_println!("[SYSCALL] SYS_SEND: popped peer identity mismatch");
                        return u64::MAX;
                    }
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event(
                        "ENDPOINT_MATCH",
                        endpoint_cap,
                        Some(sender_idx),
                        Some(receiver.idx),
                    );
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event(
                        "TRANSFER_PREPARE",
                        endpoint_cap,
                        Some(sender_idx),
                        Some(receiver.idx),
                    );

                    // T4c.1: revalidate the popped receiver before any deposit or
                    // state write. If the slot was reused, do not touch the new TCB.
                    let revalidated =
                        scheduler::with_tcb_mut(receiver.idx, |tcb| (tcb.generation, tcb.state));
                    if !matches!(
                        revalidated,
                        Some((g, ThreadState::BlockedOnReceive)) if g == receiver.generation
                    ) {
                        crate::serial_println!(
                            "[SYSCALL] SYS_SEND: receiver slot {} reused before delivery",
                            receiver.idx
                        );
                        return u64::MAX;
                    }
                    let identity = TcbIdentity::new(receiver.idx, receiver.generation);
                    let Some(_lease) = scheduler::try_lease_tcb(identity) else {
                        crate::serial_println!(
                            "[SYSCALL] SYS_SEND: receiver slot {} changed before pin",
                            receiver.idx
                        );
                        return u64::MAX;
                    };

<<<<<<< HEAD
                    // 28.8 (28-rev F-1/F-4): record the producer class and
                    // identity AT DEPOSIT — a pending producer was running
                    // when it deposited and may re-block or die before the
                    // receiver consumes; the consume arm must never read
                    // its live frame or post-commit slot. SYS_SEND carries
                    // no reply capability.
                    let (sender_tid, sender_gen) =
                        scheduler::with_tcb_mut(sender_idx, |t| (t.tid, t.generation))
                            .unwrap_or((u64::MAX, 0));

                    // NF-C1-1: recheck → deposit → pending_ipc under ONE
                    // combined hold (CAP_SPACE → THREADS[receiver]) — the
                    // timeout path takes the same peer lock, so a receiver
                    // that expires in the window can no longer leave caps
                    // installed without the commit.
                    match crate::cap::space::CAP_SPACE
                        .lock()
                        .ipc_deposit_and_commit(
                            receiver.idx,
                            receiver.generation,
                            ThreadState::BlockedOnReceive,
                            None,
                            |_| {
                                Ok((
                                    delivered_msg.cap_transfer.clone(),
                                    delivered_msg.info.extra_caps,
                                ))
                            },
                            |tcb, cap_slots, cap_count| {
                                tcb.set_pending_ipc(PendingIpc {
                                    sender_idx,
                                    is_call: false,
                                    sender_tid,
                                    sender_gen,
                                    message: delivered_msg.clone(),
                                    cap_slots,
                                    cap_count,
                                });
                            },
                        ) {
                        Ok(..) => {}
                        Err(crate::cap::space::DepositCommitError::PeerGone(err)) => {
                            crate::serial_println!(
                                "[SYSCALL] SYS_SEND: receiver {} expired in the commit window: {}",
                                receiver.idx,
                                err
                            );
                            return u64::MAX;
                        }
                        Err(crate::cap::space::DepositCommitError::WindowRefused(err)) => {
                            // IPC-FASE1 / F-IPC1-REV-3 (corr): the
                            // receiver's declared window refused at
                            // commit — restore the queued receiver;
                            // the sender learns the typed
                            // NO_RECV_SLOTS, not `u64::MAX`.
                            crate::serial_println!(
                                "[SYSCALL] SYS_SEND: receiver window refused at commit: {}",
                                err
                            );
                            let _ = crate::cap::space::with_endpoint_mut(&endpoint_cap,
                                |ep| ep.push_recv_front(receiver.idx),
                            );
                            return SYS_ERR_IPC_NO_RECV_SLOTS;
                        }
                        Err(err) => {
                            crate::serial_println!(
                                "[SYSCALL] SYS_SEND: capability transfer rejected: {}",
                                err.message()
                            );
                            let _ = crate::cap::space::with_endpoint_mut(&endpoint_cap,
                                |ep| ep.push_recv_front(receiver.idx),
                            );
                            return u64::MAX;
                        }
=======
                    let (cap_slots, cap_count) =
                        match try_deposit_received_caps(sender_idx, receiver.idx, &delivered_msg) {
                            Ok(result) => result,
                            Err(err) => {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_SEND: capability transfer rejected: {}",
                                    err
                                );
                                let _ = crate::cap::space::with_endpoint_mut(
                                    endpoint_cap.object_ref,
                                    |ep| ep.push_recv(receiver.idx),
                                );
                                return u64::MAX;
                            }
                        };
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event(
                        "TRANSFER_COMMIT",
                        endpoint_cap.object_ref,
                        Some(sender_idx),
                        Some(receiver.idx),
                    );
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event(
                        "PENDING_BEFORE_SET",
                        endpoint_cap.object_ref,
                        Some(sender_idx),
                        Some(receiver.idx),
                    );
                    let sender_generation =
                        scheduler::with_tcb_mut(sender_idx, |tcb| tcb.generation).unwrap_or(0);
                    let stored = scheduler::with_tcb_mut(receiver.idx, |tcb| {
                        if tcb.generation != receiver.generation
                            || tcb.state != ThreadState::BlockedOnReceive
                            || tcb.dying
                        {
                            return false;
                        }
                        tcb.set_pending_ipc(PendingIpc {
                            sender_idx,
                            sender_generation,
                            message: delivered_msg,
                            cap_slots,
                            cap_count,
                        });
                        true
                    })
                    .unwrap_or(false);
                    if !stored {
                        crate::serial_println!(
                            "[SYSCALL] SYS_SEND: receiver slot {} changed before pending install",
                            receiver.idx
                        );
                        return u64::MAX;
>>>>>>> origin/solo-integration
                    }
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event(
                        "TRANSFER_COMMIT",
                        endpoint_cap,
                        Some(sender_idx),
                        Some(receiver.idx),
                    );
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event(
                        "PENDING_AFTER_SET",
                        endpoint_cap,
                        Some(sender_idx),
                        Some(receiver.idx),
                    );
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event(
                        "PENDING_AFTER_SET",
                        endpoint_cap,
                        Some(sender_idx),
                        Some(receiver.idx),
                    );
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event(
                        "RECEIVER_BEFORE_WAKE",
                        endpoint_cap,
                        Some(sender_idx),
                        Some(receiver.idx),
                    );
<<<<<<< HEAD
                    scheduler::unblock_thread_if_generation(receiver.idx, receiver.generation);
=======
                    scheduler::unblock_thread_exact(receiver.idx, receiver.generation);
>>>>>>> origin/solo-integration
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event(
                        "RECEIVER_AFTER_WAKE",
                        endpoint_cap,
                        Some(sender_idx),
                        Some(receiver.idx),
                    );
                    0
                }
                crate::cap::space::IpcSendOutcome::Blocked => {
                    // PLAN-PHASE10 10.2 (review-by-boot, the 9.2 #3 class):
                    // pre-write the default wake result (0 = delivered); a
                    // later reply delivery to this queued sender (the arch
                    // chained arm makes it reply-blocked) overwrites the
                    // frame with the reply result — the wake must return
                    // what the frame carries, never discard it.
                    // SAFETY: `frame` is a live syscall-frame reference; volatile orders the field access.
                    unsafe { core::ptr::write_volatile(&mut frame.rax, 0) };
                    if !arm_ipc_timeout_from_frame(frame, syscall_num) { ipc_timed_out(); return SYS_ERR_IPC_TIMEOUT; } scheduler::block_current(ThreadState::BlockedOnSend); if ipc_timed_out() { return SYS_ERR_IPC_TIMEOUT; } if ipc_object_destroyed() { return SYS_ERR_OBJECT_DESTROYED; } if ipc_wait_cancelled() { return SYS_ERR_IPC_CANCELLED; } if ipc_reply_lost() { return SYS_ERR_IPC_REPLY_LOST; }
                    let resumed_idx = match scheduler::current_thread_idx() {
                        Some(idx) => idx,
                        None => return u64::MAX,
                    };
                    match scheduler::with_tcb_mut(resumed_idx, |tcb| tcb.pending_send_error.take())
                        .flatten()
                    {
                        Some(err) => err,
                        // SAFETY: `frame` is a live syscall-frame reference; volatile orders the field access.
                        None => unsafe { core::ptr::read_volatile(&frame.rax) },
                    }
                }
            }
        }
        SYS_RECV => {
            // RDI = endpoint CPtr, R14 = optional out buffer, RDX = reserved (ignored)
            let endpoint_cap =
                match lookup_typed_cptr(frame.rdi, CapType::Endpoint, CapRights::READ) {
                    Ok(cap) => cap,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_RECV: {}", err);
                        return u64::MAX;
                    }
                };
            #[cfg(feature = "r01b-runtime-ipc")]
            r01b3_trace::event("RECV_ENTER", endpoint_cap, None, None);
            let out_ptr = frame.r14;
            // F-22-2 (22.4e): RDX (receive window) is reserved — ignored.
            // The field was validated and stored but never consumed by
            // delivery; the TCB field and both stores are deleted.

            if let Err(err) = crate::mm::usercopy::validate_optional_user_output(
                out_ptr,
                core::mem::size_of::<RecvOutput>(),
            ) {
                crate::serial_println!("[SYSCALL] SYS_RECV: {}", err);
                return u64::MAX;
            }
            #[cfg(feature = "r01b-runtime-ipc")]
            r01b3_trace::event("RECV_VALIDATE_OUTPUT", endpoint_cap, None, None);

            let receiver_idx = match scheduler::current_thread_idx() {
                Some(idx) => idx,
                None => {
                    crate::serial_println!("[SYSCALL] SYS_RECV: no current thread");
                    return u64::MAX;
                }
            };
            let receiver_generation =
                scheduler::with_tcb_mut(receiver_idx, |tcb| tcb.generation).unwrap_or(0);

            // IPC-FASE1 rule 3: while the receiver is buffered, each
            // queued sender whose caps its declared window cannot hold
            // is refused — dequeued, stamped NO_RECV_SLOTS, woken below
            // — and the receiver proceeds to the next sender or
            // blocks. RECV never errors because of a sender.
            let mut refused_senders: heapless::Vec<
                usize,
                { crate::sched::scheduler::MAX_THREADS },
            > = heapless::Vec::new();
            let mut bound_word: Option<u64> = None;
            let (result, sender) = {
                let mut space = crate::cap::space::CAP_SPACE.lock();
                // IPC-FASE4 (B.9): the bound-notification consult is
                // the receive's first leg under the same hold — a
                // signal cannot slip between it and the queue-bind
                // below (which also stamps `BlockedOnReceive` before
                // the hold releases, so a racing signal's own bound
                // consult always sees a complete waiter).
                bound_word = space.consume_bound_notification_word(receiver_idx);
                if bound_word.is_some() {
                    (None, None)
                } else {
                    match space.ipc_endpoint_recv_window_checked(
                        endpoint_cap.object_ref,
                        receiver_idx,
                        &mut refused_senders,
                    ) {
                        Some(result) => {
                            let sender = space
                                .endpoint_mut(endpoint_cap.object_ref)
                                .and_then(|ep| ep.take_last_received());
                            (Some(result), sender)
                        }
                        None => {
                            crate::serial_println!(
                                "[SYSCALL] SYS_RECV: invalid endpoint object {}",
                                endpoint_cap.object_ref
                            );
                            return u64::MAX;
                        }
                    }
                }
            };
            // IPC-FASE4 (B.10): a pending bound word delivers the
            // signal-class output without ever enqueueing.
            if let Some(word) = bound_word {
                let recv_buffer = scheduler::with_tcb_mut(receiver_idx, |t| {
                    t.ipc_buffer.map(|b| b.phys)
                })
                .flatten();
                if let Err(err) =
                    write_notification_output_buffered_or(recv_buffer, out_ptr, word)
                {
                    crate::serial_println!(
                        "[SYSCALL] SYS_RECV: bound signal copyout failed: {}",
                        err
                    );
                    return SYS_ERR_IPC_COPYOUT;
                }
                return word;
            }
            let Some(result) = result else {
                return u64::MAX;
            };
            for refused_idx in refused_senders.iter().copied() {
                scheduler::unblock_thread_if_pending_send_error(refused_idx, SYS_ERR_IPC_NO_RECV_SLOTS);
            }

            match result {
                ReceiveResult::Received {
                    sender_idx,
                    sender_generation,
                    message,
                } => {
                    let Some(sender) = sender else {
                        crate::serial_println!("[SYSCALL] SYS_RECV: lost popped sender");
                        return u64::MAX;
                    };
                    if sender.idx != sender_idx || sender.generation != sender_generation {
                        crate::serial_println!("[SYSCALL] SYS_RECV: popped sender identity mismatch");
                        return u64::MAX;
                    }

                    // T4c.4: revalidate the popped sender before any deposit or
                    // state write.
                    let revalidated = scheduler::with_tcb_mut(sender_idx, |tcb| {
                        tcb.generation == sender.generation
                            && tcb.state == ThreadState::BlockedOnSend
                    })
                    .unwrap_or(false);
                    if !revalidated {
                        crate::serial_println!(
                            "[SYSCALL] SYS_RECV: sender slot {} reused before delivery",
                            sender_idx
                        );
                        return u64::MAX;
                    }

<<<<<<< HEAD
                    // NF-C1-1: recheck → deposit → reply-link commit under
                    // ONE combined hold (CAP_SPACE → THREADS[sender]). The
                    // deposit target is the current thread's CSpace — its
                    // root is fetched before taking CAP_SPACE.
                    let receiver_root = match thread_cspace_root_handle(receiver_idx, None) {
                        Ok(root) => root,
                        Err(err) => {
                            crate::serial_println!(
                                "[SYSCALL] SYS_RECV: capability transfer rejected: {}",
                                err
                            );
                            scheduler::with_tcb_mut(sender_idx, |tcb| {
                                tcb.pending_send_error = Some(u64::MAX)
                            });
                            scheduler::unblock_thread_if_generation(sender_idx, sender.generation);
                            return u64::MAX;
=======
                    let (cap_slots, cap_count) =
                        match try_deposit_received_caps(sender_idx, receiver_idx, &message) {
                            Ok(result) => result,
                            Err(err) => {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_RECV: capability transfer rejected: {}",
                                    err
                                );
                                let stored = scheduler::with_tcb_mut(sender_idx, |tcb| {
                                    if tcb.generation != sender_generation || tcb.dying {
                                        return false;
                                    }
                                    tcb.pending_send_error = Some(u64::MAX);
                                    true
                                })
                                .unwrap_or(false);
                                if stored {
                                    scheduler::unblock_thread_exact(
                                        sender_idx,
                                        sender_generation,
                                    );
                                }
                                #[cfg(feature = "r01b-runtime-ipc")]
                                r01b3_trace::event(
                                    "SEND_ERROR_WAKE",
                                    endpoint_cap.object_ref,
                                    Some(sender_idx),
                                    Some(receiver_idx),
                                );
                                return u64::MAX;
                            }
                        };
                    let is_syscall = scheduler::with_tcb_mut(sender_idx, |tcb| {
                        if tcb.generation != sender_generation
                            || tcb.dying
                            || tcb.state != ThreadState::BlockedOnSend
                        {
                            return false;
                        }
                        let f_addr = tcb.syscall_frame;
                        if f_addr != 0 {
                            let f = unsafe { &*(f_addr as *const SyscallFrame) };
                            f.rax == SYS_CALL
                        } else {
                            false
>>>>>>> origin/solo-integration
                        }
                    };
                    // 28.8 (28-rev F-4): capture the sender's tid inside
                    // the commit hold — the same hold that revalidates
                    // generation+state — so the delivered identity is the
                    // commit-time identity, never a post-commit slot read.
                    let mut sender_tid = u64::MAX;
                    let (cap_slots, cap_count, is_syscall) = match crate::cap::space::CAP_SPACE
                        .lock()
                        .ipc_deposit_and_commit(
                            sender_idx,
                            sender.generation,
                            ThreadState::BlockedOnSend,
                            Some(receiver_root),
                            |_| Ok((message.cap_transfer.clone(), message.info.extra_caps)),
                            |tcb, _slots, _count| {
                                sender_tid = tcb.tid;
                                let f_addr = tcb.syscall_frame;
                                let is_syscall = f_addr != 0
                                    // SAFETY: `f_addr` names the sender's own syscall frame; reborrow under the deposit-commit hold.
                                    && unsafe { &*(f_addr as *const SyscallFrame) }.rax == SYS_CALL;
                                if is_syscall {
                                    tcb.reply_thread = Some(receiver_idx);
                                    tcb.state = ThreadState::BlockedOnReceive;
                                }
                                is_syscall
                            },
                        ) {
                        Ok(ok) => ok,
                        Err(crate::cap::space::DepositCommitError::PeerGone(err)) => {
                            crate::serial_println!(
                                "[SYSCALL] SYS_RECV: sender {} expired in the commit window: {}",
                                sender_idx,
                                err
                            );
                            return u64::MAX;
                        }
                        Err(crate::cap::space::DepositCommitError::WindowRefused(err)) => {
                            // IPC-FASE1 / F-IPC1-REV-3 (corr):
                            // the receiver's declared window
                            // refused at commit — the popped
                            // sender learns the typed
                            // NO_RECV_SLOTS and the receiver's
                            // RECV reports it, never the
                            // `u64::MAX` collapse.
                            crate::serial_println!(
                                "[SYSCALL] SYS_RECV: receiver window refused at commit: {}",
                                err
                            );
                            scheduler::with_tcb_mut(sender_idx, |tcb| {
                                tcb.pending_send_error = Some(SYS_ERR_IPC_NO_RECV_SLOTS)
                            });
                            scheduler::unblock_thread_if_generation(sender_idx, sender.generation);
                            #[cfg(feature = "r01b-runtime-ipc")]
                            r01b3_trace::event(
                                "SEND_ERROR_WAKE",
                                endpoint_cap,
                                Some(sender_idx),
                                Some(receiver_idx),
                            );
                            return SYS_ERR_IPC_NO_RECV_SLOTS;
                        }
                        Err(err) => {
                            crate::serial_println!(
                                "[SYSCALL] SYS_RECV: capability transfer rejected: {}",
                                err.message()
                            );
                            scheduler::with_tcb_mut(sender_idx, |tcb| {
                                tcb.pending_send_error = Some(u64::MAX)
                            });
                            scheduler::unblock_thread_if_generation(sender_idx, sender.generation);
                            #[cfg(feature = "r01b-runtime-ipc")]
                            r01b3_trace::event(
                                "SEND_ERROR_WAKE",
                                endpoint_cap,
                                Some(sender_idx),
                                Some(receiver_idx),
                            );
                            return u64::MAX;
                        }
                    };

                    if is_syscall {
<<<<<<< HEAD
                        // fix-w25-ipc-threads (F-IT-2): gated debt arm --
                        // a busy slot keeps the newest pairing; the
                        // displaced client resolves post-hold.
                        // corr-w25-ipc-pairing (F-IT-REV-4): the install
                        // stamps the sender's generation.
                        let displaced = scheduler::with_tcb_mut(receiver_idx, |tcb| {
                            if tcb.reply_owed.is_none() {
                                tcb.reply_owed = Some(sender_idx);
                                tcb.reply_owed_gen = sender.generation;
                                None
                            } else {
                                let prev = tcb.reply_owed.replace(sender_idx);
                                let prev_gen = tcb.reply_owed_gen;
                                tcb.reply_owed_gen = sender.generation;
                                match prev {
                                    Some(i) if i == sender_idx => None,
                                    Some(i) => Some((i, prev_gen)),
                                    None => None,
                                }
                            }
                        })
                        .flatten();
                        if let Some(idx) = displaced {
                            resolve_displaced_reply_debt(receiver_idx, idx);
                        }
                        // C2-D3 (feature `pi-inheritance`): the caller now
                        // reply-waits on the receiver — publish the donation.
                        #[cfg(feature = "pi-inheritance")]
                        scheduler::pi_note_reply_wait(sender_idx, receiver_idx);
                    } else {
                        scheduler::unblock_thread_if_generation(sender_idx, sender.generation);
=======
                        let sender_ok = scheduler::with_tcb_mut(sender_idx, |tcb| {
                            if tcb.generation != sender_generation
                                || tcb.dying
                                || tcb.state != ThreadState::BlockedOnSend
                            {
                                return false;
                            }
                            tcb.state = ThreadState::BlockedOnReceive;
                            true
                        })
                        .unwrap_or(false);
                        let receiver_ok = sender_ok
                            && scheduler::with_tcb_mut(receiver_idx, |tcb| {
                                if tcb.generation != receiver_generation
                                    || tcb.dying
                                    || !tcb.state.accepts_wake()
                                {
                                    return false;
                                }
                                tcb.set_reply_target(sender_idx, sender_generation);
                                true
                            })
                            .unwrap_or(false);
                        if !receiver_ok {
                            return u64::MAX;
                        }
                    } else {
                        scheduler::unblock_thread_exact(sender_idx, sender_generation);
>>>>>>> origin/solo-integration
                    }

                    // C3 (PLAN-PHASE7 7.4) copyout-after-commit contract:
                    // the message (and any deposited caps) already
                    // committed — the caps REMAIN in the receiver's
                    // CSpace; the message is lost; the receiver gets the
                    // typed error instead of a silent drop.
                    // IPC-FASE1: a bound receiver reads the out block
                    // from its buffer (infallible); an unbuffered one
                    // keeps the R14 copyout with the mitigation regs.
                    let recv_buffer = scheduler::with_tcb_mut(receiver_idx, |t| {
                        t.ipc_buffer.map(|b| b.phys)
                    })
                    .flatten();
                    if let Err(err) = write_recv_output_buffered_or(
                        recv_buffer,
                        out_ptr,
                        sender_tid,
                        &message,
                        &cap_slots,
                        cap_count,
                    ) {
                        crate::serial_println!(
                            "[SYSCALL] SYS_RECV: copyout failed after commit: {}",
                            err
                        );
                        ipc_copyout_mitigate(frame, &message, cap_count, &cap_slots);
                        return SYS_ERR_IPC_COPYOUT;
                    }
                    message.words[0]
                }
                // fix-w25-fault-entry (F-FE-1): a recorded fault
                // notification consumed off `pending_fault` — the
                // producer is a parked-Faulted thread, so delivery is
                // copyout + word0 only: no revalidation, no deposit,
                // no reply-link, no unblock (all inapplicable by
                // design — the sender was never queued).
                ReceiveResult::FaultNotification {
                    sender_tid,
                    message,
                    ..
                } => {
                    let recv_buffer =
                        scheduler::with_tcb_mut(receiver_idx, |t| t.ipc_buffer.map(|b| b.phys))
                            .flatten();
                    if let Err(err) = write_recv_output_buffered_or(
                        recv_buffer,
                        out_ptr,
                        sender_tid,
                        &message,
                        &[0; 3],
                        0,
                    ) {
                        crate::serial_println!(
                            "[SYSCALL] SYS_RECV: fault notification copyout failed: {}",
                            err
                        );
                        ipc_copyout_mitigate(frame, &message, 0, &[0; 3]);
                        return SYS_ERR_IPC_COPYOUT;
                    }
                    message.words[0]
                }
                // IPC-FASE2: `ep.receive` never produces WouldBlock —
                // the poll variant `receive_nb` owns that result.
                ReceiveResult::WouldBlock => unreachable!("blocking recv reported WouldBlock"),
                ReceiveResult::Blocked => {
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event("RECV_ENQUEUE", endpoint_cap, None, Some(receiver_idx));
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event("RECV_BLOCK", endpoint_cap, None, Some(receiver_idx));
                    if !arm_ipc_timeout_from_frame(frame, syscall_num) {
                        ipc_timed_out();
                        return SYS_ERR_IPC_TIMEOUT;
                    }
                    scheduler::block_current(ThreadState::BlockedOnReceive);
                    if ipc_timed_out() {
                        return SYS_ERR_IPC_TIMEOUT;
                    }
                    if ipc_object_destroyed() {
                        return SYS_ERR_OBJECT_DESTROYED;
                    }
                    if ipc_wait_cancelled() {
                        return SYS_ERR_IPC_CANCELLED;
                    }
                    if ipc_reply_lost() {
                        return SYS_ERR_IPC_REPLY_LOST;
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
                    r01b3_trace::event(
                        "RECV_RESUME",
                        endpoint_cap,
                        None,
                        Some(resumed_idx),
                    );
                    // IPC-FASE4 (B.10): a bound-signal wake delivers
                    // the signal-class output — consulted before the
                    // message consume (the classes are mutually
                    // exclusive by construction; the order is
                    // explicit).
                    // fix-w25-ipc-threads (F-IT-3): the notified
                    // consult precedes the destructive pending take --
                    // when the signal class wins, a standing
                    // `pending_ipc` survives for its own consume
                    // instead of being dropped untaken.
                    if let Some(word) = scheduler::take_ipc_notified() {
                        let recv_buffer = scheduler::with_tcb_mut(resumed_idx, |t| {
                            t.ipc_buffer.map(|b| b.phys)
                        })
                        .flatten();
                        if let Err(err) = write_notification_output_buffered_or(
                            recv_buffer,
                            out_ptr,
                            word,
                        ) {
                            crate::serial_println!(
                                "[SYSCALL] SYS_RECV: bound signal copyout failed: {}",
                                err
                            );
                            return SYS_ERR_IPC_COPYOUT;
                        }
                        return word;
                    }

                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event(
                        "PENDING_BEFORE_TAKE",
                        endpoint_cap,
                        None,
                        Some(resumed_idx),
                    );

                    let pending =
                        scheduler::with_tcb_mut(resumed_idx, |tcb| tcb.take_pending_ipc())
                            .and_then(|v| v);
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event(
                        "PENDING_AFTER_TAKE",
                        endpoint_cap,
                        None,
                        Some(resumed_idx),
                    );
                    let Some(pending) = pending else {
                        // Woken up without pending IPC. Might be fastpath direct copy
                        // or other valid wake up. Preserve the frame.
                        // SAFETY: `frame` is a live syscall-frame reference; volatile orders the field access.
                        return unsafe { core::ptr::read_volatile(&frame.rax) };
                    };

<<<<<<< HEAD
                    // 28.8 (28-rev F-1): pair iff the pending was deposited
                    // with reply capability — decided by the deposit-time
                    // class, never the producer's live frame.
                    pair_pending_call(&pending, resumed_idx);
                    // A pending_ipc producer was running when it deposited —
                    // a delivered send/call never blocks, and a queued sender
                    // is woken by the Received arm that pops it. There is no
                    // waiter to unblock here; waking the sender would resume
                    // it while it may be queue-linked on another endpoint.

                    // 28.8 (28-rev F-4): the delivered identity is the
                    // deposit-time tid — a died+reused slot cannot
                    // substitute its new occupant.
                    let sender_tid = pending.sender_tid;
=======
                    let is_syscall = scheduler::with_tcb_mut(pending.sender_idx, |tcb| {
                        if tcb.generation != pending.sender_generation
                            || tcb.dying
                            || tcb.state != ThreadState::BlockedOnSend
                        {
                            return false;
                        }
                        let f_addr = tcb.syscall_frame;
                        if f_addr != 0 {
                            let f = unsafe { &*(f_addr as *const SyscallFrame) };
                            f.rax == SYS_CALL
                        } else {
                            false
                        }
                    })
                    .unwrap_or(false);

                    if is_syscall {
                        let sender_ok = scheduler::with_tcb_mut(pending.sender_idx, |tcb| {
                            if tcb.generation != pending.sender_generation
                                || tcb.dying
                                || tcb.state != ThreadState::BlockedOnSend
                            {
                                return false;
                            }
                            tcb.state = ThreadState::BlockedOnReceive;
                            true
                        })
                        .unwrap_or(false);
                        let resumed_generation =
                            scheduler::with_tcb_mut(resumed_idx, |tcb| tcb.generation)
                                .unwrap_or(0);
                        let reply_ok = sender_ok
                            && scheduler::with_tcb_mut(resumed_idx, |tcb| {
                                if tcb.generation != resumed_generation || tcb.dying {
                                    return false;
                                }
                                tcb.set_reply_target(
                                    pending.sender_idx,
                                    pending.sender_generation,
                                );
                                true
                            })
                            .unwrap_or(false);
                        if !reply_ok {
                            return u64::MAX;
                        }
                    } else {
                        scheduler::unblock_thread_exact(
                            pending.sender_idx,
                            pending.sender_generation,
                        );
                    }

                    let Some(sender_tid) = thread_tid(pending.sender_idx) else {
                        crate::serial_println!(
                            "[SYSCALL] SYS_RECV: sender TCB {} not found",
                            pending.sender_idx
                        );
                        return u64::MAX;
                    };
>>>>>>> origin/solo-integration
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event(
                        "COPYOUT_BEGIN",
                        endpoint_cap,
                        Some(pending.sender_idx),
                        Some(resumed_idx),
                    );
                    // C3 (PLAN-PHASE7 7.4): typed copyout-after-commit
                    // error (contract documented in shared/src/syscall_abi.rs).
                    let recv_buffer = scheduler::with_tcb_mut(resumed_idx, |t| {
                        t.ipc_buffer.map(|b| b.phys)
                    })
                    .flatten();
                    if let Err(err) = write_recv_output_buffered_or(
                        recv_buffer,
                        out_ptr,
                        sender_tid,
                        &pending.message,
                        &pending.cap_slots,
                        pending.cap_count,
                    ) {
                        crate::serial_println!(
                            "[SYSCALL] SYS_RECV: copyout failed after commit: {}",
                            err
                        );
                        ipc_copyout_mitigate(
                            frame,
                            &pending.message,
                            pending.cap_count,
                            &pending.cap_slots,
                        );
                        return SYS_ERR_IPC_COPYOUT;
                    }
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event(
                        "COPYOUT_END",
                        endpoint_cap,
                        Some(pending.sender_idx),
                        Some(resumed_idx),
                    );
                    pending.message.words[0]
                }
            }
        }
        SYS_NBSEND => {
            // IPC-FASE2 (ADR-IPC-FASE2): the non-blocking poll of the
            // send door. Register map identical to SYS_SEND; R15 is
            // unused (the row itself is the zero-timeout — no magic
            // values). On a ready receiver it delivers verbatim; with
            // no deliverable peer it returns SYS_ERR_IPC_WOULD_BLOCK
            // WITHOUT queuing the caller, stamping its TCB, or arming
            // a deadline.
            // RDI = endpoint CPtr, RSI = word0, RDX = label,
            // R10/R8/R9/R12 = envelope — the SYS_SEND map verbatim.
            let endpoint_cap =
                match lookup_typed_cptr(frame.rdi, CapType::Endpoint, CapRights::WRITE) {
                    Ok(cap) => cap,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_NBSEND: {}", err);
                        return u64::MAX;
                    }
                };

            let sender_idx = match scheduler::current_thread_idx() {
                Some(idx) => idx,
                None => {
                    crate::serial_println!("[SYSCALL] SYS_NBSEND: no current thread");
                    return u64::MAX;
                }
            };

            let sender_ipc_buffer =
                scheduler::with_tcb_mut(sender_idx, |t| t.ipc_buffer).flatten();

            let extra_words = frame.r10 as usize;
            if extra_words > crate::ipc::message::MAX_MSG_WORDS - 1 {
                crate::serial_println!(
                    "[SYSCALL] SYS_NBSEND: extra_words must be <= {}",
                    crate::ipc::message::MAX_MSG_WORDS - 1
                );
                return u64::MAX;
            }

            let mut msg = MessageRegisters::one_word(frame.rdx, frame.rsi);
            if extra_words > 0 {
                if let Some(binding) = sender_ipc_buffer {
                    let w = crate::ipc::buffer::read_send_words(binding.phys, extra_words);
                    msg.words[1..(1 + extra_words)].copy_from_slice(&w[..extra_words]);
                    msg.info.length = 1 + extra_words;
                } else {
                    if frame.r8 == 0 {
                        crate::serial_println!(
                            "[SYSCALL] SYS_NBSEND: extra words pointer is null"
                        );
                        return u64::MAX;
                    }
                    let dst_words = &mut msg.words[1..(1 + extra_words)];
                    // SAFETY: base+len span the region sized or checked directly above.
                    let dst_bytes = unsafe {
                        core::slice::from_raw_parts_mut(
                            dst_words.as_mut_ptr().cast::<u8>(),
                            core::mem::size_of::<u64>() * extra_words,
                        )
                    };
                    if let Err(err) = crate::mm::usercopy::copy_from_user(frame.r8, dst_bytes) {
                        crate::serial_println!("[SYSCALL] SYS_NBSEND: {}", err);
                        return u64::MAX;
                    }
                    msg.info.length = 1 + extra_words;
                }
            }

            let extra_caps = frame.r9 as usize;
            if extra_caps > 0 {
                let root = match current_cspace_root() {
                    Ok(cap) => cap,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_NBSEND: {}", err);
                        return u64::MAX;
                    }
                };
                let resolved = match sender_ipc_buffer {
                    Some(binding) => {
                        resolve_send_caps_buffered(&root, extra_caps, binding.phys)
                    }
                    None => resolve_send_caps(&root, extra_caps, frame.r12),
                };
                match resolved {
                    Ok(caps) => {
                        msg.cap_transfer = caps;
                        msg.info.extra_caps = extra_caps;
                    }
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_NBSEND: {}", err);
                        return u64::MAX;
                    }
                }
            }

            // IPC-FASE1/2: the head receiver's window is consulted
            // under the SAME `CAP_SPACE` hold as the pop — the veto is
            // on the delivery, not on the door (NBSEND answers
            // NO_RECV_SLOTS identically).
            let outcome = match crate::cap::space::CAP_SPACE
                .lock()
                .ipc_endpoint_send_nb_window_checked(
                    endpoint_cap.object_ref,
                    sender_idx,
                    msg,
                    endpoint_cap.badge,
                ) {
                Some(outcome) => outcome,
                None => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_NBSEND: invalid endpoint object {}",
                        endpoint_cap.object_ref
                    );
                    return u64::MAX;
                }
            };

            match outcome {
                crate::cap::space::IpcSendOutcome::WindowRefused => {
                    return crate::syscall::abi::SYS_ERR_IPC_NO_RECV_SLOTS;
                }
                crate::cap::space::IpcSendOutcome::WouldBlock => {
                    return crate::syscall::abi::SYS_ERR_IPC_WOULD_BLOCK;
                }
                crate::cap::space::IpcSendOutcome::Blocked => {
                    unreachable!("non-blocking send reported Blocked")
                }
                crate::cap::space::IpcSendOutcome::Delivered {
                    receiver_idx,
                    delivered_msg,
                    peer,
                } => {
                    let Some(receiver) = peer else {
                        crate::serial_println!("[SYSCALL] SYS_NBSEND: lost popped peer");
                        return u64::MAX;
                    };
                    if receiver.idx != receiver_idx {
                        crate::serial_println!(
                            "[SYSCALL] SYS_NBSEND: popped peer index mismatch"
                        );
                        return u64::MAX;
                    }

                    // T4c.1: revalidate the popped receiver before any
                    // deposit or state write — verbatim from SYS_SEND.
                    let revalidated =
                        scheduler::with_tcb_mut(receiver.idx, |tcb| (tcb.generation, tcb.state));
                    if !matches!(
                        revalidated,
                        Some((g, ThreadState::BlockedOnReceive)) if g == receiver.generation
                    ) {
                        crate::serial_println!(
                            "[SYSCALL] SYS_NBSEND: receiver slot {} reused before delivery",
                            receiver.idx
                        );
                        return u64::MAX;
                    }

                    let (sender_tid, sender_gen) =
                        scheduler::with_tcb_mut(sender_idx, |t| (t.tid, t.generation))
                            .unwrap_or((u64::MAX, 0));

                    match crate::cap::space::CAP_SPACE
                        .lock()
                        .ipc_deposit_and_commit(
                            receiver.idx,
                            receiver.generation,
                            ThreadState::BlockedOnReceive,
                            None,
                            |_| {
                                Ok((
                                    delivered_msg.cap_transfer.clone(),
                                    delivered_msg.info.extra_caps,
                                ))
                            },
                            |tcb, cap_slots, cap_count| {
                                tcb.set_pending_ipc(PendingIpc {
                                    sender_idx,
                                    is_call: false,
                                    sender_tid,
                                    sender_gen,
                                    message: delivered_msg.clone(),
                                    cap_slots,
                                    cap_count,
                                });
                            },
                        ) {
                        Ok(..) => {}
                        Err(crate::cap::space::DepositCommitError::PeerGone(err)) => {
                            crate::serial_println!(
                                "[SYSCALL] SYS_NBSEND: receiver {} expired in the commit window: {}",
                                receiver.idx,
                                err
                            );
                            return u64::MAX;
                        }
                        Err(crate::cap::space::DepositCommitError::WindowRefused(err)) => {
                            // Commit-time refusal — same shape as
                            // SYS_SEND: the receiver requeues at the
                            // head and the sender learns NO_RECV_SLOTS.
                            crate::serial_println!(
                                "[SYSCALL] SYS_NBSEND: receiver window refused at commit: {}",
                                err
                            );
                            let _ = crate::cap::space::with_endpoint_mut(&endpoint_cap,
                                |ep| ep.push_recv_front(receiver.idx),
                            );
                            return SYS_ERR_IPC_NO_RECV_SLOTS;
                        }
                        Err(err) => {
                            crate::serial_println!(
                                "[SYSCALL] SYS_NBSEND: capability transfer rejected: {}",
                                err.message()
                            );
                            let _ = crate::cap::space::with_endpoint_mut(&endpoint_cap,
                                |ep| ep.push_recv_front(receiver.idx),
                            );
                            return u64::MAX;
                        }
                    }
                    scheduler::unblock_thread_if_generation(receiver.idx, receiver.generation);
                    0
                }
            }
        }
        SYS_NBRECV => {
            // IPC-FASE2 (ADR-IPC-FASE2): the non-blocking poll of the
            // receive door. Register map identical to SYS_RECV (R14 =
            // out ptr; R15 unused). A buffered caller still runs the
            // refused-sender sweep first; a waiting sender delivers
            // verbatim (CALL-sourced senders pair the reply link
            // exactly like RECV). An empty send side returns
            // SYS_ERR_IPC_WOULD_BLOCK WITHOUT queuing or marking the
            // caller.
            // RDI = endpoint CPtr, R14 = optional out buffer — the
            // SYS_RECV map verbatim (RDX reserved-ignored).
            let endpoint_cap =
                match lookup_typed_cptr(frame.rdi, CapType::Endpoint, CapRights::READ) {
                    Ok(cap) => cap,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_NBRECV: {}", err);
                        return u64::MAX;
                    }
                };
            let out_ptr = frame.r14;

            if let Err(err) = crate::mm::usercopy::validate_optional_user_output(
                out_ptr,
                core::mem::size_of::<RecvOutput>(),
            ) {
                crate::serial_println!("[SYSCALL] SYS_NBRECV: {}", err);
                return u64::MAX;
            }

            let receiver_idx = match scheduler::current_thread_idx() {
                Some(idx) => idx,
                None => {
                    crate::serial_println!("[SYSCALL] SYS_NBRECV: no current thread");
                    return u64::MAX;
                }
            };

            // IPC-FASE1/2: the refused-sender sweep runs identically —
            // a buffered caller wakes each refused sender before the
            // poll consults the queue.
            let mut refused_senders: heapless::Vec<
                usize,
                { crate::sched::scheduler::MAX_THREADS },
            > = heapless::Vec::new();
            let (result, sender) = {
                let mut space = crate::cap::space::CAP_SPACE.lock();
                match space.ipc_endpoint_recv_nb_window_checked(
                    endpoint_cap.object_ref,
                    receiver_idx,
                    &mut refused_senders,
                ) {
                    Some(result) => {
                        let sender = space
                            .endpoint_mut(endpoint_cap.object_ref)
                            .and_then(|ep| ep.take_last_received());
                        (result, sender)
                    }
                    None => {
                        crate::serial_println!(
                            "[SYSCALL] SYS_NBRECV: invalid endpoint object {}",
                            endpoint_cap.object_ref
                        );
                        return u64::MAX;
                    }
                }
            };
            for refused_idx in refused_senders.iter().copied() {
                scheduler::unblock_thread_if_pending_send_error(refused_idx, SYS_ERR_IPC_NO_RECV_SLOTS);
            }

            match result {
                ReceiveResult::Received {
                    sender_idx,
                    message,
                } => {
                    let Some(sender) = sender else {
                        crate::serial_println!("[SYSCALL] SYS_NBRECV: lost popped sender");
                        return u64::MAX;
                    };
                    if sender.idx != sender_idx {
                        crate::serial_println!(
                            "[SYSCALL] SYS_NBRECV: popped sender index mismatch"
                        );
                        return u64::MAX;
                    }

                    // T4c.4: revalidate the popped sender before any
                    // deposit or state write — verbatim from SYS_RECV.
                    let revalidated = scheduler::with_tcb_mut(sender_idx, |tcb| {
                        tcb.generation == sender.generation
                            && tcb.state == ThreadState::BlockedOnSend
                    })
                    .unwrap_or(false);
                    if !revalidated {
                        crate::serial_println!(
                            "[SYSCALL] SYS_NBRECV: sender slot {} reused before delivery",
                            sender_idx
                        );
                        return u64::MAX;
                    }

                    // NF-C1-1: recheck → deposit → reply-link commit
                    // under ONE combined hold (CAP_SPACE →
                    // THREADS[sender]) — verbatim from SYS_RECV.
                    let receiver_root = match thread_cspace_root_handle(receiver_idx, None) {
                        Ok(root) => root,
                        Err(err) => {
                            crate::serial_println!(
                                "[SYSCALL] SYS_NBRECV: capability transfer rejected: {}",
                                err
                            );
                            scheduler::with_tcb_mut(sender_idx, |tcb| {
                                tcb.pending_send_error = Some(u64::MAX)
                            });
                            scheduler::unblock_thread_if_generation(sender_idx, sender.generation);
                            return u64::MAX;
                        }
                    };
                    let mut sender_tid = u64::MAX;
                    let (cap_slots, cap_count, is_syscall) = match crate::cap::space::CAP_SPACE
                        .lock()
                        .ipc_deposit_and_commit(
                            sender_idx,
                            sender.generation,
                            ThreadState::BlockedOnSend,
                            Some(receiver_root),
                            |_| Ok((message.cap_transfer.clone(), message.info.extra_caps)),
                            |tcb, _slots, _count| {
                                sender_tid = tcb.tid;
                                let f_addr = tcb.syscall_frame;
                                let is_syscall = f_addr != 0
                                    // SAFETY: `f_addr` names the sender's own syscall frame; reborrow under the deposit-commit hold.
                                    && unsafe { &*(f_addr as *const SyscallFrame) }.rax == SYS_CALL;
                                if is_syscall {
                                    tcb.reply_thread = Some(receiver_idx);
                                    tcb.state = ThreadState::BlockedOnReceive;
                                }
                                is_syscall
                            },
                        ) {
                        Ok(ok) => ok,
                        Err(crate::cap::space::DepositCommitError::PeerGone(err)) => {
                            crate::serial_println!(
                                "[SYSCALL] SYS_NBRECV: sender {} expired in the commit window: {}",
                                sender_idx,
                                err
                            );
                            return u64::MAX;
                        }
                        Err(crate::cap::space::DepositCommitError::WindowRefused(err)) => {
                            crate::serial_println!(
                                "[SYSCALL] SYS_NBRECV: receiver window refused at commit: {}",
                                err
                            );
                            scheduler::with_tcb_mut(sender_idx, |tcb| {
                                tcb.pending_send_error = Some(SYS_ERR_IPC_NO_RECV_SLOTS)
                            });
                            scheduler::unblock_thread_if_generation(sender_idx, sender.generation);
                            return SYS_ERR_IPC_NO_RECV_SLOTS;
                        }
                        Err(err) => {
                            crate::serial_println!(
                                "[SYSCALL] SYS_NBRECV: capability transfer rejected: {}",
                                err.message()
                            );
                            scheduler::with_tcb_mut(sender_idx, |tcb| {
                                tcb.pending_send_error = Some(u64::MAX)
                            });
                            scheduler::unblock_thread_if_generation(sender_idx, sender.generation);
                            return u64::MAX;
                        }
                    };

                    if is_syscall {
                        // fix-w25-ipc-threads (F-IT-2): gated debt arm --
                        // a busy slot keeps the newest pairing; the
                        // displaced client resolves post-hold.
                        let displaced = scheduler::with_tcb_mut(receiver_idx, |tcb| {
                            gate_reply_owed(tcb, sender_idx, sender.generation)
                        })
                        .flatten();
                        if let Some(idx) = displaced {
                            resolve_displaced_reply_debt(receiver_idx, idx);
                        }
                        #[cfg(feature = "pi-inheritance")]
                        scheduler::pi_note_reply_wait(sender_idx, receiver_idx);
                    } else {
                        scheduler::unblock_thread_if_generation(sender_idx, sender.generation);
                    }

                    // C3 copyout-after-commit — verbatim from SYS_RECV.
                    let recv_buffer = scheduler::with_tcb_mut(receiver_idx, |t| {
                        t.ipc_buffer.map(|b| b.phys)
                    })
                    .flatten();
                    if let Err(err) = write_recv_output_buffered_or(
                        recv_buffer,
                        out_ptr,
                        sender_tid,
                        &message,
                        &cap_slots,
                        cap_count,
                    ) {
                        crate::serial_println!(
                            "[SYSCALL] SYS_NBRECV: copyout failed after commit: {}",
                            err
                        );
                        ipc_copyout_mitigate(frame, &message, cap_count, &cap_slots);
                        return SYS_ERR_IPC_COPYOUT;
                    }
                    message.words[0]
                }
                // fix-w25-fault-entry (F-FE-1): a recorded fault
                // notification consumed off `pending_fault` — copyout
                // + word0 only; the producer was never queued.
                ReceiveResult::FaultNotification {
                    sender_tid,
                    message,
                    ..
                } => {
                    let recv_buffer =
                        scheduler::with_tcb_mut(receiver_idx, |t| t.ipc_buffer.map(|b| b.phys))
                            .flatten();
                    if let Err(err) = write_recv_output_buffered_or(
                        recv_buffer,
                        out_ptr,
                        sender_tid,
                        &message,
                        &[0; 3],
                        0,
                    ) {
                        crate::serial_println!(
                            "[SYSCALL] SYS_NBRECV: fault notification copyout failed: {}",
                            err
                        );
                        ipc_copyout_mitigate(frame, &message, 0, &[0; 3]);
                        return SYS_ERR_IPC_COPYOUT;
                    }
                    message.words[0]
                }
                ReceiveResult::WouldBlock => SYS_ERR_IPC_WOULD_BLOCK,
                ReceiveResult::Blocked => {
                    unreachable!("non-blocking recv reported Blocked")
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

            let count = frame.r8 as usize;
            if count == 0 {
                crate::serial_println!("[SYSCALL] SYS_RETYPE: count must be > 0");
                return u64::MAX;
            }

            let root = match current_cspace_root() {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_RETYPE: {}", err);
                    return u64::MAX;
                }
            };

            // a-sys-corr (F-SYS-1-3): decode the width — a bare `as`
            // truncation let a ≥2⁸ r10 alias a legal size_bits before
            // validate_retype_request's own range check ran.
            let object_size_bits = match u8::try_from(frame.r10) {
                Ok(v) => v,
                Err(_) => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_RETYPE: invalid object size bits {}",
                        frame.r10
                    );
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

            match crate::cap::space::copy_cap_to_cnode_slot(
                &root,
                frame.rdi,
                frame.rsi,
                dest_slot,
            ) {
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
                // G8: 4 KiB and 2 MiB frames map; the unmap/protect arms
                // keep their own granularity rules.
                if frame_obj.size_bits() != FRAME_OBJECT_SIZE_BITS_4K
                    && frame_obj.size_bits() != FRAME_OBJECT_SIZE_BITS_2M
                {
                    return Err("unsupported frame object size");
                }
                if frame_obj.size_bits() == FRAME_OBJECT_SIZE_BITS_2M
                    && user_vaddr.as_u64() % (1u64 << FRAME_OBJECT_SIZE_BITS_2M) != 0
                {
                    return Err("huge frame maps only at a 2 MiB-aligned window");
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

                let mut vmm = PageTableManager::new_for_process(vspace_root);
                if vmm.translate(user_vaddr).is_some() {
                    return Err("virtual address already mapped");
                }
                // F-20-5: refuse BEFORE committing the PTE when the
                // mapping-record slots are full — a PTE without a record
                // is invisible to reclaim (frame freed while mapped).
                if !frame_obj.has_mapping_capacity() {
                    return Err("frame mapping record capacity reached");
                }

                if frame_obj.size_bits() == FRAME_OBJECT_SIZE_BITS_2M {
                    vmm.map_huge_page(user_vaddr, frame_obj.phys_base(), page_flags)
                        .map_err(|_| "page table allocation failed")?;
                } else {
                    vmm.map_page(user_vaddr, frame_obj.phys_base(), page_flags)
                        .map_err(|_| "page table allocation failed")?;
                }
                if frame_obj
                    .add_mapping(vspace_root, user_vaddr.as_u64(), frame.rdx, caller_root)
                    .is_err()
                {
                    // Defensive: unreachable after the pre-check under
                    // this hold, but never leave a committed PTE without
                    // its record.
                    // F-VS-2: a wedged shootdown now names the frame --
                    // re-drive once; if it stays unproven keep a pending
                    // mark so the next sweep re-drives it.
                    let unmap_unproven = matches!(
                        vmm.unmap_page(user_vaddr),
                        Err(crate::mm::vmm::UnmapError::ShootdownFailed(..))
                    ) && crate::mm::vmm::PageTableManager::retry_vspace_shootdown(
                        vspace_root,
                        user_vaddr,
                    )
                    .is_err();
                    if unmap_unproven {
                        frame_obj.mark_mapping_pending(vspace_root, user_vaddr.as_u64());
                    }
                    return Err("frame mapping record capacity reached");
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
                if frame_obj.size_bits() != FRAME_OBJECT_SIZE_BITS_4K
                    && frame_obj.size_bits() != FRAME_OBJECT_SIZE_BITS_2M
                {
                    return Err("unsupported frame object size");
                }
                let owner_root = frame_obj.owner_cspace_root();

                let mut selected = [None; crate::cap::space::MAX_MAPPINGS];
                let mut sel_count = 0;
                for opt_m in frame_obj.mappings().iter().copied() {
                    if let Some(m) = opt_m {
                        if caller_root == owner_root
                            || (frame_cap.has_right(CapRights::REVOKE)
                                && m.mapper_cspace_root == caller_root)
                        {
                            selected[sel_count] = Some(m);
                            sel_count += 1;
                        }
                    }
                }

                if sel_count == 0 {
                    return Err("frame is not mapped");
                }

                let mut first_unmapped_vaddr = None;
                for mapping in selected.iter().copied().take(sel_count).flatten() {
                    // F-MEM-1-1: the mapping record's stored root is
                    // verified live BEFORE any walk — the same tri-state
                    // consult `unmap_frame_translations` performs.
                    // Destroyed → the translation died with the tables,
                    // drop the stale record and continue.
                    // NeverRegistered → lifecycle unproven: retain the
                    // record, refuse the whole syscall (fail-closed) —
                    // UNLESS it is the caller's own running root: the
                    // roottask/kernel PML4s predate the registry, and a
                    // stale record can never name a root still in CR3.
                    match crate::mm::vmm::vspace_registration_state_at(
                        mapping.vspace_root,
                        mapping.vspace_generation,
                    ) {
                        crate::mm::vmm::VSpaceRegistration::Destroyed => {
                            let _ = frame_obj.remove_mapping_exact(mapping);
                            continue;
                        }
                        crate::mm::vmm::VSpaceRegistration::NeverRegistered => {
                            if mapping.vspace_root != crate::mm::vmm::active_pml4() {
                                return Err(
                                    "mapping record vspace lifecycle unproven — retained, syscall refused",
                                );
                            }
                        }
                        crate::mm::vmm::VSpaceRegistration::Registered => {}
                    }
                    let mapped_virt = VirtAddr::new(mapping.user_vaddr);
                    let mut vmm = PageTableManager::new_for_process(mapping.vspace_root);
                    // F-MEM-1-1: phys-match BEFORE PTE mutation — the
                    // conditional unmap verifies the live leaf maps this
                    // frame's phys under the same edit hold that clears
                    // it (no check-then-clear TOCTOU; a stale or
                    // re-targeted record can never clear a victim PTE).
                    match vmm.unmap_page_expect(mapped_virt, frame_obj.phys_base()) {
                        Ok(crate::mm::vmm::ExpectUnmap::Unmapped(_)) => {}
                        Ok(crate::mm::vmm::ExpectUnmap::Absent)
                        | Ok(crate::mm::vmm::ExpectUnmap::PhysMismatch(_)) => {
                            // Stale bookkeeping on a live root: the leaf
                            // is absent or belongs to another frame —
                            // drop the record, do not touch the PTE.
                            let _ = frame_obj.remove_mapping_exact(mapping);
                            continue;
                        }
                        Err(crate::mm::vmm::UnmapError::NotMapped) => {
                            // inspect-free walk proved absent — same as
                            // Absent; drop the stale record.
                            let _ = frame_obj.remove_mapping_exact(mapping);
                            continue;
                        }
                        Err(crate::mm::vmm::UnmapError::ShootdownFailed(_, err)) => {
                            // F-20-4: PTE cleared, shootdown unproven —
                            // mark the record pending so the reclaim pass
                            // re-drives the shootdown instead of dropping
                            // it on translate→None.
                            frame_obj.mark_mapping_pending(mapping.vspace_root, mapping.user_vaddr);
                            crate::serial_println!(
                                "[SYSCALL] SYS_FRAME_UNMAP: TLB shootdown failed ({:?}); frame not reclaimed",
                                err
                            );
                            return Err("TLB shootdown failed; frame not reclaimed");
                        }
                    };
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

                let mut selected = [None; crate::cap::space::MAX_MAPPINGS];
                let mut sel_count = 0;
                for opt_m in frame_obj.mappings().iter().copied() {
                    if let Some(m) = opt_m {
                        if caller_root == owner_root
                            || (frame_cap.has_right(CapRights::REVOKE)
                                && m.mapper_cspace_root == caller_root)
                        {
                            selected[sel_count] = Some(m);
                            sel_count += 1;
                        }
                    }
                }

                if sel_count == 0 {
                    return Err("frame is not mapped");
                }

                for mapping in selected.iter().copied().take(sel_count).flatten() {
                    // F-MEM-1-1: the stored root is verified live BEFORE
                    // the walk — a record naming a dead or lifecycle-
                    // unproven root is refused outright, never unmapped
                    // and re-mapped into a re-issued table (the forged-
                    // PTE vector the audit describes).
                    match crate::mm::vmm::vspace_registration_state_at(
                        mapping.vspace_root,
                        mapping.vspace_generation,
                    ) {
                        crate::mm::vmm::VSpaceRegistration::Registered => {}
                        crate::mm::vmm::VSpaceRegistration::NeverRegistered
                            if mapping.vspace_root == crate::mm::vmm::active_pml4() =>
                        {
                            // Caller's own running root — structurally
                            // live (roottask/kernel PML4s predate the
                            // registry); the expect-unmap phys-match
                            // still guards the PTE below.
                        }
                        crate::mm::vmm::VSpaceRegistration::Destroyed
                        | crate::mm::vmm::VSpaceRegistration::NeverRegistered => {
                            return Err("mapping record vspace is not live — re-protect refused");
                        }
                    }
                    let mapped_virt = VirtAddr::new(mapping.user_vaddr);
                    let mut vmm = PageTableManager::new_for_process(mapping.vspace_root);
                    // F-MM-1-8: ONE edit hold covers the phys-match, the
                    // flag swap, and the Protect shootdown — the old
                    // unmap→map pair dropped and re-took the hold, so a
                    // racing installer could land in the freed VA. The
                    // swap also removes the old map-failure arm (the
                    // leaf exists, no allocation happens).
                    match vmm.reprotect_page_expect(
                        mapped_virt,
                        frame_obj.phys_base(),
                        page_flags,
                    ) {
                        Ok(crate::mm::vmm::ExpectReprotect::Reprotected(_)) => {}
                        Ok(crate::mm::vmm::ExpectReprotect::Absent)
                        | Ok(crate::mm::vmm::ExpectReprotect::PhysMismatch(_)) => {
                            // Stale bookkeeping on a live root — drop
                            // the record (nothing to re-protect), never
                            // touch the PTE; remaining live records
                            // still re-protect.
                            let _ = frame_obj.remove_mapping_exact(mapping);
                            continue;
                        }
                        Err(crate::mm::vmm::UnmapError::NotMapped) => {
                            return Err("frame mapping missing in page tables");
                        }
                        Err(crate::mm::vmm::UnmapError::ShootdownFailed(_, err)) => {
                            // F-20-4: leaf re-flagged, shootdown unproven
                            // — mark pending so reclaim re-drives the
                            // shootdown rather than dropping the record.
                            frame_obj.mark_mapping_pending(mapping.vspace_root, mapping.user_vaddr);
                            crate::serial_println!(
                                "[SYSCALL] SYS_FRAME_PROTECT: TLB shootdown failed ({:?}); page re-protected, invalidation unproven",
                                err
                            );
                            return Err("TLB shootdown failed; invalidation unproven");
                        }
                    };

                    if !frame_obj.update_mapping_flags(mapping, frame.rsi) {
                        return Err("frame mapping metadata missing");
                    }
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
            // RDX = reserved (must be zero)
            if frame.rdx != 0 {
                crate::serial_println!("[SYSCALL] SYS_TCB_CREATE: reserved argument must be zero");
                return u64::MAX;
            }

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

            let priority =
<<<<<<< HEAD
                match crate::cap::space::with_tcb_object_mut(&tcb_cap, |tcb_obj| {
                    if tcb_obj.bound_thread_idx().is_some() {
=======
                match crate::cap::space::with_tcb_object_mut(tcb_cap.object_ref, |tcb_obj| {
                    if tcb_obj.bound_thread().is_some() {
>>>>>>> origin/solo-integration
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
                "tcb-child",
                priority,
                cspace_root,
                vspace_root,
                frame.rsi,
            ) {
                Ok(idx) => idx,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_CREATE: {}", err);
                    return u64::MAX;
                }
            };

<<<<<<< HEAD
            let bind_result = crate::cap::space::with_tcb_object_mut(&tcb_cap, |tcb_obj| {
                if tcb_obj.bound_thread_idx().is_some() {
                    return Err("TCB object became bound during creation");
                }
                // a-tcb-corr (F-TCB-1-4): the binding records the
                // (idx, generation) incarnation — read inside this
                // same hold (CAP_SPACE → THREADS is the legal nest).
                let bound_gen =
                    scheduler::with_tcb_mut(thread_idx, |tcb| tcb.generation).unwrap_or(0);
                tcb_obj.bind_thread(thread_idx, bound_gen);
                Ok(())
            });
            match bind_result {
                Some(Ok(())) => {}
                Some(Err(err)) => {
                    let _ = scheduler::delete_thread(thread_idx, None);
=======
            let created_identity = match scheduler::with_tcb_mut(thread_idx, |tcb| {
                TcbIdentity::new(thread_idx, tcb.generation)
            }) {
                Some(identity) => identity,
                None => return u64::MAX,
            };
            let bind_result =
                crate::cap::space::with_tcb_object_mut(tcb_cap.object_ref, |tcb_obj| {
                    if tcb_obj.bound_thread().is_some() {
                        return Err("TCB object became bound during creation");
                    }
                    tcb_obj.bind_thread(created_identity);
                    Ok(())
                });
            match bind_result {
                Some(Ok(())) => {}
                Some(Err(err)) => {
                    let _ = scheduler::delete_thread_identified(created_identity);
>>>>>>> origin/solo-integration
                    crate::serial_println!("[SYSCALL] SYS_TCB_CREATE: {}", err);
                    return u64::MAX;
                }
                None => {
<<<<<<< HEAD
                    let _ = scheduler::delete_thread(thread_idx, None);
=======
                    let _ = scheduler::delete_thread_identified(created_identity);
>>>>>>> origin/solo-integration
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
            // G-19-1 / R-20-1: post-spawn this keeps claim + enqueue only —
            // the reclaim thread runs the body + revalidation.
            crate::cap::space::drain_pending_reclaim_via_thread();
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

<<<<<<< HEAD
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
=======
            if crate::cap::space::cspace_has_tcb_caps(own_cspace) {
                crate::serial_println!(
                    "[SYSCALL] SYS_PROCESS_EXIT: refused — CSpace still owns TCB caps"
                );
>>>>>>> origin/solo-integration
                return u64::MAX;
            }
            let self_identity = match scheduler::with_tcb_mut(self_idx, |tcb| {
                TcbIdentity::new(self_idx, tcb.generation)
            }) {
                Some(identity) => identity,
                None => return u64::MAX,
            };
            // Record the teardown intent BEFORE destroying anything: a
            // full pending table refuses with the process fully intact.
<<<<<<< HEAD
            // F-MEM-REV-1-1: the record carries the binding's incarnation
            // too — the reaper's destroy stays pinned to THIS vspace even
            // if the phys is re-issued before it sweeps.
            let own_vspace_generation = scheduler::with_tcb_mut(self_idx, |tcb| {
                tcb.vspace_generation
            })
            .unwrap_or(0);
            if !scheduler::record_pending_exit(self_idx, own_vspace, own_vspace_generation) {
=======
            if !scheduler::record_pending_exit(self_identity, own_vspace) {
>>>>>>> origin/solo-integration
                crate::serial_println!(
                    "[SYSCALL] SYS_PROCESS_EXIT: refused — pending-exit table full"
                );
                return u64::MAX;
            }

            // Preflight every sibling BEFORE the first deletion. A sibling
            // still executing, switching out, or pinned by an IPC delivery
            // refuses the exit with the process intact.
            let mut siblings = [None; crate::sched::scheduler::MAX_THREADS];
            let mut sibling_count = 0usize;
            for idx in 0..crate::sched::scheduler::MAX_THREADS {
                if idx == self_idx {
                    continue;
                }
                let candidate = match scheduler::with_tcb_mut(idx, |tcb| {
                    if tcb.vspace_root == own_vspace {
                        Some((
                            TcbIdentity::new(idx, tcb.generation),
                            tcb.state,
                            tcb.active_on_cpu,
                            tcb.users,
                            tcb.dying,
                        ))
                    } else {
                        None
                    }
                }) {
                    Some(candidate) => candidate,
                    None => continue,
                };
                if let Some((identity, state, active, users, dying)) = candidate {
                    if state.is_active() || active.is_some() || users != 0 || dying {
                        scheduler::cancel_pending_exit(self_identity);
                        crate::serial_println!(
                            "[SYSCALL] SYS_PROCESS_EXIT: refused — sibling {} is not quiescent",
                            identity.index
                        );
                        return u64::MAX;
                    }
                    siblings[sibling_count] = Some(identity);
                    sibling_count += 1;
                }
            }
            for identity in siblings.iter().flatten() {
                if scheduler::delete_thread_identified(*identity).is_err() {
                    // A sibling changed after the preflight. Fail closed: the
                    // exit is cancelled, the record is removed, and the caller
                    // may retry once the sibling is quiescent again.
                    scheduler::cancel_pending_exit(self_identity);
                    crate::serial_println!(
                        "[SYSCALL] SYS_PROCESS_EXIT: sibling {} changed during teardown",
                        identity.index
                    );
                    return u64::MAX;
                }
            }

            // CSpace teardown. A TCB-bearing CSpace refuses (the process
            // must release its TCB caps first — A3 documented contract).
<<<<<<< HEAD
            // a-class-rrc-corr (R-CLASS-REV-CORR-1-2): the destroy report's
            // `removed_ioport` flag now drives the sweep it documents.
            match crate::cap::space::destroy_cspace(&own_cspace) {
                Ok(report) => {
                    if report.removed_ioport {
                        recompute_ioport_ranges();
                    }
                }
                Err(err) => {
                    // R-19-3 §3.10: the pending-exit record was speculative —
                    // a failed destroy must release it, not leak the slot.
                    // class3-r3-corr (R-CLASS3-R2-2): keyed on this exit's
                    // own (idx, vspace, vspace_generation) — the release
                    // can never eat a record minted for another
                    // incarnation of the index.
                    scheduler::release_pending_exit(
                        self_idx,
                        own_vspace,
                        own_vspace_generation,
                    );
                    crate::serial_println!("[SYSCALL] SYS_PROCESS_EXIT: cspace destroy: {}", err);
                    return u64::MAX;
                }
=======
            if let Err(err) = crate::cap::space::destroy_cspace(own_cspace) {
                scheduler::cancel_pending_exit(self_identity);
                crate::serial_println!("[SYSCALL] SYS_PROCESS_EXIT: cspace destroy: {}", err);
                return u64::MAX;
>>>>>>> origin/solo-integration
            }

            // Mark dying + block permanently. block_current performs the
            // context switch here; nothing after it runs in this context.
<<<<<<< HEAD
            // i2-corr/M-I2-1: the mark and the pending-exit record's
            // `committed` bit flip under ONE THREADS hold — the exit can
            // no longer abort (destroy_cspace succeeded), so commit is
            // indivisible with the mark to every deleter reading under
            // its own THREADS hold. A deleter that refused while the
            // record was still speculative restores only `was_dying` and
            // revokes its own mark; after this point it restores `true`.
            scheduler::mark_dying_commit_pending_exit(self_idx);
            // ADR-0013: the caller's exit code — low 32 bits of RDI only;
            // the class field is kernel-assigned here, so userland cannot
            // forge KILLED/FAULTED. Recorded post-commit (the exit can no
            // longer abort); bounded table, never a refusal.
            let exit_gen = scheduler::with_tcb_mut(self_idx, |tcb| tcb.generation).unwrap_or(0);
            scheduler::record_exit_status(
                self_idx,
                exit_gen,
                (abi::EXIT_CLASS_EXITED << 32) | (frame.rdi & 0xFFFF_FFFF),
            );
=======
            if scheduler::with_tcb_mut(self_idx, |tcb| {
                if tcb.generation != self_identity.generation {
                    return false;
                }
                tcb.dying = true;
                true
            }) != Some(true)
            {
                scheduler::cancel_pending_exit(self_identity);
                return u64::MAX;
            }
>>>>>>> origin/solo-integration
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
<<<<<<< HEAD
            // a-tcb-corr (F-TCB-1-4): the probe binds (idx, generation)
            // — every use below revalidates that incarnation inside its
            // own hold.
            let (target_idx, target_gen) = match bound_tcb_thread_idx(&tcb_cap) {
                Ok(pair) => pair,
=======
            let target_identity = match bound_tcb_identity(&tcb_cap) {
                Ok(identity) => identity,
>>>>>>> origin/solo-integration
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_DELETE: {}", err);
                    return u64::MAX;
                }
            };
<<<<<<< HEAD
            let target_root = match thread_cspace_root_handle(target_idx, Some(target_gen)) {
=======
            let target_idx = target_identity.index;
            let target_root = match thread_cspace_root_id(target_idx) {
>>>>>>> origin/solo-integration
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

<<<<<<< HEAD
            // P28/28.7 (DQ-28-4): the thread's VSpace is lifecycle-bound
            // to its binders — capture the root before the slot clears so
            // a last-binder delete reclaims it below.
            // F-MEM-REV-1-1: capture the incarnation with the root — the
            // consult and destroy below name THIS binding, not whatever
            // the phys later re-issues as.
            // a-tcb-corr (F-TCB-1-4): and THIS thread's incarnation — a
            // recycled occupant's vspace is never captured for the
            // bound record's teardown.
            let (bound_vspace, bound_generation) = scheduler::with_tcb_mut(target_idx, |tcb| {
                if tcb.generation == target_gen {
                    (tcb.vspace_root, tcb.vspace_generation)
                } else {
                    (PhysAddr::ZERO, 0)
                }
            })
            .unwrap_or((PhysAddr::ZERO, 0));

            if let Err(err) = scheduler::delete_thread_door(target_idx, Some(target_gen)) {
=======
            if let Err(err) = scheduler::delete_thread_identified(target_identity) {
>>>>>>> origin/solo-integration
                crate::serial_println!("[SYSCALL] SYS_TCB_DELETE: {}", err);
                return u64::MAX;
            }

            // ADR-0013 / exit-status-r1-corr (F-ES1-2/F-ES1-4):
            // kernel-assigned KILLED status for the deleted thread —
            // the in-erase hold already stamped `KILLED |
            // EXIT_REASON_TCB_DELETE` (r2-corr stamp-then-erase), so
            // this same-word same-key refresh is a no-op under
            // first-terminal-wins; it is kept as the arm's explicit
            // evidence record. The deleting cap is NOT consumed —
            // `unbind_thread` leaves it dead-bound (`dead_thread`
            // breadcrumb), so the killer itself — and any other
            // TCB-cap READ holder — can still read-and-pop the record
            // via SYS_TCB_EXIT_STATUS (pop-on-READ: first consumes).
            scheduler::record_exit_status(
                target_idx,
                target_gen,
                (abi::EXIT_CLASS_KILLED << 32) | abi::EXIT_REASON_TCB_DELETE,
            );

            // P28/28.7 (DQ-28-4): kernel-side teardown bound to the
            // lifecycle — a VSpace dies with its last bound thread, the
            // same contract the SYS_PROCESS_EXIT reaper already applies.
            // This is what makes the failed-spawn orphan reachable: init's
            // `spawn_unwind` deletes the bound TCB and the child VSpace
            // goes with it. Registered roots only — C2-N1 treats a
            // never-registered root's lifecycle as unproven. Best-effort:
            // a refusal (still-active root, concurrent binder) is logged
            // and retained, never folded into the delete's result.
            // 28.8 (28-rev F-8): the scan below and `destroy_vspace` are
            // NOT atomic — the two acquisitions stay separate by design,
            // but the window's outcome is now closed (F-SYS2-2 + its
            // F-VU-REV-1 completion in corr-w25-fix-vspace-ucv): a
            // TCB_CONFIGURE bind authorized between scan and tombstone
            // carries a bind-pending mark that `destroy_vspace`
            // consults inside its own CAP_SPACE hold and refuses the
            // reclaim on, and a bind whose mark -> commit -> unmark all
            // landed inside this gap is caught by the binder rescan
            // `destroy_vspace` now runs under its CAP -> EDIT hold
            // before tombstoning -- the dangling bound reference can no
            // longer be minted in either interleaving.
            if bound_vspace != PhysAddr::ZERO
                && crate::mm::vmm::vspace_registration_state_at(bound_vspace, bound_generation)
                    == crate::mm::vmm::VSpaceRegistration::Registered
                && !(0..scheduler::MAX_THREADS).any(|idx| {
                    scheduler::with_tcb_mut(idx, |tcb| {
                        tcb.vspace_root == bound_vspace
                            && tcb.vspace_generation == bound_generation
                    })
                    .unwrap_or(false)
                })
            {
                match crate::mm::vmm::destroy_vspace(bound_vspace, bound_generation) {
                    Ok(report) => crate::serial_println!(
                        "[SYSCALL] SYS_TCB_DELETE: last-binder VSpace {:#x} reclaimed ({} leaf + {} table frames)",
                        bound_vspace.as_u64(),
                        report.leaf_frames,
                        report.table_frames
                    ),
                    Err(reason) => crate::serial_println!(
                        "[SYSCALL] SYS_TCB_DELETE: VSpace {:#x} retained ({})",
                        bound_vspace.as_u64(),
                        reason
                    ),
                }
            }

            let clear_result =
<<<<<<< HEAD
                crate::cap::space::with_tcb_object_mut(&tcb_cap, |tcb_obj| match tcb_obj
                    .bound_thread()
                {
                    // a-tcb-corr (F-TCB-1-4): the clear is pair-exact —
                    // a record re-bound to the recycled index's next
                    // thread is never torn down by this door.
                    Some((bound_idx, bound_gen))
                        if bound_idx == target_idx && bound_gen == target_gen =>
                    {
                        tcb_obj.unbind_thread();
                        Ok(())
                    }
                    Some(_) => Err("TCB object binding changed during delete"),
                    // `delete_thread` clears the binding by object
                    // identity on the erase path — a `None` here is the
                    // already-torn-down state, not an unbound object.
                    None => Ok(()),
=======
                crate::cap::space::with_tcb_object_mut(tcb_cap.object_ref, |tcb_obj| {
                    match tcb_obj.bound_thread() {
                        Some(bound) if bound == target_identity => {
                            tcb_obj.unbind_thread();
                            Ok(())
                        }
                        Some(_) => Err("TCB object binding changed during delete"),
                        // The scheduler already unbound this identity during
                        // teardown; the delete itself succeeded.
                        None => Ok(()),
                    }
>>>>>>> origin/solo-integration
                });
            match clear_result {
                Some(Ok(())) => 0,
                Some(Err(err)) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_DELETE: {}", err);
                    u64::MAX
                }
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

<<<<<<< HEAD
            let result = crate::cap::space::with_tcb_object_mut(&tcb_cap, |tcb_obj| match tcb_obj
                .bound_thread_idx()
            {
                Some(existing)
                    if existing != current_idx && !tcb_cap.has_right(CapRights::REVOKE) =>
                {
                    Err("TCB object already bound; REVOKE right required to rebind")
                }
                _ => {
                    // a-tcb-corr (F-TCB-1-4): (idx, generation) is
                    // bound atomically under this hold.
                    let bound_gen =
                        scheduler::with_tcb_mut(current_idx, |tcb| tcb.generation).unwrap_or(0);
                    tcb_obj.bind_thread(current_idx, bound_gen);
                    // a-wave4-corr (m-WAVE4-3): `None` while the
                    // TCB still carries the retype default — a
                    // bare scratch/probe bind applies nothing to
                    // the bound thread (read-only liveness probe).
                    Ok((tcb_obj.configured_priority(), bound_gen))
                }
            });

            match result {
                Some(Ok((priority, bound_gen))) => match priority {
                    Some(priority) => {
                        match scheduler::set_thread_priority(current_idx, priority, Some(bound_gen))
                        {
                            Ok(()) => 0,
                            Err(err) => {
                                crate::serial_println!("[SYSCALL] SYS_TCB_BIND_CURRENT: {}", err);
                                u64::MAX
                            }
                        }
=======
            let current_identity = match scheduler::with_tcb_mut(current_idx, |tcb| {
                TcbIdentity::new(current_idx, tcb.generation)
            }) {
                Some(identity) => identity,
                None => return u64::MAX,
            };
            let result =
                crate::cap::space::with_tcb_object_mut(tcb_cap.object_ref, |tcb_obj| {
                    match tcb_obj.bound_thread() {
                        Some(existing)
                            if existing != current_identity
                                && !tcb_cap.has_right(CapRights::REVOKE) =>
                        {
                            Err("TCB object already bound; REVOKE right required to rebind")
                        }
                        _ => {
                            tcb_obj.bind_thread(current_identity);
                            Ok(tcb_obj.priority())
                        }
                    }
                });

            match result {
                Some(Ok(priority)) => match scheduler::set_thread_priority_identity(
                    current_idx,
                    current_identity.generation,
                    priority,
                ) {
                    Ok(()) => 0,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_TCB_BIND_CURRENT: {}", err);
                        u64::MAX
>>>>>>> origin/solo-integration
                    }
                    None => 0,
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

            // a-tcb-corr (F-TCB-1-4): the probe binds (idx,
            // generation) — the bind inside the CAP_SPACE hold
            // re-verifies that incarnation before recording it.
            let (target_idx, target_gen) = match scheduler::thread_idx_by_tid(frame.rsi) {
                Some(pair) => pair,
                None => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_BIND_THREAD: target tid not found");
                    return u64::MAX;
                }
            };

            let target_identity = match scheduler::with_tcb_mut(target_idx, |tcb| {
                TcbIdentity::new(target_idx, tcb.generation)
            }) {
                Some(identity) => identity,
                None => return u64::MAX,
            };
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_BIND_THREAD: {}", err);
                    return u64::MAX;
                }
            };
<<<<<<< HEAD
            let target_root = match thread_cspace_root_handle(target_idx, Some(target_gen)) {
=======
            let target_idx = target_identity.index;
            let target_root = match thread_cspace_root_id(target_idx) {
>>>>>>> origin/solo-integration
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

<<<<<<< HEAD
            let result = crate::cap::space::with_tcb_object_mut(&tcb_cap, |tcb_obj| {
                // a-i1-corr (A-I1-1): refuse a bind whose target is
                // already on the death path. The check runs INSIDE
                // the CAP_SPACE hold (THREADS nests under it — the
                // inverse order is the banned one), which makes the
                // bind atomic against delete_thread's
                // mark→capture→clear chain: a bind whose section
                // runs before the capture is swept by
                // `unbind_all_tcb_objects_bound_to`, and one after
                // it sees `dying` and refuses — a probe reads the
                // honest dead signal instead of landing a binding
                // the erase already missed.
                // i1-corr2 (m-I1-1): `target_idx` was resolved from
                // `frame.rsi` OUTSIDE this hold — the entry may have
                // erased and recycled into a different thread before
                // the hold was taken. Re-verify the occupant's tid
                // inside the hold so the flag checked and the object
                // bound describe the same thread; a recycled idx
                // carries a different tid (tids are never reused) and
                // refuses here instead of binding an innocent.
                // a-tcb-corr (F-TCB-1-4): re-verify (tid, dying,
                // generation) — the recorded binding names the
                // re-verified incarnation, not whatever a recycled
                // index now carries.
                let bind_gen = match scheduler::with_tcb_mut(target_idx, |tcb| {
                    (tcb.tid, tcb.dying, tcb.generation)
                }) {
                    Some((tid, false, probed_gen)) if tid == frame.rsi => probed_gen,
                    _ => return Err("target thread is dying or gone"),
                };
                match tcb_obj.bound_thread_idx() {
                    Some(existing)
                        if existing != target_idx && !tcb_cap.has_right(CapRights::REVOKE) =>
                    {
                        Err("TCB object already bound; REVOKE right required to rebind")
                    }
                    _ => {
                        tcb_obj.bind_thread(target_idx, bind_gen);
                        // a-wave4-corr (m-WAVE4-3): `None` while
                        // the TCB still carries the retype default
                        // — the registry/vfs/tmpfs/spawn-door
                        // liveness probes bind a bare scratch TCB
                        // and must never mutate the probed thread
                        // (a retype-default 128 write was vacuous
                        // in-tree only by fleet accident).
                        Ok((tcb_obj.configured_priority(), bind_gen))
=======
            let result =
                crate::cap::space::with_tcb_object_mut(tcb_cap.object_ref, |tcb_obj| {
                    match tcb_obj.bound_thread() {
                        Some(existing)
                            if existing != target_identity
                                && !tcb_cap.has_right(CapRights::REVOKE) =>
                        {
                            Err("TCB object already bound; REVOKE right required to rebind")
                        }
                        _ => {
                            tcb_obj.bind_thread(target_identity);
                            Ok(tcb_obj.priority())
                        }
>>>>>>> origin/solo-integration
                    }
                }
            });

            match result {
<<<<<<< HEAD
                Some(Ok((priority, bound_gen))) => match priority {
                    Some(priority) => match scheduler::set_thread_priority(
                        target_idx,
                        priority,
                        Some(bound_gen),
                    ) {
                        Ok(()) => 0,
                        Err(err) => {
                            crate::serial_println!("[SYSCALL] SYS_TCB_BIND_THREAD: {}", err);
                            u64::MAX
                        }
                    },
                    // The scratch-probe path: bind recorded, nothing
                    // applied — the liveness query is read-only on the
                    // probed thread (a-wave4-corr/m-WAVE4-3).
                    None => 0,
=======
                Some(Ok(priority)) => match scheduler::set_thread_priority_identity(
                    target_idx,
                    target_identity.generation,
                    priority,
                ) {
                    Ok(()) => 0,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_TCB_BIND_THREAD: {}", err);
                        u64::MAX
                    }
>>>>>>> origin/solo-integration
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
<<<<<<< HEAD
            let (target_idx, target_gen) = match bound_tcb_thread_idx(&tcb_cap) {
                Ok(pair) => pair,
=======
            let target_identity = match bound_tcb_identity(&tcb_cap) {
                Ok(identity) => identity,
>>>>>>> origin/solo-integration
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SET_PRIORITY: {}", err);
                    return u64::MAX;
                }
            };
<<<<<<< HEAD
            let target_root = match thread_cspace_root_handle(target_idx, Some(target_gen)) {
=======
            let target_idx = target_identity.index;
            let target_root = match thread_cspace_root_id(target_idx) {
>>>>>>> origin/solo-integration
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

<<<<<<< HEAD
            if let Err(err) = scheduler::set_thread_priority(target_idx, new_priority, Some(target_gen)) {
=======
            if let Err(err) = scheduler::set_thread_priority_identity(target_idx, target_identity.generation, new_priority) {
>>>>>>> origin/solo-integration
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
        SYS_TCB_SET_IPC_BUFFER => {
            // IPC-FASE1 (ADR IPC-FASE1, decision A): bind a frame as the
            // target's IPC buffer — the envelope body (send words, send
            // cap cptrs), the declared receive window, and the delivery
            // out-block all live in it; the kernel accesses it via the
            // direct map only, never the recorded user vaddr.
            // RDI = target TCB CPtr (WRITE), RSI = frame CPtr
            // (0 = unbind), RDX = user vaddr hint (recorded, never
            // dereferenced).
            let tcb_cap = match lookup_typed_cptr(frame.rdi, CapType::Tcb, CapRights::WRITE) {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SET_IPC_BUFFER: {}", err);
                    return u64::MAX;
                }
            };
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SET_IPC_BUFFER: {}", err);
                    return u64::MAX;
                }
            };
            let (target_idx, target_gen) = match bound_tcb_thread_idx(&tcb_cap) {
                Ok(pair) => pair,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SET_IPC_BUFFER: {}", err);
                    return u64::MAX;
                }
            };
            let target_root = match thread_cspace_root_handle(target_idx, Some(target_gen)) {
                Ok(root) => root,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SET_IPC_BUFFER: {}", err);
                    return u64::MAX;
                }
            };
            if let Err(err) = ensure_tcb_target_isolation(caller_root, target_root, &tcb_cap) {
                crate::serial_println!("[SYSCALL] SYS_TCB_SET_IPC_BUFFER: {}", err);
                return u64::MAX;
            }

            // Resolve + rebind under ONE `CAP_SPACE -> THREADS[t]`
            // hold — the install itself is the frame's reclaim pin
            // (the reclaim gate scans THREADS for a binding), so the
            // frame cannot be freed while bound; a refused bind
            // leaves the old binding untouched.
            let outcome = {
                let space = crate::cap::space::CAP_SPACE.lock();
                match scheduler::with_tcb_mut(target_idx, |tcb| {
                    if tcb.generation != target_gen {
                        return Err("target TCB generation moved");
                    }
                    if tcb.blocked_on.is_some() {
                        return Err(
                            "cannot rebind an IPC buffer while the target is IPC-blocked"
                        );
                    }
                    let binding = if frame.rsi == 0 {
                        None
                    } else {
                        // F-LS-6: the frame resolves in the CALLER's
                        // root -- a TCB-WRITE manager installs its own
                        // READ|WRITE|GRANT frame, never an arbitrary
                        // victim-owned one.
                        let (frame_ref, phys) =
                            space.resolve_ipc_buffer_frame(caller_root.id, frame.rsi)?;
                        Some(crate::ipc::buffer::IpcBufferBinding {
                            frame_ref,
                            phys,
                            user_vaddr: frame.rdx,
                        })
                    };
                    // F-IPC1-REV-4 (corr): the ABI's "reserved must be
                    // zero on bind" contract — scrub the frame under
                    // the same bind hold so the recv_* window bytes
                    // are never stale user data at first consult.
                    if let Some(bound) = &binding {
                        crate::ipc::buffer::zero_buffer(bound.phys);
                    }
                    let _ = core::mem::replace(&mut tcb.ipc_buffer, binding);
                    Ok(())
                }) {
                    Some(result) => result,
                    None => Err("target TCB slot is gone"),
                }
            };
            match outcome {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SET_IPC_BUFFER: {}", err);
                    u64::MAX
                }
            }
        }
        SYS_TCB_BIND_NOTIFICATION => {
            // IPC-FASE4 (ADR-IPC-FASE4, decision B). RDI = tcb CPtr,
            // RSI = notification CPtr (Notification+READ|GRANT,
            // resolved in the CALLER's root post-F-LS-6), 0 unbinds.
            let tcb_cap = match lookup_typed_cptr(frame.rdi, CapType::Tcb, CapRights::WRITE) {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_BIND_NOTIFICATION: {}", err);
                    return u64::MAX;
                }
            };
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_BIND_NOTIFICATION: {}", err);
                    return u64::MAX;
                }
            };
            let (target_idx, target_gen) = match bound_tcb_thread_idx(&tcb_cap) {
                Ok(pair) => pair,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_BIND_NOTIFICATION: {}", err);
                    return u64::MAX;
                }
            };
            let target_root = match thread_cspace_root_handle(target_idx, Some(target_gen)) {
                Ok(root) => root,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_BIND_NOTIFICATION: {}", err);
                    return u64::MAX;
                }
            };
            if let Err(err) = ensure_tcb_target_isolation(caller_root, target_root, &tcb_cap) {
                crate::serial_println!("[SYSCALL] SYS_TCB_BIND_NOTIFICATION: {}", err);
                return u64::MAX;
            }

            let outcome = {
                let mut space = crate::cap::space::CAP_SPACE.lock();
                // Transactional install: the TCB gates and the
                // generation are re-checked inside this one
                // CAP_SPACE -> THREADS[target] hold (bind while
                // IPC-blocked refused — the row-87 precedent); the
                // notification cap resolves in the caller's own root
                // (F-LS-6).
                match scheduler::with_tcb_mut(target_idx, |tcb| {
                    if tcb.generation != target_gen {
                        return Err("target TCB generation moved");
                    }
                    if tcb.dying {
                        return Err("cannot bind a notification to a dying thread");
                    }
                    // IPC-FASE4-corr (F-IPC4-REV-4): contract sec.3.6
                    // item 21, ADR B.6 and the model's `run == Ready`
                    // BindNotif gate all refuse a Suspended target --
                    // the bind arm enforces it too.
                    if tcb.state == ThreadState::Suspended {
                        return Err("cannot bind a notification to a suspended thread");
                    }
                    if tcb.blocked_on.is_some() {
                        return Err(
                            "cannot bind a notification while the target is IPC-blocked"
                        );
                    }
                    if frame.rsi == 0 {
                        // Unbind: clear both halves of whatever pairing
                        // the TCB still names (generation-exact on the
                        // object side — a recycled pairing is left).
                        let bound = core::mem::replace(&mut tcb.bound_notification, None);
                        if let Some(handle) = bound {
                            space.unbind_notification_of_tcb(
                                handle.id,
                                target_idx,
                                target_gen,
                            );
                        }
                        return Ok(());
                    }
                    // F-LS-6: caller-root resolution -- the bound
                    // notification must live in (and be grantable
                    // from) the caller's own CSpace.
                    let notif_cap =
                        space.resolve_bound_notification(caller_root.id, frame.rsi)?;
                    // 1:1 both directions: a TCB bound elsewhere
                    // refuses a rebind — unbind first.
                    if tcb.bound_notification.is_some() {
                        return Err("target TCB is already bound to a notification");
                    }
                    space.bind_notification_to_tcb(
                        notif_cap.object_ref,
                        target_idx,
                        target_gen,
                    )?;
                    tcb.bound_notification = Some(notif_cap.object_handle());
                    Ok(())
                }) {
                    Some(result) => result,
                    None => Err("target TCB slot is gone"),
                }
            };
            match outcome {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_BIND_NOTIFICATION: {}", err);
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
<<<<<<< HEAD
            let (target_idx, target_gen) = match bound_tcb_thread_idx(&tcb_cap) {
                Ok(pair) => pair,
=======
            let target_identity = match bound_tcb_identity(&tcb_cap) {
                Ok(identity) => identity,
>>>>>>> origin/solo-integration
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SUSPEND: {}", err);
                    return u64::MAX;
                }
            };
<<<<<<< HEAD
            let target_root = match thread_cspace_root_handle(target_idx, Some(target_gen)) {
=======
            let target_idx = target_identity.index;
            let target_root = match thread_cspace_root_id(target_idx) {
>>>>>>> origin/solo-integration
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

<<<<<<< HEAD
            // w25-sys2-atomicity (F-SYS2-1): suspend commits FIRST
            // (generation-checked, fallible) and the IPC-queue unlink
            // runs only on success -- a stale-generation refusal no
            // longer destroys the waiter's queue position. The unlink
            // itself is generation-pinned: a slot recycled between the
            // capability probe and here names a different incarnation
            // and its queue membership is left alone.
            match scheduler::suspend_thread(target_idx, Some(target_gen)) {
                Ok(()) => {
                    scheduler::remove_thread_from_ipc_queues_if_generation(
                        target_idx, target_gen,
                    );
                    0
                }
=======
            // T3: cancel any in-flight blocking IPC before the thread is
            // suspended. This is safe because no THREADS/CORE_QUEUES lock is
            // held here (lock order: CAP_SPACE -> THREADS).
            crate::cap::space::remove_thread_from_ipc_queues(target_idx);

            match scheduler::suspend_thread_identity(target_idx, target_identity.generation) {
                Ok(()) => 0,
>>>>>>> origin/solo-integration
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
<<<<<<< HEAD
            let (target_idx, target_gen) = match bound_tcb_thread_idx(&tcb_cap) {
                Ok(pair) => pair,
=======
            let target_identity = match bound_tcb_identity(&tcb_cap) {
                Ok(identity) => identity,
>>>>>>> origin/solo-integration
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_RESUME: {}", err);
                    return u64::MAX;
                }
            };
<<<<<<< HEAD
            let target_root = match thread_cspace_root_handle(target_idx, Some(target_gen)) {
=======
            let target_idx = target_identity.index;
            let target_root = match thread_cspace_root_id(target_idx) {
>>>>>>> origin/solo-integration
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

<<<<<<< HEAD
            match scheduler::resume_thread(target_idx, Some(target_gen)) {
=======
            match scheduler::resume_thread_identity(target_idx, target_identity.generation) {
>>>>>>> origin/solo-integration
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
            // R9  = initial RDI for the new user context (0 => legacy zero;
            //       R0.8 §3 delivers DDENV_MAP_VADDR here on driver-domain
            //       spawns — the entry-register channel SYS_THREAD_ARG0
            //       read-back corroborates)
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
<<<<<<< HEAD
            let (target_idx, target_gen) = match bound_tcb_thread_idx(&tcb_cap) {
                Ok(pair) => pair,
=======
            let target_identity = match bound_tcb_identity(&tcb_cap) {
                Ok(identity) => identity,
>>>>>>> origin/solo-integration
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_CONFIGURE: {}", err);
                    return u64::MAX;
                }
            };
<<<<<<< HEAD
            let target_root = match thread_cspace_root_handle(target_idx, Some(target_gen)) {
=======
            let target_idx = target_identity.index;
            let target_root = match thread_cspace_root_id(target_idx) {
>>>>>>> origin/solo-integration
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

<<<<<<< HEAD
            let (vspace_root, vspace_generation) = if frame.r10 == 0 {
                // a-tcb-corr (F-TCB-1-4): the inherited VSpace is read
                // only while the probed incarnation still occupies the
                // slot — a recycled occupant's root is never captured
                // for the bound record's configure.
                match scheduler::with_tcb_mut(target_idx, |tcb| {
                    if tcb.generation == target_gen {
                        Some((tcb.vspace_root, tcb.vspace_generation))
                    } else {
                        None
                    }
                }) {
                    Some(Some((vspace, g))) if vspace != PhysAddr::ZERO => (vspace, g),
                    Some(Some(_)) => {
=======
            let vspace_root = if frame.r10 == 0 {
                match scheduler::with_tcb_mut(target_idx, |tcb| {
                    if tcb.generation != target_identity.generation || tcb.dying {
                        PhysAddr::ZERO
                    } else {
                        tcb.vspace_root
                    }
                }) {
                    Some(vspace) if vspace != PhysAddr::ZERO => vspace,
                    Some(_) => {
>>>>>>> origin/solo-integration
                        crate::serial_println!(
                            "[SYSCALL] SYS_TCB_CONFIGURE: target thread has no VSpace root"
                        );
                        return u64::MAX;
                    }
                    Some(None) | None => {
                        crate::serial_println!(
                            "[SYSCALL] SYS_TCB_CONFIGURE: thread incarnation changed or gone"
                        );
                        return u64::MAX;
                    }
                }
            } else {
                match decode_vspace_root_for_caller(frame.r10, caller_root) {
                    Ok(vspace) => (vspace, 0),
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_TCB_CONFIGURE: {}", err);
                        return u64::MAX;
                    }
                }
            };

            let cspace_root_override = if frame.r8 == 0 {
                None
            } else {
                // F-LS-1: installing a foreign CSpace root as a
                // thread's whole CSpace is delegation -- the same
                // GRANT gate CNODE_COPY/MINT enforce via
                // resolve_source_grantable. A READ-right cap minted
                // for inspection may name the root but may not bind
                // a thread into it.
                match lookup_typed_cptr(frame.r8, CapType::CNode, CapRights::READ) {
                    Ok(cap) if cap.has_right(CapRights::GRANT) => Some(cap),
                    Ok(_) => {
                        crate::serial_println!(
                            "[SYSCALL] SYS_TCB_CONFIGURE: cspace-root override requires a GRANT-right CNode cap"
                        );
                        return u64::MAX;
                    }
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_TCB_CONFIGURE: {}", err);
                        return u64::MAX;
                    }
                }
            };

            // F-MEM-REV-1-2 + F-MEM-REV-1-1: the liveness consult and the
            // auto-provision walk it authorizes run under ONE CAP_SPACE
            // hold — the same hold `destroy_vspace` serializes
            // tombstone+walk under — so a destroy can no longer slip
            // between check and use. Generation-exact on the stored leg
            // (r10==0): a stale binding can never authorize a walk on the
            // re-issued incarnation; the decoded leg (r10!=0) carries no
            // incarnation, so it consults phys-keyed inside the hold.
            // The caller's running root is exempt: spawn door threads
            // legitimately configure against `active_pml4()` — a root
            // still in CR3 is structurally alive (the kernel PML4 is
            // never registry-tracked, and a stale record can never name
            // a live CR3 root).
            let (final_stack_top, provisioned) = {
                let _cap_space = crate::cap::space::CAP_SPACE.lock();

                if vspace_root != crate::mm::vmm::active_pml4()
                    && !crate::mm::vmm::vspace_is_registered_at(
                        vspace_root,
                        vspace_generation,
                    )
                {
                    crate::serial_println!(
                        "[SYSCALL] SYS_TCB_CONFIGURE: vspace root {:#x} is not a live VSpace",
                        vspace_root.as_u64()
                    );
                    return u64::MAX;
                }

                // ── Auto-provision user stack when stack_top == 0 ────────
                let pair = if user_stack_top == 0 {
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
                                return u64::MAX;
                            }
                        }
                    };

                    // Map into the target's VSpace.
                    let mut vmm = PageTableManager::new_for_process(vspace_root);
                    if vmm
                        .map_page(
                            stack_va,
                            stack_phys,
                            PageFlags::PRESENT
                                | PageFlags::WRITABLE
                                | PageFlags::USER
                                | PageFlags::NO_EXECUTE,
                        )
                        .is_err()
                    {
                        crate::serial_println!("[SYSCALL] stack map: page table OOM");
                        if let Err(err) = crate::mm::pmm::PMM.lock().free(stack_phys, 0) {
                            crate::serial_println!(
                                "[SYSCALL] SYS_TCB_CONFIGURE: stack rollback free refused ({:?})",
                                err
                            );
                        }
                        return u64::MAX;
                    }

                    // Zero the page via direct map.
                    // SAFETY: `ptr` names the window/frame mapped or bounded above.
                    unsafe {
                        let ptr = (stack_phys.as_u64() + DIRECT_MAP_OFFSET) as *mut u8;
                        core::ptr::write_bytes(ptr, 0, PAGE_SIZE as usize);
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
                // F-SYS2-2: declare the bind in flight while still under
                // the consult hold — the mark covers the gap between this
                // liveness check and `configure_user_thread`'s THREADS-side
                // commit, which a last-binder `destroy_vspace` honors
                // inside its own CAP_SPACE hold (the 28-rev F-8 window is
                // closed). Refusing to mark is fail-closed: release what
                // the provision armed and refuse the configure.
                if !crate::mm::vmm::mark_vspace_bind_pending(vspace_root) {
                    crate::serial_println!(
                        "[SYSCALL] SYS_TCB_CONFIGURE: vspace bind-pending table full"
                    );
                    drop(_cap_space);
                    if let Some((phys, va)) = pair.1 {
                        release_provisioned_user_stack(
                            vspace_root,
                            vspace_generation,
                            phys,
                            va,
                        );
                    }
                    return u64::MAX;
                }
                pair
            };

            // a-tcb-corr (F-TCB-1-4): the previous binding is read only
            // while the probed incarnation occupies the slot — a
            // recycled occupant's stack is never released under the
            // bound record's teardown.
            let previous_provisioned = scheduler::with_tcb_mut(target_idx, |tcb| {
<<<<<<< HEAD
                if tcb.generation != target_gen {
                    return None;
                }
                tcb.provisioned_user_stack.map(|phys| {
                    (
                        tcb.vspace_root,
                        tcb.vspace_generation,
                        phys,
                        tcb.provisioned_user_stack_va,
                    )
                })
            })
            .unwrap_or(None);

            let configure_result = scheduler::configure_user_thread(
=======
                if tcb.generation != target_identity.generation || tcb.dying {
                    return None;
                }
                tcb.provisioned_user_stack
                    .map(|phys| (tcb.vspace_root, phys, tcb.provisioned_user_stack_va))
            })
            .unwrap_or(None);

            match scheduler::configure_user_thread_identity(
>>>>>>> origin/solo-integration
                target_idx,
                target_identity.generation,
                entry_point,
                final_stack_top,
                vspace_root,
                cspace_root_override,
                frame.r9,
                Some(target_gen),
            );
            // F-SYS2-2: the bind committed or was refused — the mark's
            // cover of the consult-to-commit gap ends here.
            crate::mm::vmm::unmark_vspace_bind_pending(vspace_root);
            match configure_result {
                Ok(()) => {
                    if let Some((old_vspace, old_generation, old_phys, old_va)) =
                        previous_provisioned
                    {
                        let replaced = provisioned
                            .map(|(new_phys, new_va)| new_phys == old_phys && new_va == old_va)
                            .unwrap_or(false);
                        if !replaced {
                            release_provisioned_user_stack(
                                old_vspace,
                                old_generation,
                                old_phys,
                                old_va,
                            );
                        }
                    }

                    // a-tcb-corr (F-TCB-1-4): the record write lands
                    // only on the probed incarnation — a slot recycled
                    // since configure is never stamped.
                    scheduler::with_tcb_mut(target_idx, |tcb| {
<<<<<<< HEAD
                        if tcb.generation != target_gen {
=======
                        if tcb.generation != target_identity.generation || tcb.dying {
>>>>>>> origin/solo-integration
                            return;
                        }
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
                        release_provisioned_user_stack(vspace_root, vspace_generation, phys, va);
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
<<<<<<< HEAD
            let (target_idx, target_gen) = match bound_tcb_thread_idx(&tcb_cap) {
                Ok(pair) => pair,
=======
            let target_identity = match bound_tcb_identity(&tcb_cap) {
                Ok(identity) => identity,
>>>>>>> origin/solo-integration
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_START: {}", err);
                    return u64::MAX;
                }
            };
<<<<<<< HEAD
            let target_root = match thread_cspace_root_handle(target_idx, Some(target_gen)) {
=======
            let target_idx = target_identity.index;
            let target_root = match thread_cspace_root_id(target_idx) {
>>>>>>> origin/solo-integration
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

<<<<<<< HEAD
            match scheduler::start_thread(target_idx, Some(target_gen)) {
=======
            match scheduler::start_thread_identity(target_idx, target_identity.generation) {
>>>>>>> origin/solo-integration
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
            let len = frame.rsi as usize;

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
                // F-E2E-SH-2 (e2e-shell-lifecycle): domain output rides
                // the unmuted path — SYS_PRINT bytes are the wire's own
                // traffic; only kernel-origin prints may be held under
                // a COM1 claim.
                if let Ok(s) = core::str::from_utf8(chunk) {
                    crate::serial::print_domain(s);
                } else {
                    for &b in chunk.iter() {
                        crate::serial::print_domain_byte(b);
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
            // a-fp-corr (F-FP-1-3): decode the width — a bare `as u32`
            // truncation let a ≥2³² r10 alias legal rights bits before
            // from_bits' own mask ran (the sys-corr try_from convention).
            let new_rights = match u32::try_from(frame.r10) {
                Ok(bits) => CapRights::from_bits(bits),
                Err(_) => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_CNODE_MINT: invalid rights bits {}",
                        frame.r10
                    );
                    return u64::MAX;
                }
            };
            let badge = frame.r8;

            let root = match current_cspace_root() {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_MINT: {}", err);
                    return u64::MAX;
                }
            };

            match crate::cap::space::mint_cap_to_cnode_slot(
                &root,
                frame.rdi,
                frame.rsi,
                dest_slot,
                new_rights,
                badge,
            ) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_MINT: {}", err);
                    u64::MAX
                }
            }
        }
        SYS_CNODE_MOVE => {
            // RDI = source cap CPtr -- a full cptr path since F-CL-4:
            // a cap parked in a child CNode is a legal MOVE source
            // (was: flat root CNode slot index only)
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

            // a-class-rrc-corr (R-CLASS-REV-CORR-1-2): a MOVE out of a
            // root's top-level slots shrinks IoPort reachability without
            // a REVOKE — recompute when the moved cap was IoPort-typed.
            // a-class-rrc-rev-corr (R-CLASS-RRC-REV-1-3): the flag is
            // returned by the move itself — observed on the cap actually
            // removed under the same CAP_SPACE hold, so a racing mutation
            // of the source slot cannot desync the sweep decision.
            match crate::cap::space::move_cap_between_slots(
                &root,
                frame.rdi,
                frame.rsi,
                dest_slot,
            ) {
                Ok(moved_ioport) => {
                    if moved_ioport {
                        recompute_ioport_ranges();
                    }
                    0
                }
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_MOVE: {}", err);
                    u64::MAX
                }
            }
        }
        SYS_CNODE_REVOKE => {
            // R-19-3 §3.5/ruling 5: opportunistic drain of retained domains
            // BEFORE this arm takes CAP_SPACE. Never from an IRQ handler.
            // G-19-1 / R-20-1: post-spawn this keeps claim + enqueue only —
            // the reclaim thread runs the body + revalidation.
            crate::cap::space::drain_pending_reclaim_via_thread();
            // RDI = target cap CPtr -- a full cptr path since F-CL-4:
            // a delegated subtree anchored inside a child CNode is
            // revocable (was: flat root CNode slot index only)
            let root = match current_cspace_root() {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_REVOKE: {}", err);
                    return u64::MAX;
                }
            };

            let result = match crate::cap::space::revoke_cap_in_slot(&root, frame.rdi) {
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
            };
            // EXP-REVOKE-CDT (F-EXP-REV-3): a revoked notification may
            // have been an IRQ binding — reap dead registry entries now,
            // the same discipline the BIND/MSI_BIND doors apply. Runs
            // post-revoke (the reap's liveness consults take CAP_SPACE
            // internally via `cap_still_live`); real IOAPIC lines get a
            // mask — a dead-notification line must never deliver again.
            for dead_irq in abi::reap_dead_bound_interrupts() {
                crate::serial_println!(
                    "[SYSCALL] SYS_CNODE_REVOKE: reaping dead binding on IRQ {}",
                    dead_irq
                );
                // F-E2E-SVC-2: the line is shared across bindings — mask
                // only once no live binding remains on it.
                if dead_irq < crate::arch::x86_64::ioapic::MAX_IRQ_LINE
                    && !abi::irq_line_still_bound(dead_irq)
                {
                    let _ = crate::arch::x86_64::ioapic::mask(dead_irq);
                }
            }
            result
        }
        SYS_SIGNAL => {
            // IPC-FASE4 (ADR-IPC-FASE4, decision A): signals are
            // authenticated — the kernel ORs the used capability's own
            // `badge` into the word; RSI is ignored (was: caller bits).
            // A badge-0 cap can never produce a distinguishable word,
            // so the call refuses BEFORE any state moves; the cap
            // stays valid for WAIT/mint/bind.
            let notif_cap =
                match lookup_typed_cptr(frame.rdi, CapType::Notification, CapRights::WRITE) {
                    Ok(cap) => cap,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_SIGNAL: {}", err);
                        return u64::MAX;
                    }
                };
            if notif_cap.badge == 0 {
                crate::serial_println!(
                    "[SYSCALL] SYS_SIGNAL: unbadged notification capability"
                );
                return SYS_ERR_NOTIFICATION_UNBADGED;
            }

            // F-20-7 + B.7: OR + bound-consult + endpoint-splice +
            // wait-queue pop under ONE CAP_SPACE hold — no interleaving
            // can wedge a delivery between the legs.
            let delivered = match crate::cap::space::CAP_SPACE
                .lock()
                .signal_notification_deliver(&notif_cap)
            {
                Some(delivery) => delivery,
                None => {
                    crate::serial_println!("[SYSCALL] SYS_SIGNAL: invalid notification object");
                    return u64::MAX;
                }
            };

            #[cfg(feature = "r01c2-smp-migration")]
<<<<<<< HEAD
            {
                // w25-ipc-signal-gen (F-IPC-1): the note carries the
                // (idx, generation) the delivery armed -- an accept
                // only counts while the slot still holds that
                // incarnation.
                let waiter = match delivered {
                    crate::cap::space::SignalDelivery::QueueWaiter {
                        thread_idx,
                        generation,
                        ..
                    }
                    | crate::cap::space::SignalDelivery::BoundWaiter {
                        thread_idx,
                        generation,
                        ..
                    } => Some((thread_idx, generation)),
                    crate::cap::space::SignalDelivery::Idle => None,
                };
                scheduler::r01c2_note_notification_signal(waiter);
            }

            match delivered {
                crate::cap::space::SignalDelivery::Idle => 0,
                crate::cap::space::SignalDelivery::QueueWaiter {
                    thread_idx,
                    generation,
                    word,
                } => {
                    // w25-ipc-signal-gen (F-IPC-1): the pop captured
                    // (idx, generation) under CAP_SPACE -- the
                    // write+wake revalidates the same incarnation.
                    // A recycled slot drops the delivery in place:
                    // the word was consumed at pop, never
                    // resurrected.
                    let armed = scheduler::with_tcb_mut_if_generation(
                        thread_idx,
                        generation,
                        |tcb| {
                            tcb.notification_bits = word;
                        },
                    );
                    if armed.is_some() {
                        scheduler::unblock_thread_if_generation(thread_idx, generation);
                    }
                    0
                }
                crate::cap::space::SignalDelivery::BoundWaiter {
                    thread_idx,
                    generation,
                    word,
                } => {
                    // B.7: the splice out of the endpoint queue already
                    // ran under the hold (remove_thread cleared
                    // blocked_on + the links); arm the signal-class
                    // wake and disarm the armed deadline — the wait
                    // resolved to a delivery, not an error.
                    // w25-ipc-signal-gen (F-IPC-1): the arm + wake
                    // revalidate (idx, generation) -- a slot
                    // recycled between the consult and this wake is
                    // a different thread and the delivery drops.
                    let armed = scheduler::with_tcb_mut_if_generation(
                        thread_idx,
                        generation,
                        |tcb| {
                            tcb.notification_bits = word;
                            tcb.ipc_notified = true;
                            tcb.ipc_deadline = 0;
                            tcb.ipc_timed_out = false;
                        },
                    );
                    if armed.is_some() {
                        scheduler::unblock_thread_if_generation(thread_idx, generation);
                    }
                    0
=======
            scheduler::r01c2_note_notification_signal(waiter.map(|identity| identity.index));

            if let Some(identity) = waiter {
                let final_word =
                    crate::cap::space::with_notification_mut(notif_cap.object_ref, |notif| {
                        let alive = scheduler::with_tcb_mut(identity.index, |tcb| {
                            tcb.generation == identity.generation && !tcb.dying
                        })
                        .unwrap_or(false);
                        if !alive {
                            return None;
                        }
                        notif.wait(identity.index)
                    })
                    .flatten();

                if let Some(val) = final_word {
                    let stored = scheduler::with_tcb_mut(identity.index, |tcb| {
                        if tcb.generation != identity.generation || tcb.dying {
                            return false;
                        }
                        tcb.notification_bits = val;
                        true
                    })
                    .unwrap_or(false);
                    if stored {
                        scheduler::unblock_thread_exact(identity.index, identity.generation);
                    }
>>>>>>> origin/solo-integration
                }
            }
        }
        SYS_WAIT => {
            // RDI = notification CPtr
            // a-ipc-corr (F-IPC-1-13): SYS_WAIT carries no deadline ABI —
            // `arm_ipc_timeout_from_frame` only runs through the four
            // IPC doors and the drain's state filter covers only
            // BlockedOnSend/BlockedOnReceive, so a non-zero r15 here
            // could never lapse (a forever wait). The libveridian
            // wrapper forces r15 = 0; refuse a hand-rolled arm loudly
            // rather than sleep forever.
            if frame.r15 != 0 {
                crate::serial_println!(
                    "[SYSCALL] SYS_WAIT: r15 deadline unsupported"
                );
                return u64::MAX;
            }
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

            let result =
                match crate::cap::space::with_notification_mut(&notif_cap, |notif| {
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
                    scheduler::block_current(ThreadState::BlockedOnNotification);
                    // F-20-6: the notification was destroyed while we
                    // waited — typed error, never a lost wakeup.
                    if ipc_object_destroyed() {
                        return SYS_ERR_OBJECT_DESTROYED;
                    }
                    if ipc_wait_cancelled() {
                        return SYS_ERR_IPC_CANCELLED;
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
<<<<<<< HEAD
            let (target_idx, target_gen) = match bound_tcb_thread_idx(&tcb_cap) {
                Ok(pair) => pair,
=======
            let target_identity = match bound_tcb_identity(&tcb_cap) {
                Ok(identity) => identity,
>>>>>>> origin/solo-integration
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SET_FAULT_HANDLER: {}", err);
                    return u64::MAX;
                }
            };
<<<<<<< HEAD
            let target_root = match thread_cspace_root_handle(target_idx, Some(target_gen)) {
=======
            let target_idx = target_identity.index;
            let target_root = match thread_cspace_root_id(target_idx) {
>>>>>>> origin/solo-integration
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

<<<<<<< HEAD
            // a-tcb-corr (F-TCB-1-4): the handler write lands only on
            // the probed incarnation — a recycled occupant never
            // receives the bound record's fault endpoint.
            if !matches!(
                scheduler::with_tcb_mut(target_idx, |tcb| {
                    if tcb.generation == target_gen {
                        tcb.set_fault_handler(ep_cap);
                        true
                    } else {
                        false
                    }
                }),
                Some(true)
            ) {
                crate::serial_println!(
                    "[SYSCALL] SYS_TCB_SET_FAULT_HANDLER: thread incarnation changed or gone"
                );
                return u64::MAX;
            }
            0
=======
            let stored = scheduler::with_tcb_mut(target_idx, |tcb| {
                if tcb.generation != target_identity.generation || tcb.dying {
                    return false;
                }
                tcb.set_fault_handler(ep_cap);
                true
            })
            .unwrap_or(false);
            if stored { 0 } else { u64::MAX }
>>>>>>> origin/solo-integration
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
<<<<<<< HEAD
            let (target_idx, target_gen) = match bound_tcb_thread_idx(&tcb_cap) {
                Ok(pair) => pair,
=======
            let target_identity = match bound_tcb_identity(&tcb_cap) {
                Ok(identity) => identity,
>>>>>>> origin/solo-integration
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_FAULT_GET_SNAPSHOT: {}", err);
                    return u64::MAX;
                }
            };
<<<<<<< HEAD
            let target_root = match thread_cspace_root_handle(target_idx, Some(target_gen)) {
=======
            let target_idx = target_identity.index;
            let target_root = match thread_cspace_root_id(target_idx) {
>>>>>>> origin/solo-integration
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

<<<<<<< HEAD
            // a-tcb-corr (F-TCB-1-4): the snapshot is read only while
            // the probed incarnation occupies the slot.
            let snapshot = match scheduler::with_tcb_mut(target_idx, |tcb| {
                if tcb.generation == target_gen {
                    tcb.fault_snapshot
                } else {
                    None
=======
            let snapshot = match scheduler::with_tcb_mut(target_idx, |tcb| {
                if tcb.generation != target_identity.generation || tcb.dying {
                    None
                } else {
                    tcb.fault_snapshot
>>>>>>> origin/solo-integration
                }
            }) {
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
<<<<<<< HEAD
            let (target_idx, target_gen) = match bound_tcb_thread_idx(&tcb_cap) {
                Ok(pair) => pair,
=======
            let target_identity = match bound_tcb_identity(&tcb_cap) {
                Ok(identity) => identity,
>>>>>>> origin/solo-integration
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_FAULT_REPLY: {}", err);
                    return u64::MAX;
                }
            };
<<<<<<< HEAD
            let target_root = match thread_cspace_root_handle(target_idx, Some(target_gen)) {
=======
            let target_idx = target_identity.index;
            let target_root = match thread_cspace_root_id(target_idx) {
>>>>>>> origin/solo-integration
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
                // F-22-15 (22.4d): actions RESTART(0)/RESUME(1) take no
                // extra arguments; anything outside {0,1,2,3} is
                // rejected here at dispatch, not left to the scheduler.
                FAULT_REPLY_RESTART | FAULT_REPLY_RESUME => {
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
                _ => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_TCB_FAULT_REPLY: action {} is not in {{0,1,2,3}}",
                        frame.rsi
                    );
                    return u64::MAX;
                }
            }

<<<<<<< HEAD
            match scheduler::fault_reply_thread(
                target_idx,
                frame.rsi,
                restart_entry,
                fault_patch,
                Some(target_gen),
            ) {
=======
            match scheduler::fault_reply_thread_identity(target_idx, target_identity.generation, frame.rsi, restart_entry, fault_patch) {
>>>>>>> origin/solo-integration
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
                Some(handle) => {
                    // F-MEM-REV-1-4: registration stamps the handle's
                    // birth generation and REFUSES when a tombstone
                    // proves this incarnation died between create and
                    // register (a create→register race where a reaper
                    // already freed the tables) — returning the phys
                    // would hand the caller a VSpace whose tables are
                    // gone.
                    match register_created_vspace(handle.root, caller_root, handle.generation) {
                        Some(_) => handle.root.as_u64(),
                        None => {
                            crate::serial_println!(
                                "[SYSCALL] SYS_VSPACE_CREATE: vspace destroyed before registration"
                            );
                            // F-SYS2-3: the refusal (full registry or a
                            // tombstoned incarnation) stranded every
                            // frame `create_new_vspace` committed —
                            // PML4 plus the telemetry chain's tables.
                            // Reclaim them in destroy order; the root
                            // never escaped the kernel so no record or
                            // tombstone consult applies.
                            let report =
                                crate::mm::vmm::reclaim_unregistered_vspace(handle.root);
                            crate::serial_println!(
                                "[SYSCALL] SYS_VSPACE_CREATE: unregistered VSpace reclaimed ({} table frames)",
                                report.table_frames
                            );
                            u64::MAX
                        }
                    }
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
            if user_vaddr == 0 || user_vaddr > USER_CANONICAL_TOP || user_vaddr >= DIRECT_MAP_OFFSET {
                crate::serial_println!("[SYSCALL] SYS_VSPACE_MAP_FRAME: vaddr outside user range");
                return u64::MAX;
            }
            if (user_vaddr & 0xFFF) != 0 {
                crate::serial_println!("[SYSCALL] SYS_VSPACE_MAP_FRAME: vaddr not page-aligned");
                return u64::MAX;
            }

            let map_flags = frame.r10;
            if (map_flags & !FRAME_MAP_KNOWN_BITS) != 0 {
                crate::serial_println!("[SYSCALL] SYS_VSPACE_MAP_FRAME: unknown map flags");
                return u64::MAX;
            }

            // Build PTE flags from map flags.
            let mut pte_flags = PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE;
            if (map_flags & FRAME_MAP_WRITE) != 0 {
                pte_flags = pte_flags | PageFlags::WRITABLE;
            }
            if (map_flags & FRAME_MAP_EXEC) != 0 {
                // W^X: cannot have write + exec
                if (map_flags & FRAME_MAP_WRITE) != 0 {
                    crate::serial_println!(
                        "[SYSCALL] SYS_VSPACE_MAP_FRAME: W^X policy forbids WRITE+EXEC mappings"
                    );
                    return u64::MAX;
                }
                // Clear NO_EXECUTE to allow execution
                pte_flags = PageFlags::PRESENT | PageFlags::USER;
            }

            let mapped = crate::cap::space::with_frame_mut(&frame_cap, |frame_obj| {
                // F-MEM-REV-1-2 + F-MEM-REV-1-1: the decoded arm's
                // liveness consult runs INSIDE the `with_frame_mut`
                // CAP_SPACE hold — the same serializing hold
                // `destroy_vspace` takes — so the root cannot be
                // tombstoned and its tables freed between consult and
                // the map below. The rsi==0 arm is exempt: it is the
                // caller's own live root (in CR3 right now); a decoded
                // root that IS the running root is likewise
                // structurally live.
                if frame.rsi != 0
                    && target_vspace != crate::mm::vmm::active_pml4()
                    && !crate::mm::vmm::vspace_is_registered(target_vspace)
                {
                    return Err("decoded vspace is not a live VSpace");
                }
                if frame_obj.size_bits() != FRAME_OBJECT_SIZE_BITS_4K
                    && frame_obj.size_bits() != FRAME_OBJECT_SIZE_BITS_2M
                {
                    return Err("unsupported frame object size");
                }
                // G8: a 2 MiB frame maps only at its natural 2 MiB window.
                if frame_obj.size_bits() == FRAME_OBJECT_SIZE_BITS_2M
                    && user_vaddr % (1u64 << FRAME_OBJECT_SIZE_BITS_2M) != 0
                {
                    return Err("huge frame maps only at a 2 MiB-aligned window");
                }
                if frame_obj.owner_cspace_root() != caller_root
                    && !frame_cap.has_right(CapRights::REVOKE)
                {
                    return Err("frame mapping across CSpace roots requires REVOKE share right");
                }

                let frame_phys = frame_obj.phys_base();
                // F-24.8a-4: a frame whose physical base carries low bits
                // below the page boundary can never map safely — its bits
                // would contaminate PTE flags at the write. Declare-time
                // window shape already prevents this; the syscall-level
                // guard makes the invariant local and fail-closed. G8:
                // the bound is the frame's own granularity — a huge frame
                // must be aligned to its full 2 MiB span.
                if frame_phys.as_u64() & ((1u64 << frame_obj.size_bits()) - 1) != 0 {
                    return Err("frame physical base is not aligned to its size");
                }
                let is_ram = crate::cap::space::is_address_in_usable_ram(
                    frame_phys.as_u64(),
                    1u64 << frame_obj.size_bits(),
                );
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

                let mut vmm = PageTableManager::new_for_process(target_vspace);
                if vmm.translate(VirtAddr::new(user_vaddr)).is_some() {
                    return Err("virtual address already mapped");
                }
                // F-20-5: refuse BEFORE committing the PTE when the
                // mapping-record slots are full.
                if !frame_obj.has_mapping_capacity() {
                    return Err("frame mapping record capacity reached");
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

                if frame_obj.size_bits() == FRAME_OBJECT_SIZE_BITS_2M {
                    vmm.map_huge_page(VirtAddr::new(user_vaddr), frame_phys, final_pte_flags)
                        .map_err(|_| "page table allocation failed")?;
                } else {
                    vmm.map_page(VirtAddr::new(user_vaddr), frame_phys, final_pte_flags)
                        .map_err(|_| "page table allocation failed")?;
                }
                if frame_obj
                    .add_mapping(target_vspace, user_vaddr, map_flags, caller_root)
                    .is_err()
                {
                    // Defensive: never leave a committed PTE without its
                    // record (unreachable after the pre-check under this
                    // hold).
                    // F-VS-2: wedged shootdown -- re-drive once and keep
                    // a pending mark (see the FRAME_MAP arm).
                    let unmap_unproven = matches!(
                        vmm.unmap_page(VirtAddr::new(user_vaddr)),
                        Err(crate::mm::vmm::UnmapError::ShootdownFailed(..))
                    ) && crate::mm::vmm::PageTableManager::retry_vspace_shootdown(
                        target_vspace,
                        VirtAddr::new(user_vaddr),
                    )
                    .is_err();
                    if unmap_unproven {
                        frame_obj.mark_mapping_pending(target_vspace, user_vaddr);
                    }
                    return Err("frame mapping record capacity reached");
                }

                Ok(())
            });

            match mapped {
                Some(Ok(())) => {
                    // R0.8 §4 / Phase 24.5c: a delivered (bound) IoMem
                    // cap's successful map is first use — edge the claim's
                    // Ring-3 typestate Bound → Active. A failed map above
                    // never reaches this arm.
                    crate::platform::ownership::note_bound_cap_use(
                        frame_cap.cdt_node,
                        frame_cap.cdt_gen,
                    );
                    0
                }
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
<<<<<<< HEAD
            let (target_idx, target_gen) = match bound_tcb_thread_idx(&tcb_cap) {
                Ok(pair) => pair,
=======
            let target_identity = match bound_tcb_identity(&tcb_cap) {
                Ok(identity) => identity,
>>>>>>> origin/solo-integration
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_IOPORT_ENABLE: {}", err);
                    return u64::MAX;
                }
            };
<<<<<<< HEAD
            let target_root = match thread_cspace_root_handle(target_idx, Some(target_gen)) {
=======
            let target_idx = target_identity.index;
            let target_root = match thread_cspace_root_id(target_idx) {
>>>>>>> origin/solo-integration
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

            let start = (ioport_cap.object_ref & 0xFFFF) as u16;
            let end = ((ioport_cap.object_ref >> 16) & 0xFFFF) as u16;

            // a-class-rrc-corr (R-CLASS-REV-CORR-1-3): an enable mints
            // only from the TARGET's own root grants — the caller's
            // IoPort cap proves authority over the request, but the range
            // written onto the target's TCB must be one the target's
            // root already grants.
            //
            // a-class-rrc-rev-corr (R-CLASS-RRC-REV-1-4) + a-class-rrc-
            // rev-c-corr (R-CLASS-RRC-REV-C-1): ONE fused path serves both
            // the cross-root and the same-root case — CAP_SPACE outer,
            // the target's THREADS slot inner (the ratified CAP_SPACE →
            // THREADS order) — so neither the target's cspace root nor
            // the covering cap can change between the coverage check and
            // the stamp. Generation AND root identity are revalidated
            // in-hold for both cases; a same-root cap revoked between
            // the probe and the stamp is refused by coverage instead of
            // minting a range no live cap grants. A same-root cap held
            // below the root's top level is likewise refused — the
            // derivation is top-level-slot scoped by design (F-CAP-1-7 /
            // R-CLASS-RRC-REV-C-3, documented residual), so the refusal
            // matches what the next sweep would restore anyway.
            let space = crate::cap::space::CAP_SPACE.lock();
            let result = scheduler::with_tcb_mut(target_idx, |tcb| {
<<<<<<< HEAD
                // a-tcb-corr (F-TCB-1-4): the grant lands only on the
                // probed incarnation — a recycled occupant never
                // inherits the bound record's I/O range.
                if tcb.generation != target_gen {
                    return Err("thread incarnation changed since the capability probe");
=======
                if tcb.generation != target_identity.generation || tcb.dying {
                    return Err("stale thread identity");
                }
                let mut found_empty = None;
                for i in 0..4 {
                    let (s, e) = tcb.allowed_io_ranges[i];
                    if s == start && e == end {
                        return Ok(());
                    }
                    if s == 0 && e == 0 && found_empty.is_none() {
                        found_empty = Some(i);
                    }
>>>>>>> origin/solo-integration
                }
                if tcb.cspace_root.as_ref().map(|cap| cap.object_handle())
                    != Some(target_root)
                {
                    return Err("thread cspace root changed since the capability probe");
                }
                if !space
                    .ioport_ranges_for_root(target_root.id)
                    .iter()
                    .flatten()
                    .any(|&(s, e)| s <= start && end <= e)
                {
                    return Err("range not in target's root grants");
                }
                // a-sys-corr (F-SYS-1-5): vacancy is `None`, not the (0,0)
                // sentinel — port 0 is a real ISA port, so a (0,0) grant
                // is a value that records like every other range and
                // survives the switch-time rebuild.
                grant_io_range(tcb, start, end)
            });
            drop(space);

            match result {
                Some(Ok(())) => {
                    // n-U-2 / wave4-r2-corr (W4CR-1): the grant landed
                    // on a live thread — a COM1-intersecting range
                    // claims the UART for its owner. Re-poll post-hold
                    // (CAP_SPACE dropped above, no THREADS slot lock
                    // held — the poll takes each slot in turn) and
                    // BEFORE the TSS bitmap makes any port drivable,
                    // so no byte can reach a COM1 wire unmarked.
                    crate::serial::uart_claim_poll();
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

            // R0.8 §5: the bound IRQ must be a singleton cap — a
            // multi-line range fails closed instead of silently binding
            // the range start.
            let Some(irq) = interrupt_cap.interrupt_singleton_line() else {
                crate::serial_println!(
                    "[SYSCALL] SYS_INTERRUPT_BIND: multi-line Interrupt range rejected"
                );
                return u64::MAX;
            };
            // 24.8b/F-1: the line stays u16 end to end — a singleton
            // outside the IOAPIC's RTE index space fails closed here
            // instead of truncating to u8 and aliasing another line's
            // redirection entry.
            if irq >= crate::arch::x86_64::ioapic::MAX_IRQ_LINE {
                crate::serial_println!(
                    "[SYSCALL] SYS_INTERRUPT_BIND: IRQ line {} exceeds the programmable bound {}",
                    irq,
                    crate::arch::x86_64::ioapic::MAX_IRQ_LINE
                );
                return u64::MAX;
            }
            // F-IRQ-4: line 0 maps to vector `IRQ_BASE + 0` = 32 — the
            // LAPIC timer vector. A bind here would let a userspace
            // door steal the scheduler's own clock arm (and a later
            // mask would silence it). Refuse it: the first bindable
            // line is 1 -> vector 33, matching the `33..=151` window
            // the IrqControl door mints and the IDT arms serve. The
            // `MAX_IRQ_LINE` bound above is already exact — the RTE
            // index space is the tight limit, no line in range aliases
            // any reserved vector.
            if irq == 0 {
                crate::serial_println!(
                    "[SYSCALL] SYS_INTERRUPT_BIND: IRQ 0 aliases the LAPIC timer vector -- refused"
                );
                return u64::MAX;
            }
            let badge = frame.rdx;
            // IPC-FASE4-corr (F-IPC4-REV-3): the door refuses a
            // badge-0 bind with the typed error -- contract sec.3.6 item
            // 22, ADR rule 4 and TRACK-U all claim
            // `SYS_ERR_IRQ_BADGE`; a badge-0 binding could never
            // deliver (the OR latches nothing).
            if badge == 0 {
                crate::serial_println!(
                    "[SYSCALL] SYS_INTERRUPT_BIND: badge 0 cannot deliver -- refused"
                );
                return SYS_ERR_IRQ_BADGE;
            }

            // 24.8b/F-2: a binding Interrupt cap must carry a live CDT
            // edge — an edgeless cap is un-revokable, so binding it
            // would create an entry only notification-death could free
            // (and claim death could never reach). Fail closed instead.
            if interrupt_cap.cdt_node == crate::cap::capability::CDT_NODE_NONE {
                crate::serial_println!(
                    "[SYSCALL] SYS_INTERRUPT_BIND: Interrupt cap carries no CDT edge"
                );
                return u64::MAX;
            }
            // 24.8b/F-2: reclaim zombie slots before testing
            // "already bound" or exhaustion — a binding whose retained
            // Notification cap is dead can never deliver again and must
            // not wedge its line or slot. A-36-2: reaped entries may be
            // MSI bindings (their teardown ran inside the reap) — only
            // real IOAPIC lines get a mask.
            for dead_irq in abi::reap_dead_bound_interrupts() {
                crate::serial_println!(
                    "[SYSCALL] SYS_INTERRUPT_BIND: reaping dead binding on IRQ {}",
                    dead_irq
                );
                // F-E2E-SVC-2: the line is shared across bindings — mask
                // only once no live binding remains on it.
                if dead_irq < crate::arch::x86_64::ioapic::MAX_IRQ_LINE
                    && !abi::irq_line_still_bound(dead_irq)
                {
                    let _ = crate::arch::x86_64::ioapic::mask(dead_irq);
                }
            }

            // m-4 (26.9): recheck + dedupe + insert + program under ONE
            // CAP_SPACE hold. The caps were validated pre-lock, but a
            // cap killed in the reap↔insert window would otherwise
            // produce a zombie binding the already-finished sweep can
            // never reach — kill paths (claim sweep, revoke) hold
            // CAP_SPACE, so this section serializes against all of them.
            // Lock order CAP_SPACE → BOUND_INTERRUPTS matches the sweep.
            // The notification cap is registry-backed, so `cap_usable`
            // is its full liveness; the Interrupt cap is non-registry
            // (the line is packed in `object_ref`), so its liveness is
            // its CDT edge — the same `is_valid_at` check
            // `irq_ack_allowed` applies to ack caps.
            let space = crate::cap::space::CAP_SPACE.lock();
            let interrupt_edge_live = crate::cap::cdt::CDT
                .lock()
                .is_valid_at(interrupt_cap.cdt_node, interrupt_cap.cdt_gen);
            if !space.cap_usable(&notification_cap) || !interrupt_edge_live {
                crate::serial_println!(
                    "[SYSCALL] SYS_INTERRUPT_BIND: cap died between check and insert"
                );
                return u64::MAX;
            }
            // The claim this binding is owned by (None = bound outside a
            // claim — lifecycle is then governed by edge/cap death). Read
            // under the hold: kill/rebind paths take CAP_SPACE, so the
            // just-rechecked edge maps to its current claim, not a stale
            // one.
            let claim = crate::platform::ownership::binding_of(
                interrupt_cap.cdt_node,
                interrupt_cap.cdt_gen,
            );
            // F-IRQ-1: the whole registry hold (dedupe + insert + RTE
            // program + rollback) runs IRQ-atomic — the ISR's
            // `trigger_hardware_interrupt` takes the same leaf lock bare
            // at IF=0, so an IF=1 hold preempted by that IRQ would
            // deadlock the same CPU (the ORPHANED_MSI_ROUTES /
            // IOAPIC_LOCK precedent).
            let mut registry_hold = || -> u64 {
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

                // A-36-2: an MSI-minted binding's irq is a band vector — it
                // can never collide with the `irq < MAX_IRQ_LINE` guard
                // above, so INTx dedupe stays exact.
                let mut bound_ok = false;
                for slot in registry.iter_mut() {
                    if slot.is_none() {
                        *slot = Some(BoundInterrupt {
                            irq,
                            notification: notification_cap.clone(),
                            badge,
                            claim,
                            msi: None,
                            // F-EXPIRQ-REV-2: the bound Interrupt cap IS the
                            // handler/ack authority for this door — record
                            // its edge so the reap evicts the binding if it
                            // dies (no armed zombie).
                            handler: Some(interrupt_cap.clone()),
                        });
                        bound_ok = true;
                        break;
                    }
                }

                if bound_ok {
                    // `irq < MAX_IRQ_LINE` implies `IRQ_BASE + irq` stays
                    // below 152 — the u8 vector cannot overflow.
                    let Ok(vector) =
                        u8::try_from(u16::from(crate::arch::x86_64::pic::IRQ_BASE) + irq)
                    else {
                        crate::serial_println!(
                            "[SYSCALL] SYS_INTERRUPT_BIND: IRQ {} does not fit an IDT vector",
                            irq
                        );
                        for slot in registry.iter_mut() {
                            if slot.as_ref().map_or(false, |bound| bound.irq == irq) {
                                *slot = None;
                                break;
                            }
                        }
                        return u64::MAX;
                    };
                    // 36.5 (A-36-3): an Interrupt cap minted on an authored
                    // line carries the resolved RTE shape in its record —
                    // program the authored trigger/polarity/destination.
                    // A cap with no authored record (declared fixtures,
                    // hand-minted range singletons) keeps the fixed
                    // masked/edge/high/physical-0 shape unchanged.
                    let rte_shape = match interrupt_cap.interrupt_authored() {
                        Some(authored) => crate::arch::x86_64::ioapic::RteShape {
                            dest: authored.dest,
                            level: authored.level,
                            active_low: authored.active_low,
                        },
                        None => crate::arch::x86_64::ioapic::RteShape::fixed(0),
                    };
                    if let Err(err) = crate::arch::x86_64::ioapic::configure_irq_shaped(
                        irq, vector, true, rte_shape,
                    ) {
                        crate::serial_println!(
                            "[SYSCALL] SYS_INTERRUPT_BIND: IOAPIC refused IRQ {}: {}",
                            irq,
                            err
                        );
                        for slot in registry.iter_mut() {
                            if slot.as_ref().map_or(false, |bound| bound.irq == irq) {
                                *slot = None;
                                break;
                            }
                        }
                        return u64::MAX;
                    }

                    match interrupt_cap.interrupt_authored() {
                        Some(authored) => crate::serial_println!(
                            "[SYSCALL] SYS_INTERRUPT_BIND: Bound IRQ {} to Notification {} with badge {:#x} rte=authored(dest={},level={},low={})",
                            irq,
                            notification_cap.object_ref,
                            badge,
                            authored.dest,
                            authored.level as u8,
                            authored.active_low as u8
                        ),
                        None => crate::serial_println!(
                            "[SYSCALL] SYS_INTERRUPT_BIND: Bound IRQ {} to Notification {} with badge {:#x} rte=fixed",
                            irq,
                            notification_cap.object_ref,
                            badge
                        ),
                    }
                    // R0.8 §4 / Phase 24.5c: a delivered (bound) Interrupt
                    // cap's successful bind is first use — edge the claim's
                    // Ring-3 typestate Bound → Active.
                    crate::platform::ownership::note_bound_cap_use(
                        interrupt_cap.cdt_node,
                        interrupt_cap.cdt_gen,
                    );
                    0
                } else {
                    crate::serial_println!(
                        "[SYSCALL] SYS_INTERRUPT_BIND: BOUND_INTERRUPTS registry full"
                    );
                    u64::MAX
                }
            };
            #[cfg(target_os = "none")]
            return crate::arch::x86_64::interrupts::without_interrupts(&mut registry_hold);
            #[cfg(not(target_os = "none"))]
            return registry_hold();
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
            let sender_generation =
                scheduler::with_tcb_mut(sender_idx, |tcb| tcb.generation).unwrap_or(0);

            // IPC-FASE1: buffered caller envelope — body words and cap
            // cptrs come from the bound buffer frame (R8/R12 ignored).
            let sender_ipc_buffer =
                scheduler::with_tcb_mut(sender_idx, |t| t.ipc_buffer).flatten();

            let extra_words = frame.r10 as usize;
            if extra_words > crate::ipc::message::MAX_MSG_WORDS - 1 {
                crate::serial_println!(
                    "[SYSCALL] SYS_CALL: extra_words must be <= {}",
                    crate::ipc::message::MAX_MSG_WORDS - 1
                );
                return u64::MAX;
            }

            let mut msg = MessageRegisters::one_word(frame.rdx, frame.rsi);
            if extra_words > 0 {
                if let Some(binding) = sender_ipc_buffer {
                    let w = crate::ipc::buffer::read_send_words(binding.phys, extra_words);
                    msg.words[1..(1 + extra_words)].copy_from_slice(&w[..extra_words]);
                    msg.info.length = 1 + extra_words;
                } else {
                    if frame.r8 == 0 {
                        crate::serial_println!("[SYSCALL] SYS_CALL: extra words pointer is null");
                        return u64::MAX;
                    }
                    let dst_words = &mut msg.words[1..(1 + extra_words)];
                    // SAFETY: base+len span the region sized or checked directly above.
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
            }

            let extra_caps = frame.r9 as usize;
            if extra_caps > 0 {
                let root = match current_cspace_root() {
                    Ok(cap) => cap,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_CALL: {}", err);
                        return u64::MAX;
                    }
                };
                let resolved = match sender_ipc_buffer {
                    Some(binding) => {
                        resolve_send_caps_buffered(&root, extra_caps, binding.phys)
                    }
                    None => resolve_send_caps(&root, extra_caps, frame.r12),
                };
                match resolved {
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

            // IPC-FASE1 rules 1/2/5: the head receiver's declared
            // window is consulted under the SAME `CAP_SPACE` hold as
            // the pop — a refused client gets SYS_ERR_IPC_NO_RECV_SLOTS
            // and never enters the reply wait.
            let receiver = match crate::cap::space::CAP_SPACE
                .lock()
                .ipc_endpoint_call_pop_checked(endpoint_cap.object_ref, extra_caps)
            {
                Some(crate::cap::space::IpcCallPop::Popped(peer)) => Some(peer),
                Some(crate::cap::space::IpcCallPop::Empty) => None,
                Some(crate::cap::space::IpcCallPop::WindowRefused) => {
                    return SYS_ERR_IPC_NO_RECV_SLOTS;
                }
                None => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_CALL: invalid endpoint object {}",
                        endpoint_cap.object_ref
                    );
                    return u64::MAX;
                }
            };

            if let Some(crate::ipc::endpoint::PoppedPeer {
                idx: rx_idx,
                generation: rx_gen,
            }) = receiver
            {
                // T4c.2: revalidate the popped receiver before setting reply_thread
                // or accessing its saved SyscallFrame.
                let tcb_snapshot = scheduler::with_tcb_mut(rx_idx, |tcb| {
                    (tcb.is_migrating, tcb.generation, tcb.state)
                });
                let revalidated = match tcb_snapshot {
                    Some((_, g, ThreadState::BlockedOnReceive)) if g == rx_gen => true,
                    _ => false,
                };
                if !revalidated {
                    crate::serial_println!(
                        "[SYSCALL] SYS_CALL: receiver slot {} reused before reply setup",
                        rx_idx
                    );
                    return u64::MAX;
                }
                let rx_migrating = match tcb_snapshot {
                    Some((mig, _, _)) => mig,
                    None => false,
                };
                if rx_migrating {
                    crate::cap::space::with_endpoint_mut(&endpoint_cap, |ep| {
                        // A-SCH-1-3: a migrating receiver resumes its
                        // old head position, not the tail.
                        ep.push_recv_front(rx_idx);
                    });
                    if !arm_ipc_timeout_from_frame(frame, syscall_num) { ipc_timed_out(); return SYS_ERR_IPC_TIMEOUT; } scheduler::block_current(ThreadState::BlockedOnSend); if ipc_timed_out() { return SYS_ERR_IPC_TIMEOUT; } if ipc_object_destroyed() { return SYS_ERR_OBJECT_DESTROYED; } if ipc_wait_cancelled() { return SYS_ERR_IPC_CANCELLED; } if ipc_reply_lost() { return SYS_ERR_IPC_REPLY_LOST; }
                    // a-ipc-corr (F-IPC-1-2): symmetric with SYS_SEND's
                    // resume — a deposit failure armed on this producer
                    // surfaces the typed error on ITS frame, never a
                    // fabricated word0 for the server.
                    let resumed_idx = match scheduler::current_thread_idx() {
                        Some(idx) => idx,
                        None => return u64::MAX,
                    };
                    return match scheduler::with_tcb_mut(resumed_idx, |tcb| {
                        tcb.pending_send_error.take()
                    })
                    .flatten()
                    {
                        Some(err) => err,
                        // SAFETY: `frame` is a live syscall-frame reference; volatile orders the field access.
                        None => unsafe { core::ptr::read_volatile(&frame.rax) },
                    };
                }

<<<<<<< HEAD
                // NF-C1-1: the reply link is no longer installed early —
                // it moves inside the combined deposit→commit hold of the
                // arm that actually delivers.
                let rx_frame_addr =
                    scheduler::with_tcb_mut(rx_idx, |tcb| tcb.syscall_frame).unwrap_or(0);
=======
                let rx_frame_addr = scheduler::with_tcb_mut(rx_idx, |tcb| {
                    if tcb.generation != rx_gen
                        || tcb.state != ThreadState::BlockedOnReceive
                        || tcb.dying
                    {
                        return 0;
                    }
                    tcb.set_reply_target(sender_idx, sender_generation);
                    tcb.syscall_frame
                })
                .unwrap_or(0);
>>>>>>> origin/solo-integration

                if rx_frame_addr != 0 {
                    // SAFETY: `rx_frame_addr` names the receiver's recorded syscall frame; exclusive reborrow while the entry hold pins the slot.
                    let rx_frame = unsafe { &mut *(rx_frame_addr as *mut SyscallFrame) };
                    if rx_frame.rax == SYS_RECV {
                        // For SYS_RECV, we must deliver via pending_ipc because SYS_RECV resumption path
                        // expects to pull the message from pending_ipc.
<<<<<<< HEAD
                        // 28.8 (28-rev F-1/F-4): the pending records the
                        // producer class + identity at deposit — SYS_CALL
                        // carries reply capability; the consume arm never
                        // consults this caller's live frame/slot.
                        let (sender_tid, sender_gen) =
                            scheduler::with_tcb_mut(sender_idx, |t| (t.tid, t.generation))
                                .unwrap_or((u64::MAX, 0));
                        // NF-C1-1: recheck → deposit → reply link +
                        // pending_ipc under ONE combined hold
                        // (CAP_SPACE → THREADS[rx]).
                        let mut displaced_reply_debt = None;
                        match crate::cap::space::CAP_SPACE.lock().ipc_deposit_and_commit(
                            rx_idx,
                            rx_gen,
                            ThreadState::BlockedOnReceive,
                            None,
                            |_| Ok((msg.cap_transfer.clone(), msg.info.extra_caps)),
                            |tcb, cap_slots, cap_count| {
                                // fix-w25-ipc-threads (F-IT-2): gated
                                // debt arm -- a busy slot keeps the
                                // newest pairing; the displaced client
                                // resolves post-hold (THREADS pair
                                // locks are illegal inside the commit
                                // hold, so only the index is stashed).
                                displaced_reply_debt =
                                    gate_reply_owed(tcb, sender_idx, sender_gen);
                                // a-ulib-corr (F-ULIB-1-1): a
                                // call-sourced pending must carry the
                                // same delivered provenance the SEND
                                // door stamps — every pending-consume
                                // arm reads `pending.message.badge` as
                                // the SENDER's badge, and a queued
                                // `msg` always carries 0 there.
                                let mut delivered = msg.clone();
                                delivered.badge = endpoint_cap.badge;
                                tcb.set_pending_ipc(PendingIpc {
                                    sender_idx,
                                    is_call: true,
                                    sender_tid,
                                    sender_gen,
                                    message: delivered,
                                    cap_slots,
                                    cap_count,
                                });
                            },
                        ) {
                            Ok(..) => {}
                            Err(crate::cap::space::DepositCommitError::PeerGone(err)) => {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_CALL: receiver {} expired in the commit window: {}",
                                    rx_idx,
                                    err
                                );
                                return u64::MAX;
                            }
                            Err(err) => {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_CALL: capability transfer rejected: {}",
                                    err.message()
                                );
                                crate::cap::space::with_endpoint_mut(&endpoint_cap,
                                    |ep| ep.push_recv_front(rx_idx),
                                );
                                return u64::MAX;
                            }
                        }
                        if let Some(idx) = displaced_reply_debt {
                            resolve_displaced_reply_debt(rx_idx, idx);
                        }
                        scheduler::unblock_thread_if_generation(rx_idx, rx_gen);
                        // PLAN-PHASE10 10.1 (review-by-boot): the arch fastpath
                        // pairs BOTH reply-chain links; the slowpath delivery set
                        // only the receiver's — a slowpath REPLY_RECV's T4c.3
                        // revalidation could never validate this caller.
                        scheduler::with_tcb_mut(sender_idx, |tcb| tcb.reply_thread = Some(rx_idx));
                        // C2-D3 (feature `pi-inheritance`): the caller now
                        // reply-waits on the receiver — publish the donation.
                        #[cfg(feature = "pi-inheritance")]
                        scheduler::pi_note_reply_wait(sender_idx, rx_idx);
                        if !arm_ipc_timeout_from_frame(frame, syscall_num) { ipc_timed_out(); return SYS_ERR_IPC_TIMEOUT; } scheduler::block_current(ThreadState::BlockedOnReceive); if ipc_timed_out() { return SYS_ERR_IPC_TIMEOUT; } if ipc_object_destroyed() { return SYS_ERR_OBJECT_DESTROYED; } if ipc_wait_cancelled() { return SYS_ERR_IPC_CANCELLED; } if ipc_reply_lost() { return SYS_ERR_IPC_REPLY_LOST; }
                        // a-ipc-corr (F-IPC-1-2): the pending_send_error
                        // consume SYS_SEND carries — a deposit failure
                        // armed on this producer surfaces here.
                        let resumed_idx = match scheduler::current_thread_idx() {
                            Some(idx) => idx,
                            None => return u64::MAX,
                        };
                        match scheduler::with_tcb_mut(resumed_idx, |tcb| tcb.pending_send_error.take())
                            .flatten()
                        {
                            Some(err) => err,
                            // SAFETY: `frame` is a live syscall-frame reference; volatile orders the field access.
                            None => unsafe { core::ptr::read_volatile(&frame.rax) },
                        }
                    } else if rx_frame.rax == SYS_REPLY_RECV {
                        // Fastpath direct copy for SYS_REPLY_RECV
                        let (sender_tid, sender_gen) =
                            scheduler::with_tcb_mut(sender_idx, |tcb| {
                                (tcb.tid, tcb.generation)
                            })
                            .unwrap_or((u64::MAX, 0));
                        // NF-C1-1 + T5: the peer-frame write IS this arm's
                        // commit — recheck, deposit, reply link, frame
                        // writes and the user copy all run inside ONE
                        // combined hold (CAP_SPACE → THREADS[rx]).
                        //
                        // Scrutinee-bound via `let`: the match arms below
                        // call `block_current`, and a scrutinee temporary
                        // lives until the match ends — binding the Result
                        // first drops the CAP_SPACE guard before any arm
                        // runs, so a descheduled caller never holds it.
                        let mut displaced_reply_debt = None;
                        let reply_commit = crate::cap::space::CAP_SPACE
                            .lock()
                            .ipc_deposit_and_commit(
                                rx_idx,
                                rx_gen,
                                ThreadState::BlockedOnReceive,
                                None,
                                |tcb| {
                                    if tcb.syscall_frame != rx_frame_addr
                                        || tcb.syscall_frame == 0
                                    {
                                        return Err(
                                            "receiver frame moved before IPC commit"
=======
                        let (cap_slots, cap_count) =
                            match try_deposit_received_caps(sender_idx, rx_idx, &msg) {
                                Ok(result) => result,
                                Err(err) => {
                                    crate::serial_println!(
                                        "[SYSCALL] SYS_CALL: capability transfer rejected: {}",
                                        err
                                    );
                                    scheduler::with_tcb_mut(rx_idx, |tcb| tcb.clear_reply_target());
                                    crate::cap::space::with_endpoint_mut(
                                        endpoint_cap.object_ref,
                                        |ep| ep.push_recv(rx_idx),
                                    );
                                    return u64::MAX;
                                }
                            };
                        let stored = scheduler::with_tcb_mut(rx_idx, |tcb| {
                            if tcb.generation != rx_gen
                                || tcb.state != ThreadState::BlockedOnReceive
                                || tcb.dying
                            {
                                return false;
                            }
                            tcb.set_pending_ipc(PendingIpc {
                                sender_idx,
                                sender_generation,
                                message: msg.clone(),
                                cap_slots,
                                cap_count,
                            });
                            true
                        })
                        .unwrap_or(false);
                        if !stored {
                            return u64::MAX;
                        }
                        scheduler::unblock_thread_exact(rx_idx, rx_gen);
                        arm_ipc_timeout_from_frame(frame); scheduler::block_current(ThreadState::BlockedOnReceive); if ipc_timed_out() { return SYS_ERR_IPC_TIMEOUT; }
                        unsafe { core::ptr::read_volatile(&frame.rax) }
                    } else if rx_frame.rax == SYS_REPLY_RECV {
                        // Fastpath direct copy for SYS_REPLY_RECV
                        let sender_tid =
                            scheduler::with_tcb_mut(sender_idx, |tcb| tcb.tid).unwrap_or(0);
                        let (cap_slots, cap_count) =
                            match try_deposit_received_caps(sender_idx, rx_idx, &msg) {
                                Ok(result) => result,
                                Err(err) => {
                                    crate::serial_println!(
                                        "[SYSCALL] SYS_CALL: capability transfer rejected: {}",
                                        err
                                    );
                                    scheduler::with_tcb_mut(rx_idx, |tcb| tcb.clear_reply_target());
                                    let _ = crate::cap::space::with_endpoint_mut(
                                        endpoint_cap.object_ref,
                                        |ep| ep.push_recv(rx_idx),
                                    );
                                    return u64::MAX;
                                }
                            };

                        // T5: all peer SyscallFrame writes and the user copy must run
                        // while we hold the peer's THREADS lock.
                        let frame_result = scheduler::with_tcb_mut(rx_idx, |tcb| {
                            if tcb.generation != rx_gen {
                                return None;
                            }
                            if tcb.syscall_frame != rx_frame_addr || tcb.syscall_frame == 0 {
                                tcb.clear_reply_target();
                                return Some(false);
                            }
                            let rx_frame =
                                unsafe { &mut *(tcb.syscall_frame as *mut SyscallFrame) };
                            if rx_frame.rax != SYS_REPLY_RECV {
                                tcb.clear_reply_target();
                                return Some(false);
                            }
                            let rx_vspace = tcb.vspace_root;
                            let rx_out_ptr = rx_frame.r14;
                            if rx_out_ptr != 0 {
                                if rx_vspace != PhysAddr::ZERO {
                                    if let Err(err) = write_recv_output_to_vspace(
                                        rx_vspace,
                                        rx_out_ptr,
                                        sender_tid,
                                        &msg,
                                        &cap_slots,
                                        cap_count,
                                    ) {
                                        crate::serial_println!(
                                            "[SYSCALL] SYS_CALL copy_to_user failed: {}",
                                            err
>>>>>>> origin/solo-integration
                                        );
                                    }
                                    // SAFETY: `syscall_frame` re-verified in-hold just above; reborrow of the receiver's own frame.
                                    let f = unsafe {
                                        &*(tcb.syscall_frame as *const SyscallFrame)
                                    };
                                    if f.rax != SYS_REPLY_RECV {
                                        return Err(
                                            "receiver frame is not a reply-recv wait"
                                        );
                                    }
                                    Ok((
                                        msg.cap_transfer.clone(),
                                        msg.info.extra_caps,
                                    ))
                                },
                                |tcb, cap_slots, cap_count| {
                                    // fix-w25-ipc-threads (F-IT-2):
                                    // gated debt arm -- displaced
                                    // client resolves post-hold.
                                    displaced_reply_debt =
                                        gate_reply_owed(tcb, sender_idx, sender_gen);
                                    // SAFETY: `syscall_frame` names the receiver's own frame; exclusive reborrow for the reply write under the commit hold.
                                    let rx_frame = unsafe {
                                        &mut *(tcb.syscall_frame as *mut SyscallFrame)
                                    };
                                    let rx_vspace = tcb.vspace_root;
                                    let rx_vspace_gen = tcb.vspace_generation;
                                    // IPC-FASE1: a buffered receiver's
                                    // output lands in its bound buffer
                                    // via phys — infallible, R14 ignored.
                                    let rx_buffer = tcb.ipc_buffer.map(|b| b.phys);
                                    let rx_out_ptr = rx_frame.r14;
                                    let mut copyout_failed = false;
                                    // a-ulib-corr (F-ULIB-1-1): the
                                    // delivered message's badge
                                    // field must carry the sender's
                                    // minted badge — the same
                                    // provenance the rdi channel
                                    // below reports; `msg` (the
                                    // caller's one_word decode)
                                    // always carries 0.
                                    let mut delivered = msg.clone();
                                    delivered.badge = endpoint_cap.badge;
                                    if rx_buffer.is_some() || rx_out_ptr != 0 {
                                        if rx_buffer.is_some() || rx_vspace != PhysAddr::ZERO {
                                            if let Err(err) = write_recv_output_to_vspace_buffered_or(
                                                rx_buffer,
                                                rx_vspace,
                                                rx_vspace_gen,
                                                rx_out_ptr,
                                                sender_tid,
                                                &delivered,
                                                &cap_slots,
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
                                        ipc_copyout_mitigate(
                                            rx_frame,
                                            &delivered,
                                            cap_count,
                                            &cap_slots,
                                        );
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
                                        // F-22-2 (22.4e): R13 was the
                                        // receive-window input — now
                                        // reserved; pass 0, do not echo
                                        // the caller's stale register.
                                        rx_frame.r13 = 0;
                                        // a-sys-corr (F-SYS-1-2): R14
                                        // the same — pass 0, never the
                                        // caller's out-ptr VA (the
                                        // fastpath writes rax/rsi/rdi/
                                        // rdx only, so slowpath agrees).
                                        rx_frame.r14 = 0;
                                    }
                                },
                            );
                        match reply_commit {
                            Ok(..) => {
                                // fix-w25-ipc-threads (F-IT-2): a
                                // displaced debt resolves post-hold.
                                if let Some(idx) = displaced_reply_debt {
                                    resolve_displaced_reply_debt(rx_idx, idx);
                                }
                                scheduler::unblock_thread_if_generation(rx_idx, rx_gen);
                                // PLAN-PHASE10 10.1 (review-by-boot): pair the
                                // caller-side reply link (fastpath parity).
                                scheduler::with_tcb_mut(sender_idx, |tcb| tcb.reply_thread = Some(rx_idx));
                                // C2-D3 (feature `pi-inheritance`): the caller
                                // now reply-waits on the receiver — publish
                                // the donation.
                                #[cfg(feature = "pi-inheritance")]
                                scheduler::pi_note_reply_wait(sender_idx, rx_idx);
                                if !arm_ipc_timeout_from_frame(frame, syscall_num) { ipc_timed_out(); return SYS_ERR_IPC_TIMEOUT; } scheduler::block_current(ThreadState::BlockedOnReceive); if ipc_timed_out() { return SYS_ERR_IPC_TIMEOUT; } if ipc_object_destroyed() { return SYS_ERR_OBJECT_DESTROYED; } if ipc_wait_cancelled() { return SYS_ERR_IPC_CANCELLED; } if ipc_reply_lost() { return SYS_ERR_IPC_REPLY_LOST; }
                                // a-ipc-corr (F-IPC-1-2): the
                                // pending_send_error consume SYS_SEND
                                // carries — a deposit failure armed on
                                // this producer surfaces here.
                                let resumed_idx = match scheduler::current_thread_idx() {
                                    Some(idx) => idx,
                                    None => return u64::MAX,
                                };
                                match scheduler::with_tcb_mut(resumed_idx, |tcb| tcb.pending_send_error.take())
                                    .flatten()
                                {
                                    Some(err) => err,
                                    // SAFETY: `frame` is a live syscall-frame reference; volatile orders the field access.
                                    None => unsafe { core::ptr::read_volatile(&frame.rax) },
                                }
                            }
<<<<<<< HEAD
                            Err(crate::cap::space::DepositCommitError::Rejected(err)) => {
=======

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

                            // Publish Ready under the same TCB lock as the
                            // reply write: a deadline that fires afterwards
                            // observes the committed reply and cannot also
                            // report a timeout.
                            tcb.state = ThreadState::Ready;
                            tcb.ipc_deadline = 0;
                            tcb.ipc_timed_out = false;
                            tcb.deferred_wake = false;
                            Some(true)
                        });

                        match frame_result {
                            Some(Some(true)) => {
                                scheduler::unblock_thread_exact(rx_idx, rx_gen);
                                arm_ipc_timeout_from_frame(frame); scheduler::block_current(ThreadState::BlockedOnReceive); if ipc_timed_out() { return SYS_ERR_IPC_TIMEOUT; }
                                unsafe { core::ptr::read_volatile(&frame.rax) }
                            }
                            Some(Some(false)) => {
>>>>>>> origin/solo-integration
                                crate::serial_println!(
                                    "[SYSCALL] SYS_CALL: receiver frame stale before write, requeueing: {}",
                                    err
                                );
                                if crate::cap::space::with_endpoint_mut(&endpoint_cap,
                                    |ep| ep.push_recv_front(rx_idx),
                                )
                                .is_none()
                                {
                                    crate::serial_println!(
                                        "[SYSCALL] SYS_CALL: failed to requeue receiver"
                                    );
                                    return u64::MAX;
                                }
                                scheduler::with_tcb_mut(sender_idx, |tcb| {
                                    tcb.ipc_message = msg.clone();
                                    tcb.ipc_badge = endpoint_cap.badge;
                                    tcb.state = ThreadState::BlockedOnSend;
                                });
                                if crate::cap::space::with_endpoint_mut(&endpoint_cap,
                                    |ep| ep.push_send(sender_idx),
                                )
                                .is_none()
                                {
                                    crate::serial_println!(
                                        "[SYSCALL] SYS_CALL: failed to requeue sender"
                                    );
                                    return u64::MAX;
                                }
                                if !arm_ipc_timeout_from_frame(frame, syscall_num) { ipc_timed_out(); return SYS_ERR_IPC_TIMEOUT; } scheduler::block_current(ThreadState::BlockedOnSend); if ipc_timed_out() { return SYS_ERR_IPC_TIMEOUT; } if ipc_object_destroyed() { return SYS_ERR_OBJECT_DESTROYED; } if ipc_wait_cancelled() { return SYS_ERR_IPC_CANCELLED; } if ipc_reply_lost() { return SYS_ERR_IPC_REPLY_LOST; }
                                // a-ipc-corr (F-IPC-1-2): the
                                // pending_send_error consume SYS_SEND
                                // carries — a deposit failure armed on
                                // this producer surfaces here.
                                let resumed_idx = match scheduler::current_thread_idx() {
                                    Some(idx) => idx,
                                    None => return u64::MAX,
                                };
                                match scheduler::with_tcb_mut(resumed_idx, |tcb| tcb.pending_send_error.take())
                                    .flatten()
                                {
                                    Some(err) => err,
                                    // SAFETY: `frame` is a live syscall-frame reference; volatile orders the field access.
                                    None => unsafe { core::ptr::read_volatile(&frame.rax) },
                                }
                            }
                            Err(crate::cap::space::DepositCommitError::Deposit(err)) => {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_CALL: capability transfer rejected: {}",
                                    err
                                );
                                let _ = crate::cap::space::with_endpoint_mut(&endpoint_cap,
                                    |ep| ep.push_recv_front(rx_idx),
                                );
                                return u64::MAX;
                            }
                            Err(crate::cap::space::DepositCommitError::WindowRefused(err)) => {
                                // IPC-FASE1: the receiver's declared
                                // window refused between the checked
                                // pop and the commit — restore the
                                // queued receiver; the client gets
                                // NO_RECV_SLOTS without entering the
                                // reply wait.
                                crate::serial_println!(
                                    "[SYSCALL] SYS_CALL: receiver window refused at commit: {}",
                                    err
                                );
                                let _ = crate::cap::space::with_endpoint_mut(&endpoint_cap,
                                    |ep| ep.push_recv_front(rx_idx),
                                );
                                return SYS_ERR_IPC_NO_RECV_SLOTS;
                            }
                            Err(crate::cap::space::DepositCommitError::PeerGone(err)) => {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_CALL: receiver slot {} reused before frame write: {}",
                                    rx_idx,
                                    err
                                );
                                scheduler::with_tcb_mut(sender_idx, |tcb| {
                                    tcb.ipc_message = msg.clone();
                                    tcb.ipc_badge = endpoint_cap.badge;
                                    tcb.state = ThreadState::BlockedOnSend;
                                });
                                if crate::cap::space::with_endpoint_mut(&endpoint_cap,
                                    |ep| ep.push_send(sender_idx),
                                )
                                .is_none()
                                {
                                    crate::serial_println!(
                                        "[SYSCALL] SYS_CALL: failed to requeue sender"
                                    );
                                    return u64::MAX;
                                }
                                if !arm_ipc_timeout_from_frame(frame, syscall_num) { ipc_timed_out(); return SYS_ERR_IPC_TIMEOUT; } scheduler::block_current(ThreadState::BlockedOnSend); if ipc_timed_out() { return SYS_ERR_IPC_TIMEOUT; } if ipc_object_destroyed() { return SYS_ERR_OBJECT_DESTROYED; } if ipc_wait_cancelled() { return SYS_ERR_IPC_CANCELLED; } if ipc_reply_lost() { return SYS_ERR_IPC_REPLY_LOST; }
                                // a-ipc-corr (F-IPC-1-2): the
                                // pending_send_error consume SYS_SEND
                                // carries — a deposit failure armed on
                                // this producer surfaces here.
                                let resumed_idx = match scheduler::current_thread_idx() {
                                    Some(idx) => idx,
                                    None => return u64::MAX,
                                };
                                match scheduler::with_tcb_mut(resumed_idx, |tcb| tcb.pending_send_error.take())
                                    .flatten()
                                {
                                    Some(err) => err,
                                    // SAFETY: `frame` is a live syscall-frame reference; volatile orders the field access.
                                    None => unsafe { core::ptr::read_volatile(&frame.rax) },
                                }
                            }
                        }
                    } else {
                        crate::serial_println!(
                            "[SYSCALL] SYS_CALL: stale receiver frame rx={} rax={:#x} rip={:#x} rsp={:#x}",
                            rx_idx,
                            rx_frame.rax,
                            rx_frame.user_rip,
                            rx_frame.user_rsp
                        );
                        // T4d: requeue the popped receiver before requeuing the sender.
                        scheduler::with_tcb_mut(rx_idx, |tcb| {
<<<<<<< HEAD
                            tcb.reply_thread = None;
                            tcb.reply_owed = None;
=======
                            tcb.clear_reply_target();
>>>>>>> origin/solo-integration
                        });
                        let _ =
                            crate::cap::space::with_endpoint_mut(&endpoint_cap, |ep| {
                                ep.push_recv_front(rx_idx)
                            });
                        scheduler::with_tcb_mut(sender_idx, |tcb| {
                            tcb.ipc_message = msg.clone();
                            tcb.ipc_badge = endpoint_cap.badge;
                            tcb.state = ThreadState::BlockedOnSend;
                        });
                        if crate::cap::space::with_endpoint_mut(&endpoint_cap, |ep| {
                            ep.push_send(sender_idx);
                        })
                        .is_none()
                        {
                            crate::serial_println!("[SYSCALL] SYS_CALL: failed to requeue sender");
                            return u64::MAX;
                        }
                        if !arm_ipc_timeout_from_frame(frame, syscall_num) { ipc_timed_out(); return SYS_ERR_IPC_TIMEOUT; } scheduler::block_current(ThreadState::BlockedOnSend); if ipc_timed_out() { return SYS_ERR_IPC_TIMEOUT; } if ipc_object_destroyed() { return SYS_ERR_OBJECT_DESTROYED; } if ipc_wait_cancelled() { return SYS_ERR_IPC_CANCELLED; } if ipc_reply_lost() { return SYS_ERR_IPC_REPLY_LOST; }
                        // a-ipc-corr (F-IPC-1-2): the pending_send_error
                        // consume SYS_SEND carries — a deposit failure
                        // armed on this producer surfaces here.
                        let resumed_idx = match scheduler::current_thread_idx() {
                            Some(idx) => idx,
                            None => return u64::MAX,
                        };
                        match scheduler::with_tcb_mut(resumed_idx, |tcb| tcb.pending_send_error.take())
                            .flatten()
                        {
                            Some(err) => err,
                            // SAFETY: `frame` is a live syscall-frame reference; volatile orders the field access.
                            None => unsafe { core::ptr::read_volatile(&frame.rax) },
                        }
                    }
                } else {
                    crate::serial_println!(
                        "[SYSCALL] SYS_CALL: receiver {} has no saved syscall frame",
                        rx_idx
                    );
                    // T4d: requeue the popped receiver before requeuing the sender.
                    scheduler::with_tcb_mut(rx_idx, |tcb| {
<<<<<<< HEAD
                        tcb.reply_thread = None;
                        tcb.reply_owed = None;
=======
                        tcb.clear_reply_target();
>>>>>>> origin/solo-integration
                    });
                    let _ = crate::cap::space::with_endpoint_mut(&endpoint_cap, |ep| {
                        ep.push_recv_front(rx_idx)
                    });
                    scheduler::with_tcb_mut(sender_idx, |tcb| {
                        tcb.ipc_message = msg.clone();
                        tcb.ipc_badge = endpoint_cap.badge;
                        tcb.state = ThreadState::BlockedOnSend;
                    });
                    if crate::cap::space::with_endpoint_mut(&endpoint_cap, |ep| {
                        ep.push_send(sender_idx);
                    })
                    .is_none()
                    {
                        crate::serial_println!("[SYSCALL] SYS_CALL: failed to requeue sender");
                        return u64::MAX;
                    }
                    if !arm_ipc_timeout_from_frame(frame, syscall_num) { ipc_timed_out(); return SYS_ERR_IPC_TIMEOUT; } scheduler::block_current(ThreadState::BlockedOnSend); if ipc_timed_out() { return SYS_ERR_IPC_TIMEOUT; } if ipc_object_destroyed() { return SYS_ERR_OBJECT_DESTROYED; } if ipc_wait_cancelled() { return SYS_ERR_IPC_CANCELLED; } if ipc_reply_lost() { return SYS_ERR_IPC_REPLY_LOST; }
                    // a-ipc-corr (F-IPC-1-2): the pending_send_error
                    // consume SYS_SEND carries — a deposit failure armed
                    // on this producer surfaces here.
                    let resumed_idx = match scheduler::current_thread_idx() {
                        Some(idx) => idx,
                        None => return u64::MAX,
                    };
                    match scheduler::with_tcb_mut(resumed_idx, |tcb| tcb.pending_send_error.take())
                        .flatten()
                    {
                        Some(err) => err,
                        // SAFETY: `frame` is a live syscall-frame reference; volatile orders the field access.
                        None => unsafe { core::ptr::read_volatile(&frame.rax) },
                    }
                }
            } else {
                let result = crate::cap::space::with_endpoint_mut(&endpoint_cap, |ep| {
                    ep.send(sender_idx, msg, endpoint_cap.badge)
                });
                match result {
                    Some(SendResult::Blocked) => {
                        if !arm_ipc_timeout_from_frame(frame, syscall_num) { ipc_timed_out(); return SYS_ERR_IPC_TIMEOUT; } scheduler::block_current(ThreadState::BlockedOnSend); if ipc_timed_out() { return SYS_ERR_IPC_TIMEOUT; } if ipc_object_destroyed() { return SYS_ERR_OBJECT_DESTROYED; } if ipc_wait_cancelled() { return SYS_ERR_IPC_CANCELLED; } if ipc_reply_lost() { return SYS_ERR_IPC_REPLY_LOST; }
                        // a-ipc-corr (F-IPC-1-2): the pending_send_error
                        // consume SYS_SEND carries — a deposit failure
                        // armed on this producer surfaces here.
                        let resumed_idx = match scheduler::current_thread_idx() {
                            Some(idx) => idx,
                            None => return u64::MAX,
                        };
                        match scheduler::with_tcb_mut(resumed_idx, |tcb| tcb.pending_send_error.take())
                            .flatten()
                        {
                            Some(err) => err,
                            // SAFETY: `frame` is a live syscall-frame reference; volatile orders the field access.
                            None => unsafe { core::ptr::read_volatile(&frame.rax) },
                        }
                    }
                    _ => {
                        crate::serial_println!("[SYSCALL] SYS_CALL: send failed");
                        u64::MAX
                    }
                }
            }
        }
        SYS_REPLY_RECV => {
            // IPC-FASE3 (ADR-IPC-FASE3): RDI = endpoint CPtr; the reply
            // envelope is the SYS_SEND envelope verbatim — RSI = word0,
            // RDX = label, R10 = extra words (<=7), R8 = unbuffered
            // extra-words pointer, R9 = extra caps (<=3), R12 =
            // unbuffered cap cptrs pointer.
            let endpoint_cap =
                match lookup_typed_cptr(frame.rdi, CapType::Endpoint, CapRights::READ) {
                    Ok(cap) => cap,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_REPLY_RECV: {}", err);
                        return u64::MAX;
                    }
                };

            // IPC-FASE3 (ADR-IPC-FASE3): R8 is no longer reserved — it
            // is the reply leg's unbuffered extra-words pointer (the
            // F-22-2 receive-window input it once carried was deleted
            // in Fase 1).

            let server_idx = match scheduler::current_thread_idx() {
                Some(idx) => idx,
                None => {
                    crate::serial_println!("[SYSCALL] SYS_REPLY_RECV: no current thread");
                    return u64::MAX;
                }
            };

            // IPC-FASE1: the server's bound buffer — reply cap cptrs
            // come from it (R12 ignored), and every receive-leg output
            // lands in it (R14 ignored).
            let server_ipc_buffer =
                scheduler::with_tcb_mut(server_idx, |t| t.ipc_buffer).flatten();
            let server_ipc_buffer_phys = server_ipc_buffer.map(|b| b.phys);

            // IPC-FASE3 (ADR-IPC-FASE3): the reply carries the SYS_SEND
            // envelope verbatim — RSI=word0, RDX=label, R10 extra words
            // (<=7), R8 unbuffered extra-words ptr, R9 caps (<=3), R12
            // unbuffered cptrs (a bound server reads send_words /
            // send_cptrs of its IPC buffer). R13/R14/R15 stay reserved
            // for the receive leg (out-ptr, deadline).
            let msg = match reply_envelope_msg(frame, server_ipc_buffer, "SYS_REPLY_RECV") {
                Ok(msg) => msg,
                Err(word) => return word,
            };

            // IPC-FASE3 (ADR-IPC-FASE3): the shared reply leg — the
            // same code SYS_REPLY runs, minus this door's receive leg.
            let reply_tx = match reply_leg(server_idx, &msg, "SYS_REPLY_RECV") {
                ReplyLeg::Idle => None,
                ReplyLeg::Delivered(tx_idx, tx_gen) => Some((tx_idx, tx_gen)),
                ReplyLeg::Refuse(word) => return word,
            };

<<<<<<< HEAD
            if let Some((tx_idx, tx_gen)) = reply_tx {
                // IPC-FASE1 rule 3: a buffered server's next-client
                // pop refuses each queued sender its window cannot
                // hold — dequeued + NO_RECV_SLOTS, woken below.
                let mut refused_senders: heapless::Vec<
                    usize,
                    { crate::sched::scheduler::MAX_THREADS },
                > = heapless::Vec::new();
                let next_client = {
                    let mut space = crate::cap::space::CAP_SPACE.lock();
                    match space.ipc_endpoint_pop_send_window_checked(
                        endpoint_cap.object_ref,
                        server_idx,
                        &mut refused_senders,
                    ) {
                        Some(peer) => peer,
                        None => {
=======
            // For now, let's just ignore extra_words for SYS_REPLY_RECV, or maybe let it copy if we pass a pointer?
            // Actually, we can use `R10` for extra_words, `R9` for extra_caps, `R12` for `cap_transfer`, BUT we don't have a register for the extra words pointer `r8` because `r8` is used for the receive window!
            // Let's just NOT support extra_words for SYS_REPLY_RECV for now. Or, we can use R11? No, R11 is destroyed by syscall.
            // What if we don't need extra_words for SYS_REPLY_RECV? The reply is usually just OP_LOOKUP response (status OK, plus capability). Capability uses `R9` and `R12`.
            // So we don't need extra words for the reply! `word0` and `label` are enough.

            let extra_caps = frame.r9 as usize;
            if extra_caps > 0 {
                let root = match current_cspace_root() {
                    Ok(cap) => cap,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_REPLY_RECV: {}", err);
                        return u64::MAX;
                    }
                };
                match resolve_send_caps(root.object_ref, extra_caps, frame.r12) {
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

            let server_generation =
                scheduler::with_tcb_mut(server_idx, |tcb| tcb.generation).unwrap_or(0);
            let server_identity = TcbIdentity::new(server_idx, server_generation);
            let reply_target =
                scheduler::with_tcb_mut(server_idx, |tcb| tcb.take_reply_target_any()).flatten();

            if let Some(reply_target) = reply_target {
                let tx_idx = reply_target.index;
                // T4c.3: revalidate the reply target before any deposit or
                // frame access. The client must still name this server and
                // still be the same generation that was recorded.
                let (tx_migrating, tx_gen, tx_ok) = match scheduler::with_tcb_mut(tx_idx, |tcb| {
                    if tcb.generation == reply_target.generation
                        && !tcb.dying
                        && tcb.state == ThreadState::BlockedOnReceive
                        && tcb.reply_target_is(server_identity)
                    {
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
                    scheduler::with_tcb_mut(server_idx, |tcb| {
                        tcb.set_reply_target(reply_target.index, reply_target.generation);
                    });
                    return u64::MAX;
                }
                if tx_migrating {
                    scheduler::with_tcb_mut(server_idx, |tcb| {
                        tcb.set_reply_target(reply_target.index, reply_target.generation);
                    });
                    arm_ipc_timeout_from_frame(frame); scheduler::block_current(ThreadState::BlockedOnReceive); if ipc_timed_out() { return SYS_ERR_IPC_TIMEOUT; }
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

                if tx_frame_addr != 0 {
                    let tx_frame_addr =
                        scheduler::with_tcb_mut(tx_idx, |tcb| tcb.syscall_frame).unwrap_or(0);
                    if tx_frame_addr != 0 {
                        let (cap_slots, cap_count) =
                            match try_deposit_received_caps(current_idx.unwrap(), tx_idx, &msg) {
                                Ok(result) => result,
                                Err(err) => {
                                    crate::serial_println!(
                                        "[SYSCALL] SYS_REPLY_RECV: capability transfer rejected: {}",
                                        err
                                    );
                                    scheduler::with_tcb_mut(server_idx, |tcb| {
                                        tcb.set_reply_target(reply_target.index, reply_target.generation)
                                    });
                                    return u64::MAX;
                                }
                            };

                        // T5: the peer SyscallFrame writes and user copy must run while
                        // we hold the peer's THREADS lock. `try_deposit` is already done;
                        // re-verify the slot before touching the frame.
                        let frame_result = scheduler::with_tcb_mut(tx_idx, |tcb| {
                            if tcb.generation != tx_gen
                                || tcb.state != ThreadState::BlockedOnReceive
                                || tcb.dying
                            {
                                return None;
                            }
                            if tcb.syscall_frame != tx_frame_addr || tcb.syscall_frame == 0 {
                                return Some(false);
                            }
                            let tx_frame =
                                unsafe { &mut *(tcb.syscall_frame as *mut SyscallFrame) };
                            let tx_vspace = tcb.vspace_root;
                            if tx_frame.rax != SYS_CALL {
                                let tx_out_ptr = tx_frame.rsi;
                                if tx_out_ptr != 0 {
                                    if tx_vspace != PhysAddr::ZERO {
                                        if let Err(err) = write_recv_output_to_vspace(
                                            tx_vspace,
                                            tx_out_ptr,
                                            0,
                                            &msg,
                                            &cap_slots,
                                            cap_count,
                                        ) {
                                            crate::serial_println!(
                                                "[SYSCALL] SYS_REPLY_RECV copy_to_user failed: {}",
                                                err
                                            );
                                        }
                                    } else {
                                        crate::serial_println!(
                                            "[SYSCALL] SYS_REPLY_RECV copy_to_user failed: target has no VSpace"
                                        );
                                    }
                                }
                                tx_frame.r9 = frame.r9;
                                tx_frame.r12 = frame.r12;
                            } else {
                                tx_frame.r9 = cap_count as u64;
                                if cap_count > 0 {
                                    tx_frame.r12 = cap_slots[0];
                                } else {
                                    tx_frame.r12 = 0;
                                }
                            }

                            tx_frame.rdx = frame.rdx;
                            tx_frame.rax = frame.rsi;
                            tx_frame.r8 = frame.r8;
                            tx_frame.r10 = frame.r10;
                            tx_frame.r13 = frame.r13;
                            tx_frame.r14 = frame.r14;

                            // The reply is committed in the same critical
                            // section as the Ready publication.
                            tcb.state = ThreadState::Ready;
                            tcb.ipc_deadline = 0;
                            tcb.ipc_timed_out = false;
                            tcb.deferred_wake = false;
                            Some(true)
                        });

                        if !frame_result.flatten().unwrap_or(false) {
>>>>>>> origin/solo-integration
                            crate::serial_println!(
                                "[SYSCALL] SYS_REPLY_RECV: invalid endpoint object {}",
                                endpoint_cap.object_ref
                            );
<<<<<<< HEAD
=======
                            scheduler::with_tcb_mut(server_idx, |tcb| {
                                tcb.set_reply_target(reply_target.index, reply_target.generation)
                            });
>>>>>>> origin/solo-integration
                            return u64::MAX;
                        }
                    }
                };
                for refused_idx in refused_senders.iter().copied() {
                    scheduler::unblock_thread_if_pending_send_error(refused_idx, SYS_ERR_IPC_NO_RECV_SLOTS);
                }

                    // T4c.3: revalidate the popped next client before touching it.
                    // If it is no longer the same TCB or not still BlockedOnSend,
                    // drop it and continue as if no next client were waiting.
                    let next_client = next_client.filter(|peer| {
                        scheduler::with_tcb_mut(peer.idx, |tcb| {
                            tcb.generation == peer.generation
                                && tcb.state == ThreadState::BlockedOnSend
                        })
                        .unwrap_or(false)
                    });

                // a-ipc-corr (F-IPC-1-12): a mid-migration next
                // client's state/queue edits are in flight — the
                // commit must not flip it to BlockedOnReceive +
                // reply-pair while the migrator owns them. Restore
                // it to the send-queue head (the rx_migrating
                // :push_recv_front shape) and take the no-client
                // arm.
                    let next_client = next_client.and_then(|peer| {
                        let migrating =
                            scheduler::with_tcb_mut(peer.idx, |tcb| tcb.is_migrating)
                                .unwrap_or(false);
                        if migrating {
                            let _ = crate::cap::space::with_endpoint_mut(&endpoint_cap,
                                |ep| ep.push_send_front(peer.idx),
                            );
                            None
                        } else {
                            Some(peer)
                        }
                    });

                    if let Some(crate::ipc::endpoint::PoppedPeer {
                        idx: next_idx,
                        generation: next_gen,
                    }) = next_client
                    {
                        // NF-C1-1 + T9: under ONE combined hold
                        // (CAP_SPACE → THREADS[next]) — recheck the chained
                        // client, read its queued message, deposit its caps
                        // into the server's CSpace, and commit the reply-wait
                        // state. The deposit target is the current thread's
                        // root, fetched before taking CAP_SPACE.
                        let server_root = match thread_cspace_root_handle(server_idx, None) {
                            Ok(root) => root,
                            Err(err) => {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_REPLY_RECV: chained cap deposit rejected: {}",
                                    err
                                );
                                let _ = crate::cap::space::with_endpoint_mut(&endpoint_cap,
                                    |ep| ep.push_send_front(next_idx),
                                );
                                scheduler::unblock_thread_if_generation(tx_idx, tx_gen);
                                return u64::MAX;
                            }
<<<<<<< HEAD
                        };
                        let mut next_tid = 0u64;
                        let mut next_msg = MessageRegisters::empty();
                        let mut next_is_syscall = false;
                        match crate::cap::space::CAP_SPACE
                            .lock()
                            .ipc_deposit_and_commit(
                                next_idx,
                                next_gen,
                                ThreadState::BlockedOnSend,
                                Some(server_root),
                                |tcb| {
                                    next_tid = tcb.tid;
                                    next_msg = MessageRegisters {
                                        info: tcb.ipc_message.info,
                                        words: tcb.ipc_message.words,
                                        // a-ulib-corr (F-ULIB-1-1): the
                                        // queued message's badge field is
                                        // always 0 — the sender's
                                        // committed badge lives in
                                        // `ipc_badge`, stamped by the send
                                        // door at queue time.
                                        badge: tcb.ipc_badge,
                                        cap_transfer: [
                                            tcb.ipc_message.cap_transfer[0].clone(),
                                            tcb.ipc_message.cap_transfer[1].clone(),
                                            tcb.ipc_message.cap_transfer[2].clone(),
                                        ],
=======
                            let is_syscall = if tcb.syscall_frame != 0 {
                                let f =
                                    unsafe { &*(tcb.syscall_frame as *const SyscallFrame) };
                                f.rax == SYS_CALL
                            } else {
                                false
                            };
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
                                let (cap_slots, cap_count) =
                                    match try_deposit_received_caps(next_idx, server_idx, &msg) {
                                        Ok(result) => result,
                                        Err(err) => {
                                            crate::serial_println!(
                                                "[SYSCALL] SYS_REPLY_RECV: chained cap deposit rejected: {}",
                                                err
                                            );
                                            let _ = crate::cap::space::with_endpoint_mut(
                                                endpoint_cap.object_ref,
                                                |ep| ep.push_send(next_idx),
                                            );
                                            scheduler::unblock_thread_exact(tx_idx, tx_gen);
                                            return u64::MAX;
                                        }
>>>>>>> origin/solo-integration
                                    };
                                    next_is_syscall = if tcb.syscall_frame != 0 {
                                        // SAFETY: `syscall_frame` names the next client's own frame; reborrow under the commit hold.
                                        let f = unsafe {
                                            &*(tcb.syscall_frame as *const SyscallFrame)
                                        };
                                        f.rax == SYS_CALL
                                    } else {
                                        false
                                    };
                                    Ok((
                                        next_msg.cap_transfer.clone(),
                                        next_msg.info.extra_caps,
                                    ))
                                },
                                |tcb, _slots, _count| {
                                    let is_syscall = if tcb.syscall_frame != 0 {
                                        // SAFETY: `syscall_frame` names the sender's own frame; reborrow under the commit hold.
                                        let f = unsafe {
                                            &*(tcb.syscall_frame as *const SyscallFrame)
                                        };
                                        f.rax == SYS_CALL
                                    } else {
                                        false
                                    };
                                    if is_syscall {
                                        tcb.state = ThreadState::BlockedOnReceive;
                                        // PLAN-PHASE10 10.1: pair the
                                        // caller-side reply link (T4c.3).
                                        tcb.reply_thread = Some(server_idx);
                                    }
                                },
                            ) {
                            Ok((cap_slots, cap_count, ())) => {
                                // ulib-r1-corr (F-ULIB-REV-1-1): the
                                // committed peers' bookkeeping runs
                                // before the copyout — the sibling
                                // order (SYS_RECV unblocks the sender
                                // before write_recv_output) — so a
                                // typed copyout refusal below can
                                // return without stranding them.
                                if next_is_syscall {
                                    // fix-w25-ipc-threads (F-IT-2): gated
                                    // debt arm -- the displaced client
                                    // resolves post-hold.
                                    let displaced = scheduler::with_tcb_mut(
                                        server_idx,
                                        |tcb| gate_reply_owed(tcb, next_idx, next_gen),
                                    )
                                    .flatten();
                                    if let Some(idx) = displaced {
                                        resolve_displaced_reply_debt(server_idx, idx);
                                    }
                                    // C2-D3 (feature `pi-inheritance`): the
                                    // chained client now reply-waits on the
                                    // server — publish the donation. (Note:
                                    // this arm predates the 10.1 caller-side
                                    // pairing; the donation edge is recorded
                                    // explicitly and does not depend on it.)
                                    #[cfg(feature = "pi-inheritance")]
                                    scheduler::pi_note_reply_wait(next_idx, server_idx);
                                } else {
                                    scheduler::unblock_thread_if_generation(next_idx, next_gen);
                                }
                                scheduler::unblock_thread_if_generation(tx_idx, tx_gen);

                                let rx_out_ptr = frame.r14;
                                if server_ipc_buffer_phys.is_some() || rx_out_ptr != 0 {
                                    if let Err(err) = write_recv_output_buffered_or(
                                        server_ipc_buffer_phys,
                                        rx_out_ptr, next_tid, &next_msg, &cap_slots, cap_count,
                                    ) {
                                        crate::serial_println!(
                                            "[SYSCALL] SYS_REPLY_RECV chained copy_to_user failed: {}",
                                            err
                                        );
                                        // ulib-r1-corr (F-ULIB-REV-1-1):
                                        // the sibling arms' typed
                                        // refusal — never a success
                                        // word0 over an unwritten
                                        // RecvOutput.
                                        ipc_copyout_mitigate(frame, &next_msg, cap_count, &cap_slots);
                                        return SYS_ERR_IPC_COPYOUT;
                                    }
                                }

                                frame.rdx = next_msg.info.label;
                                frame.rsi = next_tid;
                                frame.rdi = next_msg.badge;
                                frame.r8 = if next_msg.info.length > 1 { 1 } else { 0 };
                                frame.r9 = cap_count as u64;
                                if cap_count > 0 {
                                    frame.r12 = cap_slots[0];
                                } else {
                                    frame.r12 = 0;
                                }

<<<<<<< HEAD
                                next_msg.words[0]
=======
                                if is_syscall {
                                    scheduler::with_tcb_mut(server_idx, |tcb| {
                                        tcb.set_reply_target(next_idx, next_gen)
                                    });
                                    scheduler::with_tcb_mut(next_idx, |tcb| {
                                        if tcb.generation == next_gen && !tcb.dying {
                                            tcb.state = ThreadState::BlockedOnReceive;
                                        }
                                    });
                                } else {
                                    scheduler::unblock_thread_exact(next_idx, next_gen);
                                }
                                scheduler::unblock_thread_exact(tx_idx, tx_gen);
                                msg.words[0]
>>>>>>> origin/solo-integration
                            }
                            Err(crate::cap::space::DepositCommitError::PeerGone(err)) => {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_REPLY_RECV: chained client {} expired before commit; dropping chain: {}",
                                    next_idx,
                                    err
                                );
<<<<<<< HEAD
                                scheduler::unblock_thread_if_generation(tx_idx, tx_gen);
=======
                                scheduler::unblock_thread_exact(tx_idx, tx_gen);
>>>>>>> origin/solo-integration
                                u64::MAX
                            }
                            Err(err) => {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_REPLY_RECV: chained cap deposit rejected: {}",
                                    err.message()
                                );
                                let _ = crate::cap::space::with_endpoint_mut(&endpoint_cap,
                                    |ep| ep.push_send_front(next_idx),
                                );
                                scheduler::unblock_thread_if_generation(tx_idx, tx_gen);
                                return u64::MAX;
                            }
                        }
                    } else {
<<<<<<< HEAD
                        // IPC-FASE4-corr (F-IPC4-REV-1): the entry
                        // bound-word consult shares the CAP_SPACE hold
                        // with the park's queue-bind -- the SYS_RECV
                        // :959 ordering: a pending bound word resolves
                        // the signal class and the park never binds,
                        // so no signal can slip between the consult
                        // and the queue push.
                        let bound_word = {
                            let mut space = crate::cap::space::CAP_SPACE.lock();
                            let word = space.consume_bound_notification_word(server_idx);
                            if word.is_none() {
                                scheduler::with_tcb_mut(server_idx, |tcb| {
                                    tcb.state = ThreadState::BlockedOnReceive;
                                });
                                if space.cap_usable(&endpoint_cap) {
                                    if let Some(ep) =
                                        space.endpoint_mut(endpoint_cap.object_ref)
                                    {
                                        ep.push_recv(server_idx);
=======
                        scheduler::with_tcb_mut(server_idx, |tcb| {
                            tcb.state = ThreadState::BlockedOnReceive;
                        });
                        crate::cap::space::with_endpoint_mut(endpoint_cap.object_ref, |ep| {
                            ep.push_recv(server_idx);
                        });

                        scheduler::unblock_thread_exact(tx_idx, tx_gen);
                        arm_ipc_timeout_from_frame(frame); scheduler::block_current(ThreadState::BlockedOnReceive); if ipc_timed_out() { return SYS_ERR_IPC_TIMEOUT; }
                        unsafe { core::ptr::read_volatile(&frame.rax) }
                    }
                } else {
                    let result =
                        crate::cap::space::with_endpoint_mut(endpoint_cap.object_ref, |ep| {
                            ep.receive(server_idx)
                        });
                    match result {
                        Some(ReceiveResult::Received {
                            sender_idx,
                            sender_generation,
                            message,
                        }) => {
                            if let Err(err) =
                                try_deposit_received_caps(sender_idx, server_idx, &message)
                            {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_REPLY_RECV: capability transfer rejected: {}",
                                    err
                                );
                                let _ = crate::cap::space::with_endpoint_mut(
                                    endpoint_cap.object_ref,
                                    |ep| ep.push_send(sender_idx),
                                );
                                return u64::MAX;
                            }
                            let is_syscall = scheduler::with_tcb_mut(sender_idx, |tcb| {
                                if tcb.generation != sender_generation
                                    || tcb.dying
                                    || tcb.state != ThreadState::BlockedOnSend
                                {
                                    return false;
                                }
                                let f_addr = tcb.syscall_frame;
                                if f_addr != 0 {
                                    let f = unsafe { &*(f_addr as *const SyscallFrame) };
                                    f.rax == SYS_CALL
                                } else {
                                    false
                                }
                            })
                            .unwrap_or(false);
                            if is_syscall {
                                let sender_ok = scheduler::with_tcb_mut(sender_idx, |tcb| {
                                    if tcb.generation != sender_generation
                                        || tcb.dying
                                        || tcb.state != ThreadState::BlockedOnSend
                                    {
                                        return false;
                                    }
                                    tcb.state = ThreadState::BlockedOnReceive;
                                    true
                                })
                                .unwrap_or(false);
                                if sender_ok {
                                    scheduler::with_tcb_mut(server_idx, |tcb| {
                                        tcb.set_reply_target(sender_idx, sender_generation)
                                    });
                                }
                            } else {
                                scheduler::unblock_thread_exact(sender_idx, sender_generation);
                            }

                            // NO usercopy for registers-only SYS_REPLY_RECV return!
                            message.words[0]
                        }
                        Some(ReceiveResult::Blocked) => {
                            arm_ipc_timeout_from_frame(frame); scheduler::block_current(ThreadState::BlockedOnReceive); if ipc_timed_out() { return SYS_ERR_IPC_TIMEOUT; }
                            let resumed_idx = match scheduler::current_thread_idx() {
                                Some(idx) => idx,
                                None => return u64::MAX,
                            };
                            let pending =
                                scheduler::with_tcb_mut(resumed_idx, |tcb| tcb.take_pending_ipc())
                                    .flatten();
                            if let Some(pending) = pending {
                                let is_syscall =
                                    scheduler::with_tcb_mut(pending.sender_idx, |tcb| {
                                        let f_addr = tcb.syscall_frame;
                                        if f_addr != 0 {
                                            let f = unsafe { &*(f_addr as *const SyscallFrame) };
                                            f.rax == SYS_CALL
                                        } else {
                                            false
                                        }
                                    })
                                    .unwrap_or(false);
                                if is_syscall {
                                    scheduler::with_tcb_mut(resumed_idx, |tcb| {
                                        tcb.set_reply_target(pending.sender_idx, pending.sender_generation)
                                    });
                                    scheduler::with_tcb_mut(pending.sender_idx, |tcb| {
                                        if tcb.generation == pending.sender_generation
                                            && !tcb.dying
                                        {
                                            tcb.state = ThreadState::BlockedOnReceive;
                                        }
                                    });
                                } else {
                                    scheduler::unblock_thread_exact(pending.sender_idx, pending.sender_generation);
                                }

                                let cap_slots = pending.cap_slots;
                                let cap_count = pending.cap_count;

                                let rx_out_ptr = frame.r14;
                                if rx_out_ptr != 0 {
                                    let sender_tid =
                                        scheduler::with_tcb_mut(pending.sender_idx, |tcb| tcb.tid)
                                            .unwrap_or(0);
                                    if let Err(err) = write_recv_output(
                                        rx_out_ptr,
                                        sender_tid,
                                        &pending.message,
                                        &cap_slots,
                                        cap_count,
                                    ) {
                                        crate::serial_println!(
                                            "[SYSCALL] SYS_REPLY_RECV copy_to_user failed: {}",
                                            err
                                        );
>>>>>>> origin/solo-integration
                                    }
                                }
                            }
                            word
                        };
                        if let Some(word) = bound_word {
                            // B.10 signal-class output -- the reply leg
                            // already committed, so the client unblocks
                            // identically; the server resolves with the
                            // signal word, never a bound wait.
                            scheduler::unblock_thread_if_generation(tx_idx, tx_gen);
                            if let Err(err) = write_notification_output_buffered_or(
                                server_ipc_buffer_phys,
                                frame.r14,
                                word,
                            ) {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_REPLY_RECV: bound signal copyout failed: {}",
                                    err
                                );
                                return SYS_ERR_IPC_COPYOUT;
                            }
                            return word;
                        }

                        scheduler::unblock_thread_if_generation(tx_idx, tx_gen);
                        if !arm_ipc_timeout_from_frame(frame, syscall_num) { ipc_timed_out(); return SYS_ERR_IPC_TIMEOUT; } scheduler::block_current(ThreadState::BlockedOnReceive); if ipc_timed_out() { return SYS_ERR_IPC_TIMEOUT; } if ipc_object_destroyed() { return SYS_ERR_OBJECT_DESTROYED; } if ipc_wait_cancelled() { return SYS_ERR_IPC_CANCELLED; } if ipc_reply_lost() { return SYS_ERR_IPC_REPLY_LOST; }
                        // a-ulib-corr (F-ULIB-1-3): the wake must consume
                        // the pending install — a producer that deposited
                        // while we were queued committed its message under
                        // the same hold, so word0 comes from the message,
                        // never from the raw frame register (which still
                        // carries SYS_REPLY_RECV itself).
                        let resumed_idx = match scheduler::current_thread_idx() {
                            Some(idx) => idx,
                            None => return u64::MAX,
                        };
                        // IPC-FASE4-corr (F-IPC4-REV-1): the bound-signal
                        // wake resolves the signal class -- consumed here
                        // like SYS_RECV :1248 so a spliced server never
                        // exits on the raw frame fallback with
                        // ipc_notified/notification_bits left armed for
                        // its next unrelated wait.
                        // fix-w25-ipc-threads (F-IT-3): the notified
                        // consult precedes the destructive pending take
                        // -- a standing pending survives for its own
                        // consume when the signal class wins.
                        if let Some(word) = scheduler::take_ipc_notified() {
                            if let Err(err) = write_notification_output_buffered_or(
                                server_ipc_buffer_phys,
                                frame.r14,
                                word,
                            ) {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_REPLY_RECV: bound signal copyout failed: {}",
                                    err
                                );
                                return SYS_ERR_IPC_COPYOUT;
                            }
                            return word;
                        }
                        let pending =
                            scheduler::with_tcb_mut(resumed_idx, |tcb| tcb.take_pending_ipc())
                                .flatten();
                        if let Some(pending) = pending {
                            // 28.8 (28-rev F-1): pair iff the pending's
                            // deposit-time class carries reply
                            // capability — the producer's live frame
                            // is never consulted.
                            pair_pending_call(&pending, resumed_idx);
                            // A pending_ipc producer was running when it
                            // deposited — a delivered send never blocks,
                            // and a queued sender is woken by the Received
                            // arm that pops it. There is no waiter to
                            // unblock here.
                            let cap_slots = pending.cap_slots;
                            let cap_count = pending.cap_count;
                            let sender_tid = pending.sender_tid;

                            let rx_out_ptr = frame.r14;
                            if server_ipc_buffer_phys.is_some() || rx_out_ptr != 0 {
                                if let Err(err) = write_recv_output_buffered_or(
                                    server_ipc_buffer_phys,
                                    rx_out_ptr,
                                    sender_tid,
                                    &pending.message,
                                    &cap_slots,
                                    cap_count,
                                ) {
                                    crate::serial_println!(
                                        "[SYSCALL] SYS_REPLY_RECV copy_to_user failed: {}",
                                        err
                                    );
                                    // ulib-r1-corr (F-ULIB-REV-1-1):
                                    // the sibling arms' typed refusal
                                    // — never a success word0 over an
                                    // unwritten RecvOutput.
                                    ipc_copyout_mitigate(
                                        frame, &pending.message, cap_count, &cap_slots,
                                    );
                                    return SYS_ERR_IPC_COPYOUT;
                                }
                            }

                            frame.rdx = pending.message.info.label;
                            frame.rsi = sender_tid;
                            // a-ulib-corr (F-ULIB-1-1): the SENDER's
                            // committed badge — the value the send door
                            // stamped at deposit — never the receiver's
                            // own cap badge.
                            frame.rdi = pending.message.badge;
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
                        } else {
                            // A frame-completed delivery wrote the wake
                            // result directly into the frame — return what
                            // the frame carries (the sibling arms do the
                            // same).
                            // SAFETY: `frame` is a live syscall-frame reference; volatile orders the field access.
                            unsafe { core::ptr::read_volatile(&frame.rax) }
                        }
                    }
            } else {
                // IPC-FASE1 rule 3: a buffered server's receive
                // refuses each queued sender its window cannot hold.
                let mut refused_senders: heapless::Vec<
                    usize,
                    { crate::sched::scheduler::MAX_THREADS },
                > = heapless::Vec::new();
                // IPC-FASE4-corr (F-IPC4-REV-1): the entry
                // bound-word consult is the receive's first leg
                // under the same hold -- the SYS_RECV :959 ordering.
                let mut bound_word: Option<u64> = None;
                let result = {
                    let mut space = crate::cap::space::CAP_SPACE.lock();
                    bound_word = space.consume_bound_notification_word(server_idx);
                    if bound_word.is_some() {
                        None
                    } else {
                        space.ipc_endpoint_recv_window_checked(
                            endpoint_cap.object_ref,
                            server_idx,
                            &mut refused_senders,
                        )
                    }
                };
                for refused_idx in refused_senders.iter().copied() {
                    scheduler::unblock_thread_if_pending_send_error(refused_idx, SYS_ERR_IPC_NO_RECV_SLOTS);
                }
                if let Some(word) = bound_word {
                    // B.10 signal-class output -- a pending bound word
                    // resolves the syscall before any park.
                    if let Err(err) = write_notification_output_buffered_or(
                        server_ipc_buffer_phys,
                        frame.r14,
                        word,
                    ) {
                        crate::serial_println!(
                            "[SYSCALL] SYS_REPLY_RECV: bound signal copyout failed: {}",
                            err
                        );
                        return SYS_ERR_IPC_COPYOUT;
                    }
                    return word;
                }
                match result {
                    Some(ReceiveResult::Received {
                        sender_idx,
                        sender_generation,
                        message,
                    }) => {
                        // NF-C1-1: recheck → deposit → reply-link commit
                        // under ONE combined hold
                        // (CAP_SPACE → THREADS[sender]); the deposit target
                        // is the current thread's root, fetched before
                        // CAP_SPACE.
                        let server_root = match thread_cspace_root_handle(server_idx, None) {
                            Ok(root) => root,
                            Err(err) => {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_REPLY_RECV: capability transfer rejected: {}",
                                    err
                                );
                                let _ = crate::cap::space::with_endpoint_mut(&endpoint_cap,
                                    |ep| ep.push_send_front(sender_idx),
                                );
                                return u64::MAX;
                            }
                        };
                        let sender_gen = match scheduler::with_tcb_mut(sender_idx, |tcb| {
                            (tcb.state == ThreadState::BlockedOnSend).then_some(tcb.generation)
                        })
                        .flatten()
                        {
                            Some(g) => g,
                            None => {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_REPLY_RECV: sender {} expired before commit",
                                    sender_idx
                                );
                                return u64::MAX;
                            }
                        };
                        // 28.8 (28-rev F-4): capture the sender's tid
                        // inside the commit hold — the delivered identity
                        // is the commit-time identity.
                        let mut sender_tid = u64::MAX;
                        let (cap_slots, cap_count, is_syscall) =
                            match crate::cap::space::CAP_SPACE
                                .lock()
                                .ipc_deposit_and_commit(
                                    sender_idx,
                                    sender_gen,
                                    ThreadState::BlockedOnSend,
                                    Some(server_root),
                                    |_| {
                                        Ok((
                                            message.cap_transfer.clone(),
                                            message.info.extra_caps,
                                        ))
                                    },
                                    |tcb, _slots, _count| {
                                        sender_tid = tcb.tid;
                                        let f_addr = tcb.syscall_frame;
                                        let is_syscall = f_addr != 0
                                            // SAFETY: `f_addr` names the sender's own syscall frame; reborrow under the commit hold.
                                            && unsafe { &*(f_addr as *const SyscallFrame) }.rax
                                                == SYS_CALL;
                                        if is_syscall {
                                            tcb.state = ThreadState::BlockedOnReceive;
                                            // PLAN-PHASE10 10.1: pair the caller-side reply link (T4c.3).
                                            tcb.reply_thread = Some(server_idx);
                                        }
                                        is_syscall
                                    },
                                ) {
                                Ok(ok) => ok,
                                Err(crate::cap::space::DepositCommitError::PeerGone(err)) => {
                                    crate::serial_println!(
                                        "[SYSCALL] SYS_REPLY_RECV: sender {} expired in the commit window: {}",
                                        sender_idx,
                                        err
                                    );
                                    return u64::MAX;
                                }
                                Err(err) => {
                                    crate::serial_println!(
                                        "[SYSCALL] SYS_REPLY_RECV: capability transfer rejected: {}",
                                        err.message()
                                    );
                                    let _ = crate::cap::space::with_endpoint_mut(&endpoint_cap,
                                        |ep| ep.push_send_front(sender_idx),
                                    );
                                    return u64::MAX;
                                }
                            };
<<<<<<< HEAD
                        if is_syscall {
                            // fix-w25-ipc-threads (F-IT-2): gated debt arm --
                            // the displaced client resolves post-hold.
                            let displaced =
                                scheduler::with_tcb_mut(server_idx, |tcb| {
                                    gate_reply_owed(tcb, sender_idx, sender_gen)
                                })
                                .flatten();
                            if let Some(idx) = displaced {
                                resolve_displaced_reply_debt(server_idx, idx);
                            }
                            // C2-D3 (feature `pi-inheritance`): the caller
                            // now reply-waits on the server — publish the
                            // donation.
                            #[cfg(feature = "pi-inheritance")]
                            scheduler::pi_note_reply_wait(sender_idx, server_idx);
                        } else {
                            scheduler::unblock_thread_if_generation(sender_idx, sender_gen);
=======
                        let is_syscall = scheduler::with_tcb_mut(sender_idx, |tcb| {
                            if tcb.generation != sender_generation
                                || tcb.dying
                                || tcb.state != ThreadState::BlockedOnSend
                            {
                                return false;
                            }
                            let f_addr = tcb.syscall_frame;
                            if f_addr != 0 {
                                let f = unsafe { &*(f_addr as *const SyscallFrame) };
                                f.rax == SYS_CALL
                            } else {
                                false
                            }
                        })
                        .unwrap_or(false);
                        if is_syscall {
                            let sender_ok = scheduler::with_tcb_mut(sender_idx, |tcb| {
                                if tcb.generation != sender_generation
                                    || tcb.dying
                                    || tcb.state != ThreadState::BlockedOnSend
                                {
                                    return false;
                                }
                                tcb.state = ThreadState::BlockedOnReceive;
                                true
                            })
                            .unwrap_or(false);
                            if sender_ok {
                                scheduler::with_tcb_mut(server_idx, |tcb| {
                                    tcb.set_reply_target(sender_idx, sender_generation)
                                });
                            }
                        } else {
                            scheduler::unblock_thread_exact(sender_idx, sender_generation);
>>>>>>> origin/solo-integration
                        }

                        let rx_out_ptr = frame.r14;
                        if server_ipc_buffer_phys.is_some() || rx_out_ptr != 0 {
                            if let Err(err) = write_recv_output_buffered_or(
                                server_ipc_buffer_phys,
                                rx_out_ptr, sender_tid, &message, &cap_slots, cap_count,
                            ) {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_REPLY_RECV copy_to_user failed: {}",
                                    err
                                );
                                // ulib-r1-corr (F-ULIB-REV-1-1): the
                                // sibling arms' typed refusal — never a
                                // success word0 over an unwritten
                                // RecvOutput.
                                ipc_copyout_mitigate(frame, &message, cap_count, &cap_slots);
                                return SYS_ERR_IPC_COPYOUT;
                            }
                        }

                        frame.rdx = message.info.label;
                        frame.rsi = sender_tid;
                        // a-ulib-corr (F-ULIB-1-1): the SENDER's
                        // committed badge (its `ipc_badge`, stamped
                        // into `message.badge` by the receive door),
                        // never the receiver's own cap badge.
                        frame.rdi = message.badge;
                        frame.r8 = if message.info.length > 1 { 1 } else { 0 };
                        frame.r9 = cap_count as u64;
                        if cap_count > 0 {
                            frame.r12 = cap_slots[0];
                        } else {
                            frame.r12 = 0;
                        }

                        message.words[0]
                    }
                    // fix-w25-fault-entry (F-FE-1): a recorded fault
                    // notification consumed off `pending_fault` —
                    // copyout + the same receive-contract frame
                    // write-set, but no deposit, no reply-link, no
                    // unblock (the producer was never queued).
                    Some(ReceiveResult::FaultNotification {
                        sender_tid,
                        message,
                        ..
                    }) => {
                        let rx_out_ptr = frame.r14;
                        if server_ipc_buffer_phys.is_some() || rx_out_ptr != 0 {
                            if let Err(err) = write_recv_output_buffered_or(
                                server_ipc_buffer_phys,
                                rx_out_ptr,
                                sender_tid,
                                &message,
                                &[0; 3],
                                0,
                            ) {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_REPLY_RECV fault notification copyout failed: {}",
                                    err
                                );
                                ipc_copyout_mitigate(frame, &message, 0, &[0; 3]);
                                return SYS_ERR_IPC_COPYOUT;
                            }
                        }

                        frame.rdx = message.info.label;
                        frame.rsi = sender_tid;
                        // The record's badge carries the faulting
                        // thread's tid — the notification's
                        // provenance, never the receiver's cap badge.
                        frame.rdi = message.badge;
                        frame.r8 = if message.info.length > 1 { 1 } else { 0 };
                        frame.r9 = 0;
                        frame.r12 = 0;

                        message.words[0]
                    }
                    Some(ReceiveResult::Blocked) => {
                        if !arm_ipc_timeout_from_frame(frame, syscall_num) {
                            ipc_timed_out();
                            return SYS_ERR_IPC_TIMEOUT;
                        }
                        scheduler::block_current(ThreadState::BlockedOnReceive);
                        if ipc_timed_out() {
                            return SYS_ERR_IPC_TIMEOUT;
                        }
                        if ipc_object_destroyed() {
                            return SYS_ERR_OBJECT_DESTROYED;
                        }
                        if ipc_wait_cancelled() {
                            return SYS_ERR_IPC_CANCELLED;
                        }
                        if ipc_reply_lost() {
                            return SYS_ERR_IPC_REPLY_LOST;
                        }
                        let resumed_idx = match scheduler::current_thread_idx() {
                            Some(idx) => idx,
                            None => return u64::MAX,
                        };
                        // IPC-FASE4-corr (F-IPC4-REV-1): the bound-signal
                        // wake resolves the signal class -- consumed here
                        // like SYS_RECV :1248 so a spliced server never
                        // exits on the raw frame fallback with
                        // ipc_notified/notification_bits left armed.
                        // fix-w25-ipc-threads (F-IT-3): the notified
                        // consult precedes the destructive pending take
                        // -- a standing pending survives for its own
                        // consume when the signal class wins.
                        if let Some(word) = scheduler::take_ipc_notified() {
                            if let Err(err) = write_notification_output_buffered_or(
                                server_ipc_buffer_phys,
                                frame.r14,
                                word,
                            ) {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_REPLY_RECV: bound signal copyout failed: {}",
                                    err
                                );
                                return SYS_ERR_IPC_COPYOUT;
                            }
                            return word;
                        }
                        let pending =
                            scheduler::with_tcb_mut(resumed_idx, |tcb| tcb.take_pending_ipc())
                                .flatten();
                        if let Some(pending) = pending {
                            // 28.8 (28-rev F-1): pair iff the pending's
                            // deposit-time class carries reply capability —
                            // the producer's live frame is never consulted.
                            pair_pending_call(&pending, resumed_idx);
                            // A pending_ipc producer was running when it
                            // deposited — same as the SYS_RECV arm: there is
                            // no waiter to unblock here.

                            // a-ulib-corr (F-ULIB-1-2): the committed
                            // pending message copies out like every
                            // sibling arm — a rax-only exit would replay
                            // the caller's previous RecvOutput verbatim.
                            let cap_slots = pending.cap_slots;
                            let cap_count = pending.cap_count;
                            // 28.8 (28-rev F-4): the delivered identity
                            // is the deposit-time tid.
                            let sender_tid = pending.sender_tid;

                            let rx_out_ptr = frame.r14;
                            if server_ipc_buffer_phys.is_some() || rx_out_ptr != 0 {
                                if let Err(err) = write_recv_output_buffered_or(
                                    server_ipc_buffer_phys,
                                    rx_out_ptr,
                                    sender_tid,
                                    &pending.message,
                                    &cap_slots,
                                    cap_count,
                                ) {
                                    crate::serial_println!(
                                        "[SYSCALL] SYS_REPLY_RECV copy_to_user failed: {}",
                                        err
                                    );
                                    // ulib-r1-corr (F-ULIB-REV-1-1):
                                    // the sibling arms' typed refusal
                                    // — never a success word0 over an
                                    // unwritten RecvOutput.
                                    ipc_copyout_mitigate(
                                        frame, &pending.message, cap_count, &cap_slots,
                                    );
                                    return SYS_ERR_IPC_COPYOUT;
                                }
<<<<<<< HEAD
=======
                            })
                            .unwrap_or(false);
                            if is_syscall {
                                scheduler::with_tcb_mut(resumed_idx, |tcb| {
                                    tcb.set_reply_target(pending.sender_idx, pending.sender_generation)
                                });
                                scheduler::with_tcb_mut(pending.sender_idx, |tcb| {
                                    if tcb.generation == pending.sender_generation && !tcb.dying {
                                        tcb.state = ThreadState::BlockedOnReceive;
                                    }
                                });
                            } else {
                                scheduler::unblock_thread_exact(pending.sender_idx, pending.sender_generation);
>>>>>>> origin/solo-integration
                            }

                            frame.rdx = pending.message.info.label;
                            frame.rsi = sender_tid;
                            // a-ulib-corr (F-ULIB-1-1): the SENDER's
                            // committed badge — stamped into
                            // `pending.message.badge` at deposit time —
                            // never the receiver's own cap badge.
                            frame.rdi = pending.message.badge;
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
                        } else {
                            // C3 (PLAN-PHASE9 9.2, found by the ipc_copyout
                            // fixture): a frame-completed delivery wrote the
                            // wake result directly into the frame — including
                            // the typed SYS_ERR_IPC_COPYOUT. Return what the
                            // frame carries (the sibling arm above does the
                            // same); a generic MAX here discards the typed
                            // error and makes the loss indistinguishable.
                            // SAFETY: `frame` is a live syscall-frame reference; volatile orders the field access.
                            unsafe { core::ptr::read_volatile(&frame.rax) }
                        }
                    }
                    // IPC-FASE2: `ep.receive` never produces WouldBlock —
                    // the poll variant `receive_nb` owns that result.
                    Some(ReceiveResult::WouldBlock) => unreachable!(
                        "blocking recv reported WouldBlock"
                    ),
                    None => u64::MAX,
                }
            }
        }
        SYS_REPLY => {
            // IPC-FASE3 (ADR-IPC-FASE3): the isolated reply door — the
            // reply leg against the implicit `reply_owed` target, no
            // endpoint argument, no receive leg. The envelope is
            // SYS_REPLY_RECV's reply-leg envelope verbatim: RSI =
            // word0, RDX = label, R10 = extra words (<=7), R8 =
            // unbuffered extra-words pointer, R9 = extra caps (<=3),
            // R12 = unbuffered cap cptrs pointer. RDI/R13/R14/R15 are
            // reserved-ignored. Returns 0 on commit,
            // SYS_ERR_IPC_NO_RECV_SLOTS when the client's declared
            // window refuses the caps (reply target NOT consumed), or
            // u64::MAX on no-owed / torn pairing.
            let server_idx = match scheduler::current_thread_idx() {
                Some(idx) => idx,
                None => {
                    crate::serial_println!("[SYSCALL] SYS_REPLY: no current thread");
                    return u64::MAX;
                }
            };

            let server_ipc_buffer =
                scheduler::with_tcb_mut(server_idx, |t| t.ipc_buffer).flatten();

            let msg = match reply_envelope_msg(frame, server_ipc_buffer, "SYS_REPLY") {
                Ok(msg) => msg,
                Err(word) => return word,
            };

            match reply_leg(server_idx, &msg, "SYS_REPLY") {
                ReplyLeg::Idle => {
                    crate::serial_println!("[SYSCALL] SYS_REPLY: no reply owed");
                    u64::MAX
                }
                ReplyLeg::Delivered(tx_idx, tx_gen) => {
                    scheduler::unblock_thread_if_generation(tx_idx, tx_gen);
                    0
                }
                ReplyLeg::Refuse(word) => word,
            }
        }
        SYS_POLICY_INJECT => {
            let caller_idx = match current_idx {
                Some(idx) => idx,
                None => {
                    crate::serial_println!("[SYSCALL] SYS_POLICY_INJECT: no current thread");
                    return u64::MAX;
                }
            };
            match sys_policy_inject(frame.rdi, frame.rsi, frame.rdx, caller_idx) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_POLICY_INJECT error: {}", err);
                    u64::MAX
                }
            }
        }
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
            // R0.8 §5: same singleton rule as INTERRUPT_BIND — ACK
            // resolves the bound line, so a range cap fails closed.
            let Some(irq) = interrupt_cap.interrupt_singleton_line() else {
                crate::serial_println!(
                    "[SYSCALL] SYS_IRQ_ACK: multi-line Interrupt range rejected"
                );
                return u64::MAX;
            };
            // 24.8b/F-1: no u16→u8 truncation — a line outside the
            // IOAPIC's RTE index space fails closed rather than
            // unmasking a different line's RTE.
            // A-36-2 (DQ-36-5(a)): a reserved-band vector's ack is a
            // binding re-arm — edge semantics, no IOAPIC RTE exists for
            // it. The bound + live-authority gates are the INTx arm's
            // verbatim; "armed" means the vector is still minted.
            if irq >= abi::MSI_VECTOR_BASE && irq < abi::MSI_VECTOR_TOP {
                // F-IRQ-1: the binding consult holds the same leaf lock
                // the ISR takes bare — it runs IRQ-atomic like every
                // other thread-side acquisition.
                let bound = {
                    let mut consult = || {
                        let registry = BOUND_INTERRUPTS.lock();
                        registry.iter().flatten().find(|b| b.irq == irq).cloned()
                    };
                    #[cfg(target_os = "none")]
                    let bound =
                        crate::arch::x86_64::interrupts::without_interrupts(&mut consult);
                    #[cfg(not(target_os = "none"))]
                    let bound = consult();
                    bound
                };
                let Some(bound) = bound else {
                    crate::serial_println!(
                        "[SYSCALL] SYS_IRQ_ACK: MSI vector {} is not bound",
                        irq
                    );
                    return u64::MAX;
                };
                if bound.msi.is_none() {
                    crate::serial_println!(
                        "[SYSCALL] SYS_IRQ_ACK: vector {} names no MSI route",
                        irq
                    );
                    return u64::MAX;
                }
                if !abi::irq_ack_allowed(&bound, &interrupt_cap) {
                    crate::serial_println!(
                        "[SYSCALL] SYS_IRQ_ACK: Interrupt cap is not a live authority over bound MSI vector {}",
                        irq
                    );
                    return u64::MAX;
                }
                if !abi::msi_rearm(irq) {
                    crate::serial_println!(
                        "[SYSCALL] SYS_IRQ_ACK: MSI vector {} is not armed",
                        irq
                    );
                    return u64::MAX;
                }
                crate::serial_println!(
                    "[SYSCALL] SYS_IRQ_ACK: MSI vector {} re-armed (binding live)",
                    irq
                );
                return 0;
            }
            if irq >= crate::arch::x86_64::ioapic::MAX_IRQ_LINE {
                crate::serial_println!(
                    "[SYSCALL] SYS_IRQ_ACK: IRQ line {} exceeds the programmable bound {}",
                    irq,
                    crate::arch::x86_64::ioapic::MAX_IRQ_LINE
                );
                return u64::MAX;
            }
            // 24.8b: the acked line must actually be bound, and the
            // acking cap must be a live authority over it — for a
            // claim-bound line that means a cap still bound to the same
            // claim; a corpse or a foreign claim's cap cannot re-arm
            // another domain's line.
            // F-IRQ-1: the consult runs IRQ-atomic (same leaf lock the
            // ISR takes bare).
            let bound = {
                let mut consult = || {
                    let registry = BOUND_INTERRUPTS.lock();
                    registry.iter().flatten().find(|b| b.irq == irq).cloned()
                };
                #[cfg(target_os = "none")]
                let bound =
                    crate::arch::x86_64::interrupts::without_interrupts(&mut consult);
                #[cfg(not(target_os = "none"))]
                let bound = consult();
                bound
            };
            let Some(bound) = bound else {
                crate::serial_println!("[SYSCALL] SYS_IRQ_ACK: IRQ {} is not bound", irq);
                return u64::MAX;
            };
            if !abi::irq_ack_allowed(&bound, &interrupt_cap) {
                crate::serial_println!(
                    "[SYSCALL] SYS_IRQ_ACK: Interrupt cap is not a live authority over bound IRQ {}",
                    irq
                );
                return u64::MAX;
            }
            if let Err(err) = crate::arch::x86_64::ioapic::unmask(irq) {
                crate::serial_println!("[SYSCALL] SYS_IRQ_ACK: IOAPIC refused IRQ {}: {}", irq, err);
                return u64::MAX;
            }
            0
        }
        SYS_TCB_MIGRATE => {
            let _policy_cap = match crate::syscall::helpers::lookup_typed_cptr(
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
            // d-CG-1 (cnode-gates): the target thread is named by a
            // WRITE-right Tcb capability, never a bare TID — the cap is
            // the sole authority for target selection and the same
            // isolation gate every sibling TCB door applies gates it.
            let tcb_cap = match lookup_typed_cptr(frame.r10, CapType::Tcb, CapRights::WRITE) {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_MIGRATE: {}", err);
                    return u64::MAX;
                }
            };
            let (target_idx, target_gen) = match bound_tcb_thread_idx(&tcb_cap) {
                Ok(pair) => pair,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_MIGRATE: {}", err);
                    return u64::MAX;
                }
            };
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_MIGRATE: {}", err);
                    return u64::MAX;
                }
            };
            let target_root = match thread_cspace_root_handle(target_idx, Some(target_gen)) {
                Ok(root) => root,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_MIGRATE: {}", err);
                    return u64::MAX;
                }
            };
            if let Err(err) = ensure_tcb_target_isolation(caller_root, target_root, &tcb_cap) {
                crate::serial_println!("[SYSCALL] SYS_TCB_MIGRATE: {}", err);
                return u64::MAX;
            }
            // RSI still carries a TID, but only as a fail-closed
            // consistency check against the cap's binding — it is never
            // the lookup key.
            let target_tid = frame.rsi;
            if target_tid
                != scheduler::with_tcb_mut(target_idx, |tcb| tcb.tid).unwrap_or(u64::MAX)
            {
                crate::serial_println!(
                    "[SYSCALL] SYS_TCB_MIGRATE: target_tid does not match the Tcb cap binding"
                );
                return u64::MAX;
            }
            // F-22-16 (22.4d): bounds-check the target CPU at dispatch —
            // do not rely on the scheduler's downstream rejection.
            let target_cpu = frame.rdx as usize;
            if !crate::sched::placement::valid_cpu(target_cpu) {
                crate::serial_println!(
                    "[SYSCALL] SYS_TCB_MIGRATE: target_cpu {} out of range",
                    target_cpu
                );
                return u64::MAX;
            }
            // Gate on presence, not capacity: a CPU that never registered
            // online has no reachable APIC in the frozen topology, so
            // migrating to it would panic the scheduler on the IPI edge.
            if !veridian_shared::sched_gate::cpu_online(
                crate::mm::tlb::online_cpus_mask(),
                target_cpu,
            ) {
                crate::serial_println!(
                    "[SYSCALL] SYS_TCB_MIGRATE: target_cpu {} not online",
                    target_cpu
                );
                return u64::MAX;
            }
            let result = if scheduler::current_thread_idx() == Some(target_idx) {
                scheduler::request_current_thread_migration(
                    target_idx,
                    target_cpu,
                    Some(target_gen),
                )
            } else {
                scheduler::migrate_thread_core(target_idx, target_cpu, Some(target_gen))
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
<<<<<<< HEAD
            let (target_idx, target_gen) = match bound_tcb_thread_idx(&tcb_cap) {
                Ok(pair) => pair,
=======
            let target_identity = match bound_tcb_identity(&tcb_cap) {
                Ok(identity) => identity,
>>>>>>> origin/solo-integration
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
<<<<<<< HEAD
            let target_root = match thread_cspace_root_handle(target_idx, Some(target_gen)) {
=======
            let target_idx = target_identity.index;
            let target_root = match thread_cspace_root_id(target_idx) {
>>>>>>> origin/solo-integration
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
<<<<<<< HEAD
            match scheduler::set_affinity(target_idx, affinity_mask, Some(target_gen)) {
=======
            match scheduler::set_affinity_identity(target_idx, target_identity.generation, affinity_mask) {
>>>>>>> origin/solo-integration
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

                // F-MM-1-6: parity with the sibling frame doors — unknown
                // bits refuse rather than being silently accepted.
                if (map_flags & !FRAME_MAP_KNOWN_BITS) != 0 {
                    crate::serial_println!("[SYSCALL] SYS_VSPACE_MAP_ANON: unknown map flags");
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
                // F-22-13 (22.4c): checked end bound — an unchecked
                // `user_vaddr + size` can wrap into the canonical-lower or
                // direct-map range, mapping pages outside user space.
                if user_vaddr
                    .checked_add(size)
                    .map_or(true, |end| end > USER_CANONICAL_TOP)
                {
                    crate::serial_println!(
                        "[SYSCALL] SYS_VSPACE_MAP_ANON: vaddr+size overflows canonical user range"
                    );
                    return u64::MAX;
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
                let mut vmm = PageTableManager::new_for_process(caller_root);

                // F-22-13 (22.4c): on any mid-loop failure, roll back every
                // page already mapped — unmap returns the frame phys so the
                // allocation is freed too. `mapped` counts pages committed.
                // A wedged unmap (shootdown failure) leaves the page mapped,
                // so its frame must NOT be freed — log and keep rolling back.
                let rollback = |mapped: u64, vmm: &mut PageTableManager| {
                    for j in 0..mapped {
                        let rv = user_vaddr + j * PAGE_SIZE;
                        match vmm.unmap_page(VirtAddr::new(rv)) {
                            Ok(old_phys) => {
                                if let Err(err) = crate::mm::pmm::PMM.lock().free(old_phys, 0) {
                                    crate::serial_println!(
                                    "[SYSCALL] SYS_VSPACE_MAP_ANON: rollback free refused: {} {:?}",
                                    old_phys.as_u64(),
                                    err
                                );
                            }
                        }
                        Err(crate::mm::vmm::UnmapError::ShootdownFailed(phys, e)) => {
                            // F-VSM-REV-2 (corr-w25-fix-vspace-memory-rev):
                            // name the frame + error, re-drive the
                            // acknowledged shootdown once; only a
                            // persistent wedge keeps the page mapped
                            // (the frame is then RETAINED, never freed
                            // unproven).
                            crate::serial_println!(
                                "[SYSCALL] SYS_VSPACE_MAP_ANON: rollback unmap failed at {:#x} frame {:#x} ({:?}); retrying shootdown",
                                rv,
                                phys.as_u64(),
                                e
                            );
                            match PageTableManager::retry_vspace_shootdown(
                                caller_root,
                                VirtAddr::new(rv),
                            ) {
                                Ok(()) => {
                                    if let Err(err) = crate::mm::pmm::PMM.lock().free(phys, 0) {
                                        crate::serial_println!(
                                            "[SYSCALL] SYS_VSPACE_MAP_ANON: rollback free refused: {} {:?}",
                                            phys.as_u64(),
                                            err
                                        );
                                    }
                                }
                                Err(e) => crate::serial_println!(
                                    "[SYSCALL] SYS_VSPACE_MAP_ANON: rollback retry at {:#x} failed ({:?}); frame {:#x} RETAINED",
                                    rv,
                                    e,
                                    phys.as_u64()
                                ),
                            }
                        }
                        Err(err) => crate::serial_println!(
                                "[SYSCALL] SYS_VSPACE_MAP_ANON: rollback unmap failed at {:#x} ({:?})",
                                rv,
                                err
                            ),
                        }
                    }
                };
                let mut mapped = 0u64;
                for i in 0..num_pages {
                    let v = user_vaddr + i * PAGE_SIZE;
                    if vmm.translate(VirtAddr::new(v)).is_some() {
                        crate::serial_println!(
                            "[SYSCALL] SYS_VSPACE_MAP_ANON: vaddr already mapped"
                        );
                        rollback(mapped, &mut vmm);
                        return u64::MAX;
                    }
                    let phys = match crate::mm::pmm::PMM.lock().allocate(0) {
                        Some(p) => p,
                        None => {
                            crate::serial_println!("[SYSCALL] SYS_VSPACE_MAP_ANON: OOM");
                            rollback(mapped, &mut vmm);
                            return u64::MAX;
                        }
                    };
                    // F-22-13 (22.4c): anonymous frames must be zeroed before
                    // mapping — PMM hands out recycled frames whose stale
                    // contents would otherwise leak into the new mapping.
                    let frame_ptr = phys
                        .as_u64()
                        .checked_add(DIRECT_MAP_OFFSET)
                        .expect("phys + direct-map offset overflows")
                        as *mut u8;
                    // SAFETY: `frame_ptr` names the window/frame mapped or bounded above.
                    unsafe { core::ptr::write_bytes(frame_ptr, 0, PAGE_SIZE as usize) };
                    if let Err(map_err) = vmm.map_page(VirtAddr::new(v), phys, pte_flags) {
                        // w25-sys2-atomicity (F-SYS2-6): classify the
                        // error before touching the frame. Proven-safe
                        // classes never published a leaf to `phys`, so
                        // freeing is fine. The shootdown class (and
                        // anything unrecognized) may still be
                        // translatable on a stale remote TLB line --
                        // retain the frame and quarantine the vspace
                        // rather than free a possibly-live page.
                        if map_page_err_unproven_shootdown(map_err) {
                            let caller_gen =
                                crate::mm::vmm::vspace_generation_of(caller_root);
                            crate::mm::vmm::note_vspace_destroyed(caller_root, caller_gen);
                            crate::serial_println!(
                                "[SYSCALL] SYS_VSPACE_MAP_ANON: shootdown unproven -- frame {} retained, vspace {} quarantined: {}",
                                phys.as_u64(),
                                caller_root.as_u64(),
                                map_err
                            );
                        } else {
                            crate::serial_println!(
                                "[SYSCALL] SYS_VSPACE_MAP_ANON: map refused ({}): freeing data frame",
                                map_err
                            );
                            // Free the data frame we just allocated but couldn't map.
                            if let Err(err) = crate::mm::pmm::PMM.lock().free(phys, 0) {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_VSPACE_MAP_ANON: data-frame free refused: {} {:?}",
                                    phys.as_u64(),
                                    err
                                );
                            }
                        }
                        rollback(mapped, &mut vmm);
                        return u64::MAX;
                    }
                    mapped += 1;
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
            // F-VIRT-REV-1-1: under iommu-program the arm carries
            // CAP_SPACE ahead of the device table — the documented
            // CAP_SPACE → VIRTIO_DEVICES → SMOKE_MANAGER order the
            // DMA_UNMAP arm and the claim-release drain both follow —
            // so the verify legs' VIRTIO→SMOKE consults run under the
            // umbrella that serializes against the drain's own
            // CAP_SPACE hold (a bare VIRTIO→SMOKE nesting ABBA-deadlocks
            // the drain's SMOKE→VIRTIO).
            #[cfg(feature = "iommu-program")]
            let _cap_space = crate::cap::space::CAP_SPACE.lock();
            let mut table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
            let idx = cap.object_ref as usize;
            if idx >= crate::virtio::handoff::MAX_VIRTIO_DEVICES {
                return u64::MAX;
            }
            let entry = match table[idx].as_ref() {
                Some(e) if e.active => e,
                _ => return u64::MAX,
            };
            // F-VIRT-REV-1-4: without the PCI capability surface there
            // is no config space to program — refuse typed, never a
            // `0` that reads as armed-success. `cfg!` keeps the arm's
            // #[cfg]-block set frozen (the A-VIRT-1-5 shape DMA_UNMAP
            // carries).
            if !cfg!(feature = "pci-program") {
                crate::serial_println!(
                    "[VIRTIO] SETUP_QUEUE FAIL reason=pci-program-absent"
                );
                return u64::MAX;
            }
            #[cfg(feature = "pci-program")]
            {
                // a-sys-corr (F-SYS-1-3): door args decode through
                // try_from — never a bare `as` truncation. A ≥2¹⁶ rsi
                // or rdx refuses like the arm's other malformed-input
                // legs instead of aliasing a queue index or size;
                // queue_size is then the single canonical u16 the IOVA
                // proof and the hardware program both consume.
                let queue_idx = match u16::try_from(frame.rsi) {
                    Ok(v) => v,
                    Err(_) => return u64::MAX,
                };
                let queue_size = match u16::try_from(frame.rdx) {
                    Ok(v) => v,
                    Err(_) => return u64::MAX,
                };
                // F-VIRT-REV-1-5: the armed record is one slot per
                // device — a second queue's setup would overwrite the
                // live arm's notify offset and route every later
                // NOTIFY to the wrong doorbell. A DIFFERENT queue's arm
                // while one is live refuses typed (a same-queue
                // re-setup re-programs its own queue — record and
                // hardware enable die together on any post-enable
                // failure, F-VIRT-REV-1-3).
                if entry.queue_armed && entry.armed_queue_idx != queue_idx {
                    crate::serial_println!(
                        "[VIRTIO] SETUP_QUEUE FAIL reason=other-queue-armed"
                    );
                    return u64::MAX;
                }
                let common = match entry.device.common_cfg {
                    Some(c) => c,
                    None => {
                        // F-VIRT-REV-1-4: a registered device with no
                        // parsed common cap cannot program a queue —
                        // refuse typed, never the fallthrough `0` that
                        // read as armed-success.
                        crate::serial_println!(
                            "[VIRTIO] SETUP_QUEUE FAIL reason=no-common-cfg"
                        );
                        return u64::MAX;
                    }
                };
                // F-VIRT-1-1 — check → translate → arm, one ordering:
                // the domain consult precedes ANY BAR write/arm, and
                // every call proves translation (the once-ever
                // TRANSLATION_LOGGED latch is gone).
                #[cfg(feature = "iommu-program")]
                {
                    let domain = match entry.iommu_domain {
                        Some(d) => d,
                        None => {
                            crate::serial_println!(
                                "[PHASE4] dma translation FAIL reason=no-domain-bound"
                            );
                            return u64::MAX;
                        }
                    };
                    if let Err(err) = crate::iommu::verify_domain_translation(domain) {
                        crate::serial_println!(
                            "[PHASE4] dma translation FAIL reason=hardware-readback {:?}",
                            err
                        );
                        return u64::MAX;
                    }
                    // Per-queue proof: THIS setup's three ring EXTENTS
                    // each resolve present non-identity leaves on every
                    // page (F-VIRT-REV-1-2 — the spans derive from the
                    // same driver-supplied queue_size the program
                    // consumes: desc 16·q, avail 6+2·q, used 6+8·q).
                    for (iova, len) in [
                        (frame.r10, 16u64.saturating_mul(u64::from(queue_size))),
                        (frame.r8, 6u64.saturating_add(2u64.saturating_mul(u64::from(queue_size)))),
                        (frame.r9, 6u64.saturating_add(8u64.saturating_mul(u64::from(queue_size)))),
                    ] {
                        if let Err(err) =
                            crate::iommu::verify_iova_translation(domain, iova, len)
                        {
                            crate::serial_println!(
                                "[PHASE4] dma translation FAIL reason=queue-iova-untranslated {:?} iova={:#x} len={:#x}",
                                err,
                                iova,
                                len
                            );
                            return u64::MAX;
                        }
                    }
                    crate::serial_println!("[PHASE4] dma translation verified (IOVA != HPA)");
                }
                #[cfg(not(feature = "iommu-program"))]
                {
                    crate::serial_println!(
                        "[PHASE4] dma translation FAIL reason=iommu-gate-absent"
                    );
                    return u64::MAX;
                }
                // Every write bounded by the granted window
                // (`bar_len`, F-VIRT-1-2).
                let queue_notify_off = match crate::virtio::transport::mmio::setup_queue(
                    entry.bar_phys,
                    common.offset,
                    queue_idx,
                    queue_size,
                    frame.r10,
                    frame.r8,
                    frame.r9,
                    entry.bar_len,
                ) {
                    Ok(off) => off,
                    Err(_) => {
                        // Nothing stays armed on a refused setup —
                        // queue_enable is the last write; a partial
                        // program unwinds the enable best-effort.
                        let _ = crate::virtio::transport::mmio::write_bar16(
                            entry.bar_phys,
                            common.offset + 28,
                            0,
                            entry.bar_len,
                        );
                        // F-VIRT-REV-1-3: the armed record dies with
                        // the hardware enable — a failed re-setup never
                        // leaves a stale armed tuple for NOTIFY or the
                        // drain's provability read.
                        if let Some(e) = table[idx].as_mut() {
                            e.queue_armed = false;
                            e.queue_notify_offset = None;
                            e.armed_queue_idx = 0;
                        }
                        return u64::MAX;
                    }
                };
                let notify_off = match entry.device.compute_notify_offset(queue_notify_off) {
                    Ok((bar, off)) => {
                        // The cap's BAR index is honored — a notify
                        // cap naming a BAR other than the granted
                        // (common-cfg) one refuses typed; and the
                        // doorbell must land inside the grant
                        // (F-VIRT-1-2).
                        if bar != common.bar
                            || off
                                .checked_add(2)
                                .map_or(true, |end| end > entry.bar_len)
                        {
                            let _ = crate::virtio::transport::mmio::write_bar16(
                                entry.bar_phys,
                                common.offset + 28,
                                0,
                                entry.bar_len,
                            );
                            // F-VIRT-REV-1-3: record dies with enable.
                            if let Some(e) = table[idx].as_mut() {
                                e.queue_armed = false;
                                e.queue_notify_offset = None;
                                e.armed_queue_idx = 0;
                            }
                            return u64::MAX;
                        }
                        off
                    }
                    Err(_) => {
                        let _ = crate::virtio::transport::mmio::write_bar16(
                            entry.bar_phys,
                            common.offset + 28,
                            0,
                            entry.bar_len,
                        );
                        // F-VIRT-REV-1-3: record dies with enable.
                        if let Some(e) = table[idx].as_mut() {
                            e.queue_armed = false;
                            e.queue_notify_offset = None;
                            e.armed_queue_idx = 0;
                        }
                        return u64::MAX;
                    }
                };
                drop(table);
                return setup_queue_epilogue(cap.object_ref, notify_off, queue_idx);
            }
            0
        }
        #[cfg(feature = "virtio")]
        SYS_VIRTIO_NOTIFY => {
            let cap = match lookup_typed_cptr(frame.rdi, CapType::VirtioDevice, CapRights::WRITE) {
                Ok(c) => c,
                Err(_) => return u64::MAX,
            };
            let table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
            let idx = cap.object_ref as usize;
            if idx >= crate::virtio::handoff::MAX_VIRTIO_DEVICES {
                return u64::MAX;
            }
            let entry = match table[idx].as_ref() {
                Some(e) if e.active => e,
                _ => return u64::MAX,
            };
            // F-VIRT-REV-1-4: typed refusal when the PCI surface is
            // compiled out — `cfg!` keeps the arm's #[cfg]-block set
            // frozen (the cfg'd `0` tail below is unreachable on this
            // build).
            if !cfg!(feature = "pci-program") {
                crate::serial_println!("[VIRTIO] NOTIFY FAIL reason=pci-program-absent");
                return u64::MAX;
            }
            #[cfg(feature = "pci-program")]
            {
                // a-sys-corr (F-SYS-1-3): the queue index decodes via
                // try_from — a ≥2¹⁶ rsi refuses instead of truncating
                // into an alias of the armed queue's doorbell.
                let queue_idx = match u16::try_from(frame.rsi) {
                    Ok(v) => v,
                    Err(_) => return u64::MAX,
                };
                // F-VIRT-REV-1-6/-5: the door serves the ARMED record —
                // `disarm_queue_for_bdf` clears `queue_armed` while the
                // offset stamp survives for the drain's own probe, so
                // this door closes on the record's own bit; and the
                // single-slot record names only its armed queue (a rsi
                // naming another queue would ring the wrong doorbell —
                // refuse, never misroute).
                if !entry.queue_armed || entry.armed_queue_idx != queue_idx {
                    return u64::MAX;
                }
                let off = match entry.queue_notify_offset {
                    Some(off) => off,
                    None => return u64::MAX,
                };
                if crate::virtio::transport::mmio::notify_queue(
                    entry.bar_phys,
                    off,
                    queue_idx,
                    entry.bar_len,
                )
                .is_ok()
                {
                    return 0;
                }
                return u64::MAX;
            }
            #[cfg(not(feature = "pci-program"))]
            0
        }
        #[cfg(feature = "virtio")]
        SYS_VIRTIO_READ_ISR => {
            let cap = match lookup_typed_cptr(frame.rdi, CapType::VirtioDevice, CapRights::READ) {
                Ok(c) => c,
                Err(_) => return u64::MAX,
            };
            if cap.object_ref as usize >= crate::virtio::handoff::MAX_VIRTIO_DEVICES {
                return u64::MAX;
            }
            // Copy the hardware facts out under the table lock and release it
            // before accessing the handoff table again; the spin mutex is
            // non-reentrant.
            let (bar_phys, isr_off, bar_len) = {
                let table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
                match table[cap.object_ref as usize].as_ref() {
                    Some(e) if e.active => match e.device.isr_cfg {
                        Some(isr) => (e.bar_phys, isr.offset, e.bar_len),
                        // a-sys-corr (F-SYS-1-4): a device with no
                        // parsed ISR cap cannot answer — this arm
                        // joins the F-VIRT-REV-1-4 sweep: typed
                        // refusal, never a `0` that reads as a clean
                        // ISR byte.
                        _ => return u64::MAX,
                    },
                    _ => return u64::MAX,
                }
            };
            // F-VIRT-REV-1-4: with the PCI surface compiled out there is
            // no ISR register to read — refuse typed, never a `0` that
            // reads as a clean ISR byte. `cfg!` keeps the arm's
            // #[cfg]-block set frozen.
            if !cfg!(feature = "pci-program") {
                crate::serial_println!("[VIRTIO] READ_ISR FAIL reason=pci-program-absent");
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
                return match crate::virtio::transport::mmio::read_isr_status(
                    bar_phys, isr_off, bar_len,
                ) {
                    Ok(v) => v as u64,
                    Err(_) => u64::MAX,
                };
            }
            0
        }
        #[cfg(feature = "virtio")]
        SYS_VIRTIO_GET_STATUS => {
            let cap = match lookup_typed_cptr(frame.rdi, CapType::VirtioDevice, CapRights::READ) {
                Ok(c) => c,
                Err(_) => return u64::MAX,
            };
            let table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
            let idx = cap.object_ref as usize;
            if idx >= crate::virtio::handoff::MAX_VIRTIO_DEVICES {
                return u64::MAX;
            }
            let entry = match table[idx].as_ref() {
                Some(e) if e.active => e,
                _ => return u64::MAX,
            };
            // F-VIRT-REV-1-4: refuse typed when the PCI surface is
            // compiled out — `cfg!` keeps the arm's #[cfg]-block set
            // frozen (the `0` tail is unreachable on this build).
            if !cfg!(feature = "pci-program") {
                crate::serial_println!(
                    "[VIRTIO] GET_STATUS FAIL reason=pci-program-absent"
                );
                return u64::MAX;
            }
            #[cfg(feature = "pci-program")]
            {
                // F-VIRT-REV-1-4: a device with no parsed common cap
                // cannot answer status — typed refusal, never the
                // fallthrough `0` that read as a clean status byte.
                let common = match entry.device.common_cfg {
                    Some(c) => c,
                    None => return u64::MAX,
                };
                return match crate::virtio::transport::mmio::get_device_status(
                    entry.bar_phys,
                    common.offset,
                    entry.bar_len,
                ) {
                    Ok(v) => v as u64,
                    Err(_) => u64::MAX,
                };
            }
            0
        }
        #[cfg(feature = "virtio")]
        SYS_VIRTIO_SET_STATUS => {
            let cap = match lookup_typed_cptr(frame.rdi, CapType::VirtioDevice, CapRights::WRITE) {
                Ok(c) => c,
                Err(_) => return u64::MAX,
            };
            let table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
            let idx = cap.object_ref as usize;
            if idx >= crate::virtio::handoff::MAX_VIRTIO_DEVICES {
                return u64::MAX;
            }
            let entry = match table[idx].as_ref() {
                Some(e) if e.active => e,
                _ => return u64::MAX,
            };
            // F-VIRT-REV-1-4: refuse typed when the PCI surface is
            // compiled out — `cfg!` keeps the arm's #[cfg]-block set
            // frozen (the `0` tail is unreachable on this build).
            if !cfg!(feature = "pci-program") {
                crate::serial_println!(
                    "[VIRTIO] SET_STATUS FAIL reason=pci-program-absent"
                );
                return u64::MAX;
            }
            #[cfg(feature = "pci-program")]
            {
                // F-VIRT-REV-1-4: a device with no parsed common cap
                // cannot take a status write — typed refusal, never the
                // fallthrough `0` that read as a successful write.
                let common = match entry.device.common_cfg {
                    Some(c) => c,
                    None => return u64::MAX,
                };
                {
                    // Feature negotiation must precede DRIVER_OK: a modern
                    // (disable-legacy) device refuses to process queues until
                    // VIRTIO_F_VERSION_1 is acknowledged, and behind the
                    // intel-iommu the device also advertises
                    // VIRTIO_F_IOMMU_PLATFORM, which the driver must accept
                    // for its DMA to be translated. Accept only VERSION_1 and
                    // IOMMU_PLATFORM: in particular, accepting RING_PACKED
                    // while supplying split-ring geometry prevents completion.
                    // FEATURES_OK is added on the same write.
                    // a-sys-corr (F-SYS-1-3): the status byte decodes
                    // via try_from — a ≥2⁸ rsi refuses instead of
                    // truncating into a device-reset write the caller
                    // never encoded.
                    let status = match u8::try_from(frame.rsi) {
                        Ok(v) => v,
                        Err(_) => return u64::MAX,
                    };
                    // Negotiation leg (any call carrying DRIVER_OK or
                    // FEATURES_OK): write the acknowledged features, then
                    // FEATURES_OK WITHOUT DRIVER_OK, re-read the echo (the
                    // §3.1.1 round-trip — the device may clear FEATURES_OK
                    // on an unsupported feature word), and only then
                    // raise the requested byte (F-VIRT-1-6).
                    if status & (0x04 | 0x08) != 0 {
                        let feats = match crate::virtio::transport::mmio::read_device_features(
                            entry.bar_phys,
                            common.offset,
                            entry.bar_len,
                        ) {
                            Ok(v) => v,
                            Err(_) => return u64::MAX,
                        };
                        let supported = feats & ((1u64 << 32) | (1u64 << 33));
                        if supported & (1u64 << 32) == 0 {
                            return u64::MAX;
                        }
                        if crate::virtio::transport::mmio::write_driver_features(
                            entry.bar_phys,
                            common.offset,
                            supported,
                            entry.bar_len,
                        )
                        .is_err()
                        {
                            return u64::MAX;
                        }
                        if crate::virtio::transport::mmio::set_device_status(
                            entry.bar_phys,
                            common.offset,
                            (status & !0x04) | 0x08,
                            entry.bar_len,
                        )
                        .is_err()
                        {
                            return u64::MAX;
                        }
                        let echo = match crate::virtio::transport::mmio::get_device_status(
                            entry.bar_phys,
                            common.offset,
                            entry.bar_len,
                        ) {
                            Ok(s) => s,
                            Err(_) => return u64::MAX,
                        };
                        if echo & 0x08 == 0 {
                            crate::serial_println!(
                                "[VIRTIO] SET_STATUS FAIL reason=features-ok-not-set echoed={:#x}",
                                echo
                            );
                            return u64::MAX; // device refused the feature word
                        }
                        if crate::virtio::transport::mmio::set_device_status(
                            entry.bar_phys,
                            common.offset,
                            status | 0x08,
                            entry.bar_len,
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
                        entry.bar_len,
                    )
                    .is_err()
                    {
                        return u64::MAX;
                    }
                    return 0;
                }
            }
            0
        }
        #[cfg(feature = "virtio")]
        SYS_VIRTIO_DMA_MAP => {
            let cap = match lookup_typed_cptr(frame.rdi, CapType::VirtioDevice, CapRights::WRITE) {
                Ok(c) => c,
                Err(_) => return u64::MAX,
            };
            let table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
            let idx = cap.object_ref as usize;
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
            if entry.authority.authorize(vaddr, len, perms).is_err() {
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
                Err(_) => return u64::MAX,
            };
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
            let cap = match lookup_typed_cptr(frame.rdi, CapType::VirtioDevice, CapRights::WRITE) {
                Ok(c) => c,
                Err(_) => return u64::MAX,
            };
            // F-39-2-A: under iommu-program the arm carries CAP_SPACE
            // ahead of the device table — the established
            // CAP_SPACE → VIRTIO_DEVICES → SMOKE_MANAGER order — so
            // the SLPT record's frame retention and the window record
            // retire in one hold (the bookkeeping halves die together).
            #[cfg(feature = "iommu-program")]
            let mut space = crate::cap::space::CAP_SPACE.lock();
            let mut table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
            let idx = cap.object_ref as usize;
            if idx >= crate::virtio::handoff::MAX_VIRTIO_DEVICES {
                return u64::MAX;
            }
            let entry = match table[idx].as_ref() {
                Some(e) if e.active => e,
                _ => return u64::MAX,
            };
            if !entry.active {
                return u64::MAX;
            }
            let iova = frame.rsi;
            let len = frame.rdx;
            if !cfg!(feature = "iommu-program") {
                // A-VIRT-1-5: without the IOMMU gate there is nothing to
                // unmap from — refuse typed, never silently succeed.
                // `cfg!` keeps the arm's #[cfg]-block set frozen.
                crate::serial_println!("[SYSCALL] DMA_UNMAP FAIL reason=iommu-gate-absent");
                return u64::MAX;
            }
            #[cfg(feature = "iommu-program")]
            {
                match table[idx].as_ref().and_then(|e| e.iommu_domain) {
                    Some(domain) => {
                        let removed = match crate::iommu::unmap_domain_iova(
                            domain,
                            crate::iommu::Iova(iova),
                            len,
                        ) {
                            Ok(removed) => removed,
                            Err(_) => return u64::MAX,
                        };
                        // 24.8d (25.5 deferral): scope the epilogue
                        // flush to the unmapped domain's DID — the
                        // domain-less global wrapper was redundant but
                        // correct; the domain-scoped plan is tighter.
                        // F-DMA-3 (audit-dma-1): this invalidate is
                        // redundant — `unmap_domain_iova` already
                        // cleared the leaf, published the scoped
                        // invalidation, and removed the record above.
                        // A failure here must not wedge the
                        // bookkeeping halves: the translation is
                        // already dead and the record already
                        // consumed, so an early return would strand
                        // positive retention with no path back (the
                        // record that could release it is gone).
                        // Residue is serial-logged, never discarded,
                        // and the drain below always runs.
                        if let Err(err) = crate::iommu::flush_iotlb_domain(domain) {
                            crate::serial_println!(
                                "[SYSCALL] DMA_UNMAP redundant invalidate residue: {:?} domain={:?}",
                                err,
                                domain
                            );
                        }
                        // F-39-2-A: the two bookkeeping halves retire
                        // in this same hold — the retired SLPT record's
                        // frame retention (keyed on the record's own
                        // hpa, so a non-windowed mapping still frees
                        // its frames) and the window record below. A
                        // hardware-unmapped range with no recorded
                        // mapping releases nothing.
                        if let Some(m) = removed {
                            space.dma_release_phys_range(m.hpa.0, m.len);
                        }
                        // 41-corr (F-40-1-5): the unmap that just
                        // succeeded invalidated this device's recorded
                        // window — retire the stale `entry.window`
                        // inside the same table hold (the record's
                        // lifecycle completing under the same authority
                        // that registered it). A failed unmap returns
                        // before this and keeps the window live, and
                        // the record with it; the redundant invalidate
                        // above no longer gates the drain (F-DMA-3).
                        if let Some(e) = table[idx].as_mut() {
                            e.clear_window_on_unmap(iova, len);
                        }
                    }
                    None => return u64::MAX,
                }
            }
            0
        }
        #[cfg(feature = "virtio")]
        crate::syscall::abi::SYS_VIRTIO_BIND => {
            // RDI = destination CNode CPtr (caller-owned), RSI = slot,
            // R10 = device handle. Rights are fixed by policy (RW+GRANT+REVOKE).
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
                root.object_handle(),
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
        #[cfg(all(feature = "virtio", feature = "pci-program"))]
        crate::syscall::abi::SYS_VIRTIO_ROUNDTRIP_RESULT => virtio_roundtrip_result(frame),
        crate::syscall::abi::SYS_VM_CREATE => {
            // RDI = authority CPtr (Authority cap, WRITE, grant class
            // VM_HOSTING — R0.8 §6 / R0_E1 row 50),
            // RSI = destination CNode CPtr, RDX = destination slot,
            // R10 = backend hint (0=auto, 1=VMX, 2=SVM).
            // RAX (out) = backend kind (1|2) or MAX. Fail-closed: a
            // probe/provision/authority failure creates nothing.
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_handle(),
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
                Ok(r) => r.object_handle(),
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
                Ok(r) => r.object_handle(),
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
                Ok(r) => r.object_handle(),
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
                    if let crate::vm::VmmError::OutOfMemory(kind) = err {
                        crate::serial_println!("[VM] SYS_GMEM_MAP: {} ({})", err.as_str(), kind);
                    } else {
                        crate::serial_println!("[VM] SYS_GMEM_MAP: {}", err.as_str());
                    }
                    err.as_return_code()
                }
            }
        }
        crate::syscall::abi::SYS_GMEM_MAP_IOMEM => {
            // A-32-1 (row 74): RDI = GuestMemory CPtr (WRITE), RSI =
            // IoMem CPtr (WRITE), RDX = gpa, R10 = perms
            // (READ|WRITE — EXEC refused). UC leaf (PWT|PCD).
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_handle(),
                Err(_) => return u64::MAX,
            };
            let perms = match crate::vm::gmap_perms_from_bits(frame.r10) {
                Ok(p) => p,
                Err(err) => {
                    crate::serial_println!("[VM] SYS_GMEM_MAP_IOMEM: {}", err.as_str());
                    return err.as_return_code();
                }
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.gmem_map_iomem(caller_root, frame.rdi, frame.rsi, frame.rdx, perms) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[VM] SYS_GMEM_MAP_IOMEM: {}", err.as_str());
                    err.as_return_code()
                }
            }
        }
        crate::syscall::abi::SYS_GMEM_UNMAP => {
            // RDI = GuestMemory CPtr (WRITE), RSI = GPA.
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_handle(),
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
                Ok(r) => r.object_handle(),
                Err(_) => return u64::MAX,
            };
            // a-sys-corr (F-SYS-1-3): the vector decodes via try_from —
            // a >0xFF rsi refuses typed instead of aliasing vector N.
            let vector = match u8::try_from(frame.rsi) {
                Ok(v) => v,
                Err(_) => return crate::vm::VmmError::InvalidVector.as_return_code(),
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
                Ok(r) => r.object_handle(),
                Err(_) => return u64::MAX,
            };
            // a-sys-corr (F-SYS-1-3): MSR index + flags decode via
            // try_from — a ≥2³²/≥2⁸ arg refuses typed instead of
            // aliasing a different intercept.
            let msr = match u32::try_from(frame.rsi) {
                Ok(v) => v,
                Err(_) => return crate::vm::VmmError::InvalidMsr.as_return_code(),
            };
            let flags = match u8::try_from(frame.rdx) {
                Ok(v) => v,
                Err(_) => return crate::vm::VmmError::InvalidMsr.as_return_code(),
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
                Ok(r) => r.object_handle(),
                Err(_) => return u64::MAX,
            };
            // a-sys-corr (F-SYS-1-3): port + flags decode via
            // try_from — a ≥2¹⁶/≥2⁸ arg refuses typed instead of
            // aliasing a different intercept.
            let port = match u16::try_from(frame.rsi) {
                Ok(v) => v,
                Err(_) => return crate::vm::VmmError::InvalidPort.as_return_code(),
            };
            let flags = match u8::try_from(frame.rdx) {
                Ok(v) => v,
                Err(_) => return crate::vm::VmmError::InvalidPort.as_return_code(),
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
                Ok(r) => r.object_handle(),
                Err(_) => return u64::MAX,
            };
            let runner = match crate::sched::scheduler::current_thread_idx() {
                Some(idx) => idx,
                None => {
                    crate::serial_println!("[VM] SYS_VCPU_RUN: no current thread");
                    return u64::MAX;
                }
            };
            let cpu_index = crate::mm::tlb::current_cpu_index();
            // F-VMM-1-4: the run-CPU/flush masks are u64 and
            // `resident_cpu`/`Entered{cpu}` are u8 — a raw APIC-ID
            // index ≥64 would truncate and mis-shift (1u64<<64 is a
            // debug panic / release masked shift recording the WRONG
            // cpu into the §9.5 flush set). Refuse typed before the
            // cast — the `cpu_bit`-style bound shape in mm/tlb.rs.
            if cpu_index >= 64 {
                return crate::vm::VmmError::UnsupportedBackendFeature(
                    "vcpu run: cpu index exceeds the 64-bit cpu mask",
                )
                .as_return_code();
            }
            let cpu = cpu_index as u8;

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
            // SAFETY: callee contract -- `ctx` names the cap-pinned live vcpu/vm/gmem resolved by `vcpu_run_prepare`; `CAP_SPACE` released above.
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
                Ok(r) => r.object_handle(),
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
        crate::syscall::abi::SYS_VCPU_KICK => {
            // A-36-1 (row 76): the async vCPU interrupt door.  Latch the
            // kick flag; a resident vCPU takes the kick IPI so the armed
            // INTR intercept forces the in-flight `vmrun` out
            // (DQ-36-1(a)); a parked one consumes at next entry.  The
            // consuming run reports `VCPU_RUN_EXIT_KICK` (16), never a
            // host-vector `ExternalInterrupt` (DQ-36-2(a)).  Returns on
            // latch+IPI — no latency bound; a repeat kick coalesces
            // (P36-R2).  Requires `WRITE` on the `Vcpu` cap.
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_handle(),
                Err(_) => return u64::MAX,
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.vcpu_kick(caller_root, frame.rdi) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[VM] SYS_VCPU_KICK: {}", err.as_str());
                    err.as_return_code()
                }
            }
        }
        crate::syscall::abi::SYS_GMEM_MAP_RANGE => {
            // A-30-2 (row 73) — bulk guest-RAM map over a caller-owned
            // window CNode.  RDI = gmem CPtr (WRITE), RSI = window CNode
            // CPtr (WRITE), RDX = gpa base, R10 = perms, R8 = page
            // count, R9 = window slot base; RAX = 0 or the typed
            // SYS_ERR_VM_* code with a serial line; on success RDX =
            // pages committed (the maximal contiguous prefix run — the
            // caller re-issues at slot_base += ret to cover the rest).
            // Each call commits at most one interval-compact tracker
            // entry (P30-R5 / DQ-30-5(a)).  A-D1-9: a head slot holding
            // a 2 MiB / 1 GiB Frame cap IS the whole commit — one
            // 512- / 262144-page leaf interval; the arm lives inside
            // gmem_map_range (cap/space.rs), this arm's wire shape is
            // unchanged.
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_handle(),
                Err(_) => return u64::MAX,
            };
            // a-sys-corr (F-SYS-1-3): perms decode through
            // gmap_perms_from_bits like the GMEM_MAP/GMEM_MAP_IOMEM
            // siblings — reserved bits refuse typed instead of
            // truncating to a narrower grant.
            let perms = match crate::vm::gmap_perms_from_bits(frame.r10) {
                Ok(p) => p,
                Err(err) => {
                    crate::serial_println!("[VM] SYS_GMEM_MAP_RANGE: {}", err.as_str());
                    return err.as_return_code();
                }
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.gmem_map_range(
                caller_root,
                frame.rdi,
                frame.rsi,
                frame.rdx,
                frame.r8,
                frame.r9,
                perms,
            ) {
                Ok(pages) => {
                    frame.rdx = pages;
                    0
                }
                Err(err) => {
                    crate::serial_println!("[VM] SYS_GMEM_MAP_RANGE: {}", err.as_str());
                    err.as_return_code()
                }
            }
        }
        crate::syscall::abi::SYS_VCPU_REGS => {
            // A-29-1 (row 71) — the VMM register door.  RDI = vcpu CPtr
            // (WRITE), RSI = op (VCPU_REGS_OP_*), RDX = reg_id
            // (VCPU_REG_*; ignored by SET_RIP/READ_NRIP), R10 = value
            // (WRITE/SET_RIP).  On success RAX=0 and RDX carries the
            // read value for READ/READ_NRIP.  Scalars in, scalars out —
            // no user pointer crosses the boundary (P30-R4 / DQ-30-2).
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_handle(),
                Err(_) => return u64::MAX,
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.vcpu_regs(caller_root, frame.rdi, frame.rsi, frame.rdx, frame.r10) {
                Ok(value) => {
                    frame.rdx = value;
                    0
                }
                Err(err) => {
                    crate::serial_println!("[VM] SYS_VCPU_REGS: {}", err.as_str());
                    err.as_return_code()
                }
            }
        }
        crate::syscall::abi::SYS_VCPU_SREGS => {
            // A-30-1 (row 72) — the VMM segment door. Same scalar map as
            // row 71: RDI = vcpu CPtr (WRITE), RSI = op
            // (VCPU_SREGS_OP_*), RDX = sreg_id (VCPU_SREG_*), R10 =
            // value (op 1). On success RAX=0 and RDX carries the read
            // value for READ. Scalars only — no user pointer (P30-R4 /
            // DQ-30-2).
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_handle(),
                Err(_) => return u64::MAX,
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.vcpu_sregs(caller_root, frame.rdi, frame.rsi, frame.rdx, frame.r10) {
                Ok(value) => {
                    frame.rdx = value;
                    0
                }
                Err(err) => {
                    crate::serial_println!("[VM] SYS_VCPU_SREGS: {}", err.as_str());
                    err.as_return_code()
                }
            }
        }
        crate::syscall::abi::SYS_DMA_DOMAIN_CREATE => {
            // R0_E1 row 60 / R0.8 §6: RDI = authority CPtr — an Authority
            // cap (WRITE) with grant class DEVICE_DMA or VM_HOSTING, or a
            // Vm cap (WRITE) per the ratified row —
            // RSI = destination CNode CPtr, RDX = slot.
            // RAX (out) = 1-based DmaDomain object id / MAX.
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_handle(),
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
                Ok(r) => r.object_handle(),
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
                Ok(r) => r.object_handle(),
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
                Ok(r) => r.object_handle(),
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
                Ok(r) => r.object_handle(),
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
                Ok(r) => r.object_handle(),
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
                Ok(r) => r.object_handle(),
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
        crate::syscall::abi::SYS_DMA_RESERVED_67
        | crate::syscall::abi::SYS_DMA_RESERVED_68
        | crate::syscall::abi::SYS_DMA_RESERVED_69 => {
            crate::serial_println!(
                "[DMA] syscall {} not implemented in this step",
                syscall_num
            );
            crate::syscall::abi::SYS_ERR_DMA_UNSUPPORTED
        }
        // a-shared-corr (F-SHARED-1-2): declared-but-unimplemented
        // device rows refuse typed — same claim ⇒ same shape as the
        // 67..=69 reserved arm, never the `_` tail's untyped `u64::MAX`.
        // Re-aim (A-30-1): row 72 left the alternation — its sregs
        // door armed it at the first K-capable phase. Re-aim (A-D1-3):
        // row 79 left it too — the dma-bind door armed it. Re-aim
        // (A-D1-4): row 78 left as well — the SharedFrame protect
        // door armed it; the 78|79 alternation is now empty, so the
        // reserved arm is removed outright.
        crate::syscall::abi::SYS_DEVICE_CLAIM => {
            // R0.8 §2 / R0_E1 §3.7 row 70:
            //   RDI = packed target (ns<<56 | reserved<<48 | id)
            //   RSI = target CNode cptr (caller-addressed)
            //   RDX = base slot (window start)
            //   R10 = access (0=Exclusive, 1=Shared→Exclusive)
            //   R8  = anchor slot in the caller's root CNode
            //   R9, R12–R15 reserved-zero; R11 is architecturally
            //   clobbered at `syscall` entry (holds the RFLAGS image)
            //   and never captured by the frame — vacuous here.
            // Out: RAX=0, RDX=claim_generation.
            if frame.r9 != 0
                || frame.r12 != 0
                || frame.r13 != 0
                || frame.r14 != 0
                || frame.r15 != 0
            {
                return crate::syscall::abi::SYS_ERR_CLAIM_INVALID;
            }
            let caller_root = match current_cspace_root() {
                Ok(root) => root,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_DEVICE_CLAIM: {}", err);
                    return u64::MAX;
                }
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.device_claim(
                &caller_root,
                frame.rdi,
                frame.rsi,
                frame.rdx,
                frame.r10,
                frame.r8,
            ) {
                Ok(generation) => {
                    frame.rdx = generation as u64;
                    0
                }
                Err(err) => err.as_return_code(),
            }
        }
        crate::syscall::abi::SYS_INTERRUPT_MSI_BIND => {
            // A-36-2 (row 77): RDI = device handle cptr, RSI = MSI/MSI-X
            // table index, RDX = Notification cptr, R10 = badge,
            // R9 = destination slot for the minted Interrupt cap.
            // Out on success: RAX=0, RDX = remappable message address,
            // R8 = message data.
            //
            // Reap BEFORE the CAP_SPACE hold — the reap takes CAP_SPACE
            // internally via `cap_still_live` (the SYS_INTERRUPT_BIND
            // ordering verbatim; a reap inside the hold deadlocks).
            for dead_irq in abi::reap_dead_bound_interrupts() {
                crate::serial_println!(
                    "[SYSCALL] SYS_INTERRUPT_MSI_BIND: reaping dead binding on {}",
                    dead_irq
                );
                #[cfg(target_os = "none")]
                // F-E2E-SVC-2: the line is shared across bindings — mask
                // only once no live binding remains on it.
                if dead_irq < crate::arch::x86_64::ioapic::MAX_IRQ_LINE
                    && !abi::irq_line_still_bound(dead_irq)
                {
                    let _ = crate::arch::x86_64::ioapic::mask(dead_irq);
                }
            }
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_handle(),
                Err(_) => return u64::MAX,
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.interrupt_msi_bind(
                caller_root,
                frame.rdi,
                frame.rsi,
                frame.rdx,
                frame.r10,
                frame.r9,
            ) {
                Ok(outcome) => {
                    frame.rdx = u64::from(outcome.message_addr);
                    frame.r8 = u64::from(outcome.message_data);
                    0
                }
                Err(err) => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_INTERRUPT_MSI_BIND: {:?}",
                        err
                    );
                    err.as_return_code()
                }
            }
        }
        crate::syscall::abi::SYS_DEVICE_CFG => {
            // A-32-4 (row 75): RDI = device CPtr (claim-minted handle —
            // working VIRTIO_DEVICES index or tagged-inert packed
            // target), RSI = dword-aligned offset <0x1000, RDX = dir
            // (0=read, 1=write), R10 = value. Out: RAX=0 and RDX = the
            // read dword (dir 0); writes are masked to PCI_COMMAND
            // IO|MEM|BME|INTX_DISABLE.
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_handle(),
                Err(_) => return u64::MAX,
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.device_cfg(caller_root, frame.rdi, frame.rsi, frame.rdx, frame.r10) {
                Ok(dword) => {
                    frame.rdx = dword;
                    0
                }
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_DEVICE_CFG: {:?}", err);
                    err.as_return_code()
                }
            }
        }
        abi::SYS_TCB_EXIT_STATUS => {
            // ADR-0013: RDI = TCB CPtr (READ right) whose binding —
            // live or dead — records the (idx, generation) pair. The
            // death-sweep unbinds bound_thread() but leaves the dead
            // breadcrumb, so a post-reap read still authenticates the
            // holder; a re-bound object clears it (bind_thread), so a
            // recycled object can never name its previous thread.
            // take_exit_status is generation-exact and consumes the
            // record (reap-once): a second read, a foreign cap, an
            // unbound object, or a live thread all return MAX.
            let tcb_cap = match lookup_typed_cptr(frame.rdi, CapType::Tcb, CapRights::READ)
            {
                Ok(cap) => cap,
                Err(_) => return u64::MAX,
            };
            match crate::cap::space::with_tcb_object_mut(&tcb_cap, |tcb_obj| {
                tcb_obj.bound_thread().or(tcb_obj.dead_thread())
            }) {
                Some(Some((idx, tcb_gen))) => {
                    scheduler::take_exit_status(idx, tcb_gen).unwrap_or(u64::MAX)
                }
                _ => u64::MAX,
            }
        }
        abi::SYS_SHAREDFRAME_DERIVE => {
            // A-D1-1/A-D1-6: RDI = GuestMemory or SharedFrame CPtr
            // (GRANT), RSI = dest CNode CPtr, RDX = dest slot,
            // R10 = gpa_base, R9 = len_pages. Mint a GPA-scoped
            // SharedFrame window cap as a CDT child of the source
            // cap; a SharedFrame source confines the child window
            // inside the parent's span and re-binds its gmem.
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_SHAREDFRAME_DERIVE: {}", err);
                    return u64::MAX;
                }
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.sharedframe_derive(
                caller_root,
                frame.rdi,
                frame.rsi,
                frame.rdx as usize,
                frame.r10,
                frame.r9,
            ) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_SHAREDFRAME_DERIVE: {:?}", err);
                    err.as_return_code()
                }
            }
        }
        abi::SYS_SHAREDFRAME_MAP => {
            // A-D1-1: RDI = SharedFrame CPtr (READ; +WRITE when the
            // install maps writable), RSI = target VSpace PML4 phys
            // (0 = caller's own), RDX = user vaddr, R10 = map flags,
            // R9 = page index inside the window. Decode the vspace arg
            // BEFORE the object hold — the decoder takes CAP_SPACE
            // itself (the MAP_FRAME split verbatim).
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_SHAREDFRAME_MAP: {}", err);
                    return u64::MAX;
                }
            };
            let target_vspace = if frame.rsi == 0 {
                match scheduler::current_thread_idx() {
                    Some(idx) => match scheduler::with_tcb_mut(idx, |tcb| tcb.vspace_root) {
                        Some(root) if root != PhysAddr::ZERO => root,
                        _ => {
                            crate::serial_println!(
                                "[SYSCALL] SYS_SHAREDFRAME_MAP: caller has no VSpace root"
                            );
                            return u64::MAX;
                        }
                    },
                    None => {
                        crate::serial_println!(
                            "[SYSCALL] SYS_SHAREDFRAME_MAP: no current thread"
                        );
                        return u64::MAX;
                    }
                }
            } else {
                match decode_vspace_root_for_caller(frame.rsi, caller_root) {
                    Ok(v) => v,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_SHAREDFRAME_MAP: {}", err);
                        return u64::MAX;
                    }
                }
            };
            let user_vaddr = frame.rdx;
            if user_vaddr == 0 || user_vaddr > USER_CANONICAL_TOP || user_vaddr >= DIRECT_MAP_OFFSET {
                crate::serial_println!("[SYSCALL] SYS_SHAREDFRAME_MAP: vaddr outside user range");
                return u64::MAX;
            }
            if (user_vaddr & 0xFFF) != 0 {
                crate::serial_println!("[SYSCALL] SYS_SHAREDFRAME_MAP: vaddr not page-aligned");
                return u64::MAX;
            }
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.sharedframe_map(
                caller_root,
                frame.rdi,
                target_vspace,
                user_vaddr,
                frame.r9,
                frame.r10,
            ) {
                Ok(hpa) => {
                    frame.rdx = hpa;
                    0
                }
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_SHAREDFRAME_MAP: {:?}", err);
                    err.as_return_code()
                }
            }
        }
        abi::SYS_SHAREDFRAME_UNMAP => {
            // A-D1-1: RDI = SharedFrame CPtr — owner+WRITE sweeps every
            // install; non-owner+REVOKE sweeps only its own root's
            // installs. Idempotent; RDX = installs removed.
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_SHAREDFRAME_UNMAP: {}", err);
                    return u64::MAX;
                }
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.sharedframe_unmap(caller_root, frame.rdi) {
                Ok(removed) => {
                    frame.rdx = removed;
                    0
                }
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_SHAREDFRAME_UNMAP: {:?}", err);
                    err.as_return_code()
                }
            }
        }
        abi::SYS_SHAREDFRAME_DMA_BIND => {
            // A-D1-3: RDI = SharedFrame CPtr (WRITE), RSI = DmaDomain
            // CPtr (WRITE) — bind the window into the domain; its
            // SYS_SHAREDFRAME_MAP installs then plant domain-side
            // DmaMapping rows (iova = installed GPA, R|W), released by
            // the window's unmap/destroy cascades. A-D1-10: RDX =
            // bind_perms — the domain-visibility rights word (0 =
            // unrestricted R|W; nonzero narrows each planted row to
            // `install_perms & bind_perms`).
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_SHAREDFRAME_DMA_BIND: {}",
                        err
                    );
                    return u64::MAX;
                }
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.sharedframe_dma_bind(caller_root, frame.rdi, frame.rsi, frame.rdx) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_SHAREDFRAME_DMA_BIND: {:?}",
                        err
                    );
                    err.as_return_code()
                }
            }
        }
        abi::SYS_SHAREDFRAME_DMA_PROGRAM => {
            // A-D1-8: RDI = SharedFrame CPtr (WRITE), RSI = VirtioDevice
            // cap CPtr (READ — the SYS_DMA_ATTACH_DEVICE@64 device
            // selector), RDX = 0 reserved. Programs the bound domain's
            // second-level page tables with every live install's
            // iova=gpa->hpa and re-programs every bound member's context
            // under the domain — A-D1-11 widened the program coverage
            // from the named device to the whole bound device-set, RSI
            // naming the anchor member; the window stamps the set so
            // later installs plant their SLPT twin at map. Re-aim
            // (w9-iommu-nested-shadow): on nested-capable coverage
            // (ECAP.NEST && ECAP.ECS on every covering unit) the door
            // family also plants each bound install's shadowed
            // first-level record — the record-class leg; coverage
            // without the arm takes the second-level-only path.
            // RAX = 0
            // (RDX = installs programmed) / DMA-family typed code.
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_SHAREDFRAME_DMA_PROGRAM: {}",
                        err
                    );
                    return u64::MAX;
                }
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.sharedframe_dma_program(
                caller_root,
                frame.rdi,
                frame.rsi,
                frame.rdx,
            ) {
                Ok(programmed) => {
                    frame.rdx = programmed;
                    0
                }
                Err(err) => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_SHAREDFRAME_DMA_PROGRAM: {:?}",
                        err
                    );
                    err.as_return_code()
                }
            }
        }
        abi::SYS_SHAREDFRAME_DMA_UNBIND => {
            // A-D1-9: RDI = SharedFrame CPtr (WRITE), RSI = 0
            // reserved (the window's recorded device is the program
            // provenance — no selector re-resolved at teardown),
            // RDX = 0 reserved-in / installs-drained out. Drains
            // every live install's SLPT twin off the bound domain
            // (drain-by-record, absent twin a no-op), then clears
            // the window's recorded device — the stamped-domain
            // install refusal re-arms. RAX = 0 / DMA-family typed
            // code.
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_SHAREDFRAME_DMA_UNBIND: {}",
                        err
                    );
                    return u64::MAX;
                }
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.sharedframe_dma_unbind(
                caller_root,
                frame.rdi,
                frame.rsi,
                frame.rdx,
            ) {
                Ok(drained) => {
                    frame.rdx = drained;
                    0
                }
                Err(err) => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_SHAREDFRAME_DMA_UNBIND: {:?}",
                        err
                    );
                    err.as_return_code()
                }
            }
        }
        abi::SYS_SHAREDFRAME_PROTECT => {
            // A-D1-4: RDI = SharedFrame CPtr (WRITE), RSI = the window
            // page's gpa_base, RDX = the new FRAME_MAP_* rights word —
            // demote-only (widening refuses); EXEC refuses outright.
            // RDX = installs re-protected.
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_SHAREDFRAME_PROTECT: {}", err);
                    return u64::MAX;
                }
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.sharedframe_protect(caller_root, frame.rdi, frame.rsi, frame.rdx) {
                Ok(protected) => {
                    frame.rdx = protected;
                    0
                }
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_SHAREDFRAME_PROTECT: {:?}", err);
                    err.as_return_code()
                }
            }
        }
        abi::SYS_SHAREDFRAME_DMA_WIDEN => {
            // A-D1-12: RDI = SharedFrame CPtr (WRITE), RSI =
            // widen_perms — the new domain-visibility ceiling word
            // over DMA_PERM_READ|DMA_PERM_WRITE (0 = unrestricted
            // R|W, the row-79 mask alphabet; widen-only — a word that
            // drops a held bit refuses before any record moves),
            // RDX = 0 reserved. The ceiling re-stamps records-first,
            // then every live install's claim row + window record
            // widen in lockstep and the SLPT twin drains + replants
            // through the recorded device-set. RAX = 0 (RDX =
            // installs replanted) / typed code.
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_handle(),
                Err(err) => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_SHAREDFRAME_DMA_WIDEN: {}",
                        err
                    );
                    return u64::MAX;
                }
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.sharedframe_dma_widen(
                caller_root,
                frame.rdi,
                frame.rsi,
                frame.rdx,
            ) {
                Ok(replanted) => {
                    frame.rdx = replanted;
                    0
                }
                Err(err) => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_SHAREDFRAME_DMA_WIDEN: {:?}",
                        err
                    );
                    err.as_return_code()
                }
            }
        }
        abi::SYS_IRQ_CONTROL => {
            // A-EXP-IRQ-1 (row 88): RDI = control_cptr — an Interrupt
            // cap + GRANT whose encoded range covers `line =
            // vector - 32` (the IRQControl authority: the bootstrap
            // global cap, a minted sub-range, or a claim-minted
            // singleton); RSI = the IDT vector, servable window
            // 33..=151 (IOAPIC lines 1..=119); RDX =
            // notification_cptr — Notification + WRITE (the signal
            // right, matching rows 32/77); R10 = badge, nonzero —
            // stamped into the binding at mint, so the ISR ORs only
            // the recorded badge, never delivery-time bits; R9 =
            // out_slot — the caller-root slot receiving the minted
            // IrqHandler cap (a singleton `Interrupt`, CDT child of
            // the control cap's edge). The binding installs masked;
            // SYS_IRQ_ACK on the minted cap re-arms the line.
            //
            // Reap BEFORE the CAP_SPACE hold — the reap takes
            // CAP_SPACE internally via `cap_still_live` (the
            // SYS_INTERRUPT_BIND / SYS_INTERRUPT_MSI_BIND ordering
            // verbatim; a reap inside the hold deadlocks).
            for dead_irq in abi::reap_dead_bound_interrupts() {
                crate::serial_println!(
                    "[SYSCALL] SYS_IRQ_CONTROL: reaping dead binding on {}",
                    dead_irq
                );
                #[cfg(target_os = "none")]
                // F-E2E-SVC-2: the line is shared across bindings — mask
                // only once no live binding remains on it.
                if dead_irq < crate::arch::x86_64::ioapic::MAX_IRQ_LINE
                    && !abi::irq_line_still_bound(dead_irq)
                {
                    let _ = crate::arch::x86_64::ioapic::mask(dead_irq);
                }
            }
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_handle(),
                Err(_) => return u64::MAX,
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.irq_control(
                caller_root,
                frame.rdi,
                frame.rsi,
                frame.rdx,
                frame.r10,
                frame.r9,
            ) {
                Ok(_line) => 0,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_IRQ_CONTROL: {:?}", err);
                    err.as_return_code()
                }
            }
        }
        abi::SYS_VM_RESET => {
            // W19 (vm-reset-op, row 93 — F-DA-6 closure): RDI = Vm
            // CPtr (Vm+WRITE, valid CDT). Out on success: RAX=0,
            // RDX = the new boot generation; per-surface discard
            // census prints inside the door.
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_handle(),
                Err(_) => return u64::MAX,
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.vm_reset(caller_root, frame.rdi) {
                Ok(generation) => {
                    frame.rdx = generation;
                    0
                }
                Err(err) => {
                    crate::serial_println!("[VM] SYS_VM_RESET: {}", err.as_str());
                    err.as_return_code()
                }
            }
        }
        abi::SYS_VM_VCPU_INIT => {
            let caller_root = match current_cspace_root() {
                Ok(r) => r.object_handle(),
                Err(_) => return u64::MAX,
            };
            let mut space = crate::cap::space::CAP_SPACE.lock();
            match space.vm_vcpu_init(caller_root, frame.rdi, frame.rsi, frame.rdx) {
                Ok(()) => 0,
                Err(err) => err.as_return_code(),
            }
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

/// SYS_IOPORT_ENABLE's install leg: place `(start, end)` into the first
/// vacant `allowed_io_ranges` slot — a (0,0) grant is a real value
/// (a-sys-corr, F-SYS-1-5), never a vacancy marker. Runs under the
/// caller's combined CAP_SPACE → THREADS[target] hold (both arms use
/// the one fused path since a-class-rrc-rev-c-corr). At `MAX_IO_RANGES`
/// capacity the door refuses EXPLICITLY — `Err` propagates to the
/// arm's `u64::MAX` wire refusal (R-CLASS-RRC-REV-C-5): an enable is
/// never silently dropped or truncated into an unrelated slot.
fn grant_io_range(
    tcb: &mut crate::sched::tcb::Tcb,
    start: u16,
    end: u16,
) -> Result<(), &'static str> {
    let mut found_empty = None;
    for i in 0..crate::sched::tcb::MAX_IO_RANGES {
        let slot = tcb.allowed_io_ranges[i];
        if slot == Some((start, end)) {
            return Ok(());
        }
        if slot.is_none() && found_empty.is_none() {
            found_empty = Some(i);
        }
    }
    if let Some(i) = found_empty {
        tcb.allowed_io_ranges[i] = Some((start, end));
        Ok(())
    } else {
        // R-CLASS-RRC-REV-C-5: capacity is an explicit refusal, not a
        // silent drop — the door's frozen error code is `u64::MAX`.
        Err("no free allowed_io_ranges slots in TCB")
    }
}

/// T8b: after an IoPort capability is revoked (or a CSpace torn down),
/// recompute the allowed I/O port ranges for every thread from its
/// CSpace root's current top-level IoPort caps.
///
/// a-class-rrc-rev-corr (R-CLASS-RRC-REV-1-1/-1-2): the sweep converges
/// by construction — ONE continuous `CAP_SPACE` hold spans each thread's
/// root capture, the range compute, and the stamp. Every door that can
/// change an `allowed_io_ranges` answer (insert, remove, move, mint,
/// copy, revoke, destroy, CNode retire) commits its slot writes under
/// `CAP_SPACE`, so no reachability mutation can interleave with the
/// sweep at all. The per-slot `THREADS[idx]` holds inside follow the
/// ratified CAP_SPACE → THREADS order (the same nesting
/// `ipc_deposit_and_commit` uses; no site takes CAP_SPACE under a
/// THREADS hold) and serialize each stamp against that thread's own
/// `set_cspace`/recycle — a root swap mid-sweep is either observed whole
/// in the slot read or clears the ranges at the swap itself. A thread
/// whose root died is cleared by `cap_usable` inside the same hold.
/// There is no epoch to race, no retry bound, and no exhaustion tail —
/// so churn can never strip a domain's grants, and a revoked range can
/// never be resurrected by a stale snapshot.
///
/// a-class-rrc-rev-c-corr (R-CLASS-RRC-REV-C-2): the cost bound is
/// documented, not removed — one sweep is `MAX_THREADS` × (one
/// `THREADS[idx]` hold + one top-level root scan), all inside a single
/// `CAP_SPACE` hold taken with interrupts masked (non-preemptible per
/// trigger, bounded per trigger). Every call site already coalesces:
/// the sweep runs only when a door's in-hold verdict reports an
/// IoPort-affecting mutation (`moved_ioport`, `removed_ioport`, destroy
/// reports, cspace teardown) — generic cap churn never triggers it.
/// (R-CLASS-RRC-REV-C-5): derivation past `MAX_IO_RANGES` is a
/// deterministic truncation — `ioport_ranges_for_root` fills slots in
/// increasing slot-index order, so the first four IoPort caps in the
/// root win and the excess are dropped identically on every sweep.
pub(crate) fn recompute_ioport_ranges() {
    let space = crate::cap::space::CAP_SPACE.lock();
    for idx in 0..scheduler::MAX_THREADS {
        let _ = scheduler::with_tcb_mut(idx, |tcb| {
            tcb.allowed_io_ranges = match tcb.cspace_root.clone() {
                // REV-01: a dead or recycled root contributes no ranges.
                Some(root_cap) if space.cap_usable(&root_cap) => {
                    space.ioport_ranges_for_root(root_cap.object_handle().id)
                }
                _ => [None; crate::sched::tcb::MAX_IO_RANGES],
            };
        });
    }
    // n-U-2 / wave4-r2-corr (W4CR-1): post-hold re-poll is the claim
    // invariant's single chokepoint for every caller of this sweep —
    // revoke/move/destroy/teardown/test doors all land here, and any
    // FUTURE caller inherits the poll. The tables are settled: every
    // reachability mutation serialized under the CAP_SPACE hold that
    // just ended, and a mutation racing this window re-polls itself.
    // The poll is run with zero locks held (CAP_SPACE dropped, no
    // THREADS slot lock) per its contract — it takes each slot lock
    // in turn, never CAP_SPACE, so it cannot deadlock or invert the
    // ratified CAP_SPACE -> THREADS order.
    drop(space);
    crate::serial::uart_claim_poll();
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
    if let Err(err) = pmm.free(b, 0) {
        crate::serial_println!(
            "[T6] middle-frame free refused: {:?} — test pair layout degraded",
            err
        );
    }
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
        validate_dma_window(&vmm, VA_BASE + 2 * PAGE_SIZE, 2 * PAGE_SIZE)
            .map(|p| p.as_u64()),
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
        // SAFETY: `CPU_LOCAL` indexes the per-CPU static table; bounds on this path keep the index in range.
        let cl = unsafe { &crate::arch::x86_64::syscall::CPU_LOCAL[cpu] };
        assert_eq!(cl.usercopy_recover_rip, 0, "recover slot must clear after copy");
        assert_eq!(cl.usercopy_start_rip, 0, "start slot must clear after copy");
        assert_eq!(cl.usercopy_end_rip, 0, "end slot must clear after copy");
    }
    assert!(crate::mm::usercopy::copy_from_user(VA_BASE + 8 * PAGE_SIZE, &mut buf).is_err());
    {
        let cpu = crate::mm::tlb::current_cpu_index();
        // SAFETY: `CPU_LOCAL` indexes the per-CPU static table; bounds on this path keep the index in range.
        let cl = unsafe { &crate::arch::x86_64::syscall::CPU_LOCAL[cpu] };
        assert_eq!(cl.usercopy_recover_rip, 0, "no stale armed window after early-exit copy");
    }

    // Cleanup: unmap test VAs (returning their frames) and free strays.
    let mut pmm = PMM.lock();
    for i in 0..4u64 {
        if let Ok(phys) = vmm.unmap_page(VirtAddr::new(VA_BASE + i * PAGE_SIZE)) {
            if let Err(err) = pmm.free(phys, 0) {
                crate::serial_println!("[T6] frame free refused: {:?}", err);
            }
        }
    }
    for i in 0..stray_count {
        if let Err(err) = pmm.free(strays[i], 0) {
            crate::serial_println!("[T6] stray-frame free refused: {:?}", err);
        }
    }
    for i in 0..stray_count2 {
        if let Err(err) = pmm.free(strays2[i], 0) {
            crate::serial_println!("[T6] stray-frame free refused: {:?}", err);
        }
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
    let idx = scheduler::create_managed_user_thread(
        "ioport-recompute-test",
        128,
        root_cap.clone(),
        crate::mm::vmm::active_pml4(),
        0,
    )
    .expect("managed thread for T8b");

    // With the cap present, the sweep must derive the 0..65535 range.
    recompute_ioport_ranges();
    let ranges = scheduler::with_tcb_mut(idx, |tcb| tcb.allowed_io_ranges).expect("TCB for T8b");
    assert_eq!(ranges[0], Some((0, 0xFFFF)));
    assert_eq!(ranges[1], None);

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
    assert_eq!(ranges, [None; 4]);

    let _ = scheduler::delete_thread(idx, None);
    // The disposable SystemManager root's owned untypeds return to the
    // PMM — later suite members draw from the same fixture pool.
    if let Err(err) = crate::cap::space::destroy_cspace(&root_cap) {
        crate::serial_println!("[T8b] test-root teardown refused: {}", err);
    }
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
    // m-35-2: stamp + bdf read in one table-lock hold — `map_domain_iova`
    // re-validates `bdf`'s live assignment inside the manager hold, so a
    // stamp cut between the two reads can never land a guest IOVA into a
    // retired domain.
    let (domain, bdf, window_live) =
        match crate::virtio::handoff::with_entry(handle, |e| {
            (e.iommu_domain, e.bdf, e.window.is_some())
        }) {
            Some((Some(d), b, live)) => (d, b, live),
            _ => return u64::MAX,
        };
    // F-DMA-6 (audit-dma): the one-window contract refuses the second
    // registration BEFORE any retention or translation install — a live
    // `entry.window` means the device already named its DMA window, and
    // installing another translation would map a range the recorded
    // window (and the unmap/refcount lifecycle keyed to it) never
    // covers. `SYS_VIRTIO_DMA_UNMAP` retires the record first; a fresh
    // map may then record.
    if window_live {
        return u64::MAX;
    }
    // F-39-2-A: retain every frame the SLPT record will cover BEFORE
    // the install — the same `dma_ref_count` mechanism `SYS_DMA_MAP`
    // bumps, keyed on the resolved HPAs. Fail-closed: a covered page
    // with no live frame object refuses the map (partial retention is
    // a hole). The hold spans retain → install → record so the
    // bookkeeping commits atomically; lock order stays
    // CAP_SPACE → VIRTIO_DEVICES → SMOKE_MANAGER (the `with_entry` /
    // manager takes nest inside this hold — never the reverse).
    let mut space = crate::cap::space::CAP_SPACE.lock();
    if space.dma_retain_phys_range(hpa, len).is_err() {
        return u64::MAX;
    }
    if let Err(err) = crate::iommu::map_domain_iova(
        bdf,
        domain,
        crate::iommu::Iova(vaddr),
        crate::iommu::Hpa(hpa),
        len,
        perms,
    ) {
        // F-DMA-1 (audit-dma-1): a quarantined install means the unwind
        // could not prove the leaf dead — the SLPT record is retained
        // and the frames' retention MUST stay (the drain path releases
        // it later by the record's own hpa; SYS_VIRTIO_DMA_UNMAP on
        // this iova finds the quarantined record and retires it).
        // Every other failure left nothing live to release against.
        if matches!(err, crate::iommu::IommuError::TranslationResidue) {
            crate::serial_println!(
                "[SYSCALL] DMA_MAP quarantine at vaddr={:#x} hpa={:#x} -- retention kept",
                vaddr,
                hpa
            );
        } else {
            space.dma_release_phys_range(hpa, len);
        }
        return u64::MAX;
    }
    if record_window(
        handle,
        DmaWindow {
            iova: vaddr,
            hpa,
            len,
        },
    )
    .is_err()
    {
        // F-DMA-1 (audit-dma-1): the install unwinds through the
        // record — a drained record releases the frames; a failed
        // drain keeps BOTH the record and the retention (the leaf
        // may still translate; a later DMA_UNMAP on this iova finds
        // the record and retires it). Releasing against a live
        // record was the same orphan class as the map arm above.
        match crate::iommu::unmap_domain_iova(domain, crate::iommu::Iova(vaddr), len) {
            Ok(_) => {
                space.dma_release_phys_range(hpa, len);
            }
            Err(err) => {
                crate::serial_println!(
                    "[SYSCALL] DMA_MAP window-record unwind residue: {:?} at iova={:#x} -- record+retention kept",
                    err,
                    vaddr
                );
            }
        }
        return u64::MAX;
    }
    vaddr
}

#[cfg(all(feature = "virtio", not(feature = "iommu-program")))]
fn dma_map_and_record(_handle: u64, _v: u64, _h: u64, _l: u64, _p: crate::iommu::DmaPerms) -> u64 {
    u64::MAX
}

/// SETUP_QUEUE epilogue: the armed record commits AFTER the arm's
/// check→translate→program sequence ran — the domain consult and the
/// per-IOVA leaf proof live in the SETUP_QUEUE arm, ahead of every BAR
/// write (F-VIRT-1-1; the once-ever `TRANSLATION_LOGGED` latch is gone).
/// A failed stamp unwinds the just-enabled queue best-effort so NOTHING
/// stays armed. n-35-1 (37.6): `queue_idx` (the door's rsi verbatim) is
/// recorded with the arm — the deterministic fault-probe's doorbell
/// index.
#[cfg(all(feature = "virtio", feature = "pci-program"))]
fn setup_queue_epilogue(handle: u64, notify_off: u64, queue_idx: u16) -> u64 {
    if crate::virtio::handoff::mark_queue_armed_indexed(handle, notify_off, queue_idx).is_err() {
        // Unwind the BAR-side enable — the queue the arm just raised
        // must not stay live without its armed record (F-VIRT-1-1).
        if let Some((bar_phys, common_off, bar_len)) = crate::virtio::handoff::with_entry(
            handle,
            |e| (e.bar_phys, e.device.common_cfg.map(|c| c.offset), e.bar_len),
        )
        .and_then(|(b, o, l)| o.map(|off| (b, off, l)))
        {
            let _ = crate::virtio::transport::mmio::write_bar16(
                bar_phys,
                common_off + 28,
                0,
                bar_len,
            );
        }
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
    let idx = cap.object_ref as usize;
    if idx >= crate::virtio::handoff::MAX_VIRTIO_DEVICES
        || !crate::virtio::handoff::is_device_active(idx as u64)
    {
        return u64::MAX;
    }

    // F-VIRT-1-7: the verdict is validated BEFORE the one-shot latch
    // spends — a bogus report no longer burns the single verdict slot.
    if frame.rsi != g3::G3_VERDICT_OK {
        crate::serial_println!(
            "[PHASE4] single round-trip FAIL reason=driver-verdict-code={:#x}",
            frame.rsi
        );
        return u64::MAX;
    }

    // Kernel-side consistency check over device-visible memory: these
    // ARE the driver's own DMA frames, so the reads corroborate the
    // window's contents — they are NOT independent device-published
    // evidence (F-VIRT-1-7 — the claim is stated honestly).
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
    // SAFETY: `(base + off) as *const u16` names the window/frame mapped or bounded above.
    let read16 = |off: u64| unsafe { core::ptr::read_volatile((base + off) as *const u16) };
    // SAFETY: `(base + off) as *const u32` names the window/frame mapped or bounded above.
    let read32 = |off: u64| unsafe { core::ptr::read_volatile((base + off) as *const u32) };
    // SAFETY: `(base + off) as *const u8` names the window/frame mapped or bounded above.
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
    if elem_len != (g3::DATA_LEN + g3::STATUS_LEN) as u32 {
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

    // The one-shot latch spends only AFTER every check passed — a
    // rejected report never consumes the verdict slot (F-VIRT-1-7).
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

    // A Minimal profile carries everything the dispatcher exercise needs
    // (self CNode + one bootstrap Untyped) — the SystemManager grant set's
    // extra order-10 untypeds would only drain the fixture's PMM pool.
    let root =
        crate::cap::space::create_minimal_root_cspace().expect("self-test CSpace root allocation");
    let root_id = root.object_ref;
    let untyped = crate::cap::space::lookup_cap(&root, ROOT_UNTYPED_CPTR)
        .expect("self-test bootstrap Untyped");
    scheduler::with_tcb_mut(current_idx, |tcb| tcb.set_cspace(root.clone()))
        .expect("install self-test CSpace");
    // n-U-2 / wave4-r2-corr (W4CR-1): the root swap dropped this
    // thread's derived ranges — re-poll the UART claim invariant
    // post-hold.
    crate::serial::uart_claim_poll();

    crate::cap::space::retype_into_slot(
        &root,
        &untyped,
        SOURCE_CPTR,
        CapType::Endpoint,
        6,
        1,
    )
    .expect("self-test endpoint retype");
    crate::cap::space::retype_into_slot(
        &root,
        &untyped,
        DEST_CNODE_CPTR,
        CapType::CNode,
        4,
        1,
    )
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
        // a-class-rrc-corr (R-CLASS-REV-CORR-1-5): route the restore
        // through set_cspace so a changed root clears stale ranges.
        if let Some(root) = previous_root {
            tcb.set_cspace(root);
        } else {
            tcb.cspace_root = None;
            tcb.allowed_io_ranges = [None; crate::sched::tcb::MAX_IO_RANGES];
        }
        tcb.syscall_frame = previous_frame;
    })
    .expect("restore BSP idle TCB");
    // n-U-2 / wave4-r2-corr (W4CR-1): the restore's set_cspace (or the
    // else-branch clear) rewrote the live thread's IoPort ranges —
    // re-poll the UART claim invariant post-hold.
    crate::serial::uart_claim_poll();
    // The disposable root's untyped returns to the PMM — the suite runs
    // on a drained fixture pool with no free path between members.
    if let Err(err) = crate::cap::space::destroy_cspace(&root) {
        crate::serial_println!("[SYSCALL] self-test CSpace teardown refused: {}", err);
    }
    crate::serial_println!("[SYSCALL] CSpace dispatcher self-test passed");
}

/// F-EXPIRQ-REV-3 (corr-exp-irq): the ISR takes leaf locks only. The
/// old body ran the notification-signal + wake legs under CAP_SPACE /
/// THREADS in hardirq context — any IF=1 kernel context preempted while
/// holding those locks deadlocked the same CPU (KV-U-1; the reclaim
/// thread's `sti` sweep is the standing vector). Delivery is deferred:
/// snapshot the binding under `BOUND_INTERRUPTS`, queue it on the leaf
/// `PENDING_IRQ_DELIVERIES`, and publish the flag last (`flag ⇒
/// entry`). The delivery leg runs verbatim in
/// `abi::drain_pending_irq_deliveries` at syscall/reclaim/idle
/// boundaries — delivery latency moves from the ISR to the next drain
/// point, and the all-blocked case drains from the idle loops.
pub fn trigger_hardware_interrupt(irq: u8) {
    let bound = {
        let registry = BOUND_INTERRUPTS.lock();
        registry
            .iter()
            .flatten()
            .find(|bound| bound.irq == u16::from(irq))
            .cloned()
    };

    if let Some(bound) = bound {
<<<<<<< HEAD
        crate::syscall::abi::queue_pending_irq_delivery(
            crate::syscall::abi::PendingIrqDelivery {
                irq: bound.irq,
                notification: bound.notification,
                badge: bound.badge,
                msi: bound.msi,
            },
        );
=======
        let waiter = crate::cap::space::with_notification_mut(bound.notification_id, |notif| {
            notif.signal(bound.badge)
        });

        if let Some(Some(identity)) = waiter {
            let final_word =
                crate::cap::space::with_notification_mut(bound.notification_id, |notif| {
                    let alive = scheduler::with_tcb_mut(identity.index, |tcb| {
                        tcb.generation == identity.generation && !tcb.dying
                    })
                    .unwrap_or(false);
                    if !alive {
                        return None;
                    }
                    notif.wait(identity.index)
                })
                .flatten();

            if let Some(val) = final_word {
                let stored = scheduler::with_tcb_mut(identity.index, |tcb| {
                    if tcb.generation != identity.generation || tcb.dying {
                        return false;
                    }
                    tcb.notification_bits = val;
                    true
                })
                .unwrap_or(false);
                if stored {
                    scheduler::unblock_thread_exact(identity.index, identity.generation);
                }
            }
        }
>>>>>>> origin/solo-integration
    }
}

fn sys_policy_inject(
    policy_cptr: u64,
    rules_ptr: u64,
    tcb_cptr: u64,
    caller_idx: usize,
) -> Result<(), &'static str> {
    // 1. Authenticate caller: Verify they present a valid Policy capability with WRITE right
    let _cap =
        crate::syscall::helpers::lookup_typed_cptr(policy_cptr, CapType::Policy, CapRights::WRITE)?;

    // d-CG-1 (cnode-gates): the target thread is named by a WRITE-right
    // Tcb capability, never a bare TID — the cap binds the (idx,
    // generation) pair and the same isolation gate every sibling TCB
    // door applies gates the operation.
    let tcb_cap = lookup_typed_cptr(tcb_cptr, CapType::Tcb, CapRights::WRITE)?;
    let (target_idx, target_gen) = bound_tcb_thread_idx(&tcb_cap)?;
    let caller_root = current_cspace_root()?.object_handle();
    let target_root = thread_cspace_root_handle(target_idx, Some(target_gen))?;
    ensure_tcb_target_isolation(caller_root, target_root, &tcb_cap)?;

    // 2. Safe user memory copy with recovery support
    let mut rules = PolicyRules::default();
    let size = core::mem::size_of::<PolicyRules>();
    // SAFETY: base+len span the region sized or checked directly above.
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

    // 4. Deterministically apply changes
    // The rules' target_tid stays on the wire only as a fail-closed
    // consistency check against the cap's binding — never the lookup
    // key.
    let cap_tid = scheduler::with_tcb_mut(target_idx, |tcb| tcb.tid)
        .ok_or("TCB object bound thread no longer exists")?;
    if rules.target_tid != cap_tid {
        return Err("PolicyRules target_tid does not match the Tcb cap binding");
    }

    let mut thread = scheduler::THREADS[target_idx].lock();
    if let Some(ref mut entry) = *thread {
<<<<<<< HEAD
        if entry.tcb.generation != target_gen {
            return Err("thread incarnation changed since the capability probe");
        }
        // F-SYS-POLICY-02 (w25-sched-idle): the only fallible apply
        // step precedes the sched_ctx commit -- the old order wrote
        // budget/period/remaining under this hold, dropped it, and
        // then let `set_thread_priority` fail with the policy already
        // half-committed. Its validation (slot live, incarnation, the
        // ready-queue re-seat) does not consult the new budget values,
        // so the reorder is faithful.
        let old_pri = entry.tcb.priority;
        let new_pri = old_pri.min(rules.priority_cap);
        drop(thread); // Release thread lock before set_thread_priority because it locks it internally
        scheduler::set_thread_priority(target_idx, new_pri, Some(target_gen))?;

        // Priority applied -- commit the budget tuple under a fresh
        // hold, the incarnation re-verified so an erase+recycle
        // between the two holds never receives the write.
        let mut thread = scheduler::THREADS[target_idx].lock();
        match thread.as_mut() {
            Some(entry) if entry.tcb.generation == target_gen => {
                entry.sched_ctx.budget = rules.new_budget;
                entry.sched_ctx.period = rules.new_period;
                entry.sched_ctx.remaining = rules.new_budget.min(entry.sched_ctx.remaining);
            }
            _ => return Err("thread incarnation changed since the capability probe"),
        }
=======
        let generation = entry.tcb.generation;
        entry.sched_ctx.budget = rules.new_budget;
        entry.sched_ctx.period = rules.new_period;
        entry.sched_ctx.remaining = rules.new_budget.min(entry.sched_ctx.remaining);

        // Safely set priority with cap
        let old_pri = entry.tcb.priority;
        let new_pri = old_pri.min(rules.priority_cap);
        drop(thread); // Release thread lock before set_thread_priority because it locks it internally
        scheduler::set_thread_priority_identity(target_idx, generation, new_pri)?;
>>>>>>> origin/solo-integration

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
