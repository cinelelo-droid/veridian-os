//! `console.elf` — the Track U.3 console service domain (R-U-1).
//!
//! A `DRIVER_DOMAINS` service domain carrying the native-UART claim
//! (R-U-2): init mints the subdivided COM1 IoPort cap (0x3F8..0x3FF)
//! and the IRQ-4 singleton Interrupt cap into this domain's declared
//! `claim_span` territory, plus a second worker TCB at the declared
//! `reserved_slot`. The domain self-enables the port range on its
//! worker TCBs (SYS_IOPORT_ENABLE — the TSS bitmap is per-thread),
//! inits the 16550 (8N1 115200, FIFO on, IER data-ready), binds IRQ-4
//! to the service band's IRQ notification, registers `console`, and
//! serves the `shared::console_contract` wire — a D3-patterned
//! byte-stream (`WRITE` bytes / `READ` byte-or-none / `FLUSH`) over
//! the reply-bound door.
//!
//! Three threads:
//!   * main — corroborates the claims-free DDENV, spawns the workers,
//!     registers the service, then runs the in-domain evidence client
//!     (HELLO/WRITE/FLUSH/READ/CLOSE over door EP@97) and parks.
//!   * provider (TCB@98) — UART owner: init, IRQ bind, door service.
//!   * rx (aux TCB@34) — the IRQ leg: `wait` on IRQ_NOTIF@102 → drain
//!     RBR into the SPSC ring + echo the byte back on the wire →
//!     `irq_ack` re-arms the line.

#![no_std]
#![no_main]

use core::panic::PanicInfo;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::syscalls::{
    cnode_revoke, interrupt_bind, ioport_enable, irq_ack, print, signal, tcb_configure, tcb_create,
    tcb_start, wait, yield_now,
};
use libveridian::types::MessageRegisters;
use userland_rt::{
    call_deadline, corroborate_ddenv_zero, entry_rdi, halt, park, print_dec, print_hex, recv_out,
    reply_one,
};
use veridian_shared::console_contract as cc;
use veridian_shared::slot_layout::{
    DOMAIN_SERVICE_IRQ_NOTIF_SLOT, DOMAIN_SERVICE_PROVIDER_TCB_SLOT, DOMAIN_SERVICE_REGISTRY_SLOT,
    DOMAIN_SERVICE_REQ_NOTIF_SLOT, DOMAIN_SERVICE_SELF_ENDPOINT_SLOT,
};

#[panic_handler]
fn panic_handler(_info: &PanicInfo) -> ! {
    print("[CONSOLE] PANIC\n");
    halt()
}

userland_rt::domain_entry!();

// ── The native-UART claim (R-U-2) ───────────────────────────────────
//
// Child-CNode layout — the spec's declared claim territory is
// `claim_span` 32..34 (the claim IS the caps: no inventory record
// exists for the ISA UART, so init mints them directly), the aux RX
// TCB sits at `reserved_slot` 34 (declared non-claim), and the frozen
// DOMAIN_SERVICE band mints 96..102 as usual.
const CPTR_UART_IOPORT: u64 = 32;
const CPTR_UART_IRQ: u64 = 33;
const CPTR_RX_TCB: u64 = 34;

/// IRQ-4 badge delivered into IRQ_NOTIF@102 on each RX delivery.
const IRQ4_BADGE: u64 = 1;
/// Bit the provider sets on REQ_NOTIF@100 once the UART is armed —
/// main waits for it before registering the service (the published
/// name is never ahead of a serving door). IPC-FASE4: the word rides
/// the mint's badge; kept as the choreography vocabulary mirror.
#[allow(dead_code)]
const PROVIDER_READY: u64 = 1;

// ── 16550 UART (COM1 = 0x3F8) ───────────────────────────────────────

const UART_BASE: u16 = 0x3F8;
const UART_DATA: u16 = 0; // RBR (read) / THR (write) / DLL (DLAB)
const UART_IER: u16 = 1; // Interrupt Enable / DLM (DLAB)
const UART_FCR: u16 = 2; // FIFO Control (write)
const UART_LCR: u16 = 3; // Line Control
const UART_MCR: u16 = 4; // Modem Control
const UART_LSR: u16 = 5; // Line Status
const LSR_DR: u8 = 1 << 0; // Data Ready
const LSR_THRE: u8 = 1 << 5; // TX holding register empty
const LSR_TEMT: u8 = 1 << 6; // Transmitter empty
const LCR_DLAB: u8 = 1 << 7;

