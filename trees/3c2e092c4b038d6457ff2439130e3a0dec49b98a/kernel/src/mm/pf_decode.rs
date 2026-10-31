//! # #PF reason decode (LANE-09 r4) — the "why did my program die"
//! classifier.
//!
//! `park_unhandled_user_thread` turns an unrouteable ring-3 exception
//! into a parked `ThreadState::Faulted`, and until now the only serial
//! line said `fault vector=14 rip=.. fault_addr=..` — the raw #PF error
//! code left the operator to decode P/W/U/I-D bits by hand. This module
//! is the decode: error-code bits + fault address + live user RSP + the
//! faulting VSpace's effective leaf permissions → one honest cause
//! string.
//!
//! Pure and dependency-free so `kernel/tests/r01a-host` mounts it by
//! `#[path]` verbatim — the same `classify` the kernel runs is the code
//! the unit tests drive.
//!
//! ## What's decidable from what
//!
//! The error code alone splits the space four ways (present/absent ×
//! read/write/fetch), but two refinements need outside data:
//!
//!   * **guard-page hit (below stack)** — a not-present access has no
//!     leaf; the underflow signature is *spatial*: within
//!     `STACK_PROXIMITY` of the live user RSP (the lane-01 shell death:
//!     `fault_addr == rsp`, 0x28 bytes past a 4 KiB auto-provisioned
//!     stack), or sitting in the unmapped page directly below a live
//!     user mapping — the de-facto guard band under a fixed-size stack
//!     the loader maps (`stack_top - stack_pages*4096`, nothing mapped
//!     beneath).
//!   * **write-to-RO vs supervisor page** — P=1 says "protection" but
//!     not which rule fired; the walked leaf's folded U/S and R/W bits
//!     separate "wrote a read-only user page" from "touched a kernel
//!     page" — the VMM supplies it via `PageTableManager::effective_perms`.
//!
//! Everything the classifier cannot prove stays labelled as what the
//! hardware reported — `PresentProtection`/`ProtectionUnwalked` are
//! honest residue classes, never guessed causes.

/// Highest canonical user virtual address in 48-bit VA mode — mirror of
/// `mm::user_range::USER_CANONICAL_TOP` (kept local so this file stays
/// mountable without that module; a host test pins the equality).
pub const USER_CANONICAL_TOP: u64 = 0x0000_7FFF_FFFF_FFFF;

/// #PF error-code bits (Intel SDM Vol. 3A, "Page-Fault Exception").
pub const PF_ERR_PRESENT: u64 = 1 << 0; // P: leaf existed; protection, not absent
pub const PF_ERR_WRITE: u64 = 1 << 1; // W: the access was a write
pub const PF_ERR_USER: u64 = 1 << 2; // U/S: CPL=3 at fault time
pub const PF_ERR_RSVD: u64 = 1 << 3; // a walked PTE had a reserved bit set
pub const PF_ERR_IFETCH: u64 = 1 << 4; // I/D: the access was an instruction fetch
pub const PF_ERR_PK: u64 = 1 << 5; // protection-key (PKU) violation
pub const PF_ERR_SGX: u64 = 1 << 15; // SGX EPCM violation

/// Stack-proximity window: a not-present access this close to the live
/// user RSP is treated as stack-class. One page catches a `push`-into-
/// band (`fault_addr == rsp - 8`, faults are pre-instruction so the
/// frame's RSP is still the pre-push value); two pages catches a
/// `sub rsp, N; mov [rsp]` that landed mid-band, plus reads at or
/// slightly above a descended RSP. Wider windows would start absorbing
/// unrelated near-stack unmapped writes; narrower misses the
/// large-frame case the lane-06 doc bounds at ~47 KiB for kernel frames
/// (user frames are far smaller in practice).
pub const STACK_PROXIMITY: u64 = 0x2000;

/// Effective permissions of the faulting address's *leaf* mapping under
/// the CR3 that was live at fault time. `USER`/`WRITABLE` are folded
/// across every walked level (a supervisor or read-only level denies
/// the leaf); `executable` is false when ANY walked level carries NX.
/// `None` as a `classify` input means the VMM walk found no present
/// leaf — expected when P=0, suspicious when P=1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PfLeaf {
    pub user: bool,
    pub writable: bool,
    pub executable: bool,
}

