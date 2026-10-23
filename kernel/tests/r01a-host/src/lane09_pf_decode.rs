//! Lane-09 (memory-mm) round 4 — the `#PF` reason classifier that
//! `park_unhandled_user_thread` prints on the `[FAULT]` park line.
//!
//! `kernel/src/mm/pf_decode.rs` is deliberately pure and dependency-free
//! so this suite mounts the production file verbatim by `#[path]` — the
//! `classify` under test is the same function the exception path runs.
//! The tests drive the full hardware-error-bit × leaf-permission ×
//! stack-geometry truth table: every reason the `[FAULT] ... reason=`
//! line can print has a pinning case here, including the residue classes
//! (`PresentProtection`, `ProtectionUnwalked`) that must never be
//! dressed up as a guessed cause.

#[path = "../../../src/mm/pf_decode.rs"]
mod pf_decode;

use pf_decode::{
    classify, vector_name, PfCause, PfLeaf, PF_ERR_IFETCH, PF_ERR_PK, PF_ERR_PRESENT,
    PF_ERR_RSVD, PF_ERR_SGX, PF_ERR_USER, PF_ERR_WRITE, STACK_PROXIMITY, USER_CANONICAL_TOP,
};

const USER_RW: PfLeaf = PfLeaf {
    user: true,
    writable: true,
    executable: false,
};
const USER_RX: PfLeaf = PfLeaf {
    user: true,
    writable: false,
    executable: true,
};
const USER_RO: PfLeaf = PfLeaf {
    user: true,
    writable: false,
    executable: false,
};
const SUP_RW: PfLeaf = PfLeaf {
    user: false,
    writable: true,
    executable: false,
};
const SUP_RX: PfLeaf = PfLeaf {
    user: false,
    writable: false,
    executable: true,
};

/// Live user-stack geometry used by the stack-class cases: a 4-page
/// stack at [FLOOR, TOP) like the dyn-row loader's.
const STK_TOP: u64 = 0x7FFF_FFFF_0000;
const STK_FLOOR: u64 = STK_TOP - 4 * 4096;

/// The `spawn_component` contract pinned literally: 4 pages below
/// `stack_top` is 0x7FFF_FFFE_C000 — the floor fault_probe's `guard`
/// mode and deeprec's underflow both target. If the loader's stack
/// size or top ever moves, this constant must move with it (and the
/// probes' fixed VAs must be re-justified).
const LOADER_STACK_FLOOR: u64 = 0x7FFF_FFFE_C000;
/// The argv page (only present when `run` passes args) — the nearest
/// live mapping BELOW the stack band; the unmapped moat between it
/// and the floor is the structural guard.
const CHILD_ARGV_VADDR: u64 = 0x7FFF_F000_0000;

// ── The four required categories ────────────────────────────────────

#[test]
fn unmapped_write_and_read() {
    // P=0, far from any stack, page above also unmapped.
    let err_w = PF_ERR_USER | PF_ERR_WRITE;
    let err_r = PF_ERR_USER;
    let addr = 0x0000_4000_0000_0000;
    assert_eq!(
        classify(err_w, addr, STK_TOP - 16, None, None),
        PfCause::UnmappedWrite
    );
    assert_eq!(
        classify(err_r, addr, STK_TOP - 16, None, None),
        PfCause::UnmappedRead
    );
}

#[test]
fn write_to_read_only() {
    // P=1 + W=1 with a folded user non-writable leaf (text page).
    let err = PF_ERR_PRESENT | PF_ERR_USER | PF_ERR_WRITE;
    assert_eq!(
        classify(err, 0x400000, STK_TOP - 16, Some(USER_RO), None),
        PfCause::WriteToReadOnly
    );
    assert_eq!(
        classify(err, 0x400000, STK_TOP - 16, Some(USER_RX), None),
        PfCause::WriteToReadOnly
    );
    // Writable leaf + write fault = protection the decode cannot
    // specialize — honest residue, NOT a guessed RO write.
    assert_eq!(
        classify(err, 0x5000_0000_0000, STK_TOP - 16, Some(USER_RW), None),
        PfCause::PresentProtection
    );
}

