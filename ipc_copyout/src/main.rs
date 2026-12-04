//! IPC copyout evidence component (C3 — PLAN-PHASE9 9.2 + PLAN-PHASE10 10.2).
//!
//! Boot contract: minimal CSpace root (slot 0 = self CNode, slot 1 =
//! bootstrap Untyped). Threads: the parent (test driver), the child server,
//! and C2 (a plain sender). Evidence sequence:
//!
//! 9.2 arm (unchanged): the child blocks on REPLY_RECV with a DELIBERATELY
//! UNMAPPED out pointer (R14); the parent's CALL wakes it with the TYPED
//! SYS_ERR_IPC_COPYOUT; the child's second REPLY_RECV returns the reply
//! word to the parent (the reply chain survives the failed delivery).
//!
//! 10.2 arm (a) — reply-context typed error: C2 SENDs a message whose word0
//! is the unmapped address while the child is mid-processing; the child's
//! next REPLY_RECV takes the ARCH CHAINED FASTPATH (its receive out-ptr is
//! 0), which pops C2 and makes it reply-blocked with frame RSI = the
//! unmapped word. The child's following REPLY_RECV (reply to C2) is gated
//! to the complete slowpath (10.1 gate (b): non-CALL client with an
//! out-ptr), whose reply copyout fails — C2 must wake with the TYPED
//! SYS_ERR_IPC_COPYOUT, never a success shape.
//!
//! 10.2 arm (b) — server receive out-struct written: the child's
//! reply-to-C2 REPLY_RECV carries a REAL receive out-ptr (a .data static),
//! so it is gated to the complete slowpath (10.1 gate (a)); the parent's
//! final CALL is delivered through the 9.2-gated slowpath, which writes the
//! full RecvOutput into that buffer — the child verifies the buffer, not
//! just the registers (the pre-fix chained arm delivered registers-only).

#![no_std]
#![no_main]

use core::arch::asm;
use core::panic::PanicInfo;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    loop {
        unsafe { asm!("hlt", options(nomem, nostack)) }
    }
}

const SYS_YIELD: u64 = 0;
const SYS_PRINT: u64 = 4;
const SYS_RETYPE: u64 = 3;
const SYS_TCB_CREATE: u64 = 19;
const SYS_TCB_CONFIGURE: u64 = 17;
const SYS_TCB_START: u64 = 18;
const SYS_SEND: u64 = 1;
const SYS_CALL: u64 = 33;
const SYS_REPLY_RECV: u64 = 34;

const CAP_TYPE_ENDPOINT: u64 = 4;
const ENDPOINT_OBJECT_SIZE_BITS: u64 = 6;
const CAP_TYPE_TCB: u64 = 2;
const TCB_SIZE_BITS: u64 = 11;

const UNTYPED_SLOT: u64 = 1;
const EP_SLOT: u64 = 2;
const TCB_SLOT: u64 = 3;
const TCB_C2_SLOT: u64 = 4;

/// SYS_ERR_IPC_COPYOUT (shared ABI): u64::MAX - 2.
const SYS_ERR_IPC_COPYOUT: u64 = u64::MAX - 2;
/// SYS_ERR_IPC_TIMEOUT (shared ABI): u64::MAX - 1.
const SYS_ERR_IPC_TIMEOUT: u64 = u64::MAX - 1;

/// Deliberately unmapped user address: the component's VSpace carries only
/// its ELF frames (linked at 0x400000) and the auto-provisioned stack —
/// nothing maps here, so any vspace copyout against it must fail.
const BAD_OUT_PTR: u64 = 0x0000_7000_0000_0000;

/// Reply word the child sends back on its second REPLY_RECV (proves the
/// reply chain survived the typed-error delivery).
const REPLY_WORD: u64 = 0x1C2;
/// Caller word0 of the parent's first CALL (9.2 arm).
const CALL_WORD: u64 = 0x1C0;

/// Parent's phase-2 CALL word (delivered to the child's parked receive).
const PHASE2_CALL_WORD: u64 = 0x2C1;
/// Child's reply to the parent's phase-2 CALL (via the chained arm).
const PHASE2_REPLY_WORD: u64 = 0x2C2;
/// Child's reply word to C2 (the typed-error reply).
const C2_REPLY_WORD: u64 = 0x2C3;
/// Parent's phase-3 CALL word (the out-struct receive).
const PHASE3_CALL_WORD: u64 = 0x2C5;
/// Child's reply to the parent's phase-3 CALL.
const PHASE3_REPLY_WORD: u64 = 0x2C6;

