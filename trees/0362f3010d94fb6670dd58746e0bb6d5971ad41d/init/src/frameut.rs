//! Lane-09 spawn-pool shadow accounting — a host-testable model of
//! the kernel's monotonic watermark for the slot-19 dedicated spawn
//! pool (`CPTR_SPAWN_UNTYPED` = `BOOTSTRAP_ROOT_SPAWN_UNTYPED_SLOT`).
//!
//! # Why a shadow
//!
//! The kernel's `UntypedMemory::retype` (kernel/src/cap/untyped.rs) is a
//! bump allocator: every carve aligns the watermark up to the object
//! size, then advances it. Carved ranges are NEVER returned piecemeal —
//! `free_frame_object` notes `ParentRef::Untyped` children as owned by
//! the parent range. What changed this round is the EXIT path: the
//! dedicated spawn pool holds only MORTAL objects (a spawned row's
//! CNode subtree, endpoints, scratch frame, banked pages — everything
//! `spawn_reap_row`/`gcp_reap_row` revokes on teardown), so once the
//! last generation is reaped the pool is registry-empty and
//! `SYS_UNTYPED_RESET` zeroes the watermark whole. `reap-freed=0`
//! becomes cycle-freed=pool-on-empty — bounded, honest, no accounting
//! lies. (Row TCBs are carved on the slot-23 frame pool instead:
//! TCB objects are scheduler-pinned forever, so a spawn-pool TCB would
//! pin `SYS_UNTYPED_RESET`'s live-children gate permanently. Their
//! charge is per-boot — one carve per row, then `tcb_warm` rebinds.)
//!
//! Init cannot query the kernel watermark (no such syscall exists), so
//! every successful `retype_*_from*` against `CPTR_SPAWN_UNTYPED` feeds
//! the shadow here through the SAME align+carve math the kernel runs.
//! Exactness argument (audited at lane-09):
//!   * every slot-19 carve goes through the four runtime.rs wrappers —
//!     the only direct `SYS_RETYPE` call sites name sources 1/20/21;
//!   * the shadow advances only on a successful syscall, matching the
//!     kernel (it restores the watermark when the registry alloc or the
//!     slot insert fails — both return u64::MAX to us);
//!   * between resets the kernel watermark never retreats, so the
//!     shadow is a strict equality, not an estimate;
//!   * `note_reset` fires ONLY after `SYS_UNTYPED_RESET` reports the
//!     pool zeroed — the shadow then equals the kernel exactly (both 0).
//!
//! `spawn_preflight` then simulates `spawn_component`'s whole carve
//! sequence so a `run` that cannot fit refuses with the typed
//! `SPAWN_REPLY_UNTYPED_EXHAUSTED` BEFORE the first doomed object — the
//! same fail-fast idiom as `check_agent_image_budget`. It is a
//! fail-fast check, not a reservation: two spawn components can race
//! the check (spawn-srv and the GCP agent are concurrent consumers) —
//! a loser then fails mid-spawn on the real syscall with the generic
//! rollback, exactly as before. An exhausted pool that still refuses
//! after reset means a live generation leaked objects — the typed
//! verdict stays honest either way.
//!
//! # Reset decision (mirrored in the host tests)
//!
//!   * `DynRows::pool_resettable` — no LIVE/DRAINING row could still
//!     own pool objects (DEAD rows don't gate: the kernel's own
//!     live-children check is authoritative on their residue);
//!   * `reset_worth_attempting` — the pool carries carved bytes;
//!   * `reset_verdict` — maps the syscall's return word to
//!     Reset/Busy/Refused so the spawn-srv sweep and the drain probe
//!     share one interpretation.
//!
//! Pure functions + one atomic counter; `init/tests/exec-loader-host`
//! mounts this file by `#[path]` and drives the pool math directly.

use core::sync::atomic::{AtomicU64, Ordering};

/// Pool size: kernel `FRAME_UNTYPED_ORDER = 10` (kernel/src/cap/space.rs)
/// — one order-10 PMM block, `size_bits = 12 + 10` = 4 MiB. The spawn
/// pool mints at the same buddy-safe order.
pub const POOL_BITS: u8 = 22;
/// Byte capacity of the slot-19 spawn pool.
pub const POOL_BYTES: u64 = 1 << POOL_BITS;

/// Carve sizes mirror the syscall arguments each wrapper passes —
/// `SYS_RETYPE(source, dest, type, size_bits, 1)`.
pub const TCB_BITS: u8 = veridian_shared::syscall_abi::TCB_SIZE_BITS; // 11 = 2 KiB
pub const ENDPOINT_BITS: u8 = veridian_shared::syscall_abi::ENDPOINT_SIZE_BITS; // 6 = 64 B
/// `spawn_component` retypes a radix-12 child CNode; the carve is the
/// `object_size_bits` argument itself (4 KiB), not the slot count.
pub const CNODE_BITS: u8 = 12;
pub const FRAME_BITS: u8 = veridian_shared::syscall_abi::FRAME_4K_SIZE_BITS; // 12 = 4 KiB
/// `spawn_component`'s fixed 4-page main stack.
pub const STACK_PAGES: u64 = 4;