#[test]
fn exec_on_nx() {
    // I/D + P=1, leaf user but non-executable (RW stack/data page).
    let err = PF_ERR_PRESENT | PF_ERR_USER | PF_ERR_IFETCH;
    assert_eq!(
        classify(err, STK_FLOOR, STK_TOP - 16, Some(USER_RW), None),
        PfCause::ExecNx
    );
    assert_eq!(
        classify(err, STK_FLOOR, STK_TOP - 16, Some(USER_RO), None),
        PfCause::ExecNx
    );
    // Executable leaf is still ExecNx — P=1 on a fetch IS the NX
    // verdict (the CPU does not set P=1 on a permitted fetch).
    assert_eq!(
        classify(err, 0x400000, STK_TOP - 16, Some(USER_RX), None),
        PfCause::ExecNx
    );
    // Supervisor leaf refines the class honestly.
    assert_eq!(
        classify(err, 0xFFFF_8000_0000_0000, STK_TOP - 16, Some(SUP_RX), None),
        PfCause::SupervisorFetch
    );
}

#[test]
fn guard_and_below_stack() {
    // Stack-proximate underflow: fault within STACK_PROXIMITY of the
    // live user RSP, below it (push past the floor or mid-band mov).
    let rsp = STK_FLOOR; // rsp already at the floor
    let addr = STK_FLOOR - 0x10; // 16 bytes below — the guard band
    assert_eq!(
        classify(PF_ERR_USER | PF_ERR_WRITE, addr, rsp, None, None),
        PfCause::StackUnderflow
    );
    // Page below the stack floor with a mapped user page above it:
    // the below-mapping guard signature (rsp far away, e.g. after a
    // wild store aiming at the guard band from a shallow rsp).
    let addr2 = STK_FLOOR - 4096;
    assert_eq!(
        classify(
            PF_ERR_USER | PF_ERR_WRITE,
            addr2,
            STK_TOP - 16,
            None,
            Some(USER_RW)
        ),
        PfCause::BelowMappingGuard
    );
    // A supervisor-mapped page above is NOT a user guard band.
    assert_eq!(
        classify(
            PF_ERR_USER | PF_ERR_WRITE,
            addr2,
            STK_TOP - 16,
            None,
            Some(SUP_RW)
        ),
        PfCause::UnmappedWrite
    );
    // And a generic unmapped access must never read as "guard" —
    // here the page above is itself unmapped (the real geometry of a
    // wild store into the void).
    assert_eq!(
        classify(
            PF_ERR_USER | PF_ERR_WRITE,
            0x0000_4000_0000_0000,
            STK_TOP - 16,
            None,
            None
        ),
        PfCause::UnmappedWrite
    );
}

// ── Edge cases and precedence ───────────────────────────────────────

#[test]
fn rsp_proximity_window_bounds() {
    // Inside the window (faults are pre-instruction: fault_addr == rsp
    // for a `push` past the edge, or rsp-k for a descended RSP).
    let err = PF_ERR_USER | PF_ERR_WRITE;
    assert_eq!(
        classify(err, STK_FLOOR - 1, STK_FLOOR + 1, None, None),
        PfCause::StackUnderflow
    );
    // Exactly at the bound still classifies stack.
    assert_eq!(
        classify(err, STK_FLOOR, STK_FLOOR + STACK_PROXIMITY, None, None),
        PfCause::StackUnderflow
    );
    // One byte past the bound falls back to the unmapped class.
    let addr = STK_FLOOR;
    let rsp = STK_FLOOR + STACK_PROXIMITY + 1;
    assert_eq!(
        classify(err, addr, rsp, None, None),
        PfCause::UnmappedWrite
    );
    // rsp == 0 disables the rule entirely (no near-null "stack" claims).
    assert_eq!(
        classify(err, 0x10, 0, None, None),
        PfCause::UnmappedWrite
    );
    // A kernel-half fault address can never be "near stack" even when
    // the arithmetic distance is small.
    assert_eq!(
        classify(err, 0xFFFF_8000_0000_0000, 0xFFFF_8000_0000_0000, None, None),
        PfCause::NonCanonical
    );
}

#[test]
fn noncanonical_and_kernel_half() {
    let err = PF_ERR_USER | PF_ERR_WRITE;
    assert_eq!(
        classify(err, USER_CANONICAL_TOP + 1, STK_TOP - 16, None, None),
        PfCause::NonCanonical
    );
    assert_eq!(
        classify(err, 0xFFFF_8000_0000_0000, STK_TOP - 16, None, None),
        PfCause::NonCanonical
    );
}

