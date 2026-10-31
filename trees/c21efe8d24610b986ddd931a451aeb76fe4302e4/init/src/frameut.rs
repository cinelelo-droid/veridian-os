//! Lane-09 spawn-pool shadow accounting — a host-testable model of
//! the kernel's monotonic watermark for the slot-19 dedicated spawn
//! pool (`CPTR_SPAWN_UNTYPED` = `BOOTSTRAP_ROOT_SPAWN_UNTYPED_SLOT`),
//! plus (r5) the same model keyed by retype source for every other RAM
//! untyped `create_root_cspace` hands init — slot-23 frame pool,
//! slot-1 bootstrap, and the AGENT_MEM/AGENT_IMG pool aggregates the
//! `mem` verb renders.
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
//! every successful `SYS_RETYPE` — the four runtime.rs `retype_*_from*`
//! wrappers plus `retype_notification` — feeds the pool its source
//! cptr names through the SAME align+carve math the kernel runs.
//! Exactness argument (audited at lane-09):
//!   * every RAM-untyped carve goes through those five call sites —
//!     the only direct `SYS_RETYPE` call sites left name sources
//!     20/21 (the MMIO/IoMem device paths — not RAM-accounted) or run
//!     negative probes on slot 1 that the kernel refuses without
//!     moving its watermark;
//!   * the shadow advances only on a successful syscall, matching the
//!     kernel (it restores the watermark when the registry alloc or the
//!     slot insert fails — both return u64::MAX to us);
//!   * between resets the kernel watermark never retreats, so each
//!     shadow is a strict equality, not an estimate;
//!   * `note_reset` fires ONLY after `SYS_UNTYPED_RESET` reports the
//!     spawn pool zeroed — that shadow then equals the kernel exactly
//!     (both 0); the other pools are monotonic for the boot.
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

// ─── LANE-09 r6 (per-generation mapped-page quota) ──────────────────
//
// Audit basis (this checkout, verified against kernel/src/syscall):
// a spawn-pool child CANNOT grow its frame footprint after spawn —
//   * `SYS_RETYPE` needs an Untyped cap; the child CSpace carries only
//     self-TCB/endpoints/scratch + banked frame caps;
//   * `SYS_VSPACE_MAP_ANON` is `#[cfg(feature = "vspace-map-anon")]`,
//     default OFF — the documented "uncapped anon concession" stays
//     refused in production builds;
//   * there is no demand paging: a user #PF on an unmapped page parks
//     the thread `Faulted`, it never allocates;
//   * `SYS_FRAME_MAP`/`SYS_VSPACE_MAP_FRAME` can re-alias a banked
//     frame at a second VA, but `MAX_MAPPINGS = 4` per frame bounds
//     that to ≤3 extra PTEs each — page-table pages, never new data
//     frames; and `SYS_VSPACE_CREATE` is registry-quota'd (128 slots,
//     per-owner bound) with no frame grant attached.
// So the mapped-page figure `spawn_component` returns is the child's
// whole frame footprint, fixed at commit time — the honest place for
// a per-process bound is AT SPAWN, inside the same preflight that
// already models the aggregate pool fit.
//
// ─── LANE-09 r7 (map-site accounting seam) ──────────────────────────
//
// The r6 caveat — "if `vspace-map-anon` is ever enabled, the quota
// gate must move to the mapping site" — is now PRE-STAGED, still
// feature-off (enabling stays unsafe for reasons the syscall itself
// cannot fix; see docs/lane09-map-anon-quota-seam.md):
//   * kernel side: inside the `#[cfg(feature = "vspace-map-anon")]`
//     arm, `count_user_leaf_pages(caller_root)` derives the caller's
//     whole mapped footprint from the live tables and refuses past
//     `MAP_ANON_VSPACE_BUDGET` (= this constant) BEFORE the first
//     allocation — the charge IS at the map site, and no shadow
//     ledger can drift from the PTEs;
//   * init side: `DynRow::charged_pages` is the row's policy ledger —
//     seeded by `note_mapped` at spawn commit, extended only by
//     `try_charge`/`uncharge`, rendered by `mem` as `mapped=N/256`.
//     Under feature-off the two are provably equal (growth is
//     unreachable); at flip, whatever path grants growth MUST charge
//     the row so `mem` keeps summing to the kernel's leaf truth —
//     the doc names the query verb or mediated-grant wiring needed.
//
/// Per-generation mapped-page quota — the largest `need_pages`
/// (ELF PT_LOAD + STACK_PAGES + heap + argv) a single `spawn_component`
/// may commit into one child VSpace.
///
/// Arithmetic: the slot-19 spawn pool is POOL_BYTES = 4 MiB =
/// 1024 × 4 KiB pages; the dyn table seats DYN_SPAWN_MAX = 4 rows.
/// The per-row fair share is 1024 / 4 = **256 pages (1 MiB)** — one
/// over-quota generation can never starve the other seats of their
/// share of MAPPED pages. Two honest caveats, both fail-closed:
///   * the quota bounds MAPPED pages only — each spawn's non-page
///     carves (CNode 4 KiB + endpoint 64 B + scratch 4 KiB ≈ 2.02
///     pages) and the fifth pool consumer (the GCP exec child) still
///     draw underneath it, so a table of at-cap generations can hit
///     the aggregate `spawn_preflight` refusal first. That is the
///     intended order: quota names the policy bound, preflight names
///     the resource bound — both refuse before the first carve;
///   * a refused spawn leaves the row FREE — nothing was carved, the
///     warm TCB cap survives, and the same name retried after a pool
///     reset evaluates the identical quota verdict (a function of the
///     image alone, not pool state).
pub const ROW_QUOTA_PAGES: u64 = (POOL_BYTES / 4096) / crate::dynrows::DYN_SPAWN_MAX as u64;

