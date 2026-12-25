//! Track U.5 (R-U-3): the programmatic slot budget for spawned
//! programs — the "comment-budget" made real. The 8-row
//! `DRIVER_DOMAINS` static table stays; the 9th+ rows are built here
//! at RUN time, each out of a declared, disjoint pm-root band
//! (corr/pm-internals-r1, F-PMINT-5: post-extraction the pool's
//! territory is pm's root CNode — init merely reuses the same span
//! numbers for pm's own stage span, the F-PMINT-2 coincidence).
//!
//! ## The geometry
//!
//! Init's radix-12 root CNode occupancy is surveyed, not guessed:
//! agents claim `500 + idx*1000`-wide bands, agent-memory untypeds
//! sit at `1040..=1058` (shared/syscall_abi `AGENT_MEM_UNTYPED_SLOTS`),
//! the console band ends below them, the shell's staging band sits at
//! `1340..1434` (the U.20 relocation grown fourteen
//!     slots at U.30's demand 75, three more at U.33's
//!     demand 78, four at U.31+U.32's merged 82, one at U.35's
//!     demand 83, one at the g23+g22-r2-corr merged 84, one at
//!     U.36's trap/getopts demand 85, two at U.38's sed
//!     stream-editor demand 87, four at U.39's text-reshape
//!     merged demand 91, three at U.40's file/stream merged
//!     demand 94 — Re-aim (u40) — the a-urt-corr band at
//! `1065..1128` could not hold the editor's demand 65 in 63 slots;
//! the door's M-U2-1 probe TCB at `944` rides the freed 944..999
//! window), the virtio driver window is 2820, agent-3's contiguous
//! claim is bounded by the vmm stage base at 3888 (the shell window
//! sits below every agent floor — the U8-vintage 3700..3760 it
//! vacated returns to the radix-top free span), and the
//! test-rodata windows (1200/1300) are transient
//! validation slots freed before the spawn sequence runs. The door's
//! endpoint is minted into pm's root at `1059` (the cap the registry
//! publishes as `pm`); the pool holds the surveyed free span at the
//! radix top — `3760..3888` in pm's root CNode — fenced by
//! `INIT_ROOT_SLOTS` (4096) itself, not by a neighbour's slot
//! contract.
//!
//!   * `1059` — the door's own endpoint (pm-root post-extraction;
//!     the init-era door-thread TCB/stack constants at 1060..1064 are
//!     retired — F-PMINT-9);
//!   * `1065..1129` — the U5-vintage pool territory: freed by the U11
//!     relocation, briefly the shell's stage span at `1065..1128`
//!     (a-urt-corr), then surveyed vacant again when U.20's demand
//!     65 didn't fit and the shell moved to `1340..1409`; w13-guest-oom
//!     claimed `1065..1112` of it for the agent-mem pool extension
//!     (the tmpfs band at `1130..1199` beside it is untouched);
//!   * `3760 + i*32` — program `i`'s band: `+0` child root-CNode cap,
//!     `+1` child TCB cap, `+2` the declared anchor base (unconsumed —
//!     claims-free specs mint no anchors, the field keeps the spec
//!     shape uniform), `+3..+32` the staging span.
//!
//! Bounds are honest, never aspirational: `MAX_SPAWNED_PROGRAMS = 4`
//! concurrent programs and a 29-slot stage span (`≤24` PT_LOAD pages +
//! 4 stack + 1 DDENV — `spawn_driver_domain`'s own demand preflight is
//! the belt; the pool's bound is declared, never silent). A 5th RUN
//! takes the typed `pool-exhausted` refusal — the e1000-stub rule:
//! refuse typed, don't die.
//!
//! Why 4 — the U11 bounded raise: the binding budget is NOT the
//! untyped pool — and, per G10's measured disposition (ai/g10-cdt),
//! NOT the kernel's CDT arena either (~484 live nodes sustained under
//! the full fabric, ~10-13 per spawned program — 4 live bands cost
//! ≈52 nodes on ~1,500 of headroom). G10 found the real bound to be
//! this file's own territory: two contiguous bands at 1065..1129
//! fenced by the tmpfs domain band at 1130..1199 — a 3rd band had no
//! surveyed span beside it, within-band growth collides with the door
//! (1059..1064) and the agent-mem untypeds (1040..1058), and widening
//! past the fence meant re-negotiating tmpfs's slot contract — the
//! honest-bound doctrine forbids relocating a live domain's slots.
//! But the pool itself is init's own RUN-time territory — minted
//! per-RUN, a contract with nobody — so the raise relocates the
//! territory, never a domain: 4 × 32 slots at `3760..3888`, the
//! cleanest surveyed ≥128-slot run (the radix-top free span abutting
//! the shell's U8-vintage window — vacated again at U.20, so the
//! span's abutment is the freed 3700..3760 now; the vm-pager's
//! transient init-image window is freed before the spawn sequence
//! runs, the same
//! absent-from-budget rule the agent bands ride). The fence
//! invariant survives stronger: `SPAWN_POOL_LIMIT (3888) ≤
//! next_fence (INIT_ROOT_SLOTS = 4096)` — 208 slots of headroom.
//!
//! Pure geometry — no syscalls, no allocation. The door thread drives
//! `SpawnPool` to mint per-program `DriverDomainSpec` slot sets; the
//! host harness mounts this file by `#[path]` and drives the same
//! bounds.

