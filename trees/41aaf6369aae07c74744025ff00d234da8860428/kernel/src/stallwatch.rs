//! # Stall watchdog — pure policy + formatting core
//!
//! Production console-silence diagnostic (productionized from the lane-04
//! `l04-stall-dump` probe; contract doc: `docs/ring0/STALLWATCH.md`).
//! This module is deliberately free of port I/O, `crate::` dependencies
//! and the `serial_print` macros so the r01a-host suite can mount it
//! verbatim — the kernel-side driver (`l04_stall_dump.rs`) owns the
//! UART, the `IrqMutex` `try_lock`s and the tick wiring.
//!
//! ## Mechanism
//!
//! `SerialPort::write_byte` bumps `UART_BYTE_SEQ` for every byte that
//! actually reaches COM1. The BSP PIT tick (`l04_stall_dump::on_tick`)
//! feeds that sequence into `WatchState::tick`: a byte resets the quiet
//! counter, `QUIET_THRESHOLD_TICKS` (~15 s at the ~100 Hz tick) of
//! silence with the watchdog armed emits one dump, then repeats every
//! `REDUMP_EVERY_TICKS` (~5 s) up to `MAX_DUMPS` total — bounded so a
//! stuck session cannot flood the log.
//!
//! ## Arm surface (default OFF)
//!
//! * `-KernelFeatures l04-stall-dump` — build pre-arms `WATCHDOG_ARMED`
//!   (gate rows arm the diagnostic without any runtime step);
//! * `SYS_STALLWATCH` / shell `stallwatch on|off` — runtime arm toggle;
//! * `SYS_STALLWATCH OP_MUTE` / `stallwatch mute <d> <t>` — scheduled
//!   COM1 silence window (`write_byte` drops bytes while
//!   `mute_window` is active) so a stall can be induced deterministically
//!   on a live system.
//!
//! The byte heartbeat, the quiet bookkeeping and the tick counter run
//! unconditionally — the seq exists whether or not the dump is armed.

use core::sync::atomic::Ordering;

/// ~15 s of COM1 silence at the ~100 Hz BSP tick.
pub const QUIET_THRESHOLD_TICKS: u64 = 1500;
/// Repeat snapshots while the silence persists (~5 s apart).
pub const REDUMP_EVERY_TICKS: u64 = 500;
/// Bound on auto-dumps so a stuck session cannot flood the log.
/// Lane-06: raised 10 -> 40 after scripted-gate evidence showed the
/// whole original budget being consumed by ~60 s of normal early-boot
/// COM1 silence (the spawn ladder prints nothing while init works) —
/// every real wedge then landed AFTER the budget ran out and produced
/// zero thread-state records. 40 still caps a stuck session (~200 s
/// of redump coverage) while surviving the boot-quiet window.
pub const MAX_DUMPS: u64 = 40;
/// Hard bound on emitted `[WATCHDOG]` lines per dump (header, per-CPU
/// queue rows, per-slot TCB rows + saved-frame rows, truncation footer
/// and the done line all count). A wedged boot gets bounded evidence,
/// never a flood; the footer names how many occupied slots were skipped.
pub const MAX_DUMP_LINES: usize = 96;
/// Bytes of a parked `SyscallFrame` the dump decodes when the saved
/// pointer lands inside the thread's own kernel stack — kept equal to
/// `size_of::<crate::syscall::abi::SyscallFrame>()` (16 * u64). The host
/// suite pins this constant against that size.
pub const SAVED_FRAME_BYTES: u64 = 0x80;

// ── Runtime state (Relaxed atomics; single writer is the BSP tick) ─────

/// COM1 byte heartbeat — bumped by `SerialPort::write_byte` for COM1
/// only, unconditionally. Any output (kernel diagnostics or user
/// SYS_PRINT) resets the quiet counter. COM2 carries the guest transport
/// and must not count (it is silent by design in the SVM profile).
pub static UART_BYTE_SEQ: core::sync::atomic::AtomicU64 =
    core::sync::atomic::AtomicU64::new(0);

/// Interrupt-landing heartbeat — bumped at the top of
/// `interrupt_dispatch`, unconditionally. A dump that keeps re-firing
/// with a frozen value names an IRQ-context wedge.
pub static IRQ_ENTRY_SEQ: core::sync::atomic::AtomicU64 =
    core::sync::atomic::AtomicU64::new(0);

