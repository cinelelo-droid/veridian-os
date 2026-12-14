//! # System Call Dispatcher
//!
//! Handles system calls from user mode and routes them to the appropriate subsystem.

mod abi;
mod helpers;
pub mod irq_registry;
#[cfg(feature = "r01b-runtime-ipc")]
pub(crate) mod r01b3_trace;
/// Lane 7 Wave-8 matrix. The buffer half is exercised by the r01a-host
/// harness (freestanding page tables are the kernel-side oracle), so the
/// freestanding build sees it as dead code; the cap half is wired below.
#[allow(dead_code)]
pub(crate) mod sysarg;
mod telemetry;

pub use abi::*;
pub use irq_registry::BindError;
pub(crate) use helpers::write_recv_output;
use helpers::*;

// Lane 7 Wave-8: the matrix's canonical-top must stay identical to the two
// existing sources of truth (additive pins, no ABI change).
const _: () = assert!(sysarg::USER_CANONICAL_TOP == abi::USER_CANONICAL_TOP);
const _: () = assert!(
    sysarg::USER_CANONICAL_TOP == crate::mm::user_range::USER_CANONICAL_TOP
);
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

// Contenders fail fast so a CPU holding a pending preemption IPI never spins
// here with interrupts disabled. The guard is retained through remote ACK.
static IOPORT_CAP_MUTATION: spin::Mutex<()> = spin::Mutex::new(());
const NO_IOPORT_CSPACE_ROOT: u64 = u64::MAX;

#[derive(Clone, Copy)]
struct IoPortThreadSnapshot {
    index: u16,
    generation: u64,
    root_id: u64,
    root_cdt_node: u32,
}

impl IoPortThreadSnapshot {
    const EMPTY: Self = Self {
        index: 0,
        generation: 0,
        root_id: NO_IOPORT_CSPACE_ROOT,
        root_cdt_node: crate::cap::capability::CDT_NODE_NONE,
    };
}