/// Fallback deadline for the 10.2 blocking calls: a distinct typed-timeout
/// FAIL marker beats a silent stall.
const PHASE_TIMEOUT_US: u64 = 10_000_000;
/// Child timeout for the 9.2 arm (unchanged).
const CHILD_TIMEOUT_US: u64 = 5_000_000;

/// IPC-FASE5: the published scheduler clock — `sched_now_us` at byte
/// offset 72 of the RO telemetry page (0x7FFF_FF00_0000). Monotonic µs;
/// r15 is an absolute instant on it, so a µs budget converts here.
#[inline(always)]
fn sched_now_us() -> u64 {
    unsafe { core::ptr::read_volatile(0x7FFF_FF00_0048u64 as *const u64) }
}

#[inline(always)]
fn deadline_after(budget_us: u64) -> u64 {
    sched_now_us().saturating_add(budget_us)
}

/// Yield counts: the parent calls at 8; C2 sends at 24 — inside the child's
/// 64-yield processing window (single-CPU round-robin among equals).
const PARENT_SPIN_YIELDS: u64 = 8;
const C2_SPIN_YIELDS: u64 = 24;
const CHILD_WINDOW_YIELDS: u64 = 64;

/// Real receive out-struct (kernel `RecvOutput` layout, 128 bytes):
/// [sender_tid, label, length, badge, words[0..8], extra_caps_count,
/// cap_slots[0..3]]. Nonzero initializer keeps it in .data (loader-mapped
/// RW); the 0xDEAD pattern proves the kernel actually wrote it.
static mut RECV_OUT: [u64; 16] = [0xDEAD_BEEF_CAFE_F00D; 16];

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    print(b"[IC] alive\n");

    let rc = syscall6(
        SYS_RETYPE,
        UNTYPED_SLOT,
        EP_SLOT,
        CAP_TYPE_ENDPOINT,
        ENDPOINT_OBJECT_SIZE_BITS,
        1,
    );
    if rc != 0 {
        print(b"[IC] endpoint retype FAILED rc=");
        print_hex(rc);
        print(b"\n");
        park();
    }
    print(b"[IC] endpoint retype ok\n");

    let rc = syscall6(SYS_RETYPE, UNTYPED_SLOT, TCB_SLOT, CAP_TYPE_TCB, TCB_SIZE_BITS, 1);
    if rc != 0 {
        print(b"[IC] tcb retype FAILED rc=");
        print_hex(rc);
        print(b"\n");
        park();
    }

    let tid = syscall6(SYS_TCB_CREATE, TCB_SLOT, 0, 0, 0, 0);
    if tid == u64::MAX {
        print(b"[IC] tcb create FAILED\n");
        park();
    }
    print(b"[IC] child tcb created tid=");
    print_hex(tid);
    print(b"\n");

    // stack=0 auto-provisions a 4 KiB stack; vspace=0/cspace=0 keep the
    // roots inherited from SYS_TCB_CREATE (the parent's own).
    let stack_top = syscall6(
        SYS_TCB_CONFIGURE,
        TCB_SLOT,
        child_server as *const () as u64,
        0,
        0,
        0,
    );
    if stack_top == u64::MAX {
        print(b"[IC] tcb configure FAILED\n");
        park();
    }
    print(b"[IC] child configured stack_top=");
    print_hex(stack_top);
    print(b"\n");

    let rc = syscall6(SYS_TCB_START, TCB_SLOT, 0, 0, 0, 0);
    if rc != 0 {
        print(b"[IC] tcb start FAILED\n");
        park();
    }
    print(b"[IC] child started; yielding for it to block on REPLY_RECV\n");

    // Let the child run and block BEFORE the CALL so the delivery takes
    // the sender-context path deterministically.
    for _ in 0..10 {
        syscall2(SYS_YIELD, 0, 0);
    }

    // 9.2 arm: CALL(word0) — the child must wake with the typed error and
    // then hand REPLY_WORD back on its second REPLY_RECV.
    let rc = call_ep(EP_SLOT, CALL_WORD, 0);
    if rc == REPLY_WORD {
        print(b"[IC] parent reply observed ok\n");
    } else if rc == SYS_ERR_IPC_TIMEOUT {
        print(b"[IC] parent reply FAIL timeout\n");
        park();
    } else {
        print(b"[IC] parent reply WRONG rc=");
        print_hex(rc);
        print(b"\n");
        park();
    }

    // ── 10.2: spawn C2, then drive the reply-side arms ──────────────────
    let rc = syscall6(SYS_RETYPE, UNTYPED_SLOT, TCB_C2_SLOT, CAP_TYPE_TCB, TCB_SIZE_BITS, 1);
    if rc != 0 {
        print(b"[IC] c2 tcb retype FAILED rc=");
        print_hex(rc);
        print(b"\n");
        park();
    }
    let tid = syscall6(SYS_TCB_CREATE, TCB_C2_SLOT, 0, 0, 0, 0);
    if tid == u64::MAX {
        print(b"[IC] c2 tcb create FAILED\n");
        park();
    }
    let stack_top = syscall6(
        SYS_TCB_CONFIGURE,
        TCB_C2_SLOT,
        child_sender as *const () as u64,
        0,
        0,
        0,
    );
    if stack_top == u64::MAX {
        print(b"[IC] c2 tcb configure FAILED\n");
        park();
    }
    let rc = syscall6(SYS_TCB_START, TCB_C2_SLOT, 0, 0, 0, 0);
    if rc != 0 {
        print(b"[IC] c2 tcb start FAILED\n");
        park();
    }
    print(b"[IC] c2 started; yielding before phase-2 CALL\n");

    for _ in 0..PARENT_SPIN_YIELDS {
        syscall2(SYS_YIELD, 0, 0);
    }

    // Phase 2: CALL — delivered to the child's parked receive (register
    // fastpath); the child's chained reply wakes us with PHASE2_REPLY_WORD.
    let rc = call_ep(EP_SLOT, PHASE2_CALL_WORD, PHASE_TIMEOUT_US);
    if rc == PHASE2_REPLY_WORD {
        print(b"[IC] parent phase2 reply observed ok\n");
    } else if rc == SYS_ERR_IPC_TIMEOUT {
        print(b"[IC] parent phase2 reply FAIL timeout\n");
        park();
    } else {
        print(b"[IC] parent phase2 reply WRONG rc=");
        print_hex(rc);
        print(b"\n");
        park();
    }

    // Phase 3: CALL — the child is parked on a REPLY_RECV WITH a real
    // receive out-ptr, so this delivery is gated to the complete slowpath
    // and must fill RECV_OUT. The child's final reply (fastpath
    // direct-switch — both its gates pass for a CALL client) wakes us.
    let rc = call_ep(EP_SLOT, PHASE3_CALL_WORD, PHASE_TIMEOUT_US);
    if rc == PHASE3_REPLY_WORD {
        print(b"[IC] parent final reply observed ok\n");
    } else if rc == SYS_ERR_IPC_TIMEOUT {
        print(b"[IC] parent final reply FAIL timeout\n");
        park();
    } else {
        print(b"[IC] parent final reply WRONG rc=");
        print_hex(rc);
        print(b"\n");
        park();
    }

    park()
}