/// Dump arm switch. `false` in every default build; the
/// `l04-stall-dump` feature pre-arms at compile time for gate runs and
/// `SYS_STALLWATCH`/`stallwatch on` flips it at runtime.
pub static WATCHDOG_ARMED: core::sync::atomic::AtomicBool =
    core::sync::atomic::AtomicBool::new(cfg!(feature = "l04-stall-dump"));

/// BSP tick counter — always advances (cheap, also the mute clock).
static TICK: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
/// Mirrored `WatchState` fields (single writer: the BSP tick).
static LAST_SEQ: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
static QUIET: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
static DUMPS_AUTO: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
static DUMPS_MANUAL: core::sync::atomic::AtomicU64 =
    core::sync::atomic::AtomicU64::new(0);
static LAST_DUMP_TICK: core::sync::atomic::AtomicU64 =
    core::sync::atomic::AtomicU64::new(0);
/// Emitted-once `[WATCHDOG] stallwatch armed ...` banner latch.
static BANNER_EMITTED: core::sync::atomic::AtomicBool =
    core::sync::atomic::AtomicBool::new(false);

/// Scheduled COM1-silence window (operator-induced stall): `write_byte`
/// drops COM1 bytes while `TICK` is inside `[MUTE_START, MUTE_END)`.
static MUTE_START: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
static MUTE_END: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
/// COM1 bytes dropped under an active mute window (evidence counter).
static MUTE_DROPPED: core::sync::atomic::AtomicU64 =
    core::sync::atomic::AtomicU64::new(0);

// ── Pure policy ───────────────────────────────────────────────────────

/// What one BSP tick decided — the kernel driver acts on it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TickOutcome {
    /// UART traffic observed (or boot silence with nothing said yet).
    Live,
    /// Silent span accumulating — below threshold, capped, or unarmed.
    Quiet,
    /// Threshold crossed and armed: emit a dump this tick.
    Dump,
}

/// The quiet-span state machine. The kernel keeps the authoritative
/// instance mirrored in the statics above; host tests drive a private
/// copy — identical logic either way.
#[derive(Clone, Copy, Default)]
pub struct WatchState {
    pub last_seq: u64,
    pub quiet: u64,
    pub dumps: u64,
    pub last_dump_tick: u64,
}

impl WatchState {
    /// One BSP tick. `tick` is the monotonic BSP tick counter, `seq` the
    /// COM1 byte heartbeat, `armed` the dump switch (bookkeeping runs
    /// regardless so an arm mid-silence is honest about the span).
    pub fn tick(&mut self, tick: u64, seq: u64, armed: bool) -> TickOutcome {
        if seq != self.last_seq {
            self.last_seq = seq;
            self.quiet = 0;
            return TickOutcome::Live;
        }
        // No UART traffic ever — boot silence, nothing to diagnose.
        if seq == 0 {
            return TickOutcome::Live;
        }
        self.quiet += 1;
        if !armed {
            return TickOutcome::Quiet;
        }
        if self.quiet < QUIET_THRESHOLD_TICKS {
            return TickOutcome::Quiet;
        }
        if self.dumps >= MAX_DUMPS {
            return TickOutcome::Quiet;
        }
        if self.dumps != 0 && tick.wrapping_sub(self.last_dump_tick) < REDUMP_EVERY_TICKS {
            return TickOutcome::Quiet;
        }
        self.last_dump_tick = tick;
        self.dumps += 1;
        TickOutcome::Dump
    }
}

/// Is `tick` inside the scheduled mute window `[start, end)`? The
/// wrapping subtraction keeps the compare correct across a `TICK`
/// wrap; `start == 0` (never scheduled) and `end <= start` (empty
/// window) are both permanently false.
pub fn mute_window(tick: u64, start: u64, end: u64) -> bool {
    start != 0 && tick.wrapping_sub(start) < end.wrapping_sub(start)
}

/// May the dump decode a `SyscallFrame` at raw pointer `sf`? Only when
/// the pointer lands fully inside the thread's own usable kernel stack
/// `[ktop - stack_size, ktop)` — the 4 KiB guard band sits BELOW that
/// window so a decoded read can never touch it. `checked_add` rejects
/// the `sf` near-`u64::MAX` wrap that `sf + 0x80 <= ktop` alone would
/// accept (audit fix: `ktop == 0` plus a wrapping `sf` used to pass).
pub fn frame_decodable(sf: u64, ktop: u64, stack_size: u64) -> bool {
    if sf == 0 || ktop == 0 {
        return false;
    }
    let kbase = ktop.saturating_sub(stack_size);
    if sf < kbase {
        return false;
    }
    match sf.checked_add(SAVED_FRAME_BYTES) {
        Some(end) => end <= ktop,
        None => false,
    }
}