use veridian_shared::slot_layout::SlotSpan;

/// pm-root slot the spawn door's endpoint is retyped into.
pub const SPAWN_DOOR_EP_SLOT: u64 = 1059;

/// pm-root slot of the sleep endpoint (orch5-time): retyped once at
/// door start, READ-only copies are minted into every spawned program
/// at `DOMAIN_PROGRAM_TIMER_SLOT`. 1060 is one of the retired door
/// constants (F-PMINT-9) -- vacant in pm's root.
pub const PM_TIMER_EP_SLOT: u64 = 1060;

/// pm-root slot of the door's retired tid-liveness probe — a scratch
/// TCB the door once retyped at arm (M-U2-1), retired at
/// corr/probe-death-siblings (F-AVS-1 sibling): the R|W|G scratch's
/// `SYS_TCB_BIND_THREAD` fails every foreign tid on AUTHORITY, never
/// on death. The slot stays reserved — retired, not free. 944 sits
/// inside the shell's U8-freed staging window
/// (944..999, vacant since the 3700..3760 relocation; the
/// service-tail anchors at 940..943 are minted but the window is
/// surveyed free).
/// (944..999, vacant since the U.8-vintage 3700..3760 relocation —
/// the service-tail anchors at 940..943 are minted but the window
/// is surveyed free; the shell window itself moved again at U.20
/// to the band above the transient rodata — 1340..1405,
/// extended to 1340..1409 at a-shell-corr's demand 69,
/// then 1340..1410 at U.29's demand 70,
/// then 1340..1415 at U.30's demand 75,
/// then 1340..1418 at U.33's demand 78, then 1340..1422
/// at the U.31+U.33 merged demand 80, then 1340..1423
/// at U.35's demand 83, then 1340..1424 at the
/// g23+g22-r2-corr merged demand 84, then 1340..1425
/// at U.36's trap/getopts demand 85, then 1340..1427
/// at U.38's sed stream-editor demand 87, then 1340..1431
/// at U.39's text-reshape merged demand 91, then 1340..1434
/// at U.40's file/stream merged demand 94).
pub const SPAWN_DOOR_PROBE_TCB_SLOT: u64 = 944;

