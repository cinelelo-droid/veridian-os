//! ext-ipc-e2e — the first real native-userspace IPC conversation
//! end-to-end on this kernel (external lane `ext-ipc-e2e`).
//!
//! Boot contract (COMPONENT-ABI.md, the `ipc_copyout`/`ipc_timeout`
//! component shape verbatim): entry `_start` at the ELF `e_entry`,
//! kernel-provided stack, rdi=rsi=0, MINIMAL CSpace root (slot 0 =
//! self CNode, slot 1 = bootstrap Untyped, ADR-0005). The manifest
//! pipeline (`manifest.vcmf` + hash-pinned ELF in the initramfs,
//! `component-manifest` boot) spawns this component as the RootTask
//! role.
//!
//! Honest shape (evidence, not the brief's guess): this domain spawns
//! its second participant as a real userland thread in the SAME domain
//! via `SYS_TCB_CREATE`/`_CONFIGURE`/`_START` — the loader/spawner path
//! `ipc_copyout` proved at boot. "init spawning a second process" has
//! no cap-handoff channel between spawned components (each component
//! gets a minimal root; nothing mints an endpoint across domains), so
//! the two-threads-in-one-domain conversation is the strongest shape
//! the codebase actually supports today. Both participants are real
//! TCB objects in the real object model (CNode slots + bound IPC
//! buffers set via `SYS_TCB_SET_IPC_BUFFER` row 87) and they exchange
//! through a real retype-carved Endpoint, all out of the bootstrap
//! Untyped authority (slot 1) — no fixtures, no stubs.
//!
//! THE CONVERSATION:
//!   POS-1: client --SYS_CALL(EP, word0=0xa11ce001, label=0xc0de,
//!          buffered extra words 0xe2e2e2e2/0xe2e3e2e3, R15 deadline)-->
//!          server observes len=3 + all three words + label + sender
//!          tid in its bound buffer's kernel-written out-block,
//!          --SYS_REPLY(0xb0b0b0b0)--> client observes the reply word.
//!   POS-2: client --SYS_CALL carrying ONE capability (a badged
//!          notification copy, badge 0x2, WRITE|GRANT) --> the server's
//!          declared recv window (dest=self CNode, first=W_SLOT,
//!          count=3) takes the deposit; the out-block reports count=1
//!          and the deposited slot; --SYS_REPLY(0xcafecafe)-->.
//!
//! BADGE OR (@92 lineage): the server signals through the DEPOSITED
//! cap (badge 0x2 — proves the deposit kept badge + WRITE) and through
//! the parent's minted copy (badge 0x5) before its next RECV; the
//! bound-notification consult installed by `SYS_TCB_BIND_NOTIFICATION`
//! (row 92, bound at setup while the target was unstarted) wakes it
//! with the OR'd word 0x7 and the signal-class sentinel
//! `out_sender_tid = u64::MAX` in one delivery.
//!
//! NEGATIVE LEGS (typed codes verbatim from the frozen ABI):
//!   N1  NBSEND, no receiver queued          -> SYS_ERR_IPC_WOULD_BLOCK
//!   N2  SYS_SIGNAL on a badge-0 notification-> SYS_ERR_NOTIFICATION_UNBADGED
//!       (refused before any state moves — the later 0x7 wake proves
//!       the word was never contaminated)
//!   N4  NBRECV, no sender queued            -> SYS_ERR_IPC_WOULD_BLOCK
//!   N5  RECV with deadline already lapsed   -> SYS_ERR_IPC_TIMEOUT
//!       (R15=1 <= sched_now_us: immediate, never queued)
//!   N5b NBSEND right after N5               -> SYS_ERR_IPC_WOULD_BLOCK
//!       (if the lapsed RECV had leaked a queue node, this would
//!       DELIVER to it instead — the no-residue proof)
//!   N6  RECV with a real future deadline and no peer -> arms, lapses,
//!       purges -> SYS_ERR_IPC_TIMEOUT
//!   N6b NBSEND right after N6               -> SYS_ERR_IPC_WOULD_BLOCK
//!       (the purged node is gone — the drain/purge proof)
//!   N3  NBSEND carrying a cap while the head receiver's declared
//!       window is absent (slot_count=0) -> SYS_ERR_IPC_NO_RECV_SLOTS
//!       (the frozen contract's window-vote code; WOULD_BLOCK is the
//!       no-deliverable-peer code — both proved, the distinction named)
//!
//! TEARDOWN (no leaks): the server's final state is a PARKED RECV on
//! EP; the parent deletes it (`SYS_TCB_DELETE`) and proves the endpoint
//! receive queue drained (NBSEND -> WOULD_BLOCK; a leaked splice node
//! would make it deliver), deletes the client, unmaps the three buffer
//! frames, revokes every carved/minted/deposited cap, and exits through
//! `SYS_PROCESS_EXIT` — the kernel's own A3 reaper conservation print
//! (`[A3] process exit: PASS pmm=.. registries restored`) is the
//! no-leak census: PMM frames + every typed registry must return to
//! the boot baseline. Queue-splice cleanliness is proven twice: the
//! N5b/N6b no-residue probes and the post-delete empty-queue probe.
//!
//! All evidence is verbatim `[EXT]`/`[A3]` serial lines from REAL runs
//! committed under `kernel/logs/ext-ipc-e2e/`.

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

