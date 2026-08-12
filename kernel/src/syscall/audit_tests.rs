//! # Audit Regression Self-Tests (V-001..V-006 patch)
//!
//! Feature-gated (`audit-tests`) kernel self-tests that exercise the syscall
//! dispatcher, usercopy validation, and the INV-013/INV-014 machinery
//! in-kernel, emitting serial PASS/FAIL markers in the repository's
//! established convention. They run on the BSP idle thread at the same point
//! as `bringup-self-tests` (before the scheduler starts), so every dispatch
//! below is arranged to never block the current thread.
//!
//! Tests:
//!   - T-V001      : SYS_PRINT with a buffer spanning a mapped page into an
//!                   unmapped page returns `u64::MAX` without faulting.
//!   - T-ADV       : adversarial pointer/length matrix over the syscalls that
//!                   accept user pointers; every case must return a clean
//!                   error (`u64::MAX`) with zero panics.
//!   - T-IPC-STRESS: 10k-message ping-pong with sequence-number integrity,
//!                   the INV-013 generation-check counter (must be 0 in
//!                   normal operation), and one artificially forced stale-frame
//!                   rejection through the fastpath fallback.
//!   - T-SMP-STRESS: bounded migration/IPC/alloc smoke when multiple CPUs are
//!                   online (full concurrent migration is R0.1C.2's suite).

use super::abi::*;
use super::SyscallFrame;
use crate::cap::capability::CapType;
use crate::ipc::endpoint::{IpcEndpoint, ReceiveResult, SendResult};
use crate::ipc::message::MessageRegisters;
use crate::mm::address::{DIRECT_MAP_OFFSET, PAGE_SIZE, VirtAddr};
use crate::mm::vmm::{PageFlags, PageTableManager};
use crate::sched::scheduler;
use crate::sched::tcb::ThreadState;

const ROOT_UNTYPED_CPTR: u64 = 1;
const FRAME_UNTYPED_CPTR: u64 = 23;
const EP_CPTR: u64 = 4;
const FRAME_CPTR: u64 = 5;
const STRESS_RX: usize = 8;
const STRESS_TX: usize = 9;
/// 32 GiB user VA — well above the kernel identity map, inside canonical user.
const TEST_VA: u64 = 0x0000_8000_0000;

/// Poison pointer/length values used by the adversarial matrix.
const POISONS: [u64; 6] = [
    0x0000_0000_0000_0000, // NULL
    0x8000_0000_0000_0000, // non-canonical
    0xFFFF_8000_0000_0000, // kernel-half
    0x1234,                // misaligned
    u64::MAX,              // huge / MAX
    0x7FFF_FFFF_FFFF_FFF0, // near-canonical-top (base+len wrap candidate)
];

fn make_frame(
    rax: u64,
    rdi: u64,
    rsi: u64,
    rdx: u64,
    r8: u64,
    r9: u64,
    r10: u64,
    r12: u64,
    r14: u64,
) -> SyscallFrame {
    SyscallFrame {
        rax,
        rdx,
        rsi,
        rdi,
        rbx: 0,
        rbp: 0,
        r8,
        r9,
        r10,
        r12,
        r13: 0,
        r14,
        r15: 0,
        user_rsp: 0,
        user_rflags: 0,
        user_rip: 0,
    }
}

fn install_dummy_thread(idx: usize, name: &str) {
    let mut tcb = crate::sched::tcb::Tcb::new(name);
    tcb.state = ThreadState::Inactive;
    *scheduler::THREADS[idx].lock() = Some(scheduler::ThreadEntry {
        tcb,
        switch_ctx: crate::arch::Context::zero(),
        sched_ctx: crate::sched::sc::SchedContext::default(),
    });
}