/// Quota gate: may a generation whose whole mapped footprint would be
/// `need_pages` pages be admitted? Pure predicate — `true` at or under
/// the cap, `false` above. Compared `<=` so a generation landing
/// exactly on its fair share is admitted (the aggregate pool check
/// remains the tighter bound once other rows hold pages).
pub fn quota_allows(need_pages: u64) -> bool {
    need_pages <= ROW_QUOTA_PAGES
}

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

// ─── LANE-09 r5 (multi-pool watermarks) ─────────────────────────────
//
// The same align-then-bump model holds for EVERY RAM untyped the
// kernel handed init: `create_root_cspace` mints them all as order-10
// PMM blocks with watermark 0, so an init-side shadow that only moves
// on a reported-success `SYS_RETYPE` stays a strict equality for each
// pool — for exactly the same reasons the slot-19 shadow was exact
// (watermark restored on carve failure, never piecemeal-returned).
// Resetability differs: only slot-19 has `SYS_UNTYPED_RESET`; the rest
// are monotonic for the boot.
//
// Pool ids (index into `WATERMARKS`):
/// slot-19 spawn pool — resettable, all `spawn_component` mortal objects.
pub const POOL_SPAWN: usize = 0;
/// slot-23 frame pool — row TCBs + misc one-off consumers; monotonic.
pub const POOL_FRAME: usize = 1;
/// slot-1 bootstrap untyped — every boot-time and misc service object
/// the loader/init does not charge to a dedicated pool.
pub const POOL_BOOTSTRAP: usize = 2;
/// Aggregate of `AGENT_MEM_UNTYPED_SLOTS` (slots 24-28,32) — the
/// loader's child-heap/stack grant pools, 6 × 4 MiB.
pub const POOL_AGENT_MEM: usize = 3;
/// Aggregate of `AGENT_IMAGE_UNTYPED_SLOTS` (slots 29,31) — the
/// loader's agent-image frame pools, 2 × 4 MiB.
pub const POOL_AGENT_IMG: usize = 4;
/// Number of shadowed pools.
pub const POOL_COUNT: usize = 5;

/// Shadow of the kernel watermarks — per-pool bytes already carved.
/// Advanced ONLY by `note_carve`/`note_carve_for`, only on successful
/// retypes; `WATERMARKS[POOL_SPAWN]` additionally zeroes via
/// `note_reset`, only on a reported `SYS_UNTYPED_RESET`.
static WATERMARKS: [AtomicU64; POOL_COUNT] = [
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
];

