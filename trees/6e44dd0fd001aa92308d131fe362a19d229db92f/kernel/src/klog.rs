//! # Kernel log ring (lane-01 `dmesg` surface)
//!
//! A bounded, byte-exact mirror of the COM1 stream: every byte queued to
//! the diagnostic UART is also appended here, so ring-3 can scroll back
//! through what the kernel said (wedge investigations cannot be done
//! blind). The ring is lockless SPSC-safe: producers are serialized by
//! the `SERIAL` mutex (every write path funnels through
//! `SerialPort::write_byte` under that lock, interrupts already masked
//! by `serial_print`), the single consumer is `SYS_KLOG_READ` behind
//! `KLOG.read_lock`. No allocation, no interrupt masking, no syscall —
//! appending a byte is a Relaxed load, a store, and a Release store,
//! negligible next to the ~86 µs/byte UART busy-wait it precedes.
//! Overwrite-oldest semantics: when the write cursor laps the read
//! cursor the unread tail is discarded and counted in `dropped`, so a
//! reader can always tell evidence was lost.
//!
//! Hypothetical lock-free producer hazard (none exists today): two
//! racing producers could claim the same slot — one byte is lost but the
//! cursor stays consistent; never a safety violation.
//!
//! This module is deliberately free of port I/O and of the serial_print
//! macros so the r01a-host suite can mount it verbatim: the type is the
//! testable unit, the `write_byte` hook stays in `serial.rs`.

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicUsize, Ordering};

use crate::irqmutex::IrqMutex as Mutex;

/// Ring capacity in bytes — power of two so indexing is a mask.
pub const KLOG_SIZE: usize = 1 << 16; // 64 KiB
const KLOG_MASK: usize = KLOG_SIZE - 1;

/// Bounded kernel-log ring. See the module note above for the
/// concurrency contract.
pub struct KlogRing {
    buf: UnsafeCell<[u8; KLOG_SIZE]>,
    /// Total bytes ever offered (monotonic). Index = `write & KLOG_MASK`.
    write: AtomicUsize,
    /// Read cursor — bytes consumed by `SYS_KLOG_READ` (monotonic).
    read: AtomicUsize,
    /// Total bytes overwritten before they were ever read.
    dropped: AtomicUsize,
    /// Serializes concurrent `SYS_KLOG_READ` callers (syscall context
    /// only — the writer path never touches this lock).
    read_lock: Mutex<()>,
}

// The UnsafeCell contents are only mutated under the producer/consumer
// protocol documented above: single serialized producer, single locked
// consumer. Cross-thread sharing is therefore safe.
unsafe impl Sync for KlogRing {}

/// Global kernel-log ring.
pub static KLOG: KlogRing = KlogRing::new();

impl KlogRing {
    /// Empty ring. `const` so `KLOG` can be a static; also lets host
    /// tests instantiate private rings without touching global state.
    pub const fn new() -> Self {
        Self {
            buf: UnsafeCell::new([0u8; KLOG_SIZE]),
            write: AtomicUsize::new(0),
            read: AtomicUsize::new(0),
            dropped: AtomicUsize::new(0),
            read_lock: Mutex::new(()),
        }
    }

    /// Append one byte. Called from `SerialPort::write_byte` while the
    /// caller holds the `SERIAL` lock (all current producers), so the
    /// load/store pair cannot interleave with another producer.
    ///
    /// `pub(crate)`: host tests drive the ring through this same entry
    /// point the UART writer uses, never a copy of it.
    #[inline(always)]
    pub(crate) fn push(&self, byte: u8) {
        let w = self.write.load(Ordering::Relaxed);
        unsafe {
            (*self.buf.get())[w & KLOG_MASK] = byte;
        }
        self.write.store(w.wrapping_add(1), Ordering::Release);
    }

    /// Clamp the read cursor when the writer has lapped it; returns the
    /// number of unread bytes just discarded. Caller holds `read_lock`.
    fn clamp_read(&self) -> usize {
        let w = self.write.load(Ordering::Acquire);
        let r = self.read.load(Ordering::Relaxed);
        let span = w.wrapping_sub(r);
        if span > KLOG_SIZE {
            let lost = span - KLOG_SIZE;
            let r = w.wrapping_sub(KLOG_SIZE);
            self.read.store(r, Ordering::Release);
            self.dropped.fetch_add(lost, Ordering::Relaxed);
            lost
        } else {
            0
        }
    }

    /// Copy up to `dst.len()` unread bytes out of the ring, advancing the
    /// read cursor past them. Returns the number of bytes copied.
    /// Serializes against other readers via `read_lock`.
    pub fn read(&self, dst: &mut [u8]) -> usize {
        let _guard = self.read_lock.lock();
        self.clamp_read();
        let w = self.write.load(Ordering::Acquire);
        let r = self.read.load(Ordering::Relaxed);
        let avail = w.wrapping_sub(r);
        let n = core::cmp::min(avail, dst.len());
        if n == 0 {
            return 0;
        }
        let start = r & KLOG_MASK;
        let first = core::cmp::min(n, KLOG_SIZE - start);
        unsafe {
            let base = (*self.buf.get()).as_ptr();
            core::ptr::copy_nonoverlapping(base.add(start), dst.as_mut_ptr(), first);
            if n > first {
                core::ptr::copy_nonoverlapping(base, dst.as_mut_ptr().add(first), n - first);
            }
        }
        self.read.store(r.wrapping_add(n), Ordering::Release);
        n
    }

    /// Advance the read cursor to the write head without copying
    /// (`SYS_KLOG_READ` CLEAR — `dmesg -c`). Returns the number of bytes
    /// discarded.
    pub fn drain(&self) -> usize {
        let _guard = self.read_lock.lock();
        self.clamp_read();
        let w = self.write.load(Ordering::Acquire);
        let r = self.read.load(Ordering::Relaxed);
        let discarded = w.wrapping_sub(r);
        self.read.store(w, Ordering::Release);
        discarded
    }

    /// Total bytes ever discarded unread (overrun accounting).
    pub fn dropped_total(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed) as u64
    }
}
