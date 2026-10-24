//! # Kernel entropy pool (lane-08 virtio-rng consumer surface)
//!
//! A bounded reservoir of device-sourced entropy bytes. The producer is
//! the virtio-rng bring-up (`virtio::rng_boot`, feature `virtio-rng`):
//! real entropy the device DMA'd into the translated window is appended
//! here once the liveness pin passes. The single consumer is
//! `SYS_GET_RANDOM` behind `read_lock`, copying bytes out to ring-3.
//!
//! Deliberate contract differences from `klog::KlogRing`:
//!
//! * **No overwrite-oldest.** A log ring may drop unread bytes; entropy
//!   MUST NOT be silently replaced — `fill` clamps to free space and
//!   counts the excess in `refused`, so a producer can never evict
//!   bytes a reader has not consumed.
//! * **Drain semantics.** Every byte is served at most once: `read`
//!   advances the cursor, so two callers never receive the same
//!   entropy. A second `SYS_GET_RANDOM` after the pool drains returns 0
//!   until a refill lands — honest scarcity, never fabricated bytes.
//!
//! Concurrency: producers serialize on `fill_lock`, consumers on
//! `read_lock`; the cursors are atomics so a producer top-up and a
//! consumer drain may overlap — `fill` only ever writes slots past the
//! `write` index and `read` only consumes below it, so no cell is ever
//! written while unread.
//!
//! This module is deliberately free of port I/O, virtio knowledge, and
//! the serial macros so the r01a-host suite mounts it verbatim — same
//! discipline as `klog.rs`.

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicUsize, Ordering};

use crate::irqmutex::IrqMutex as Mutex;

/// Pool capacity in bytes — power of two so indexing is a mask. One
/// virtio-rng request fills it completely (RNG_BUF_LEN == POOL_SIZE).
pub const ENTROPY_POOL_SIZE: usize = 256;
const ENTROPY_MASK: usize = ENTROPY_POOL_SIZE - 1;

/// `SYS_GET_RANDOM` per-call draw ceiling (Hark F-6). A single call may
/// take at most a QUARTER of the pool — 64 bytes = 512 bits, enough to
/// seed any userland key or CSPRNG — so one request can never empty the
/// shared reservoir that every component draws from; a larger `len` is
/// clamped (the return value already reports the short count, so this
/// is invisible to correct callers — init's `rand` asks for 32). This
/// bounds the per-call blast radius only: a component looping the verb
/// can still keep the pool low between refills; the durable fix
/// (kernel CSPRNG seeded from the pool, non-draining output, or a
/// per-caller quota) is tracked in docs/hark-security-findings-c3073c1.md
/// §F-6.
pub const GET_RANDOM_MAX_LEN: u64 = GET_RANDOM_MAX_BYTES as u64;
/// `GET_RANDOM_MAX_LEN` as a `usize` — sizes the syscall's bounce buffer
/// (no narrowing cast at the use site).
pub const GET_RANDOM_MAX_BYTES: usize = ENTROPY_POOL_SIZE / 4;

// The per-call ceiling must stay strictly below the pool size (else a
// single call drains everything again) and nonzero.
const _: () = assert!(GET_RANDOM_MAX_LEN > 0 && GET_RANDOM_MAX_LEN < ENTROPY_POOL_SIZE as u64);

/// Clamp a `SYS_GET_RANDOM` `len` argument to the per-call ceiling — the
/// pure half of the syscall bound, host-tested.
pub const fn get_random_len(len: u64) -> usize {
    if len > GET_RANDOM_MAX_LEN {
        GET_RANDOM_MAX_BYTES
    } else {
        len as usize
    }
}

/// `SYS_GET_RANDOM` flag discipline: no flag bits are defined yet, so
/// any nonzero `flags` argument is a caller bug the dispatch refuses
/// fail-closed (`u64::MAX`) rather than silently ignoring.
pub const fn get_random_flags_ok(flags: u64) -> bool {
    flags == 0
}