/// First pm-root slot of the spawned-program pool — the U11
/// relocation: the surveyed free span at the radix top, abutting
/// the shell's U8-vintage staging window (3700..3760 — vacated
/// again at U.20 and returned to the free span). The old territory
/// `1065..1129` was re-surveyed for the shell's U.20 window and
/// stayed vacant until w13-guest-oom claimed `1065..1112` for the
/// agent-mem pool extension (a slot short of the demand — the
/// 1340..1409 band above the transient rodata windows owns it; the
/// window is now
/// 1340..1423 at U.35's demand 83, then
/// 1340..1424 at the g23+g22-r2-corr merged demand 84, then
/// 1340..1425 at U.36's trap/getopts demand 85, then
/// 1340..1427 at U.38's sed stream-editor demand 87, then
/// 1340..1431 at U.39's text-reshape merged demand 91, then
/// 1340..1434 at U.40's file/stream merged demand 94).
pub const SPAWN_POOL_BASE: u64 = 3760;
/// Concurrent spawned programs the pool holds — the U11 bounded
/// raise: 4 bands. The declared bound is the band territory — 4 × 32
/// slots in the surveyed free span; the fence is the radix top
/// itself (`INIT_ROOT_SLOTS = 4096`), `pool_limit ≤ next_fence`
/// preserved with 208 slots of headroom. The CDT arena is NOT the
/// bound — G10 measured ~24-27% used under the full fabric, ~10-13
/// nodes per program.
pub const MAX_SPAWNED_PROGRAMS: usize = 4;
/// pm-root slots reserved per program band.
pub const PROGRAM_BAND_STRIDE: u64 = 32;
/// One-past-the-last pool slot — `3888`, 208 slots below the radix
/// top (`INIT_ROOT_SLOTS = 4096` — the fence is structural, not a
/// live domain's contract).
pub const SPAWN_POOL_LIMIT: u64 =
    SPAWN_POOL_BASE + MAX_SPAWNED_PROGRAMS as u64 * PROGRAM_BAND_STRIDE;
/// Stage-span slots inside one program band — `elf_pages + 5`
/// (4 stack + 1 DDENV) must fit: a program past 24 PT_LOAD pages is
/// the typed `program-too-large` refusal.
pub const SPAWNED_STAGE_SLOTS: u64 = 29;

/// One program's declared pm-root band — the fields a runtime-built
/// `DriverDomainSpec` carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProgramBand {
    /// pm-root slot holding the child root-CNode cap.
    pub cnode_slot: u64,
    /// pm-root slot holding the child TCB cap.
    pub tcb_slot: u64,
    /// Declared claim-anchor base — claims-free specs mint none; the
    /// slot is reserved so the band shape stays uniform.
    pub anchor_base: u64,
    /// The staging span the ELF/stack/DDENV frames consume.
    pub stage_span: SlotSpan,
}

/// Program `index`'s band inside the pool — `index <
/// MAX_SPAWNED_PROGRAMS`. Every slot lands inside
/// `[SPAWN_POOL_BASE, SPAWN_POOL_LIMIT)`.
pub const fn program_band(index: u64) -> ProgramBand {
    let base = SPAWN_POOL_BASE + index * PROGRAM_BAND_STRIDE;
    ProgramBand {
        cnode_slot: base,
        tcb_slot: base + 1,
        anchor_base: base + 2,
        stage_span: SlotSpan {
            base: base + 3,
            limit: base + 3 + SPAWNED_STAGE_SLOTS,
        },
    }
}

/// The pool band a recorded `band_base` anchors — a spawned program's
/// proc row carries `band.cnode_slot`, so the anchor maps to a band
/// iff it sits exactly on a band's cnode slot. Any other anchor — a
/// service row's boot span, a stage span, a non-band slot — is `None`:
/// the door's `not-spawned` ruling (R-U-3; KILL kills spawned
/// programs only). Stale bands are caught by `pool.is_used`, not here.
pub const fn band_index_of(band_base: u64) -> Option<usize> {
    if band_base < SPAWN_POOL_BASE || band_base >= SPAWN_POOL_LIMIT {
        return None;
    }
    let off = band_base - SPAWN_POOL_BASE;
    if off % PROGRAM_BAND_STRIDE != 0 {
        return None;
    }
    Some((off / PROGRAM_BAND_STRIDE) as usize)
}

