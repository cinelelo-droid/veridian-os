//! IPC sender-context copyout evidence component (C3, PLAN-PHASE9 9.2).
//!
//! Boot contract: minimal CSpace root (slot 0 = self CNode, slot 1 =
//! bootstrap Untyped). Evidence sequence:
//! 1. Retype one Endpoint (slot 2) and one TCB (slot 3) from the bootstrap
//!    untyped.
//! 2. SYS_TCB_CREATE the child — it inherits the parent's VSpace and
//!    CSpace — then configure it (entry = child_server, auto-provisioned
//!    stack, keep both inherited roots) and start it.
//! 3. The child blocks on REPLY_RECV with a DELIBERATELY UNMAPPED out
//!    pointer (R14). When the parent CALLs, the kernel's sender-context
//!    copyout into the child's VSpace must fail, and the child must wake
//!    with the TYPED SYS_ERR_IPC_COPYOUT (u64::MAX - 2) — never a success
//!    shape over an unwritten buffer.
//! 4. The child's second REPLY_RECV carries the reply word back to the
//!    parent, proving the reply chain survives the typed-error delivery.
//!    The parent parks after observing the reply word.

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
const SYS_CALL: u64 = 33;
const SYS_REPLY_RECV: u64 = 34;

const CAP_TYPE_ENDPOINT: u64 = 4;
const ENDPOINT_OBJECT_SIZE_BITS: u64 = 6;
const CAP_TYPE_TCB: u64 = 2;
const TCB_SIZE_BITS: u64 = 11;

const UNTYPED_SLOT: u64 = 1;
const EP_SLOT: u64 = 2;
const TCB_SLOT: u64 = 3;

/// SYS_ERR_IPC_COPYOUT (shared ABI): u64::MAX - 2.
const SYS_ERR_IPC_COPYOUT: u64 = u64::MAX - 2;
/// SYS_ERR_IPC_TIMEOUT (shared ABI): u64::MAX - 1.
const SYS_ERR_IPC_TIMEOUT: u64 = u64::MAX - 1;

/// Deliberately unmapped user address: the component's VSpace carries only
/// its ELF frames (linked at 0x400000) and the auto-provisioned stack —
/// nothing maps here, so the sender-context vspace copyout must fail.
const BAD_OUT_PTR: u64 = 0x0000_7000_0000_0000;

/// Reply word the child sends back on its second REPLY_RECV (proves the
/// reply chain survived the typed-error delivery).
const REPLY_WORD: u64 = 0x1C2;
/// Caller word0 of the parent's CALL.
const CALL_WORD: u64 = 0x1C0;
/// Child delivery timeout: if no CALL arrives, fail with a distinct marker
/// instead of blocking the evidence silently.
const CHILD_TIMEOUT_US: u64 = 5_000_000;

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

    // CALL(ep, word0, label, extra=0, extra_ptr=0, caps=0, cptrs=0,
    // window=0, out_ptr=0). Blocks until the child replies.
    let rc: u64;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") SYS_CALL => rc,
            in("rdi") EP_SLOT,
            in("rsi") CALL_WORD,
            in("rdx") 0u64,
            in("r10") 0u64,
            in("r8") 0u64,
            in("r9") 0u64,
            in("r12") 0u64,
            in("r13") 0u64,
            in("r14") 0u64,
            in("r15") 0u64,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }

    if rc == REPLY_WORD {
        print(b"[IC] parent reply observed ok\n");
    } else {
        print(b"[IC] parent reply WRONG rc=");
        print_hex(rc);
        print(b"\n");
    }

    park()
}

/// Child server: the first REPLY_RECV uses the deliberately unmapped
/// out pointer; the typed SYS_ERR_IPC_COPYOUT wake is the PASS evidence.
/// The second REPLY_RECV replies to the parent (its reply chain survives
/// the failed copyout) and then blocks forever — the boot parks.
#[unsafe(no_mangle)]
pub extern "C" fn child_server() -> ! {
    let rc: u64;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") SYS_REPLY_RECV => rc,
            in("rdi") EP_SLOT,
            in("rsi") 0u64,
            in("rdx") 0u64,
            in("r10") 0u64,
            in("r8") 0u64,
            in("r9") 0u64,
            in("r12") 0u64,
            in("r14") BAD_OUT_PTR,
            in("r15") CHILD_TIMEOUT_US,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }

    if rc == SYS_ERR_IPC_COPYOUT {
        print(b"[IC] sender-context copyout: PASS typed error observed\n");
    } else if rc == SYS_ERR_IPC_TIMEOUT {
        print(b"[IC] sender-context copyout: FAIL no delivery (timeout)\n");
    } else {
        print(b"[IC] sender-context copyout: FAIL rc=");
        print_hex(rc);
        print(b"\n");
    }

    // Reply to the parent: RSI carries the reply word0; out_ptr=0 (no
    // buffer — the reply words arrive in registers). Timeout 0 blocks
    // forever after the reply is sent; the boot parks here.
    let rc: u64;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") SYS_REPLY_RECV => rc,
            in("rdi") EP_SLOT,
            in("rsi") REPLY_WORD,
            in("rdx") 0u64,
            in("r10") 0u64,
            in("r8") 0u64,
            in("r9") 0u64,
            in("r12") 0u64,
            in("r14") 0u64,
            in("r15") 0u64,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }

    park()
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
            in("r10") a4,
            in("r8") a5,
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