/// `SYS_STALLWATCH` status packing: bit0 = armed, bit1 = COM1 mute
/// window live right now, bits[31:8] = auto+manual dumps emitted,
/// bits[55:32] = COM1 bytes dropped under mute. `u64::MAX` remains the
/// syscall's generic error return, so callers can tell "status" from
/// "bad op" without a second call.
pub fn pack_status(armed: bool, muted: bool, dumps: u64, mute_dropped: u64) -> u64 {
    (armed as u64)
        | ((muted as u64) << 1)
        | ((dumps.min(0xFF_FFFF)) << 8)
        | ((mute_dropped.min(0xFF_FFFF)) << 32)
}

// ── Kernel-side state accessors (thin; the atomics are the state) ─────

/// Advance the BSP tick counter and return the new value.
pub fn tick_count_next() -> u64 {
    TICK.fetch_add(1, Ordering::Relaxed) + 1
}
/// Current BSP tick (mute clock; diagnostic readers).
pub fn tick_count() -> u64 {
    TICK.load(Ordering::Relaxed)
}

/// Load the mirrored `WatchState` (single-writer: the BSP tick).
pub fn load_state() -> WatchState {
    WatchState {
        last_seq: LAST_SEQ.load(Ordering::Relaxed),
        quiet: QUIET.load(Ordering::Relaxed),
        dumps: DUMPS_AUTO.load(Ordering::Relaxed),
        last_dump_tick: LAST_DUMP_TICK.load(Ordering::Relaxed),
    }
}

/// Store the mirrored `WatchState` back (same single-writer rule).
pub fn store_state(st: &WatchState) {
    LAST_SEQ.store(st.last_seq, Ordering::Relaxed);
    QUIET.store(st.quiet, Ordering::Relaxed);
    DUMPS_AUTO.store(st.dumps, Ordering::Relaxed);
    LAST_DUMP_TICK.store(st.last_dump_tick, Ordering::Relaxed);
}

/// Total dumps emitted (auto + operator-forced) — status/footers.
pub fn dumps_total() -> u64 {
    DUMPS_AUTO.load(Ordering::Relaxed) + DUMPS_MANUAL.load(Ordering::Relaxed)
}
/// Auto-dump count only.
pub fn dumps_auto() -> u64 {
    DUMPS_AUTO.load(Ordering::Relaxed)
}
/// Manual-dump count only.
pub fn dumps_manual() -> u64 {
    DUMPS_MANUAL.load(Ordering::Relaxed)
}
/// Count one operator-forced dump (`SYS_STALLWATCH OP_DUMP`).
pub fn note_manual_dump() {
    DUMPS_MANUAL.fetch_add(1, Ordering::Relaxed);
}

/// Emit the one-time armed banner? Atomically claims the latch.
pub fn claim_banner() -> bool {
    !BANNER_EMITTED.swap(true, Ordering::Relaxed)
}

/// Is the dump switch on?
pub fn armed() -> bool {
    WATCHDOG_ARMED.load(Ordering::Relaxed)
}
/// Arm/disarm the dump (`SYS_STALLWATCH` ops + feature pre-arm).
pub fn set_armed(v: bool) {
    WATCHDOG_ARMED.store(v, Ordering::Relaxed);
}

/// Schedule a COM1 silence window `delay` ticks from now, `dur` ticks
/// long (operator-induced stall for evidence runs). `dur` is clamped to
/// `MUTE_MAX_TICKS` so a huge operand cannot wrap `end` below `start`
/// (which `mute_window` would read as a permanent mute).
pub const MUTE_MAX_TICKS: u64 = 600_000; // ~100 min at ~100 Hz
pub fn schedule_mute(delay: u64, dur: u64) {
    let start = tick_count().wrapping_add(delay.min(MUTE_MAX_TICKS));
    MUTE_START.store(start, Ordering::Relaxed);
    MUTE_END.store(start.wrapping_add(dur.min(MUTE_MAX_TICKS)), Ordering::Relaxed);
}

/// Is a COM1 mute window live right now? `serial.rs::write_byte`
/// consults this per byte — a single Relaxed window check.
pub fn com1_muted() -> bool {
    mute_window(
        tick_count(),
        MUTE_START.load(Ordering::Relaxed),
        MUTE_END.load(Ordering::Relaxed),
    )
}