/// The typed refusal the pool reports — v1's whole lattice is
/// exhaustion (acquire on a full pool). `release` serves exactly
/// three paths: the failed-spawn rollback (unwind already reclaimed
/// the objects), the lazy sweep's dead-band reap (U-rev M-U-1b —
/// the liveness probe fails only after the exit path's reaper
/// erased the thread, so the band's objects are inert before
/// release), and KILL's live teardown (the domain's TCB_DELETE
/// succeeded first — the band's objects are revoked before the band
/// rejoins). An arbitrary live band is still never released — the
/// callers delete or probe-dead first, always.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PoolRefusal {
    /// No free program band.
    Exhausted,
}

/// The allocator — `used[i]` marks band `i` live. Single-accessor:
/// the door thread is the only post-boot writer, so no locking
/// machinery is declared (the same serialization the boot-time slot
/// map already relies on).
pub struct SpawnPool {
    used: [bool; MAX_SPAWNED_PROGRAMS],
    /// The spawned thread's tid per band — recorded at RUN success
    /// from `SYS_TCB_CREATE`'s return, cleared on every release. The
    /// pm door's caller-class gate (M-U2-3) reads this map: a caller
    /// whose kernel-delivered `sender_tid` is a live band's tid is a
    /// spawned program. The mark is unforgeable — `sender_tid` is
    /// kernel-written into the delivered message and cap-carried
    /// badges were proven forgeable (any IPC-transferable cap holds
    /// GRANT, and GRANT is re-mintable — a badge minted onto a cap a
    /// domain hands to you can always be minted away).
    tids: [u64; MAX_SPAWNED_PROGRAMS],
    live: usize,
}

impl SpawnPool {
    pub const fn new() -> Self {
        Self {
            used: [false; MAX_SPAWNED_PROGRAMS],
            tids: [0; MAX_SPAWNED_PROGRAMS],
            live: 0,
        }
    }

    /// Number of live program bands.
    pub fn live(&self) -> usize {
        self.live
    }

    /// Whether band `index` is live.
    pub fn is_used(&self, index: usize) -> bool {
        index < MAX_SPAWNED_PROGRAMS && self.used[index]
    }

    /// Acquire a free program band — the typed `Exhausted` refusal on
    /// a full pool, never a silent failure.
    pub fn acquire(&mut self) -> Result<usize, PoolRefusal> {
        for i in 0..MAX_SPAWNED_PROGRAMS {
            if !self.used[i] {
                self.used[i] = true;
                self.live += 1;
                return Ok(i);
            }
        }
        Err(PoolRefusal::Exhausted)
    }

    /// Return band `index` — the failed-spawn rollback path (a
    /// `spawn_driver_domain` refusal already unwound its objects; the
    /// band rejoins the pool), the sweep's dead-band reap (the
    /// domain's TCB no longer resolves — its objects were revoked
    /// door-side first), and KILL's live teardown (TCB_DELETE
    /// succeeded, then the band's slots were revoked). Releasing a
    /// live program's band is still not an operation — every caller
    /// proves dead-or-deleted before calling this.
    pub fn release(&mut self, index: usize) {
        if index < MAX_SPAWNED_PROGRAMS && self.used[index] {
            self.used[index] = false;
            self.tids[index] = 0;
            self.live -= 1;
        }
    }

    /// Record the spawned thread's tid on band `index` (RUN's only
    /// recording path — the `SYS_TCB_CREATE` return the door got).
    /// corr/pm-internals-r1 (F-PMINT-6): a free band refuses the
    /// write — `used[index]` is asserted, so a tid can never be
    /// bound onto a band the pool does not hold (the caller-class
    /// gate reads this map; a tid on a free band would name the
    /// band's NEXT occupant).
    pub fn record_tid(&mut self, index: usize, tid: u64) {
        if index < MAX_SPAWNED_PROGRAMS && self.used[index] {
            self.tids[index] = tid;
        }
    }

    /// Whether `tid` is a live band's spawned thread — the caller
    /// class the pm door gates RUN/KILL/BUDGET on (M-U2-3). A
    /// released band's zeroed tid can never collide with a real tid
    /// (tids start at 1 and never reuse).
    pub fn tid_is_spawned(&self, tid: u64) -> bool {
        tid != 0 && self.tids.iter().any(|&t| t == tid)
    }