#[inline(always)]
fn outb(port: u16, value: u8) {
    unsafe {
        core::arch::asm!(
            "out dx, al",
            in("dx") port,
            in("al") value,
            options(nomem, nostack, preserves_flags)
        );
    }
}

#[inline(always)]
fn inb(port: u16) -> u8 {
    let value: u8;
    unsafe {
        core::arch::asm!(
            "in al, dx",
            in("dx") port,
            out("al") value,
            options(nomem, nostack, preserves_flags)
        );
    }
    value
}

/// 16550 init: 8N1 @ 115200 (divisor 1), FIFO on + cleared, OUT2 on
/// (the IRQ line is gated through MCR.OUT2 on a real 16550 — QEMU's
/// model honors it), IER = data-ready only (THR-empty stays off: TX
/// is polled, not interrupt-driven).
fn uart_init() {
    outb(UART_BASE + UART_IER, 0x00); // interrupts off while configuring
    outb(UART_BASE + UART_LCR, LCR_DLAB);
    outb(UART_BASE + UART_DATA, 0x01); // divisor low — 115200
    outb(UART_BASE + UART_IER, 0x00); // divisor high
    outb(UART_BASE + UART_LCR, 0x03); // 8N1, DLAB off
    outb(UART_BASE + UART_FCR, 0xC7); // FIFO on, RX+TX cleared, 14-byte trigger
    outb(UART_BASE + UART_MCR, 0x0B); // DTR + RTS + OUT2
    outb(UART_BASE + UART_IER, 0x01); // data-ready IRQ on
}

/// THRE-gated TX of one byte (bounded — a dead transmitter fails
/// visible instead of wedging the provider loop).
fn uart_write_byte(byte: u8) -> bool {
    let mut spins = 0u32;
    while inb(UART_BASE + UART_LSR) & LSR_THRE == 0 {
        spins += 1;
        if spins > TX_SPIN_BOUND {
            return false;
        }
    }
    outb(UART_BASE + UART_DATA, byte);
    true
}

/// ~50k LSR polls ≈ tens of ms of TX time at 115200 — a byte takes
/// ~87µs on the wire; the bound covers a full FIFO drain with margin.
const TX_SPIN_BOUND: u32 = 1 << 16;

/// L1 (1.2): the interactive echo policy lives in `line_edit::EchoState`
/// (host-tested): printable ASCII and one CRLF per line break echo;
/// control bytes (DEL/BS/^C/^U/^L/TAB), ESC key reports and 8-bit
/// bytes never echo -- the shell draws its own erase/cursor updates
/// (D2). `rx_echo` is only called for bytes the ring accepted (D3), so
/// the echo's ESC parser sees exactly the stream the shell's does.
static mut ECHO: line_edit::EchoState = line_edit::EchoState::new();

fn rx_echo(byte: u8) {
    let mut out = line_edit::Out::new();
    unsafe { (&mut *(&raw mut ECHO)).echo(byte, &mut out) };
    for &b in out.as_slice() {
        let _ = uart_write_byte(b); // echo -- the wire sees the byte come back
    }
}

/// Single-producer guard for the RX ring + `ECHO`. `uart_drain_rx` is
/// reachable from two threads (IRQ rx worker, provider READ-poll on an
/// empty ring); a preempt between `inb(DATA)` and `rx_push` let the other
/// thread push later bytes first (reorder), or both read the same `head`
/// (one byte overwritten), and `ECHO` is a non-atomic global. Only the
/// holder drains; a loser returns 0 -- the holder is already emptying the
/// FIFO, and a byte it misses stays in the FIFO for the next IRQ/poll.
static DRAIN_BUSY: AtomicBool = AtomicBool::new(false);

/// Drain the RX FIFO into the ring + echo each byte back on the wire.
/// Returns the drained count (0 when another thread is draining).
fn uart_drain_rx() -> u32 {
    let mut n = 0u32;
    loop {
        if DRAIN_BUSY
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            return n;
        }
        n += uart_drain_rx_exclusive();
        DRAIN_BUSY.store(false, Ordering::Release);
        // Lost-wakeup guard: a byte that landed after the holder's last
        // LSR check, while a loser (whose IRQ is already acked) bailed,
        // would otherwise sit in the FIFO until the next IRQ/poll -- the
        // trailing Enter of a burst is exactly such a byte. Re-check
        // after releasing and drain again if data is pending.
        if inb(UART_BASE + UART_LSR) & LSR_DR == 0 {
            return n;
        }
    }
}