/// One kernel carve step: `UntypedMemory::retype` computes
/// `aligned = (watermark + size - 1) & !(size - 1)` then
/// `watermark = aligned + size`. `size_bits >= 64` is impossible on the
/// syscall path (the kernel bounds it at 30); saturating shift keeps
/// this total on a host test's arbitrary input.
pub fn advance(watermark: u64, size_bits: u8) -> u64 {
    let object_size = 1u64.checked_shl(size_bits as u32).unwrap_or(0);
    let aligned = (watermark + object_size - 1) & !(object_size - 1);
    aligned + object_size
}

/// `advance` iff the carve fits inside the pool.
pub fn try_advance(watermark: u64, size_bits: u8) -> Option<u64> {
    let next = advance(watermark, size_bits);
    if next <= POOL_BYTES {
        Some(next)
    } else {
        None
    }
}

/// Simulate `spawn_component`'s whole carve sequence against
/// `watermark`; returns the projected end watermark, or `None` the
/// first time a carve would overflow the pool. The sequence is the
/// exact order the loader takes it (loader.rs::spawn_component, every
/// retype sourced from `untyped_cptr` = slot 19):
///   CNode(12) -> endpoint(6) -> scratch frame(12)
///   -> `page_count` x 4 KiB component pages (ELF PT_LOAD + stack +
///      heap + argv, each through the recycle slot).
/// The row TCB is NOT in the sequence: it draws on the slot-23 frame
/// pool (immortal objects never enter the resettable pool — see the
/// module doc), so its 2 KiB never consumes spawn-pool bytes.
pub fn spawn_end_watermark(watermark: u64, page_count: u64) -> Option<u64> {
    let mut wm = watermark;
    wm = try_advance(wm, CNODE_BITS)?;
    wm = try_advance(wm, ENDPOINT_BITS)?;
    wm = try_advance(wm, FRAME_BITS)?; // scratch frame
    for _ in 0..page_count {
        wm = try_advance(wm, FRAME_BITS)?;
    }
    Some(wm)
}

/// Shadow of the kernel watermark — bytes of the 4 MiB pool already
/// carved. Advanced ONLY by `note_carve`, only on successful retypes;
/// zeroed ONLY by `note_reset`, only on a reported `SYS_UNTYPED_RESET`.
static WATERMARK: AtomicU64 = AtomicU64::new(0);

/// Account one successful carve out of the spawn pool. Called from the
/// runtime.rs retype wrappers when `source_cptr == CPTR_SPAWN_UNTYPED`
/// and the syscall returned success — never on a refusal.
pub fn note_carve(size_bits: u8) {
    // Manual CAS loop: `fetch_update` is deprecated on the pinned
    // nightly while `try_update` is still unstable on the host test
    // toolchain — compare_exchange is stable on both.
    let mut wm = WATERMARK.load(Ordering::Relaxed);
    loop {
        match WATERMARK.compare_exchange_weak(
            wm,
            advance(wm, size_bits),
            Ordering::Relaxed,
            Ordering::Relaxed,
        ) {
            Ok(_) => break,
            Err(seen) => wm = seen,
        }
    }
}

/// Mirror a reported `SYS_UNTYPED_RESET` success: the kernel zeroed the
/// pool's watermark, so the shadow zeroes too. NEVER called
/// speculatively — only after the syscall returns 0 (a BUSY verdict
/// leaves the shadow untouched, matching the kernel exactly).
pub fn note_reset() {
    WATERMARK.store(0, Ordering::Relaxed);
}

/// Current shadow watermark (bytes consumed, monotonic between resets).
pub fn watermark() -> u64 {
    WATERMARK.load(Ordering::Relaxed)
}

/// Bytes the shadow believes are still carvable.
pub fn free_bytes() -> u64 {
    POOL_BYTES.saturating_sub(watermark())
}

/// `run`/GCP preflight: does a whole `spawn_component` fit the
/// shadowed headroom? `page_count` is ELF pages + stack + heap +
/// argv. Returns the projected end watermark on fit.
pub fn spawn_preflight(page_count: u64) -> Option<u64> {
    spawn_end_watermark(watermark(), page_count)
}

/// Pool-level half of the reset gate: a reset attempt is only
/// meaningful once bytes are carved — skip the syscall entirely on a
/// clean pool. The row-level half lives in
/// `dynrows::DynRows::pool_resettable`.
pub fn reset_worth_attempting() -> bool {
    watermark() > 0
}

/// Kernel verdict for `SYS_UNTYPED_RESET`'s return word — the pure
/// decision the sweep and probe share (and the host tests pin):
///   0                      -> the pool zeroed (caller runs `note_reset`)
///   `SYS_ERR_UNTYPED_BUSY` -> live children still parent on the pool;
///                             transient — retry at a later reap edge
///   anything else          -> a real refusal (cap/type/liveness)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetVerdict {
    Reset,
    Busy,
    Refused,
}

/// Map the raw syscall return to the pool verdict. `SYS_ERR_UNTYPED_BUSY`
/// is the only typed verdict; u64::MAX and unexpected values are
/// `Refused` (the kernel only produces the three outcomes — a fourth
/// names an ABI drift and must surface as a failure, not silent reset).
pub fn reset_verdict(rc: u64) -> ResetVerdict {
    if rc == 0 {
        ResetVerdict::Reset
    } else if rc == veridian_shared::syscall_abi::SYS_ERR_UNTYPED_BUSY {
        ResetVerdict::Busy
    } else {
        ResetVerdict::Refused
    }
}