// ─── Frozen syscall rows (shared/src/syscall_abi.rs; the host pin
// r_ext_ipc_e2e.rs asserts these literals against the ABI file) ──────
const SYS_YIELD: u64 = 0;
const SYS_SEND: u64 = 1;
const SYS_RECV: u64 = 2;
const SYS_RETYPE: u64 = 3;
const SYS_PRINT: u64 = 4;
const SYS_THREAD_ID: u64 = 5;
const SYS_FRAME_MAP: u64 = 8;
const SYS_FRAME_UNMAP: u64 = 9;
const SYS_CSPACE_ROOT_RADIX: u64 = 11;
const SYS_TCB_BIND_CURRENT: u64 = 12;
const SYS_TCB_CONFIGURE: u64 = 17;
const SYS_TCB_START: u64 = 18;
const SYS_TCB_CREATE: u64 = 19;
const SYS_TCB_DELETE: u64 = 20;
const SYS_CNODE_MINT: u64 = 21;
const SYS_CNODE_REVOKE: u64 = 23;
const SYS_SIGNAL: u64 = 24;
const SYS_CALL: u64 = 33;
const SYS_PROCESS_EXIT: u64 = 49;
const SYS_TCB_SET_IPC_BUFFER: u64 = 87;
const SYS_NBSEND: u64 = 89;
const SYS_NBRECV: u64 = 90;
const SYS_REPLY: u64 = 91;
const SYS_TCB_BIND_NOTIFICATION: u64 = 92;

// ─── Cap types / retype sizes / rights (capability.rs + space.rs) ───
const CAP_TYPE_TCB: u64 = 2;
const CAP_TYPE_ENDPOINT: u64 = 4;
const CAP_TYPE_NOTIFICATION: u64 = 5;
const CAP_TYPE_FRAME: u64 = 7;
const TCB_SIZE_BITS: u64 = 11;
const ENDPOINT_SIZE_BITS: u64 = 6;
const NOTIFICATION_SIZE_BITS: u64 = 6;
const FRAME_SIZE_BITS: u64 = 12;
const RIGHTS_WRITE: u64 = 1 << 1;
const RIGHTS_WRITE_GRANT: u64 = (1 << 1) | (1 << 3);
const FRAME_MAP_WRITE: u64 = 1 << 0;

// ─── Typed error words (shared/src/syscall_abi.rs) ──────────────────
const SYS_ERR_IPC_TIMEOUT: u64 = u64::MAX - 1;
const SYS_ERR_IPC_NO_RECV_SLOTS: u64 = u64::MAX - 20;
const SYS_ERR_IPC_WOULD_BLOCK: u64 = u64::MAX - 25;
const SYS_ERR_NOTIFICATION_UNBADGED: u64 = u64::MAX - 27;

// ─── Bootstrap root layout (shared/src/slot_layout.rs) ──────────────
const SELF_CNODE_SLOT: u64 = 0;
const UNTYPED_SLOT: u64 = 1;

// ─── This domain's root CNode slot plan ─────────────────────────────
const EP_SLOT: u64 = 2;
const NOTIF_SLOT: u64 = 3;
const TCB_PROBE_SLOT: u64 = 4;
const TCB_CLIENT_SLOT: u64 = 5;
const TCB_SERVER_SLOT: u64 = 6;
const FRAME_PARENT_SLOT: u64 = 7;
const FRAME_CLIENT_SLOT: u64 = 8;
const FRAME_SERVER_SLOT: u64 = 9;
const MINT_SIGNAL_SLOT: u64 = 40; // notification copy, badge 0x5, WRITE
const MINT_XFER_SLOT: u64 = 41; // notification copy, badge 0x2, WRITE|GRANT
const MINT_VETO_SLOT: u64 = 42; // notification copy, badge 0x2, WRITE|GRANT

// ─── IPC buffer vaddars (mapped 4 KiB frames; the kernel accesses the
// buffers through the bound frames' phys, never these addresses) ────
const BUF_PARENT_VA: u64 = 0x0000_1000_0000_0000;
const BUF_CLIENT_VA: u64 = 0x0000_1000_0000_1000;
const BUF_SERVER_VA: u64 = 0x0000_1000_0000_2000;

// ─── IpcBufferAbi field offsets (the 512-byte layout of
// shared/src/syscall_abi.rs; the host pin asserts the layout) ───────
const BUF_SEND_WORDS: usize = 0;
const BUF_SEND_CPTRS: usize = 56;
const BUF_RECV_DEST_CNODE: usize = 80;
const BUF_RECV_FIRST_SLOT: usize = 88;
const BUF_RECV_SLOT_COUNT: usize = 96;
const BUF_OUT_SENDER_TID: usize = 104;
const BUF_OUT_BADGE: usize = 112;
const BUF_OUT_LABEL: usize = 120;
const BUF_OUT_LENGTH: usize = 128;
const BUF_OUT_WORDS: usize = 136;
const BUF_OUT_EXTRA_CAPS_COUNT: usize = 200;
const BUF_OUT_CAP_SLOTS: usize = 208;

// ─── Conversation constants ─────────────────────────────────────────
const POS1_WORD0: u64 = 0xA11C_E001;
const POS1_EXTRA1: u64 = 0xE2E2_E2E2;
const POS1_EXTRA2: u64 = 0xE2E3_E2E3;
const POS1_LABEL: u64 = 0xC0DE;
const POS1_REPLY: u64 = 0xB0B0_B0B0;
const POS2_WORD0: u64 = 0xCA91_0002;
const POS2_EXTRA1: u64 = 0xC2C2_C2C2;
const POS2_LABEL: u64 = 0x0001;
const POS2_REPLY: u64 = 0xCAFE_CAFE;
const BADGE_A: u64 = 0x5;
const BADGE_B: u64 = 0x2;
const BADGE_OR: u64 = 0x7;
const VETO_RELEASE_WORD: u64 = 0xF00D_F00D;
const POST_WORD0: u64 = 0xF1F1_0005;
const POST_REPLY: u64 = 0x5152_5152;
const PHASE_BUDGET_US: u64 = 60_000_000;
const LAPSE_BUDGET_US: u64 = 200_000;