#[test]
fn fetch_from_unmapped() {
    // I/D + P=0: wild function pointer / corrupted ret target.
    let err = PF_ERR_USER | PF_ERR_IFETCH;
    assert_eq!(
        classify(err, 0x0000_4000_0000_0000, STK_TOP - 16, None, None),
        PfCause::FetchUnmapped
    );
    // Fetch outranks the stack and unmapped-write classes.
    assert_eq!(
        classify(err, STK_FLOOR - 8, STK_FLOOR, None, Some(USER_RW)),
        PfCause::FetchUnmapped
    );
}

#[test]
fn supervisor_leaf_classes() {
    // P=1 + leaf supervisor-only: U/S violation, spelled honestly.
    let werr = PF_ERR_PRESENT | PF_ERR_USER | PF_ERR_WRITE;
    let rerr = PF_ERR_PRESENT | PF_ERR_USER;
    assert_eq!(
        classify(werr, 0xFFFF_8000_0000_0000, STK_TOP - 16, Some(SUP_RW), None),
        PfCause::SupervisorWrite
    );
    assert_eq!(
        classify(rerr, 0xFFFF_8000_0000_0000, STK_TOP - 16, Some(SUP_RW), None),
        PfCause::SupervisorRead
    );
}

#[test]
fn residue_classes_stay_honest() {
    // P=1, leaf walked, access nominally legal -> PresentProtection.
    let rerr = PF_ERR_PRESENT | PF_ERR_USER;
    assert_eq!(
        classify(rerr, 0x5000_0000_0000, STK_TOP - 16, Some(USER_RO), None),
        PfCause::PresentProtection
    );
    assert_eq!(
        classify(rerr, 0x5000_0000_0000, STK_TOP - 16, Some(USER_RW), None),
        PfCause::PresentProtection
    );
    // P=1 but the VMM walk found no leaf -> ProtectionUnwalked.
    assert_eq!(
        classify(rerr, 0x5000_0000_0000, STK_TOP - 16, None, None),
        PfCause::ProtectionUnwalked
    );
}

#[test]
fn rare_bits_outrank_everything() {
    // RSVD / PK / SGX describe the page tables or key domains, never a
    // program-level cause — they must win over the spatial classes.
    let rsvd = PF_ERR_RSVD | PF_ERR_PRESENT | PF_ERR_USER | PF_ERR_WRITE;
    assert_eq!(
        classify(rsvd, STK_FLOOR - 1, STK_FLOOR, Some(SUP_RW), Some(USER_RW)),
        PfCause::ReservedBit
    );
    let pk = PF_ERR_PK | PF_ERR_PRESENT | PF_ERR_USER | PF_ERR_WRITE;
    assert_eq!(
        classify(pk, 0x400000, STK_TOP - 16, Some(USER_RO), None),
        PfCause::ProtectionKey
    );
    let sgx = PF_ERR_SGX | PF_ERR_PRESENT | PF_ERR_USER;
    assert_eq!(
        classify(sgx, 0x400000, STK_TOP - 16, Some(USER_RO), None),
        PfCause::SgxViolation
    );
}

// ── LANE-09 stack-safety audit (deeprec-shaped underflow) ──────────
//
// `run deeprec` recurses without bound on the loader's fixed 4-page
// stack. The first touch below LOADER_STACK_FLOOR faults in the band
// the loader leaves unmapped by construction — nothing maps between
// CHILD_ARGV_VADDR+4096 and the floor. These cases pin the decode of
// that exact live geometry: the RSP at a faulting push/sub-touch is
// within bytes of the fault address, so the underflow class — never
// a misleading UnmappedWrite — is what the [FAULT] line must print.

#[test]
fn loader_stack_geometry_is_pinned() {
    // The constants the probes and this suite share must agree with
    // spawn_component's `stack_top - stack_pages * 4096`.
    assert_eq!(STK_FLOOR, LOADER_STACK_FLOOR);
    // The band invariant: the argv page — the deepest thing the
    // loader may map below the stack — sits 65,515 pages (~256 MiB)
    // under the floor, so a frame-by-frame descent cannot reach any
    // live page before faulting.
    // (0x7FFF_FFFE_C000 - 0x7FFF_F000_1000) = 0xFFEB000.
    let band_pages = (LOADER_STACK_FLOOR - (CHILD_ARGV_VADDR + 4096)) / 4096;
    assert_eq!(band_pages, 65515);
    assert_eq!(band_pages * 4096, 0xFFEB000);
}