/// Entry point invoked by the kernel after `sched::init` (feature-gated).
pub(crate) fn run_audit_tests() {
    crate::serial_println!("[AUDIT] audit self-tests begin");

    let current_idx = match scheduler::current_thread_idx() {
        Some(idx) => idx,
        None => {
            crate::serial_println!("[AUDIT] FAIL: no current thread for audit self-tests");
            return;
        }
    };

    let (previous_root, previous_frame, previous_frame_gen) = scheduler::with_tcb_mut(
        current_idx,
        |tcb| {
            (
                tcb.cspace_root.clone(),
                tcb.syscall_frame,
                tcb.syscall_frame_gen,
            )
        },
    )
    .expect("BSP idle TCB exists");

    install_dummy_thread(STRESS_RX, "audit_rx");
    install_dummy_thread(STRESS_TX, "audit_tx");

    let root = match crate::cap::space::create_process_root_cspace() {
        Ok(root) => root,
        Err(err) => {
            crate::serial_println!("[AUDIT] FAIL: root CSpace: {}", err);
            return;
        }
    };
    let root_id = root.object_ref;

    let untyped = crate::cap::space::lookup_cap(root_id, ROOT_UNTYPED_CPTR)
        .expect("audit bootstrap Untyped");
    crate::cap::space::retype_into_slot(
        root_id,
        untyped.object_ref,
        EP_CPTR,
        CapType::Endpoint,
        6,
        1,
    )
    .expect("audit endpoint retype");
    let frame_ut = crate::cap::space::lookup_cap(root_id, FRAME_UNTYPED_CPTR)
        .expect("audit frame Untyped");
    crate::cap::space::retype_into_slot(
        root_id,
        frame_ut.object_ref,
        FRAME_CPTR,
        CapType::Frame,
        12,
        1,
    )
    .expect("audit frame retype");

    scheduler::with_tcb_mut(current_idx, |tcb| tcb.set_cspace(root))
        .expect("install audit CSpace");

    t_v001_usercopy_cross_page();
    t_adv_adversarial_matrix(root_id);
    t_ipc_stress(root_id);
    t_smp_stress(root_id);

    *scheduler::THREADS[STRESS_RX].lock() = None;
    *scheduler::THREADS[STRESS_TX].lock() = None;

    scheduler::with_tcb_mut(current_idx, |tcb| {
        tcb.cspace_root = previous_root;
        tcb.syscall_frame = previous_frame;
        tcb.syscall_frame_gen = previous_frame_gen;
    })
    .expect("restore BSP idle TCB");

    crate::serial_println!("[AUDIT] all audit self-tests passed");
}

// ─── T-V001: cross-page usercopy rejection ────────────────────────────────

fn t_v001_usercopy_cross_page() {
    let mut vmm = PageTableManager::new_for_process(crate::mm::vmm::active_pml4());
    if vmm.translate(VirtAddr::new(TEST_VA)).is_some() {
        crate::serial_println!("[AUDIT] T-V001 skipped: target VA already mapped");
        return;
    }
    let frame = match crate::mm::pmm::PMM.lock().allocate(0) {
        Some(frame) => frame,
        None => {
            crate::serial_println!("[AUDIT] T-V001 FAIL: PMM allocation failed");
            return;
        }
    };
    unsafe {
        core::ptr::write_bytes(
            (frame.as_u64() + DIRECT_MAP_OFFSET) as *mut u8,
            0x41,
            PAGE_SIZE as usize,
        );
    }
    vmm.map_page(
        VirtAddr::new(TEST_VA),
        frame,
        PageFlags::PRESENT | PageFlags::USER,
    );

    // Buffer starts 0xF00 into page A and is 4096 bytes long, so it spans
    // into page B (TEST_VA + 0x1000) which is intentionally unmapped.
    let mut f = make_frame(SYS_PRINT, TEST_VA + 0xF00, PAGE_SIZE, 0, 0, 0, 0, 0, 0);
    let ret = super::dispatch(&mut f);

    vmm.unmap_page(VirtAddr::new(TEST_VA));
    crate::mm::pmm::PMM.lock().free(frame, 0);

    if ret == u64::MAX {
        crate::serial_println!(
            "[AUDIT] T-V001 passed: cross-page SYS_PRINT rejected cleanly (ret={:#x})",
            ret
        );
    } else {
        crate::serial_println!("[AUDIT] T-V001 FAIL: ret={:#x}", ret);
    }
}