// ─── Handoff state (volatile statics; nonzero initializers keep them
// in the loader-mapped RW .data — the ipc_copyout convention, .bss is
// not guaranteed zeroed) ────────────────────────────────────────────
static mut S_STATE: u64 = 0xDEAD_0000_0000_0000;
static mut C_STATE: u64 = 0xDEAD_0000_0000_0000;
static mut W_SLOT: u64 = 200;

// Server leg states.
const S_RECV_POS1: u64 = 1;
const S_RECV_POS2: u64 = 2;
const S_BOUND: u64 = 3;
const S_RECV_VETO: u64 = 4;
const S_RECV_POST: u64 = 5;
const S_RECV_PARK: u64 = 6;
const S_FAILED: u64 = 0xDEAD;

// Client leg states.
const C_CALL_POS1: u64 = 1;
const C_CALL_POS2: u64 = 2;
const C_DONE: u64 = 3;
const C_FAILED: u64 = 0xDEAD;

#[inline(always)]
fn s_state(v: u64) {
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!(S_STATE), v) }
}
#[inline(always)]
fn s_state_get() -> u64 {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(S_STATE)) }
}
#[inline(always)]
fn c_state(v: u64) {
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!(C_STATE), v) }
}
#[inline(always)]
fn c_state_get() -> u64 {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(C_STATE)) }
}
#[inline(always)]
fn w_slot_get() -> u64 {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(W_SLOT)) }
}
#[inline(always)]
fn w_slot_set(v: u64) {
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!(W_SLOT), v) }
}

// ─── IPC buffer access (volatile field access at the mapped vaddr) ──
#[inline(always)]
fn buf_wr(base: u64, off: usize, v: u64) {
    unsafe { core::ptr::write_volatile((base + off as u64) as *mut u64, v) }
}
#[inline(always)]
fn buf_rd(base: u64, off: usize) -> u64 {
    unsafe { core::ptr::read_volatile((base + off as u64) as *const u64) }
}

// ─── Syscall plumbing ───────────────────────────────────────────────
#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn sys10(
    nr: u64,
    rdi: u64,
    rsi: u64,
    rdx: u64,
    r10: u64,
    r8: u64,
    r9: u64,
    r12: u64,
    r14: u64,
    r15: u64,
) -> u64 {
    let ret: u64;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") nr => ret,
            in("rdi") rdi,
            in("rsi") rsi,
            in("rdx") rdx,
            inlateout("r10") r10 => _,
            inlateout("r8") r8 => _,
            inlateout("r9") r9 => _,
            inlateout("r12") r12 => _,
            inlateout("r14") r14 => _,
            inlateout("r15") r15 => _,
            out("r13") _,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    ret
}

fn sys2(nr: u64, a: u64, b: u64) -> u64 {
    sys10(nr, a, b, 0, 0, 0, 0, 0, 0, 0)
}

fn sys3(nr: u64, a: u64, b: u64, c: u64) -> u64 {
    sys10(nr, a, b, c, 0, 0, 0, 0, 0, 0)
}

fn sys5(nr: u64, a: u64, b: u64, c: u64, d: u64, e: u64) -> u64 {
    sys10(nr, a, b, c, d, e, 0, 0, 0, 0)
}

fn print(msg: &[u8]) {
    sys2(SYS_PRINT, msg.as_ptr() as u64, msg.len() as u64);
}

