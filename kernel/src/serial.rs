//! # UART 16550 Serial Port Driver
//!
//! Minimal driver for the 16550-compatible UART (COM1 at I/O port 0x3F8).
//! This is the primary early-boot diagnostic output channel.
//! QEMU maps this to the host terminal via `-serial stdio`.
//!
//! ## Safety
//! Port I/O operations are inherently unsafe as they directly interact
//! with hardware. All unsafe operations are encapsulated in safe abstractions.

use core::fmt;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use spin::Mutex;

/// Base I/O port for COM1.
const COM1_PORT: u16 = 0x3F8;

/// First port of COM1's 16550 register span — [`COM1_PORT`].
pub const COM1_PORT_FIRST: u16 = COM1_PORT;
/// Last port of COM1's 16550 register span (8 registers, 0x3F8..=0x3FF).
pub const COM1_PORT_LAST: u16 = 0x3FF;

// UART register offsets from base port
const DATA_REG: u16 = 0; // Data register (read/write)
const INT_ENABLE_REG: u16 = 1; // Interrupt Enable Register
const FIFO_CTRL_REG: u16 = 2; // FIFO Control Register
const LINE_CTRL_REG: u16 = 3; // Line Control Register
const MODEM_CTRL_REG: u16 = 4; // Modem Control Register
const LINE_STATUS_REG: u16 = 5; // Line Status Register

/// Bit 5 of Line Status Register: Transmitter Holding Register Empty
const LSR_THRE: u8 = 1 << 5;

/// Global serial writer protected by a spinlock.
pub static SERIAL: Mutex<SerialPort> = Mutex::new(SerialPort::new(COM1_PORT));

/// A 16550-compatible UART serial port.
pub struct SerialPort {
    base: u16,
}

impl SerialPort {
    /// Create a new serial port instance (does not initialize hardware).
    pub const fn new(base: u16) -> Self {
        Self { base }
    }

    /// Initialize the UART hardware.
    ///
    /// Configures: 115200 baud, 8N1 (8 data bits, no parity, 1 stop bit),
    /// FIFO enabled with 14-byte threshold.
    pub fn init(&self) {
        // SAFETY: callee contract -- `port` names an implemented I/O port.
        unsafe {
            // Disable all interrupts
            outb(self.base + INT_ENABLE_REG, 0x00);

            // Enable DLAB (Divisor Latch Access Bit) to set baud rate
            outb(self.base + LINE_CTRL_REG, 0x80);

            // Set divisor to 1 (115200 baud) — low byte
            outb(self.base + DATA_REG, 0x01);
            // High byte of divisor
            outb(self.base + INT_ENABLE_REG, 0x00);

            // Disable DLAB, set 8 bits, no parity, 1 stop bit (8N1)
            outb(self.base + LINE_CTRL_REG, 0x03);

            // Enable FIFO, clear buffers, 14-byte threshold
            outb(self.base + FIFO_CTRL_REG, 0xC7);

            // Enable IRQs, set RTS/DSR
            outb(self.base + MODEM_CTRL_REG, 0x0B);

            // Set to loopback mode for self-test
            outb(self.base + MODEM_CTRL_REG, 0x1E);

            // Send test byte
            outb(self.base + DATA_REG, 0xAE);

            // Verify loopback received correctly
            if inb(self.base + DATA_REG) != 0xAE {
                // Serial port failed self-test — continue anyway for QEMU
                // (some emulators don't implement loopback perfectly)
            }

            // Exit loopback mode, enable normal operation with IRQs
            outb(self.base + MODEM_CTRL_REG, 0x0F);
        }
    }

    /// Wait until the transmitter holding register is empty, then send a byte.
    pub fn write_byte(&self, byte: u8) {
        // SAFETY: callee contract -- `port` names an implemented I/O port.
        unsafe {
            // Busy-wait for transmitter to be ready
            while (inb(self.base + LINE_STATUS_REG) & LSR_THRE) == 0 {
                core::hint::spin_loop();
            }
            outb(self.base + DATA_REG, byte);
        }
    }

    /// Write a string to the serial port.
    pub fn write_string(&self, s: &str) {
        for byte in s.bytes() {
            // Convert \n to \r\n for terminal compatibility
            if byte == b'\n' {
                self.write_byte(b'\r');
            }
            self.write_byte(byte);
        }
    }
}