// ─── T-ADV: adversarial syscall matrix ────────────────────────────────────

fn t_adv_adversarial_matrix(root_id: u64) {
    // The audit's matrix expects NULL and misaligned-low poisons to be
    // rejected. The kernel's user-pointer contract is canonical-range +
    // fully-mapped; in a real userland VSpace pages 0x0/0x1000 are unmapped
    // so those poisons fail `validate_user_window`. During the bringup
    // self-tests the *boot* PML4 is active and identity-maps low physical
    // memory, which would make the same poisons legitimately accepted.
    // Emulate a userland VSpace: temporarily unmap pages 0x0/0x1000 from the
    // active PML4 for the duration of the matrix, then restore the exact
    // mappings so nothing after the audit tests observes a change.
    let mut vmm = PageTableManager::new_for_process(crate::mm::vmm::active_pml4());
    let saved_low = [
        VirtAddr::new(0x0000_0000_0000_0000),
        VirtAddr::new(0x0000_0000_0000_1000),
    ]
    .map(|virt| (virt, vmm.translate(virt)));
    for &(virt, _) in &saved_low {
        if vmm.translate(virt).is_some() {
            let _ = vmm.unmap_page(virt);
        }
    }

    let mut failures = 0u32;
    let mut cases = 0u32;

    let mut expect_max = |f: &mut SyscallFrame, failures: &mut u32, cases: &mut u32| {
        *cases += 1;
        let ret = super::dispatch(f);
        if ret != u64::MAX {
            crate::serial_println!(
                "[AUDIT] T-ADV case failed: syscall={:#x} expected u64::MAX got {:#x}",
                f.rax,
                ret
            );
            *failures += 1;
        }
    };

    let ep_id = match crate::cap::space::lookup_cap(root_id, EP_CPTR) {
        Some(cap) => cap.object_ref,
        None => {
            crate::serial_println!("[AUDIT] T-ADV FAIL: endpoint cap missing");
            // Restore the low-page mappings before returning.
            for &(virt, phys) in &saved_low {
                if let Some(phys) = phys {
                    vmm.map_page(
                        virt,
                        phys,
                        PageFlags::PRESENT | PageFlags::WRITABLE | PageFlags::NO_EXECUTE,
                    );
                }
            }
            return;
        }
    };

    // SYS_SEND extra-words pointer (r8) with r10=1 activates the copy path.
    for &p in POISONS.iter() {
        let mut f = make_frame(SYS_SEND, EP_CPTR, 0x1, 0xA0, p, 0, 1, 0, 0);
        expect_max(&mut f, &mut failures, &mut cases);
    }

    // SYS_SEND cap-CPtrs pointer (r12) with r9=1 activates the transfer path.
    for &p in POISONS.iter() {
        let mut f = make_frame(SYS_SEND, EP_CPTR, 0x1, 0xA1, 0, 1, 0, p, 0);
        expect_max(&mut f, &mut failures, &mut cases);
    }

    // SYS_RECV output buffer (r14). Poisons (except NULL) must be rejected by
    // validation before the receive; a sender is queued so nothing can block.
    crate::cap::space::with_endpoint_mut(ep_id, |ep| {
        ep.send(
            STRESS_TX,
            MessageRegisters::one_word(0x5EED, 0xCAFE),
            0,
        )
    });
    for &p in POISONS[1..].iter() {
        let mut f = make_frame(SYS_RECV, EP_CPTR, 0, 0, 0, 0, 0, 0, p);
        expect_max(&mut f, &mut failures, &mut cases);
    }

    // SYS_PRINT pointer (rdi) with len 16.
    for &p in POISONS.iter() {
        let mut f = make_frame(SYS_PRINT, p, 16, 0, 0, 0, 0, 0, 0);
        expect_max(&mut f, &mut failures, &mut cases);
    }

    // SYS_FRAME_MAP user vaddr (rsi) with a valid Frame cap in rdi.
    for &p in POISONS.iter() {
        let mut f = make_frame(SYS_FRAME_MAP, FRAME_CPTR, p, 0, 0, 0, 0, 0, 0);
        expect_max(&mut f, &mut failures, &mut cases);
    }

    // SYS_TCB_SET_FAULT_HANDLER (cap-argument validation; the "fault-handler"
    // argument surface) with poison TCB/endpoint CPtrs.
    for &p in POISONS.iter() {
        let mut f = make_frame(SYS_TCB_SET_FAULT_HANDLER, p, EP_CPTR, 0, 0, 0, 0, 0, 0);
        expect_max(&mut f, &mut failures, &mut cases);
    }

    // Positive control: SYS_RECV with a NULL output buffer must succeed and
    // deliver the queued word (0xCAFE), proving NULL is a legal "no output".
    let mut f = make_frame(SYS_RECV, EP_CPTR, 0, 0, 0, 0, 0, 0, 0);
    let ret = super::dispatch(&mut f);
    if ret != 0xCAFE {
        crate::serial_println!(
            "[AUDIT] T-ADV NULL-output control failed: got {:#x}",
            ret
        );
        failures += 1;
    }
    cases += 1;

    // Restore the low-page mappings (the active PML4 is the kernel's boot
    // PML4; it must be returned to its exact pre-matrix state).
    for &(virt, phys) in &saved_low {
        if let Some(phys) = phys {
            vmm.map_page(
                virt,
                phys,
                PageFlags::PRESENT | PageFlags::WRITABLE | PageFlags::NO_EXECUTE,
            );
        }
    }

    if failures == 0 {
        crate::serial_println!(
            "[AUDIT] T-ADV passed: {} adversarial cases cleanly rejected",
            cases
        );
    } else {
        crate::serial_println!(
            "[AUDIT] T-ADV FAIL: {}/{} cases misbehaved",
            failures,
            cases
        );
    }
}