fn uart_drain_rx_exclusive() -> u32 {
    let mut n = 0u32;
    while inb(UART_BASE + UART_LSR) & LSR_DR != 0 {
        let byte = inb(UART_BASE + UART_DATA);
        // D3: echo only what the ring accepts -- a byte the shell will
        // never receive must never show on the wire. The echo goes out
        // BEFORE the push so the shell's own redraw (written after it
        // reads the byte) is ordered behind the echo.
        if rx_has_room() {
            rx_echo(byte);
            rx_push(byte);
        }
        n += 1;
        // F-L1-RXTRACE-1: the per-byte diagnostic is a debug channel, not
        // session output. It is a SYS_PRINT (print_domain → always-wire,
        // F-E2E-SH-2), so every keystroke's line splices into whatever
        // the session is printing — measured in kernel/logs/lane01:
        // 68 such lines in a 7-command session, i.e. `p[CONSOLE] rx
        // byte=0x0000000000000010` in the middle of `veridian> ps`
        // output. (The 32,795-line storm in run1 was the F-L1-BUSY-1
        // refusal marker, a different path — not this one.) The terminal
        // echo above (`rx_echo`) is the wire's legitimate traffic and is
        // unaffected; `rx drained n=` remains the session marker. Opt in
        // with `--features console-rx-trace` when the bytes themselves are
        // the evidence (byte-level rx/echo legs).
        #[cfg(feature = "console-rx-trace")]
        {
            print("[CONSOLE] rx byte=0x");
            print_hex(byte as u64);
            print("\n");
        }
    }
    n
}

// ── RX ring (SPSC — rx thread produces, provider consumes) ─────────

// D3: sized for a paste burst (a 400-byte paste used to overrun 256 and
// drop mid-line); the shell drains it one READ at a time.
const RX_CAP: usize = 2048;
static mut RX_BUF: [u8; RX_CAP] = [0; RX_CAP];
static RX_HEAD: AtomicUsize = AtomicUsize::new(0);
static RX_TAIL: AtomicUsize = AtomicUsize::new(0);

fn rx_has_room() -> bool {
    (RX_HEAD.load(Ordering::Relaxed) + 1) % RX_CAP != RX_TAIL.load(Ordering::Acquire)
}

fn rx_push(byte: u8) {
    let head = RX_HEAD.load(Ordering::Relaxed);
    let next = (head + 1) % RX_CAP;
    if next == RX_TAIL.load(Ordering::Acquire) {
        // Ring full — drop is honest: the byte was served to the wire
        // echo; a READ client is simply behind. Bounded buffer by
        // contract (the UART itself FIFOs 16).
        return;
    }
    unsafe {
        RX_BUF[head] = byte;
    }
    RX_HEAD.store(next, Ordering::Release);
}

fn rx_pop() -> Option<u8> {
    let tail = RX_TAIL.load(Ordering::Relaxed);
    if tail == RX_HEAD.load(Ordering::Acquire) {
        return None;
    }
    let byte = unsafe { RX_BUF[tail] };
    RX_TAIL.store((tail + 1) % RX_CAP, Ordering::Release);
    Some(byte)
}

// ── Provider thread — the door ─────────────────────────────────────