/// Child server: the first REPLY_RECV uses the deliberately unmapped
/// out pointer; the typed SYS_ERR_IPC_COPYOUT wake is the 9.2 PASS
/// evidence. The second REPLY_RECV returns the phase-2 CALL word when the
/// parent calls again; from there the 10.2 arms run.
#[unsafe(no_mangle)]
pub extern "C" fn child_server() -> ! {
    let rc = reply_recv(EP_SLOT, 0, BAD_OUT_PTR, CHILD_TIMEOUT_US);

    if rc == SYS_ERR_IPC_COPYOUT {
        print(b"[IC] sender-context copyout: PASS typed error observed\n");
    } else if rc == SYS_ERR_IPC_TIMEOUT {
        print(b"[IC] sender-context copyout: FAIL no delivery (timeout)\n");
    } else {
        print(b"[IC] sender-context copyout: FAIL rc=");
        print_hex(rc);
        print(b"\n");
    }

    // Reply to the parent (RSI = reply word0), receive the next message
    // register-only (R14 = 0): this parks until the parent's phase-2 CALL.
    let rc = reply_recv(EP_SLOT, REPLY_WORD, 0, PHASE_TIMEOUT_US);
    if rc != PHASE2_CALL_WORD {
        if rc == SYS_ERR_IPC_TIMEOUT {
            print(b"[IC] child phase2 FAIL timeout (no phase-2 CALL)\n");
        } else {
            print(b"[IC] child phase2 FAIL unexpected word rc=");
            print_hex(rc);
            print(b"\n");
        }
        park();
    }
    print(b"[IC] child phase2 call received ok\n");

    // Processing window: C2's SEND must land here (the endpoint has no
    // receive-blocked thread while we yield), queueing C2 for the chained
    // arm of the next REPLY_RECV.
    for _ in 0..CHILD_WINDOW_YIELDS {
        syscall2(SYS_YIELD, 0, 0);
    }

    // Reply to the parent with register-only receive (R14 = 0 — chained
    // fastpath eligible). The chained arm pops C2 and hands us its word0
    // (the unmapped address) in RAX.
    let rc = reply_recv(EP_SLOT, PHASE2_REPLY_WORD, 0, PHASE_TIMEOUT_US);
    if rc != BAD_OUT_PTR {
        if rc == SYS_ERR_IPC_TIMEOUT {
            print(b"[IC] child chained FAIL timeout\n");
        } else {
            print(b"[IC] child chained FAIL unexpected word rc=");
            print_hex(rc);
            print(b"\n");
        }
        park();
    }
    print(b"[IC] child chained next-client word observed\n");

    // Reply to C2 with a REAL receive out-ptr (R14 = &RECV_OUT): the whole
    // syscall is gated to the complete slowpath (10.1 gate (a)); C2's
    // reply copyout to its unmapped RSI fails and C2 wakes with the typed
    // error. We park on the receive side until the parent's phase-3 CALL,
    // which must fill RECV_OUT through the 9.2-gated slowpath delivery.
    let recv_out = &raw mut RECV_OUT as *mut [u64; 16] as u64;
    let rc = reply_recv(EP_SLOT, C2_REPLY_WORD, recv_out, PHASE_TIMEOUT_US);
    if rc != PHASE3_CALL_WORD {
        if rc == SYS_ERR_IPC_TIMEOUT {
            print(b"[IC] child phase3 FAIL timeout (no phase-3 CALL)\n");
        } else {
            print(b"[IC] child phase3 FAIL unexpected word rc=");
            print_hex(rc);
            print(b"\n");
        }
        park();
    }

    // Verify the out-struct, not just the registers: length at [2],
    // words[0] at [4], extra_caps_count at [12] (kernel RecvOutput layout).
    let out = unsafe { &*(&raw const RECV_OUT) };
    if out[2] == 1 && out[4] == PHASE3_CALL_WORD && out[12] == 0 {
        print(b"[IC] server recv out-struct written: PASS\n");
    } else {
        print(b"[IC] server recv out-struct written: FAIL len=");
        print_hex(out[2]);
        print(b" word0=");
        print_hex(out[4]);
        print(b" caps=");
        print_hex(out[12]);
        print(b"\n");
    }

    // Final reply to the parent (register-only receive, no queued client):
    // both 10.1 gates pass and the fastpath direct-switch serves it.
    let rc = reply_recv(EP_SLOT, PHASE3_REPLY_WORD, 0, PHASE_TIMEOUT_US);
    if rc == SYS_ERR_IPC_TIMEOUT {
        print(b"[IC] child final reply-recv timed out (parked)\n");
    }
    park()
}