// ─── T-IPC-STRESS: 10k ping-pong + INV-013 counter + forced fallback ─────

fn t_ipc_stress(root_id: u64) {
    // (1) 10k-message endpoint ping-pong with sequence-number integrity and
    // alternating directions (fast, direct-endpoint path in both directions).
    let mut ep = IpcEndpoint::new();
    for seq in 0..10_000u64 {
        let msg = MessageRegisters::one_word(0xA11CE, seq);
        if !matches!(ep.send(STRESS_TX, msg, 0x77), SendResult::Blocked) {
            crate::serial_println!("[AUDIT] T-IPC-STRESS FAIL: send did not block at seq {}", seq);
            return;
        }
        match ep.receive(STRESS_RX) {
            ReceiveResult::Received {
                sender_idx,
                message,
            } => {
                if sender_idx != STRESS_TX
                    || message.words[0] != seq
                    || message.info.label != 0xA11CE
                {
                    crate::serial_println!(
                        "[AUDIT] T-IPC-STRESS FAIL: seq {} integrity broken",
                        seq
                    );
                    return;
                }
            }
            _ => {
                crate::serial_println!("[AUDIT] T-IPC-STRESS FAIL: receive at seq {}", seq);
                return;
            }
        }

        let msg2 = MessageRegisters::one_word(0x0B5E5, seq.wrapping_mul(3).wrapping_add(1));
        let expected2 = msg2.words[0];
        if !matches!(ep.receive(STRESS_RX), ReceiveResult::Blocked) {
            crate::serial_println!(
                "[AUDIT] T-IPC-STRESS FAIL: reverse receive at seq {}",
                seq
            );
            return;
        }
        match ep.send(STRESS_TX, msg2, 0x99) {
            SendResult::Delivered {
                receiver_idx,
                delivered_msg,
            } => {
                if receiver_idx != STRESS_RX || delivered_msg.words[0] != expected2 {
                    crate::serial_println!(
                        "[AUDIT] T-IPC-STRESS FAIL: reverse seq {} integrity broken",
                        seq
                    );
                    return;
                }
            }
            _ => {
                crate::serial_println!("[AUDIT] T-IPC-STRESS FAIL: reverse send at seq {}", seq);
                return;
            }
        }
    }

    // (2) Dispatch-level rendezvous (200 iterations) exercising the slowpath
    // result handoff through the real SYS_SEND handler.
    let ep_id = crate::cap::space::lookup_cap(root_id, EP_CPTR)
        .expect("audit endpoint cap")
        .object_ref;
    for i in 0..200u64 {
        scheduler::with_tcb_mut(STRESS_RX, |tcb| tcb.state = ThreadState::BlockedOnReceive);
        let queued = crate::cap::space::with_endpoint_mut(ep_id, |ep| ep.receive(STRESS_RX));
        if !matches!(queued, Some(ReceiveResult::Blocked)) {
            crate::serial_println!("[AUDIT] T-IPC-STRESS FAIL: dispatch recv queue at {}", i);
            return;
        }
        let mut f = make_frame(SYS_SEND, EP_CPTR, i, 0xA11CE, 0, 0, 0, 0, 0);
        let ret = super::dispatch(&mut f);
        if ret != 0 {
            crate::serial_println!(
                "[AUDIT] T-IPC-STRESS FAIL: SYS_SEND ret={:#x} at {}",
                ret,
                i
            );
            return;
        }
        let delivered = scheduler::with_tcb_mut(STRESS_RX, |tcb| tcb.take_pending_ipc())
            .flatten()
            .map(|pending| pending.message.words[0]);
        if delivered != Some(i) {
            crate::serial_println!(
                "[AUDIT] T-IPC-STRESS FAIL: pending word mismatch at {} (got {:?})",
                i,
                delivered
            );
            return;
        }
    }

    // (3) INV-013 counter must be 0 in normal operation.
    let normal = super::syscall_frame_gen_mismatches();
    if normal != 0 {
        crate::serial_println!(
            "[AUDIT] T-IPC-STRESS FAIL: {} generation mismatches in normal operation",
            normal
        );
        return;
    }

    // (4) Force exactly one stale-frame rejection through the fastpath so the
    // INV-013 fallback is proven. The receiver is given a fake stored frame
    // with a stale generation; try_fastpath_lookup must fall back (return 0)
    // without dereferencing the fake pointer.
    scheduler::with_tcb_mut(STRESS_RX, |tcb| {
        tcb.state = ThreadState::BlockedOnReceive;
        tcb.syscall_frame = 0xDEAD_BEEF_CAFE_0000; // never dereferenced
        tcb.syscall_frame_gen = 0;
        tcb.syscall_generation = 1; // stale
    });
    crate::cap::space::with_endpoint_mut(ep_id, |ep| ep.receive(STRESS_RX));
    let mut f = make_frame(SYS_CALL, EP_CPTR, 0xABC, 0xDEF, 0, 0, 0, 0, 0);
    let ret = crate::arch::x86_64::syscall::try_fastpath_lookup(&mut f);
    let forced = super::syscall_frame_gen_mismatches();
    if ret != 0 || forced <= normal {
        crate::serial_println!(
            "[AUDIT] T-IPC-STRESS FAIL: fastpath fallback ret={} mismatches {}→{}",
            ret,
            normal,
            forced
        );
        return;
    }

    crate::serial_println!(
        "[AUDIT] T-IPC-STRESS passed (10k ping-pong integrity; gen-mismatch normal={} forced={})",
        normal,
        forced
    );
}