impl fmt::Write for SerialPort {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        // n-U-2 (R0_14 U-4): while COM1 is claim-owned by a non-kernel
        // thread the locked print path diverts to the held ring —
        // claim-owned once bound is not TX-exclusive, so kernel debug
        // prints must not interleave on the owner's wire. The
        // unclaimed arm is the byte-identical path of record (the TCG
        // evidence channel): straight to TX via `write_string`.
        // corr-e2e-vfs (F-E2E-VFS-2): `uart-claim-mirror` keeps the
        // claim transition markers (`[uart] claimed|released`) but
        // never diverts the locked path — a permanent COM1 holder
        // (the console domain) would otherwise strand every
        // post-claim SYS_PRINT marker in the held ring forever and
        // blind scripted TCG evidence (no release ever fires). The
        // feature is build-opted by the scripted runner only; the
        // default build keeps the n-U-2 diversion verbatim.
        if UART_CLAIMED.load(Ordering::Acquire)
            && !cfg!(feature = "uart-claim-mirror")
        {
            UART_HELD.lock().push_str(s);
        } else {
            self.write_string(s);
        }
        Ok(())
    }
}

/// Lock-free emergency write to COM1 — bypasses the `SERIAL` mutex so it
/// can report from inside exception handlers even when a preempted
/// `serial_print!` still holds the lock (the normal path would deadlock
/// and leave the machine hung with no diagnostics). Safe to call from
/// `forbid(unsafe_code)` modules; bytes interleave with in-flight prints.
pub fn emergency_write_str(s: &str) {
    SerialPort::new(COM1_PORT).write_string(s);
}

/// Emergency-write a u64 as 16 hex digits (no fmt machinery, no lock).
pub fn emergency_write_hex(v: u64) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut buf = [0u8; 16];
    for i in 0..16 {
        buf[i] = HEX[((v >> ((15 - i) * 4)) & 0xF) as usize];
    }
    if let Ok(s) = core::str::from_utf8(&buf) {
        emergency_write_str(s);
    }
}

/// Emergency-write a u64 in decimal (no fmt machinery, no lock).
pub fn emergency_write_dec(v: u64) {
    let mut buf = [0u8; 20];
    let mut i = buf.len();
    let mut v = v;
    if v == 0 {
        emergency_write_str("0");
        return;
    }
    while v > 0 {
        i -= 1;
        buf[i] = b'0' + (v % 10) as u8;
        v /= 10;
    }
    if let Ok(s) = core::str::from_utf8(&buf[i..]) {
        emergency_write_str(s);
    }
}

/// Emergency-write raw bytes — the held-ring dump payload path. Same
/// lock-free always-wire discipline, same `\n` → `\r\n` mapping; never
/// gated by the claim flag.
pub fn emergency_write_bytes(bytes: &[u8]) {
    let port = SerialPort::new(COM1_PORT);
    for &byte in bytes {
        if byte == b'\n' {
            port.write_byte(b'\r');
        }
        port.write_byte(byte);
    }
}

// ─── n-U-2 (R0_14 U-4): claimed-UART print gate ─────────────────────────
//
// Claim-owned once bound is not TX-exclusive: when a non-kernel thread's
// `allowed_io_ranges` intersects COM1's register span the UART belongs to
// that owner, and kernel debug prints must not interleave on its wire —
// the interleave WAS the TCG evidence channel's hazard (a driver reading
// the port would see kernel text mid-protocol). While claimed the locked
// `serial_print(ln)!` path diverts into a bounded held ring below; the
// flag and the markers ride the lock-free emergency path so a marker is
// never gated by the gate it announces.
//
// Invariant: `UART_CLAIMED` is true iff at least one live thread holds a
// COM1-intersecting range in `tcb.allowed_io_ranges` — INTERSECTION is
// the honest bound (a-wave4-corr/m-WAVE4-2): a sub-span grant like the
// data register 0x3F8 alone is already driving-capable, and a union of
// adjacent grants covering the span still claims per-entry. Every site
// that can install or drop such a range re-polls:
//   - `SYS_IOPORT_ENABLE` — the only verb binding a range to a thread
//     (a minted-but-never-enabled IoPort cap grants nothing);
//   - `recompute_ioport_ranges` — the post-revoke sweep, which also
//     derives ranges for roots still holding an IoPort cap (a granter);
//   - `Tcb::set_cspace` root swaps on live threads (grant tables are
//     per-root — a swap drops the old root's ranges);
//   - thread-slot erasure in `delete_thread_impl`.
// Exactly one wire marker per transition — never a silent mute:
//   claim:   `[uart] claimed by <tid>`
//   release: `[uart] released, <k> bytes held in ring`
// The read path is panic-dump: `dump_held_ring` emits the retained tail
// on the wire at panic.

/// The claim flag — set iff a live non-kernel thread's grant table
/// intersects COM1's span. Cleared the moment no live thread does.
static UART_CLAIMED: AtomicBool = AtomicBool::new(false);

/// Byte bound of the held-output ring.
pub const UART_HELD_RING_BYTES: usize = 8192;