/// Count a byte dropped under the mute window.
pub fn note_mute_drop() {
    MUTE_DROPPED.fetch_add(1, Ordering::Relaxed);
}
/// COM1 bytes dropped under mute so far.
pub fn mute_dropped() -> u64 {
    MUTE_DROPPED.load(Ordering::Relaxed)
}

/// Latch for the mute falling-edge marker.
static MUTE_LATCHED: core::sync::atomic::AtomicBool =
    core::sync::atomic::AtomicBool::new(false);

/// BSP-tick edge detector: returns `true` exactly once on the
/// active→inactive transition of a scheduled mute window so the driver
/// can print the `stallwatch: mute lifted` recovery marker. While a
/// window is live it re-arms the latch; while none is live it drains
/// it. Cheap: two Relaxed ops per tick.
pub fn mute_lifted_edge() -> bool {
    if com1_muted() {
        MUTE_LATCHED.store(true, Ordering::Relaxed);
        false
    } else {
        MUTE_LATCHED.swap(false, Ordering::Relaxed)
    }
}

/// Packed `SYS_STALLWATCH` status word for the live statics.
pub fn status() -> u64 {
    pack_status(armed(), com1_muted(), dumps_total(), mute_dropped())
}

// ── Bounded line formatter (the dump's output discipline) ─────────────

/// Cursor writer over a fixed stack buffer — the dump composes each
/// `[WATCHDOG]` line here, then the kernel driver flushes the slice
/// through raw `outb`. Writes past capacity clamp silently (every
/// format below is sized to fit; `truncated()` reports overflow so the
/// caller can fail closed if a future field ever outgrows the line).
pub struct LineFmt<'a> {
    buf: &'a mut [u8],
    pos: usize,
    truncated: bool,
}

impl<'a> LineFmt<'a> {
    pub fn new(buf: &'a mut [u8]) -> Self {
        Self {
            buf,
            pos: 0,
            truncated: false,
        }
    }

    /// Formatted bytes so far.
    pub fn as_bytes(&self) -> &[u8] {
        &self.buf[..self.pos]
    }

    /// Did any write clamp against the buffer end?
    pub fn truncated(&self) -> bool {
        self.truncated
    }

    /// One byte (capacity-clamped).
    pub fn put(&mut self, b: u8) {
        if self.pos < self.buf.len() {
            self.buf[self.pos] = b;
            self.pos += 1;
        } else {
            self.truncated = true;
        }
    }

    /// Byte string — `\n` is passed through verbatim; the UART sink
    /// owns the `\r` expansion (same split as the old `puts`).
    pub fn s(&mut self, s: &[u8]) {
        for &b in s {
            self.put(b);
        }
    }

    /// `0x` + exactly 16 lowercase hex nibbles.
    pub fn hex(&mut self, v: u64) {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        self.s(b"0x");
        let mut i = 16u32;
        while i > 0 {
            i -= 1;
            self.put(HEX[((v >> (i * 4)) & 0xF) as usize]);
        }
    }

    /// Plain decimal, no padding.
    pub fn dec(&mut self, mut v: u64) {
        let mut tmp = [0u8; 20];
        let mut i = 20usize;
        if v == 0 {
            self.put(b'0');
            return;
        }
        while v > 0 {
            i -= 1;
            tmp[i] = b'0' + (v % 10) as u8;
            v /= 10;
        }
        self.s(&tmp[i..]);
    }

    /// `Option<usize>`: decimal or `-`.
    pub fn opt_usize(&mut self, v: Option<usize>) {
        match v {
            Some(x) => self.dec(x as u64),
            None => self.put(b'-'),
        }
    }

    /// `Option<u8>`: decimal or `-`.
    pub fn opt_u8(&mut self, v: Option<u8>) {
        match v {
            Some(x) => self.dec(x as u64),
            None => self.put(b'-'),
        }
    }

    /// Thread name: first `min(len, 12, 32)` bytes, non-printable
    /// rendered `.` (a garbage name_len can never run the dump long).
    pub fn name(&mut self, name: &[u8; 32], len: usize) {
        let n = len.min(12).min(32);
        let mut i = 0usize;
        while i < n {
            let c = name[i];
            self.put(if (0x20..=0x7e).contains(&c) { c } else { b'.' });
            i += 1;
        }
    }
}