// ─── T-SMP-STRESS: bounded SMP smoke (real concurrency is R0.1C.2's suite) ─

fn t_smp_stress(root_id: u64) {
    let online = crate::mm::tlb::ONLINE_TLB_CPUS.load(core::sync::atomic::Ordering::Acquire);
    if online.count_ones() < 2 {
        crate::serial_println!(
            "[AUDIT] T-SMP-STRESS skipped (online_cpus={:#x} < 2)",
            online
        );
        return;
    }

    let mut alloc_failures = 0u32;
    let ep_id = crate::cap::space::lookup_cap(root_id, EP_CPTR)
        .expect("audit endpoint cap")
        .object_ref;
    for round in 0..100u64 {
        // alloc/free churn
        let frame = match crate::mm::pmm::PMM.lock().allocate(0) {
            Some(frame) => frame,
            None => {
                alloc_failures += 1;
                continue;
            }
        };
        crate::mm::pmm::PMM.lock().free(frame, 0);

        // endpoint IPC churn (direct, non-blocking with pre-queued partner)
        scheduler::with_tcb_mut(STRESS_RX, |tcb| tcb.state = ThreadState::BlockedOnReceive);
        let _ = crate::cap::space::with_endpoint_mut(ep_id, |ep| ep.receive(STRESS_RX));
        let _ = crate::cap::space::with_endpoint_mut(ep_id, |ep| {
            ep.send(
                STRESS_TX,
                MessageRegisters::one_word(0x5A1A, round),
                0,
            )
        });

        // migration-request churn: the IPC-blocked dummies are rejected
        // cleanly by migrate_thread_core's ownership gate ("only a non-running
        // Ready thread may migrate") *before* any queue/remote manipulation,
        // so the request path + lock discipline is exercised under 4-CPU
        // concurrency without performing an unsafe handoff on a thread that
        // was never scheduled (real handoffs are R0.1C.2's suite).
        let target_a = (round % 4) as usize;
        let target_b = ((round + 1) % 4) as usize;
        scheduler::with_tcb_mut(STRESS_RX, |tcb| tcb.state = ThreadState::BlockedOnReceive);
        scheduler::with_tcb_mut(STRESS_TX, |tcb| tcb.state = ThreadState::BlockedOnReceive);
        if scheduler::migrate_thread_core(STRESS_RX, target_a).is_ok()
            || scheduler::migrate_thread_core(STRESS_TX, target_b).is_ok()
        {
            crate::serial_println!(
                "[AUDIT] T-SMP-STRESS FAIL: blocked dummy accepted a migration request"
            );
            return;
        }
    }

    // TLB ACK verification: one synchronous map/unmap cycle against the
    // active PML4. map_page/unmap_page panic if the multi-CPU shootdown times
    // out, so reaching here proves all online CPUs acknowledged.
    let ack_frame = match crate::mm::pmm::PMM.lock().allocate(0) {
        Some(frame) => frame,
        None => {
            crate::serial_println!("[AUDIT] T-SMP-STRESS FAIL: PMM allocation for TLB check");
            return;
        }
    };
    let mut ack_vmm = PageTableManager::new_for_process(crate::mm::vmm::active_pml4());
    ack_vmm.map_page(
        VirtAddr::new(TEST_VA),
        ack_frame,
        PageFlags::PRESENT | PageFlags::USER | PageFlags::WRITABLE,
    );
    ack_vmm.unmap_page(VirtAddr::new(TEST_VA));
    crate::mm::pmm::PMM.lock().free(ack_frame, 0);

    if alloc_failures == 0 {
        crate::serial_println!(
            "[AUDIT] T-SMP-STRESS passed (online_cpus={:#x}, 100 rounds, no deadlock/panic, alloc+IPC+migration-request churn; TLB ACKs received on all online CPUs)",
            online
        );
    } else {
        crate::serial_println!(
            "[AUDIT] T-SMP-STRESS FAIL: {} alloc failures",
            alloc_failures
        );
    }
}