extern "C" fn provider_server() -> ! {
    // The port range is per-TCB — each worker self-enables COM1 on its
    // own thread before touching the UART (the TSS bitmap reloads on
    // every context switch from the TCB's allowed_io_ranges).
    if ioport_enable(DOMAIN_SERVICE_PROVIDER_TCB_SLOT, CPTR_UART_IOPORT).is_err() {
        print("[CONSOLE] FAIL reason=ioport-enable-provider\n");
        park();
    }
    print("[CONSOLE] uart ioport enabled\n");
    uart_init();
    print("[CONSOLE] uart init 8n1 115200 fifo ier=dr\n");
    // IRQ-4 → the service band's IRQ notification (R-U-2's bind leg).
    if interrupt_bind(CPTR_UART_IRQ, DOMAIN_SERVICE_IRQ_NOTIF_SLOT, IRQ4_BADGE).is_err() {
        print("[CONSOLE] FAIL reason=irq4-bind\n");
        park();
    }
    print("[CONSOLE] irq4 bound notif=102\n");
    // Bind leaves the line masked at the IOAPIC; IRQ_ACK is the arming
    // edge — after it, a non-empty RX FIFO raises IRQ-4, and each
    // mask-on-arrival re-arm is the rx worker's post-drain ack.
    if irq_ack(CPTR_UART_IRQ).is_err() {
        print("[CONSOLE] FAIL reason=irq4-arm\n");
        park();
    }
    print("[CONSOLE] irq4 armed\n");
    // F-L1-BUSY-1 image-version marker: no runner chain scans it; it
    // makes the refusal-gate build visible at boot (a stale image is a
    // one-line diagnosis, not an inference).
    print("[CONSOLE] refusal-gate F-L1-BUSY-1\n");
    let _ = signal(DOMAIN_SERVICE_REQ_NOTIF_SLOT);

    let door = DOMAIN_SERVICE_SELF_ENDPOINT_SLOT;
    let mut out = [0u64; 16];
    let mut w0 = recv_out(door, &mut out, 0);
    // The epoch: single-requester, bound by HELLO (the D3 discipline).
    let mut session_open = false;
    let mut session_tid: u64 = 0;
    loop {
        let mut w = [0u64; 8];
        w.copy_from_slice(&out[4..12]);
        w[0] = w0;
        let reply = dispatch(out[0], &w, &mut out, &mut session_open, &mut session_tid);
        // F-L1-BUSY-1: a served request ends THAT sender's refusal
        // streak (the summary line, if any, prints before its next
        // reply; foreign service never restarts it).
        if cc::console_reply_split(reply).0 != cc::CONSOLE_OP_ERR {
            err_streak_served(out[0]);
        }
        w0 = reply_one(door, reply, &mut out);
    }
}

/// One door WRITE call carrying `bytes` (<=48 payload bytes on the
/// v1 register form). Returns whether the op ACKed. Milestone and
/// banner writes both ride this so post-claim liveness is wire-visible.
fn door_write(door: u64, out: &mut libveridian::types::RecvOutput, bytes: &[u8]) -> bool {
    let mut msg = MessageRegisters::new();
    msg.words[0] = cc::CONSOLE_OP_WRITE;
    msg.words[1] = bytes.len() as u64;
    let mut payload = [0u64; 6];
    unsafe {
        core::ptr::copy_nonoverlapping(
            bytes.as_ptr(),
            payload.as_mut_ptr().cast::<u8>(),
            bytes.len(),
        );
    }
    msg.words[2..8].copy_from_slice(&payload);
    msg.info.length = 8;
    call_deadline(door, &msg, out) == cc::console_reply(cc::CONSOLE_OP_ACK, bytes.len() as u32)
}

/// F-L1-BUSY-1 (lane01 / native-shell): the refusal diagnostic is a
/// *transition* marker, not a per-request echo. A requester that spins
/// on the single-requester epoch — the shell's HELLO against the
/// console's own boot evidence client while that client's READ leg
/// polls to its bound — is ONE condition, not N: the unthrottled print
/// put 32,767 `[CONSOLE] ERR op=0x60 reason=busy` lines (1.6 MB of a
/// 1.7 MB TCG boot log) on COM1 before the first prompt, so the
/// interactive surface waited behind its own diagnostics. Discipline
/// (the shell's `err_streak` shape): one marker per (sender, op)
/// refusal streak, a single `suppressed=` summary when the streak
/// breaks, and the streak for a sender ends when THAT sender is
/// served — a foreign requester's traffic never restarts it, so
/// distinct legs still print while one condition prints once.
/// `run-blk-conf-tcg`'s exactly-two `reason=busy` gate (foreign-tid
/// HELLO + CLOSE, different ops) is untouched.
static mut ERR_STREAK_TID: u64 = u64::MAX;
static mut ERR_STREAK_OP: u64 = u64::MAX;
static mut ERR_SUPPRESSED: u64 = 0;
/// Suppressed count carried to the next request — the summary never
/// prints inside a reply's path (that would delay the very reply the
/// requester is waiting on); the next dispatch entry flushes it.
static mut ERR_PENDING_SUMMARY: u64 = 0;
/// The sender of the request being dispatched (single provider thread).
static mut ERR_CUR_TID: u64 = u64::MAX;