/// Statistical liveness pin for device entropy: returns `Some(b)` when
/// every byte of `bytes` equals `b` — the signature of a trivially
/// broken backend (all-zero / stuck byte). A real source passes this
/// check with overwhelming probability; it is deliberately NOT a
/// chi-square — over-engineering the pin would hide the honest check:
/// "did the device hand us anything but a constant page?"
pub fn constant_byte(bytes: &[u8]) -> Option<u8> {
    let (&first, rest) = bytes.split_first()?;
    if rest.iter().all(|&b| b == first) {
        Some(first)
    } else {
        None
    }
}

/// Bounded no-overwrite entropy reservoir. See the module note for the
/// producer/consumer contract.
pub struct EntropyPool {
    buf: UnsafeCell<[u8; ENTROPY_POOL_SIZE]>,
    /// Total bytes ever accepted (monotonic). Slot = `write & MASK`.
    write: AtomicUsize,
    /// Total bytes ever consumed (monotonic). Slot = `read & MASK`.
    read: AtomicUsize,
    /// Total bytes a `fill` could not accept (pool full).
    refused: AtomicUsize,
    /// Serializes producers (boot fill + `refill_pool`).
    fill_lock: Mutex<()>,
    /// Serializes `SYS_GET_RANDOM` readers.
    read_lock: Mutex<()>,
}

// The UnsafeCell contents are only mutated under the producer/consumer
// protocol documented above: serialized producers write slots at/after
// `write`, serialized consumers read slots before it — disjoint always.
unsafe impl Sync for EntropyPool {}

/// Global kernel entropy pool.
pub static ENTROPY_POOL: EntropyPool = EntropyPool::new();

impl EntropyPool {
    /// Empty pool. `const` so `ENTROPY_POOL` can be a static; host tests
    /// instantiate private pools through the same entry point.
    pub const fn new() -> Self {
        Self {
            buf: UnsafeCell::new([0u8; ENTROPY_POOL_SIZE]),
            write: AtomicUsize::new(0),
            read: AtomicUsize::new(0),
            refused: AtomicUsize::new(0),
            fill_lock: Mutex::new(()),
            read_lock: Mutex::new(()),
        }
    }

    /// Bytes currently consumable.
    pub fn available(&self) -> usize {
        let w = self.write.load(Ordering::Acquire);
        let r = self.read.load(Ordering::Acquire);
        w.wrapping_sub(r)
    }

    /// Append up to `src.len()` bytes; never overwrites unread entropy.
    /// Returns the number of bytes accepted; the remainder is counted in
    /// `refused`. Serialized against other producers by `fill_lock`.
    pub fn fill(&self, src: &[u8]) -> usize {
        let _guard = self.fill_lock.lock();
        let w = self.write.load(Ordering::Acquire);
        let r = self.read.load(Ordering::Acquire);
        let space = ENTROPY_POOL_SIZE - w.wrapping_sub(r);
        let n = core::cmp::min(src.len(), space);
        unsafe {
            let base = (*self.buf.get()).as_mut_ptr();
            for (i, b) in src.iter().take(n).enumerate() {
                base.add((w + i) & ENTROPY_MASK).write_volatile(*b);
            }
        }
        self.write.store(w.wrapping_add(n), Ordering::Release);
        self.refused.fetch_add(src.len() - n, Ordering::Relaxed);
        n
    }

    /// Copy up to `dst.len()` unread bytes out, advancing the read
    /// cursor past them — each byte served at most once. Serialized
    /// against other readers by `read_lock`.
    pub fn read(&self, dst: &mut [u8]) -> usize {
        let _guard = self.read_lock.lock();
        let w = self.write.load(Ordering::Acquire);
        let r = self.read.load(Ordering::Relaxed);
        let avail = w.wrapping_sub(r);
        let n = core::cmp::min(avail, dst.len());
        if n == 0 {
            return 0;
        }
        let start = r & ENTROPY_MASK;
        let first = core::cmp::min(n, ENTROPY_POOL_SIZE - start);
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

    /// Total bytes a `fill` turned away because the pool was full
    /// (overrun accounting — the honest mirror of `dropped` on a
    /// no-overwrite reservoir).
    pub fn refused_total(&self) -> u64 {
        self.refused.load(Ordering::Relaxed) as u64
    }
}