/// C2: yield into the child's processing window, then SEND a message whose
/// word0 is the unmapped address. The child's chained reply-fastpath pops
/// us and makes us reply-blocked; the reply copyout to our (unmapped) RSI
/// must fail — we wake with the TYPED SYS_ERR_IPC_COPYOUT.
#[unsafe(no_mangle)]
pub extern "C" fn child_sender() -> ! {
    for _ in 0..C2_SPIN_YIELDS {
        syscall2(SYS_YIELD, 0, 0);
    }

    let rc: u64;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") SYS_SEND => rc,
            in("rdi") EP_SLOT,
            in("rsi") BAD_OUT_PTR,
            in("rdx") 0u64,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r15") deadline_after(PHASE_TIMEOUT_US) => _,
            out("r13") _,
            out("r14") _,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }

    if rc == SYS_ERR_IPC_COPYOUT {
        print(b"[IC] reply-context copyout: PASS typed error observed\n");
    } else if rc == SYS_ERR_IPC_TIMEOUT {
        print(b"[IC] reply-context copyout: FAIL timeout\n");
    } else {
        print(b"[IC] reply-context copyout: FAIL rc=");
        print_hex(rc);
        print(b"\n");
    }

    park()
}

/// REPLY_RECV(ep, reply_word0, recv_out_ptr, timeout_us) — R14 is the
/// receive out-struct pointer, R15 the C1 deadline, RSI the reply word0.
#[inline(always)]
fn reply_recv(ep: u64, reply_word0: u64, recv_out_ptr: u64, timeout_us: u64) -> u64 {
    let ret: u64;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") SYS_REPLY_RECV => ret,
            inout("rdi") ep => _,
            inout("rsi") reply_word0 => _,
            inout("rdx") 0u64 => _,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r14") recv_out_ptr => _,
            inout("r15") deadline_after(timeout_us) => _,
            out("r13") _,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    ret
}