fn print_hex(v: u64) {
    let mut buf = [0u8; 18];
    buf[0] = b'0';
    buf[1] = b'x';
    let mut idx = 2;
    let mut started = false;
    let mut shift = 60;
    loop {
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

// ─── IPC-FASE5 clock: `sched_now_us` at byte 72 of the RO telemetry
// page (0x7FFF_FF00_0048); R15 deadlines are absolute instants on it.
#[inline(always)]
fn sched_now_us() -> u64 {
    unsafe { core::ptr::read_volatile(0x7FFF_FF00_0048u64 as *const u64) }
}

#[inline(always)]
fn deadline_after(budget_us: u64) -> u64 {
    sched_now_us().saturating_add(budget_us)
}

fn wait_clock_alive() {
    // The past-deadline leg passes R15=1; spin until the published
    // clock has demonstrably advanced past it.
    let mut spins = 0u64;
    while sched_now_us() <= 2 {
        sys2(SYS_YIELD, 0, 0);
        spins += 1;
        if spins > 10_000_000 {
            print(b"[EXT] FAIL clock never advanced\n");
            park();
        }
    }
}

fn park() -> ! {
    loop {
        sys2(SYS_YIELD, 0, 0);
    }
}

fn fail(tag: &str, rc: u64) -> ! {
    print(b"[EXT] FAIL ");
    print(tag.as_bytes());
    print(b" rc=");
    print_hex(rc);
    print(b"\n");
    park();
}

// Spin until `state()` reads `want`; bounded so a broken leg parks
// loudly instead of hanging the run (the ipc_copyout convention).
fn wait_state(tag: &str, state: fn() -> u64, want: u64) {
    let mut spins = 0u64;
    while state() != want {
        if state() == S_FAILED || state() == C_FAILED {
            print(b"[EXT] FAIL peer leg failed during ");
            print(tag.as_bytes());
            print(b"\n");
            park();
        }
        sys2(SYS_YIELD, 0, 0);
        spins += 1;
        if spins > 10_000_000 {
            print(b"[EXT] FAIL wait ");
            print(tag.as_bytes());
            print(b" never reached state ");
            print_hex(want);
            print(b"\n");
            park();
        }
    }
}

// After a peer announces its next RECV leg, yield enough that it has
// actually entered the kernel and queued (single-CPU round-robin; the
// ipc_copyout windows proved 10 yields sufficient — 16 keeps margin).
fn let_it_park() {
    for _ in 0..16 {
        sys2(SYS_YIELD, 0, 0);
    }
}

// ─── IPC verb wrappers (register maps: shared/src/syscall_abi.rs).
// Buffered callers: extra word/cap bodies ride the bound buffer
// (R8/R12 ignored), counts ride R10/R9. ──────────────────────────────
fn nbsend_ep(ep: u64, word0: u64, label: u64, extra: u64, caps: u64) -> u64 {
    sys10(SYS_NBSEND, ep, word0, label, extra, 0, caps, 0, 0, 0)
}

fn send_ep(ep: u64, word0: u64, label: u64, dl: u64) -> u64 {
    sys10(SYS_SEND, ep, word0, label, 0, 0, 0, 0, 0, dl)
}

fn recv_ep(ep: u64, out_ptr: u64, dl: u64) -> u64 {
    sys10(SYS_RECV, ep, 0, 0, 0, 0, 0, 0, out_ptr, dl)
}

fn nbrecv_ep(ep: u64, out_ptr: u64) -> u64 {
    sys10(SYS_NBRECV, ep, 0, 0, 0, 0, 0, 0, out_ptr, 0)
}

fn call_ep(ep: u64, word0: u64, label: u64, extra: u64, caps: u64, dl: u64) -> u64 {
    sys10(SYS_CALL, ep, word0, label, extra, 0, caps, 0, 0, dl)
}

fn reply(word0: u64, label: u64) -> u64 {
    sys10(SYS_REPLY, 0, word0, label, 0, 0, 0, 0, 0, 0)
}

fn signal_cap(notif: u64) -> u64 {
    sys2(SYS_SIGNAL, notif, 0)
}

// ─── The server thread ──────────────────────────────────────────────
#[unsafe(no_mangle)]
pub extern "C" fn server_main() -> ! {
    // s1: observe the 3-word conversation message in the bound buffer's
    // kernel-written out-block.
    s_state(S_RECV_POS1);
    let w0 = recv_ep(EP_SLOT, 0, deadline_after(PHASE_BUDGET_US));
    if w0 != POS1_WORD0 {
        print(b"[EXT] server s1: FAIL word0 rc=");
        print_hex(w0);
        print(b"\n");
        s_state(S_FAILED);
        park();
    }
    let len = buf_rd(BUF_SERVER_VA, BUF_OUT_LENGTH);
    let lab = buf_rd(BUF_SERVER_VA, BUF_OUT_LABEL);
    let sender = buf_rd(BUF_SERVER_VA, BUF_OUT_SENDER_TID);
    let b0 = buf_rd(BUF_SERVER_VA, BUF_OUT_WORDS);
    let b1 = buf_rd(BUF_SERVER_VA, BUF_OUT_WORDS + 8);
    let b2 = buf_rd(BUF_SERVER_VA, BUF_OUT_WORDS + 16);
    if len != 3 || lab != POS1_LABEL || b0 != POS1_WORD0 || b1 != POS1_EXTRA1 || b2 != POS1_EXTRA2 {
        print(b"[EXT] server s1: FAIL out-block len=");
        print_hex(len);
        print(b" label=");
        print_hex(lab);
        print(b" w=");
        print_hex(b0);
        print(b" ");
        print_hex(b1);
        print(b" ");
        print_hex(b2);
        print(b"\n");
        s_state(S_FAILED);
        park();
    }
    print(b"[EXT] server s1: words ok len=3 label=0xc0de w0=0xa11ce001 w1=0xe2e2e2e2 w2=0xe2e3e2e3 sender=");
    print_hex(sender);
    print(b"\n");
    let rc = reply(POS1_REPLY, POS1_LABEL);
    if rc != 0 {
        fail("server s1 reply", rc);
    }
    print(b"[EXT] server s1: replied 0xb0b0b0b0\n");

    // s2: declare the recv window (self CNode, first=W_SLOT, 3 slots),
    // observe the cap-carrying call — the deposit lands in the window
    // and the out-block reports it.
    buf_wr(BUF_SERVER_VA, BUF_RECV_DEST_CNODE, SELF_CNODE_SLOT);
    buf_wr(BUF_SERVER_VA, BUF_RECV_FIRST_SLOT, w_slot_get());
    buf_wr(BUF_SERVER_VA, BUF_RECV_SLOT_COUNT, 3);
    s_state(S_RECV_POS2);
    let w0 = recv_ep(EP_SLOT, 0, deadline_after(PHASE_BUDGET_US));
    if w0 != POS2_WORD0 {
        print(b"[EXT] server s2: FAIL word0 rc=");
        print_hex(w0);
        print(b"\n");
        s_state(S_FAILED);
        park();
    }
    let extra = buf_rd(BUF_SERVER_VA, BUF_OUT_EXTRA_CAPS_COUNT);
    let slot0 = buf_rd(BUF_SERVER_VA, BUF_OUT_CAP_SLOTS);
    let w1 = buf_rd(BUF_SERVER_VA, BUF_OUT_WORDS + 8);
    if extra != 1 || slot0 != w_slot_get() || w1 != POS2_EXTRA1 {
        print(b"[EXT] server s2: FAIL deposit extra=");
        print_hex(extra);
        print(b" slot0=");
        print_hex(slot0);
        print(b" w1=");
        print_hex(w1);
        print(b"\n");
        s_state(S_FAILED);
        park();
    }
    print(b"[EXT] server s2: cap deposited slot=");
    print_hex(slot0);
    print(b" count=1 extra=1\n");
    let rc = reply(POS2_REPLY, POS2_LABEL);
    if rc != 0 {
        fail("server s2 reply", rc);
    }
    print(b"[EXT] server s2: replied 0xcafecafe\n");

    // The deposited cap is USED here: signal through the window slot.
    // rc == 0 proves the deposited capability is live AND kept its
    // badge (a badge-0 deposit would answer SYS_ERR_NOTIFICATION_UNBADGED).
    let rc = signal_cap(w_slot_get());
    if rc != 0 {
        print(b"[EXT] server s2: deposited-cap signal FAIL rc=");
        print_hex(rc);
        print(b"\n");
        s_state(S_FAILED);
        park();
    }
    print(b"[EXT] server s2: deposited-cap signal ok (badge 0x2 accrued)\n");

    // Badge OR: signal the parent's minted copy (badge 0x5) too — the
    // notification word now holds 0x2|0x5 = 0x7. The next RECV's bound
    // consult (@92, bound at setup) consumes it as one signal-class
    // wake: word 0x7 with the u64::MAX sender sentinel.
    let rc = signal_cap(MINT_SIGNAL_SLOT);
    if rc != 0 {
        print(b"[EXT] server s3: minted-copy signal FAIL rc=");
        print_hex(rc);
        print(b"\n");
        s_state(S_FAILED);
        park();
    }

    // s3: the bound-notification consult wake.
    s_state(S_BOUND);
    let word = recv_ep(EP_SLOT, 0, deadline_after(PHASE_BUDGET_US));
    let sender = buf_rd(BUF_SERVER_VA, BUF_OUT_SENDER_TID);
    let badge = buf_rd(BUF_SERVER_VA, BUF_OUT_BADGE);
    let lab = buf_rd(BUF_SERVER_VA, BUF_OUT_LABEL);
    let len = buf_rd(BUF_SERVER_VA, BUF_OUT_LENGTH);
    let b0 = buf_rd(BUF_SERVER_VA, BUF_OUT_WORDS);
    if word != BADGE_OR || sender != u64::MAX || badge != BADGE_OR || lab != 0 || len != 1 || b0 != BADGE_OR
    {
        print(b"[EXT] server s3: FAIL wake word=");
        print_hex(word);
        print(b" sender=");
        print_hex(sender);
        print(b" badge=");
        print_hex(badge);
        print(b" len=");
        print_hex(len);
        print(b"\n");
        s_state(S_FAILED);
        park();
    }
    print(b"[EXT] server s3: bound-wake word=0x7 sender=0xffffffffffffffff (badge OR 0x2|0x5 via @92)\n");

    // s4: park RECV with the window re-declared absent (slot_count=0)
    // — the parent's cap-carrying NBSEND must be refused (window veto)
    // and its plain 1-word SEND releases this leg.
    buf_wr(BUF_SERVER_VA, BUF_RECV_SLOT_COUNT, 0);
    s_state(S_RECV_VETO);
    let w0 = recv_ep(EP_SLOT, 0, deadline_after(PHASE_BUDGET_US));
    if w0 != VETO_RELEASE_WORD {
        print(b"[EXT] server s4: FAIL released word rc=");
        print_hex(w0);
        print(b"\n");
        s_state(S_FAILED);
        park();
    }
    let len = buf_rd(BUF_SERVER_VA, BUF_OUT_LENGTH);
    if len != 1 {
        print(b"[EXT] server s4: FAIL release len=");
        print_hex(len);
        print(b"\n");
        s_state(S_FAILED);
        park();
    }
    print(b"[EXT] server s4: released word=0xf00df00d len=1\n");

    // s5: the post-lapse conversation — the parent's CALL must arrive
    // here (not on any stale wait residue) and take the reply.
    s_state(S_RECV_POST);
    let w0 = recv_ep(EP_SLOT, 0, deadline_after(PHASE_BUDGET_US));
    if w0 != POST_WORD0 {
        print(b"[EXT] server s5: FAIL post word rc=");
        print_hex(w0);
        print(b"\n");
        s_state(S_FAILED);
        park();
    }
    let rc = reply(POST_REPLY, 0);
    if rc != 0 {
        fail("server s5 reply", rc);
    }
    print(b"[EXT] server s5: replied 0x51525152\n");

    // s6: park a real queued RECV — the teardown deletes this thread
    // mid-queue and the post-delete empty-queue probe proves the splice
    // drained.
    s_state(S_RECV_PARK);
    let _ = recv_ep(EP_SLOT, 0, 0);
    // Unreachable by design; if it ever resumes, say so honestly.
    print(b"[EXT] server s6: FAIL park recv returned\n");
    park();
}

// ─── The client thread: two CALL conversations; the reply word is
// the frozen reply contract (observed in the syscall return) ─────────
#[unsafe(no_mangle)]
pub extern "C" fn client_main() -> ! {
    // c1: 3-word buffered call.
    buf_wr(BUF_CLIENT_VA, BUF_SEND_WORDS, POS1_EXTRA1);
    buf_wr(BUF_CLIENT_VA, BUF_SEND_WORDS + 8, POS1_EXTRA2);
    c_state(C_CALL_POS1);
    let r = call_ep(
        EP_SLOT,
        POS1_WORD0,
        POS1_LABEL,
        2,
        0,
        deadline_after(PHASE_BUDGET_US),
    );
    if r != POS1_REPLY {
        print(b"[EXT] client c1: FAIL reply rc=");
        print_hex(r);
        print(b"\n");
        c_state(C_FAILED);
        park();
    }
    print(b"[EXT] client c1: reply 0xb0b0b0b0 ok (3 words sent)\n");

    // c2: buffered call carrying one capability (the badge-0x2
    // notification copy) into the server's declared window.
    buf_wr(BUF_CLIENT_VA, BUF_SEND_WORDS, POS2_EXTRA1);
    buf_wr(BUF_CLIENT_VA, BUF_SEND_CPTRS, MINT_XFER_SLOT);
    c_state(C_CALL_POS2);
    let r = call_ep(
        EP_SLOT,
        POS2_WORD0,
        POS2_LABEL,
        1,
        1,
        deadline_after(PHASE_BUDGET_US),
    );
    if r != POS2_REPLY {
        print(b"[EXT] client c2: FAIL reply rc=");
        print_hex(r);
        print(b"\n");
        c_state(C_FAILED);
        park();
    }
    print(b"[EXT] client c2: reply 0xcafecafe ok (cap slot 41 transferred)\n");

    c_state(C_DONE);
    park();
}

// ─── The parent: setup authority, negative legs, driver, teardown ───
#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    print(b"[EXT] alive tid=");
    let my_tid = sys2(SYS_THREAD_ID, 0, 0);
    print_hex(my_tid);
    print(b"\n");

    // Root CNode radix — the recv-window deposit slot must fit.
    let radix = sys2(SYS_CSPACE_ROOT_RADIX, 0, 0);
    if radix == u64::MAX || radix < 8 {
        print(b"[EXT] FAIL root radix unusable: ");
        print_hex(radix);
        print(b"\n");
        park();
    }
    if (1u64 << radix) > 208 {
        w_slot_set((1u64 << radix) - 8);
    }
    print(b"[EXT] root radix bits=");
    print_hex(radix);
    print(b" window slot=");
    print_hex(w_slot_get());
    print(b"\n");

    // Carve the object set from the bootstrap untyped (real authority).
    let rc = sys5(
        SYS_RETYPE,
        UNTYPED_SLOT,
        EP_SLOT,
        CAP_TYPE_ENDPOINT,
        ENDPOINT_SIZE_BITS,
        1,
    );
    if rc != 0 {
        fail("retype endpoint", rc);
    }
    let rc = sys5(
        SYS_RETYPE,
        UNTYPED_SLOT,
        NOTIF_SLOT,
        CAP_TYPE_NOTIFICATION,
        NOTIFICATION_SIZE_BITS,
        1,
    );
    if rc != 0 {
        fail("retype notification", rc);
    }
    for slot in [TCB_PROBE_SLOT, TCB_CLIENT_SLOT, TCB_SERVER_SLOT] {
        let rc = sys5(SYS_RETYPE, UNTYPED_SLOT, slot, CAP_TYPE_TCB, TCB_SIZE_BITS, 1);
        if rc != 0 {
            fail("retype tcb", rc);
        }
    }
    for slot in [FRAME_PARENT_SLOT, FRAME_CLIENT_SLOT, FRAME_SERVER_SLOT] {
        let rc = sys5(SYS_RETYPE, UNTYPED_SLOT, slot, CAP_TYPE_FRAME, FRAME_SIZE_BITS, 1);
        if rc != 0 {
            fail("retype frame", rc);
        }
    }
    print(b"[EXT] objects ready ep=2 notif=3 tcbs=4,5,6 frames=7,8,9\n");

    // Map the three IPC buffer frames into this VSpace (all three
    // threads share the domain's VSpace).
    let rc = sys3(SYS_FRAME_MAP, FRAME_PARENT_SLOT, BUF_PARENT_VA, FRAME_MAP_WRITE);
    if rc != 0 {
        fail("map parent buffer", rc);
    }
    let rc = sys3(SYS_FRAME_MAP, FRAME_CLIENT_SLOT, BUF_CLIENT_VA, FRAME_MAP_WRITE);
    if rc != 0 {
        fail("map client buffer", rc);
    }
    let rc = sys3(SYS_FRAME_MAP, FRAME_SERVER_SLOT, BUF_SERVER_VA, FRAME_MAP_WRITE);
    if rc != 0 {
        fail("map server buffer", rc);
    }

    // Bind the parent's own IPC buffer (row 87 lineage): bind the
    // probe TCB to this thread first, then the buffer.
    let rc = sys2(SYS_TCB_BIND_CURRENT, TCB_PROBE_SLOT, 0);
    if rc != 0 {
        fail("bind current tcb", rc);
    }
    let rc = sys3(SYS_TCB_SET_IPC_BUFFER, TCB_PROBE_SLOT, FRAME_PARENT_SLOT, BUF_PARENT_VA);
    if rc != 0 {
        fail("bind parent ipc buffer", rc);
    }
    print(b"[EXT] parent ipc buffer bound\n");

    // Mint the badged notification copies (badge OR instruments).
    let rc = sys5(
        SYS_CNODE_MINT,
        NOTIF_SLOT,
        SELF_CNODE_SLOT,
        MINT_SIGNAL_SLOT,
        RIGHTS_WRITE,
        BADGE_A,
    );
    if rc != 0 {
        fail("mint signal copy", rc);
    }
    let rc = sys5(
        SYS_CNODE_MINT,
        NOTIF_SLOT,
        SELF_CNODE_SLOT,
        MINT_XFER_SLOT,
        RIGHTS_WRITE_GRANT,
        BADGE_B,
    );
    if rc != 0 {
        fail("mint xfer copy", rc);
    }
    let rc = sys5(
        SYS_CNODE_MINT,
        NOTIF_SLOT,
        SELF_CNODE_SLOT,
        MINT_VETO_SLOT,
        RIGHTS_WRITE_GRANT,
        BADGE_B,
    );
    if rc != 0 {
        fail("mint veto copy", rc);
    }

    // ── N2: unbadged signal refused before any state moves ─────────
    let rc = signal_cap(NOTIF_SLOT);
    if rc != SYS_ERR_NOTIFICATION_UNBADGED {
        print(b"[EXT] leg-n2 unbadged-signal: FAIL rc=");
        print_hex(rc);
        print(b"\n");
        park();
    }
    print(b"[EXT] leg-n2 unbadged-signal: ok (refused, badge=0)\n");

    // ── N1: NBSEND with no receiver queued ────────────────────────
    let rc = nbsend_ep(EP_SLOT, 0xD00D, 0, 0, 0);
    if rc != SYS_ERR_IPC_WOULD_BLOCK {
        print(b"[EXT] leg-n1 nbsend-absent: FAIL rc=");
        print_hex(rc);
        print(b"\n");
        park();
    }
    print(b"[EXT] leg-n1 nbsend-absent: ok (WOULD_BLOCK)\n");

    // ── N4: NBRECV with no sender queued ─────────────────────────
    let rc = nbrecv_ep(EP_SLOT, 0);
    if rc != SYS_ERR_IPC_WOULD_BLOCK {
        print(b"[EXT] leg-n4 nbrecv-empty: FAIL rc=");
        print_hex(rc);
        print(b"\n");
        park();
    }
    print(b"[EXT] leg-n4 nbrecv-empty: ok (WOULD_BLOCK)\n");

    // ── N5: deadline already lapsed — immediate typed error, never
    // queued; N5b is the no-residue proof (a leaked queue node would
    // make this NBSEND deliver to it) ─────────────────────────────
    wait_clock_alive();
    let rc = recv_ep(EP_SLOT, 0, 1);
    if rc != SYS_ERR_IPC_TIMEOUT {
        print(b"[EXT] leg-n5 recv-deadline-past: FAIL rc=");
        print_hex(rc);
        print(b"\n");
        park();
    }
    print(b"[EXT] leg-n5 recv-deadline-past: ok (IPC_TIMEOUT)\n");
    let rc = nbsend_ep(EP_SLOT, 0xD10D, 0, 0, 0);
    if rc != SYS_ERR_IPC_WOULD_BLOCK {
        print(b"[EXT] leg-n5b no-residue: FAIL rc=");
        print_hex(rc);
        print(b"\n");
        park();
    }
    print(b"[EXT] leg-n5b no-residue: ok (WOULD_BLOCK -- lapsed RECV left no queue node)\n");

    // ── N6: a real future deadline with no peer — arm, lapse, purge
    // to the same typed code; N6b proves the purged node is gone ────
    let rc = recv_ep(EP_SLOT, 0, deadline_after(LAPSE_BUDGET_US));
    if rc != SYS_ERR_IPC_TIMEOUT {
        print(b"[EXT] leg-n6 recv-deadline-expired: FAIL rc=");
        print_hex(rc);
        print(b"\n");
        park();
    }
    print(b"[EXT] leg-n6 recv-deadline-expired: ok (IPC_TIMEOUT after lapse)\n");
    let rc = nbsend_ep(EP_SLOT, 0xD20D, 0, 0, 0);
    if rc != SYS_ERR_IPC_WOULD_BLOCK {
        print(b"[EXT] leg-n6b purge-clean: FAIL rc=");
        print_hex(rc);
        print(b"\n");
        park();
    }
    print(b"[EXT] leg-n6b purge-clean: ok (WOULD_BLOCK -- purged node gone)\n");

    // ── Create + bind + start the two userland threads ─────────────
    let client_tid = sys2(SYS_TCB_CREATE, TCB_CLIENT_SLOT, 0);
    if client_tid == u64::MAX {
        fail("tcb create client", client_tid);
    }
    let rc = sys5(
        SYS_TCB_CONFIGURE,
        TCB_CLIENT_SLOT,
        client_main as *const () as u64,
        0,
        0,
        0,
    );
    if rc == u64::MAX {
        fail("tcb configure client", rc);
    }
    let rc = sys3(
        SYS_TCB_SET_IPC_BUFFER,
        TCB_CLIENT_SLOT,
        FRAME_CLIENT_SLOT,
        BUF_CLIENT_VA,
    );
    if rc != 0 {
        fail("bind client ipc buffer", rc);
    }

    let server_tid = sys2(SYS_TCB_CREATE, TCB_SERVER_SLOT, 0);
    if server_tid == u64::MAX {
        fail("tcb create server", server_tid);
    }
    let rc = sys5(
        SYS_TCB_CONFIGURE,
        TCB_SERVER_SLOT,
        server_main as *const () as u64,
        0,
        0,
        0,
    );
    if rc == u64::MAX {
        fail("tcb configure server", rc);
    }
    let rc = sys3(
        SYS_TCB_SET_IPC_BUFFER,
        TCB_SERVER_SLOT,
        FRAME_SERVER_SLOT,
        BUF_SERVER_VA,
    );
    if rc != 0 {
        fail("bind server ipc buffer", rc);
    }

    // @92: bind the notification to the server TCB NOW — the target is
    // created but not started (never IPC-blocked), the only window in
    // which the row-92 bind gate accepts the pairing.
    let rc = sys3(SYS_TCB_BIND_NOTIFICATION, TCB_SERVER_SLOT, NOTIF_SLOT, 0);
    if rc != 0 {
        fail("bind notification @92", rc);
    }
    print(b"[EXT] leg-bind tcb-bind-notification @92 ok\n");
    print(b"[EXT] threads ready client_tid=");
    print_hex(client_tid);
    print(b" server_tid=");
    print_hex(server_tid);
    print(b"\n");

    let rc = sys2(SYS_TCB_START, TCB_SERVER_SLOT, 0);
    if rc != 0 {
        fail("tcb start server", rc);
    }
    wait_state("server s1", s_state_get, S_RECV_POS1);
    let_it_park();
    let rc = sys2(SYS_TCB_START, TCB_CLIENT_SLOT, 0);
    if rc != 0 {
        fail("tcb start client", rc);
    }

    // ── POS-1 + POS-2 run; wait for both to land, then the s3 OR
    // wake (the server self-signals both carriers before its consult).
    wait_state("client c2 done", c_state_get, C_DONE);
    wait_state("server s3 wake", s_state_get, S_RECV_VETO);
    let_it_park();

    // ── N3: window-veto — the server is the head (only) receiver
    // with an absent declared window (slot_count=0); a cap-carrying
    // NBSEND is refused with the typed NO_RECV_SLOTS and never queued.
    buf_wr(BUF_PARENT_VA, BUF_SEND_CPTRS, MINT_VETO_SLOT);
    let rc = nbsend_ep(EP_SLOT, 0xBEEF, 0, 0, 1);
    if rc != SYS_ERR_IPC_NO_RECV_SLOTS {
        print(b"[EXT] leg-n3 nbsend-window-veto: FAIL rc=");
        print_hex(rc);
        print(b"\n");
        park();
    }
    print(b"[EXT] leg-n3 nbsend-window-veto: ok (NO_RECV_SLOTS)\n");

    // Release s4 with a plain 1-word SEND (no caps — the absent window
    // refuses only cap-carrying senders).
    let rc = send_ep(EP_SLOT, VETO_RELEASE_WORD, 0, deadline_after(PHASE_BUDGET_US));
    if rc != 0 {
        fail("veto release send", rc);
    }
    wait_state("server s5 parked", s_state_get, S_RECV_POST);
    let_it_park();

    // ── POST: full conversation AFTER every lapsed wait — proves the
    // waits left no queue node or wait residue that could steal or
    // drop this CALL (it lands on the parked server and replies).
    let rc = call_ep(
        EP_SLOT,
        POST_WORD0,
        0,
        0,
        0,
        deadline_after(PHASE_BUDGET_US),
    );
    if rc != POST_REPLY {
        print(b"[EXT] leg-post conversation-after-lapse: FAIL rc=");
        print_hex(rc);
        print(b"\n");
        park();
    }
    print(b"[EXT] leg-post conversation-after-lapse: ok (0x51525152)\n");

    // ── TEARDOWN ──────────────────────────────────────────────────
    wait_state("server s6 parked", s_state_get, S_RECV_PARK);
    let_it_park();

    // Delete the PARKED receiver, then prove the endpoint receive
    // queue drained: a leaked splice node would make this NBSEND
    // deliver (0) or lie; the typed WOULD_BLOCK means it is empty.
    let rc = sys2(SYS_TCB_DELETE, TCB_SERVER_SLOT, 0);
    if rc != 0 {
        fail("tcb delete server", rc);
    }
    let rc = nbsend_ep(EP_SLOT, 0xDEAD, 0, 0, 0);
    if rc != SYS_ERR_IPC_WOULD_BLOCK {
        print(b"[EXT] teardown queue-clean: FAIL rc=");
        print_hex(rc);
        print(b"\n");
        park();
    }
    print(b"[EXT] teardown queue-clean: ok (WOULD_BLOCK after delete)\n");

    let rc = sys2(SYS_TCB_DELETE, TCB_CLIENT_SLOT, 0);
    if rc != 0 {
        fail("tcb delete client", rc);
    }
    print(b"[EXT] teardown tcbs deleted\n");

    for slot in [FRAME_PARENT_SLOT, FRAME_CLIENT_SLOT, FRAME_SERVER_SLOT] {
        let rc = sys2(SYS_FRAME_UNMAP, slot, 0);
        if rc == u64::MAX {
            fail("frame unmap", rc);
        }
    }
    print(b"[EXT] teardown buffers unmapped\n");

    // The transfer may have MOVED the sender's copy into the window —
    // report each slot honestly instead of asserting a transfer mode.
    let mut revoked = 0u64;
    for slot in [
        MINT_SIGNAL_SLOT,
        MINT_XFER_SLOT,
        MINT_VETO_SLOT,
        w_slot_get(),
        EP_SLOT,
        NOTIF_SLOT,
        FRAME_PARENT_SLOT,
        FRAME_CLIENT_SLOT,
        FRAME_SERVER_SLOT,
        TCB_PROBE_SLOT,
        TCB_CLIENT_SLOT,
        TCB_SERVER_SLOT,
    ] {
        let rc = sys2(SYS_CNODE_REVOKE, slot, 0);
        if rc == u64::MAX {
            print(b"[EXT] teardown revoke: slot ");
            print_hex(slot);
            print(b" already empty (moved deposit or consumed object)\n");
        } else {
            revoked += 1;
        }
    }
    print(b"[EXT] teardown revoked ");
    print_hex(revoked);
    print(b" caps\n");

    // Give the reclaim thread a drain window before the exit census.
    for _ in 0..256 {
        sys2(SYS_YIELD, 0, 0);
    }
    print(b"[EXT] teardown done; exiting\n");

    // The A3 reaper prints the no-leak census at the exit reap:
    // `[A3] process exit: PASS pmm=N registries restored` (or an
    // honest FAIL with the drift) — committed verbatim as evidence.
    let _ = sys2(SYS_PROCESS_EXIT, 0, 0);
    print(b"[EXT] FAIL SYS_PROCESS_EXIT returned\n");
    park();
}