/// Reset the refusal streak *for `tid`* after it was served. Scoped per
/// sender on purpose: while the boot evidence client's READ leg polls
/// (its NONE replies are served, and silent), the shell's busy HELLO
/// must not restart its streak on every foreign service — that reset
/// is exactly what kept the per-request print alive (32,731
/// consecutive markers). Cannot print: the caller is mid-dispatch.
fn err_streak_served(tid: u64) {
    // SAFETY: single-threaded provider server; the rx worker never
    // touches this state.
    unsafe {
        if ERR_STREAK_TID == tid {
            if ERR_SUPPRESSED > 0 {
                ERR_PENDING_SUMMARY = ERR_PENDING_SUMMARY.saturating_add(ERR_SUPPRESSED);
            }
            ERR_STREAK_TID = u64::MAX;
            ERR_STREAK_OP = u64::MAX;
            ERR_SUPPRESSED = 0;
        }
    }
}

fn err_marker(op: u64, reason: &str) {
    // SAFETY: see `err_streak_served` — provider-thread-only state.
    let tid = unsafe { ERR_CUR_TID };
    // SAFETY: as above.
    if unsafe { ERR_STREAK_TID == tid && ERR_STREAK_OP == op } {
        // SAFETY: as above.
        unsafe { ERR_SUPPRESSED = ERR_SUPPRESSED.saturating_add(1) };
        return;
    }
    // The streak broke: this marker (the deferred suppression count is
    // flushed at the next dispatch entry — the only place it prints).
    // SAFETY: as above.
    unsafe {
        ERR_STREAK_TID = tid;
        ERR_STREAK_OP = op;
    }
    print("[CONSOLE] ERR op=");
    print_hex(op);
    print(" reason=");
    print(reason);
    print("\n");
}

