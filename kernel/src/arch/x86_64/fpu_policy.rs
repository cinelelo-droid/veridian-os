//! C6 follow-ups — pure (asm-free) lazy-FPU policy.
//!
//! Everything here is plain integer/byte logic so the host crate
//! (`kernel/tests/r01a-host`) can `#[path]`-mount it verbatim and pin the
//! decisions the `#NM` handler and the eager-save path take. The
//! instructions themselves (XSAVE/XRSTOR/FXSAVE, CPUID, XGETBV) stay in
//! `context.rs`.
//!
//! Two leaks this module closes:
//!
//! 1. **Owner identity is (slot, generation), not slot.** `CoreQueue::
//!    fpu_owner` used to name a bare scheduler slot index. Scheduler slots
//!    are recycled (`alloc_slot`) and `delete_thread` never touched any
//!    core's `fpu_owner`, so a NEW thread created in a dead owner's slot
//!    hit `last_owner == Some(current)` on its first `#NM` and skipped both
//!    the save and the restore/init: it ran on the dead thread's live
//!    x87/SSE/AVX registers (cross-process SIMD state leak). A different
//!    thread trapping on that core would likewise XSAVE the dead thread's
//!    registers into the recycled slot's NEW occupant (corrupting its saved
//!    state). The generation stamp (`Tcb::generation`, unique per
//!    `Tcb::new`) makes the stale record self-invalidating with no
//!    cross-core sweep and no new lock ordering.
//!
//! 2. **First use loads a full init image instead of `fninit`.** `fninit`
//!    resets only x87 control/status; XMM0-15 and the YMM upper halves keep
//!    the previous owner's values, so every never-used-FPU thread's first
//!    `#NM` exposed the previous owner's vector registers. The handler now
//!    writes `write_init_image` into the TCB buffer and restores it: XRSTOR
//!    with `XSTATE_BV = 0` puts every enabled component in its architectural
//!    init state (XMM/YMM zeroed) and loads MXCSR from the image; FXRSTOR
//!    of the same 512-byte legacy region zeroes XMM and loads FCW/MXCSR.
//!    The same reset runs when a live TCB is re-configured for a new image
//!    (`configure_user_thread` clears `fpu_init`), even though its
//!    (slot, generation) identity — and possibly its core ownership — is
//!    unchanged.

/// x87 FCW after FNINIT (all exceptions masked, 64-bit precision, RN).
pub const FCW_INIT: u16 = 0x037F;
/// MXCSR power-on value (all SIMD exceptions masked, round to nearest).
pub const MXCSR_INIT: u32 = 0x1F80;
/// Byte offset of MXCSR in the FXSAVE/XSAVE legacy region.
pub const MXCSR_OFFSET: usize = 24;
/// Byte offset of the XSAVE header (XSTATE_BV at +0, XCOMP_BV at +8).
pub const XSAVE_HEADER_OFFSET: usize = 512;
/// Size of the XSAVE header.
pub const XSAVE_HEADER_BYTES: usize = 64;
/// Bytes of the buffer that `write_init_image` defines (legacy + header).
pub const INIT_IMAGE_BYTES: usize = XSAVE_HEADER_OFFSET + XSAVE_HEADER_BYTES;

/// Write the architectural FPU/SIMD init image into the first
/// `INIT_IMAGE_BYTES` of a (64-byte aligned) XSAVE/FXSAVE buffer.
///
/// Legacy region: FCW = 0x037F, abridged FTW = 0 (all empty), MXCSR =
/// 0x1F80, every ST/XMM register zero. Header: XSTATE_BV = 0 and
/// XCOMP_BV = 0 (standard form), reserved bytes zero — so a standard-form
/// XRSTOR initializes every requested component and FXRSTOR reads the same
/// zeroed registers. Bytes past the header are not read by XRSTOR when
/// `XSTATE_BV = 0` and are left untouched.
pub fn write_init_image(buf: &mut [u8]) {
    assert!(buf.len() >= INIT_IMAGE_BYTES, "FPU buffer smaller than init image");
    for b in &mut buf[..INIT_IMAGE_BYTES] {
        *b = 0;
    }
    buf[0..2].copy_from_slice(&FCW_INIT.to_le_bytes());
    buf[MXCSR_OFFSET..MXCSR_OFFSET + 4].copy_from_slice(&MXCSR_INIT.to_le_bytes());
}

/// Identity of the thread whose state is live in a core's FPU registers.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct FpuOwner {
    pub idx: usize,
    pub generation: u64,
}