/// CALL(ep, word0, timeout_us) — register-only request/reply.
///
/// RDI/RSI are CLOBBERS, not inputs: the reply delivery may overwrite
/// both, and an `in(...)` declaration lets LLVM cache the stale caller
/// value across the syscall — the class aeb16f170 closed on
/// `libveridian::syscalls::ipc_call` and 3ccab05b9 closed on the rest of
/// the active manifest inventory. This evidence component is outside
/// the manifest, so it kept the input-only shape; declared here for the
/// same reason as every other SYS_CALL wrapper (the reply carries no
/// identity in either register, so `=> _`).
#[inline(always)]
fn call_ep(ep: u64, word0: u64, timeout_us: u64) -> u64 {
    let ret: u64;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") SYS_CALL => ret,
            inout("rdi") ep => _,
            inout("rsi") word0 => _,
            inout("rdx") 0u64 => _,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r13") 0u64 => _,
            inout("r14") 0u64 => _,
            inout("r15") deadline_after(timeout_us) => _,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    ret
}

#[inline(always)]
fn park() -> ! {
    loop {
        syscall2(SYS_YIELD, 0, 0);
    }
}

#[inline(always)]
fn syscall2(nr: u64, a1: u64, a2: u64) -> u64 {
    let ret: u64;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") nr => ret,
            in("rdi") a1,
            in("rsi") a2,
            out("r8") _,
            out("r9") _,
            out("r10") _,
            out("r12") _,
            out("r13") _,
            out("r14") _,
            out("r15") _,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    ret
}

#[inline(always)]
fn syscall6(nr: u64, a1: u64, a2: u64, a3: u64, a4: u64, a5: u64) -> u64 {
    let ret: u64;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") nr => ret,
            in("rdi") a1,
            in("rsi") a2,
            in("rdx") a3,
            inout("r10") a4 => _,
            inout("r8") a5 => _,
            out("r9") _,
            out("r12") _,
            out("r13") _,
            out("r14") _,
            out("r15") _,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    ret
}

fn print(msg: &[u8]) {
    syscall2(SYS_PRINT, msg.as_ptr() as u64, msg.len() as u64);
}

fn print_hex(v: u64) {
    let mut buf = [0u8; 18];
    buf[0] = b'0';
    buf[1] = b'x';
    let mut idx = 2;
    let mut started = false;
    let mut shift = 60;
    while shift >= 0 {
        let nibble = ((v >> shift) & 0xF) as u8;
        if nibble != 0 || started || shift == 0 {
            started = true;
            buf[idx] = if nibble < 10 {
                b'0' + nibble
            } else {
                b'a' + (nibble - 10)
            };
            idx += 1;
        }
        if shift == 0 {
            break;
        }
        shift -= 4;
    }
    print(&buf[..idx]);
}