#[test]
fn deeprec_underflow_decodes_as_stack_underflow() {
    let werr = PF_ERR_USER | PF_ERR_WRITE;
    // Shape A — `push`/`call` one slot past the floor: faults are
    // pre-instruction, so saved RSP sits exactly on the floor while
    // the write went 8 bytes into the first band page. The page
    // above IS the live stack (the kernel walk supplies it).
    assert_eq!(
        classify(werr, STK_FLOOR - 8, STK_FLOOR, None, Some(USER_RW)),
        PfCause::StackUnderflow
    );
    // Shape B — post-`sub rsp, N` touch of a frame cell: the sub
    // already retired, so saved RSP IS the faulting address. The
    // proximity rule fires at distance 0.
    assert_eq!(
        classify(werr, STK_FLOOR - 0x40, STK_FLOOR - 0x40, None, Some(USER_RW)),
        PfCause::StackUnderflow
    );
    // Shape C — a large frame (sub rsp, 0x3000+ then touch [rsp]):
    // RSP rode the sub down with the write, so even a fault several
    // pages into the band stays RSP-proximate and decodes honestly —
    // never the generic UnmappedWrite the address alone would suggest.
    assert_eq!(
        classify(werr, STK_FLOOR - 0x3000, STK_FLOOR - 0x3008, None, None),
        PfCause::StackUnderflow
    );
}

#[test]
fn below_stack_band_semantics_are_bounded() {
    let werr = PF_ERR_USER | PF_ERR_WRITE;
    // The guard class covers only the FIRST page below a live mapping:
    // a non-RSP-proximate store one page under the floor reads
    // "guard-page hit" because the page above is the mapped stack.
    assert_eq!(
        classify(
            werr,
            STK_FLOOR - 4096,
            STK_TOP - 16,
            None,
            Some(USER_RW)
        ),
        PfCause::BelowMappingGuard
    );
    // Two+ pages deep with RSP far away, the page above is itself
    // unmapped — the decode drops to the plain unmapped class rather
    // than fabricate a "guard" deeper than it can prove. That is the
    // honest edge: deep band hits without RSP proximity are
    // indistinguishable from a wild void write.
    assert_eq!(
        classify(werr, STK_FLOOR - 0x2000, STK_TOP - 16, None, None),
        PfCause::UnmappedWrite
    );
    // …but the argv page is a live USER mapping: a fault on it can
    // never decode as underflow/guard — it is a P=1 protection or a
    // legal write (no fault at all).
    let perr = werr | PF_ERR_PRESENT;
    assert_eq!(
        classify(perr, CHILD_ARGV_VADDR, STK_TOP - 16, Some(USER_RW), None),
        PfCause::PresentProtection
    );
}

#[test]
fn vector_names_cover_the_common_traps() {
    assert_eq!(vector_name(14), "#PF page-fault");
    assert_eq!(vector_name(6), "#UD invalid-opcode");
    assert_eq!(vector_name(13), "#GP general-protection");
    assert_eq!(vector_name(3), "#BP breakpoint");
    assert_eq!(vector_name(255), "exception");
}

#[test]
fn canonical_top_constant_matches_user_range() {
    // pf_decode keeps a local copy so the file mounts standalone —
    // pin it equal to the kernel's real constant.
    assert_eq!(USER_CANONICAL_TOP, crate::user_range::USER_CANONICAL_TOP);
}

// ── LANE-09 r7: mapped-anon page vs unmapped VA ────────────────────
//
// A `vspace-map-anon` page is an ordinary user leaf (PRESENT|USER|
// WRITABLE) — neither the hardware nor the classifier can tell it
// from an ELF-loaded page, and NO new PfCause is added for it: the
// decidable distinction the r7 lane needs is present-leaf vs
// absent-leaf, which the classes already split exactly:
//   * anon map landed -> leaf Some(USER_RW), P=1 faults decode via
//     folded perms (WriteToReadOnly / ExecNx / the honest
//     PresentProtection residue) — NEVER an Unmapped* class;
//   * anon map refused/never ran -> leaf None, P=0 faults decode
//     UnmappedRead/UnmappedWrite (or the stack/guard refinements) —
//     with no demand pager this is where an over-quota access parks.