/// Monotonic count of bytes ever gated into the ring (the held seq —
/// readable lock-free for the release marker's `<k>`).
static UART_HELD_SEQ: AtomicU64 = AtomicU64::new(0);

/// The held ring — overwrite-oldest once full.
struct HeldRing {
    buf: [u8; UART_HELD_RING_BYTES],
    /// Write cursor; the oldest retained byte is `next - len` mod cap.
    next: usize,
    /// Retained byte count (saturates at [`UART_HELD_RING_BYTES`]).
    len: usize,
}

/// Gated print bytes while COM1 is claim-owned. Taken only inside the
/// `SERIAL` hold (print path) or alone (`dump_held_ring` `try_lock`) —
/// lock order is always SERIAL → UART_HELD, never the reverse.
static UART_HELD: Mutex<HeldRing> = Mutex::new(HeldRing::new());

impl HeldRing {
    const fn new() -> Self {
        Self {
            buf: [0; UART_HELD_RING_BYTES],
            next: 0,
            len: 0,
        }
    }

    /// Overwrite-oldest append: once the ring is full each new byte
    /// displaces the oldest retained byte.
    fn push_str(&mut self, s: &str) {
        for &byte in s.as_bytes() {
            self.buf[self.next] = byte;
            self.next = (self.next + 1) % UART_HELD_RING_BYTES;
            if self.len < UART_HELD_RING_BYTES {
                self.len += 1;
            }
            UART_HELD_SEQ.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Emit the retained tail oldest → newest. Once wrapped the tail is
    /// the two slices `[next..CAP)` then `[0..next)`; before the first
    /// wrap it is `[0..len)`.
    fn emit_oldest_first(&self, mut emit: impl FnMut(&[u8])) {
        if self.len < UART_HELD_RING_BYTES {
            emit(&self.buf[..self.len]);
        } else {
            emit(&self.buf[self.next..]);
            emit(&self.buf[..self.next]);
        }
    }
}

/// Whether an IoPort grant range `[start, end]` INTERSECTS COM1's
/// register span `[0x3F8, 0x3FF]` — the claim bound (a-wave4-corr /
/// m-WAVE4-2). Intersection, not single-range superset: a sub-span
/// grant (the data register 0x3F8 alone) is already driving-capable,
/// and grants split adjacent across a thread's range slots still
/// union-cover the span — both shapes left a live owner unclaimed
/// under the old superset-only check.
pub const fn ioport_range_intersects_com1(start: u16, end: u16) -> bool {
    start <= COM1_PORT_LAST && end >= COM1_PORT_FIRST
}

/// Re-evaluate the claim invariant after a grant-table mutation site:
/// claim on the first observed COM1-holding thread, release when no
/// live thread holds one. Exactly one marker per transition — the CAS
/// picks a single emitter under racing pollers, and markers ride the
/// ungated emergency path so the announce is never itself gated.
///
/// Callers must hold no `THREADS` slot lock: the poll takes each slot's
/// lock in turn.
pub fn uart_claim_poll() {
    let mut holder = None;
    for idx in 0..crate::sched::scheduler::MAX_THREADS {
        // n-WAVE4-1: carry the thread's real tid out of the probe —
        // the slot index is not a tid once THREADS slots recycle.
        let holding = crate::sched::scheduler::with_tcb_mut(idx, |tcb| {
            tcb.allowed_io_ranges
                .iter()
                .flatten()
                .any(|&(start, end)| ioport_range_intersects_com1(start, end))
                .then_some(tcb.tid)
        });
        if let Some(tid) = holding.flatten() {
            holder = Some(tid);
            break;
        }
    }
    match holder {
        Some(tid) => {
            if UART_CLAIMED
                .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                emergency_write_str("\n[uart] claimed by ");
                emergency_write_dec(tid as u64);
                emergency_write_str("\n");
            }
        }
        None => {
            if UART_CLAIMED
                .compare_exchange(true, false, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                emergency_write_str("\n[uart] released, ");
                emergency_write_dec(UART_HELD_SEQ.load(Ordering::Acquire));
                emergency_write_str(" bytes held in ring\n");
            }
        }
    }
}

/// The held ring's read path: dump the retained tail on the wire.
/// Panic-visible by construction — lock-free emergency writes plus a
/// `try_lock` on the ring (a panic can preempt a mid-hold printer, so
/// this must never block; a busy ring reports itself rather than
/// strand the panic). A no-op while the UART has never been claimed
/// and never gated a byte — an unclaimed panic stays byte-identical.
pub fn dump_held_ring() {
    if UART_HELD_SEQ.load(Ordering::Acquire) == 0 && !UART_CLAIMED.load(Ordering::Acquire) {
        return;
    }
    match UART_HELD.try_lock() {
        Some(ring) => {
            emergency_write_str("\n[uart] held ring dump — held_bytes=");
            emergency_write_dec(UART_HELD_SEQ.load(Ordering::Acquire));
            emergency_write_str(" tail=");
            emergency_write_dec(ring.len as u64);
            emergency_write_str(" bytes:\n");
            ring.emit_oldest_first(emergency_write_bytes);
            emergency_write_str("\n[uart] end held ring dump\n");
        }
        None => {
            emergency_write_str("\n[uart] held ring busy — lock held at panic\n");
        }
    }
}

// ─── x86 Port I/O Primitives ───────────────────────────────────────────

/// Write a byte to an I/O port.
///
/// # Safety
/// The caller must ensure the port address is valid and the write
/// will not cause undefined hardware behavior.
#[inline(always)]
unsafe fn outb(port: u16, value: u8) {
    // SAFETY: `out dx, al` -- privileged port write to the caller-named valid port; operands/options declare the effects.
    unsafe {
        core::arch::asm!(
            "out dx, al",
            in("dx") port,
            in("al") value,
            options(nomem, nostack, preserves_flags)
        );
    }
}

/// Read a byte from an I/O port.
///
/// # Safety
/// The caller must ensure the port address is valid.
#[inline(always)]
unsafe fn inb(port: u16) -> u8 {
    let value: u8;
    // SAFETY: `in al, dx` -- privileged port read from the caller-named valid port; operands/options declare the effects.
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

// ─── Macros for convenient serial output ────────────────────────────────

/// Print to the serial port (COM1).
#[macro_export]
macro_rules! serial_print {
    ($($arg:tt)*) => {{
        use core::fmt::Write;
        let rflags: u64;
        // SAFETY: `pushfq` -- privileged op; operands/options declare the effects.
        unsafe {
            core::arch::asm!("pushfq", "pop {}", out(reg) rflags, options(nomem, preserves_flags));
        }
        let was_enabled = (rflags & (1 << 9)) != 0;
        if was_enabled {
            // SAFETY: `cli` -- privileged op; operands/options declare the effects.
            unsafe {
                core::arch::asm!("cli", options(nomem, nostack, preserves_flags));
            }
        }
        let _ = write!($crate::serial::SERIAL.lock(), $($arg)*);
        if was_enabled {
            // SAFETY: `sti` -- privileged op; operands/options declare the effects.
            unsafe {
                core::arch::asm!("sti", options(nomem, nostack, preserves_flags));
            }
        }
    }};
}

/// Print to the serial port with a newline.
#[macro_export]
macro_rules! serial_println {
    () => ($crate::serial_print!("\n"));
    ($($arg:tt)*) => ($crate::serial_print!("{}\n", format_args!($($arg)*)));
}

/// F-E2E-SH-2 (e2e-shell-lifecycle): the SYS_PRINT domain path — a
/// domain's own output bytes are the wire's legitimate traffic (the
/// interactive session's whole protocol rides SYS_PRINT), not kernel
/// chatter on the claim-owner's wire. The n-U-2 divert holds
/// kernel-origin prints while COM1 is claim-owned; domain output must
/// keep flowing or the claim mutes the session it was written to
/// protect — observed live: a boot at the dispatch base emitted
/// `[uart] claimed by <console tid>` then went silent for a full
/// 25-min QEMU timeout while the guest ran blind (the console holds
/// COM1 by design, so the claim never releases). Same cli/lock/sti
/// discipline as `serial_print!`, but `write_string` unconditional —
/// straight to TX, never the held ring.
pub fn print_domain(s: &str) {
    let rflags: u64;
    // SAFETY: `pushfq` -- privileged op; operands/options declare the effects.
    unsafe {
        core::arch::asm!("pushfq", "pop {}", out(reg) rflags, options(nomem, preserves_flags));
    }
    let was_enabled = (rflags & (1 << 9)) != 0;
    if was_enabled {
        // SAFETY: `cli` -- privileged op; operands/options declare the effects.
        unsafe {
            core::arch::asm!("cli", options(nomem, nostack, preserves_flags));
        }
    }
    SERIAL.lock().write_string(s);
    if was_enabled {
        // SAFETY: `sti` -- privileged op; operands/options declare the effects.
        unsafe {
            core::arch::asm!("sti", options(nomem, nostack, preserves_flags));
        }
    }
}

/// F-E2E-SH-2: single-byte form of [`print_domain`] — the kernel is
/// no_std/no_alloc, so the non-UTF8 fallback's per-char writes go
/// through a stack `encode_utf8` scratch instead of `to_string`.
pub fn print_domain_byte(b: u8) {
    let mut buf = [0u8; 4];
    let s = (b as char).encode_utf8(&mut buf);
    print_domain(s);
}