fn dispatch(
    sender_tid: u64,
    w: &[u64; 8],
    out: &mut [u64; 16],
    session_open: &mut bool,
    session_tid: &mut u64,
) -> u64 {
    // F-L1-BUSY-1: the refusal-streak key is (sender, op) — record the
    // sender of the request being dispatched before any marker can fire.
    // SAFETY: single-threaded provider server (see `err_streak_served`).
    unsafe { ERR_CUR_TID = sender_tid };
    // F-L1-BUSY-1: flush the deferred suppression summary here — on the
    // next request, never inside the previous reply's path. A streak
    // that ends with the requester's first successful call (the boot
    // case: one busy HELLO, then the ACK) would otherwise carry its
    // count to a refusal that never comes and lose it silently.
    // SAFETY: single-threaded provider server (see `err_streak_served`).
    let suppressed = unsafe { ERR_PENDING_SUMMARY };
    if suppressed > 0 {
        // SAFETY: as above.
        unsafe { ERR_PENDING_SUMMARY = 0 };
        print("[CONSOLE] ERR streak suppressed=");
        print_dec(suppressed);
        print("\n");
    }
    // m-U-1: a message may deposit ≤3 caps — the wire reserve carries
    // no authority on v1 and the domain CNode is bounded, so every
    // arm's deposits are freed BEFORE dispatch (was HELLO-arm only —
    // each non-HELLO deposit leaked a slot forever).
    if out[12] > 0 {
        let _ = cnode_revoke(out[13]);
        for i in 1..out[12].min(3) {
            let _ = cnode_revoke(out[13 + i as usize]);
        }
    }
    match w[0] {
        cc::CONSOLE_OP_HELLO => {
            // w[1] = ver_min | ver_max<<32 — stray bits are shape
            // errors; an empty window is NOT a shape error, it is a
            // version range that can never intersect — the truthful
            // class is unsupported-version (m-U-4).
            let ver_min = w[1] as u16;
            let ver_max = (w[1] >> 32) as u16;
            if w[1] & 0xffff_0000_ffff_0000 != 0 {
                err_marker(w[0], "malformed");
                return cc::console_reply(cc::CONSOLE_OP_ERR, cc::CONSOLE_ERR_MALFORMED);
            }
            if ver_min > ver_max {
                err_marker(w[0], "unsupported-version");
                return cc::console_reply(cc::CONSOLE_OP_ERR, cc::CONSOLE_ERR_UNSUPPORTED_VERSION);
            }
            if *session_open && sender_tid != *session_tid {
                err_marker(w[0], "busy");
                return cc::console_reply(cc::CONSOLE_OP_ERR, cc::CONSOLE_ERR_BUSY);
            }
            let Some(ver) = cc::console_negotiate_version(ver_min, ver_max) else {
                err_marker(w[0], "unsupported-version");
                return cc::console_reply(cc::CONSOLE_OP_ERR, cc::CONSOLE_ERR_UNSUPPORTED_VERSION);
            };
            let _ = cc::console_negotiate_features(w[2] as u32);
            *session_open = true;
            *session_tid = sender_tid;
            cc::console_reply(cc::CONSOLE_OP_ACK, ver as u32)
        }
        // CLOSE is a session-boundary op like HELLO (A-31-BLK): on a
        // dead epoch it still ACKs — the requested post-state already
        // holds; on an open one it is owner-only, so it sits ahead of
        // the no-hello gate but inside the busy gate.
        cc::CONSOLE_OP_CLOSE if !*session_open || sender_tid == *session_tid => {
            *session_open = false;
            cc::console_reply(cc::CONSOLE_OP_ACK, 0)
        }
        _ if !*session_open => {
            err_marker(w[0], "no-hello");
            cc::console_reply(cc::CONSOLE_OP_ERR, cc::CONSOLE_ERR_NO_HELLO)
        }
        _ if sender_tid != *session_tid => {
            err_marker(w[0], "busy");
            cc::console_reply(cc::CONSOLE_OP_ERR, cc::CONSOLE_ERR_BUSY)
        }
        cc::CONSOLE_OP_WRITE => {
            let len = w[1];
            if len == 0 || len > cc::CONSOLE_CHUNK_BYTES as u64 {
                err_marker(w[0], "malformed");
                return cc::console_reply(cc::CONSOLE_OP_ERR, cc::CONSOLE_ERR_MALFORMED);
            }
            let mut written = 0u32;
            let bytes = unsafe { core::slice::from_raw_parts(w[2..].as_ptr().cast::<u8>(), 48) };
            for &byte in bytes.iter().take(len as usize) {
                if !uart_write_byte(byte) {
                    err_marker(w[0], "fault");
                    return cc::console_reply(cc::CONSOLE_OP_ERR, cc::CONSOLE_ERR_FAULT);
                }
                written += 1;
            }
            cc::console_reply(cc::CONSOLE_OP_ACK, written)
        }
        cc::CONSOLE_OP_READ => match rx_pop() {
            Some(byte) => cc::console_reply(cc::CONSOLE_OP_BYTE, byte as u32),
            // corr-e2e-vfs (F-E2E-VFS-1): an rx byte whose IRQ
            // arrival is masked/retired before the rx worker's
            // drain sits in the UART FIFO forever — `rx_pop` alone
            // reports NONE and the polling client holds the console
            // epoch for its full bound (shell HELLOs busy meanwhile
            // — a boot wedge). Drain the hardware FIFO
            // opportunistically on an empty ring so the byte is
            // observed on the next poll instead of never.
            None => match uart_drain_rx() {
                0 => cc::console_reply(cc::CONSOLE_OP_NONE, 0),
                _ => match rx_pop() {
                    Some(byte) => {
                        cc::console_reply(cc::CONSOLE_OP_BYTE, byte as u32)
                    }
                    None => cc::console_reply(cc::CONSOLE_OP_NONE, 0),
                },
            },

        },
        cc::CONSOLE_OP_FLUSH => {
            let mut spins = 0u32;
            while inb(UART_BASE + UART_LSR) & LSR_TEMT == 0 {
                spins += 1;
                if spins > TX_SPIN_BOUND {
                    err_marker(w[0], "fault");
                    return cc::console_reply(cc::CONSOLE_OP_ERR, cc::CONSOLE_ERR_FAULT);
                }
            }
            cc::console_reply(cc::CONSOLE_OP_ACK, 0)
        }
        _ => {
            err_marker(w[0], "unknown-op");
            cc::console_reply(cc::CONSOLE_OP_ERR, cc::CONSOLE_ERR_UNKNOWN_OP)
        }
    }
}

// ── RX thread — the IRQ leg ─────────────────────────────────────────

// Quiet-shell: per-keystroke irq4/drain traces splice into what a human
// types. The first occurrence keeps the plain marker (smoke/lane scripts
// grep it); later ones print only at powers of two with a running count.
static IRQ4_COUNT: AtomicUsize = AtomicUsize::new(0);
static DRAIN_COUNT: AtomicUsize = AtomicUsize::new(0);