impl PfLeaf {
    /// Fold helper for the VMM side: permissions visible to ring 3.
    pub const USER_RW_X: Self = Self {
        user: true,
        writable: true,
        executable: true,
    };
}

/// The decoded cause — one variant per printed reason. Keep payload-free:
/// the park path maps straight to `cause_str`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PfCause {
    /// P + W + folded leaf says user-but-not-writable: the classical
    /// "write to read-only page" (text page, shared RO mapping).
    WriteToReadOnly,
    /// P + W + leaf supervisor-only: user code wrote a kernel page.
    SupervisorWrite,
    /// P + R + leaf supervisor-only: user code read a kernel page
    /// (U/S violation — e.g. reading a supervisor data page).
    SupervisorRead,
    /// I/D + P + leaf executable (or unwalked): fetch from an NX page.
    ExecNx,
    /// I/D + P + leaf supervisor-only: tried to run a kernel page.
    SupervisorFetch,
    /// I/D + !P: jump/call into an unmapped VA (wild function pointer,
    /// `ret` with a corrupted stack).
    FetchUnmapped,
    /// !P + access within `STACK_PROXIMITY` of the live user RSP:
    /// underflow into the unmapped band below a fixed stack — the
    /// guard-page-hit signature.
    StackUnderflow,
    /// !P + the page directly above the fault page IS a live user
    /// mapping: the fault sits in the slot a guard band occupies —
    /// the same signature with RSP far away (a wild write can land
    /// here too, so the string says "probable" class).
    BelowMappingGuard,
    /// !P + W, none of the above matched.
    UnmappedWrite,
    /// !P + R, none of the above matched.
    UnmappedRead,
    /// !P and `fault_addr` is outside the user canonical half — a user
    /// access to a kernel-half or non-canonical VA (the P bit says
    /// nothing about that half, but the VA class is unambiguous).
    NonCanonical,
    /// P=1 yet the leaf claims the access was legal — a genuine
    /// protection fault the decode cannot specialize (e.g. an upper-
    /// level U/S violation the leaf fold could not attribute, or
    /// access-type/dirty emulation). Honest residue, not a guess.
    PresentProtection,
    /// P=1 but the VMM walk found no present leaf — the faulting CR3
    /// and the walked root drifted (e.g. mid-teardown). Honest
    /// residue: the CPU says "protection", the walk says "nothing
    /// there".
    ProtectionUnwalked,
    /// RSVD bit — a walked PTE carried a reserved bit: page-table
    /// corruption, never a program-level cause.
    ReservedBit,
    /// PK bit — protection-key (PKU) violation.
    ProtectionKey,
    /// SGX bit — EPCM violation (not reachable on QEMU/TCG, listed for
    /// completeness of the hardware contract).
    SgxViolation,
}

impl PfCause {
    /// One-line cause for the `[FAULT]` park print — deliberately
    /// static (no allocation on the exception path).
    pub fn as_str(self) -> &'static str {
        match self {
            PfCause::WriteToReadOnly => "write to read-only page",
            PfCause::SupervisorWrite => "user write to supervisor-only page",
            PfCause::SupervisorRead => "user read of supervisor-only page",
            PfCause::ExecNx => "exec-NX violation (fetch from non-exec page)",
            PfCause::SupervisorFetch => "user fetch of supervisor-only page",
            PfCause::FetchUnmapped => "instruction fetch from unmapped VA",
            PfCause::StackUnderflow => {
                "stack underflow (unmapped access within 8KiB of live rsp)"
            }
            PfCause::BelowMappingGuard => {
                "guard-page hit (unmapped access directly below a live mapping)"
            }
            PfCause::UnmappedWrite => "write to unmapped VA",
            PfCause::UnmappedRead => "read of unmapped VA",
            PfCause::NonCanonical => "access to kernel-half/non-canonical VA",
            PfCause::PresentProtection => "present-page protection fault",
            PfCause::ProtectionUnwalked => "protection fault (leaf not re-walkable)",
            PfCause::ReservedBit => "reserved PTE bit set (page-table corruption)",
            PfCause::ProtectionKey => "protection-key (PKU) violation",
            PfCause::SgxViolation => "SGX/EPCM violation",
        }
    }
}