/// Byte capacity behind a pool id — aggregates report the summed span.
pub fn pool_capacity(pool: usize) -> u64 {
    match pool {
        POOL_AGENT_MEM => {
            POOL_BYTES * veridian_shared::syscall_abi::AGENT_MEM_UNTYPED_SLOTS.len() as u64
        }
        POOL_AGENT_IMG => {
            POOL_BYTES * veridian_shared::syscall_abi::AGENT_IMAGE_UNTYPED_SLOTS.len() as u64
        }
        _ => POOL_BYTES,
    }
}

/// Map a `SYS_RETYPE` source cptr to its shadow pool. `None` for
/// untracked sources — the only other one init carves is slot-20 MMIO
/// (device memory, not a RAM pool, and never `SYS_UNTYPED_RESET`able).
pub fn pool_index(source_cptr: u64) -> Option<usize> {
    use veridian_shared::slot_layout as slots;
    if source_cptr == slots::BOOTSTRAP_ROOT_SPAWN_UNTYPED_SLOT {
        Some(POOL_SPAWN)
    } else if source_cptr == slots::BOOTSTRAP_ROOT_FRAME_UNTYPED_SLOT {
        Some(POOL_FRAME)
    } else if source_cptr == slots::BOOTSTRAP_ROOT_UNTYPED_SLOT {
        Some(POOL_BOOTSTRAP)
    } else if veridian_shared::syscall_abi::AGENT_MEM_UNTYPED_SLOTS.contains(&source_cptr)
    {
        Some(POOL_AGENT_MEM)
    } else if veridian_shared::syscall_abi::AGENT_IMAGE_UNTYPED_SLOTS.contains(&source_cptr)
    {
        Some(POOL_AGENT_IMG)
    } else {
        None
    }
}

/// One successful carve, charged to the pool `source_cptr` names —
/// the multi-pool entry point the runtime wrappers call with their
/// actual `source_cptr` argument.
pub fn note_carve_for(source_cptr: u64, size_bits: u8) {
    let Some(pool) = pool_index(source_cptr) else {
        return;
    };
    bump(&WATERMARKS[pool], size_bits);
}

/// Shadow watermark of one pool (bytes consumed, monotonic).
pub fn watermark_for(pool: usize) -> u64 {
    WATERMARKS[pool].load(Ordering::Relaxed)
}

/// Carvable bytes left in one pool.
pub fn free_for(pool: usize) -> u64 {
    pool_capacity(pool).saturating_sub(watermark_for(pool))
}

/// Shared CAS bump behind `note_carve`/`note_carve_for` — a manual
/// compare_exchange loop: `fetch_update` is deprecated on the pinned
/// nightly while `try_update` is still unstable on the host test
/// toolchain — compare_exchange is stable on both.
fn bump(counter: &AtomicU64, size_bits: u8) {
    let mut wm = counter.load(Ordering::Relaxed);
    loop {
        match counter.compare_exchange_weak(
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

/// Account one successful carve out of the spawn pool. Called from the
/// runtime.rs retype wrappers when `source_cptr == CPTR_SPAWN_UNTYPED`
/// and the syscall returned success — never on a refusal.
pub fn note_carve(size_bits: u8) {
    bump(&WATERMARKS[POOL_SPAWN], size_bits);
}

/// Mirror a reported `SYS_UNTYPED_RESET` success: the kernel zeroed the
/// pool's watermark, so the shadow zeroes too. NEVER called
/// speculatively — only after the syscall returns 0 (a BUSY verdict
/// leaves the shadow untouched, matching the kernel exactly).
pub fn note_reset() {
    WATERMARKS[POOL_SPAWN].store(0, Ordering::Relaxed);
}

/// Current shadow watermark (bytes consumed, monotonic between resets).
pub fn watermark() -> u64 {
    watermark_for(POOL_SPAWN)
}

/// Bytes the shadow believes are still carvable.
pub fn free_bytes() -> u64 {
    free_for(POOL_SPAWN)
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