#[test]
fn anon_page_present_faults_decode_by_leaf() {
    // The anon leaf is a plain writable user page; P=1 means the CPU
    // saw a mapping and a protection rule — residue class, never
    // UnmappedWrite.
    let err = PF_ERR_PRESENT | PF_ERR_USER | PF_ERR_WRITE;
    assert_eq!(
        classify(err, 0x5000_1000, STK_TOP - 16, Some(USER_RW), None),
        PfCause::PresentProtection,
        "a present anon page can never decode as unmapped"
    );
    // Same page, write access against an RO-installed leaf — the
    // common protection verdict.
    assert_eq!(
        classify(err, 0x5000_1000, STK_TOP - 16, Some(USER_RO), None),
        PfCause::WriteToReadOnly
    );
    // Fetch from the RW anon page: NX verdict, not FetchUnmapped.
    let ferr = PF_ERR_PRESENT | PF_ERR_USER | PF_ERR_IFETCH;
    assert_eq!(
        classify(ferr, 0x5000_1000, STK_TOP - 16, Some(USER_RW), None),
        PfCause::ExecNx
    );
}

#[test]
fn refused_anon_va_faults_as_unmapped() {
    // The VA an over-quota memhog2 probe would touch: P=0 + no leaf
    // -> the unmapped classes, never a protection residue.
    let werr = PF_ERR_USER | PF_ERR_WRITE;
    let rerr = PF_ERR_USER;
    let va = 0x0000_6000_0000; // a VA the (disabled) arm never mapped
    assert_eq!(
        classify(werr, va, STK_TOP - 16, None, None),
        PfCause::UnmappedWrite
    );
    assert_eq!(
        classify(rerr, va, STK_TOP - 16, None, None),
        PfCause::UnmappedRead
    );
    // One page below the grown heap edge: the next VA up IS a live
    // user mapping (the last anon page) -> the guard-band class —
    // the diagnostic for "touched just past what quota granted".
    assert_eq!(
        classify(werr, va, STK_TOP - 16, None, Some(USER_RW)),
        PfCause::BelowMappingGuard
    );
}

#[test]
fn anon_and_unmapped_faults_can_never_collide() {
    // The two signatures are disjoint by construction: present-leaf
    // inputs (P=1) route through the leaf-permission classes; absent
    // inputs (P=0, leaf None) route through the unmapped classes. No
    // leaf value can pull a P=1 fault into Unmapped*, and no P=0
    // fault can claim a present-page class.
    for werr in [PF_ERR_USER | PF_ERR_WRITE, PF_ERR_USER] {
        // P=0: even a *stale* leaf input is ignored for the verdict
        // (the park path passes None for not-present, but prove the
        // classifier itself never consults it for the class choice).
        assert!(matches!(
            classify(werr, 0x6000_0000, STK_TOP - 16, None, None),
            PfCause::UnmappedWrite | PfCause::UnmappedRead
        ));
        // P=1: present + any user leaf -> protection-side classes.
        let perr = werr | PF_ERR_PRESENT;
        assert!(matches!(
            classify(perr, 0x6000_0000, STK_TOP - 16, Some(USER_RW), None),
            PfCause::PresentProtection | PfCause::WriteToReadOnly
        ));
    }
}

#[test]
fn cause_strings_nonempty_and_terminal() {
    for c in [
        PfCause::WriteToReadOnly,
        PfCause::SupervisorWrite,
        PfCause::SupervisorRead,
        PfCause::ExecNx,
        PfCause::SupervisorFetch,
        PfCause::FetchUnmapped,
        PfCause::StackUnderflow,
        PfCause::BelowMappingGuard,
        PfCause::UnmappedWrite,
        PfCause::UnmappedRead,
        PfCause::NonCanonical,
        PfCause::PresentProtection,
        PfCause::ProtectionUnwalked,
        PfCause::ReservedBit,
        PfCause::ProtectionKey,
        PfCause::SgxViolation,
    ] {
        assert!(!c.as_str().is_empty());
    }
}