/// Returns (print_now, count_so_far).
fn trace_gate(c: &AtomicUsize) -> (bool, usize) {
    let n = c.fetch_add(1, Ordering::Relaxed) + 1;
    (n.is_power_of_two(), n)
}

fn trace_drain(drained: u32) {
    let (go, n) = trace_gate(&DRAIN_COUNT);
    if go {
        print("[CONSOLE] rx drained n=");
        print_dec(drained as u64);
        if n > 1 {
            print(" count=");
            print_dec(n as u64);
        }
        print("\n");
    }
}

extern "C" fn rx_thread() -> ! {
    if ioport_enable(CPTR_RX_TCB, CPTR_UART_IOPORT).is_err() {
        print("[CONSOLE] FAIL reason=ioport-enable-rx\n");
        park();
    }
    loop {
        let bits = wait(DOMAIN_SERVICE_IRQ_NOTIF_SLOT);
        if bits == u64::MAX {
            print("[CONSOLE] FAIL reason=rx-wait\n");
            park();
        }
        let (go, n) = trace_gate(&IRQ4_COUNT);
        if go {
            print("[CONSOLE] irq4 fired");
            if n > 1 {
                print(" count=");
                print_dec(n as u64);
            }
            print("\n");
        }
        let drained = uart_drain_rx();
        if drained > 0 {
            trace_drain(drained);
        }
        if irq_ack(CPTR_UART_IRQ).is_err() {
            print("[CONSOLE] FAIL reason=irq4-ack\n");
            park();
        }
        // m-U-2: IRQ-4 is edge-triggered — a byte that landed between
        // the last drain byte and the ACK can have its edge swallowed
        // by the masked-line transition (latched-then-consumed),
        // leaving data in the FIFO with no pending IRQ. Drain once
        // more post-ACK so the window is pinned closed; an empty
        // second drain is the common case and costs one FIFO check.
        let late = uart_drain_rx();
        if late > 0 {
            trace_drain(late);
        }
    }
}

// ── Domain entry — bring-up + the in-domain evidence client ────────