/// What to load into the registers for the trapping thread.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FpuLoad {
    /// The registers already hold this exact thread's live state.
    Keep,
    /// Restore the thread's saved state.
    Restore,
    /// Write the init image into the thread's buffer, then restore it.
    Reset,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct NmPlan {
    /// Owner whose live registers must be saved first. The caller must
    /// still confirm that the slot `idx` currently hosts `generation`
    /// (`owner_save_allowed`) — a recycled slot's new occupant must never
    /// receive a dead thread's registers.
    pub save_last: Option<FpuOwner>,
    pub load: FpuLoad,
}

/// Decide the `#NM` action for `cur` trapping on a core whose recorded
/// owner is `last`. `cur_fpu_init` is the trapping TCB's `fpu_init`.
pub fn nm_plan(last: Option<FpuOwner>, cur: FpuOwner, cur_fpu_init: bool) -> NmPlan {
    if last == Some(cur) && cur_fpu_init {
        return NmPlan { save_last: None, load: FpuLoad::Keep };
    }
    // `last == Some(cur)` with `fpu_init == false`: the live registers are
    // this TCB's previous image (re-configured) — discard them, never save.
    let save_last = match last {
        Some(owner) if owner != cur => Some(owner),
        _ => None,
    };
    let load = if cur_fpu_init { FpuLoad::Restore } else { FpuLoad::Reset };
    NmPlan { save_last, load }
}

/// May the live registers of `owner` be saved into the TCB that slot
/// `owner.idx` currently hosts (generation `slot_generation`, `None` for
/// an empty slot)?
pub fn owner_save_allowed(owner: FpuOwner, slot_generation: Option<u64>) -> bool {
    slot_generation == Some(owner.generation)
}

/// Eager-save (`ensure_fpu_saved`) verdict for thread `(idx, generation)`
/// against a core's recorded owner.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum EagerSave {
    /// The thread does not own this core's registers: nothing to save.
    NotOwner,
    /// The record names this slot under a dead generation: drop the
    /// record (its registers belong to nobody) and report nothing to save.
    StaleRecord,
    /// The thread owns the registers: save them.
    Owner,
}

pub fn eager_save_verdict(owner: Option<FpuOwner>, idx: usize, generation: u64) -> EagerSave {
    match owner {
        Some(o) if o.idx == idx && o.generation == generation => EagerSave::Owner,
        Some(o) if o.idx == idx => EagerSave::StaleRecord,
        _ => EagerSave::NotOwner,
    }
}

// ─── per-core XSAVE mask / size cache ───────────────────────────────────
//
// `fpu_save`/`fpu_restore` used to run CPUID.1 + a CR4 read + XGETBV on
// every save/restore (CPUID is serializing and a VM exit under a
// hypervisor). XCR0 is written once per core in `init_fpu` and never
// again, so the decision is cached per core. Encoding of one cache word:

/// No cached decision yet (slow path, then populate).
pub const XCACHE_EMPTY: u64 = 0;
/// The CPU has no XSAVE: use FXSAVE/FXRSTOR. XCR0 bit 63 is reserved, so
/// `u64::MAX` can never be a real XCR0 value.
pub const XCACHE_FXSAVE: u64 = u64::MAX;

/// Result of the uncached probe.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum XsaveProbe {
    /// CPUID.1:ECX.XSAVE = 0 — a fixed CPU property: cacheable.
    NoXsave,
    /// XSAVE supported but CR4.OSXSAVE not yet set on this core (before or
    /// inside `init_fpu`): use FXSAVE now, but do NOT cache — XCR0 is about
    /// to change.
    NotEnabledYet,
    /// OSXSAVE set: XCR0 is final for this core. `size` is
    /// CPUID.(EAX=0Dh,ECX=0):EBX, the XSAVE area size for that XCR0.
    Enabled { mask: u64, size: u32 },
}

/// Cache word to store for a probe result (`None` = do not cache).
pub fn xcache_word(probe: XsaveProbe) -> Option<u64> {
    match probe {
        XsaveProbe::NoXsave => Some(XCACHE_FXSAVE),
        XsaveProbe::NotEnabledYet => None,
        XsaveProbe::Enabled { mask, .. } => {
            // XCR0.x87 is architecturally always 1, so a valid mask is
            // never 0 (EMPTY) and never u64::MAX (bit 63 reserved).
            if mask == XCACHE_EMPTY || mask == XCACHE_FXSAVE {
                None
            } else {
                Some(mask)
            }
        }
    }
}

/// Decode a cache word: `None` = miss, `Some(None)` = FXSAVE,
/// `Some(Some(mask))` = XSAVE with `mask`.
pub fn xcache_decode(word: u64) -> Option<Option<u64>> {
    match word {
        XCACHE_EMPTY => None,
        XCACHE_FXSAVE => Some(None),
        mask => Some(Some(mask)),
    }
}

/// Does an XSAVE area of `size` bytes fit the per-TCB buffer?
pub fn xsave_size_fits(size: u32, buffer_bytes: usize) -> bool {
    (size as usize) <= buffer_bytes
}