/// `true` when `addr` is within `STACK_PROXIMITY` of the live user
/// `rsp` — the underflow signature. `rsp == 0` disables the rule (a
/// fault with no meaningful stack pointer must not turn every near-null
/// access into "stack underflow"); `addr` must sit in the user half, so
/// a kernel-half VA can never alias the window.
fn rsp_proximate(fault_addr: u64, rsp: u64) -> bool {
    if rsp == 0 || rsp > USER_CANONICAL_TOP || fault_addr > USER_CANONICAL_TOP {
        return false;
    }
    fault_addr.abs_diff(rsp) <= STACK_PROXIMITY
}

/// Decode a #PF from its hardware evidence.
///
/// * `err` — the vector-14 error code (P/W/U-S/RSVD/I-D/PK/SGX bits).
/// * `fault_addr` — CR2.
/// * `rsp` — the frame's saved user RSP (pre-instruction value).
/// * `leaf` — folded effective perms of `fault_addr`'s leaf under the
///   faulting CR3, `None` when unwalked/not-present.
/// * `above` — same fold for the page ABOVE the fault page (`None` when
///   that page is unmapped); only consulted for the below-mapping guard
///   class, and required to be a *user* mapping so a kernel-half
///   neighbour can never fabricate a "guard" reading.
pub fn classify(
    err: u64,
    fault_addr: u64,
    rsp: u64,
    leaf: Option<PfLeaf>,
    above: Option<PfLeaf>,
) -> PfCause {
    // Reserved-bit and micro-arcitecture classes outrank everything:
    // they describe the page tables, not the access.
    if err & PF_ERR_RSVD != 0 {
        return PfCause::ReservedBit;
    }
    if err & PF_ERR_PK != 0 {
        return PfCause::ProtectionKey;
    }
    if err & PF_ERR_SGX != 0 {
        return PfCause::SgxViolation;
    }

    let present = err & PF_ERR_PRESENT != 0;
    let write = err & PF_ERR_WRITE != 0;
    let fetch = err & PF_ERR_IFETCH != 0;

    if fetch {
        if !present {
            return PfCause::FetchUnmapped;
        }
        return match leaf {
            Some(l) if !l.user => PfCause::SupervisorFetch,
            // P=1 on an instruction fetch IS the NX verdict — the leaf
            // is only consulted for the supervisor refinement.
            _ => PfCause::ExecNx,
        };
    }

    if !present {
        if fault_addr > USER_CANONICAL_TOP {
            return PfCause::NonCanonical;
        }
        if rsp_proximate(fault_addr, rsp) {
            return PfCause::StackUnderflow;
        }
        if let Some(a) = above {
            if a.user {
                return PfCause::BelowMappingGuard;
            }
        }
        return if write {
            PfCause::UnmappedWrite
        } else {
            PfCause::UnmappedRead
        };
    }

    // P=1, data access: the leaf fold disambiguates the protection rule.
    match leaf {
        Some(l) if !l.user => {
            if write {
                PfCause::SupervisorWrite
            } else {
                PfCause::SupervisorRead
            }
        }
        Some(l) if write && !l.writable => PfCause::WriteToReadOnly,
        Some(_) => PfCause::PresentProtection,
        None => PfCause::ProtectionUnwalked,
    }
}

/// Human name for the parked vector — non-#PF exceptions get no reason
/// decode, but the park line still names the trap the user program hit.
pub fn vector_name(vector: u64) -> &'static str {
    match vector {
        0 => "#DE divide-error",
        1 => "#DB debug",
        2 => "NMI",
        3 => "#BP breakpoint",
        4 => "#OF overflow",
        5 => "#BR bound-range",
        6 => "#UD invalid-opcode",
        7 => "#NM device-not-available",
        8 => "#DF double-fault",
        10 => "#TS invalid-tss",
        11 => "#NP segment-not-present",
        12 => "#SS stack-segment",
        13 => "#GP general-protection",
        14 => "#PF page-fault",
        16 => "#MF x87-fp",
        17 => "#AC alignment-check",
        18 => "#MC machine-check",
        19 => "#XM simd-fp",
        20 => "#VE virtualization",
        21 => "#CP control-protection",
        _ => "exception",
    }
}