/// Bounded READ poll window for the scripted-byte leg — the byte's
/// IRQ leg needs a few scheduler rounds to land in the ring.
/// e2e-platform: the poll HOLDS the door epoch while it runs, so its
/// cost is paid by the shell's HELLO -- under TCG one door
/// call_deadline is tens of us and the old 4M bound meant minutes of
/// epoch-busy before the first `veridian> ` could ever print. 32K
/// calls still span orders of magnitude more scheduler rounds than a
/// scripted byte needs, and free the epoch in seconds when no byte
/// arrives -- the boot->prompt handover, not just the scripted leg.
const READ_POLL_BOUND: u32 = 1 << 15;

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    let entry_rdi = entry_rdi();
    if entry_rdi != DDENV_MAP_VADDR {
        print("[CONSOLE] CONSOLE_RDI_MISMATCH rdi=");
        print_hex(entry_rdi);
        print("\n");
        print("[CONSOLE] FAIL reason=rdi-door\n");
        park();
    }
    print("[CONSOLE] CONSOLE_RDI_MATCH rdi=");
    print_hex(entry_rdi);
    print("\n");
    if !corroborate_ddenv_zero(entry_rdi) {
        print("[CONSOLE] FAIL reason=ddenv-not-claims-free\n");
        park();
    }
    print("[CONSOLE] CONSOLE_DDENV_CORROBORATED devices=0\n");

    // Worker threads — provider owns the UART + door; rx owns the IRQ
    // drain. Both inherit this domain's VSpace/CSpace (auto stacks).
    if tcb_create(DOMAIN_SERVICE_PROVIDER_TCB_SLOT, 0) == u64::MAX
        || tcb_configure(
            DOMAIN_SERVICE_PROVIDER_TCB_SLOT,
            provider_server as *const () as u64,
            0,
            0,
            0,
        ) == u64::MAX
        || tcb_start(DOMAIN_SERVICE_PROVIDER_TCB_SLOT) != 0
    {
        print("[CONSOLE] FAIL reason=provider-thread\n");
        park();
    }
    print("[CONSOLE] provider thread started\n");
    if tcb_create(CPTR_RX_TCB, 0) == u64::MAX
        || tcb_configure(CPTR_RX_TCB, rx_thread as *const () as u64, 0, 0, 0) == u64::MAX
        || tcb_start(CPTR_RX_TCB) != 0
    {
        print("[CONSOLE] FAIL reason=rx-thread\n");
        park();
    }
    print("[CONSOLE] rx thread started\n");

    // The registered name publishes only behind a serving door — wait
    // the provider's armed-signal first.
    let _ = wait(DOMAIN_SERVICE_REQ_NOTIF_SLOT);
    print("[CONSOLE] provider ready\n");
    if !userland_rt::register_service(
        DOMAIN_SERVICE_REGISTRY_SLOT,
        "console",
        DOMAIN_SERVICE_SELF_ENDPOINT_SLOT,
        64,
    ) {
        print("[CONSOLE] FAIL reason=console-register\n");
        park();
    }
    print("[CONSOLE] console registered\n");

    // ── In-domain evidence client over the reply-bound door ─────────
    let door = DOMAIN_SERVICE_SELF_ENDPOINT_SLOT;
    let mut out = libveridian::types::RecvOutput::new();

    // HELLO: ver window 1..1, no features.
    let mut msg = MessageRegisters::new();
    msg.words[0] = cc::CONSOLE_OP_HELLO;
    msg.words[1] = (cc::CONSOLE_VERSION_MIN as u64) | ((cc::CONSOLE_VERSION_MAX as u64) << 32);
    msg.info.length = 3;
    if call_deadline(door, &msg, &mut out)
        != cc::console_reply(cc::CONSOLE_OP_ACK, cc::CONSOLE_VERSION as u32)
    {
        print("[CONSOLE] FAIL reason=hello\n");
        park();
    }
    print("[CONSOLE] hello ack ver=1\n");

    // e2e-platform: post-claim the held ring mutes `print!`, so the
    // client's liveness milestones ride the door WRITE op itself --
    // U3H after HELLO, U3P after FLUSH, U3C after CLOSE. A stalled
    // sequence shows exactly which call wedged instead of a silent
    // hang (the epoch stays owned while the client is alive).
    if !door_write(door, &mut out, b"U3H") {
        print("[CONSOLE] FAIL reason=write\n");
        park();
    }

    // WRITE: the wire banner — the bytes land on COM1 verbatim.
    let banner = b"U3WIRE\r\n";
    if !door_write(door, &mut out, banner) {
        print("[CONSOLE] FAIL reason=write\n");
        park();
    }
    print("[CONSOLE] write ack bytes=");
    print_dec(banner.len() as u64);
    print("\n");

    // FLUSH: wait the transmitter empty.
    let mut msg = MessageRegisters::new();
    msg.words[0] = cc::CONSOLE_OP_FLUSH;
    msg.info.length = 2;
    if call_deadline(door, &msg, &mut out) != cc::console_reply(cc::CONSOLE_OP_ACK, 0) {
        print("[CONSOLE] FAIL reason=flush\n");
        park();
    }
    print("[CONSOLE] flush ack\n");
    let _ = door_write(door, &mut out, b"U3P");

    // READ: byte-or-none — the scripted serial byte arrives over the
    // IRQ leg during this poll window.
    let mut read_byte: Option<u8> = None;
    let mut msg = MessageRegisters::new();
    msg.words[0] = cc::CONSOLE_OP_READ;
    msg.info.length = 2;
    for _ in 0..READ_POLL_BOUND {
        let reply = call_deadline(door, &msg, &mut out);
        let (class, payload) = cc::console_reply_split(reply);
        if class == cc::CONSOLE_OP_BYTE {
            read_byte = Some(payload as u8);
            break;
        }
        yield_now();
    }
    match read_byte {
        Some(byte) => {
            print("[CONSOLE] read byte=0x");
            print_hex(byte as u64);
            print("\n");
        }
        None => {
            print("[CONSOLE] read none\n");
        }
    }

    // CLOSE: release the epoch for future clients. U3C marks the
    // close-imminent point (a WRITE after CLOSE would hit no-hello).
    let _ = door_write(door, &mut out, b"U3C");
    let mut msg = MessageRegisters::new();
    msg.words[0] = cc::CONSOLE_OP_CLOSE;
    msg.info.length = 2;
    if call_deadline(door, &msg, &mut out) != cc::console_reply(cc::CONSOLE_OP_ACK, 0) {
        print("[CONSOLE] FAIL reason=close\n");
        park();
    }
    print("[CONSOLE] close ack\n");
    print("[CONSOLE] serving door=97\n");
    park();
}