    /// The spawned thread's tid recorded on band `index` — 0 on a
    /// released/unrecorded band. KILL's victim-identity check once
    /// probed it (a-i1-corr/A-I1-1) — retired at
    /// corr/probe-death-siblings: tid↔index is fixed for a thread's
    /// lifetime and nothing rebinds a band TCB, so the stale-binding
    /// state is unconstructible without a probe.
    pub fn band_tid(&self, index: usize) -> u64 {
        if index < MAX_SPAWNED_PROGRAMS {
            self.tids[index]
        } else {
            0
        }
    }
}

/// corr/door-3-l1 (L-D3R-1): a word the door's BUDGET pull stages is
/// pull-safe iff it is not a bare `SPAWN_OP_DONE`/`SPAWN_OP_ERR` and
/// sits below the kernel lapse band — the same derived-from-constants
/// ruling `decode_name` applies to minted name fields.
const fn budget_word_pull_safe(w: u64) -> bool {
    w != veridian_shared::spawn_contract::SPAWN_OP_DONE
        && w != veridian_shared::spawn_contract::SPAWN_OP_ERR
        && !veridian_shared::syscall_abi::is_lapse_word(w)
}

/// corr/door-3-l2 (L-D3L1-1): the BUDGET pull's totals row as ONE
/// shared enumerator — `Pull::arm_budget` stages its totals literal
/// from this fn and the compile-time proof below sweeps the same fn,
/// so the staged set and the swept set are a single list by
/// construction. `live` is the pool's live-band count (bounded
/// `0..=MAX_SPAWNED_PROGRAMS` — `acquire` never exceeds it).
pub const fn budget_totals_words(live: u64) -> [u64; 6] {
    [
        MAX_SPAWNED_PROGRAMS as u64,
        live,
        PROGRAM_BAND_STRIDE,
        SPAWNED_STAGE_SLOTS,
        SPAWN_POOL_BASE,
        SPAWN_POOL_LIMIT,
    ]
}

/// corr/door-3-l2 (L-D3L1-1): the BUDGET pull's per-band row — the
/// same single-enumerator contract as `budget_totals_words`. `i` is
/// the band index (`< MAX_SPAWNED_PROGRAMS`), `used` the band's
/// `is_used()` flag staged as {0,1}.
pub const fn budget_row_words(i: u64, used: bool) -> [u64; 6] {
    let band = program_band(i);
    [
        i,
        used as u64,
        band.cnode_slot,
        band.tcb_slot,
        band.stage_span.base,
        band.stage_span.limit,
    ]
}

// corr/door-3-l1 (L-D3R-1): the BUDGET pull stages raw slot numbers
// with no mint gate, so prove at compile time that every word
// `Pull::arm_budget` can stage is pull-sentinel-free — a future
// pool-layout change that mints a stream-control word fails the
// build instead of silently re-opening F-DOOR2-3.
// corr/door-3-l2 (L-D3L1-1): the sweep consumes the SAME const-fn
// enumerators `arm_budget` stages from — `budget_totals_words` at
// every reachable `live()` ∈ 0..=MAX (which also covers the MAX word
// itself and every band index/is_used value) and `budget_row_words`
// at every (band, used) ∈ MAX × {0,1} — so a word added to either
// row shape is swept automatically instead of escaping a parallel
// second list maintained in another file.
const _: () = {
    let mut l = 0u64;
    while l <= MAX_SPAWNED_PROGRAMS as u64 {
        let totals = budget_totals_words(l);
        let mut t = 0;
        while t < totals.len() {
            assert!(budget_word_pull_safe(totals[t]));
            t += 1;
        }
        l += 1;
    }
    let mut i = 0u64;
    while i < MAX_SPAWNED_PROGRAMS as u64 {
        let mut u = 0;
        while u < 2 {
            let row = budget_row_words(i, u == 1);
            let mut j = 0;
            while j < row.len() {
                assert!(budget_word_pull_safe(row[j]));
                j += 1;
            }
            u += 1;
        }
        i += 1;
    }
};
