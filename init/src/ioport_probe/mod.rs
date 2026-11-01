//! BSP-only userland evidence for F-GC-2, using the existing capability ABI.
//! The worker has its own CSpace and only a scoped port-0x80 grant. Its VSpace
//! is shared with the controller so the bounded observations can be collected.

mod contract;

use crate::runtime::*;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use libveridian::types::{CapRights, RecvOutput};
use veridian_shared::syscall_abi::*;

const PARENT_SELF: u64 = 5;
const RX_SELF: u64 = 6;
const WORKER: u64 = 7;
const CHILD_ROOT: u64 = 16;
const FAULT: u64 = 80;
const PORT_GRANT: u64 = 81;
const RECOVERY: u64 = 82;
const CHILD_SELF: u64 = 2;
const CHILD_PORT: u64 = 3;
const CHILD_REPORT: u64 = 4;
const CHILD_RECOVERY: u64 = 5;
const PORT: u16 = 0x80;
const BAD_RETURN: u64 = 0x4933_bad;
const TELEMETRY: u64 = 0x7fff_ff00_0000;

static RX_READY: AtomicBool = AtomicBool::new(false);
static PERMITTED: AtomicBool = AtomicBool::new(false);
static BEFORE: AtomicU64 = AtomicU64::new(u64::MAX);
static REVOKE_RESULT: AtomicU64 = AtomicU64::new(u64::MAX);
static RECOVERED: AtomicBool = AtomicBool::new(false);

unsafe extern "C" {
    static sec01_denied_in: u8;
}

fn fail(reason: &str) -> ! {
    print("[IO3] FAIL ");
    print(reason);
    print("\n");
    loop {
        yield_now();
    }
}

fn must(result: u64, reason: &str) {
    if result == u64::MAX {
        fail(reason);
    }
}

fn switches() -> &'static AtomicU64 {
    // The legacy native loader maps this shared telemetry page read-only.
    unsafe { &*(TELEMETRY as *const AtomicU64) }
}

fn hex(value: u64) {
    let mut text = [b'0'; 18];
    text[1] = b'x';
    for index in 0..16 {
        let nibble = ((value >> (60 - index * 4)) & 15) as u8;
        text[index + 2] = if nibble < 10 {
            b'0' + nibble
        } else {
            b'a' + nibble - 10
        };
    }
    print(core::str::from_utf8(&text).unwrap());
}

fn permitted_in() {
    unsafe {
        core::arch::asm!("in al, dx", in("dx") PORT, out("al") _, options(nostack, preserves_flags));
    }
}

#[unsafe(naked)]
unsafe extern "C" fn denied_in(counter: *const AtomicU64) -> u64 {
    core::arch::naked_asm!(
        "mov rax, [rdi]",
        "mov dx, 0x80",
        ".global sec01_denied_in",
        "sec01_denied_in:",
        "in al, dx",
        "ret",
    );
}

fn worker() -> ! {
    let cs: u16;
    unsafe {
        core::arch::asm!("mov {0:x}, cs", out(reg) cs, options(nomem, nostack, preserves_flags))
    };
    if cs & 3 != 3 {
        fail("worker is not Ring 3");
    }
    must(
        unsafe { syscall(SYS_IOPORT_ENABLE, CHILD_SELF, CHILD_PORT, 0, 0, 0) },
        "enable scoped port",
    );
    permitted_in();
    PERMITTED.store(true, Ordering::Release);
    print("[IO3] permitted IN returned CPL=3 port=0x80\n");
    BEFORE.store(switches().load(Ordering::Acquire), Ordering::Release);
    let result = cnode_revoke(CHILD_PORT);
    REVOKE_RESULT.store(result, Ordering::Release);
    if result != 0 {
        fail("self revoke failed");
    }
    unsafe { denied_in(switches() as *const AtomicU64) };
    print("[IO3] FAIL denied IN returned after revoke\n");
    let _ = send_words(CHILD_REPORT, BAD_RETURN, &[1]);
    fail("expected #GP did not occur");
}

fn recovered_worker() -> ! {
    permitted_in();
    RECOVERED.store(true, Ordering::Release);
    must(sys_signal(CHILD_RECOVERY, 1), "signal recovery");
    // The controller raises this worker above itself for recovery. It cannot
    // observe the notification until this self-suspend releases the CPU.
    let _ = tcb_suspend(CHILD_SELF);
    fail("recovered worker resumed after suspension");
}

fn park_receiver() -> ! {
    must(retype_tcb(RX_SELF), "receiver TCB cap");
    must(tcb_bind_current(RX_SELF), "bind receiver");
    RX_READY.store(true, Ordering::Release);
    let _ = tcb_suspend(RX_SELF);
    fail("bootstrap receiver resumed");
}