#[unsafe(no_mangle)]
pub extern "C" fn dispatch(frame: &mut SyscallFrame) -> u64 {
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

    /// C1 (PLAN-PHASE7 7.4): arm the R15 timeout before a blocking IPC
    /// wait; 0 (the pre-C1 contract) blocks forever.
    fn arm_ipc_timeout_from_frame(frame: &SyscallFrame) {
        if frame.r15 != 0 {
            scheduler::arm_ipc_timeout(frame.r15);
        }
    }

    /// C1: after a blocking wait resumes — true means the deadline fired:
    /// typed error, never an ambiguous success.
    fn ipc_timed_out() -> bool {
        scheduler::take_ipc_timeout()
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
            r01b3_trace::event("SEND_ENTER", endpoint_cap.object_ref, None, None);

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

            #[cfg(feature = "r01b-runtime-ipc")]
            r01b3_trace::event(
                "SEND_RESOLVE",
                endpoint_cap.object_ref,
                Some(sender_idx),
                None,
            );

            let extra_words = frame.r10 as usize;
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
            let extra_caps = frame.r9 as usize;
            if extra_caps > 0 {
                let root = match current_cspace_root() {
                    Ok(cap) => cap,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_SEND: {}", err);
                        return u64::MAX;
                    }
                };
                match resolve_send_caps(root.object_ref, extra_caps, frame.r12) {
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

            let (result, delivered) =
                match crate::cap::space::with_endpoint_mut(endpoint_cap.object_ref, |ep| {
                    let result = ep.send(sender_idx, msg, endpoint_cap.badge);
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
                    receiver_generation,
                    delivered_msg,
                } => {
                    let Some(receiver) = delivered else {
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
                        endpoint_cap.object_ref,
                        Some(sender_idx),
                        Some(receiver.idx),
                    );
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event(
                        "TRANSFER_PREPARE",
                        endpoint_cap.object_ref,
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
                    }
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event(
                        "PENDING_AFTER_SET",
                        endpoint_cap.object_ref,
                        Some(sender_idx),
                        Some(receiver.idx),
                    );
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event(
                        "RECEIVER_BEFORE_WAKE",
                        endpoint_cap.object_ref,
                        Some(sender_idx),
                        Some(receiver.idx),
                    );
                    scheduler::unblock_thread_exact(receiver.idx, receiver.generation);
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event(
                        "RECEIVER_AFTER_WAKE",
                        endpoint_cap.object_ref,
                        Some(sender_idx),
                        Some(receiver.idx),
                    );
                    0
                }
                SendResult::Blocked => {
                    arm_ipc_timeout_from_frame(frame); scheduler::block_current(ThreadState::BlockedOnSend); if ipc_timed_out() { return SYS_ERR_IPC_TIMEOUT; }
                    let resumed_idx = match scheduler::current_thread_idx() {
                        Some(idx) => idx,
                        None => return u64::MAX,
                    };
                    scheduler::with_tcb_mut(resumed_idx, |tcb| tcb.pending_send_error.take())
                        .flatten()
                        .unwrap_or(0)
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
            r01b3_trace::event("RECV_ENTER", endpoint_cap.object_ref, None, None);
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
            r01b3_trace::event("RECV_VALIDATE_OUTPUT", endpoint_cap.object_ref, None, None);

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
            let receiver_generation =
                scheduler::with_tcb_mut(receiver_idx, |tcb| tcb.generation).unwrap_or(0);

            scheduler::with_tcb_mut(receiver_idx, |tcb| {
                tcb.ipc_receive_window = if recv_window != 0 {
                    Some(recv_window)
                } else {
                    None
                };
            });

            let (result, sender) =
                match crate::cap::space::with_endpoint_mut(endpoint_cap.object_ref, |ep| {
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
                            // Reciprocal half of the reply pair:
                            // SYS_REPLY_RECV requires the client to name
                            // this server (reply_target_is), matching the
                            // arch fastpath which sets both directions.
                            tcb.set_reply_target(receiver_idx, receiver_generation);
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
                    } else if scheduler::with_tcb_mut(sender_idx, |tcb| {
                        tcb.generation == sender_generation
                            && !tcb.dying
                            && tcb.state == ThreadState::BlockedOnSend
                    })
                    .unwrap_or(false)
                    {
                        scheduler::unblock_thread_exact(sender_idx, sender_generation);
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
                    // Lane 7 sec11: EDIT-before-copy (no lock held here;
                    // result captured, logged/returned after drop).
                    let copy_result = crate::mm::vmm::with_page_table_edit_locked(|| {
                        write_recv_output(out_ptr, sender_tid, &message, &cap_slots, cap_count)
                    });
                    if let Err(err) = copy_result {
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
                    r01b3_trace::event(
                        "RECV_ENQUEUE",
                        endpoint_cap.object_ref,
                        None,
                        Some(receiver_idx),
                    );
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event(
                        "RECV_BLOCK",
                        endpoint_cap.object_ref,
                        None,
                        Some(receiver_idx),
                    );
                    arm_ipc_timeout_from_frame(frame); scheduler::block_current(ThreadState::BlockedOnReceive); if ipc_timed_out() { return SYS_ERR_IPC_TIMEOUT; }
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
                        endpoint_cap.object_ref,
                        None,
                        Some(resumed_idx),
                    );
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event(
                        "PENDING_BEFORE_TAKE",
                        endpoint_cap.object_ref,
                        None,
                        Some(resumed_idx),
                    );

                    let pending =
                        scheduler::with_tcb_mut(resumed_idx, |tcb| tcb.take_pending_ipc())
                            .and_then(|v| v);
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event(
                        "PENDING_AFTER_TAKE",
                        endpoint_cap.object_ref,
                        None,
                        Some(resumed_idx),
                    );
                    let Some(pending) = pending else {
                        // Woken up without pending IPC. Might be fastpath direct copy
                        // or other valid wake up. Preserve the frame.
                        return unsafe { core::ptr::read_volatile(&frame.rax) };
                    };

                    let resumed_generation =
                        scheduler::with_tcb_mut(resumed_idx, |tcb| tcb.generation)
                            .unwrap_or(0);
                    // A queued SYS_CALL sender is BlockedOnSend; a
                    // rendezvous SYS_CALL sender already blocked
                    // BlockedOnReceive naming this receiver. Both are
                    // callers awaiting a reply — neither may be woken
                    // as a plain send.
                    let is_syscall = scheduler::with_tcb_mut(pending.sender_idx, |tcb| {
                        if tcb.generation != pending.sender_generation || tcb.dying {
                            return false;
                        }
                        if tcb.state != ThreadState::BlockedOnSend
                            && !(tcb.state == ThreadState::BlockedOnReceive
                                && tcb.reply_target_is(TcbIdentity::new(
                                    resumed_idx,
                                    resumed_generation,
                                )))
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
                            if tcb.generation != pending.sender_generation || tcb.dying {
                                return false;
                            }
                            if tcb.state != ThreadState::BlockedOnSend
                                && tcb.state != ThreadState::BlockedOnReceive
                            {
                                return false;
                            }
                            tcb.state = ThreadState::BlockedOnReceive;
                            tcb.set_reply_target(resumed_idx, resumed_generation);
                            true
                        })
                        .unwrap_or(false);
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
                    }
                    // Plain rendezvous sender: never wake here. The
                    // pending message was installed by a Delivered
                    // SYS_SEND, which already returned to its sender;
                    // that thread may now be BlockedOnReceive awaiting
                    // a reply or BlockedOnSend on its NEXT frame
                    // (multi-frame VFS request), and waking either is
                    // spurious — it strands the queued next frame
                    // (receiver then pops a Ready sender and refuses).
                    // A queued sender is woken only by the Received
                    // path that pops it.

                    let Some(sender_tid) = thread_tid(pending.sender_idx) else {
                        crate::serial_println!(
                            "[SYSCALL] SYS_RECV: sender TCB {} not found",
                            pending.sender_idx
                        );
                        return u64::MAX;
                    };
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event(
                        "COPYOUT_BEGIN",
                        endpoint_cap.object_ref,
                        Some(pending.sender_idx),
                        Some(resumed_idx),
                    );
                    // C3 (PLAN-PHASE7 7.4): typed copyout-after-commit
                    // error (contract documented in shared/src/syscall_abi.rs).
                    // Lane 7 sec11: EDIT-before-copy (no lock held here;
                    // COPYOUT_BEGIN/END stay outside the guard, and the
                    // early return still precedes COPYOUT_END).
                    let copy_result = crate::mm::vmm::with_page_table_edit_locked(|| {
                        write_recv_output(
                            out_ptr,
                            sender_tid,
                            &pending.message,
                            &pending.cap_slots,
                            pending.cap_count,
                        )
                    });
                    if let Err(err) = copy_result {
                        crate::serial_println!(
                            "[SYSCALL] SYS_RECV: copyout failed after commit: {}",
                            err
                        );
                        return SYS_ERR_IPC_COPYOUT;
                    }
                    #[cfg(feature = "r01b-runtime-ipc")]
                    r01b3_trace::event(
                        "COPYOUT_END",
                        endpoint_cap.object_ref,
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

            match crate::cap::space::retype_into_slot(
                root.object_ref,
                source.object_ref,
                frame.rsi,
                object_type,
                frame.r10 as u8,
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
                root.object_ref,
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
                Ok(root) => root.object_ref,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_FRAME_MAP: {}", err);
                    return u64::MAX;
                }
            };

            let mapped = crate::cap::space::with_frame_mut(frame_cap.object_ref, |frame_obj| {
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

                // Wave47 lane3: refuse before installing the PTE
                // when no mapping-metadata slot is free; a mapping
                // recorded nowhere is invisible to unmap/teardown.
                if !frame_obj.has_free_mapping_slot() {
                    return Err("frame mapping metadata table full");
                }
                let mut vmm = PageTableManager::new_for_process(vspace_root);
                if vmm.translate(user_vaddr).is_some() {
                    return Err("virtual address already mapped");
                }

                vmm.map_page(user_vaddr, frame_obj.phys_base(), page_flags)
                    .map_err(|_| "page table allocation failed")?;
                if !frame_obj.add_mapping(vspace_root, user_vaddr.as_u64(), frame.rdx, caller_root)
                {
                    // Unreachable after the precheck under the
                    // CAP_SPACE lock; roll the PTE back rather
                    // than leave an unrecorded mapping.
                    let _ = vmm.unmap_page(user_vaddr);
                    return Err("frame mapping metadata table full");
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
                Ok(root) => root.object_ref,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_FRAME_UNMAP: {}", err);
                    return u64::MAX;
                }
            };

            let unmapped = crate::cap::space::with_frame_mut(frame_cap.object_ref, |frame_obj| {
                if frame_obj.size_bits() != FRAME_OBJECT_SIZE_BITS_4K {
                    return Err("unsupported frame object size");
                }
                let owner_root = frame_obj.owner_cspace_root();

                let mut selected = [None; 4];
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
                    let mapped_virt = VirtAddr::new(mapping.user_vaddr);
                    let mut vmm = PageTableManager::new_for_process(mapping.vspace_root);
                    let unmapped_phys = match vmm.unmap_page(mapped_virt) {
                        Ok(phys) => phys,
                        Err(crate::mm::vmm::UnmapError::NotMapped) => {
                            return Err("frame mapping missing in page tables");
                        }
                        Err(crate::mm::vmm::UnmapError::ShootdownFailed(err)) => {
                            crate::serial_println!(
                                "[SYSCALL] SYS_FRAME_UNMAP: TLB shootdown failed ({:?}); frame not reclaimed",
                                err
                            );
                            return Err("TLB shootdown failed; frame not reclaimed");
                        }
                    };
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
                Ok(root) => root.object_ref,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_FRAME_PROTECT: {}", err);
                    return u64::MAX;
                }
            };

            let protected = crate::cap::space::with_frame_mut(frame_cap.object_ref, |frame_obj| {
                if frame_obj.size_bits() != FRAME_OBJECT_SIZE_BITS_4K {
                    return Err("unsupported frame object size");
                }
                let owner_root = frame_obj.owner_cspace_root();

                let mut selected = [None; 4];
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
                    let mapped_virt = VirtAddr::new(mapping.user_vaddr);
                    let mut vmm = PageTableManager::new_for_process(mapping.vspace_root);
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

                    vmm.map_page(mapped_virt, frame_obj.phys_base(), page_flags)
                        .map_err(|_| "page table allocation failed")?;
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
            crate::cap::space::cnode_radix_bits(root.object_ref)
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

            // Lane 3 Wave-4 residual gap 2: cap-only spawn admission. This
            // door carries two capabilities: `tcb_cap` (creation authority,
            // already WRITE-checked by `lookup_typed_cptr`) and
            // `cspace_root` (the root installed on the child by
            // `create_managed_user_thread`; `current_cspace_root` checks
            // its CNode type but not its rights). `validate_caps` is the
            // fail-closed rights leg for both, run before any thread slot
            // is allocated. Entry admission cannot apply here: a managed
            // thread is created Inactive with no entry point (RSI is the
            // user arg0); entry evidence arrives at SYS_TCB_CONFIGURE.
            if let Err(err) =
                crate::sched::spawn::validate_caps(&[tcb_cap.clone(), cspace_root.clone()])
            {
                crate::serial_println!("[SYSCALL] SYS_TCB_CREATE: {}", err.reason());
                return u64::MAX;
            }

            let priority =
                match crate::cap::space::with_tcb_object_mut(tcb_cap.object_ref, |tcb_obj| {
                    if tcb_obj.bound_thread().is_some() {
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
                    crate::serial_println!("[SYSCALL] SYS_TCB_CREATE: {}", err);
                    return u64::MAX;
                }
                None => {
                    let _ = scheduler::delete_thread_identified(created_identity);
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
            let Some(self_idx) = scheduler::current_thread_idx() else {
                return u64::MAX;
            };
            let own_vspace = match current_vspace_root() {
                Ok(r) => r,
                Err(_) => return u64::MAX,
            };
            let own_cspace = match current_cspace_root() {
                Ok(c) => c.object_ref,
                Err(_) => return u64::MAX,
            };

            if crate::cap::space::cspace_has_tcb_caps(own_cspace) {
                crate::serial_println!(
                    "[SYSCALL] SYS_PROCESS_EXIT: refused — CSpace still owns TCB caps"
                );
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
            if !scheduler::record_pending_exit(self_identity, own_vspace) {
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
            if let Err(err) = crate::cap::space::destroy_cspace(own_cspace) {
                scheduler::cancel_pending_exit(self_identity);
                crate::serial_println!("[SYSCALL] SYS_PROCESS_EXIT: cspace destroy: {}", err);
                return u64::MAX;
            }

            // Mark dying + block permanently. block_current performs the
            // context switch here; nothing after it runs in this context.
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
            // D-door stamp (Lane 3, Wave 3): publish the orderly-exit
            // transition before the permanent switch. The exit door carries
            // no status argument, so the code is 0. First-terminal-wins; a
            // TableFull refusal never blocks the teardown.
            scheduler::note_thread_exit(
                self_identity,
                crate::sched::lifetime::exit_status_word(
                    crate::sched::lifetime::EXIT_CLASS_EXITED,
                    0,
                ),
            );
            crate::serial_println!("[A3] process exit: thread {} exiting", self_idx);
            scheduler::block_current(ThreadState::Inactive);
            // Unreachable in practice: an Inactive thread never resumes.
            u64::MAX
        }
        SYS_EXIT_WAIT => {
            // D-door (Lane 3, Wave 3): wait for a deceased thread's exit
            // notice. RDI = TCB CPtr naming the deceased (READ required).
            // The binding is read stale-tolerant on purpose: a reaped
            // incarnation's staged death stays claimable through its bound
            // identity (the generation barrier rules out ABA confusion), so
            // liveness is NOT required here — only the cap gate is enforced.
            // Returns the status word, or u64::MAX when unresolvable.
            let cap = match lookup_cptr(frame.rdi) {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_EXIT_WAIT: {}", err);
                    return u64::MAX;
                }
            };
            if let Err(deny) =
                crate::sched::lifetime::admit_exit_wait_cap(
                    cap.cap_type == CapType::Tcb,
                    cap.has_right(CapRights::READ),
                )
            {
                crate::serial_println!("[SYSCALL] SYS_EXIT_WAIT: {:?}", deny);
                return u64::MAX;
            }
            let bound = crate::cap::space::with_tcb_object_mut(
                cap.object_ref,
                |tcb_obj| tcb_obj.bound_thread(),
            )
            .flatten();
            let deceased =
                match crate::sched::lifetime::resolve_exit_wait_target(bound) {
                    Ok(identity) => identity,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_EXIT_WAIT: {:?}", err);
                        return u64::MAX;
                    }
                };
            let waiter = match scheduler::current_thread_idx().and_then(|idx| {
                scheduler::with_tcb_mut(idx, |tcb| TcbIdentity::new(idx, tcb.generation))
            }) {
                Some(identity) => identity,
                None => {
                    crate::serial_println!("[SYSCALL] SYS_EXIT_WAIT: no current thread");
                    return u64::MAX;
                }
            };
            // Publish the wait state BEFORE registering (endpoint pattern):
            // a death landing before the switch fence defers the wake
            // instead of losing it.
            let published = scheduler::with_tcb_mut(waiter.index, |tcb| {
                if tcb.generation != waiter.generation
                    || tcb.dying
                    || tcb.state != ThreadState::Running
                {
                    return false;
                }
                tcb.state = ThreadState::BlockedOnReceive;
                tcb.set_reply_target(deceased.index, deceased.generation);
                true
            })
            .unwrap_or(false);
            if !published {
                return u64::MAX;
            }
            match scheduler::exit_wait_register(deceased, waiter) {
                Ok(crate::sched::lifetime::ExitDelivery::Delivered(_)) => {
                    // Death already staged: stay runnable, claim inline.
                    scheduler::unpublish_exit_wait(waiter, deceased);
                }
                Ok(crate::sched::lifetime::ExitDelivery::Parked) => {
                    scheduler::block_current(ThreadState::BlockedOnReceive);
                    scheduler::unpublish_exit_wait(waiter, deceased);
                    // A racing IPC delivery may have woken us instead of the
                    // death notice; the claim below refuses with NotNotified
                    // and the door returns u64::MAX. The message stays queued
                    // for a later RECV.
                }
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_EXIT_WAIT: {:?}", err);
                    scheduler::unpublish_exit_wait(waiter, deceased);
                    return u64::MAX;
                }
                Ok(crate::sched::lifetime::ExitDelivery::Pending) => {
                    // Unreachable: registration never stages a death, it
                    // parks or meets one. Fail closed.
                    crate::serial_println!("[SYSCALL] SYS_EXIT_WAIT: unexpected Pending");
                    scheduler::unpublish_exit_wait(waiter, deceased);
                    return u64::MAX;
                }
            }
            crate::sched::lifetime::ExitWaitResult::from(
                scheduler::exit_wait_claim(deceased, waiter),
            )
            .rax()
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
                Ok(root) => root.object_ref,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_DELETE: {}", err);
                    return u64::MAX;
                }
            };
            let target_identity = match bound_tcb_identity(&tcb_cap) {
                Ok(identity) => identity,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_DELETE: {}", err);
                    return u64::MAX;
                }
            };
            let target_idx = target_identity.index;
            let target_root = match thread_cspace_root_id(target_idx) {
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

            if let Err(err) = scheduler::delete_thread_identified(target_identity) {
                crate::serial_println!("[SYSCALL] SYS_TCB_DELETE: {}", err);
                return u64::MAX;
            }

            let clear_result =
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

            // Identity is captured under the same slot lock that
            // matched the TID: re-reading the generation from the
            // bare index afterwards could bind a recycled slot's
            // new occupant under the requested TID (wave47 ABA fix).
            let target_identity = match scheduler::thread_identity_by_tid(frame.rsi) {
                Some(identity) => identity,
                None => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_BIND_THREAD: target tid not found");
                    return u64::MAX;
                }
            };
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_ref,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_BIND_THREAD: {}", err);
                    return u64::MAX;
                }
            };
            let target_idx = target_identity.index;
            let target_root = match thread_cspace_root_id(target_idx) {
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
                    }
                });

            match result {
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
                Ok(root) => root.object_ref,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SET_PRIORITY: {}", err);
                    return u64::MAX;
                }
            };
            let target_identity = match bound_tcb_identity(&tcb_cap) {
                Ok(identity) => identity,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SET_PRIORITY: {}", err);
                    return u64::MAX;
                }
            };
            let target_idx = target_identity.index;
            let target_root = match thread_cspace_root_id(target_idx) {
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

            if let Err(err) = scheduler::set_thread_priority_identity(target_idx, target_identity.generation, new_priority) {
                crate::serial_println!("[SYSCALL] SYS_TCB_SET_PRIORITY: {}", err);
                return u64::MAX;
            }

            let result = crate::cap::space::with_tcb_object_mut(tcb_cap.object_ref, |tcb_obj| {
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
                Ok(root) => root.object_ref,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SUSPEND: {}", err);
                    return u64::MAX;
                }
            };
            let target_identity = match bound_tcb_identity(&tcb_cap) {
                Ok(identity) => identity,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SUSPEND: {}", err);
                    return u64::MAX;
                }
            };
            let target_idx = target_identity.index;
            let target_root = match thread_cspace_root_id(target_idx) {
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

            match scheduler::suspend_thread_identity(target_idx, target_identity.generation) {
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
                Ok(root) => root.object_ref,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_RESUME: {}", err);
                    return u64::MAX;
                }
            };
            let target_identity = match bound_tcb_identity(&tcb_cap) {
                Ok(identity) => identity,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_RESUME: {}", err);
                    return u64::MAX;
                }
            };
            let target_idx = target_identity.index;
            let target_root = match thread_cspace_root_id(target_idx) {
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

            match scheduler::resume_thread_identity(target_idx, target_identity.generation) {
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
            // R9  = user arg-block ptr, R12 = arg-block len (Lane 3
            //       proc11 carriage extension; zero pair = no args,
            //       the exact pre-extension behavior)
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
                Ok(root) => root.object_ref,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_CONFIGURE: {}", err);
                    return u64::MAX;
                }
            };
            let target_identity = match bound_tcb_identity(&tcb_cap) {
                Ok(identity) => identity,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_CONFIGURE: {}", err);
                    return u64::MAX;
                }
            };
            let target_idx = target_identity.index;
            let target_root = match thread_cspace_root_id(target_idx) {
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
                match scheduler::with_tcb_mut(target_idx, |tcb| {
                    if tcb.generation != target_identity.generation || tcb.dying {
                        PhysAddr::ZERO
                    } else {
                        tcb.vspace_root
                    }
                }) {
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

            // Lane 3 proc5: entry-window admission, fail-closed BEFORE
            // any allocation (auto-provisioned stack below) and before
            // `configure_user_thread_identity` commits the entry. The
            // target VSpace root resolved above is walkable
            // allocation-free: hold the teardown admission guard while
            // `inspect_page` walks read-only, derive the entry page's
            // exec window from the walked levels (every level present,
            // user, executable), and run spawn admission over it.
            // A destroyed/destroying VSpace, an unmapped entry, or a
            // supervisor/NX level refuses with nothing allocated and
            // no identity committed. The commit is separated from
            // this walk by stack provisioning, so the arm re-walks
            // immediately before the commit below (Lane 3 proc6);
            // the narrowed residual gap is documented in
            // sched::spawn module docs.
            if !crate::mm::vmm::vspace_thread_admission_begin(vspace_root) {
                crate::serial_println!("[SYSCALL] SYS_TCB_CONFIGURE: VSpace is being destroyed");
                return u64::MAX;
            }
            let inspection = PageTableManager::new_for_process(vspace_root)
                .inspect_page(VirtAddr::new(entry_point));
            crate::mm::vmm::vspace_thread_admission_end(vspace_root);
            let mut walk_levels = [0u64; 4];
            let mut walk_level_count = 0usize;
            walk_levels[walk_level_count] = inspection.pml4e;
            walk_level_count += 1;
            if let Some(pdpte) = inspection.pdpte {
                walk_levels[walk_level_count] = pdpte;
                walk_level_count += 1;
            }
            if let Some(pde) = inspection.pde {
                walk_levels[walk_level_count] = pde;
                walk_level_count += 1;
            }
            // `pte` is `Some` only at the 4 KiB depth, present or not;
            // appending it unconditionally lets the helper refuse an
            // absent leaf instead of admitting the parent levels.
            if let Some(pte) = inspection.pte {
                walk_levels[walk_level_count] = pte;
                walk_level_count += 1;
            }
            let entry_window = crate::sched::spawn::exec_window_for_pte_walk(
                entry_point,
                &walk_levels[..walk_level_count],
            );
            let mut entry_windows = [crate::sched::spawn::ExecWindow { base: 0, len: 0 }; 1];
            let entry_window_count = match entry_window {
                Some(window) => {
                    entry_windows[0] = window;
                    1
                }
                None => 0,
            };
            if let Err(err) = crate::sched::spawn::validate_entry_mapped(
                entry_point,
                &entry_windows[..entry_window_count],
            ) {
                crate::serial_println!("[SYSCALL] SYS_TCB_CONFIGURE: {}", err.reason());
                return u64::MAX;
            }

            // Lane 3 proc11: argv carriage (CONFIGURE extension,
            // R9 = arg-block ptr, R12 = arg-block len). Zero pair =
            // no args: skip carriage entirely, exactly the
            // pre-extension behavior every existing caller relies
            // on. A carried block runs the proc10 door sequence
            // BEFORE any allocation (stack provisioning below) and
            // before the identity commit: (1) the length leg gates
            // the supplied length before any byte is copied (empty
            // or oversized refuses typed; never truncate-copied);
            // (2) exactly that many bytes copy in from the caller's
            // address space via the stored-plan in-vspace copy-in
            // (proc12, under the caller-held EDIT guard below);
            // (3) the full
            // door-form admission (entry, args, caps — the caps leg
            // over the already WRITE-checked TCB authority cap)
            // re-validates before commit; (4) on commit the Ok
            // branch below stores the block in the target TCB for
            // START delivery (a zero-pair reconfigure clears it).
            let arg_block_carried = !(frame.r9 == 0 && frame.r12 == 0);
            let mut arg_block = [0u8; crate::sched::spawn::MAX_ARG_BLOCK];
            let mut arg_block_len = 0usize;
            if arg_block_carried {
                if let Err(err) = crate::sched::spawn::validate_arg_block_len(frame.r12 as usize)
                {
                    crate::serial_println!("[SYSCALL] SYS_TCB_CONFIGURE: {}", err.reason());
                    return u64::MAX;
                }
                if frame.r9 == 0 {
                    crate::serial_println!(
                        "[SYSCALL] SYS_TCB_CONFIGURE: arg-block ptr is null with non-zero length"
                    );
                    return u64::MAX;
                }
                arg_block_len = frame.r12 as usize;
                // Lane 3 proc12: stored-plan copy-in from the CALLER
                // space (the proc11 active-space copy could only read
                // the caller's mapping). Mirror the SYS_CALL wrapper
                // shape (sec7 fix (a)): take the page-table edit lock
                // BEFORE the source-owner (caller) THREADS lock and
                // hold it across the whole with_tcb_mut section, so
                // EDIT spans the copy core's pass-2a re-validation
                // and pass-2b execution. The caller vspace root is
                // read from the caller's own TCB inside that span.
                // Outcomes are captured and handled after both guards
                // drop: no logging under EDIT.
                let caller_idx = match scheduler::current_thread_idx() {
                    Some(idx) => idx,
                    None => {
                        crate::serial_println!(
                            "[SYSCALL] SYS_TCB_CONFIGURE: no current thread"
                        );
                        return u64::MAX;
                    }
                };
                let mut copy_err: Option<crate::mm::usercopy::UserCopyError> = None;
                let mut caller_no_vspace = false;
                let mut caller_thread_found = false;
                crate::mm::vmm::with_page_table_edit_locked(|| {
                    scheduler::with_tcb_mut(caller_idx, |tcb| {
                        caller_thread_found = true;
                        let caller_vspace = tcb.vspace_root;
                        if caller_vspace == PhysAddr::ZERO {
                            caller_no_vspace = true;
                            return;
                        }
                        if let Err(err) = crate::mm::usercopy::copy_from_user_in_vspace(
                            caller_vspace,
                            frame.r9,
                            &mut arg_block[..arg_block_len],
                        ) {
                            copy_err = Some(err);
                        }
                    });
                });
                if !caller_thread_found {
                    crate::serial_println!(
                        "[SYSCALL] SYS_TCB_CONFIGURE: caller thread not found"
                    );
                    return u64::MAX;
                }
                if caller_no_vspace {
                    crate::serial_println!(
                        "[SYSCALL] SYS_TCB_CONFIGURE: caller has no VSpace root"
                    );
                    return u64::MAX;
                }
                if let Some(err) = copy_err {
                    crate::serial_println!("[SYSCALL] SYS_TCB_CONFIGURE: {}", err);
                    return u64::MAX;
                }
                if let Err(err) = crate::sched::spawn::validate_entry_args_and_caps(
                    entry_point,
                    &arg_block[..arg_block_len],
                    &[tcb_cap.clone()],
                    &entry_windows[..entry_window_count],
                ) {
                    crate::serial_println!("[SYSCALL] SYS_TCB_CONFIGURE: {}", err.reason());
                    return u64::MAX;
                }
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

            // Previous provisioned stack, read BEFORE provisioning
            // (wave47 lane3): the deterministic stack VA means a
            // reconfigure targets the same VA, and provisioning
            // over the live previous mapping then releasing the
            // previous stack unmapped the NEW stack and leaked
            // its frame (and a commit refusal after the overwrite
            // destroyed the previous mapping too). Reuse the
            // previous frame in place; refuse to overwrite any
            // other live mapping at the auto-stack VA.
            let previous_provisioned = scheduler::with_tcb_mut(target_idx, |tcb| {
                if tcb.generation != target_identity.generation || tcb.dying {
                    return None;
                }
                tcb.provisioned_user_stack
                    .map(|phys| (tcb.vspace_root, phys, tcb.provisioned_user_stack_va))
            })
            .unwrap_or(None);

            // ── Auto-provision user stack when stack_top == 0 ────────
            let (final_stack_top, provisioned, reused_previous_stack) = if user_stack_top == 0 {
                // Deterministic per-thread stack VA: descending from 0x7FFE_FFFF_0000
                // Each thread gets 2 pages of VA spacing (1 page stack + 1 page guard).
                let stack_va_base =
                    0x7FFE_FFFF_0000u64.wrapping_sub((target_idx as u64) * 2 * PAGE_SIZE);
                let stack_va = VirtAddr::new(stack_va_base - PAGE_SIZE);
                let provisioned_top = stack_va.as_u64() + PAGE_SIZE;

                if let Some((old_vspace, old_phys, old_va)) = previous_provisioned {
                    if old_vspace == vspace_root && old_va == stack_va.as_u64() {
                        // Lane 8 ressalva (wave47): the record alone
                        // does not prove the PTE still names the
                        // recorded frame — the VSpace owner may have
                        // unmapped or remapped the deterministic VA
                        // since provisioning, in which case old_phys
                        // may now serve another purpose and zeroing
                        // it would corrupt a foreign frame, and the
                        // delivered stack top would name an unmapped
                        // or foreign page. Reuse only when the live
                        // translation still resolves to the recorded
                        // frame; otherwise refuse fail-closed with
                        // zero mutation (record and mapping both
                        // untouched) rather than provisioning over
                        // an unknown state.
                        if PageTableManager::new_for_process(vspace_root).translate(stack_va)
                            != Some(old_phys)
                        {
                            crate::serial_println!(
                                "[SYSCALL] SYS_TCB_CONFIGURE: previous auto-stack VA no longer maps the recorded frame; refusing reuse"
                            );
                            return u64::MAX;
                        }
                        // Reuse in place: zero for the fresh entry,
                        // ownership stays with the existing record;
                        // refusal cleanup below must not release it.
                        unsafe {
                            let ptr = (old_phys.as_u64() + DIRECT_MAP_OFFSET) as *mut u8;
                            core::ptr::write_bytes(ptr, 0, PAGE_SIZE as usize);
                        }
                        (provisioned_top, Some((old_phys, old_va)), true)
                    } else if PageTableManager::new_for_process(vspace_root)
                        .translate(stack_va)
                        .is_some()
                    {
                        crate::serial_println!(
                            "[SYSCALL] SYS_TCB_CONFIGURE: auto-stack VA already mapped"
                        );
                        return u64::MAX;
                    } else {
                        let stack_phys = match provision_stack_frame(vspace_root, stack_va) {
                        Ok(phys) => phys,
                        Err(code) => return code,
                    };
                        (provisioned_top, Some((stack_phys, stack_va.as_u64())), false)
                    }
                } else if PageTableManager::new_for_process(vspace_root)
                    .translate(stack_va)
                    .is_some()
                {
                    crate::serial_println!(
                        "[SYSCALL] SYS_TCB_CONFIGURE: auto-stack VA already mapped"
                    );
                    return u64::MAX;
                } else {
                    let stack_phys = match provision_stack_frame(vspace_root, stack_va) {
                        Ok(phys) => phys,
                        Err(code) => return code,
                    };
                    (provisioned_top, Some((stack_phys, stack_va.as_u64())), false)
                }
            } else {
                (user_stack_top, None, false)
            };

            // Lane 3 proc6: TOCTOU narrowing (arm-only). The first
            // walk above is separated from the identity commit by
            // stack provisioning, so a concurrent owner
            // unmap/remap of the entry page in between would race
            // the commit. Immediately before the commit, re-walk
            // the entry under a fresh admission guard and
            // re-validate: the fresh walked levels must match the
            // first walk (accessed/dirty bits masked out — the CPU
            // may set them without any owner edit) and the fresh
            // exec window must re-pass spawn admission. Any
            // divergence (unmapped, remapped, supervisor, or NX)
            // refuses fail-closed with zero identity change; a
            // stack provisioned above is released, mirroring the
            // commit-failure cleanup below. Proc7: the checked
            // funnel call below re-walks a third time under its
            // own admission guard immediately before committing
            // (see sched::spawn module docs for the remaining
            // funnel-internal residual).
            let reinspection = if crate::mm::vmm::vspace_thread_admission_begin(vspace_root) {
                let walked = PageTableManager::new_for_process(vspace_root)
                    .inspect_page(VirtAddr::new(entry_point));
                crate::mm::vmm::vspace_thread_admission_end(vspace_root);
                Some(walked)
            } else {
                None
            };
            let mut re_walk_levels = [0u64; 4];
            let mut re_walk_level_count = 0usize;
            if let Some(re) = &reinspection {
                re_walk_levels[re_walk_level_count] = re.pml4e;
                re_walk_level_count += 1;
                if let Some(pdpte) = re.pdpte {
                    re_walk_levels[re_walk_level_count] = pdpte;
                    re_walk_level_count += 1;
                }
                if let Some(pde) = re.pde {
                    re_walk_levels[re_walk_level_count] = pde;
                    re_walk_level_count += 1;
                }
                if let Some(pte) = re.pte {
                    re_walk_levels[re_walk_level_count] = pte;
                    re_walk_level_count += 1;
                }
            }
            let re_entry_window = crate::sched::spawn::exec_window_for_pte_walk(
                entry_point,
                &re_walk_levels[..re_walk_level_count],
            );
            // Accessed/dirty masking is shared with the funnel
            // check via `spawn::walk_levels_unchanged`.
            let walk_unchanged = reinspection.is_some()
                && re_entry_window == entry_window
                && crate::sched::spawn::walk_levels_unchanged(
                    &walk_levels[..walk_level_count],
                    &re_walk_levels[..re_walk_level_count],
                );
            let mut re_entry_windows = [crate::sched::spawn::ExecWindow { base: 0, len: 0 }; 1];
            let re_entry_window_count = match re_entry_window {
                Some(window) => {
                    re_entry_windows[0] = window;
                    1
                }
                None => 0,
            };
            let revalidation = crate::sched::spawn::validate_entry_mapped(
                entry_point,
                &re_entry_windows[..re_entry_window_count],
            );
            if !walk_unchanged || revalidation.is_err() {
                // Clean up provisioned stack, as on commit failure.
                if !reused_previous_stack {
                    if let Some((phys, va)) = provisioned {
                        release_provisioned_user_stack(vspace_root, phys, va);
                    }
                }
                let reason = if reinspection.is_none() {
                    "VSpace is being destroyed"
                } else {
                    match revalidation {
                        Err(err) => err.reason(),
                        Ok(()) => crate::sched::spawn::SpawnError::EntryPointUnmapped.reason(),
                    }
                };
                crate::serial_println!("[SYSCALL] SYS_TCB_CONFIGURE: {}", reason);
                return u64::MAX;
            }

            // Proc7: checked funnel entry — the funnel re-walks
            // under its own admission guard against the first
            // walk's levels as baseline before committing; a
            // funnel refusal lands in the Err branch below and
            // releases the provisioned stack exactly as any
            // commit failure does.
            match scheduler::configure_user_thread_identity_checked(
                target_idx,
                target_identity.generation,
                entry_point,
                final_stack_top,
                vspace_root,
                cspace_root_override,
                &walk_levels[..walk_level_count],
            ) {
                Ok(()) => {
                    if !reused_previous_stack {
                        if let Some((old_vspace, old_phys, old_va)) = previous_provisioned {
                            let replaced = provisioned
                            .map(|(new_phys, new_va)| new_phys == old_phys && new_va == old_va)
                            .unwrap_or(false);
                            if !replaced {
                                release_provisioned_user_stack(old_vspace, old_phys, old_va);
                            }
                        }
                    }

                    scheduler::with_tcb_mut(target_idx, |tcb| {
                        if tcb.generation != target_identity.generation || tcb.dying {
                            return;
                        }
                        if let Some((phys, va)) = provisioned {
                            tcb.provisioned_user_stack = Some(phys);
                            tcb.provisioned_user_stack_va = va;
                        } else {
                            tcb.provisioned_user_stack = None;
                            tcb.provisioned_user_stack_va = 0;
                        }
                        // Proc11 carriage store (commit succeeded):
                        // retain the admitted block for START
                        // delivery; zero-pair reconfigures clear any
                        // previously carried block.
                        tcb.arg_block = arg_block;
                        tcb.arg_block_len = arg_block_len;
                    });

                    // Return provisioned stack top (or 0 for manually-specified stacks).
                    if user_stack_top == 0 {
                        final_stack_top
                    } else {
                        0
                    }
                }
                Err(err) => {
                    // Clean up provisioned stack on configure
                    // failure (never a reused previous stack: the
                    // existing record still owns it).
                    if !reused_previous_stack {
                        if let Some((phys, va)) = provisioned {
                            release_provisioned_user_stack(vspace_root, phys, va);
                        }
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
                Ok(root) => root.object_ref,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_START: {}", err);
                    return u64::MAX;
                }
            };
            let target_identity = match bound_tcb_identity(&tcb_cap) {
                Ok(identity) => identity,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_START: {}", err);
                    return u64::MAX;
                }
            };
            let target_idx = target_identity.index;
            let target_root = match thread_cspace_root_id(target_idx) {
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

            match scheduler::start_thread_identity(target_idx, target_identity.generation) {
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
            let new_rights = CapRights::from_bits(frame.r10 as u32);
            let badge = frame.r8;

            let root = match current_cspace_root() {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_MINT: {}", err);
                    return u64::MAX;
                }
            };

            match crate::cap::space::mint_cap_to_cnode_slot(
                root.object_ref,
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

            match crate::cap::space::move_cap_between_slots(
                root.object_ref,
                frame.rdi,
                frame.rsi,
                dest_slot,
            ) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_MOVE: {}", err);
                    u64::MAX
                }
            }
        }
        SYS_CNODE_REVOKE => {
            // RDI = target cap CPtr (root CNode slot)
            let root = match current_cspace_root() {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_REVOKE: {}", err);
                    return u64::MAX;
                }
            };
            match revoke_cap_with_ioport_refresh(root.object_ref, frame.rdi) {
                Ok(_) => 0,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_REVOKE: {}", err);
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

            let waiter =
                match crate::cap::space::with_notification_mut(notif_cap.object_ref, |notif| {
                    notif.signal(bits)
                }) {
                    Some(w) => w,
                    None => {
                        crate::serial_println!("[SYSCALL] SYS_SIGNAL: invalid notification object");
                        return u64::MAX;
                    }
                };

            #[cfg(feature = "r01c2-smp-migration")]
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

            let result =
                match crate::cap::space::with_notification_mut(notif_cap.object_ref, |notif| {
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
                Ok(root) => root.object_ref,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SET_FAULT_HANDLER: {}", err);
                    return u64::MAX;
                }
            };
            let target_identity = match bound_tcb_identity(&tcb_cap) {
                Ok(identity) => identity,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_SET_FAULT_HANDLER: {}", err);
                    return u64::MAX;
                }
            };
            let target_idx = target_identity.index;
            let target_root = match thread_cspace_root_id(target_idx) {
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

            let stored = scheduler::with_tcb_mut(target_idx, |tcb| {
                if tcb.generation != target_identity.generation || tcb.dying {
                    return false;
                }
                tcb.set_fault_handler(ep_cap);
                true
            })
            .unwrap_or(false);
            if stored { 0 } else { u64::MAX }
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
                Ok(root) => root.object_ref,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_FAULT_GET_SNAPSHOT: {}", err);
                    return u64::MAX;
                }
            };
            let target_identity = match bound_tcb_identity(&tcb_cap) {
                Ok(identity) => identity,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_FAULT_GET_SNAPSHOT: {}", err);
                    return u64::MAX;
                }
            };
            let target_idx = target_identity.index;
            let target_root = match thread_cspace_root_id(target_idx) {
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

            let snapshot = match scheduler::with_tcb_mut(target_idx, |tcb| {
                if tcb.generation != target_identity.generation || tcb.dying {
                    None
                } else {
                    tcb.fault_snapshot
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

            // Lane 7 sec11: EDIT-before-copy (no lock held here;
            // result captured, logged after the guard drops).
            // Lane 7 sec15: first guard-held take (same span as the
            // former closure wrap: take, copy, drop, then match).
            let _edit = crate::mm::vmm::lock_page_table_edit();
            let copy_result = write_fault_snapshot_output(frame.rsi, snapshot);
            drop(_edit);
            match copy_result {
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
                Ok(root) => root.object_ref,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_FAULT_REPLY: {}", err);
                    return u64::MAX;
                }
            };
            let target_identity = match bound_tcb_identity(&tcb_cap) {
                Ok(identity) => identity,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_TCB_FAULT_REPLY: {}", err);
                    return u64::MAX;
                }
            };
            let target_idx = target_identity.index;
            let target_root = match thread_cspace_root_id(target_idx) {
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

            match scheduler::fault_reply_thread_identity(target_idx, target_identity.generation, frame.rsi, restart_entry, fault_patch) {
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
                Ok(root) => root.object_ref,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_VSPACE_CREATE: {}", err);
                    return u64::MAX;
                }
            };
            let color = crate::sched::scheduler::current_thread_cache_color();
            match crate::mm::vmm::create_new_vspace(color) {
                Some(pml4_phys) => {
                    register_created_vspace(pml4_phys, caller_root);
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
                Ok(root) => root.object_ref,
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

            let mapped = crate::cap::space::with_frame_mut(frame_cap.object_ref, |frame_obj| {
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
                if let Some(err) = crate::cap::space::frame_map_classification_refusal(
                    frame_cap.cap_type,
                    is_ram,
                ) {
                    return Err(err);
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

                // Adjust pte_flags by cacheability class: RAM stays
                // cacheable, non-RAM never does (N14).
                let mut final_pte_flags = pte_flags;
                match crate::cap::space::frame_map_cacheability(
                    is_ram,
                    (map_flags & FRAME_MAP_WC) != 0,
                ) {
                    crate::cap::space::FrameMapCacheability::Cacheable => {}
                    crate::cap::space::FrameMapCacheability::WriteCombining => {
                        final_pte_flags = final_pte_flags | PageFlags::PAT;
                    }
                    crate::cap::space::FrameMapCacheability::NoCacheWriteThrough => {
                        final_pte_flags =
                            final_pte_flags | PageFlags::NO_CACHE | PageFlags::WRITE_THROUGH;
                    }
                }

                // Wave47 lane3: same metadata-full refusal as
                // SYS_FRAME_MAP, before the PTE is installed.
                if !frame_obj.has_free_mapping_slot() {
                    return Err("frame mapping metadata table full");
                }
                vmm.map_page(VirtAddr::new(user_vaddr), frame_phys, final_pte_flags)
                    .map_err(|_| "page table allocation failed")?;
                if !frame_obj.add_mapping(target_vspace, user_vaddr, map_flags, caller_root) {
                    let _ = vmm.unmap_page(VirtAddr::new(user_vaddr));
                    return Err("frame mapping metadata table full");
                }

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
        SYS_IOPORT_ENABLE => {
            // RDI = TCB CPtr of target thread
            // RSI = IoPort capability CPtr
            let Some(_ioport_guard) = IOPORT_CAP_MUTATION.try_lock() else {
                return u64::MAX;
            };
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
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_ref,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_IOPORT_ENABLE: {}", err);
                    return u64::MAX;
                }
            };
            let target_identity = match bound_tcb_identity(&tcb_cap) {
                Ok(identity) => identity,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_IOPORT_ENABLE: {}", err);
                    return u64::MAX;
                }
            };
            let target_idx = target_identity.index;
            let target_root = match thread_cspace_root_id(target_idx) {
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

            let ioport_cap = match crate::cap::space::lookup_cap(caller_root, frame.rsi) {
                Some(cap) if cap.cap_type == CapType::IoPort && cap.has_right(CapRights::READ) => {
                    cap
                }
                _ => {
                    crate::serial_println!("[SYSCALL] SYS_IOPORT_ENABLE: IoPort cap lookup failed");
                    return u64::MAX;
                }
            };

            let start = (ioport_cap.object_ref & 0xFFFF) as u16;
            let end = ((ioport_cap.object_ref >> 16) & 0xFFFF) as u16;
            if start > end {
                crate::serial_println!("[SYSCALL] SYS_IOPORT_ENABLE: invalid IoPort range");
                return u64::MAX;
            }

            let result = scheduler::with_tcb_mut(target_idx, |tcb| {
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

            let irq = (interrupt_cap.object_ref & 0xFFFF) as u8;
            let notification_id = notification_cap.object_ref;
            let badge = frame.rdx;

            // Lane 7 Wave-6: record the binder as the binding's owner so
            // thread teardown can release exactly this thread's bindings.
            // `current_idx` is the dispatcher's already-resolved caller; no
            // thread context (or a vanished TCB) binds unowned and is never
            // auto-released, as before.
            let owner = current_idx.and_then(|idx| {
                scheduler::with_tcb_mut(idx, |tcb| tcb.generation)
                    .map(|owner_gen| (idx, owner_gen))
            });

            // Lane 7 Wave-9 (adapted from preserved WIP beed3cce3):
            // BOUND_INTERRUPTS is also locked in IRQ context
            // (trigger_hardware_interrupt via IDT vectors 33-47 and the
            // timer tick). Mask interrupts around this thread-context
            // critical section so a timer IRQ cannot land inside it and
            // wedge uniprocessor on the spinlock. configure_irq stays
            // under the registry lock exactly as before; the IRQ-context
            // trigger path is intentionally left lock-only (it must
            // never mask). The teardown release in abi.rs takes the
            // same discipline.
            crate::arch::x86_64::interrupts::without_interrupts(|| {
                let mut registry = BOUND_INTERRUPTS.lock();
                match irq_registry::bind_slot(
                    &mut registry,
                    irq,
                    notification_id,
                    badge,
                    owner.map(|(idx, _)| idx),
                    owner.map(|(_, owner_gen)| owner_gen).unwrap_or(0),
                ) {
                    Err(BindError::AlreadyBound) => {
                        crate::serial_println!(
                            "[SYSCALL] SYS_INTERRUPT_BIND: IRQ {} is already bound",
                            irq
                        );
                        u64::MAX
                    }
                    Err(BindError::Full) => {
                        crate::serial_println!(
                            "[SYSCALL] SYS_INTERRUPT_BIND: BOUND_INTERRUPTS registry full"
                        );
                        u64::MAX
                    }
                    Ok(()) => {
                        let vector = crate::arch::x86_64::pic::IRQ_BASE + irq;
                        crate::arch::x86_64::ioapic::configure_irq(irq, vector, 0, true);

                        crate::serial_println!(
                            "[SYSCALL] SYS_INTERRUPT_BIND: Bound IRQ {} to Notification {} with badge {:#x}",
                            irq,
                            notification_id,
                            badge
                        );
                        0
                    }
                }
            })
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

            let extra_words = frame.r10 as usize;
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

            let extra_caps = frame.r9 as usize;
            if extra_caps > 0 {
                let root = match current_cspace_root() {
                    Ok(cap) => cap,
                    Err(err) => {
                        crate::serial_println!("[SYSCALL] SYS_CALL: {}", err);
                        return u64::MAX;
                    }
                };
                match resolve_send_caps(root.object_ref, extra_caps, frame.r12) {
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

            // Stage the endpoint badge on the message itself: every queued
            // copy (pending_ipc, requeued BlockedOnSend staging) and the
            // fastpath RecvOutput must name the same badge the rendezvous
            // path delivers. Chained SYS_REPLY_RECV readers re-read the
            // staged copy instead of tcb.ipc_badge.
            msg.badge = endpoint_cap.badge;

            let receiver =
                crate::cap::space::with_endpoint_mut(endpoint_cap.object_ref, |ep| ep.pop_recv())
                    .flatten();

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
                    crate::cap::space::with_endpoint_mut(endpoint_cap.object_ref, |ep| {
                        ep.push_recv(rx_idx);
                    });
                    arm_ipc_timeout_from_frame(frame); scheduler::block_current(ThreadState::BlockedOnSend); if ipc_timed_out() { return SYS_ERR_IPC_TIMEOUT; }
                    return unsafe { core::ptr::read_volatile(&frame.rax) };
                }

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

                if rx_frame_addr != 0 {
                    let rx_frame = unsafe { &mut *(rx_frame_addr as *mut SyscallFrame) };
                    if rx_frame.rax == SYS_RECV {
                        // For SYS_RECV, we must deliver via pending_ipc because SYS_RECV resumption path
                        // expects to pull the message from pending_ipc.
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
                        #[cfg(feature = "r01b-runtime-ipc")]
                        r01b3_trace::event(
                            "PENDING_BEFORE_SET",
                            endpoint_cap.object_ref,
                            Some(sender_idx),
                            Some(rx_idx),
                        );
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
                        #[cfg(feature = "r01b-runtime-ipc")]
                        r01b3_trace::event(
                            "PENDING_AFTER_SET",
                            endpoint_cap.object_ref,
                            Some(sender_idx),
                            Some(rx_idx),
                        );
                        scheduler::with_tcb_mut(sender_idx, |tcb| {
                            if tcb.generation == sender_generation {
                                tcb.set_reply_target(rx_idx, rx_gen);
                            }
                        });
                        scheduler::unblock_thread_exact(rx_idx, rx_gen);
                        arm_ipc_timeout_from_frame(frame); scheduler::block_current(ThreadState::BlockedOnReceive); if ipc_timed_out() { return SYS_ERR_IPC_TIMEOUT; }
                        unsafe { core::ptr::read_volatile(&frame.rax) }
                    } else if rx_frame.rax == SYS_REPLY_RECV {
                        // Fastpath direct copy for SYS_REPLY_RECV.
                        // Frame-path scoped by design, so intentionally
                        // untraced: this handoff stages no pending_ipc (the
                        // Blocked resume takes None and returns the frame
                        // written here), leaving no staged state for
                        // PENDING_BEFORE/AFTER_SET to bracket and no
                        // TRANSFER_COMMIT to emit (that marker brackets the
                        // deposit-then-stage commit of the pending path; a
                        // lone COMMIT here would break its 1:1 pairing).
                        // The frame write and the Ready publish below commit
                        // atomically under the peer TCB lock (T5).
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

                        // T5 + Lane 7 sec9 (sec7 fix (a)): all peer
                        // SyscallFrame writes and the user copy must run
                        // while we hold the peer's THREADS lock, and the
                        // page-table edit lock is taken BEFORE that peer
                        // lock (EDIT -> THREADS, matching the shootdown
                        // sweep edge) so EDIT spans the copy's re-validate
                        // + execute. Copy errors are captured and logged
                        // after both guards drop: no serial under EDIT.
                        let mut copy_err: Option<crate::mm::usercopy::UserCopyError> = None;
                        let mut no_vspace = false;
                        let frame_result =
                            crate::mm::vmm::with_page_table_edit_locked(|| {
                                scheduler::with_tcb_mut(rx_idx, |tcb| {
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
                                                copy_err = Some(err);
                                            }
                                        } else {
                                            no_vspace = true;
                                        }
                                    }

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
                                })
                            });
                        if let Some(err) = copy_err {
                            crate::serial_println!(
                                "[SYSCALL] SYS_CALL copy_to_user failed: {}",
                                err
                            );
                        } else if no_vspace {
                            crate::serial_println!(
                                "[SYSCALL] SYS_CALL copy_to_user failed: receiver has no VSpace"
                            );
                        }

                        match frame_result {
                            Some(Some(true)) => {
                                scheduler::with_tcb_mut(sender_idx, |tcb| {
                                    if tcb.generation == sender_generation {
                                        tcb.set_reply_target(rx_idx, rx_gen);
                                    }
                                });
                                scheduler::unblock_thread_exact(rx_idx, rx_gen);
                                arm_ipc_timeout_from_frame(frame); scheduler::block_current(ThreadState::BlockedOnReceive); if ipc_timed_out() { return SYS_ERR_IPC_TIMEOUT; }
                                unsafe { core::ptr::read_volatile(&frame.rax) }
                            }
                            Some(Some(false)) => {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_CALL: receiver frame stale before write, requeueing"
                                );
                                if crate::cap::space::with_endpoint_mut(
                                    endpoint_cap.object_ref,
                                    |ep| ep.push_recv(rx_idx),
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
                                if crate::cap::space::with_endpoint_mut(
                                    endpoint_cap.object_ref,
                                    |ep| ep.push_send(sender_idx),
                                )
                                .is_none()
                                {
                                    crate::serial_println!(
                                        "[SYSCALL] SYS_CALL: failed to requeue sender"
                                    );
                                    return u64::MAX;
                                }
                                arm_ipc_timeout_from_frame(frame); scheduler::block_current(ThreadState::BlockedOnSend); if ipc_timed_out() { return SYS_ERR_IPC_TIMEOUT; }
                                unsafe { core::ptr::read_volatile(&frame.rax) }
                            }
                            _ => {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_CALL: receiver slot {} reused before frame write",
                                    rx_idx
                                );
                                scheduler::with_tcb_mut(sender_idx, |tcb| {
                                    tcb.ipc_message = msg.clone();
                                    tcb.ipc_badge = endpoint_cap.badge;
                                    tcb.state = ThreadState::BlockedOnSend;
                                });
                                if crate::cap::space::with_endpoint_mut(
                                    endpoint_cap.object_ref,
                                    |ep| ep.push_send(sender_idx),
                                )
                                .is_none()
                                {
                                    crate::serial_println!(
                                        "[SYSCALL] SYS_CALL: failed to requeue sender"
                                    );
                                    return u64::MAX;
                                }
                                arm_ipc_timeout_from_frame(frame); scheduler::block_current(ThreadState::BlockedOnSend); if ipc_timed_out() { return SYS_ERR_IPC_TIMEOUT; }
                                unsafe { core::ptr::read_volatile(&frame.rax) }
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
                            tcb.clear_reply_target();
                        });
                        let _ =
                            crate::cap::space::with_endpoint_mut(endpoint_cap.object_ref, |ep| {
                                ep.push_recv(rx_idx)
                            });
                        scheduler::with_tcb_mut(sender_idx, |tcb| {
                            tcb.ipc_message = msg.clone();
                            tcb.ipc_badge = endpoint_cap.badge;
                            tcb.state = ThreadState::BlockedOnSend;
                        });
                        if crate::cap::space::with_endpoint_mut(endpoint_cap.object_ref, |ep| {
                            ep.push_send(sender_idx);
                        })
                        .is_none()
                        {
                            crate::serial_println!("[SYSCALL] SYS_CALL: failed to requeue sender");
                            return u64::MAX;
                        }
                        arm_ipc_timeout_from_frame(frame); scheduler::block_current(ThreadState::BlockedOnSend); if ipc_timed_out() { return SYS_ERR_IPC_TIMEOUT; }
                        unsafe { core::ptr::read_volatile(&frame.rax) }
                    }
                } else {
                    crate::serial_println!(
                        "[SYSCALL] SYS_CALL: receiver {} has no saved syscall frame",
                        rx_idx
                    );
                    // T4d: requeue the popped receiver before requeuing the sender.
                    scheduler::with_tcb_mut(rx_idx, |tcb| {
                        tcb.clear_reply_target();
                    });
                    let _ = crate::cap::space::with_endpoint_mut(endpoint_cap.object_ref, |ep| {
                        ep.push_recv(rx_idx)
                    });
                    scheduler::with_tcb_mut(sender_idx, |tcb| {
                        tcb.ipc_message = msg.clone();
                        tcb.ipc_badge = endpoint_cap.badge;
                        tcb.state = ThreadState::BlockedOnSend;
                    });
                    if crate::cap::space::with_endpoint_mut(endpoint_cap.object_ref, |ep| {
                        ep.push_send(sender_idx);
                    })
                    .is_none()
                    {
                        crate::serial_println!("[SYSCALL] SYS_CALL: failed to requeue sender");
                        return u64::MAX;
                    }
                    arm_ipc_timeout_from_frame(frame); scheduler::block_current(ThreadState::BlockedOnSend); if ipc_timed_out() { return SYS_ERR_IPC_TIMEOUT; }
                    unsafe { core::ptr::read_volatile(&frame.rax) }
                }
            } else {
                let result = crate::cap::space::with_endpoint_mut(endpoint_cap.object_ref, |ep| {
                    ep.send(sender_idx, msg, endpoint_cap.badge)
                });
                match result {
                    Some(SendResult::Blocked) => {
                        arm_ipc_timeout_from_frame(frame); scheduler::block_current(ThreadState::BlockedOnSend); if ipc_timed_out() { return SYS_ERR_IPC_TIMEOUT; }
                        unsafe { core::ptr::read_volatile(&frame.rax) }
                    }
                    _ => {
                        crate::serial_println!("[SYSCALL] SYS_CALL: send failed");
                        u64::MAX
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

            let server_idx = match scheduler::current_thread_idx() {
                Some(idx) => idx,
                None => {
                    crate::serial_println!("[SYSCALL] SYS_REPLY_RECV: no current thread");
                    return u64::MAX;
                }
            };

            scheduler::with_tcb_mut(server_idx, |tcb| {
                tcb.ipc_receive_window = if recv_window != 0 {
                    Some(recv_window)
                } else {
                    None
                };
            });

            let extra_words = frame.r10 as usize;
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

                        // T5 + Lane 7 sec9 (sec7 fix (a)): the peer
                        // SyscallFrame writes and user copy must run while
                        // we hold the peer's THREADS lock, and the
                        // page-table edit lock is taken BEFORE that peer
                        // lock (EDIT -> THREADS, matching the shootdown
                        // sweep edge) so EDIT spans the copy's re-validate
                        // + execute. `try_deposit` is already done;
                        // re-verify the slot before touching the frame.
                        // Copy errors are captured and logged after both
                        // guards drop: no serial under EDIT.
                        let mut copy_err: Option<crate::mm::usercopy::UserCopyError> = None;
                        let mut no_vspace = false;
                        let frame_result =
                            crate::mm::vmm::with_page_table_edit_locked(|| {
                                scheduler::with_tcb_mut(tx_idx, |tcb| {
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
                                                    copy_err = Some(err);
                                                }
                                            } else {
                                                no_vspace = true;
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
                                })
                            });
                        if let Some(err) = copy_err {
                            crate::serial_println!(
                                "[SYSCALL] SYS_REPLY_RECV copy_to_user failed: {}",
                                err
                            );
                        } else if no_vspace {
                            crate::serial_println!(
                                "[SYSCALL] SYS_REPLY_RECV copy_to_user failed: target has no VSpace"
                            );
                        }

                        if !frame_result.flatten().unwrap_or(false) {
                            crate::serial_println!(
                                "[SYSCALL] SYS_REPLY_RECV: reply target {} reused before frame write",
                                tx_idx
                            );
                            scheduler::with_tcb_mut(server_idx, |tcb| {
                                tcb.set_reply_target(reply_target.index, reply_target.generation)
                            });
                            return u64::MAX;
                        }
                    }

                    let next_client =
                        crate::cap::space::with_endpoint_mut(endpoint_cap.object_ref, |ep| {
                            ep.pop_send()
                        })
                        .flatten();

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
                                    };

                                let rx_out_ptr = frame.r14;
                                if rx_out_ptr != 0 {
                                    // Lane 7 sec11: EDIT-before-copy (no lock
                                    // held here; logged after the guard drops).
                                    // Lane 7 sec16: second guard-held take
                                    // (same span as the former closure wrap:
                                    // take, copy, drop, then match).
                                    let _edit = crate::mm::vmm::lock_page_table_edit();
                                    let copy_result = write_recv_output(
                                        rx_out_ptr, next_tid, &msg, &cap_slots, cap_count,
                                    );
                                    drop(_edit);
                                    if let Err(err) = copy_result {
                                        crate::serial_println!(
                                            "[SYSCALL] SYS_REPLY_RECV chained copy_to_user failed: {}",
                                            err
                                        );
                                    }
                                }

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

                                if is_syscall {
                                    scheduler::with_tcb_mut(server_idx, |tcb| {
                                        tcb.set_reply_target(next_idx, next_gen)
                                    });
                                    scheduler::with_tcb_mut(next_idx, |tcb| {
                                        if tcb.generation == next_gen && !tcb.dying {
                                            tcb.state = ThreadState::BlockedOnReceive;
                                            tcb.set_reply_target(
                                                server_idx,
                                                server_generation,
                                            );
                                        }
                                    });
                                } else {
                                    scheduler::unblock_thread_exact(next_idx, next_gen);
                                }
                                scheduler::unblock_thread_exact(tx_idx, tx_gen);
                                msg.words[0]
                            }
                            None => {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_REPLY_RECV: chained client {} has no frame; dropping chain",
                                    next_idx
                                );
                                scheduler::unblock_thread_exact(tx_idx, tx_gen);
                                u64::MAX
                            }
                        }
                    } else {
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
                            let (cap_slots, cap_count) =
                                match try_deposit_received_caps(sender_idx, server_idx, &message)
                                {
                                    Ok(result) => result,
                                    Err(err) => {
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
                                    tcb.set_reply_target(server_idx, server_generation);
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

                            let rx_out_ptr = frame.r14;
                            if rx_out_ptr != 0 {
                                let sender_tid =
                                    scheduler::with_tcb_mut(sender_idx, |tcb| tcb.tid).unwrap_or(0);
                                let copy_result =
                                    crate::mm::vmm::with_page_table_edit_locked(|| {
                                        write_recv_output(
                                            rx_out_ptr,
                                            sender_tid,
                                            &message,
                                            &cap_slots,
                                            cap_count,
                                        )
                                    });
                                if let Err(err) = copy_result {
                                    crate::serial_println!(
                                        "[SYSCALL] SYS_REPLY_RECV copy_to_user failed: {}",
                                        err
                                    );
                                }
                            }

                            frame.rdx = message.info.label;
                            frame.rsi =
                                scheduler::with_tcb_mut(sender_idx, |tcb| tcb.tid).unwrap_or(0);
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
                                    let resumed_generation = scheduler::with_tcb_mut(
                                        resumed_idx,
                                        |tcb| tcb.generation,
                                    )
                                    .unwrap_or(0);
                                    scheduler::with_tcb_mut(pending.sender_idx, |tcb| {
                                        if tcb.generation == pending.sender_generation
                                            && !tcb.dying
                                        {
                                            tcb.state = ThreadState::BlockedOnReceive;
                                            tcb.set_reply_target(
                                                resumed_idx,
                                                resumed_generation,
                                            );
                                        }
                                    });
                                }
                                // Plain rendezvous sender: never wake here (see SYS_RECV).

                                let cap_slots = pending.cap_slots;
                                let cap_count = pending.cap_count;

                                let rx_out_ptr = frame.r14;
                                if rx_out_ptr != 0 {
                                    let sender_tid =
                                        scheduler::with_tcb_mut(pending.sender_idx, |tcb| tcb.tid)
                                            .unwrap_or(0);
                                    // Lane 7 sec11: EDIT-before-copy (sender_tid
                                    // lookup completed above; logged after drop).
                                    // Lane 7 sec17: third guard-held take
                                    // (same span as the former closure wrap:
                                    // take, copy, drop, then match).
                                    let _edit = crate::mm::vmm::lock_page_table_edit();
                                    let copy_result = write_recv_output(
                                        rx_out_ptr,
                                        sender_tid,
                                        &pending.message,
                                        &cap_slots,
                                        cap_count,
                                    );
                                    drop(_edit);
                                    if let Err(err) = copy_result {
                                        crate::serial_println!(
                                            "[SYSCALL] SYS_REPLY_RECV copy_to_user failed: {}",
                                            err
                                        );
                                    }
                                }

                                frame.rdx = pending.message.info.label;
                                frame.rsi =
                                    scheduler::with_tcb_mut(pending.sender_idx, |tcb| tcb.tid)
                                        .unwrap_or(0);
                                frame.rdi = pending.message.badge;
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

                                pending.message.words[0]
                            } else {
                                unsafe { core::ptr::read_volatile(&frame.rax) }
                            }
                        }
                        None => unsafe { core::ptr::read_volatile(&frame.rax) },
                    }
                }
            } else {
                let result = crate::cap::space::with_endpoint_mut(endpoint_cap.object_ref, |ep| {
                    ep.receive(server_idx)
                });
                match result {
                    Some(ReceiveResult::Received {
                        sender_idx,
                        sender_generation,
                        message,
                    }) => {
                        let (cap_slots, cap_count) =
                            match try_deposit_received_caps(sender_idx, server_idx, &message) {
                                Ok(result) => result,
                                Err(err) => {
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
                                tcb.set_reply_target(server_idx, server_generation);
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

                        let rx_out_ptr = frame.r14;
                        if rx_out_ptr != 0 {
                            let sender_tid =
                                scheduler::with_tcb_mut(sender_idx, |tcb| tcb.tid).unwrap_or(0);
                            // Lane 7 sec11: EDIT-before-copy (sender_tid
                            // lookup completed above; logged after drop).
                            // Lane 7 sec18: fourth guard-held take
                            // (same span as the former closure wrap:
                            // take, copy, drop, then match).
                            let _edit = crate::mm::vmm::lock_page_table_edit();
                            let copy_result = write_recv_output(
                                rx_out_ptr, sender_tid, &message, &cap_slots, cap_count,
                            );
                            drop(_edit);
                            if let Err(err) = copy_result {
                                crate::serial_println!(
                                    "[SYSCALL] SYS_REPLY_RECV copy_to_user failed: {}",
                                    err
                                );
                            }
                        }

                        frame.rdx = message.info.label;
                        frame.rsi = scheduler::with_tcb_mut(sender_idx, |tcb| tcb.tid).unwrap_or(0);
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
                            let is_syscall = scheduler::with_tcb_mut(pending.sender_idx, |tcb| {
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
                                let resumed_generation =
                                    scheduler::with_tcb_mut(resumed_idx, |tcb| tcb.generation)
                                        .unwrap_or(0);
                                scheduler::with_tcb_mut(pending.sender_idx, |tcb| {
                                    if tcb.generation == pending.sender_generation && !tcb.dying {
                                        tcb.state = ThreadState::BlockedOnReceive;
                                        tcb.set_reply_target(resumed_idx, resumed_generation);
                                    }
                                });
                            }
                            // Plain rendezvous sender: never wake here (see SYS_RECV).

                            let rx_out_ptr = frame.r14;
                            if rx_out_ptr != 0 {
                                let sender_tid = scheduler::with_tcb_mut(pending.sender_idx, |tcb| tcb.tid)
                                    .unwrap_or(0);
                                let copy_result =
                                    crate::mm::vmm::with_page_table_edit_locked(|| {
                                        write_recv_output(
                                            rx_out_ptr,
                                            sender_tid,
                                            &pending.message,
                                            &pending.cap_slots,
                                            pending.cap_count,
                                        )
                                    });
                                if let Err(err) = copy_result {
                                    crate::serial_println!(
                                        "[SYSCALL] SYS_REPLY_RECV copy_to_user failed: {}",
                                        err
                                    );
                                }
                            }

                            frame.rdx = pending.message.info.label;
                            frame.rsi = scheduler::with_tcb_mut(pending.sender_idx, |tcb| tcb.tid)
                                .unwrap_or(0);
                            frame.rdi = pending.message.badge;
                            frame.r8 = if pending.message.info.length > 1 { 1 } else { 0 };
                            frame.r9 = pending.cap_count as u64;
                            if pending.cap_count > 0 {
                                frame.r12 = pending.cap_slots[0];
                            } else {
                                frame.r12 = 0;
                            }

                            pending.message.words[0]
                        } else {
                            u64::MAX
                        }
                    }
                    None => u64::MAX,
                }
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
            match sys_policy_inject(frame.rdi, frame.rsi, caller_idx) {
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
            let irq = (interrupt_cap.object_ref & 0xFFFF) as u8;
            crate::arch::x86_64::ioapic::unmask(irq);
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
            let target_tid = frame.rsi;
            let target_cpu = frame.rdx as usize;
            // Resolve TID -> (index, generation) atomically at the
            // scan, then migrate through the identity doors. The old
            // bare-index path re-read the generation from whoever
            // occupied the slot at mutation time, so a recycled slot
            // migrated the wrong thread (wave47 ABA fix).
            let target_identity = match scheduler::thread_identity_by_tid(target_tid) {
                Some(identity) => identity,
                None => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_TCB_MIGRATE: Target thread not found for TID {}",
                        target_tid
                    );
                    return u64::MAX;
                }
            };
            let result = if scheduler::current_thread_idx() == Some(target_identity.index) {
                scheduler::request_current_thread_migration(target_identity, target_cpu)
            } else {
                scheduler::migrate_thread_core_identity(
                    target_identity.index,
                    target_identity.generation,
                    target_cpu,
                )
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
            let target_identity = match bound_tcb_identity(&tcb_cap) {
                Ok(identity) => identity,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_SET_AFFINITY: {}", err);
                    return u64::MAX;
                }
            };
            let caller_root = match current_cspace_root() {
                Ok(root) => root.object_ref,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_SET_AFFINITY: {}", err);
                    return u64::MAX;
                }
            };
            let target_idx = target_identity.index;
            let target_root = match thread_cspace_root_id(target_idx) {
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
            match scheduler::set_affinity_identity(target_idx, target_identity.generation, affinity_mask) {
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

            if size == 0 || size % PAGE_SIZE != 0 {
                crate::serial_println!("[SYSCALL] SYS_VSPACE_MAP_ANON: invalid size");
                return u64::MAX;
            }
            if user_vaddr == 0 || user_vaddr % PAGE_SIZE != 0 || user_vaddr > USER_CANONICAL_TOP {
                crate::serial_println!("[SYSCALL] SYS_VSPACE_MAP_ANON: invalid vaddr");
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

            // Wave47 lane3: a refusal mid-range rolls back every
            // page mapped so far (unmap + free); previously the
            // partial range stayed mapped with no metadata naming
            // its frames, reclaimable only by VSpace teardown.
            let mut mapped_pages = 0u64;
            let mut refusal: Option<&str> = None;
            for i in 0..num_pages {
                let v = user_vaddr + i * PAGE_SIZE;
                if vmm.translate(VirtAddr::new(v)).is_some() {
                    refusal = Some("vaddr already mapped");
                    break;
                }
                let phys = match crate::mm::pmm::PMM.lock().allocate(0) {
                    Some(p) => p,
                    None => {
                        refusal = Some("OOM");
                        break;
                    }
                };
                if vmm
                    .map_page(VirtAddr::new(v), phys, pte_flags)
                    .is_err()
                {
                    // Free the data frame we just allocated but couldn't map.
                    crate::mm::pmm::PMM.lock().free(phys, 0);
                    refusal = Some("page table OOM");
                    break;
                }
                mapped_pages += 1;
            }
            if let Some(reason) = refusal {
                for i in 0..mapped_pages {
                    let v = VirtAddr::new(user_vaddr + i * PAGE_SIZE);
                    // Free only on a proven unmap: a shootdown
                    // failure leaves stale translations, so the
                    // frame must not be reused (same rule as
                    // SYS_FRAME_UNMAP).
                    if let Ok(phys) = vmm.unmap_page(v) {
                        crate::mm::pmm::PMM.lock().free(phys, 0);
                    }
                }
                crate::serial_println!("[SYSCALL] SYS_VSPACE_MAP_ANON: {}", reason);
                return u64::MAX;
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
            let idx = cap.object_ref as usize;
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
                    let queue_notify_off = match crate::virtio::transport::mmio::setup_queue(
                        entry.bar_phys,
                        common.offset,
                        frame.rsi as u16,
                        frame.rdx as u16,
                        frame.r10,
                        frame.r8,
                        frame.r9,
                    ) {
                        Ok(off) => off,
                        Err(_) => return u64::MAX,
                    };
                    let notify_off = match entry.device.compute_notify_offset(queue_notify_off) {
                        Ok((_bar, off)) => off,
                        Err(_) => return u64::MAX,
                    };
                    drop(table);
                    return setup_queue_epilogue(cap.object_ref, notify_off);
                }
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
            #[cfg(feature = "pci-program")]
            {
                let off = match entry.queue_notify_offset {
                    Some(off) => off,
                    None => return u64::MAX,
                };
                if crate::virtio::transport::mmio::notify_queue(
                    entry.bar_phys,
                    off,
                    frame.rsi as u16,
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
            let (bar_phys, isr_off) = {
                let table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
                match table[cap.object_ref as usize].as_ref() {
                    Some(e) if e.active => match e.device.isr_cfg {
                        Some(isr) => (e.bar_phys, isr.offset),
                        _ => return 0,
                    },
                    _ => return u64::MAX,
                }
            };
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
            #[cfg(feature = "pci-program")]
            {
                if let Some(common) = entry.device.common_cfg {
                    return match crate::virtio::transport::mmio::get_device_status(
                        entry.bar_phys,
                        common.offset,
                    ) {
                        Ok(v) => v as u64,
                        Err(_) => u64::MAX,
                    };
                }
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
            #[cfg(feature = "pci-program")]
            {
                if let Some(common) = entry.device.common_cfg {
                    // Feature negotiation must precede DRIVER_OK: a modern
                    // (disable-legacy) device refuses to process queues until
                    // VIRTIO_F_VERSION_1 is acknowledged, and behind the
                    // intel-iommu the device also advertises
                    // VIRTIO_F_IOMMU_PLATFORM, which the driver must accept
                    // for its DMA to be translated. Accept only VERSION_1 and
                    // IOMMU_PLATFORM: in particular, accepting RING_PACKED
                    // while supplying split-ring geometry prevents completion.
                    // FEATURES_OK is added on the same write.
                    let status = frame.rsi as u8;
                    if status & 0x04 != 0 {
                        let feats = match crate::virtio::transport::mmio::read_device_features(
                            entry.bar_phys,
                            common.offset,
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
            let table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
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
            #[cfg(feature = "iommu-program")]
            {
                match table[idx].as_ref().and_then(|e| e.iommu_domain) {
                    Some(domain) => {
                        if crate::iommu::unmap_domain_iova(domain, crate::iommu::Iova(iova), len)
                            .is_err()
                        {
                            return u64::MAX;
                        }
                        if crate::iommu::flush_domain_iotlb().is_err() {
                            return u64::MAX;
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
            // R10 = device handle. Rights are fixed by policy (RW only,
            // wave47 lane7 grant-rights sweep): every VirtioDevice
            // syscall gates on READ or WRITE and the driver never
            // delegates the device cap, so GRANT+REVOKE were excess
            // authority in a long-lived device driver.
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
            let rights = CapRights::READ | CapRights::WRITE;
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
        #[cfg(all(feature = "virtio", feature = "pci-program"))]
        crate::syscall::abi::SYS_VIRTIO_ROUNDTRIP_RESULT => virtio_roundtrip_result(frame),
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
/// Commit local ranges immediately; the caller synchronizes other active CPUs.
fn recompute_ioport_ranges() -> [bool; 4] {
    // Phase 1: under THREADS locks only, collect the cspace root of every
    // occupied thread slot, together with the TCB generation and root cap's
    // CDT node so phase 3 can reject a reused slot or changed authority.
    let mut thread_roots = [IoPortThreadSnapshot::EMPTY; scheduler::MAX_THREADS];
    let mut thread_count = 0;
    for idx in 0..scheduler::MAX_THREADS {
        if let Some(snapshot) = scheduler::with_tcb_mut(idx, |tcb| {
            let (root_id, root_cdt_node) = match tcb.cspace_root.as_ref() {
                Some(cap) if cap.cap_type == CapType::CNode => (cap.object_ref, cap.cdt_node),
                _ => (NO_IOPORT_CSPACE_ROOT, crate::cap::capability::CDT_NODE_NONE),
            };
            IoPortThreadSnapshot {
                index: idx as u16,
                generation: tcb.generation,
                root_id,
                root_cdt_node,
            }
        }) {
            thread_roots[thread_count] = snapshot;
            thread_count += 1;
        }
    }
    // Phase 2: under CAP_SPACE only, compute the remaining IoPort ranges for
    // each distinct cspace root.
    let mut distinct = [(0u64, [(0u16, 0u16); 4]); scheduler::MAX_THREADS];
    let mut distinct_count = 0;
    {
        let space = crate::cap::space::CAP_SPACE.lock();
        for i in 0..thread_count {
            let root = thread_roots[i].root_id;
            if root == NO_IOPORT_CSPACE_ROOT {
                continue;
            }
            let mut found = false;
            for j in 0..distinct_count {
                if distinct[j].0 == root {
                    found = true;
                    break;
                }
            }
            if !found {
                distinct[distinct_count].0 = root;
                distinct[distinct_count].1 = space.ioport_ranges_for_root(root);
                distinct_count += 1;
            }
        }
    }

    // Phase 3: under THREADS locks only, revalidate identity and root authority
    // before replacing the cached ranges. A changed root is denied closed.
    let mut refresh_cpus = [false; 4];
    for i in 0..thread_count {
        let snapshot = thread_roots[i];
        let idx = snapshot.index as usize;
        let mut ranges = [(0, 0); 4];
        for j in 0..distinct_count {
            if distinct[j].0 == snapshot.root_id {
                ranges = distinct[j].1;
                break;
            }
        }
        let active_cpu = scheduler::with_tcb_mut(idx, |tcb| {
            if tcb.generation != snapshot.generation {
                return None;
            }
            let root_matches = tcb
                .cspace_root
                .as_ref()
                .map(|cap| {
                    cap.cap_type == CapType::CNode
                        && cap.object_ref == snapshot.root_id
                        && cap.cdt_node == snapshot.root_cdt_node
                })
                .unwrap_or(snapshot.root_id == NO_IOPORT_CSPACE_ROOT);
            tcb.allowed_io_ranges = if root_matches && !tcb.dying {
                ranges
            } else {
                [(0, 0); 4]
            };
            tcb.active_on_cpu
        });
        if let Some(Some(cpu)) = active_cpu {
            let cpu = cpu as usize;
            if cpu >= refresh_cpus.len() {
                panic!("F-GC-2: active TCB has invalid CPU owner {}", cpu);
            }
            refresh_cpus[cpu] = true;
        }
    }
    // Do not defer the local commit to a context switch: syscall return may
    // resume this thread with its old hardware grant. No CAP_SPACE lock remains.
    scheduler::refresh_current_io_ports();
    refresh_cpus
}

fn recompute_and_synchronize_ioport_iopb() -> Result<(), &'static str> {
    let refresh_cpus = recompute_ioport_ranges();
    for (cpu, refresh) in refresh_cpus.into_iter().enumerate() {
        if refresh {
            if let Err(err) = scheduler::synchronize_ioport_iopb(cpu) {
                panic!("F-GC-2: CPU {} I/O bitmap refresh failed: {}", cpu, err);
            }
        }
    }
    Ok(())
}

fn revoke_cap_with_ioport_refresh(
    root_cnode_id: u64,
    target_cptr: u64,
) -> Result<bool, &'static str> {
    let _guard = IOPORT_CAP_MUTATION
        .try_lock()
        .ok_or("I/O authority update busy")?;
    let removed_ioport = crate::cap::space::revoke_cap_in_slot(root_cnode_id, target_cptr)?;
    if removed_ioport {
        recompute_and_synchronize_ioport_iopb()?;
    }
    Ok(removed_ioport)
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
    pmm.free(b, 0);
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
        let cl = unsafe { &crate::arch::x86_64::syscall::CPU_LOCAL[cpu] };
        assert_eq!(cl.usercopy_recover_rip, 0, "recover slot must clear after copy");
        assert_eq!(cl.usercopy_start_rip, 0, "start slot must clear after copy");
        assert_eq!(cl.usercopy_end_rip, 0, "end slot must clear after copy");
    }
    assert!(crate::mm::usercopy::copy_from_user(VA_BASE + 8 * PAGE_SIZE, &mut buf).is_err());
    {
        let cpu = crate::mm::tlb::current_cpu_index();
        let cl = unsafe { &crate::arch::x86_64::syscall::CPU_LOCAL[cpu] };
        assert_eq!(cl.usercopy_recover_rip, 0, "no stale armed window after early-exit copy");
    }

    // Cleanup: unmap test VAs (returning their frames) and free strays.
    let mut pmm = PMM.lock();
    for i in 0..4u64 {
        if let Ok(phys) = vmm.unmap_page(VirtAddr::new(VA_BASE + i * PAGE_SIZE)) {
            pmm.free(phys, 0);
        }
    }
    for i in 0..stray_count {
        pmm.free(strays[i], 0);
    }
    for i in 0..stray_count2 {
        pmm.free(strays2[i], 0);
    }
    drop(pmm);
    crate::serial_println!(
        "[T6] DMA window validation: PASS (non-contiguous rejected, contiguous accepted, unmapped/alignment rejected)"
    );
}

#[cfg(feature = "bringup-self-tests")]
fn test_ioport_recompute() {
    crate::arch::x86_64::interrupts::without_interrupts(test_ioport_recompute_local);
    test_ioport_recompute_live();
}

#[cfg(feature = "bringup-self-tests")]
fn test_ioport_recompute_local() {
    // Bootstrap grants the fresh process root IoPort(0..65535) at slot 2.
    let root_cap = crate::cap::space::create_process_root_cspace().expect("root cspace for T8b");
    let child_idx = scheduler::create_managed_user_thread(
        "ioport-recompute-test",
        128,
        root_cap.clone(),
        crate::mm::vmm::active_pml4(),
        0,
    )
    .expect("managed thread for T8b");

    // Borrow the test root on the current TCB without scheduling or entering
    // Ring 3; no device I/O is issued by this bitmap proof.
    let current_idx = scheduler::current_thread_idx().expect("current TCB for local IOPB proof");
    let (saved_root, saved_ranges) = scheduler::with_tcb_mut(current_idx, |tcb| {
        let saved = (tcb.cspace_root.clone(), tcb.allowed_io_ranges);
        tcb.cspace_root = Some(root_cap.clone());
        saved
    })
    .expect("active TCB for local IOPB proof");
    let switches_before = scheduler::lifetime_stats().switches_completed;

    recompute_and_synchronize_ioport_iopb().expect("initial T8b IOPB sync");
    let child_ranges = scheduler::with_tcb_mut(child_idx, |tcb| tcb.allowed_io_ranges)
        .expect("child TCB for T8b");
    assert_eq!(child_ranges[0], (0, 0xFFFF));
    assert_eq!(child_ranges[1], (0, 0));
    for port in 0..=u16::MAX {
        crate::arch::x86_64::tss::enable_io_port(port);
    }
    crate::arch::x86_64::tss::assert_active_io_bitmap(true);
    crate::serial_println!("[FGC2] local active TSS grant confirmed: 65536 ports; sentinel valid");

    assert!(
        revoke_cap_with_ioport_refresh(root_cap.object_ref, 2)
            .expect("revoke bootstrap IoPort cap and synchronize IOPB"),
        "T8b must remove the bootstrap IoPort cap"
    );
    let child_ranges = scheduler::with_tcb_mut(child_idx, |tcb| tcb.allowed_io_ranges)
        .expect("child TCB after T8b revoke");
    assert_eq!(child_ranges, [(0, 0); 4]);
    crate::arch::x86_64::tss::assert_active_io_bitmap(false);
    assert_eq!(scheduler::current_thread_idx(), Some(current_idx));
    let switches_after = scheduler::lifetime_stats().switches_completed;
    if crate::mm::tlb::ONLINE_TLB_CPUS.load(core::sync::atomic::Ordering::Acquire) == 1 {
        assert_eq!(switches_before, switches_after, "local revoke must not depend on a switch");
    }
    crate::serial_println!(
        "[FGC2] local revoke committed: PASS denied=65536 switches_before={} switches_after={}",
        switches_before,
        switches_after
    );

    scheduler::with_tcb_mut(current_idx, |tcb| {
        tcb.cspace_root = saved_root;
        tcb.allowed_io_ranges = saved_ranges;
    })
    .expect("restore active TCB after local IOPB proof");
    scheduler::refresh_current_io_ports();
    scheduler::delete_thread(child_idx).expect("delete T8b test thread");
    crate::serial_println!("[T8b] IoPort revocation recompute: PASS (cap->range, revoke->empty)");
}

#[cfg(feature = "bringup-self-tests")]
fn test_ioport_recompute_live() {
    const REVOKED_PORT: u16 = 0x2A0;
    const RETAINED_PORT: u16 = 0x2A1;
    const OTHER_RETAINED_PORT: u16 = 0x3F8;

    let root_cap = crate::cap::space::create_process_root_cspace().expect("root CSpace for T8b");
    // Remove the broad bootstrap grant; slots 3+ are populated by the real
    // SystemManager profile, so reserve test slots by inspecting this CNode.
    assert!(
        crate::cap::space::revoke_cap_in_slot(root_cap.object_ref, 2)
            .expect("remove broad bootstrap IoPort grant for T8b"),
        "T8b setup must remove the broad bootstrap IoPort grant"
    );
    let revoked_slot = install_t8b_ioport_cap(root_cap.object_ref, REVOKED_PORT);
    let retained_slot = install_t8b_ioport_cap(root_cap.object_ref, RETAINED_PORT);
    let other_retained_slot = install_t8b_ioport_cap(root_cap.object_ref, OTHER_RETAINED_PORT);

    let cpu = crate::mm::tlb::current_cpu_index();
    assert!(cpu < 4, "T8b requires a supported local CPU");
    let idx = scheduler::current_thread_idx().expect("active TCB for T8b");
    let previous = scheduler::with_tcb_mut(idx, |tcb| {
        assert_eq!(tcb.active_on_cpu, Some(cpu as u8));
        assert_eq!(tcb.state, ThreadState::Running);
        let previous = (tcb.cspace_root.clone(), tcb.allowed_io_ranges, tcb.generation);
        tcb.cspace_root = Some(root_cap.clone());
        previous
    })
    .expect("active TCB for T8b");

    recompute_and_synchronize_ioport_iopb().expect("initial T8b IOPB sync");
    assert!(t8b_current_port_enabled(cpu, REVOKED_PORT));
    assert!(t8b_current_port_enabled(cpu, RETAINED_PORT));
    assert!(t8b_current_port_enabled(cpu, OTHER_RETAINED_PORT));

    let current_root = current_cspace_root().expect("active T8b CSpace");
    assert_eq!(current_root.object_ref, root_cap.object_ref);
    let switches_before = scheduler::context_switch_count_for_self_test();
    assert!(revoke_cap_with_ioport_refresh(current_root.object_ref, revoked_slot as u64)
        .expect("production T8b IoPort revoke and IOPB synchronization"));

    assert_eq!(scheduler::current_thread_idx(), Some(idx));
    assert_eq!(
        scheduler::context_switch_count_for_self_test(),
        switches_before,
        "local IOPB refresh must not need a context switch"
    );
    let (active_on_cpu, ranges, generation) = scheduler::with_tcb_mut(idx, |tcb| {
        (tcb.active_on_cpu, tcb.allowed_io_ranges, tcb.generation)
    })
    .expect("active TCB after T8b revoke");
    assert_eq!(active_on_cpu, Some(cpu as u8));
    assert_eq!(generation, previous.2);
    assert!(ranges.contains(&(RETAINED_PORT, RETAINED_PORT)));
    assert!(ranges.contains(&(OTHER_RETAINED_PORT, OTHER_RETAINED_PORT)));
    assert!(!ranges.contains(&(REVOKED_PORT, REVOKED_PORT)));
    assert!(!t8b_current_port_enabled(cpu, REVOKED_PORT));
    assert!(t8b_current_port_enabled(cpu, RETAINED_PORT));
    assert!(t8b_current_port_enabled(cpu, OTHER_RETAINED_PORT));

    // Remove the remaining test grants, restore the active TCB, and rebuild
    // its original local bitmap before returning to the rest of bringup.
    revoke_cap_with_ioport_refresh(root_cap.object_ref, retained_slot as u64)
        .expect("cleanup T8b retained grant");
    revoke_cap_with_ioport_refresh(root_cap.object_ref, other_retained_slot as u64)
        .expect("cleanup T8b other retained grant");
    scheduler::with_tcb_mut(idx, |tcb| {
        tcb.cspace_root = previous.0;
        tcb.allowed_io_ranges = previous.1;
    })
    .expect("restore active TCB after T8b");
    scheduler::synchronize_ioport_iopb(cpu).expect("restore local TSS after T8b");
    assert_eq!(scheduler::current_thread_idx(), Some(idx));
    crate::cap::space::destroy_cspace(root_cap.object_ref)
        .expect("destroy T8b CSpace after restoring active TCB");
    crate::serial_println!("[T8b] live self-revoke: PASS (bitmap denied revoked port, retained grants active without switch)");
}

#[cfg(feature = "bringup-self-tests")]
fn install_t8b_ioport_cap(root_id: u64, port: u16) -> usize {
    let mut space = crate::cap::space::CAP_SPACE.lock();
    let slot = {
        let cnode = space.cnode(root_id).expect("T8b root CNode");
        (0..cnode.num_slots())
            .find(|&slot| cnode.is_empty(slot))
            .expect("free T8b CSpace slot")
    };
    let cdt_node = crate::cap::cdt::CDT
        .lock()
        .create_root()
        .expect("CDT root for T8b IoPort grant");
    let mut cap = crate::cap::capability::Capability::new(
        CapType::IoPort,
        CapRights::ALL,
        ((port as u64) << 16) | port as u64,
    );
    cap.cdt_node = cdt_node;
    let cnode = space.cnode_mut(root_id).expect("T8b root CNode");
    assert!(
        cnode.insert(slot, cap).is_none(),
        "dynamically selected T8b slot must remain empty"
    );
    slot
}

#[cfg(feature = "bringup-self-tests")]
fn t8b_current_port_enabled(cpu: usize, port: u16) -> bool {
    unsafe { (*crate::arch::x86_64::tss::tss_ptr_core(cpu)).io_port_is_enabled(port) }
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
        _ => return u64::MAX,
    };
    if crate::iommu::map_domain_iova(
        domain,
        crate::iommu::Iova(vaddr),
        crate::iommu::Hpa(hpa),
        len,
        perms,
    )
    .is_err()
    {
        return u64::MAX;
    }
    let _ = record_window(
        handle,
        DmaWindow {
            iova: vaddr,
            hpa,
            len,
        },
    );
    vaddr
}

#[cfg(all(feature = "virtio", not(feature = "iommu-program")))]
fn dma_map_and_record(_handle: u64, _v: u64, _h: u64, _l: u64, _p: crate::iommu::DmaPerms) -> u64 {
    u64::MAX
}

/// SETUP_QUEUE epilogue: arm the queue, then prove translation readback over
/// every recorded mapping (Phase-3-style leaf walk) exactly once per boot.
/// The "dma translation verified" marker prints ONLY on hardware-readback
/// success; failures print FAIL markers and reject the setup.
#[cfg(all(feature = "virtio", feature = "pci-program"))]
fn setup_queue_epilogue(handle: u64, notify_off: u64) -> u64 {
    use core::sync::atomic::Ordering;
    if crate::virtio::handoff::mark_queue_armed(handle, notify_off).is_err() {
        return u64::MAX;
    }

    if crate::virtio::boot_selftest::TRANSLATION_LOGGED.load(Ordering::Acquire) {
        return notify_off;
    }
    #[cfg(feature = "iommu-program")]
    {
        let domain = crate::virtio::handoff::with_entry(handle, |e| e.iommu_domain).flatten();
        match domain {
            Some(dom) => match crate::iommu::verify_domain_translation(dom) {
                Ok(()) => {
                    crate::virtio::boot_selftest::TRANSLATION_LOGGED.store(true, Ordering::Release);
                    crate::serial_println!("[PHASE4] dma translation verified (IOVA != HPA)");
                    notify_off
                }
                Err(err) => {
                    crate::serial_println!(
                        "[PHASE4] dma translation FAIL reason=hardware-readback {:?}",
                        err
                    );
                    u64::MAX
                }
            },
            None => {
                crate::serial_println!("[PHASE4] dma translation FAIL reason=no-domain-bound");
                u64::MAX
            }
        }
    }
    #[cfg(not(feature = "iommu-program"))]
    {
        crate::serial_println!("[PHASE4] dma translation FAIL reason=iommu-gate-absent");
        u64::MAX
    }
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
    let untyped = crate::cap::space::lookup_cap(root_id, ROOT_UNTYPED_CPTR)
        .expect("self-test bootstrap Untyped");
    scheduler::with_tcb_mut(current_idx, |tcb| tcb.set_cspace(root.clone()))
        .expect("install self-test CSpace");

    crate::cap::space::retype_into_slot(
        root_id,
        untyped.object_ref,
        SOURCE_CPTR,
        CapType::Endpoint,
        6,
        1,
    )
    .expect("self-test endpoint retype");
    crate::cap::space::retype_into_slot(
        root_id,
        untyped.object_ref,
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
        crate::cap::space::lookup_cap(root_id, copied_cptr)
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
        crate::cap::space::lookup_cap(root_id, DEST_CNODE_CPTR | (2 << ROOT_RADIX_BITS)).is_none()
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
    assert!(crate::cap::space::lookup_cap(root_id, SOURCE_CPTR).is_none());
    let moved_cptr = DEST_CNODE_CPTR | (3 << ROOT_RADIX_BITS);
    assert!(crate::cap::space::lookup_cap(root_id, moved_cptr).is_some());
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
    assert!(crate::cap::space::lookup_cap(root_id, LIMITED_SOURCE_CPTR).is_none());
    assert!(crate::cap::space::lookup_cap(root_id, moved_cptr).is_some());

    scheduler::with_tcb_mut(current_idx, |tcb| {
        tcb.cspace_root = previous_root;
        tcb.syscall_frame = previous_frame;
    })
    .expect("restore BSP idle TCB");
    crate::serial_println!("[SYSCALL] CSpace dispatcher self-test passed");
}

pub fn trigger_hardware_interrupt(irq: u8) {
    let bound = {
        let registry = BOUND_INTERRUPTS.lock();
        registry
            .iter()
            .flatten()
            .find(|bound| bound.irq == irq)
            .copied()
    };

    if let Some(bound) = bound {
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
    }
}

fn sys_policy_inject(
    policy_cptr: u64,
    rules_ptr: u64,
    caller_idx: usize,
) -> Result<(), &'static str> {
    // 1. Authenticate caller: Verify they present a valid Policy capability with WRITE right
    let _cap =
        crate::syscall::helpers::lookup_typed_cptr(policy_cptr, CapType::Policy, CapRights::WRITE)?;

    // 2. Safe user memory copy with recovery support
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

    // 4. Resolve the target TID to a stable identity and apply the
    //    policy atomically through the scheduler door. The old path
    //    mutated sched_ctx on the bare index's current occupant and
    //    ran the identity-checked priority leg afterwards: recycled
    //    slots got another thread's budget, dying occupants got a
    //    partial application plus an error, and an emptied slot
    //    returned silent Ok (wave47 ABA fix).
    let target_identity = scheduler::thread_identity_by_tid(rules.target_tid)
        .ok_or("Target thread not found")?;
    let new_pri = scheduler::apply_policy_identity(
        target_identity,
        rules.new_budget,
        rules.new_period,
        rules.priority_cap,
    )?;

    crate::serial_println!(
        "[POLICY] AI policy applied to thread {} (idx {}): budget={}, period={}, priority={}",
        rules.target_tid,
        target_identity.index,
        rules.new_budget,
        rules.new_period,
        new_pri
    );
    Ok(())
}