pub fn run() -> ! {
    if thread_arg0() == 0 {
        park_receiver();
    }
    if thread_arg0() != 1 {
        fail("requires the BSP legacy init profile");
    }
    print("[IO3] controller started\n");
    for _ in 0..10000 {
        if RX_READY.load(Ordering::Acquire) {
            break;
        }
        yield_now();
    }
    if !RX_READY.load(Ordering::Acquire) {
        fail("bootstrap receiver did not park");
    }
    must(tcb_suspend(RX_SELF), "park receiver definitively");
    must(retype_tcb(PARENT_SELF), "controller TCB cap");
    must(tcb_bind_current(PARENT_SELF), "bind controller");
    must(tcb_set_priority(PARENT_SELF, 160), "controller priority");
    must(retype_endpoint(FAULT), "fault endpoint");
    must(retype_notification(RECOVERY), "recovery notification");
    must(retype_cnode_into(CHILD_ROOT, 6), "worker CSpace");
    must(cnode_copy(CHILD_ROOT, CHILD_ROOT, 0), "worker self CNode");
    must(retype_tcb(WORKER), "worker TCB cap");
    must(tcb_create(WORKER, 0), "create worker");
    must(tcb_set_priority(WORKER, 80), "worker priority");
    must(
        cnode_mint(WORKER, CHILD_ROOT, CHILD_SELF, CapRights::RW.0, 0),
        "worker self TCB grant",
    );
    must(
        cnode_mint(
            CSPACE_IOPORT_SLOT,
            CSPACE_SELF_SLOT,
            PORT_GRANT,
            CapRights::ALL.0,
            (PORT as u64) << 16 | PORT as u64,
        ),
        "scoped parent port grant",
    );
    must(
        cnode_mint(
            PORT_GRANT,
            CHILD_ROOT,
            CHILD_PORT,
            CapRights::RW.0 | CapRights::REVOKE.0,
            0,
        ),
        "scoped worker port grant",
    );
    must(
        cnode_mint(FAULT, CHILD_ROOT, CHILD_REPORT, CapRights::WRITE.0, 0),
        "worker failure report",
    );
    must(
        cnode_mint(RECOVERY, CHILD_ROOT, CHILD_RECOVERY, CapRights::WRITE.0, 0),
        "worker recovery signal",
    );
    must(
        tcb_configure(WORKER, worker as *const () as u64, 0, 0, CHILD_ROOT),
        "configure worker",
    );
    must(tcb_set_fault_handler(WORKER, FAULT), "set fault endpoint");
    must(tcb_start(WORKER), "start worker");

    let mut message = RecvOutput::new();
    must(recv_word(FAULT, &mut message), "receive #GP");
    let at_receiver = switches().load(Ordering::Acquire);
    if message.label != 13 || message.length != 4 {
        fail("expected #GP IPC");
    }
    let mut snapshot = FaultSnapshotAbi::default();
    must(
        tcb_fault_get_snapshot(WORKER, &mut snapshot),
        "fault snapshot",
    );
    if snapshot.vector != message.label
        || snapshot.rip != message.words[0]
        || snapshot.fault_addr != message.words[1]
        || snapshot.error_code != message.words[2]
        || snapshot.rflags != message.words[3]
    {
        fail("fault IPC and snapshot differ");
    }
    let before = BEFORE.load(Ordering::Acquire);
    let evidence = contract::Fault {
        vector: snapshot.vector,
        address: snapshot.fault_addr,
        error: snapshot.error_code,
        rip: snapshot.rip,
        rflags: snapshot.rflags,
        rax: snapshot.rax,
    };
    if contract::validate(
        evidence,
        &raw const sec01_denied_in as u64,
        PERMITTED.load(Ordering::Acquire),
        REVOKE_RESULT.load(Ordering::Acquire),
        before,
        at_receiver,
    )
    .is_err()
    {
        print("[IO3] counters before=");
        hex(before);
        print(" at_fault=");
        hex(snapshot.rax);
        print(" receiver=");
        hex(at_receiver);
        print("\n");
        fail("fault oracle rejected the observation");
    }
    print("[IO3] denied IN confirmed vector=13 error=0 CPL=3 IOPL=0 no-switch=1\n");
    print("[IO3] counters before=");
    hex(before);
    print(" at_fault=");
    hex(snapshot.rax);
    print(" receiver=");
    hex(at_receiver);
    print("\n");

    must(
        unsafe { syscall(SYS_IOPORT_ENABLE, WORKER, PORT_GRANT, 0, 0, 0) },
        "regrant for recovery",
    );
    must(tcb_set_priority(WORKER, 200), "recovery worker priority");
    must(
        tcb_fault_reply_restart_at(WORKER, recovered_worker as *const () as u64),
        "recover through fault reply",
    );
    if sys_wait(RECOVERY) != 1 || !RECOVERED.load(Ordering::Acquire) {
        fail("recovery IN not observed");
    }
    print("[IO3] recovery IN returned after regrant\n");
    must(tcb_delete(WORKER), "delete recovered worker");
    for cap in [WORKER, PORT_GRANT, RECOVERY, FAULT, CHILD_ROOT] {
        must(cnode_revoke(cap), "revoke probe capability");
    }
    print("[IO3] worker deleted and probe grants revoked\n");
    print("[IO3] PASS local Ring 3 revoke, fault and recovery\n");
    loop {
        yield_now();
    }
}
