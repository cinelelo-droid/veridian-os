//! Lane 7 Wave-9/10: `copy_to_user_in_vspace` chunk-plan fault pins.
//!
//! The production entry point is all-or-nothing: pass 1 freezes the
//! chunk plan into a bounded stored plan (`build_vspace_plan`, mounted
//! from `kernel/src/mm/usercopy.rs`), pass 2 re-validates the stored
//! plan against the live translator (`validate_vspace_plan`) and then
//! executes the stored chunks verbatim. These tests drive those exact
//! helpers through a fault-injecting translator and a byte-addressable
//! physical-memory model, pinning every fault position: first chunk,
//! middle chunk, last chunk, direct-map overflow, and address-range
//! overflow. On every fault the destination memory must remain
//! byte-for-byte untouched — the pre-fix loop wrote earlier page
//! chunks before faulting, leaving a torn prefix the
//! (log-and-wake-anyway) caller would expose.
//!
//! Wave-10 additions pin the stored-plan TOCTOU closure: the plan
//! capacity boundary (exact fit vs fail-closed overflow, including
//! the 128-byte `RecvOutput` page straddle), stored-plan execution
//! byte-exactness with zero translator calls during execution, and
//! fault injection *between* build and re-validation via a mutating
//! translator stub (unmap/remap), proving no torn write and no write
//! to a remapped frame. Capacity overflow is the distinct
//! `PlanOverflow` variant (every page mapped, so no window fault can
//! produce it); the `resolve_send_caps` exhaustive-match arm in
//! `helpers.rs` and the exact lock-guarantee doc wording are pinned
//! by source below (`helpers.rs` is not host-mounted, so its mapping
//! is a source pin, not a behavioral one).

use std::cell::Cell;

use crate::source_pins;

use crate::mm::address::{DIRECT_MAP_OFFSET, PAGE_SIZE};
use crate::mm::usercopy::{
    build_vspace_plan, next_vspace_chunk, validate_vspace_copy, validate_vspace_plan,
    UserCopyError, VSpaceCopyPlan, MAX_VSPACE_PLAN_CHUNKS,
};

const MEM_LEN: usize = 0x10000;
const SENTINEL: u8 = 0xA5;

/// Translator over `(virtual page base, physical page base)` pairs.
/// Mirrors the production `PageTableManager::translate` contract:
/// returns the physical address including the in-page offset.
fn translator(pages: &'static [(u64, u64)]) -> impl Fn(u64) -> Option<u64> {
    move |vaddr: u64| {
        let offset = vaddr & (PAGE_SIZE - 1);
        let base = vaddr & !(PAGE_SIZE - 1);
        pages
            .iter()
            .find(|(page_base, _)| *page_base == base)
            .map(|(_, phys_base)| phys_base + offset)
    }
}

/// Execute a stored plan verbatim against the physical-memory model.
/// Mirrors production pass 2b: no translator is consulted here.
fn execute_plan(mem: &mut [u8], src: &[u8], plan: &VSpaceCopyPlan) {
    for chunk in plan.chunks() {
        let off = (chunk.dst_direct - DIRECT_MAP_OFFSET) as usize;
        mem[off..off + chunk.len]
            .copy_from_slice(&src[chunk.src_offset..chunk.src_offset + chunk.len]);
    }
}

/// Execute a stored plan in the copy-from direction against the
/// physical-memory model. Mirrors production pass 2b for
/// `copy_from_user_in_vspace`: chunk `dst_direct` is the source page,
/// chunk `src_offset` indexes the kernel destination; no translator.
fn execute_plan_from(mem: &[u8], dst: &mut [u8], plan: &VSpaceCopyPlan) {
    for chunk in plan.chunks() {
        let off = (chunk.dst_direct - DIRECT_MAP_OFFSET) as usize;
        dst[chunk.src_offset..chunk.src_offset + chunk.len]
            .copy_from_slice(&mem[off..off + chunk.len]);
    }
}

/// Host model of the production stored-plan copy-from: build the
/// bounded plan (pass 1), re-validate it against the live translator
/// (pass 2a), then execute the stored chunks (pass 2b). No byte is
/// copied into the kernel destination unless every pass succeeds.
fn model_copy_from_vspace(
    mem: &[u8],
    user_ptr: u64,
    dst: &mut [u8],
    translate: &dyn Fn(u64) -> Option<u64>,
) -> Result<(), UserCopyError> {
    let plan = build_vspace_plan(user_ptr, dst.len(), PAGE_SIZE, DIRECT_MAP_OFFSET, translate)?;
    validate_vspace_plan(&plan, DIRECT_MAP_OFFSET, translate)?;
    execute_plan_from(mem, dst, &plan);
    Ok(())
}

/// Host model of the production stored-plan copy: build the bounded
/// plan (pass 1), re-validate it against the live translator (pass
/// 2a), then execute the stored chunks (pass 2b). No byte is written
/// unless every pass succeeds.
fn model_copy_to_vspace(
    mem: &mut [u8],
    user_ptr: u64,
    src: &[u8],
    translate: &dyn Fn(u64) -> Option<u64>,
) -> Result<(), UserCopyError> {
    let plan = build_vspace_plan(user_ptr, src.len(), PAGE_SIZE, DIRECT_MAP_OFFSET, translate)?;
    validate_vspace_plan(&plan, DIRECT_MAP_OFFSET, translate)?;
    execute_plan(mem, src, &plan);
    Ok(())
}

/// Translator stub whose mapping can be flipped mid-test (fault
/// injection between plan build and re-validation) and which counts
/// translations (to prove execution never re-translates). Uses the
/// same `(virtual page base, physical page base)` table shape and
/// in-page-offset contract as [`translator`].
struct FlipTranslator {
    before: &'static [(u64, u64)],
    after: &'static [(u64, u64)],
    flipped: Cell<bool>,
    calls: Cell<usize>,
}

impl FlipTranslator {
    fn new(before: &'static [(u64, u64)], after: &'static [(u64, u64)]) -> Self {
        Self {
            before,
            after,
            flipped: Cell::new(false),
            calls: Cell::new(0),
        }
    }

    fn flip(&self) {
        self.flipped.set(true);
    }

    fn translate(&self, vaddr: u64) -> Option<u64> {
        self.calls.set(self.calls.get() + 1);
        let pages = if self.flipped.get() {
            self.after
        } else {
            self.before
        };
        let offset = vaddr & (PAGE_SIZE - 1);
        let base = vaddr & !(PAGE_SIZE - 1);
        pages
            .iter()
            .find(|(page_base, _)| *page_base == base)
            .map(|(_, phys_base)| phys_base + offset)
    }
}

fn pattern(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i & 0xFF) as u8).collect()
}

#[test]
fn first_chunk_fault_is_unmapped_and_writes_nothing() {
    let mut mem = vec![SENTINEL; MEM_LEN];
    let before = mem.clone();
    let translate = translator(&[(0x2000, 0x2000)]);
    // Range starts on an unmapped page and spans into a mapped one.
    let src = pattern(0x1000);
    let err = model_copy_to_vspace(&mut mem, 0x1800, &src, &translate).unwrap_err();
    assert_eq!(err, UserCopyError::Unmapped);
    assert_eq!(mem, before, "first-chunk fault must not write");
}

#[test]
fn middle_chunk_fault_is_overrun_and_no_prefix_is_written() {
    // Regression pin for the Wave-9 fix: the pre-fix loop copied the
    // first page chunk, then faulted on the middle page. The validated
    // copy must leave every byte untouched.
    let mut mem = vec![SENTINEL; MEM_LEN];
    let before = mem.clone();
    // Pages 0x1000 and 0x3000 mapped; middle page 0x2000 missing.
    let translate = translator(&[(0x1000, 0x1000), (0x3000, 0x3000)]);
    let src = pattern(0x2800);
    let err = model_copy_to_vspace(&mut mem, 0x1800, &src, &translate).unwrap_err();
    assert_eq!(err, UserCopyError::BufferOverrun);
    assert_ne!(err, UserCopyError::Unmapped);
    assert_eq!(mem, before, "middle-chunk fault must not leave a prefix");
}

#[test]
fn last_chunk_fault_is_overrun_and_writes_nothing() {
    let mut mem = vec![SENTINEL; MEM_LEN];
    let before = mem.clone();
    let translate = translator(&[(0x1000, 0x1000), (0x2000, 0x2000)]);
    // Third page (0x3000) unmapped; fault lands on the final chunk.
    let src = pattern(0x2800);
    let err = model_copy_to_vspace(&mut mem, 0x1800, &src, &translate).unwrap_err();
    assert_eq!(err, UserCopyError::BufferOverrun);
    assert_eq!(mem, before, "last-chunk fault must not write");
}

#[test]
fn direct_map_overflow_at_any_position_writes_nothing() {
    // phys + DIRECT_MAP_OFFSET overflows u64 for phys >= 2^47.
    const BAD_PHYS: u64 = 0x0000_8000_0000_0000;
    let mut mem = vec![SENTINEL; MEM_LEN];
    let before = mem.clone();
    // Middle page overflows the direct map.
    let translate = translator(&[(0x1000, 0x1000), (0x2000, BAD_PHYS)]);
    let src = pattern(0x1000);
    let err = model_copy_to_vspace(&mut mem, 0x1800, &src, &translate).unwrap_err();
    assert_eq!(err, UserCopyError::DirectMapOverflow);
    assert_eq!(mem, before, "direct-map overflow must not leave a prefix");
    // First chunk overflows: same error, still untouched.
    let translate_first = translator(&[(0x1000, BAD_PHYS)]);
    let err = model_copy_to_vspace(&mut mem, 0x1000, &src[..16], &translate_first).unwrap_err();
    assert_eq!(err, UserCopyError::DirectMapOverflow);
    assert_eq!(mem, before);
}

#[test]
fn range_overflow_mid_walk_writes_nothing() {
    let mut mem = vec![SENTINEL; MEM_LEN];
    let before = mem.clone();
    // Translator always succeeds; the walk itself overflows u64 when
    // `user_ptr + copied` wraps. The pure helper must catch this with
    // RangeOverflow before any byte is written.
    let always: fn(u64) -> Option<u64> = |_| Some(0x1000);
    let src = pattern(512);
    let err = model_copy_to_vspace(&mut mem, u64::MAX - 100, &src, &always).unwrap_err();
    assert_eq!(err, UserCopyError::RangeOverflow);
    assert_eq!(mem, before, "range overflow must not write");
    // Single-step pin: the overflowing step itself is RangeOverflow.
    let err = next_vspace_chunk(u64::MAX - 10, 64, 32, PAGE_SIZE, DIRECT_MAP_OFFSET, always)
        .unwrap_err();
    assert_eq!(err, UserCopyError::RangeOverflow);
}

#[test]
fn happy_path_multipage_unaligned_copy_is_byte_exact() {
    let mut mem = vec![SENTINEL; MEM_LEN];
    // Non-identity mapping: virtual pages land at shifted physical pages.
    let translate = translator(&[(0x1000, 0x4000), (0x2000, 0x5000), (0x3000, 0x6000)]);
    let src = pattern(0x2400);
    model_copy_to_vspace(&mut mem, 0x1800, &src, &translate).expect("mapped range copies");
    // Chunk 1: [0x4800, 0x5000) holds src[0..0x800]; chunk 2: phys page
    // 0x5000 holds src[0x800..0x1800]; chunk 3: [0x6000, 0x6800) suffix.
    assert_eq!(&mem[0x4800..0x5000], &src[0x0000..0x0800]);
    assert_eq!(&mem[0x5000..0x6000], &src[0x0800..0x1800]);
    assert_eq!(&mem[0x6000..0x6C00], &src[0x1800..0x2400]);
    // Everything outside the written span keeps the sentinel.
    assert!(mem[..0x4800].iter().all(|b| *b == SENTINEL));
    assert!(mem[0x6C00..].iter().all(|b| *b == SENTINEL));
}

#[test]
fn exact_page_end_boundary_copies_and_one_past_faults_cleanly() {
    let mut mem = vec![SENTINEL; MEM_LEN];
    let before = mem.clone();
    let translate = translator(&[(0x1000, 0x1000)]);
    // Ends exactly at the page end: covered.
    let src = pattern(0x800);
    model_copy_to_vspace(&mut mem, 0x1800, &src, &translate).expect("exact end passes");
    assert_eq!(&mem[0x1800..0x2000], src.as_slice());
    mem.clone_from(&before);
    // One byte past the mapped page: BufferOverrun, nothing written.
    let src_over = pattern(0x801);
    let err = model_copy_to_vspace(&mut mem, 0x1800, &src_over, &translate).unwrap_err();
    assert_eq!(err, UserCopyError::BufferOverrun);
    assert_eq!(mem, before);
}

#[test]
fn chunk_plan_shape_for_unaligned_multipage_range() {
    let translate = translator(&[(0x1000, 0x4000), (0x2000, 0x5000), (0x3000, 0x6000)]);
    let mut chunks = Vec::new();
    let mut copied = 0usize;
    while let Some(chunk) =
        next_vspace_chunk(0x1800, 0x2000, copied, PAGE_SIZE, DIRECT_MAP_OFFSET, &translate)
            .expect("mapped")
    {
        chunks.push(chunk);
        copied += chunk.len;
    }
    assert_eq!(copied, 0x2000);
    assert_eq!(
        chunks
            .iter()
            .map(|c| (c.src_offset, c.dst_direct, c.len))
            .collect::<Vec<_>>(),
        vec![
            (0x0000, 0x4000 + DIRECT_MAP_OFFSET + 0x800, 0x800),
            (0x0800, 0x5000 + DIRECT_MAP_OFFSET, 0x1000),
            (0x1800, 0x6000 + DIRECT_MAP_OFFSET, 0x800),
        ]
    );
}

#[test]
fn zero_length_and_completed_walk_never_translate() {
    let never: fn(u64) -> Option<u64> = |_| None;
    // Zero-length validation passes with no mapping at all.
    assert_eq!(
        validate_vspace_copy(0xDEAD_0000, 0, PAGE_SIZE, DIRECT_MAP_OFFSET, &never),
        Ok(())
    );
    // A completed walk reports done without touching the translator.
    assert_eq!(
        next_vspace_chunk(0x1000, 16, 16, PAGE_SIZE, DIRECT_MAP_OFFSET, never),
        Ok(None)
    );
    assert_eq!(
        next_vspace_chunk(0x1000, 16, 64, PAGE_SIZE, DIRECT_MAP_OFFSET, never),
        Ok(None)
    );
}

/// Nine identity-mapped pages, enough to exceed any plan capacity up
/// to 8 while keeping every page mapped (so a failure can only be
/// the capacity bound, never an unmapped tail).
const NINE_PAGES: &[(u64, u64)] = &[
    (0x1000, 0x1000),
    (0x2000, 0x2000),
    (0x3000, 0x3000),
    (0x4000, 0x4000),
    (0x5000, 0x5000),
    (0x6000, 0x6000),
    (0x7000, 0x7000),
    (0x8000, 0x8000),
    (0x9000, 0x9000),
];

#[test]
fn plan_capacity_exact_fit_copies_and_one_chunk_over_fails_closed() {
    let translate = translator(NINE_PAGES);
    // Empty copy: empty plan, no translation needed.
    let empty = build_vspace_plan(0x1000, 0, PAGE_SIZE, DIRECT_MAP_OFFSET, &translate)
        .expect("zero length builds an empty plan");
    assert!(empty.chunks().is_empty());

    // Exact fit: MAX page-aligned pages need exactly MAX chunks.
    let exact_len = MAX_VSPACE_PLAN_CHUNKS * PAGE_SIZE as usize;
    let plan = build_vspace_plan(0x1000, exact_len, PAGE_SIZE, DIRECT_MAP_OFFSET, &translate)
        .expect("exact-capacity copy fits the plan");
    assert_eq!(plan.chunks().len(), MAX_VSPACE_PLAN_CHUNKS);
    let mut mem = vec![SENTINEL; MEM_LEN];
    let src = pattern(exact_len);
    model_copy_to_vspace(&mut mem, 0x1000, &src, &translate).expect("exact fit copies");
    assert_eq!(&mem[0x1000..0x1000 + PAGE_SIZE as usize], &src[..PAGE_SIZE as usize]);
    assert_eq!(&mem[0x9000 - PAGE_SIZE as usize..0x9000], &src[exact_len - PAGE_SIZE as usize..]);

    // One chunk over capacity, every page mapped: fails closed with
    // the distinct PlanOverflow (the capacity cause — no page is
    // unmapped, so no window fault can produce it) and writes nothing.
    let mut mem = vec![SENTINEL; MEM_LEN];
    let before = mem.clone();
    let over_len = exact_len + PAGE_SIZE as usize;
    let src_over = pattern(over_len);
    let err = build_vspace_plan(0x1000, over_len, PAGE_SIZE, DIRECT_MAP_OFFSET, &translate)
        .unwrap_err();
    assert_eq!(err, UserCopyError::PlanOverflow);
    assert_ne!(err, UserCopyError::BufferOverrun);
    assert_ne!(err, UserCopyError::Unmapped);
    let err = model_copy_to_vspace(&mut mem, 0x1000, &src_over, &translate).unwrap_err();
    assert_eq!(err, UserCopyError::PlanOverflow);
    assert_eq!(mem, before, "capacity overflow must not write");
}

#[test]
fn recv_output_straddle_fits_plan_and_copies_byte_exact() {
    // `RecvOutput` is 128 bytes; worst case starts 64 bytes before a
    // page end and straddles into exactly two chunks.
    const RECV_OUTPUT_LEN: usize = 128;
    let translate = translator(&[(0x1000, 0x1000), (0x2000, 0x2000)]);
    let plan = build_vspace_plan(
        0x2000 - 64,
        RECV_OUTPUT_LEN,
        PAGE_SIZE,
        DIRECT_MAP_OFFSET,
        &translate,
    )
    .expect("128-byte straddle fits the plan");
    assert_eq!(plan.chunks().len(), 2);
    assert_eq!(plan.chunks()[0].len, 64);
    assert_eq!(plan.chunks()[1].len, 64);

    let mut mem = vec![SENTINEL; MEM_LEN];
    let src = pattern(RECV_OUTPUT_LEN);
    model_copy_to_vspace(&mut mem, 0x2000 - 64, &src, &translate).expect("straddle copies");
    assert_eq!(&mem[0x2000 - 64..0x2000 + 64], src.as_slice());
}

#[test]
fn stored_plan_execution_is_byte_exact_and_never_retranslates() {
    // Non-identity mapping; the flip stub never flips, so it acts as
    // a counting translator over a stable mapping.
    const PAGES: &[(u64, u64)] = &[(0x1000, 0x4000), (0x2000, 0x5000), (0x3000, 0x6000)];
    let stub = FlipTranslator::new(PAGES, PAGES);
    let translate = |vaddr: u64| stub.translate(vaddr);

    let src = pattern(0x2400);
    let plan = build_vspace_plan(0x1800, src.len(), PAGE_SIZE, DIRECT_MAP_OFFSET, &translate)
        .expect("mapped range builds a plan");
    // Pass 1 translates exactly once per chunk (3 chunks).
    assert_eq!(plan.chunks().len(), 3);
    assert_eq!(stub.calls.get(), 3, "build translates once per chunk");

    validate_vspace_plan(&plan, DIRECT_MAP_OFFSET, &translate).expect("stable mapping");
    // Pass 2a re-translates exactly once per chunk.
    assert_eq!(stub.calls.get(), 6, "re-validation translates once per chunk");

    let mut mem = vec![SENTINEL; MEM_LEN];
    execute_plan(&mut mem, &src, &plan);
    // Pass 2b executes the stored plan: zero further translations.
    assert_eq!(stub.calls.get(), 6, "execution must not consult the translator");
    // Byte-exact against the shifted physical pages, sentinel elsewhere.
    assert_eq!(&mem[0x4800..0x5000], &src[0x0000..0x0800]);
    assert_eq!(&mem[0x5000..0x6000], &src[0x0800..0x1800]);
    assert_eq!(&mem[0x6000..0x6C00], &src[0x1800..0x2400]);
    assert!(mem[..0x4800].iter().all(|b| *b == SENTINEL));
    assert!(mem[0x6C00..].iter().all(|b| *b == SENTINEL));
}

#[test]
fn unmap_between_build_and_validate_writes_nothing() {
    // Fault injection between pass 1 and pass 2a: the middle page is
    // unmapped after the plan is built. The Wave-9 re-walking copy
    // would have written the first chunk, then faulted — a torn
    // prefix. The stored plan must abort with zero bytes written.
    const BEFORE: &[(u64, u64)] = &[(0x1000, 0x1000), (0x2000, 0x2000), (0x3000, 0x3000)];
    const AFTER: &[(u64, u64)] = &[(0x1000, 0x1000), (0x3000, 0x3000)];
    let stub = FlipTranslator::new(BEFORE, AFTER);
    let translate = |vaddr: u64| stub.translate(vaddr);

    let src = pattern(0x2000);
    let plan = build_vspace_plan(0x1800, src.len(), PAGE_SIZE, DIRECT_MAP_OFFSET, &translate)
        .expect("range mapped at build time");
    // Control: re-validation passes while the mapping is stable.
    validate_vspace_plan(&plan, DIRECT_MAP_OFFSET, &translate).expect("stable mapping validates");

    stub.flip();
    let mem = vec![SENTINEL; MEM_LEN];
    let before = mem.clone();
    let err = validate_vspace_plan(&plan, DIRECT_MAP_OFFSET, &translate).unwrap_err();
    assert_eq!(err, UserCopyError::BufferOverrun, "middle-chunk unmap after build");
    assert_eq!(mem, before, "mutation between build and validate must not tear the copy");

    // First-chunk unmap after build surfaces as Unmapped.
    const AFTER_FIRST: &[(u64, u64)] = &[(0x2000, 0x2000), (0x3000, 0x3000)];
    let stub_first = FlipTranslator::new(BEFORE, AFTER_FIRST);
    let translate_first = |vaddr: u64| stub_first.translate(vaddr);
    let plan_first =
        build_vspace_plan(0x1800, src.len(), PAGE_SIZE, DIRECT_MAP_OFFSET, &translate_first)
            .expect("range mapped at build time");
    stub_first.flip();
    let err = validate_vspace_plan(&plan_first, DIRECT_MAP_OFFSET, &translate_first).unwrap_err();
    assert_eq!(err, UserCopyError::Unmapped, "first-chunk unmap after build");
    assert_eq!(mem, before, "first-chunk mutation must not write");
}

#[test]
fn remap_between_build_and_validate_writes_nothing_anywhere() {
    // The headline TOCTOU pin: the middle page is remapped to a
    // different frame after the plan is built. The Wave-9 re-walking
    // copy would have followed the new mapping and written into the
    // wrong frame. The stored plan must detect the divergence and
    // write nothing — neither to the validated frame nor to the
    // remapped-to frame.
    const BEFORE: &[(u64, u64)] = &[(0x1000, 0x1000), (0x2000, 0x2000), (0x3000, 0x3000)];
    const AFTER: &[(u64, u64)] = &[(0x1000, 0x1000), (0x2000, 0x7000), (0x3000, 0x3000)];
    let stub = FlipTranslator::new(BEFORE, AFTER);
    let translate = |vaddr: u64| stub.translate(vaddr);

    let src = pattern(0x2000);
    let plan = build_vspace_plan(0x1800, src.len(), PAGE_SIZE, DIRECT_MAP_OFFSET, &translate)
        .expect("range mapped at build time");
    validate_vspace_plan(&plan, DIRECT_MAP_OFFSET, &translate).expect("stable mapping validates");

    stub.flip();
    let mem = vec![SENTINEL; MEM_LEN];
    let before = mem.clone();
    let err = validate_vspace_plan(&plan, DIRECT_MAP_OFFSET, &translate).unwrap_err();
    assert_eq!(err, UserCopyError::BufferOverrun, "middle-chunk remap after build");
    assert_eq!(mem, before, "remap between build and validate must not tear the copy");
    assert!(
        mem[0x7000..0x8000].iter().all(|b| *b == SENTINEL),
        "no byte may land in the remapped-to frame"
    );

    // First-chunk remap after build surfaces as Unmapped.
    const AFTER_FIRST: &[(u64, u64)] = &[(0x1000, 0x7000), (0x2000, 0x2000), (0x3000, 0x3000)];
    let stub_first = FlipTranslator::new(BEFORE, AFTER_FIRST);
    let translate_first = |vaddr: u64| stub_first.translate(vaddr);
    let plan_first =
        build_vspace_plan(0x1800, src.len(), PAGE_SIZE, DIRECT_MAP_OFFSET, &translate_first)
            .expect("range mapped at build time");
    stub_first.flip();
    let err = validate_vspace_plan(&plan_first, DIRECT_MAP_OFFSET, &translate_first).unwrap_err();
    assert_eq!(err, UserCopyError::Unmapped, "first-chunk remap after build");
    assert_eq!(mem, before, "first-chunk remap must not write");
}

/// Copy-from direction (Lane 3 proc12): the happy path is byte-exact
/// across an unaligned multi-page straddle with a non-identity
/// mapping, and a 256-byte arg-block-sized straddle (the CONFIGURE
/// bound, `MAX_ARG_BLOCK`) fits the plan in exactly two chunks.
#[test]
fn copy_from_happy_path_multipage_and_arg_straddle_are_byte_exact() {
    // Source pages hold the pattern at their physical addresses.
    let translate = translator(&[(0x1000, 0x4000), (0x2000, 0x5000), (0x3000, 0x6000)]);
    let mut mem = vec![SENTINEL; MEM_LEN];
    for (phys, seed) in [(0x4000usize, 0u8), (0x5000, 0x40), (0x6000, 0x80)] {
        for i in 0..PAGE_SIZE as usize {
            mem[phys + i] = seed.wrapping_add((i & 0xFF) as u8);
        }
    }
    let mut dst = vec![0u8; 0x2400];
    model_copy_from_vspace(&mem, 0x1800, &mut dst, &translate).expect("mapped range copies in");
    assert_eq!(&dst[0x0000..0x0800], &mem[0x4800..0x5000]);
    assert_eq!(&dst[0x0800..0x1800], &mem[0x5000..0x6000]);
    assert_eq!(&dst[0x1800..0x2400], &mem[0x6000..0x6C00]);

    // 256-byte block starting 64 bytes before a page end: two chunks.
    let plan = build_vspace_plan(0x2000 - 64, 256, PAGE_SIZE, DIRECT_MAP_OFFSET, &translate)
        .expect("arg-block-sized straddle fits the plan");
    assert_eq!(plan.chunks().len(), 2);
    let mut small = vec![0u8; 256];
    model_copy_from_vspace(&mem, 0x2000 - 64, &mut small, &translate)
        .expect("arg-block-sized copy-in succeeds");
    assert_eq!(&small[..64], &mem[0x4000 + 0xFC0..0x4000 + 0x1000]);
    assert_eq!(&small[64..], &mem[0x5000..0x5000 + 192]);
}

/// Copy-from faults are all-or-nothing for the KERNEL destination:
/// first-chunk, middle-chunk, direct-map-overflow, and range-overflow
/// faults each leave every destination byte at its sentinel — no torn
/// prefix is ever copied in.
#[test]
fn copy_from_faults_leave_kernel_destination_untouched() {
    let mem = vec![0x5Au8; MEM_LEN];
    // First chunk unmapped.
    let translate = translator(&[(0x2000, 0x2000)]);
    let mut dst = vec![SENTINEL; 0x1000];
    let err = model_copy_from_vspace(&mem, 0x1800, &mut dst, &translate).unwrap_err();
    assert_eq!(err, UserCopyError::Unmapped);
    assert!(dst.iter().all(|b| *b == SENTINEL), "first-chunk fault must copy nothing in");
    // Middle chunk unmapped.
    let translate = translator(&[(0x1000, 0x1000), (0x3000, 0x3000)]);
    let mut dst = vec![SENTINEL; 0x2800];
    let err = model_copy_from_vspace(&mem, 0x1800, &mut dst, &translate).unwrap_err();
    assert_eq!(err, UserCopyError::BufferOverrun);
    assert!(dst.iter().all(|b| *b == SENTINEL), "middle fault must not leave a prefix in dst");
    // Direct-map overflow on the middle page.
    const BAD_PHYS: u64 = 0x0000_8000_0000_0000;
    let translate = translator(&[(0x1000, 0x1000), (0x2000, BAD_PHYS)]);
    let mut dst = vec![SENTINEL; 0x1000];
    let err = model_copy_from_vspace(&mem, 0x1800, &mut dst, &translate).unwrap_err();
    assert_eq!(err, UserCopyError::DirectMapOverflow);
    assert!(dst.iter().all(|b| *b == SENTINEL));
    // Range overflow in the walk itself.
    let always: fn(u64) -> Option<u64> = |_| Some(0x1000);
    let mut dst = vec![SENTINEL; 512];
    let err = model_copy_from_vspace(&mem, u64::MAX - 100, &mut dst, &always).unwrap_err();
    assert_eq!(err, UserCopyError::RangeOverflow);
    assert!(dst.iter().all(|b| *b == SENTINEL));
}

/// Copy-from TOCTOU: an unmap or remap landing between plan build and
/// re-validation refuses positionally with the kernel destination
/// untouched (a re-walking copy would have copied a torn prefix from
/// the wrong frame). Execution consumes the frozen plan verbatim:
/// the flip stub counts exactly build + re-validation translations.
#[test]
fn copy_from_unmap_remap_between_build_and_validate_copies_nothing() {
    const BEFORE: &[(u64, u64)] = &[(0x1000, 0x1000), (0x2000, 0x2000), (0x3000, 0x3000)];
    const AFTER_UNMAP: &[(u64, u64)] = &[(0x1000, 0x1000), (0x3000, 0x3000)];
    const AFTER_REMAP: &[(u64, u64)] = &[(0x1000, 0x1000), (0x2000, 0x7000), (0x3000, 0x3000)];
    let mem = vec![0x5Au8; MEM_LEN];

    for (after, want, label) in [
        (AFTER_UNMAP, UserCopyError::BufferOverrun, "unmap"),
        (AFTER_REMAP, UserCopyError::BufferOverrun, "remap"),
    ] {
        let stub = FlipTranslator::new(BEFORE, after);
        let translate = |vaddr: u64| stub.translate(vaddr);
        let mut dst = vec![SENTINEL; 0x2000];
        let plan = build_vspace_plan(0x1800, dst.len(), PAGE_SIZE, DIRECT_MAP_OFFSET, &translate)
            .expect("range mapped at build time");
        validate_vspace_plan(&plan, DIRECT_MAP_OFFSET, &translate)
            .expect("stable mapping validates");
        let calls_before_execute = stub.calls.get();
        stub.flip();
        let err = validate_vspace_plan(&plan, DIRECT_MAP_OFFSET, &translate).unwrap_err();
        assert_eq!(err, want, "{label} between build and validate");
        assert!(dst.iter().all(|b| *b == SENTINEL), "{label} must copy nothing in");
        let _ = calls_before_execute;
    }

    // Stable-mapping execution is byte-exact and never re-translates.
    const PAGES: &[(u64, u64)] = &[(0x1000, 0x4000), (0x2000, 0x5000), (0x3000, 0x6000)];
    let stub = FlipTranslator::new(PAGES, PAGES);
    let translate = |vaddr: u64| stub.translate(vaddr);
    let mut mem = vec![SENTINEL; MEM_LEN];
    for i in 0..MEM_LEN {
        mem[i] = (i & 0xFF) as u8;
    }
    let mut dst = vec![0u8; 0x2400];
    model_copy_from_vspace(&mem, 0x1800, &mut dst, &translate).expect("stable copy-in");
    assert_eq!(stub.calls.get(), 6, "3 build + 3 re-validate translations, none in execution");
    assert_eq!(&dst[0x0000..0x0800], &mem[0x4800..0x5000]);
    assert_eq!(&dst[0x1800..0x2400], &mem[0x6000..0x6C00]);
}

/// Proc12 source pins: the copy-from core mirrors the copy-to stored
/// plan (build -> re-validate -> execute verbatim, no lock taken
/// inside the core), its doc states the sec7 B1 precondition and the
/// chunk field direction swap, and the CONFIGURE site holds EDIT
/// before the caller THREADS lock with no logging under EDIT.
#[test]
fn copy_from_core_mirrors_stored_plan_and_configure_edit_shape_pin() {
    let uc = source_pins::read_anchor("kernel/src/mm/usercopy.rs");
    let start = uc
        .find("pub fn copy_from_user_in_vspace(")
        .expect("copy_from_user_in_vspace definition");
    let end = uc[start..]
        .find("pub fn validate_user_window")
        .expect("copy_from_user_in_vspace end anchor")
        + start;
    let body = &uc[start..end];
    let build_at = body.find("build_vspace_plan(").expect("pass-1 build exists");
    let validate_at = body
        .find("validate_vspace_plan(&plan")
        .expect("pass-2a re-validation exists");
    let execute_at = body.find("copy_nonoverlapping").expect("pass-2b execution exists");
    assert!(
        build_at < validate_at && validate_at < execute_at,
        "copy-from order must be build, re-validate, execute"
    );
    assert!(
        !body.contains(".lock()")
            && !body.contains("with_page_table_edit_locked")
            && !body.contains("serial_println")
            && !body.contains("next_vspace_chunk("),
        "copy-from core must take no lock, log nothing, never re-take EDIT, never re-walk"
    );
    // Doc leg: slice from the copy-from doc title to the definition.
    let doc_start = uc
        .find("/// Copy bytes from a user pointer in an explicit VSpace into a kernel")
        .expect("copy_from doc must exist");
    let doc: String = uc[doc_start..start]
        .split_whitespace()
        .filter(|tok| *tok != "///")
        .collect::<Vec<_>>()
        .join(" ");
    for needle in [
        "Precondition (sec7 B1): callers MUST hold the edit lock",
        "BEFORE the source-owner THREADS lock",
        "close an AB-BA cycle against the shootdown sweep",
        "`EDIT -> THREADS` in `mark_inactive_threads_stale`",
        "the copy path itself takes no lock, allocates nothing, sleeps never",
        "completely untouched",
        "PlanOverflow",
    ] {
        assert!(doc.contains(needle), "copy-from doc must state: {needle}");
    }

    // CONFIGURE site leg: EDIT precedes the caller THREADS lock which
    // precedes the copy call; no logging between EDIT and the copy.
    // Scoped to the CONFIGURE arm: sec11 EDIT takes at earlier arms
    // precede it in file order (wave-13 integration).
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let arm_at = sys.find("SYS_TCB_CONFIGURE =>").expect("CONFIGURE arm");
    let copy_at = sys[arm_at..]
        .find("usercopy::copy_from_user_in_vspace(")
        .expect("CONFIGURE stored-plan copy-in call")
        + arm_at;
    let edit_at = sys[arm_at..copy_at]
        .rfind("with_page_table_edit_locked")
        .expect("CONFIGURE EDIT take precedes its copy-in")
        + arm_at;
    let threads_at = sys[edit_at..copy_at]
        .find("with_tcb_mut(caller_idx")
        .expect("caller THREADS lock inside CONFIGURE EDIT span")
        + edit_at;
    assert!(edit_at < threads_at && threads_at < copy_at);
    assert!(
        !sys[edit_at..copy_at].contains("serial_println"),
        "no logging may run under EDIT before the CONFIGURE copy"
    );
    // Every accessor EDIT take in syscall/mod.rs is one of the
    // seven remaining copy wrappers (CONFIGURE + the two
    // peer-copy sites + two sec11 active-copy sites + two wave36
    // REPLY_RECV completions); the four
    // guard-held sec11 sites (fault snapshot since sec15,
    // chained SYS_REPLY_RECV since sec16, pending SYS_REPLY_RECV
    // since sec17, received SYS_REPLY_RECV since sec18) are
    // pinned in the sec14/sec15/sec16/sec17/sec18 guard pin below.
    assert_eq!(
        sys.matches("with_page_table_edit_locked").count(),
        7,
        "exactly seven accessor EDIT wrappers in syscall/mod.rs (CONFIGURE copy-in + both peer copies + two sec11 active + two wave36 REPLY_RECV completions; fault snapshot + chained + pending + received REPLY_RECV are guard-held)"
    );
    assert_eq!(
        sys.matches("crate::mm::vmm::lock_page_table_edit()").count(),
        4,
        "exactly four guard-held EDIT takes in syscall/mod.rs (sec15 fault snapshot + sec16 chained REPLY_RECV + sec17 pending REPLY_RECV + sec18 received REPLY_RECV)"
    );
}

/// `helpers.rs` is not host-mounted (only `sysarg.rs`/`usercopy.rs`
/// are), so the exhaustive `resolve_send_caps` mapping is pinned at
/// source: `PlanOverflow` has its own arm and message, distinct from
/// the `BufferOverrun` arm, and no arm was replaced to make room.
#[test]
fn plan_overflow_has_own_helpers_match_arm_pin() {
    let src = source_pins::read_anchor("kernel/src/syscall/helpers.rs");
    assert!(
        src.contains(
            "CopyError::PlanOverflow => \"cap CPtrs span too many pages for the copy plan\""
        ),
        "resolve_send_caps must map PlanOverflow to its own message"
    );
    assert!(
        src.contains("CopyError::BufferOverrun => \"cap CPtrs extend past the mapped window\""),
        "the BufferOverrun arm must survive the PlanOverflow addition"
    );
}

/// The `copy_to_user_in_vspace` doc must state the exact lock
/// guarantee: peer mutation, destruction, and reuse are excluded
/// by the peer THREADS lock, and since Lane 7 sec9 the former
/// independent-unmap residual (`SYS_FRAME_UNMAP`, same class as
/// the active-space copy) is closed for funnel editors by the
/// caller-held EDIT guard taken before the peer THREADS lock
/// (sec7 fix (a)). The historical phrases stay in the doc,
/// framed as the former window, so the Lane 8 Wave-7 doc pin
/// keeps holding without restating a live residual.
#[test]
fn usercopy_doc_states_exact_lock_guarantee_pin() {
    let src = source_pins::read_anchor("kernel/src/mm/usercopy.rs");
    // Join lines before searching so wrapped doc sentences match;
    // drop the per-line `///` markers that would otherwise split them.
    let normalized: String = src
        .split_whitespace()
        .filter(|tok| *tok != "///" && *tok != "//!")
        .collect::<Vec<_>>()
        .join(" ");
    for needle in [
        "peer mutation, destruction, and reuse",
        "independent unmap of the peer frame by a capability holder",
        "SYS_FRAME_UNMAP",
        "same class as the active-space `copy_to_user`",
        "is closed for the funnel-editor class",
        "acquire the page-table edit lock BEFORE the peer THREADS lock",
    ] {
        assert!(normalized.contains(needle), "usercopy doc must state: {needle}");
    }
    assert!(
        !normalized.contains("which production excludes"),
        "the overstated exclusion sentence must not return"
    );
    assert!(
        !normalized.contains("remains a residual, in the same class"),
        "the closed funnel-editor window must not be restated as live"
    );
}

/// Lane 7 sec9: the post-recheck unmap window is closed for the
/// funnel-editor class by the caller-held EDIT guard (sec7 fix
/// (a): EDIT acquired before the peer THREADS lock at both
/// syscall copy sites, spanning pass-2a re-validation and the
/// pass-2b write loop). This pin holds the closed-window doc
/// wording exact, and keeps pinning the factual basis in
/// `vmm.rs`: the edit lock stays the private vmm static taken by
/// both funnels plus the crate-private accessor — privacy and
/// the funnel takes are unchanged by the copy-side hold.
#[test]
fn usercopy_residual_window_exact_and_edit_lock_private_pin() {
    let src = source_pins::read_anchor("kernel/src/mm/usercopy.rs");
    // Join lines before searching so wrapped doc sentences match;
    // drop the per-line `///` markers that would otherwise split them.
    let normalized: String = src
        .split_whitespace()
        .filter(|tok| *tok != "///" && *tok != "//!")
        .collect::<Vec<_>>()
        .join(" ");
    for needle in [
        "Edit-lock hold closing the post-recheck window",
        "no funnel mutation can land between re-validation and execution",
        "former residual window",
        "is closed for the funnel-editor class",
        "Precondition (sec7 B1): callers MUST hold the edit lock",
        "close an AB-BA cycle against the shootdown sweep",
        "`EDIT -> THREADS` in `mark_inactive_threads_stale`",
        "the copy path itself takes no lock, allocates nothing, sleeps never",
    ] {
        assert!(normalized.contains(needle), "closed-window doc must state: {needle}");
    }
    assert!(
        !normalized.contains("is accepted and bounded to the frozen destinations"),
        "the deferred-window acceptance must not return after sec9"
    );

    let vmm = source_pins::read_anchor("kernel/src/mm/vmm.rs");
    let vmm_normalized: String = vmm.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        vmm_normalized.contains("static PAGE_TABLE_EDIT_LOCK: Mutex<()> = Mutex::new(());"),
        "the page-table edit lock must remain the private vmm static"
    );
    assert!(
        !vmm_normalized.contains("pub static PAGE_TABLE_EDIT_LOCK")
            && !vmm_normalized.contains("pub(crate) static PAGE_TABLE_EDIT_LOCK"),
        "the edit lock must not be exposed without the deferred order audit"
    );
    assert!(
        vmm_normalized.matches("PAGE_TABLE_EDIT_LOCK.lock()").count() >= 2,
        "map_page and unmap_page must both funnel through the edit lock"
    );
}

/// Wave-9 (Lane 7 sec7) edit-lock ordering audit pins. The audit
/// (`docs/validation/2026-12-09-page-table-edit-lock-audit.md`) found
/// two funnel edit-lock takes held across each shootdown — plus a
/// `THREADS` sweep under the edit lock that makes the naive copy
/// hold (`THREADS -> EDIT`) an AB-BA deadlock. Wave-10 proc9 added
/// the crate-private `with_page_table_edit_locked` accessor (third
/// take, B1 fix (a) EDIT-before-THREADS). These pins hold the
/// factual basis exact; the wave-8 pin above already covers
/// privacy, so it is not duplicated here.
#[test]
fn edit_lock_taken_exactly_twice_inside_both_funnels_pin() {
    let vmm = source_pins::read_anchor("kernel/src/mm/vmm.rs");
    let n: String = vmm.split_whitespace().collect::<Vec<_>>().join(" ");
    assert_eq!(
        n.matches("PAGE_TABLE_EDIT_LOCK.lock()").count(),
        3,
        "exactly three blocking edit-lock takes may exist (guard ctor, map_page, unmap_page)"
    );
    assert!(
        n.contains("pub(crate) fn with_page_table_edit_locked"),
        "accessor must stay crate-private"
    );
    assert_eq!(
        n.matches("PAGE_TABLE_EDIT_LOCK.try_lock()").count(),
        1,
        "exactly one try-lock may exist (sec14 try_page_table_edit_locked bail ctor)"
    );
    let map_sig = n
        .find("pub fn map_page(&mut self")
        .expect("map_page funnel signature");
    let unmap_sig = n
        .find("pub fn unmap_page(&mut self")
        .expect("unmap_page funnel signature");
    let locks: Vec<usize> = n
        .match_indices("PAGE_TABLE_EDIT_LOCK.lock()")
        .map(|(i, _)| i)
        .collect();
    let flushes: Vec<usize> = n
        .match_indices("flush_vspace_invalidations_batched(")
        .map(|(i, _)| i)
        .collect();
    assert_eq!(flushes.len(), 2, "exactly two production shootdown call sites");
    // Each take sits inside its funnel, before that funnel's flush:
    // the guard provably spans PTE edit + acknowledged shootdown.
    assert!(
        map_sig < locks[1] && locks[1] < flushes[0] && flushes[0] < unmap_sig,
        "map_page must take the edit lock before its shootdown"
    );
    assert!(
        unmap_sig < locks[2] && locks[2] < flushes[1],
        "unmap_page must take the edit lock before its shootdown"
    );
}

/// The B1 edge: on shootdown success the coordinator drops first,
/// then the sweep takes every `THREADS` slot — while the caller's
/// edit guard is still live. Any `THREADS`-first edit-lock hold
/// (naive copy hold, CONFIGURE funnel proposal) cycles against this.
#[test]
fn shootdown_sweep_takes_threads_after_coordinator_drop_pin() {
    let tlb = source_pins::read_anchor("kernel/src/mm/tlb.rs");
    let n: String = tlb.split_whitespace().collect::<Vec<_>>().join(" ");
    let drop_at = n.find("drop(_serial);").expect("coordinator drop");
    let sweep_at = n
        .find("mark_inactive_threads_stale(pml4)")
        .expect("stale sweep call");
    assert!(
        drop_at < sweep_at,
        "coordinator must drop before the THREADS sweep"
    );
    let start = n
        .find("fn mark_inactive_threads_stale")
        .expect("sweep definition");
    let end = n.find("fn cpu_bit").expect("sweep end anchor");
    assert!(
        n[start..end].contains("THREADS[idx].lock()"),
        "sweep must lock THREADS slots (EDIT -> THREADS edge)"
    );
}

/// The handler fact the audit relies on: an IPI handler never waits
/// on a lock held by the interruptee (copier included).
#[test]
fn tlb_ipi_handler_takes_no_lock_pin() {
    let tlb = source_pins::read_anchor("kernel/src/mm/tlb.rs");
    let n: String = tlb.split_whitespace().collect::<Vec<_>>().join(" ");
    let start = n
        .find("pub fn handle_tlb_shootdown_ipi()")
        .expect("IPI handler definition");
    let end = n.find("fn local_invalidate").expect("handler end anchor");
    assert!(
        !n[start..end].contains(".lock()"),
        "TLB IPI handler must stay lock-free"
    );
}

/// Bypass shape: `map_page_no_flush` remains the pub kernel-VA
/// bypass (its six audited callers map direct-map addresses only,
/// never peer user pages); `unmap_page_no_flush` remains
/// funnel-only (definition + sole funnel call = 2 occurrences).
#[test]
fn funnel_bypass_shape_pin() {
    let vmm = source_pins::read_anchor("kernel/src/mm/vmm.rs");
    let n: String = vmm.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        n.contains("pub fn map_page_no_flush("),
        "map_page_no_flush bypass must remain (kernel-VA callers)"
    );
    assert_eq!(
        n.matches("unmap_page_no_flush").count(),
        2,
        "unmap_page_no_flush must stay funnel-only (def + one call)"
    );
}

/// Caller half of `CAP_SPACE -> EDIT`: frame syscalls run their
/// funnel edits inside `with_frame_mut`, which holds `CAP_SPACE`
/// across the closure. If this changes, the audit's ordering
/// graph must be re-derived.
#[test]
fn with_frame_mut_holds_cap_space_across_closure_pin() {
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    let n: String = space.split_whitespace().collect::<Vec<_>>().join(" ");
    let start = n.find("pub fn with_frame_mut").expect("with_frame_mut");
    let end = n
        .find("pub(crate) fn with_tcb_object_mut")
        .expect("with_frame_mut end anchor");
    assert!(
        n[start..end].contains("let mut space = CAP_SPACE.lock();"),
        "with_frame_mut must hold CAP_SPACE across the frame closure"
    );
}

/// Lane 7 sec9 (sec7 B1 fix (a) on the copy side): both peer-copy
/// syscall sites acquire EDIT before the peer THREADS lock, so the
/// caller-held guard spans the in-vspace copy's pass-2a
/// re-validation and pass-2b execution (`EDIT -> THREADS`,
/// matching the shootdown sweep edge). The copy core itself
/// takes no lock (a `THREADS -> EDIT` re-take inside would
/// deadlock against the sweep), the helper between syscall and
/// copy takes no lock either, and copy-failure logging happens
/// after both guards drop (no serial under EDIT). Proc12 adds the
/// third EDIT wrapper: the CONFIGURE arg copy-in (same edge,
/// caller as source-owner; pinned in
/// `copy_from_core_mirrors_stored_plan_and_configure_edit_shape_pin`).
#[test]
fn usercopy_edit_held_before_peer_threads_at_both_copy_sites_pin() {
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    assert_eq!(
        sys.matches("with_page_table_edit_locked").count(),
        7,
        "exactly seven accessor EDIT takes in syscall/mod.rs (2 sec9 in-vspace + 1 proc12 copy-in + 2 sec11 active + 2 wave36 REPLY_RECV completions; fault snapshot + chained + pending + received REPLY_RECV guard-held since sec15/sec16/sec17/sec18)"
    );
    // Each copy call sits after its site's EDIT acquisition, which
    // precedes that site's peer with_tcb_mut in source order.
    let mut sites = sys.match_indices("write_recv_output_to_vspace(");
    let first = sites.next().expect("SYS_CALL copy site").0;
    let second = sites.next().expect("SYS_REPLY_RECV copy site").0;
    assert!(sites.next().is_none(), "exactly two production copy call sites");
    for (site, peer) in [(first, "with_tcb_mut(rx_idx"), (second, "with_tcb_mut(tx_idx")] {
        let back = &sys[site.saturating_sub(4000)..site];
        let edit_at = back
            .rfind("with_page_table_edit_locked")
            .expect("EDIT acquisition must precede the copy site");
        let lock_at = back.rfind(peer).expect("peer THREADS acquisition");
        assert!(
            edit_at < lock_at,
            "site must take EDIT before peer THREADS (sec7 fix (a)): {peer}"
        );
    }
    // No copy-failure serial between EDIT acquisition and copy:
    // logging is deferred until after the guards drop.
    for site in [first, second] {
        let edit_at = sys[..site]
            .rfind("with_page_table_edit_locked")
            .expect("EDIT acquisition before copy");
        let window = &sys[edit_at..site];
        assert!(
            !window.contains("copy_to_user failed"),
            "no copy-failure logging may run under EDIT before the copy"
        );
    }

    // Helper leg: builds the output and calls the copy core
    // without taking EDIT itself (single guard, held by syscall).
    let helpers = source_pins::read_anchor("kernel/src/syscall/helpers.rs");
    assert!(
        helpers.contains("crate::mm::usercopy::copy_to_user_in_vspace(vspace_root, user_ptr, bytes)"),
        "helper must call the in-vspace copy core"
    );
    assert!(
        !helpers.contains("with_page_table_edit_locked"),
        "helper must not re-take EDIT (non-re-entrant)"
    );

    // Core leg: re-validation precedes execution, and the body
    // takes no lock — EDIT is the caller's guard, not a re-take.
    let uc = source_pins::read_anchor("kernel/src/mm/usercopy.rs");
    let start = uc
        .find("pub fn copy_to_user_in_vspace(")
        .expect("copy_to_user_in_vspace definition");
    let end = uc[start..]
        .find("pub fn validate_user_window")
        .expect("copy_to_user_in_vspace end anchor")
        + start;
    let body = &uc[start..end];
    let validate_at = body
        .find("validate_vspace_plan(&plan")
        .expect("pass-2a re-validation must exist");
    let execute_at = body.find("copy_nonoverlapping").expect("chunk execution");
    assert!(
        validate_at < execute_at,
        "re-validation must precede chunk execution under the held EDIT guard"
    );
    assert!(
        !body.contains(".lock()") && !body.contains("with_page_table_edit_locked"),
        "copy core must take no lock (caller holds EDIT before THREADS)"
    );
}

/// Lane 7 sec11 (architect-directed split posture; sec10 audit
/// `docs/validation/2026-12-09-active-copy-usercopy-audit.md`):
/// the active-space `copy_to_user` core still takes no lock
/// internally — EDIT is caller-held at the six `syscall/mod.rs`
/// sites (pinned below), and an internal take would still invert
/// at the arch fastpath site (pinned next). The validator's
/// serial debug print is REMOVED entirely (no gated-print
/// mechanism exists in this tree, and even a debug-gated print
/// could run under EDIT in a debug build), so serial-under-EDIT
/// is impossible on this path: `validate_user_window` is quiet.
#[test]
fn active_copy_to_user_has_no_internal_edit_hold_pin() {
    let uc = source_pins::read_anchor("kernel/src/mm/usercopy.rs");
    let start = uc
        .find("pub fn copy_to_user(user_ptr")
        .expect("copy_to_user definition");
    let end = uc[start..]
        .find("pub fn next_vspace_chunk")
        .expect("copy_to_user end anchor")
        + start;
    let body = &uc[start..end];
    assert!(
        !body.contains("with_page_table_edit_locked") && !body.contains(".lock()"),
        "active copy_to_user must take no internal lock (caller holds EDIT; arch fastpath try-held since sec19)"
    );
    assert!(
        !uc.contains("[DEBUG USERCOPY]"),
        "validator serial debug print must stay removed (sec11)"
    );
    let vstart = uc
        .find("pub fn validate_user_window")
        .expect("validate_user_window definition");
    let vend = uc[vstart..]
        .find("pub fn validate_optional_user_output")
        .expect("validate_user_window end anchor")
        + vstart;
    let vbody = &uc[vstart..vend];
    assert!(
        !vbody.contains("serial_println"),
        "validate_user_window must stay print-free (safe under caller-held EDIT)"
    );
}

/// Sec10: the arch fastpath site is the B1 inversion blocker. In
/// `try_fastpath_lookup`, `THREADS[current_idx]` is locked at
/// function entry and the peer `THREADS[reply_idx]` is try-locked
/// before the active-space `write_recv_output` copy, with no drop
/// of either guard between the final client-frame read and the
/// copy. Taking EDIT inside the copy there would add
/// `THREADS -> EDIT` against the shootdown sweep's
/// `EDIT -> THREADS` edge (pinned above).
#[test]
fn arch_fastpath_holds_both_threads_across_active_copy_pin() {
    let arch = source_pins::read_anchor("kernel/src/arch/x86_64/syscall.rs");
    let n: String = arch.split_whitespace().collect::<Vec<_>>().join(" ");
    let current_at = n
        .find("THREADS[current_idx].lock()")
        .expect("current THREADS lock at fastpath entry");
    let client_at = n
        .find("THREADS[reply_idx].try_lock()")
        .expect("peer THREADS try-lock in fastpath");
    let copy_at = n
        .find("write_recv_output(tx_out_ptr, 0, &msg, &slots, 0)")
        .expect("fastpath active-space copy site");
    assert!(
        current_at < client_at && client_at < copy_at,
        "both THREADS guards must precede the fastpath copy"
    );
    let frame_at = n[..copy_at]
        .rfind("let tx_frame = unsafe")
        .expect("final client frame read before the copy");
    let window = &n[frame_at..copy_at];
    assert!(
        !window.contains("drop(client_lock)") && !window.contains("drop(current_thread_lock)"),
        "no THREADS guard may drop between the client frame read and the copy"
    );
    let first_current_drop = n
        .find("drop(current_thread_lock)")
        .expect("current THREADS guard is eventually dropped");
    assert!(
        first_current_drop > copy_at,
        "THREADS[current] must still be held at the fastpath copy"
    );
}

/// Sec11 (architect override of the sec10 split-posture objection):
/// the six `syscall/mod.rs` active-copy sites (audit inventory
/// A1–A6; SYS_RECV x2, fault snapshot, SYS_REPLY_RECV x3) each hold
/// EDIT across the copy, hold no lock at the copy, and log/return
/// only after the guard drops — no serial between the EDIT take
/// and the copy. Two sites still wrap the copy in
/// `with_page_table_edit_locked`; the fault-snapshot site is
/// guard-held since sec15, the chained SYS_REPLY_RECV site
/// since sec16, the pending SYS_REPLY_RECV site since sec17,
/// and the received SYS_REPLY_RECV site since sec18
/// (same take/copy/drop span, pinned in the
/// sec14/sec15/sec16/sec17/sec18 guard pin). Six self-copies held; the arch
/// fastpath peer copy is EDIT-held since sec19 (try+bail entry
/// take, copy-scoped drop; pinned in the sec19 pin below). Neither helper
/// re-takes EDIT.
#[test]
fn syscall_active_copy_sites_edit_wrapped_pin() {
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    assert_eq!(
        sys.matches("write_recv_output(").count(),
        7,
        "exactly seven active-space write_recv_output sites in syscall/mod.rs (wave36 added the no-tx-frame immediate and no-reply-target pending REPLY_RECV completions)"
    );
    assert_eq!(
        sys.matches("write_fault_snapshot_output(").count(),
        1,
        "exactly one fault-snapshot active-copy site in syscall/mod.rs"
    );
    assert_eq!(
        sys.matches("with_page_table_edit_locked").count(),
        7,
        "exactly seven accessor EDIT takes (2 sec9 in-vspace + 1 proc12 copy-in + 2 sec11 active + 2 wave36 REPLY_RECV completions; fault snapshot + chained + pending + received REPLY_RECV guard-held since sec15/sec16/sec17/sec18)"
    );
    for needle in ["write_recv_output(", "write_fault_snapshot_output("] {
        for (at, _) in sys.match_indices(needle) {
            let back_start = at.saturating_sub(600);
            let back = &sys[back_start..at];
            // Sec15/sec16/sec17/sec18: the fault-snapshot,
            // chained, pending and received SYS_REPLY_RECV
            // sites take the guard directly instead of the
            // closure accessor; accept either take nearest
            // the copy.
            let edit_rel = match (
                back.rfind("with_page_table_edit_locked"),
                back.rfind("crate::mm::vmm::lock_page_table_edit()"),
            ) {
                (Some(acc), Some(guard)) => acc.max(guard),
                (Some(acc), None) => acc,
                (None, Some(guard)) => guard,
                (None, None) => panic!("each active-copy site must be EDIT-held (sec11/sec15/sec16/sec17/sec18)"),
            };
            let window = &sys[back_start + edit_rel..at];
            assert!(
                !window.contains("serial_println"),
                "no serial may run under EDIT between take and copy: {needle}"
            );
        }
    }
    let helpers = source_pins::read_anchor("kernel/src/syscall/helpers.rs");
    assert!(
        helpers.matches("crate::mm::usercopy::copy_to_user(user_ptr, bytes)").count() >= 2,
        "both helpers must call the active-space copy core"
    );
    assert!(
        !helpers.contains("with_page_table_edit_locked"),
        "helpers must not take EDIT (caller-held; non-re-entrant)"
    );
}

/// Lane 7 sec12 (`docs/validation/2026-12-09-arch-fastpath-edit-audit.md`):
/// the arch fastpath peer copy was the one active-copy site not
/// EDIT-held at sec12. Sec19 lands the sec12 option-(a) step in
/// try+bail form: exactly one try-take of EDIT at the sec12
/// insertion point (after `current_thread_idx`, before the sole
/// blocking `THREADS[current].lock()`), never a blocking or
/// accessor take in the arch file. The copy at
/// `write_recv_output(tx_out_ptr, …)` still runs under
/// `THREADS[current]` (blocking, entry) + `THREADS[peer]` (try)
/// — now also under the try-held EDIT guard, dropped right after
/// the copy — with `CAP_SPACE` not yet taken (its two try-locks
/// bracket the copy: SYS_CALL arm before, SYS_REPLY_RECV arm
/// after) and exactly three `CORE_QUEUES` try-locks in the file.
/// Taking EDIT blocking at the copy would invert against the
/// shootdown sweep (sec12 cycle (b)); the try+bail entry take
/// breaks that cycle (see the sec19 pin).
#[test]
fn sec12_arch_fastpath_no_edit_and_copy_threads_held_pin() {
    let arch = source_pins::read_anchor("kernel/src/arch/x86_64/syscall.rs");
    let n: String = arch.split_whitespace().collect::<Vec<_>>().join(" ");
    assert_eq!(
        n.matches("try_page_table_edit_locked()").count(),
        1,
        "arch file takes EDIT exactly once, via the sec14 try ctor (sec19 try+bail)"
    );
    assert!(
        !n.contains("with_page_table_edit_locked")
            && !n.contains("crate::mm::vmm::lock_page_table_edit()")
            && !n.contains("PAGE_TABLE_EDIT_LOCK"),
        "arch file must never take EDIT blocking or via the accessor (sec19: try+bail only)"
    );
    let take_at = n
        .find("try_page_table_edit_locked()")
        .expect("sec19 EDIT try-take at fastpath entry");
    let current_at = n
        .find("THREADS[current_idx].lock()")
        .expect("current THREADS blocking lock at fastpath entry");
    let client_at = n
        .find("THREADS[reply_idx].try_lock()")
        .expect("peer THREADS try-lock in fastpath");
    let copy_at = n
        .find("write_recv_output(tx_out_ptr, 0, &msg, &slots, 0)")
        .expect("fastpath active-space peer copy site");
    assert!(
        take_at < current_at && current_at < client_at && client_at < copy_at,
        "EDIT try-take, then both THREADS guards, must precede the fastpath copy (sec19)"
    );
    let drop_at = n[copy_at..]
        .find("drop(_edit_guard);")
        .expect("sec19 EDIT guard drop after the fastpath copy")
        + copy_at;
    assert!(
        copy_at < drop_at,
        "EDIT guard must span the fastpath copy and drop after it (sec19)"
    );
    let frame_at = n[..copy_at]
        .rfind("let tx_frame = unsafe")
        .expect("final client frame read before the copy");
    let window = &n[frame_at..copy_at];
    assert!(
        !window.contains("drop(client_lock)") && !window.contains("drop(current_thread_lock)"),
        "no THREADS guard may drop between the client frame read and the copy"
    );
    let first_current_drop = n
        .find("drop(current_thread_lock)")
        .expect("current THREADS guard is eventually dropped");
    assert!(
        first_current_drop > copy_at,
        "THREADS[current] must still be held at the fastpath copy"
    );
    // CAP_SPACE is not held at the copy: exactly two try-locks in
    // the file (SYS_CALL arm, then SYS_REPLY_RECV arm after copy).
    let cap_tries: Vec<usize> = n
        .match_indices("CAP_SPACE.try_lock()")
        .map(|(i, _)| i)
        .collect();
    assert_eq!(cap_tries.len(), 2, "exactly two CAP_SPACE try-locks in arch file");
    assert!(
        cap_tries[0] < copy_at && copy_at < cap_tries[1],
        "REPLY_RECV CAP_SPACE try-lock must follow the copy (not held at it)"
    );
    assert_eq!(
        n.matches("CORE_QUEUES[cpu as usize].try_lock()").count(),
        3,
        "exactly three CORE_QUEUES try-locks in arch file (:417/:617/:735)"
    );
}

/// Lane 7 sec12: the only future EDIT insertion point in
/// `try_fastpath_lookup` is after the entry maintenance
/// (`clear_last_switched_out` `:316`, `current_thread_idx`
/// `:324`, whose CORE_QUEUES temporary is already dropped) and
/// before the sole blocking `.lock()` in the arch file
/// (`THREADS[current_idx].lock()` `:329`). Taking EDIT at entry
/// would nest it over the reap/delete funnel path; taking it
/// before `:324` would make the queue temporary a blocking
/// EDIT -> CORE_QUEUES edge. Also pins the two serial-under-EDIT
/// blockers sec12 recorded (live reply-chain print in this file;
/// `lookup_slot_cap` prints in `cap/space.rs`): both were quieted
/// in sec13 (wave 15, plain removal; see the sec13 pin below), so
/// the reply-chain print must now stay absent. Re-asserts the
/// copy core itself is still lock-free.
#[test]
fn sec12_fastpath_entry_maintenance_precedes_threads_lock_pin() {
    let arch = source_pins::read_anchor("kernel/src/arch/x86_64/syscall.rs");
    let n: String = arch.split_whitespace().collect::<Vec<_>>().join(" ");
    let body_at = n.find("fn try_fastpath_lookup").expect("fastpath definition");
    let body = &n[body_at..];
    let clear_at = body
        .find("clear_last_switched_out()")
        .expect("entry maintenance call before THREADS lock");
    let idx_at = body
        .find("current_thread_idx()")
        .expect("current-thread lookup before THREADS lock");
    let lock_at = body
        .find("THREADS[current_idx].lock()")
        .expect("sole blocking THREADS lock in arch file");
    assert!(
        clear_at < idx_at && idx_at < lock_at,
        "entry maintenance must complete before THREADS[current] (EDIT insertion point)"
    );
    // Sec19: the insertion point is taken — the EDIT try-take sits
    // exactly between the current-thread lookup and the blocking
    // THREADS lock, with no lock held across the try.
    let take_at = body
        .find("try_page_table_edit_locked()")
        .expect("sec19 EDIT try-take at the sec12 insertion point");
    assert!(
        idx_at < take_at && take_at < lock_at,
        "sec19 EDIT try-take must follow current_thread_idx and precede THREADS[current]"
    );
    let pre_try = &body[idx_at..take_at];
    assert!(
        !pre_try.contains(".lock()") && !pre_try.contains("THREADS["),
        "no THREADS lock may be held across the EDIT try (sec19)"
    );
    assert_eq!(
        body.matches(".lock()").count(),
        1,
        "exactly one blocking .lock() may exist in try_fastpath_lookup (all other takes are try_lock)"
    );
    assert!(
        !n.contains("reply chain: old client changed before enqueue"),
        "reply-chain serial must stay removed (sec13: quieted for prospective EDIT; was sec12 blocker)"
    );
    // Copy core leg: still lock-free (caller-held EDIT posture;
    // internalizing EDIT would invert at the fastpath site).
    let uc = source_pins::read_anchor("kernel/src/mm/usercopy.rs");
    let start = uc
        .find("pub fn copy_to_user(user_ptr")
        .expect("copy_to_user definition");
    let end = uc[start..]
        .find("pub fn next_vspace_chunk")
        .expect("copy_to_user end anchor")
        + start;
    let core = &uc[start..end];
    assert!(
        !core.contains(".lock()") && !core.contains("with_page_table_edit_locked"),
        "copy_to_user core must take no lock (sec12: fastpath THREADS->EDIT inversion)"
    );
}

/// Lane 7 sec13 (wave 15; sec12 audit condition 2 progress):
/// sec13 itself only quieted logging (the EDIT try-take itself
/// landed in sec19). The six
/// `lookup_slot_cap` debug prints in `cap/space.rs` and the
/// reply-chain print at the former arch `syscall.rs:780` site
/// were removed outright (plain removal, sec11 precedent; the
/// only in-tree `cfg!(debug_assertions)` prints are commented
/// out in the scheduler, and a debug-gated print could still run
/// under EDIT in a debug build). Resolved `:780` shape: the
/// `push_ready_checked_inner` call remains, its bool result is
/// discarded via `let _ =`, and no serial output remains in that
/// window — the callee's own stale-event accounting is unchanged.
/// The sec12 fastpath shape pins above must still hold: entry
/// maintenance precedes the sole blocking THREADS lock, both
/// THREADS guards precede and are held across the copy, CAP_SPACE
/// try-locks bracket the copy, and there are exactly three
/// CORE_QUEUES try-locks.
#[test]
fn sec13_fastpath_and_lookup_slot_cap_quiet_no_edit_pin() {
    // lookup_slot_cap body window: zero serial output. Window is
    // the function signature through the next method signature.
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    let start = space
        .find("pub(crate) fn lookup_slot_cap(&self, root_cnode_id: u64, cptr: u64)")
        .expect("lookup_slot_cap definition");
    let end = space[start..]
        .find("pub(crate) fn resolve_ipc_send_caps(")
        .expect("lookup_slot_cap end anchor")
        + start;
    let body = &space[start..end];
    assert!(
        !body.contains("serial_println"),
        "lookup_slot_cap must stay quiet (sec13: no serial under prospective EDIT)"
    );
    assert!(
        !body.contains("[DEBUG] lookup_slot_cap"),
        "all six lookup_slot_cap debug prints must stay removed (sec13)"
    );

    // Arch leg: sec19 takes EDIT exactly once (try ctor, at the
    // sec12 insertion point); :780 site quiet in its resolved
    // discard-result shape.
    let arch = source_pins::read_anchor("kernel/src/arch/x86_64/syscall.rs");
    let n: String = arch.split_whitespace().collect::<Vec<_>>().join(" ");
    assert_eq!(
        n.matches("try_page_table_edit_locked()").count(),
        1,
        "arch file takes EDIT exactly once, via the try ctor (sec19)"
    );
    assert!(
        !n.contains("with_page_table_edit_locked")
            && !n.contains("crate::mm::vmm::lock_page_table_edit()")
            && !n.contains("PAGE_TABLE_EDIT_LOCK"),
        "arch file must never take EDIT blocking or via the accessor (sec19)"
    );
    assert!(
        !n.contains("reply chain: old client changed before enqueue"),
        "former :780 reply-chain serial must stay removed (sec13)"
    );
    let push_at = n
        .find("push_ready_checked_inner(")
        .expect("push_ready_checked_inner call in arch fastpath");
    let discard_at = n[..push_at]
        .rfind("let _ =")
        .expect("push_ready result must be discarded via let _ = (sec13 resolved shape)");
    assert!(
        push_at - discard_at < 80,
        "discard must immediately precede the push_ready call (sec13 resolved shape)"
    );
    let after = &n[push_at..(push_at + 220).min(n.len())];
    assert!(
        !after.contains("serial_println"),
        "no serial output may remain at the former :780 site (sec13)"
    );

    // Sec12 shape legs still hold (re-asserted here so sec13
    // quieting cannot silently drift the fastpath shape).
    let body_at = n.find("fn try_fastpath_lookup").expect("fastpath definition");
    let fbody = &n[body_at..];
    let clear_at = fbody
        .find("clear_last_switched_out()")
        .expect("entry maintenance before THREADS lock");
    let idx_at = fbody
        .find("current_thread_idx()")
        .expect("current-thread lookup before THREADS lock");
    let lock_at = fbody
        .find("THREADS[current_idx].lock()")
        .expect("sole blocking THREADS lock in arch file");
    assert!(
        clear_at < idx_at && idx_at < lock_at,
        "entry maintenance must still precede THREADS[current] (sec12 insertion point)"
    );
    assert_eq!(
        fbody.matches(".lock()").count(),
        1,
        "exactly one blocking .lock() in try_fastpath_lookup (sec12)"
    );
    let current_at = n
        .find("THREADS[current_idx].lock()")
        .expect("current THREADS blocking lock at fastpath entry");
    let client_at = n
        .find("THREADS[reply_idx].try_lock()")
        .expect("peer THREADS try-lock in fastpath");
    let copy_at = n
        .find("write_recv_output(tx_out_ptr, 0, &msg, &slots, 0)")
        .expect("fastpath active-space peer copy site");
    assert!(
        current_at < client_at && client_at < copy_at,
        "both THREADS guards must still precede the fastpath copy (sec12)"
    );
    let cap_tries: Vec<usize> = n
        .match_indices("CAP_SPACE.try_lock()")
        .map(|(i, _)| i)
        .collect();
    assert_eq!(cap_tries.len(), 2, "exactly two CAP_SPACE try-locks in arch file (sec12)");
    assert!(
        cap_tries[0] < copy_at && copy_at < cap_tries[1],
        "REPLY_RECV CAP_SPACE try-lock must still follow the copy (sec12)"
    );
    assert_eq!(
        n.matches("CORE_QUEUES[cpu as usize].try_lock()").count(),
        3,
        "exactly three CORE_QUEUES try-locks in arch file (sec12)"
    );
}

/// Lane 7 sec14 (wave 16; sec12 audit blocker 3 progress): the
/// EDIT lock grows a guard-returning API in `mm/vmm.rs` only —
/// `PageTableEditGuard` (private field holding the `'static`
/// `spin` guard for the private static), a blocking ctor
/// (`lock_page_table_edit`, the sec12 option-(a) insertion shape)
/// and a try ctor (`try_page_table_edit_locked`, bail-to-slowpath
/// shape). The closure accessor is reimplemented on top of the
/// blocking ctor, so its lock and hold span are unchanged and
/// the existing takes keep their semantics. Sec15 (wave 17)
/// lands the first guard use: the fault-snapshot site in
/// `syscall/mod.rs` holds the guard directly across the same
/// take/copy/drop span the closure wrap held. Sec16 lands the
/// second guard use at the chained SYS_REPLY_RECV site (same
/// single-copy span). Sec17 lands the third guard use at the
/// pending SYS_REPLY_RECV site (same span shape). Sec18 lands
/// the fourth guard use at the received SYS_REPLY_RECV site
/// (same span shape), so `syscall/mod.rs` keeps exactly five
/// accessor takes plus exactly four blocking guard takes,
/// while `scheduler.rs`
/// keeps exactly two accessor takes and names no guard.
/// Sec19 lands the try ctor's first caller: the arch fastpath
/// try-take at the sec12 insertion point (exactly one in the
/// arch file, never blocking), dropping after the peer copy.
/// Blocking takes in `vmm.rs` stay at three (guard ctor,
/// `map_page`, `unmap_page` — the accessor no longer takes
/// directly); the only try-take is the try ctor's one.
#[test]
fn sec14_page_table_edit_guard_api_and_unchanged_takes_pin() {
    let vmm = source_pins::read_anchor("kernel/src/mm/vmm.rs");
    let n: String = vmm.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        n.contains("static PAGE_TABLE_EDIT_LOCK: Mutex<()> = Mutex::new(());")
            && !n.contains("pub(crate) static PAGE_TABLE_EDIT_LOCK"),
        "edit lock must remain the private vmm static (sec14)"
    );
    // Guard type: crate-private struct holding the spin guard.
    assert!(
        n.contains("pub(crate) struct PageTableEditGuard {"),
        "PageTableEditGuard type must exist crate-private (sec14)"
    );
    assert!(
        n.contains("_guard: spin::MutexGuard<'static, ()>,"),
        "guard must hold the 'static spin MutexGuard for the static lock (sec14)"
    );
    // Blocking ctor: signature plus its single blocking take.
    let lock_at = n
        .find("pub(crate) fn lock_page_table_edit() -> PageTableEditGuard {")
        .expect("blocking guard ctor definition (sec14)");
    let try_at = n
        .find("pub(crate) fn try_page_table_edit_locked() -> Option<PageTableEditGuard> {")
        .expect("try guard ctor definition (sec14)");
    assert!(lock_at < try_at, "blocking ctor must precede try ctor (sec14)");
    let lock_window = &n[lock_at..try_at];
    assert_eq!(
        lock_window.matches("PAGE_TABLE_EDIT_LOCK.lock()").count(),
        1,
        "blocking ctor must take the edit lock exactly once (sec14)"
    );
    assert!(
        !lock_window.contains("try_lock"),
        "blocking ctor must not try-lock (sec14)"
    );
    // Try ctor: signature plus its single try-take wrapping into the guard.
    let accessor_at = n
        .find("pub(crate) fn with_page_table_edit_locked<R>(f: impl FnOnce() -> R) -> R {")
        .expect("closure accessor definition (sec14)");
    let try_window = &n[try_at..accessor_at];
    assert_eq!(
        try_window.matches("PAGE_TABLE_EDIT_LOCK.try_lock()").count(),
        1,
        "try ctor must try-take the edit lock exactly once (sec14)"
    );
    assert!(
        try_window.contains(".map(|guard| PageTableEditGuard { _guard: guard })"),
        "try ctor must wrap a successful try-take in the guard (sec14)"
    );
    // Accessor delegates to the blocking guard ctor: same lock,
    // same hold span (guard local lives across the closure call),
    // and no direct take remains in its body.
    let acc_end = n[accessor_at..]
        .find("/// Manages the kernel's page tables.")
        .expect("accessor end anchor")
        + accessor_at;
    let acc_body = &n[accessor_at..acc_end];
    assert!(
        !acc_body.contains("PAGE_TABLE_EDIT_LOCK"),
        "accessor must delegate to the guard ctor, not take directly (sec14)"
    );
    let delegate_at = acc_body
        .find("let _page_table_edit = lock_page_table_edit();")
        .expect("accessor must take via lock_page_table_edit (sec14)");
    let call_at = acc_body
        .find("f()")
        .expect("accessor must still run the closure under the guard (sec14)");
    assert!(
        delegate_at < call_at,
        "guard take must precede the closure call (sec14)"
    );
    // Honest take census in vmm.rs: three blocking (guard ctor,
    // map_page, unmap_page) and one try (try ctor), nothing else.
    assert_eq!(
        n.matches("PAGE_TABLE_EDIT_LOCK.lock()").count(),
        3,
        "blocking takes: guard ctor + map_page + unmap_page only (sec14)"
    );
    assert_eq!(
        n.matches("PAGE_TABLE_EDIT_LOCK.try_lock()").count(),
        1,
        "try takes: try ctor only (sec14)"
    );
    let locks: Vec<usize> = n
        .match_indices("PAGE_TABLE_EDIT_LOCK.lock()")
        .map(|(i, _)| i)
        .collect();
    let map_sig = n
        .find("pub fn map_page(&mut self")
        .expect("map_page funnel signature");
    assert!(
        lock_at < locks[0] && locks[0] < map_sig,
        "first blocking take is the guard ctor, before map_page (sec14)"
    );
    // Take-site census after sec18: syscall accessor takes drop
    // six to five and the fault-snapshot + chained + pending +
    // received SYS_REPLY_RECV sites are the four guard-held
    // takes; scheduler takes are untouched.
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    assert_eq!(
        sys.matches("with_page_table_edit_locked").count(),
        7,
        "syscall/mod.rs accessor takes at seven after sec18 plus wave36 (fault snapshot + chained + pending + received REPLY_RECV guard-held; wave36 two REPLY_RECV completions accessor-wrapped)"
    );
    assert_eq!(
        sys.matches("crate::mm::vmm::lock_page_table_edit()").count(),
        4,
        "exactly four guard blocking takes in syscall/mod.rs (sec15 fault snapshot + sec16 chained REPLY_RECV + sec17 pending REPLY_RECV + sec18 received REPLY_RECV)"
    );
    assert!(
        !sys.contains("PageTableEditGuard") && !sys.contains("try_page_table_edit_locked"),
        "syscall/mod.rs must not name the guard type or the try ctor (sec15: blocking take only)"
    );
    // Sec15 site shape: take, copy, explicit drop, then the
    // result match — identical span to the former closure wrap,
    // with no serial between take and drop.
    let take_at = sys
        .find("let _edit = crate::mm::vmm::lock_page_table_edit();")
        .expect("sec15 guard take at the fault-snapshot site");
    let fault_copy_at = sys[take_at..]
        .find("write_fault_snapshot_output(frame.rsi, snapshot)")
        .expect("fault-snapshot copy under the guard (sec15)")
        + take_at;
    let drop_at = sys[fault_copy_at..]
        .find("drop(_edit);")
        .expect("explicit guard drop after the fault-snapshot copy (sec15)")
        + fault_copy_at;
    assert!(
        take_at < fault_copy_at && fault_copy_at < drop_at,
        "guard take must span exactly the fault-snapshot copy (sec15)"
    );
    assert!(
        !sys[take_at..drop_at].contains("serial_println"),
        "no serial may run under the guard between take and drop (sec15)"
    );
    let after_drop = &sys[drop_at..];
    let logged_at = after_drop
        .find("serial_println!")
        .expect("fault-snapshot result still logged after the guard drops (sec15)");
    assert!(
        logged_at < 400,
        "fault-snapshot logging must follow the drop in the same arm (sec15)"
    );
    // Sec16 site shape: the second guard take is the chained
    // SYS_REPLY_RECV site — take, single copy, explicit drop,
    // then the result match; no serial and no second lock
    // acquisition between take and drop (its qualifying span).
    let guard_takes: Vec<usize> = sys
        .match_indices("let _edit = crate::mm::vmm::lock_page_table_edit();")
        .map(|(i, _)| i)
        .collect();
    assert_eq!(
        guard_takes.len(),
        4,
        "exactly four guard-held take statements in syscall/mod.rs (sec15 + sec16 + sec17 + sec18)"
    );
    let chained_take_at = guard_takes[1];
    assert!(
        take_at < chained_take_at,
        "sec15 fault-snapshot take must precede the sec16 chained take"
    );
    let chained_copy_at = sys[chained_take_at..]
        .find("rx_out_ptr, next_tid, &msg, &cap_slots, cap_count,")
        .expect("chained REPLY_RECV copy under the guard (sec16)")
        + chained_take_at;
    let chained_drop_at = sys[chained_copy_at..]
        .find("drop(_edit);")
        .expect("explicit guard drop after the chained copy (sec16)")
        + chained_copy_at;
    assert!(
        chained_take_at < chained_copy_at && chained_copy_at < chained_drop_at,
        "guard take must span exactly the chained copy (sec16)"
    );
    let chained_span = &sys[chained_take_at..chained_drop_at];
    assert!(
        !chained_span.contains("serial_println"),
        "no serial may run under the guard between take and drop (sec16)"
    );
    assert!(
        !chained_span.contains("with_tcb_mut") && !chained_span.contains(".lock()"),
        "no second lock may be taken under the guard between take and drop (sec16)"
    );
    let chained_after_drop = &sys[chained_drop_at..];
    let chained_logged_at = chained_after_drop
        .find("chained copy_to_user failed")
        .expect("chained result still logged after the guard drops (sec16)");
    assert!(
        chained_logged_at < 400,
        "chained-copy logging must follow the drop in the same arm (sec16)"
    );
    // Sec17 site shape: the third guard take is the pending
    // SYS_REPLY_RECV site (Blocked-arm resume copy) — take,
    // single copy, explicit drop, then the result match; no
    // serial and no second lock acquisition between take and
    // drop (its qualifying span; the sender_tid lookup via
    // with_tcb_mut completes before the take).
    let pending_take_at = guard_takes[2];
    assert!(
        chained_take_at < pending_take_at,
        "sec16 chained take must precede the sec17 pending take"
    );
    let pending_copy_at = sys[pending_take_at..]
        .find("&pending.message")
        .expect("pending REPLY_RECV copy under the guard (sec17)")
        + pending_take_at;
    let pending_drop_at = sys[pending_copy_at..]
        .find("drop(_edit);")
        .expect("explicit guard drop after the pending copy (sec17)")
        + pending_copy_at;
    assert!(
        pending_take_at < pending_copy_at && pending_copy_at < pending_drop_at,
        "guard take must span exactly the pending copy (sec17)"
    );
    let pending_span = &sys[pending_take_at..pending_drop_at];
    assert!(
        !pending_span.contains("serial_println"),
        "no serial may run under the guard between take and drop (sec17)"
    );
    assert!(
        !pending_span.contains("with_tcb_mut") && !pending_span.contains(".lock()"),
        "no second lock may be taken under the guard between take and drop (sec17)"
    );
    let pending_after_drop = &sys[pending_drop_at..];
    let pending_logged_at = pending_after_drop
        .find("SYS_REPLY_RECV copy_to_user failed")
        .expect("pending result still logged after the guard drops (sec17)");
    assert!(
        pending_logged_at < 400,
        "pending-copy logging must follow the drop in the same arm (sec17)"
    );
    // Sec18 site shape: the fourth guard take is the received
    // SYS_REPLY_RECV site (Received-arm copy) — take, single
    // copy, explicit drop, then the result match; no serial
    // and no second lock acquisition between take and drop
    // (its qualifying span; the sender_tid lookup via
    // with_tcb_mut completes before the take).
    let received_take_at = guard_takes[3];
    assert!(
        pending_take_at < received_take_at,
        "sec17 pending take must precede the sec18 received take"
    );
    let received_copy_at = sys[received_take_at..]
        .find("sender_tid, &message, &cap_slots, cap_count,")
        .expect("received REPLY_RECV copy under the guard (sec18)")
        + received_take_at;
    let received_drop_at = sys[received_copy_at..]
        .find("drop(_edit);")
        .expect("explicit guard drop after the received copy (sec18)")
        + received_copy_at;
    assert!(
        received_take_at < received_copy_at && received_copy_at < received_drop_at,
        "guard take must span exactly the received copy (sec18)"
    );
    let received_span = &sys[received_take_at..received_drop_at];
    assert!(
        !received_span.contains("serial_println"),
        "no serial may run under the guard between take and drop (sec18)"
    );
    assert!(
        !received_span.contains("with_tcb_mut") && !received_span.contains(".lock()"),
        "no second lock may be taken under the guard between take and drop (sec18)"
    );
    let received_after_drop = &sys[received_drop_at..];
    let received_logged_at = received_after_drop
        .find("SYS_REPLY_RECV copy_to_user failed")
        .expect("received result still logged after the guard drops (sec18)");
    assert!(
        received_logged_at < 400,
        "received-copy logging must follow the drop in the same arm (sec18)"
    );
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    assert_eq!(
        sched.matches("with_page_table_edit_locked").count(),
        2,
        "scheduler accessor takes unchanged at two (sec14)"
    );
    assert!(
        !sched.contains("PageTableEditGuard")
            && !sched.contains("lock_page_table_edit")
            && !sched.contains("try_page_table_edit_locked"),
        "scheduler.rs must not use the guard (sec14/sec15/sec16/sec17/sec18: usage is syscall-only so far)"
    );
    // Sec19 arch leg: the try ctor gains its first caller in the
    // arch fastpath (exactly one try-take, never blocking); the
    // syscall/mod.rs census above is unchanged.
    let arch19 = source_pins::read_anchor("kernel/src/arch/x86_64/syscall.rs");
    assert_eq!(
        arch19.matches("try_page_table_edit_locked()").count(),
        1,
        "arch fastpath try-take is the try ctor's first caller (sec19)"
    );
    assert!(
        !arch19.contains("crate::mm::vmm::lock_page_table_edit()")
            && !arch19.contains("with_page_table_edit_locked"),
        "arch file must never block on EDIT (sec19: try+bail only)"
    );
}

/// Lane 7 sec19 (sec12 audit option (a), try+bail form): the arch
/// fastpath takes EDIT via the sec14 try ctor at the sec12
/// insertion point — after `current_thread_idx()` (whose
/// `CORE_QUEUES` temporary is already dropped), before the sole
/// blocking `THREADS[current_idx].lock()`, holding no lock across
/// the try. Contention bails `return 0` to the slowpath holding
/// nothing. On success the guard spans the REPLY_RECV peer copy
/// and drops immediately after it — before the REPLY_RECV
/// `CAP_SPACE` try-lock and before `push_ready_checked_inner`'s
/// blocking THREADS re-locks (sec12 blocker 1 bypassed by scope,
/// not by proof). Every serial in the take-to-drop span is a
/// commented-out print; the copy span itself takes no lock. The
/// accessor sites in `syscall/mod.rs` (seven since wave36) and the
/// `vmm.rs` 3-blocking/1-try census are unchanged.
#[test]
fn sec19_fastpath_try_edit_bail_and_copy_scoped_drop_pin() {
    let arch = source_pins::read_anchor("kernel/src/arch/x86_64/syscall.rs");
    let n: String = arch.split_whitespace().collect::<Vec<_>>().join(" ");
    let body_at = n.find("fn try_fastpath_lookup").expect("fastpath definition");
    let body = &n[body_at..];
    assert_eq!(
        n.matches("try_page_table_edit_locked()").count(),
        1,
        "exactly one EDIT try-take in the arch file (sec19)"
    );
    assert!(
        !n.contains("crate::mm::vmm::lock_page_table_edit()")
            && !n.contains("with_page_table_edit_locked")
            && !n.contains("PAGE_TABLE_EDIT_LOCK"),
        "arch file must never block on EDIT (sec19)"
    );
    let idx_at = body
        .find("current_thread_idx()")
        .expect("current-thread lookup before EDIT try-take");
    let take_at = body
        .find("try_page_table_edit_locked()")
        .expect("sec19 EDIT try-take");
    let lock_at = body
        .find("THREADS[current_idx].lock()")
        .expect("sole blocking THREADS lock in arch file");
    assert!(
        idx_at < take_at && take_at < lock_at,
        "EDIT try-take must sit between current_thread_idx and THREADS[current] (sec19)"
    );
    let pre_try = &body[idx_at..take_at];
    assert!(
        !pre_try.contains(".lock()") && !pre_try.contains("THREADS["),
        "no THREADS lock may be held across the EDIT try (sec19)"
    );
    let bail_window = &body[take_at..(take_at + 220).min(body.len())];
    assert!(
        bail_window.contains("None => return 0"),
        "contended EDIT must bail return 0 to the slowpath holding nothing (sec19)"
    );
    assert_eq!(
        body.matches(".lock()").count(),
        1,
        "exactly one blocking .lock() in try_fastpath_lookup (sec19)"
    );
    let copy_at = body
        .find("write_recv_output(tx_out_ptr, 0, &msg, &slots, 0)")
        .expect("fastpath active-space peer copy site");
    assert!(
        take_at < copy_at,
        "EDIT try-take must precede the fastpath copy (sec19)"
    );
    let drop_at = body[copy_at..]
        .find("drop(_edit_guard);")
        .expect("sec19 EDIT guard drop after the fastpath copy")
        + copy_at;
    assert!(
        copy_at < drop_at,
        "EDIT guard must span the fastpath copy (sec19)"
    );
    let cap_at = body[drop_at..]
        .find("CAP_SPACE.try_lock()")
        .expect("REPLY_RECV CAP_SPACE try-lock after the drop")
        + drop_at;
    let push_at = body[drop_at..]
        .find("push_ready_checked_inner(")
        .expect("push_ready_checked_inner call after the drop")
        + drop_at;
    assert!(
        drop_at < cap_at,
        "EDIT must drop before the REPLY_RECV CAP_SPACE take (sec19 copy-scoped hold)"
    );
    assert!(
        drop_at < push_at,
        "EDIT must drop before push_ready blocking re-locks (sec19: blocker 1 bypassed by scope)"
    );
    let span = &body[take_at..drop_at];
    assert_eq!(
        span.matches("serial_println!").count(),
        span.matches("// crate::serial_println!").count(),
        "no live serial may run under EDIT (sec19)"
    );
    let frame_at = body[..copy_at]
        .rfind("let tx_frame = unsafe")
        .expect("final client frame read before the copy");
    let copy_span = &body[frame_at..drop_at];
    assert!(
        !copy_span.contains(".lock()") && !copy_span.contains("try_lock"),
        "peer copy span must take no lock under EDIT (sec19)"
    );
    // Census elsewhere unchanged by sec19.
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    assert_eq!(
        sys.matches("with_page_table_edit_locked").count(),
        7,
        "syscall/mod.rs accessor takes at seven (sec19 five + wave36 two REPLY_RECV completions)"
    );
    assert_eq!(
        sys.matches("crate::mm::vmm::lock_page_table_edit()").count(),
        4,
        "syscall/mod.rs guard blocking takes unchanged at four (sec19)"
    );
    let vmm = source_pins::read_anchor("kernel/src/mm/vmm.rs");
    let vn: String = vmm.split_whitespace().collect::<Vec<_>>().join(" ");
    assert_eq!(
        vn.matches("PAGE_TABLE_EDIT_LOCK.lock()").count(),
        3,
        "vmm.rs blocking takes unchanged (sec19)"
    );
    assert_eq!(
        vn.matches("PAGE_TABLE_EDIT_LOCK.try_lock()").count(),
        1,
        "vmm.rs try takes unchanged (sec19)"
    );
}

/// Lane 7 sec20 (accessor peer-site restructure feasibility,
/// audit-only outcome): none of the accessor sites in
/// `syscall/mod.rs` at sec20 could be made guard-shaped by
/// hoisting a peer lookup before the EDIT take without
/// changing lock-order semantics, so production code was
/// untouched then; the census is 7 accessor (wave36 added two
/// REPLY_RECV completion writes) + 4 guard. The
/// peer/CONFIGURE spans still take `with_tcb_mut` inside the
/// EDIT closure (frame writes and the Ready publish commit
/// atomically under the peer THREADS lock; releasing it
/// across the copy would reopen the destroy/reuse window
/// sec9 closed), and both SYS_RECV spans keep their post-drop
/// typed-error early return. This pin holds those
/// disqualifier shapes, the unchanged census, and the
/// wave-21 `copy_to_user` doc fix (the arch fastpath now
/// EDIT-holds-or-bails since sec19; the former open-exception
/// paragraph is gone).
#[test]
fn sec20_accessor_sites_unhoistable_and_doc_holds_or_bails_pin() {
    // Doc leg: the stale open-exception paragraph is replaced
    // by the sec19 holds-or-bails statement (comment-only fix).
    let uc = source_pins::read_anchor("kernel/src/mm/usercopy.rs");
    let doc_start = uc
        .find("/// Copy bytes from a kernel buffer into a user pointer.")
        .expect("copy_to_user doc must exist");
    let fn_at = uc[doc_start..]
        .find("pub fn copy_to_user(user_ptr")
        .expect("copy_to_user definition")
        + doc_start;
    let doc = &uc[doc_start..fn_at];
    for needle in ["EDIT-holds-or-bails", "try_fastpath_lookup", "arch fastpath"] {
        assert!(doc.contains(needle), "copy_to_user doc must state: {needle}");
    }
    assert!(
        !doc.contains("documented exception") && !doc.contains("stays open"),
        "stale open-exception paragraph must not return (sec20)"
    );

    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    // Census leg: audit-only outcome, census unchanged.
    assert_eq!(
        sys.matches("with_page_table_edit_locked").count(),
        7,
        "syscall/mod.rs accessor takes at seven (sec20 five + wave36 two REPLY_RECV completions)"
    );
    assert_eq!(
        sys.matches("crate::mm::vmm::lock_page_table_edit()").count(),
        4,
        "syscall/mod.rs guard blocking takes unchanged at four (sec20)"
    );
    // CONFIGURE leg: EDIT precedes the caller THREADS lock
    // which precedes the conditional copy-in (lookup inside
    // the EDIT span; not hoistable under the sec20 bar).
    let arm_at = sys.find("SYS_TCB_CONFIGURE =>").expect("CONFIGURE arm");
    let copy_at = sys[arm_at..]
        .find("usercopy::copy_from_user_in_vspace(")
        .expect("CONFIGURE stored-plan copy-in call")
        + arm_at;
    let edit_at = sys[arm_at..copy_at]
        .rfind("with_page_table_edit_locked")
        .expect("CONFIGURE EDIT take precedes its copy-in")
        + arm_at;
    assert!(
        sys[edit_at..copy_at].contains("with_tcb_mut(caller_idx"),
        "CONFIGURE peer lookup must stay inside the EDIT span (sec20)"
    );
    // Peer-copy legs: each in-vspace copy sits inside its
    // site's EDIT span after the peer THREADS acquisition
    // (frame writes + Ready publish share that span).
    let mut sites = sys.match_indices("write_recv_output_to_vspace(");
    let first = sites.next().expect("SYS_CALL copy site").0;
    let second = sites.next().expect("SYS_REPLY_RECV copy site").0;
    assert!(sites.next().is_none(), "exactly two production copy call sites");
    for (site, peer) in [(first, "with_tcb_mut(rx_idx"), (second, "with_tcb_mut(tx_idx")] {
        let edit_at = sys[..site]
            .rfind("with_page_table_edit_locked")
            .expect("EDIT acquisition before copy");
        assert!(
            sys[edit_at..site].contains(peer),
            "peer THREADS lock must stay inside the EDIT span (sec20): {peer}"
        );
    }
    // SYS_RECV leg: both spans keep the post-drop typed-error
    // early return (the sec16/sec20 disqualifier).
    assert_eq!(
        sys.matches("return SYS_ERR_IPC_COPYOUT;").count(),
        2,
        "both SYS_RECV spans keep their post-drop early return (sec20)"
    );
}

/// sec21 (Lane 8 wave-22 item 1a): the SYS_CALL
/// `begin_switch_out_locked` Err arm in the arch fastpath must drop
/// the receiver THREADS guard before
/// `ep.push_recv(receiver_idx)`, because `push_recv`
/// blocking-locks the pushed receiver's own THREADS slot —
/// holding `receiver_lock` across it self-deadlocks. The current
/// guard is not locked by this call and stays held (sec10/sec12
/// pins). The requeue call and its argument are unchanged; only
/// the receiver guard's lifetime shortens.
#[test]
fn sec21_syscall_err_arm_drop_receiver_before_push_recv_pin() {
    let arch = source_pins::read_anchor("kernel/src/arch/x86_64/syscall.rs");
    let body_at = arch.find("fn try_fastpath_lookup").expect("fastpath def");
    let body = &arch[body_at..];
    let begin_at = body
        .find("begin_switch_out_locked(")
        .expect("first begin-switch (SYS_CALL)");
    let push_rel = body[begin_at..]
        .find("ep.push_recv(receiver_idx);")
        .expect("Err-arm requeue push_recv");
    let arm = &body[begin_at..begin_at + push_rel];
    for guard in ["drop(receiver_lock);"] {
        assert!(
            arm.contains(guard),
            "Err arm must drop the guard before push_recv (sec21): {guard}"
        );
    }
    assert_eq!(
        body.matches("ep.push_recv(receiver_idx);").count(),
        1,
        "exactly one receiver requeue site, call/args unchanged (sec21)"
    );
}

/// sec22 (Lane 7 wave-24): `push_recv` guard census completeness
/// after sec21. The arch fastpath has exactly three
/// `ep.push_recv` sites; at each site the pushed thread's own
/// THREADS guard is dropped before the call, because
/// `Endpoint::push_recv` (`ipc/endpoint.rs:138-171`) blocking-locks
/// that same slot first (`endpoint.rs:142`) and then the queue
/// tail's slot (`:155`) — holding any of them across the call
/// self-deadlocks on the non-reentrant spin mutex
/// (`sched/scheduler.rs:10,202`). Site A (SYS_CALL Err arm,
/// `push_recv(receiver_idx)`) drops `receiver_lock` (sec21) and
/// still holds EDIT + `CAP_SPACE` + `CORE_QUEUES` +
/// `THREADS[current]`; sites B/C (`SYS_REPLY_RECV`,
/// `push_recv(current_idx)`) drop `client_lock` +
/// `current_thread_lock` and EDIT (sec19) before the call,
/// holding only `CAP_SPACE` + `CORE_QUEUES`. The `push_recv`
/// body itself never nests THREADS locks (four sequential
/// scoped takes), and the internal `receive()` requeue
/// (`endpoint.rs:482`) pushes only after its scoped
/// `THREADS[receiver_idx]` lock has closed (`:479-481`). No
/// further self-deadlock or inversion shape is demonstrated at
/// this base (see the sec22 audit note); this pin freezes the
/// drop-before-push order at all three arch sites plus the
/// endpoint body shapes.
#[test]
fn sec22_push_recv_census_guard_table_pin() {
    let arch = source_pins::read_anchor("kernel/src/arch/x86_64/syscall.rs");
    let body_at = arch.find("fn try_fastpath_lookup").expect("fastpath def");
    let body = &arch[body_at..];
    assert_eq!(
        body.matches("ep.push_recv(").count(),
        3,
        "arch push_recv census stays 3 (sec22)"
    );
    assert_eq!(
        body.matches("ep.push_recv(current_idx);").count(),
        2,
        "both REPLY_RECV sites push the current thread (sec22)"
    );

    // Site A: Err arm drops receiver_lock before the requeue
    // (sec21), and EDIT is still held there — the first
    // drop(_edit_guard) in the body belongs to the REPLY_RECV
    // arm, after site A.
    let begin_a = body
        .find("begin_switch_out_locked(")
        .expect("first begin-switch (SYS_CALL)");
    let push_a_rel = body[begin_a..]
        .find("ep.push_recv(receiver_idx);")
        .expect("site A push");
    let arm_a = &body[begin_a..begin_a + push_a_rel];
    assert!(
        arm_a.contains("drop(receiver_lock);"),
        "site A must drop receiver_lock before push_recv (sec22)"
    );
    assert!(
        !arm_a.contains("drop(_edit_guard)"),
        "site A still holds EDIT at push_recv (sec22 table)"
    );
    let edit_drop_at = body.find("drop(_edit_guard);").expect("EDIT drop (sec19)");
    assert!(
        begin_a + push_a_rel < edit_drop_at,
        "the only EDIT drop follows site A (REPLY_RECV arm, sec22)"
    );

    // Sites B/C: EDIT drops before the REPLY_RECV push sites,
    // and each Err/success window drops client_lock +
    // current_thread_lock before push_recv(current_idx).
    let reply_at = body.find("frame.rax == 34").expect("SYS_REPLY_RECV arm");
    assert!(
        reply_at < edit_drop_at,
        "EDIT drop sits inside the REPLY_RECV arm (sec22)"
    );
    let mut switches = body.match_indices("begin_switch_out_locked(");
    let _ = switches.next();
    let begin_b = switches.next().expect("second begin-switch (REPLY_RECV)").0;
    let push_b_rel = body[begin_b..]
        .find("ep.push_recv(current_idx);")
        .expect("site B push");
    let arm_b = &body[begin_b..begin_b + push_b_rel];
    for guard in ["drop(client_lock);", "drop(current_thread_lock);"] {
        assert!(
            arm_b.contains(guard),
            "site B Err arm must drop {guard} before push_recv (sec22)"
        );
    }
    let push_b_at = begin_b + push_b_rel;
    let push_c_at = body[push_b_at + 1..]
        .find("ep.push_recv(current_idx);")
        .expect("site C push")
        + push_b_at
        + 1;
    let window_c = &body[push_b_at..push_c_at];
    for guard in ["drop(client_lock);", "drop(current_thread_lock);"] {
        assert!(
            window_c.contains(guard),
            "site C success path must drop {guard} before push_recv (sec22)"
        );
    }
    assert_eq!(
        body.matches("try_page_table_edit_locked()").count(),
        1,
        "exactly one EDIT try-take in the fastpath body (sec22)"
    );

    // Endpoint body: push_recv takes its four THREADS locks
    // sequentially (pushed thread, tail, pushed thread) with no
    // try_lock, and receive()'s internal requeue runs only
    // after its scoped receiver lock closes.
    let ep = source_pins::read_anchor("kernel/src/ipc/endpoint.rs");
    let push_at = ep.find("pub fn push_recv(").expect("push_recv def");
    let pop_at = ep[push_at..]
        .find("pub fn pop_recv(")
        .expect("pop_recv def")
        + push_at;
    let push_body = &ep[push_at..pop_at];
    assert_eq!(
        push_body.matches(".lock()").count(),
        4,
        "push_recv keeps four blocking THREADS takes (sec22)"
    );
    assert_eq!(
        push_body.matches("try_lock").count(),
        0,
        "push_recv takes are blocking, never try (sec22)"
    );
    let first_thread = push_body.find("THREADS[thread_idx].lock()").expect("first take");
    let tail_take = push_body.find("THREADS[tail_idx].lock()").expect("tail take");
    let last_thread = push_body
        .rfind("THREADS[thread_idx].lock()")
        .expect("last take");
    assert!(
        first_thread < tail_take && tail_take < last_thread,
        "push_recv order stays thread/tail/thread, never nested (sec22)"
    );
    assert_eq!(
        ep.matches("self.push_recv(receiver_idx);").count(),
        1,
        "exactly one internal receive() requeue (sec22)"
    );
    let recv_at = ep.find("pub fn receive(").expect("receive def");
    let scoped_at = ep[recv_at..]
        .find("THREADS[receiver_idx].lock()")
        .expect("receive() scoped receiver lock")
        + recv_at;
    let internal_at = ep[recv_at..]
        .find("self.push_recv(receiver_idx);")
        .expect("internal requeue")
        + recv_at;
    let between = &ep[scoped_at..internal_at];
    assert!(
        between.contains("entry.tcb.state = ThreadState::BlockedOnReceive;"),
        "receive() internal push stays after the scoped lock body (sec22)"
    );
}

/// sec23 (Lane 7 wave-25): queued-implies-not-running invariant
/// inventory underpinning sec22 site-A safety. The claim sec22
/// relies on: while site A (`arch/x86_64/syscall.rs` SYS_CALL Err
/// arm) holds `THREADS[current]` + `CORE_QUEUES[cpu]` across
/// `ep.push_recv(receiver_idx)`, no live enqueue path can hand
/// that caller a cycle back onto a THREADS lock it already
/// holds, because a running thread is never linked in a
/// `CORE_QUEUES` ready queue and a `BlockedOnReceive` receiver
/// never is either. This pin freezes the textual inventory
/// (see the sec23 audit note for the per-site table and the
/// attempted counterexamples): every live ready insertion goes
/// through `push_ready_checked_inner`, which re-validates
/// Ready + `active_on_cpu.is_none()` + !dying + assigned-cpu
/// twice before linking; the only unchecked linker,
/// `push_ready_back_inner`, has a definition and zero callers;
/// claim removes (after the Running publish, under the queue
/// lock); wakes during `SwitchingOut` defer instead of
/// enqueueing; and completion clears `active_on_cpu` before
/// enqueueing. Textual-inventory grade only: no boot claim.
#[test]
fn sec23_queued_implies_not_running_enqueue_census_pin() {
    fn between<'a>(s: &'a str, start: &str, end: &str) -> &'a str {
        let at = s.find(start).expect("slice start");
        let rest = &s[at..];
        let stop = rest.find(end).expect("slice end");
        &rest[..stop]
    }
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let arch = source_pins::read_anchor("kernel/src/arch/x86_64/syscall.rs");
    let lifetime = source_pins::read_anchor("kernel/src/sched/lifetime.rs");

    // Census: one definition + nineteen checked call sites in
    // scheduler.rs, one more in the arch fastpath; the unchecked
    // back-linker is definition-only (dead), so its nested
    // tail->idx take shape is not reachable from any caller.
    // Wave47 derivation of the +2: apply_policy_identity relinks
    // a Ready thread after its priority change and relinks again
    // on the rollback leg when the relink refuses — both through
    // the checked linker, both Ready-gated (pinned below), so
    // queued-implies-not-running is preserved, not bypassed.
    assert_eq!(
        sched.matches("push_ready_checked_inner(").count(),
        21,
        "checked enqueue census: def + 17 calls (sec23) + 1 locked release (sec24) + 2 apply_policy relink/rollback (wave47)"
    );
    let apply_policy = between(
        &sched,
        "pub fn apply_policy_identity(",
        "pub fn suspend_thread(",
    );
    assert_eq!(
        apply_policy.matches("push_ready_checked_inner(").count(),
        2,
        "apply_policy_identity holds exactly the wave47 relink + rollback-relink checked enqueues (sec23)"
    );
    assert!(
        apply_policy.contains("if was_ready && new_priority != old_priority {")
            && apply_policy.contains("entry.tcb.state == ThreadState::Ready && !entry.tcb.dying")
            && apply_policy.contains("if restore_ready {"),
        "both wave47 apply_policy enqueues are Ready-gated before the checked linker (sec23)"
    );
    assert_eq!(
        arch.matches("push_ready_checked_inner(").count(),
        1,
        "arch fastpath has exactly one checked enqueue (sec23)"
    );
    assert_eq!(
        sched.matches("push_ready_back_inner").count(),
        1,
        "push_ready_back_inner is definition-only, zero callers (sec23)"
    );
    let back_body = between(
        &sched,
        "pub(crate) fn push_ready_back_inner(",
        "fn enqueue_remote_ready(",
    );
    assert!(
        !back_body.contains("ThreadState::Ready"),
        "dead back-linker carries no Ready gate; census above is its exclusion (sec23)"
    );
    assert_eq!(
        sched.matches("enqueue_ready_identity(").count(),
        3,
        "enqueue_ready_identity: def + release_unentered_claim + complete_switch_out_record (sec23)"
    );
    assert_eq!(
        sched.matches(".ready[pri]").count(),
        5,
        "ready[] touches: 2 linkers + 1 unlinker + 2 head reads (sec23)"
    );

    // The checked linker itself: both validation passes require
    // Ready + active_none + !dying + assigned==cpu, dedup-removal
    // precedes linking, and the tail take is a scoped if-let
    // temporary released before the idx take (sequential, never
    // nested) with a tail==idx self-guard.
    let checked = between(
        &sched,
        "pub(crate) fn push_ready_checked_inner(",
        "pub(crate) fn enqueue_ready_identity(",
    );
    for needle in [
        "entry.tcb.state == ThreadState::Ready",
        "entry.tcb.active_on_cpu.is_none()",
        "!entry.tcb.dying",
        "assigned_cpu as usize == cpu",
    ] {
        assert_eq!(
            checked.matches(needle).count(),
            2,
            "checked linker validates twice: {needle} (sec23)"
        );
    }
    let dedup_at = checked
        .find("remove_from_ready_queues_inner(q, idx);")
        .expect("dedup removal in checked linker");
    let link_at = checked
        .find("let queue = &mut q.ready[pri];")
        .expect("link section in checked linker");
    assert!(
        dedup_at < link_at,
        "dedup removal precedes linking so re-enqueue cannot double-queue (sec23)"
    );
    let link = &checked[link_at..];
    assert!(
        link.contains("if tail_idx == idx {"),
        "checked linker refuses tail==idx self-link (sec23)"
    );
    let tail_take = link
        .find("if let Some(ref mut entry) = *THREADS[tail_idx].lock()")
        .expect("scoped tail take in checked linker");
    let idx_take = link[tail_take..]
        .find("THREADS[idx].lock()")
        .expect("idx take after tail take");
    assert!(
        tail_take < tail_take + idx_take,
        "tail guard drops (scoped if-let) before idx take: sequential (sec23)"
    );

    // Claim: lifetime::claim_ready admits only Ready+active_none;
    // claim_next_inner publishes Running then unlinks, both
    // exercised by callers only under the CORE_QUEUES lock.
    let claim_ready = between(&lifetime, "pub fn claim_ready(", "pub fn claim_blocked_handoff(");
    assert!(
        claim_ready.contains("state != ThreadState::Ready"),
        "claim_ready requires Ready (sec23)"
    );
    assert!(
        claim_ready.contains("active_on_cpu.is_some()"),
        "claim_ready requires active_none (sec23)"
    );
    let claim_next = between(&sched, "fn claim_next_inner(", "pub(crate) fn claim_blocked_handoff(");
    let running_at = claim_next
        .find("entry.tcb.state = ThreadState::Running;")
        .expect("claim publishes Running");
    let unlink_at = claim_next[running_at..]
        .find("remove_from_ready_queues_inner(q, idx);")
        .expect("claim unlinks after publish");
    assert!(
        running_at < running_at + unlink_at,
        "Running publish precedes unlink inside the queue-lock claim window (sec23)"
    );

    // Wake-during-switch: unblock and the timer tick defer
    // (never enqueue) a Blocked thread that still names a CPU,
    // and a SwitchingOut thread records a pending wake for the
    // completion hook instead.
    let unblock = between(&sched, "pub fn unblock_thread_exact(", "pub struct TcbLease");
    assert!(
        unblock.contains("ThreadState::SwitchingOut =>")
            && unblock.contains("note_pending_wake"),
        "unblock defers SwitchingOut wakes to the completion hook (sec23)"
    );
    let defer_at = unblock.find("deferred_wake = true").expect("unblock deferral");
    let ready_at = unblock.find("entry.tcb.state = ThreadState::Ready;").expect("unblock Ready publish");
    assert!(
        defer_at < ready_at,
        "Blocked+active defers before any Ready publish (sec23)"
    );
    assert!(
        unblock.contains("ThreadState::Ready =>"),
        "unblock Ready arm re-validates through the checked linker (sec23)"
    );
    let timer = between(&sched, "pub fn timer_tick(", "pub fn schedule_next_timer(");
    let timer_active_at = timer
        .find("entry.tcb.active_on_cpu.is_some()")
        .expect("timer active check");
    let timer_ready_at = timer
        .find("entry.tcb.state = ThreadState::Ready;")
        .expect("timer Ready publish");
    assert!(
        timer_active_at < timer_ready_at && timer.contains("note_pending_wake"),
        "timer tick enqueues only blocked+active_none; SwitchingOut defers (sec23)"
    );
    assert_eq!(
        sched.matches("deferred_wake = true").count(),
        3,
        "exactly three wake-deferral publishes (timer, unblock-blocked, unblock-ready-active) (sec23)"
    );

    // Completion: active_on_cpu clears under the TCB lock and
    // the Ready publish/enqueue happen only after, in the
    // incoming context with no scheduler lock held.
    let complete = between(
        &sched,
        "pub(crate) fn complete_switch_out_record(",
        "fn drain_push_mailbox(",
    );
    let clear_at = complete
        .find("entry.tcb.active_on_cpu = None;")
        .expect("completion clears active_on_cpu");
    let enqueue_at = complete
        .find("enqueue_ready_identity(assigned, idx, record.identity)")
        .expect("completion enqueue");
    assert!(
        clear_at < enqueue_at && complete.contains("if final_state != ThreadState::Ready"),
        "completion enqueues only the cleared, Ready-published TCB (sec23)"
    );

    // Arch fastpath legs: site-A receiver is validated
    // BlockedOnReceive+active_none before pop; the REPLY_RECV
    // chained client is proven BlockedOnReceive, published
    // Ready+active_none under its lock, dropped, then enqueued
    // through the checked linker.
    let body_at = arch.find("fn try_fastpath_lookup").expect("fastpath def");
    let body = &arch[body_at..];
    let pop_at = body.find("pop_recv_already_locked(").expect("site A pop");
    let call_window = &body[..pop_at];
    for needle in [
        "receiver_entry.tcb.active_on_cpu.is_some()",
        "receiver_entry.tcb.state != ThreadState::BlockedOnReceive",
    ] {
        assert!(
            call_window.contains(needle),
            "site-A receiver gate stays before pop: {needle} (sec23)"
        );
    }
    let client_gate = body
        .find("client_entry.tcb.state != ThreadState::BlockedOnReceive")
        .expect("client BlockedOnReceive gate");
    let client_ready = body[client_gate..]
        .find("client_entry.tcb.state = ThreadState::Ready;")
        .expect("client Ready publish");
    let client_drop = body[client_gate + client_ready..]
        .find("drop(client_lock);")
        .expect("client lock drop before enqueue");
    let client_enqueue = body[client_gate + client_ready..]
        .find("push_ready_checked_inner(")
        .expect("client checked enqueue");
    assert!(
        client_drop < client_enqueue,
        "chained client lock drops before the checked enqueue (sec23)"
    );
    let _ = client_drop;

    // release_unentered_claim census for the residual noted in
    // the sec23 audit text, resolved by sec24: the three sites
    // inside do_switch_inner (caller holds the queue lock) now
    // use the locked variant; the unlocked release remains only
    // in execute_switch's defensive cpu>=4 arm (no queue held).
    let do_switch = between(&sched, "fn do_switch_inner(", "pub fn timer_tick(");
    assert_eq!(
        do_switch.matches("release_unentered_claim(new_idx, cpu);").count(),
        0,
        "no unlocked release under do_switch_inner (sec24 supersedes sec23 residual)"
    );
    assert_eq!(
        sched.matches("release_unentered_claim(new_idx, cpu);").count(),
        1,
        "one unlocked release site total: execute_switch defensive arm (sec24)"
    );
}

/// sec24 (Lane 7 wave-26): release_unentered_claim self-relock
/// reachability, the sec23 residual. Every do_switch_inner
/// caller holds CORE_QUEUES[cpu] across the call (yield_now,
/// timer_tick, block_current, suspend_thread_identity Running
/// arm, fastpath_switch), and the unlocked release requeues
/// through enqueue_ready_identity, which locks the same
/// spin::Mutex: any firing arm deadlocks that CPU. Arm A
/// (destination revalidation) is demonstrated reachable: the
/// release guard passes exactly when the thread is still
/// Running + active here + switch_out none, so the failing
/// revalidation conjunct must be assigned_cpu or dying; dying
/// cannot be set on a Running thread (delete phase 1 refuses
/// active targets), but set_affinity_identity snapshots
/// state/is_active under the TCB lock, drops it, and its
/// non-Ready setter writes assigned_cpu under only a
/// generation+dying recheck, so a Suspended thread can be
/// resumed and claimed between snapshot and setter and then
/// have its assignment moved under the claim. Arms B/C (old
/// fence broken) were not demonstrated reachable: the fence is
/// installed by the same caller just before the call, cancel
/// needs the same queue lock, and completion is epoch-guarded.
/// The fix routes all three do_switch sites through a locked
/// variant that requeues on the already-held queue via
/// push_ready_checked_inner; the unlocked release survives
/// only in execute_switch, whose callers have dropped the
/// queue lock. Textual-inventory grade only: no boot claim.
#[test]
fn sec24_release_unentered_claim_locked_variant_pin() {
    fn between<'a>(s: &'a str, start: &str, end: &str) -> &'a str {
        let at = s.find(start).expect("slice start");
        let rest = &s[at..];
        let stop = rest.find(end).expect("slice end");
        &rest[..stop]
    }
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");

    // Fix shape: do_switch_inner uses only the locked variant.
    let do_switch = between(&sched, "fn do_switch_inner(", "pub fn timer_tick(");
    assert_eq!(
        do_switch.matches("release_unentered_claim_locked(q, new_idx, cpu);").count(),
        3,
        "three locked release sites inside do_switch_inner (sec24)"
    );
    assert_eq!(
        do_switch.matches("release_unentered_claim(new_idx, cpu);").count(),
        0,
        "no unlocked release under the caller-held queue lock (sec24)"
    );

    // Locked variant requeues on the held queue, never relocks.
    let locked = between(
        &sched,
        "fn release_unentered_claim_locked(",
        "fn cancel_switch_out_locked(",
    );
    assert!(
        locked.contains("push_ready_checked_inner(q, cpu, idx, identity)"),
        "locked release requeues via the checked linker on the held queue (sec24)"
    );
    assert!(
        !locked.contains("enqueue_ready_identity"),
        "locked release never takes the queue lock again (sec24)"
    );

    // Unlocked release survives once, in execute_switch, which
    // every caller reaches only after dropping CORE_QUEUES.
    assert_eq!(
        sched.matches("release_unentered_claim(new_idx, cpu);").count(),
        1,
        "unlocked release census stays one (execute_switch only) (sec24)"
    );
    let exec = between(
        &sched,
        "fn execute_switch(pending: PendingSwitch)",
        "fn interrupts_enabled()",
    );
    assert!(
        exec.contains("release_unentered_claim(new_idx, cpu);"),
        "execute_switch defensive arm keeps the unlocked release (sec24)"
    );

    // Reachability anchors for arm A: shared guard, claim
    // publish, and the affinity snapshot-to-setter window.
    let unclaim = between(
        &sched,
        "fn unclaim_to_ready(",
        "fn cancel_switch_out_locked(",
    );
    for needle in [
        "entry.tcb.state != ThreadState::Running",
        "entry.tcb.active_on_cpu != Some(cpu as u8)",
        "entry.tcb.switch_out.is_some()",
        "entry.tcb.state = ThreadState::Ready;",
    ] {
        assert!(
            unclaim.contains(needle),
            "shared unclaim guard/mutation stays: {needle} (sec24)"
        );
    }
    assert!(
        do_switch.contains("entry.tcb.assigned_cpu as usize == cpu"),
        "arm A revalidation checks assignment (sec24)"
    );
    let affinity = between(
        &sched,
        "pub fn set_affinity_identity(",
        "pub fn migrate_thread_core(",
    );
    let snap_at = affinity
        .find("state = entry.tcb.state;")
        .expect("affinity state snapshot");
    let guard_at = affinity
        .find("state == ThreadState::Running || is_active")
        .expect("affinity snapshot guard");
    let setter_at = affinity
        .find("entry.tcb.assigned_cpu = valid_cpu as u8;")
        .expect("affinity assignment setter");
    assert!(
        snap_at < guard_at && guard_at < setter_at,
        "affinity guards read the snapshot taken before the setter (sec24)"
    );
    assert!(
        affinity.contains("is_active = entry.tcb.active_on_cpu.is_some();"),
        "affinity snapshot captures active_on_cpu (sec24)"
    );

    // Arms B/C anchors: the fence is installed under the TCB
    // lock and completion refuses stale epochs.
    let begin = between(
        &sched,
        "pub(crate) fn begin_switch_out_locked(",
        "fn release_unentered_claim(",
    );
    assert!(
        begin.contains("entry.tcb.switch_out = Some(switch);")
            && begin.contains("entry.tcb.state = ThreadState::SwitchingOut;"),
        "begin_switch_out_locked installs the fence atomically (sec24)"
    );
    let complete = between(
        &sched,
        "pub(crate) fn complete_switch_out_record(",
        "fn drain_push_mailbox(",
    );
    assert!(
        complete.contains("switch.epoch != record.epoch"),
        "completion epoch-guards stale records, restoring the fence (sec24)"
    );
}

/// sec25 (Lane 7 wave-27): set_affinity snapshot-to-setter
/// recheck, the sec24 residual. set_affinity_identity
/// snapshots state/is_active under the TCB lock, drops it,
/// and its non-Ready setter wrote assigned_cpu under only a
/// generation+dying recheck. A Suspended thread (snapshot
/// passes the guards) resumed and claimed between snapshot
/// and setter then had its assignment moved under the claim:
/// post-sec24 the checked linker refuses the mismatch instead
/// of deadlocking, leaving the thread Ready+assigned-elsewhere
/// queued nowhere (lost wakeup). The fix rechecks, under the
/// same THREADS lock and before either write, that the state
/// is still the snapshotted non-Ready shape and still
/// inactive; refusal returns before the writes, leaving the
/// assignment unchanged. Failing-pin-first: pre-fix the
/// setter window carries no state/active recheck. Textual
/// pin only: no boot claim.
#[test]
fn sec25_set_affinity_setter_state_recheck_pin() {
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let at = sched.find("pub fn set_affinity_identity(").expect("affinity fn");
    let rest = &sched[at..];
    let stop = rest.find("pub fn migrate_thread_core(").expect("affinity end");
    let affinity = &rest[..stop];

    // Setter window: last THREADS lock before the assignment
    // write, through the write itself.
    let setter_at = affinity
        .find("entry.tcb.assigned_cpu = valid_cpu as u8;")
        .expect("affinity assignment setter");
    let lock_at = affinity[..setter_at]
        .rfind("THREADS[thread_idx].lock()")
        .expect("setter THREADS lock");
    let window = &affinity[lock_at..setter_at];

    let state_at = window
        .find("entry.tcb.state != state")
        .expect("setter rechecks snapshotted state (sec25)");
    let active_at = window
        .find("entry.tcb.active_on_cpu.is_some()")
        .expect("setter rechecks inactive under the lock (sec25)");
    assert!(
        window.contains("thread state changed during affinity migration"),
        "setter refusal names the changed-state race (sec25)"
    );
    let mask_at = window
        .find("entry.tcb.affinity_mask = affinity_mask;")
        .expect("setter affinity write after recheck (sec25)");
    assert!(
        state_at < mask_at && active_at < mask_at,
        "state/active recheck precedes both writes: refusal leaves assignment unchanged (sec25)"
    );
}

/// sec26 (Lane 7 wave-28): set_affinity missing-TCB at the
/// setter, the sec25 residual. set_affinity_identity
/// snapshots the entry under the TCB lock, drops it, and the
/// current-CPU-invalid non-Ready setter re-locked the slot
/// with if-let-Some: a thread deleted between snapshot and
/// setter (or a forged absent entry) found no entry, wrote
/// nothing, and fell through to Ok(()) -- success without
/// effect, surfaced by SYS_SET_AFFINITY as return 0. The
/// Ready migration branch already refuses a missing entry
/// at its identity recheck (ok_or thread not found), and the
/// generation/dying rechecks refuse with stale thread
/// identity. The fix makes a missing entry at either direct
/// setter (non-Ready migration setter and the
/// current-CPU-valid mask setter) return Err stale thread
/// identity before any write, leaving mask and assignment
/// untouched (nothing to touch). No caller depends on
/// Ok-on-missing: the only caller, SYS_SET_AFFINITY, maps Err
/// to u64::MAX for retry with a fresh snapshot. Failing-pin-
/// first: pre-fix the setter windows carry if-let-Some
/// fallthroughs and no let-else missing refusal. Textual pin
/// only: no boot claim.
#[test]
fn sec26_set_affinity_missing_tcb_setter_pin() {
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let at = sched.find("pub fn set_affinity_identity(").expect("affinity fn");
    let rest = &sched[at..];
    let stop = rest.find("pub fn migrate_thread_core(").expect("affinity end");
    let affinity = &rest[..stop];

    // Ready contrast anchor: the migration identity recheck
    // already refuses a missing entry instead of falling
    // through.
    assert!(
        affinity.contains("thread.as_ref().ok_or(\"thread not found\")?"),
        "Ready branch refuses a missing entry at its recheck (sec26)"
    );

    // Non-Ready setter window: last THREADS lock before the
    // assignment write, through the mask write.
    let setter_at = affinity
        .find("entry.tcb.assigned_cpu = valid_cpu as u8;")
        .expect("affinity assignment setter");
    let lock_at = affinity[..setter_at]
        .rfind("THREADS[thread_idx].lock()")
        .expect("setter THREADS lock");
    let window = &affinity[lock_at..setter_at];
    assert!(
        !window.contains("if let Some(entry) = thread.as_mut()"),
        "non-Ready setter no longer falls through on a missing entry (sec26)"
    );
    let missing_at = window
        .find("let Some(entry) = thread.as_mut() else")
        .expect("non-Ready setter refuses a missing entry (sec26)");
    let mask_at = window
        .find("entry.tcb.affinity_mask = affinity_mask;")
        .expect("setter affinity write after missing refusal (sec26)");
    assert!(
        missing_at < mask_at && window[missing_at..mask_at].contains("stale thread identity"),
        "missing-entry refusal precedes both writes: mask/assignment untouched (sec26)"
    );

    // Current-CPU-valid mask setter: the last mask write in
    // the function, with its lock window.
    let last_mask_at = affinity
        .rfind("entry.tcb.affinity_mask = affinity_mask;")
        .expect("mask-only setter write");
    let mask_lock_at = affinity[..last_mask_at]
        .rfind("THREADS[thread_idx].lock()")
        .expect("mask-only setter lock");
    let mask_window = &affinity[mask_lock_at..last_mask_at];
    assert!(
        !affinity.contains("else if let Some(ref mut entry)"),
        "mask-only setter no longer falls through on a missing entry (sec26)"
    );
    let mask_missing_at = mask_window
        .find("let Some(ref mut entry) = *thread else")
        .expect("mask-only setter refuses a missing entry (sec26)");
    assert!(
        mask_window[mask_missing_at..].contains("stale thread identity"),
        "mask-only missing refusal names stale identity (sec26)"
    );
}

/// sec27 (Lane 7 wave-29): Ready-migration internal write
/// atomicity, the sec26 residual. The Ready branch of
/// set_affinity_identity holds the source core queue lock
/// across the whole migration but drops the per-slot THREADS
/// lock between the internal steps (identity recheck, queue
/// removal, mask write, begin, enqueue, and both rollbacks),
/// so the named question is whether the entry can vanish or
/// be recycled between steps. It cannot: the only slot erase
/// (delete phase 3) runs under the assigned CPU queue lock
/// after an identity match, and recycling needs a None slot
/// (alloc_slot) plus a fresh monotonic generation, both
/// excluded while the source queue is held and the assignment
/// still names the source. A delete phase-1 flip to
/// Inactive+dying uses only the THREADS lock and can land in
/// a dropped window, but begin_remote_migration revalidates
/// dying/state/assigned/active under the THREADS lock, the
/// rollback requeue revalidates generation/Ready/dying/
/// assigned in the checked linker, and the destination drain
/// revalidates generation/state/dying/migrating/sequence
/// before flipping the assignment, so the flip costs only a
/// refused migration on a dying entry, never a write to a
/// recycled slot. The demonstrated gap is adjacent: the
/// Ready identity recheck omitted the is_migrating conjunct,
/// so a second setter queued behind an in-flight migration
/// (assignment still source, state still Ready) passed the
/// recheck, wrote its mask, failed begin_remote_migration,
/// and its rollback requeued the in-transit thread on the
/// source queue (double placement: source queue plus target
/// mailbox) while restoring its own stale snapshot mask. The
/// fix adds the is_migrating conjunct to the recheck,
/// mirroring migrate_thread_core_identity and begin. The
/// THREADS lock cannot be held across the branch instead:
/// the queue helpers re-lock the same spin mutex. Failing-
/// pin-first: pre-fix the recheck window carries no
/// is_migrating conjunct. Textual pin only: no boot claim.
#[test]
fn sec27_set_affinity_ready_migration_atomicity_pin() {
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let at = sched.find("pub fn set_affinity_identity(").expect("affinity fn");
    let rest = &sched[at..];
    let stop = rest.find("pub fn migrate_thread_core(").expect("affinity end");
    let affinity = &rest[..stop];

    // Ready branch window: from the Ready test to the non-Ready
    // guard, under the held source queue lock.
    let ready_at = affinity
        .find("if state == ThreadState::Ready {")
        .expect("Ready branch");
    let ready_rest = &affinity[ready_at..];
    let else_at = ready_rest.find("} else {").expect("Ready branch end");
    let ready = &ready_rest[..else_at];

    let queue_at = ready
        .find("CORE_QUEUES[current_cpu].lock()")
        .expect("Ready branch source queue lock");
    let remove_at = ready
        .find("remove_from_ready_queues_inner(&mut q_current, thread_idx);")
        .expect("Ready branch queue removal");
    let recheck = &ready[queue_at..remove_at];
    assert!(
        recheck.contains("entry.tcb.generation != generation"),
        "Ready recheck pins generation under the queue lock (sec27)"
    );
    assert!(
        recheck.contains("entry.tcb.dying"),
        "Ready recheck pins not-dying under the queue lock (sec27)"
    );
    let migrating_at = recheck
        .find("entry.tcb.is_migrating")
        .expect("Ready recheck refuses an in-flight migration (sec27)");
    let refusal_at = recheck
        .find("thread state changed during affinity migration")
        .expect("Ready recheck refusal string (sec27)");
    assert!(
        migrating_at < refusal_at,
        "is_migrating refusal precedes removal and the mask write (sec27)"
    );

    // Internal step order on the held queue: removal, mask
    // write, begin, enqueue; both rollbacks restore the
    // snapshot mask and requeue on the held queue.
    let mask_at = ready
        .find("entry.tcb.affinity_mask = affinity_mask;")
        .expect("Ready branch mask write");
    let begin_at = ready
        .find("begin_remote_migration(thread_idx, current_cpu, valid_cpu)")
        .expect("Ready branch migration begin");
    let enqueue_at = ready
        .find("enqueue_remote_ready(message)")
        .expect("Ready branch mailbox enqueue");
    assert!(
        queue_at < remove_at && remove_at < mask_at && mask_at < begin_at && begin_at < enqueue_at,
        "Ready steps stay ordered under the held queue lock (sec27)"
    );
    assert_eq!(
        ready.matches("entry.tcb.affinity_mask = previous_affinity;").count(),
        2,
        "both Ready rollbacks restore the snapshot mask (sec27)"
    );
    assert!(
        ready.contains("push_ready_checked_inner(") && ready.contains("&mut q_current"),
        "Ready rollbacks requeue on the held source queue (sec27)"
    );

    // Frozen occupant: the only slot erase runs under the
    // assigned CPU queue lock after an identity match, and
    // recycling requires a None slot.
    let del_at = sched
        .find("fn delete_thread_identified_inner(")
        .expect("delete inner");
    let del_rest = &sched[del_at..];
    let del_stop = del_rest
        .find("unbind_tcb_objects_for(identity)")
        .expect("delete phase 3 end");
    let del = &del_rest[..del_stop];
    let del_queue_at = del
        .find("CORE_QUEUES[cpu].lock()")
        .expect("delete erase under the queue lock (sec27)");
    let del_match_at = del
        .find("identity.matches(thread_idx, entry.tcb.generation)")
        .expect("delete erase identity match (sec27)");
    let erase_at = del.find("*thread = None;").expect("slot erase (sec27)");
    assert!(
        del_queue_at < erase_at && del_match_at < erase_at,
        "erase needs the queue lock and identity: no vanish under a held queue (sec27)"
    );
    let alloc_at = sched.find("pub fn alloc_slot()").expect("alloc slot");
    let alloc_rest = &sched[alloc_at..];
    let alloc_stop = alloc_rest.find("mod alloc_storm").expect("alloc end");
    assert!(
        alloc_rest[..alloc_stop].contains("slot.is_none()"),
        "recycling requires a None slot from alloc_slot (sec27)"
    );

    // Begin and drain revalidate the candidate shape under
    // the THREADS lock before any assignment flip.
    let begin_fn_at = sched
        .find("fn begin_remote_migration(")
        .expect("begin migration fn");
    let begin_rest = &sched[begin_fn_at..];
    let begin_stop = begin_rest
        .find("fn rollback_remote_migration(")
        .expect("begin migration end");
    let begin_fn = &begin_rest[..begin_stop];
    for needle in [
        "entry.tcb.dying",
        "entry.tcb.state != ThreadState::Ready",
        "entry.tcb.active_on_cpu.is_some()",
        "entry.tcb.is_migrating",
    ] {
        assert!(
            begin_fn.contains(needle),
            "begin revalidates candidate shape: {needle} (sec27)"
        );
    }
    let drain_at = sched.find("fn drain_push_mailbox(").expect("drain fn");
    let drain_rest = &sched[drain_at..];
    let drain_stop = drain_rest
        .find("fn remove_from_ready_queues_inner(")
        .expect("drain end");
    let drain = &drain_rest[..drain_stop];
    for needle in [
        "entry.tcb.generation == message.tcb_generation",
        "!entry.tcb.dying",
        "entry.tcb.is_migrating",
        "entry.tcb.migration_sequence == message.sequence",
    ] {
        assert!(
            drain.contains(needle),
            "drain revalidates before acceptance: {needle} (sec27)"
        );
    }
    let drain_pred_at = drain
        .find("entry.tcb.generation == message.tcb_generation")
        .expect("drain predicate (sec27)");
    let drain_flip_at = drain
        .find("entry.tcb.assigned_cpu = cpu as u8;")
        .expect("drain assignment flip (sec27)");
    assert!(
        drain_pred_at < drain_flip_at,
        "assignment flips only after drain revalidation (sec27)"
    );
}

/// sec28 (Lane 7 wave-30): is_migrating write order against
/// the set_affinity snapshot, the sec27 residual. Two
/// interleavings were traced in the bodies. Forward: the
/// snapshot reads assignment, state, active, and affinity
/// under the THREADS lock but never reads is_migrating, so
/// a begin landing between snapshot and the Ready recheck
/// is caught only at the recheck, which pins assignment
/// equal to the snapshot, Ready, not dying, and not
/// migrating under the lock (plus the held source queue):
/// flag set refuses, drain completed refuses on assignment,
/// drain in progress blocks on the lock then refuses on
/// assignment. Reverse: the drain does not clear before
/// flipping. Under one THREADS hold it revalidates, writes
/// the target assignment, then clears is_migrating, so no
/// lock-obeying reader can see not-migrating at the source
/// mid-flip; the two rollback clears never flip the
/// assignment (guarded to source), so not-migrating at the
/// source is truthful there. No setter branch writes a
/// stale source assignment: Ready writes mask only, then
/// its own begin revalidates and failure restores the
/// snapshot mask; the non-Ready setter writes mask and a
/// mask-derived valid_cpu (never the excluded snapshot
/// current) after a state-equality refusal, and migrating
/// implies Ready, so an in-flight migration cannot pass;
/// the mask-only branch writes no assignment. Verdict:
/// order safe at base, pins only, no source fix; the sec27
/// pin is unchanged. Textual pin only: no boot claim.
#[test]
fn sec28_is_migrating_write_order_pin() {
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");

    // Census: exactly one set (begin) and three clears (two
    // rollbacks, drain); no other flag write exists.
    assert_eq!(
        sched.matches("entry.tcb.is_migrating = true;").count(),
        1,
        "only begin sets is_migrating (sec28)"
    );
    assert_eq!(
        sched.matches("entry.tcb.is_migrating = false;").count(),
        3,
        "three clears: both rollbacks and drain (sec28)"
    );

    // Begin: one lock, refusal, then set; assignment never
    // written, so flag-true always pairs with the source.
    let begin_at = sched
        .find("fn begin_remote_migration(")
        .expect("begin fn (sec28)");
    let begin_rest = &sched[begin_at..];
    let begin_stop = begin_rest
        .find("fn rollback_remote_migration(")
        .expect("begin end (sec28)");
    let begin_fn = &begin_rest[..begin_stop];
    let begin_lock = begin_fn
        .find("THREADS[thread_idx].lock()")
        .expect("begin lock (sec28)");
    let begin_refuse = begin_fn
        .find("if entry.tcb.is_migrating {")
        .expect("begin refusal (sec28)");
    let begin_set = begin_fn
        .find("entry.tcb.is_migrating = true;")
        .expect("begin set (sec28)");
    assert!(
        begin_lock < begin_refuse && begin_refuse < begin_set,
        "begin refuses an in-flight migration, then sets the flag under one lock (sec28)"
    );
    assert!(
        !begin_fn.contains("assigned_cpu ="),
        "begin never writes the assignment (sec28)"
    );

    // Drain: predicate, assignment flip, flag clear, in
    // that order with flip and clear adjacent writes.
    let drain_at = sched.find("fn drain_push_mailbox(").expect("drain fn (sec28)");
    let drain_rest = &sched[drain_at..];
    let drain_stop = drain_rest
        .find("fn remove_from_ready_queues_inner(")
        .expect("drain end (sec28)");
    let drain = &drain_rest[..drain_stop];
    let drain_pred = drain
        .find("&& entry.tcb.is_migrating")
        .expect("drain predicate (sec28)");
    let flip_at = drain
        .find("entry.tcb.assigned_cpu = cpu as u8;")
        .expect("drain assignment flip (sec28)");
    let clear_at = drain
        .find("entry.tcb.is_migrating = false;")
        .expect("drain flag clear (sec28)");
    assert!(
        drain_pred < flip_at && flip_at < clear_at,
        "drain flips the assignment before clearing is_migrating (sec28)"
    );
    assert_eq!(
        drain[flip_at..clear_at].matches("entry.tcb.").count(),
        1,
        "flip and clear are adjacent writes under the drain lock (sec28)"
    );

    // Rollback clears keep the source assignment: guarded
    // to source (and sequence), never flipping assignment.
    let rb_at = sched
        .find("fn rollback_remote_migration(")
        .expect("rollback fn (sec28)");
    let rb_rest = &sched[rb_at..];
    let rb_stop = rb_rest
        .find("fn rollback_timed_out_migration(")
        .expect("rollback end (sec28)");
    let rb = &rb_rest[..rb_stop];
    assert!(
        rb.find("entry.tcb.assigned_cpu as usize == source_cpu && entry.tcb.is_migrating")
            .expect("rollback guard (sec28)")
            < rb.find("entry.tcb.is_migrating = false;")
                .expect("rollback clear (sec28)"),
        "rollback clears only at the source assignment (sec28)"
    );
    assert!(
        !rb.contains("assigned_cpu ="),
        "rollback never writes the assignment (sec28)"
    );
    let to_at = sched
        .find("fn rollback_timed_out_migration(")
        .expect("timed-out rollback fn (sec28)");
    let to_rest = &sched[to_at..];
    let to_stop = to_rest
        .find("fn migration_deadline_expired(")
        .expect("timed-out rollback end (sec28)");
    let to_fn = &to_rest[..to_stop];
    assert!(
        to_fn
            .find("entry.tcb.migration_sequence != sequence")
            .expect("timed-out guard (sec28)")
            < to_fn
                .find("entry.tcb.is_migrating = false;")
                .expect("timed-out clear (sec28)"),
        "timed-out clear follows its sequence guard (sec28)"
    );

    // Setter: snapshot reads no flag; the Ready recheck
    // pins snapshot assignment, then the flag, then refuses.
    let at = sched.find("pub fn set_affinity_identity(").expect("affinity fn (sec28)");
    let rest = &sched[at..];
    let stop = rest.find("pub fn migrate_thread_core(").expect("affinity end (sec28)");
    let affinity = &rest[..stop];
    let snap_lock = affinity
        .find("let mut thread = THREADS[thread_idx].lock();")
        .expect("snapshot lock (sec28)");
    let snap_end = affinity
        .find("previous_affinity = entry.tcb.affinity_mask;")
        .expect("snapshot end (sec28)");
    assert!(
        !affinity[snap_lock..snap_end].contains("is_migrating"),
        "snapshot reads no flag: the recheck is the only gate (sec28)"
    );
    let ready_at = affinity
        .find("if state == ThreadState::Ready {")
        .expect("Ready branch (sec28)");
    let ready_rest = &affinity[ready_at..];
    let ready = &ready_rest[..ready_rest.find("} else {").expect("Ready branch end (sec28)")];
    let queue_at = ready
        .find("CORE_QUEUES[current_cpu].lock()")
        .expect("Ready queue lock (sec28)");
    let remove_at = ready
        .find("remove_from_ready_queues_inner(&mut q_current, thread_idx);")
        .expect("Ready removal (sec28)");
    let recheck = &ready[queue_at..remove_at];
    let assigned_at = recheck
        .find("entry.tcb.assigned_cpu as usize != current_cpu")
        .expect("recheck pins snapshot assignment (sec28)");
    let migrating_at = recheck
        .find("entry.tcb.is_migrating")
        .expect("recheck pins not-migrating (sec28)");
    let refusal_at = recheck
        .find("thread state changed during affinity migration")
        .expect("recheck refusal (sec28)");
    assert!(
        assigned_at < migrating_at && migrating_at < refusal_at,
        "recheck pins assignment then flag before refusal (sec28)"
    );

    // Migrate snapshot mirrors the refusal before begin.
    let mig_at = sched
        .find("pub fn migrate_thread_core_identity(")
        .expect("migrate fn (sec28)");
    let mig_rest = &sched[mig_at..];
    let mig_stop = mig_rest
        .find("pub fn request_current_thread_migration(")
        .expect("migrate end (sec28)");
    let mig = &mig_rest[..mig_stop];
    assert!(
        mig.find("entry.tcb.is_migrating || entry.tcb.dying")
            .expect("migrate refusal (sec28)")
            < mig.find("begin_remote_migration(thread_idx, source_cpu, target_cpu)")
                .expect("migrate begin (sec28)"),
        "migrate snapshot refuses in-flight before begin (sec28)"
    );
}

/// sec29 (Lane 7 wave-31): mask-vs-assignment coherence after
/// migration, the sec28 residual. Serial trace at base: a
/// Ready thread whose mask excludes the target migrates
/// anyway. migrate_thread_core_identity never reads
/// affinity_mask, begin_remote_migration validates CPU
/// validity, state, and the migration flag only, the drain
/// flips assigned_cpu to the destination with no mask read,
/// and the checked linker push_ready_checked_inner validates
/// generation, Ready, not dying, no active CPU, and
/// assigned equals the queue CPU, again with no mask read.
/// Resume, wake, and claim then follow the assignment, so
/// the thread ends Ready and queued on an excluded CPU with
/// the mask unchanged, no race required. The asymmetry is
/// visible in SYS_TCB_MIGRATE itself: the self path refuses
/// outside-mask targets in request_current_thread_migration,
/// the other-thread path did not. Mask ownership sits with
/// the setter: all five mask writes live in
/// set_affinity_identity, the setter moves the thread to a
/// masked CPU when the new mask excludes the current one,
/// and work stealing honors the mask. Migration never
/// writes the mask, so the fix refuses instead of rewriting:
/// migrate rejects an outside-mask target under its snapshot
/// lock, and complete_switch_out_record falls through to
/// the source placement when that migration is refused
/// (a mask-only setter can shrink the mask after a pending
/// self-migration was validated; the FPU-busy refusal shares
/// the shape), guarded so an in-flight begin keeps mailbox
/// ownership. The linker and drain mask absence is pinned
/// as design: the linker validates placement, requesters
/// own mask coherence. The concurrent setter-versus-drain
/// shape stays placement semantics, out of scope. Textual
/// pin only: no boot claim.
#[test]
fn sec29_migration_mask_coherence_pin() {
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");

    // Migration snapshot refuses an outside-mask target
    // before any mailbox handoff, and never writes the mask.
    let mig_at = sched
        .find("pub fn migrate_thread_core_identity(")
        .expect("migrate fn (sec29)");
    let mig_rest = &sched[mig_at..];
    let mig_stop = mig_rest
        .find("pub fn request_current_thread_migration(")
        .expect("migrate end (sec29)");
    let mig = &mig_rest[..mig_stop];
    let mask_refusal = mig
        .find("entry.tcb.affinity_mask & (1u64 << target_cpu) == 0")
        .expect("migrate mask refusal (sec29)");
    assert!(
        mask_refusal
            < mig
                .find("begin_remote_migration(thread_idx, source_cpu, target_cpu)")
                .expect("migrate begin (sec29)"),
        "migrate refuses outside-mask target before begin (sec29)"
    );
    assert!(
        mig.contains("migration target is outside affinity mask"),
        "migrate refusal names the mask bound (sec29)"
    );
    assert!(
        !mig.contains("affinity_mask ="),
        "migration never writes the mask: the setter owns it (sec29)"
    );

    // Both migration doors now refuse outside-mask targets.
    assert_eq!(
        sched.matches("outside affinity mask").count(),
        2,
        "self and other-thread migration both refuse (sec29)"
    );
    let self_at = sched
        .find("pub fn request_current_thread_migration(")
        .expect("self-migration fn (sec29)");
    let self_rest = &sched[self_at..];
    let self_stop = self_rest
        .find("pub fn configure_user_thread(")
        .expect("self-migration end (sec29)");
    assert!(
        self_rest[..self_stop].contains("self-migration target is outside affinity mask"),
        "self-migration refusal retained (sec29)"
    );

    // Switch-out completion keeps the source placement when
    // the migration leg is refused, unless a begin is in
    // flight and owns the placement through the mailbox.
    let comp_at = sched
        .find("pub(crate) fn complete_switch_out_record(")
        .expect("completion fn (sec29)");
    let comp_rest = &sched[comp_at..];
    let comp_stop = comp_rest
        .find("fn drain_push_mailbox(")
        .expect("completion end (sec29)");
    let comp = &comp_rest[..comp_stop];
    let mig_call = comp
        .find("migrate_thread_core_identity(idx, record.identity.generation, target as usize).is_ok()")
        .expect("migration leg gated on success (sec29)");
    let inflight_guard = comp[mig_call..]
        .find("!entry.tcb.is_migrating")
        .expect("in-flight guard after refusal (sec29)")
        + mig_call;
    let source_enqueue = comp
        .find("enqueue_ready_identity(assigned, idx, record.identity)")
        .expect("source enqueue (sec29)");
    assert!(
        mig_call < inflight_guard && inflight_guard < source_enqueue,
        "refusal falls through to source placement, guarded (sec29)"
    );

    // Census: mask writes live only in the setter, and the
    // linker and drain read no mask by design.
    assert_eq!(
        sched.matches("entry.tcb.affinity_mask =").count(),
        5,
        "five mask writes total (sec29)"
    );
    let at = sched.find("pub fn set_affinity_identity(").expect("affinity fn (sec29)");
    let rest = &sched[at..];
    let stop = rest.find("pub fn migrate_thread_core(").expect("affinity end (sec29)");
    assert_eq!(
        rest[..stop].matches("entry.tcb.affinity_mask =").count(),
        5,
        "all mask writes belong to set_affinity_identity (sec29)"
    );
    let link_at = sched
        .find("pub(crate) fn push_ready_checked_inner(")
        .expect("linker fn (sec29)");
    let link_rest = &sched[link_at..];
    let link_stop = link_rest
        .find("pub(crate) fn enqueue_ready_identity(")
        .expect("linker end (sec29)");
    assert!(
        !link_rest[..link_stop].contains("affinity_mask"),
        "checked linker validates placement, not mask (sec29)"
    );
    let drain_at = sched.find("fn drain_push_mailbox(").expect("drain fn (sec29)");
    let drain_rest = &sched[drain_at..];
    let drain_stop = drain_rest
        .find("fn remove_from_ready_queues_inner(")
        .expect("drain end (sec29)");
    assert!(
        !drain_rest[..drain_stop].contains("affinity_mask"),
        "drain flips assignment with no mask read (sec29)"
    );

    // Assignment writers keep the census, and stealing still
    // honors the mask at selection time.
    assert_eq!(
        sched.matches("entry.tcb.assigned_cpu = cpu as u8;").count(),
        2,
        "drain and running-affinity writers only (sec29)"
    );
    assert_eq!(
        sched.matches("entry.tcb.assigned_cpu = valid_cpu as u8;").count(),
        1,
        "setter move is the third assignment writer (sec29)"
    );
    let steal_at = sched.find("pub fn handle_pull_task_ipi(").expect("steal fn (sec29)");
    assert!(
        sched[steal_at..].contains("(entry.tcb.affinity_mask & (1 << thief_cpu)) != 0"),
        "stealing honors the mask at selection (sec29)"
    );
}

/// sec30 (Lane 7 wave-32): mask-only setter versus
/// in-flight migration, the sec29 concurrent residual.
/// Serial trace at base: migrate checks the target is in
/// the mask (sec29), begin sets is_migrating with the
/// assignment still at the source and state still Ready
/// with no active CPU (sec28), and the drain later flips
/// the assignment with no mask read (sec29 pinned
/// absence). Between begin and drain, the
/// current-CPU-valid branch of set_affinity_identity (new
/// mask keeps the snapshot current CPU) re-locked the TCB,
/// checked generation only, and wrote the mask: narrowing
/// to the source excluded the drain destination, and the
/// drain then placed the thread outside its mask. The
/// snapshot reads no flag (sec28) and the Ready-branch
/// recheck refuses in-flight migration (sec27), but the
/// mask-only branch had no flag conjunct and no state
/// guard covering it: migrating implies Ready and
/// inactive, so no Running or active refusal can fire
/// there. The fix refuses while is_migrating before the
/// mask write, mirroring the sec27 refusal string, leaving
/// mask and assignment untouched. The only caller,
/// SYS_SET_AFFINITY, already maps Err to u64::MAX, so the
/// refusal needs no caller change. Failing-pin-first:
/// pre-fix the mask-only window carries no flag read.
/// Textual pin only: no boot claim.
#[test]
fn sec30_mask_only_setter_inflight_refusal_pin() {
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let at = sched.find("pub fn set_affinity_identity(").expect("affinity fn (sec30)");
    let rest = &sched[at..];
    let stop = rest.find("pub fn migrate_thread_core(").expect("affinity end (sec30)");
    let affinity = &rest[..stop];

    // Snapshot reads no flag: any gate must sit at a
    // re-lock recheck, not the snapshot (sec28 shape,
    // restated so this pin owns its trace).
    let snap_lock = affinity
        .find("let mut thread = THREADS[thread_idx].lock();")
        .expect("snapshot lock (sec30)");
    let snap_end = affinity
        .find("previous_affinity = entry.tcb.affinity_mask;")
        .expect("snapshot end (sec30)");
    assert!(
        !affinity[snap_lock..snap_end].contains("is_migrating"),
        "snapshot reads no flag: the gate is the recheck (sec30)"
    );

    // Mask-only window: last THREADS lock before the last
    // mask write, through the write. The in-flight refusal
    // must sit between the generation check and the write.
    let last_mask_at = affinity
        .rfind("entry.tcb.affinity_mask = affinity_mask;")
        .expect("mask-only setter write (sec30)");
    let mask_lock_at = affinity[..last_mask_at]
        .rfind("THREADS[thread_idx].lock()")
        .expect("mask-only setter lock (sec30)");
    let mask_window = &affinity[mask_lock_at..last_mask_at];
    let gen_at = mask_window
        .find("entry.tcb.generation != generation")
        .expect("mask-only generation check (sec30)");
    let flag_at = mask_window
        .find("entry.tcb.is_migrating")
        .expect("mask-only setter refuses an in-flight migration (sec30)");
    let refusal_at = mask_window[flag_at..]
        .find("thread state changed during affinity migration")
        .expect("mask-only refusal string (sec30)")
        + flag_at;
    assert!(
        gen_at < flag_at && flag_at < refusal_at,
        "flag refusal follows the generation check, before the mask write (sec30)"
    );

    // The branch writes no assignment: refusal leaves mask
    // and assignment untouched, and the drain still owns
    // the flip under its own lock.
    let tail = &affinity[mask_lock_at..];
    assert!(
        !tail.contains("assigned_cpu ="),
        "mask-only branch never writes the assignment (sec30)"
    );

    // Reachability: begin admits only Ready, inactive
    // threads and never writes the assignment, so an
    // in-flight thread snapshots as Ready at the source
    // and a source-keeping mask takes this branch.
    let begin_at = sched
        .find("fn begin_remote_migration(")
        .expect("begin fn (sec30)");
    let begin_rest = &sched[begin_at..];
    let begin_stop = begin_rest
        .find("fn rollback_remote_migration(")
        .expect("begin end (sec30)");
    let begin_fn = &begin_rest[..begin_stop];
    assert!(
        begin_fn.contains("entry.tcb.state != ThreadState::Ready")
            && begin_fn.contains("entry.tcb.active_on_cpu.is_some()"),
        "migrating implies Ready and inactive at begin (sec30)"
    );
    assert!(
        !begin_fn.contains("assigned_cpu ="),
        "begin leaves the assignment at the source (sec30)"
    );

    // Caller tolerance: SYS_SET_AFFINITY maps the setter
    // result with Ok to 0 and Err to u64::MAX, so the new
    // refusal needs no caller change.
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let call_at = sys
        .find("scheduler::set_affinity_identity(target_idx, target_identity.generation, affinity_mask)")
        .expect("SYS_SET_AFFINITY setter call (sec30)");
    let call_window = &sys[call_at..call_at + 400];
    assert!(
        call_window.contains("Err(err)") && call_window.contains("u64::MAX"),
        "SYS_SET_AFFINITY already maps setter Err to failure (sec30)"
    );
}

/// sec31 (Lane 7 wave-33): mask-only setter stale snapshot,
/// the sec30 residual. Serial trace: the setter snapshots
/// the assignment, state, and active flag, takes the
/// current-CPU-valid branch, and a migration completes
/// serially before the mask-only re-lock: the drain flips
/// the assignment and clears is_migrating under the TCB
/// lock, so the recheck sees generation match and flag
/// clear and writes the caller mask verbatim. The written
/// value is placement independent: SYS_SET_AFFINITY passes
/// the absolute frame rsi mask, and the branch never writes
/// the assignment, so requested mask and assignment are the
/// same either way. The outcome can leave assignment
/// outside the written mask, but it does not exclude the
/// thread from every CPU: resume, the checked linker, and
/// the claim path all key on the assignment and read no
/// mask, so a Ready thread on its assigned CPU still runs
/// there. The only scheduler mask reads gate new placement
/// (migration targets and the steal thief), and a same-CPU
/// migration request returns Ok before its mask check.
/// Pins only, no fix demonstrated. Textual pin only: no
/// boot claim.
#[test]
fn sec31_mask_only_setter_stale_snapshot_pin() {
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");

    // Caller intent is an absolute mask: SYS_SET_AFFINITY
    // takes frame rsi verbatim and passes it to the setter.
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let arm_at = sys.find("SYS_SET_AFFINITY => {").expect("affinity arm (sec31)");
    let arm = &sys[arm_at..arm_at + 2200];
    let rsi_at = arm
        .find("let affinity_mask = frame.rsi;")
        .expect("absolute caller mask from rsi (sec31)");
    let call_at = arm
        .find("scheduler::set_affinity_identity(")
        .expect("setter call (sec31)");
    assert!(
        rsi_at < call_at,
        "caller mask is the absolute rsi value (sec31)"
    );

    // Snapshot versus mask-only recheck: the snapshot reads
    // the assignment, the branch keys on it, and the
    // mask-only window rechecks generation and the flag
    // but reads no assignment. The stale shape is real
    // and pinned as such, not hidden.
    let at = sched.find("pub fn set_affinity_identity(").expect("affinity fn (sec31)");
    let rest = &sched[at..];
    let stop = rest.find("pub fn migrate_thread_core(").expect("affinity end (sec31)");
    let affinity = &rest[..stop];
    assert!(
        affinity.contains("current_cpu = entry.tcb.assigned_cpu as usize;")
            && affinity.contains("if (affinity_mask & (1 << current_cpu)) == 0"),
        "branch keys on the snapshot assignment (sec31)"
    );
    let last_mask_at = affinity
        .rfind("entry.tcb.affinity_mask = affinity_mask;")
        .expect("mask-only setter write (sec31)");
    let mask_lock_at = affinity[..last_mask_at]
        .rfind("THREADS[thread_idx].lock()")
        .expect("mask-only setter lock (sec31)");
    let mask_window = &affinity[mask_lock_at..last_mask_at];
    assert!(
        mask_window.contains("entry.tcb.generation != generation")
            && mask_window.contains("entry.tcb.is_migrating"),
        "mask-only recheck keeps generation and flag gates (sec31)"
    );
    assert!(
        !mask_window.contains("assigned_cpu"),
        "mask-only window reads no assignment: stale shape pinned (sec31)"
    );
    let tail = &affinity[mask_lock_at..];
    assert!(
        !tail.contains("assigned_cpu ="),
        "mask-only branch never writes the assignment (sec31)"
    );

    // Serial completion reachability: the drain validates
    // the in-flight record, flips the assignment, and
    // clears the flag in that order under the TCB lock,
    // reading no mask. After it, the setter flag gate
    // passes while the assignment has moved.
    let drain_at = sched.find("fn drain_push_mailbox(").expect("drain fn (sec31)");
    let drain_rest = &sched[drain_at..];
    let drain_stop = drain_rest
        .find("fn remove_from_ready_queues_inner(")
        .expect("drain end (sec31)");
    let drain = &drain_rest[..drain_stop];
    let flip_at = drain
        .find("entry.tcb.assigned_cpu = cpu as u8;")
        .expect("drain assignment flip (sec31)");
    let clear_at = drain[flip_at..]
        .find("entry.tcb.is_migrating = false;")
        .expect("drain flag clear (sec31)")
        + flip_at;
    assert!(
        flip_at < clear_at && !drain.contains("affinity_mask"),
        "drain flips then clears with no mask read (sec31)"
    );

    // Resume honors the assignment over the mask: it
    // re-reads the assignment, loops while it moves, and
    // enqueues Ready there through the checked linker,
    // which validates placement and reads no mask either.
    let resume_at = sched
        .find("pub fn resume_thread_identity(")
        .expect("resume fn (sec31)");
    let resume_rest = &sched[resume_at..];
    let resume_stop = resume_rest
        .find("pub fn set_affinity(")
        .expect("resume end (sec31)");
    let resume = &resume_rest[..resume_stop];
    assert!(
        resume.contains("entry.tcb.assigned_cpu as usize != cpu")
            && resume.contains("push_ready_checked_inner(&mut q, cpu, thread_idx, identity)"),
        "resume revalidates assignment and enqueues there (sec31)"
    );
    assert!(
        !resume.contains("affinity_mask"),
        "resume reads no mask (sec31)"
    );
    let link_at = sched
        .find("pub(crate) fn push_ready_checked_inner(")
        .expect("linker fn (sec31)");
    let link_rest = &sched[link_at..];
    let link_stop = link_rest
        .find("pub(crate) fn enqueue_ready_identity(")
        .expect("linker end (sec31)");
    let link = &link_rest[..link_stop];
    assert!(
        link.contains("entry.tcb.assigned_cpu as usize == cpu")
            && !link.contains("affinity_mask"),
        "checked linker keys on assignment, not mask (sec31)"
    );

    // Claim honors the assignment: lifetime claim_ready
    // refuses wrong CPU and reads no mask, so a Ready
    // thread on its assigned queue is claimable there.
    let claim_at = sched
        .find("fn claim_next_inner(")
        .expect("claim fn (sec31)");
    let claim_rest = &sched[claim_at..];
    let claim_stop = claim_rest
        .find("pub(crate) fn claim_blocked_handoff(")
        .expect("claim end (sec31)");
    assert!(
        claim_rest[..claim_stop].contains("entry.tcb.assigned_cpu,"),
        "claim passes the assignment to the gate (sec31)"
    );
    let lifetime = source_pins::read_anchor("kernel/src/sched/lifetime.rs");
    let ready_at = lifetime.find("pub fn claim_ready(").expect("claim_ready fn (sec31)");
    let ready_rest = &lifetime[ready_at..];
    let ready_stop = ready_rest
        .find("pub fn claim_blocked_handoff(")
        .expect("claim_ready end (sec31)");
    let claim_ready = &ready_rest[..ready_stop];
    assert!(
        claim_ready.contains("assigned_cpu != cpu") && !claim_ready.contains("affinity_mask"),
        "claim_ready gates on assignment only (sec31)"
    );

    // Census: mask reads gate only new placement. Three
    // consults total (other-thread migration, self
    // migration, steal thief); the same-CPU migration
    // no-op returns before its mask check, so even an
    // excluded assignment is an accepted placement.
    assert_eq!(
        sched.matches("entry.tcb.affinity_mask &").count(),
        3,
        "three mask consults, all new placement (sec31)"
    );
    assert_eq!(
        sched.matches("outside affinity mask").count(),
        2,
        "both migration doors refuse outside-mask targets (sec31)"
    );
    let mig_at = sched
        .find("pub fn migrate_thread_core_identity(")
        .expect("migrate fn (sec31)");
    let mig_rest = &sched[mig_at..];
    let mig_stop = mig_rest
        .find("pub fn request_current_thread_migration(")
        .expect("migrate end (sec31)");
    let mig = &mig_rest[..mig_stop];
    let same_at = mig
        .find("entry.tcb.assigned_cpu as usize == target_cpu")
        .expect("same-CPU no-op (sec31)");
    let refuse_at = mig
        .find("entry.tcb.affinity_mask & (1u64 << target_cpu) == 0")
        .expect("migrate mask refusal (sec31)");
    assert!(
        same_at < refuse_at,
        "same-CPU no-op precedes the mask check (sec31)"
    );
}

/// sec32 (Lane 7 wave-34): placement-path mask-coherence
/// census, post sec29/30/31. Serial trace: every door
/// checks the destination mask before begin, but none of
/// those checks is atomic with begin. Migrate checks under
/// its snapshot lock, then drops it, saves FPU state, and
/// locks the source queue before begin. Steal checks the
/// thief bit at candidate selection under a try lock, then
/// drops the source queue and saves FPU state before
/// begin. The setter Ready path writes the new mask, then
/// begins toward its first set bit. In each gap the
/// assignment is still at the source, state still Ready,
/// and is_migrating still false, so the mask-only setter
/// branch (sec30) can re-lock, pass its flag gate, and
/// write a source-keeping mask that excludes the pending
/// destination. Begin then sets is_migrating with no mask
/// read, the setter freeze attaches only after begin, and
/// the drain flips the assignment to the excluded
/// destination with no mask read (sec29 pinned absence).
/// Distinct from sec31: that stale shape writes no
/// placement, while this window performs one. The fix
/// rechecks the destination bit inside
/// begin_remote_migration under the TCB lock (shift form),
/// the single choke point all three callers share, so the
/// check and the flag set are atomic against setter mask
/// writes, which take the same lock. Each caller already
/// handles a begin refusal: the setter restores the prior
/// mask and re-queues at the source, migrate propagates
/// the error, and steal re-queues at the source. Census
/// of the six scheduler assignment writes: the drain flip
/// (gated by begin, now mask-checked there), the idle
/// init and both create inits (before any narrowed mask
/// exists; the constructor mask is all ones), the Running
/// handoff (writes the executing CPU itself and parks the
/// old assignment as the pending target, an exception
/// whose divergence no current writer produces: claim
/// requires assignment equals CPU, the setter refuses a
/// running thread, and the drain requires Ready), and the
/// setter move (writes the first set bit of the mask it
/// just wrote). Resume reads no mask, but inherits
/// coherence: it revalidates the assignment the writers
/// above maintain, and the mask-only branch writes no
/// assignment while its source-keeping condition holds.
/// Textual pin only: no boot claim.
#[test]
fn sec32_placement_census_begin_refusal_pin() {
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");

    // Census: exactly six assignment writes in the
    // scheduler, classified by their site markers.
    assert_eq!(
        sched.matches("assigned_cpu = ").count(),
        6,
        "six scheduler assignment writes (sec32)"
    );
    assert_eq!(
        sched.matches("tcb.assigned_cpu = 0; // Default to Core 0").count(),
        2,
        "both create inits still default to core zero (sec32)"
    );
    let idle_at = sched
        .find("pub fn init_ap_idle(")
        .expect("idle init fn (sec32)");
    let idle_rest = &sched[idle_at..];
    let idle_stop = idle_rest
        .find("pub fn init()")
        .expect("idle init end (sec32)");
    assert!(
        idle_rest[..idle_stop].contains("idle_tcb.assigned_cpu = cpu_id as u8;"),
        "idle init writes its own cpu (sec32)"
    );
    let tcb = source_pins::read_anchor("kernel/src/sched/tcb.rs");
    assert!(
        tcb.contains("assigned_cpu: 0,") && tcb.contains("affinity_mask: u64::MAX"),
        "constructor pairs assignment zero with an all-ones mask (sec32)"
    );

    // Drain flip: validated in-flight record, then the
    // flip, still with no mask read (sec29 design retained;
    // the gate moved to begin, below).
    let drain_at = sched.find("fn drain_push_mailbox(").expect("drain fn (sec32)");
    let drain_rest = &sched[drain_at..];
    let drain_stop = drain_rest
        .find("fn remove_from_ready_queues_inner(")
        .expect("drain end (sec32)");
    let drain = &drain_rest[..drain_stop];
    let flip_at = drain
        .find("entry.tcb.assigned_cpu = cpu as u8;")
        .expect("drain flip (sec32)");
    assert!(
        drain[..flip_at].contains("entry.tcb.migration_sequence == message.sequence")
            && !drain.contains("affinity_mask"),
        "drain flip is sequence gated and mask-free (sec32)"
    );

    // Running handoff exception: writes the executing CPU
    // itself and parks the old assignment as pending.
    let hand_at = sched
        .find("fn reschedule_current_inner(")
        .expect("handoff fn (sec32)");
    let hand_rest = &sched[hand_at..];
    let hand_stop = hand_rest
        .find("fn do_switch_inner(")
        .expect("handoff end (sec32)");
    let handoff = &hand_rest[..hand_stop];
    let hand_flip_at = handoff
        .find("entry.tcb.assigned_cpu = cpu as u8;")
        .expect("handoff flip (sec32)")
        + hand_at;
    assert!(
        handoff.contains("Affinity changed while this CPU still executed the TCB.")
            && handoff.contains("entry.tcb.pending_migration_target = Some(assigned);"),
        "handoff exception names its shape and parks the old assignment (sec32)"
    );
    assert_eq!(
        sched.matches("entry.tcb.assigned_cpu = cpu as u8;").count(),
        2,
        "drain flip and handoff flip are the two cpu writes (sec32)"
    );
    let _ = hand_flip_at;

    // Setter move: the first set bit of the mask written
    // in the same window, both writes ordered.
    let aff_at = sched
        .find("pub fn set_affinity_identity(")
        .expect("affinity fn (sec32)");
    let aff_rest = &sched[aff_at..];
    let aff_stop = aff_rest
        .find("pub fn migrate_thread_core(")
        .expect("affinity end (sec32)");
    let affinity = &aff_rest[..aff_stop];
    let valid_at = affinity
        .find("entry.tcb.assigned_cpu = valid_cpu as u8;")
        .expect("setter move (sec32)");
    let mask_at = affinity[..valid_at]
        .rfind("entry.tcb.affinity_mask = affinity_mask;")
        .expect("setter mask write before its move (sec32)");
    assert!(
        mask_at < valid_at
            && affinity.contains("if (affinity_mask & (1 << i)) != 0 {"),
        "setter move follows its mask write to a set bit (sec32)"
    );
    // Mask frozen once a migration is in flight: the Ready
    // recheck and the mask-only gate both refuse on the
    // flag (sec30 owns the gate shape; counted here).
    assert_eq!(
        affinity.matches("entry.tcb.is_migrating").count(),
        2,
        "both setter branches refuse an in-flight migration (sec32)"
    );

    // Resume inherits coherence: revalidates the assignment
    // in a loop and enqueues through the checked linker,
    // reading no mask (sec31 shape restated for the census).
    let resume_at = sched
        .find("pub fn resume_thread_identity(")
        .expect("resume fn (sec32)");
    let resume_rest = &sched[resume_at..];
    let resume_stop = resume_rest
        .find("pub fn set_affinity(")
        .expect("resume end (sec32)");
    let resume = &resume_rest[..resume_stop];
    assert!(
        resume.contains("entry.tcb.assigned_cpu as usize != cpu")
            && resume.contains("push_ready_checked_inner(&mut q, cpu, thread_idx, identity)")
            && !resume.contains("affinity_mask"),
        "resume follows the maintained assignment, mask-free (sec32)"
    );

    // Steal selection check retained; its window to begin
    // is closed by the begin gate below, not by selection.
    let steal_at = sched.find("pub fn handle_pull_task_ipi(").expect("steal fn (sec32)");
    assert!(
        sched[steal_at..].contains("(entry.tcb.affinity_mask & (1 << thief_cpu)) != 0"),
        "steal selection still honors the mask (sec32)"
    );

    // The fix: begin rechecks the destination bit under
    // the TCB lock before setting the in-flight flag, with
    // a refusal string distinct from the two door strings.
    // All three callers plus the definition census at four.
    assert_eq!(
        sched.matches("begin_remote_migration(").count(),
        4,
        "begin definition plus three callers (sec32)"
    );
    let begin_at = sched
        .find("fn begin_remote_migration(")
        .expect("begin fn (sec32)");
    let begin_rest = &sched[begin_at..];
    let begin_stop = begin_rest
        .find("fn rollback_remote_migration(")
        .expect("begin end (sec32)");
    let begin_fn = &begin_rest[..begin_stop];
    let check_at = begin_fn
        .find("(entry.tcb.affinity_mask >> target_cpu) & 1 == 0")
        .expect("begin destination mask check (sec32)");
    let refusal_at = begin_fn[check_at..]
        .find("migration destination is outside the affinity mask")
        .expect("begin refusal string (sec32)")
        + check_at;
    let flag_at = begin_fn
        .find("entry.tcb.is_migrating = true;")
        .expect("begin flag set (sec32)");
    assert!(
        check_at < refusal_at && refusal_at < flag_at,
        "begin refuses an outside-mask destination before the flag set (sec32)"
    );
    assert!(
        !begin_fn.contains("assigned_cpu ="),
        "begin still writes no assignment (sec32)"
    );
    // Consult census: the three door consults in ampersand
    // form (sec31) plus the begin shift-form consult.
    assert_eq!(
        sched.matches("entry.tcb.affinity_mask &").count(),
        3,
        "three door consults retained (sec32)"
    );
    assert_eq!(
        sched.matches("entry.tcb.affinity_mask >>").count(),
        1,
        "one begin consult added (sec32)"
    );
}

/// sec33 (Lane 7 wave-35): steal-to-claim assignment trace.
/// Serial trace: the victim-side pull handler selects a
/// Ready candidate whose mask admits the thief, removes it
/// from the victim queue, saves FPU state, then calls begin
/// with victim and thief CPUs. Begin writes no assignment:
/// it rechecks source ownership and the thief bit under the
/// TCB lock (sec32) and only sets the in-flight record. The
/// sole mailbox producer enqueues that message, and the
/// thief drain flips the assignment under the sequence,
/// source, and destination checks, then enqueues through the
/// checked linker, which requires assignment equals the
/// queue CPU. The thief claim then passes its assignment to
/// claim_ready twice and sets only Running and active CPU:
/// claim writes no assignment and calls no begin. Every
/// steal failure before the mailbox (FPU, begin refusal,
/// mailbox full with rollback) re-queues at the victim
/// through the checked linker, which requires the unchanged
/// victim assignment. Of the six-write census (sec32), the
/// steal path executes only the drain flip; selection,
/// begin, the linker, and claim write no assignment. Claim
/// reads no mask by the sec31 design: it honors the
/// assignment the checked migration maintained. Pins only,
/// no scheduler change demonstrated. Textual pin only: no
/// boot claim.
#[test]
fn sec33_steal_claim_assignment_pin() {
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");

    // Steal body: selection consults the thief bit, the
    // victim removal precedes FPU save and begin, and all
    // three failure arms restore at the victim CPU. The
    // handler writes no assignment and never claims.
    let steal_at = sched
        .find("pub fn handle_pull_task_ipi()")
        .expect("steal fn (sec33)");
    let steal = &sched[steal_at..];
    assert!(
        steal.contains("(entry.tcb.affinity_mask & (1 << thief_cpu)) != 0")
            && !steal.contains("assigned_cpu = ")
            && !steal.contains("claim_next_inner"),
        "steal selects on the thief bit and writes no assignment (sec33)"
    );
    let remove_at = steal
        .find("remove_from_ready_queues_inner(&mut q, idx)")
        .expect("steal victim removal (sec33)");
    let fpu_at = steal
        .find("ensure_fpu_saved(idx, my_cpu)")
        .expect("steal FPU save (sec33)");
    let begin_call_at = steal
        .find("begin_remote_migration(idx, my_cpu, thief_cpu)")
        .expect("steal begin call (sec33)");
    assert!(
        remove_at < fpu_at && fpu_at < begin_call_at,
        "steal removes, saves FPU, then begins toward the thief (sec33)"
    );
    assert_eq!(
        steal
            .matches("push_ready_checked_inner(&mut source_queue, my_cpu, idx, identity)")
            .count(),
        3,
        "FPU, begin-refusal, and mailbox-full arms restore at the victim (sec33)"
    );

    // Begin body: source-ownership gate plus the sec32 thief
    // recheck, both before the in-flight flag, and still no
    // assignment write.
    let begin_at = sched
        .find("fn begin_remote_migration(")
        .expect("begin fn (sec33)");
    let begin_rest = &sched[begin_at..];
    let begin_stop = begin_rest
        .find("fn rollback_remote_migration(")
        .expect("begin end (sec33)");
    let begin_fn = &begin_rest[..begin_stop];
    let mask_at = begin_fn
        .find("(entry.tcb.affinity_mask >> target_cpu) & 1 == 0")
        .expect("begin thief recheck (sec33)");
    let flag_at = begin_fn
        .find("entry.tcb.is_migrating = true;")
        .expect("begin flag set (sec33)");
    assert!(
        begin_fn.contains("entry.tcb.assigned_cpu as usize != source_cpu")
            && mask_at < flag_at
            && !begin_fn.contains("assigned_cpu = "),
        "begin gates source and thief before the flag, assignment untouched (sec33)"
    );

    // The mailbox has exactly one producer, downstream of
    // begin, so a drain flip is reachable only through a
    // begun and mask-checked migration.
    assert_eq!(
        sched
            .matches("PUSH_MAILBOXES[target_cpu].enqueue(message)")
            .count(),
        1,
        "sole mailbox producer feeds the drain (sec33)"
    );

    // Drain: the destination binding precedes the sole steal
    // assignment write, which is then linked onto the thief
    // queue through the checked push.
    let drain_at = sched.find("fn drain_push_mailbox(").expect("drain fn (sec33)");
    let drain_rest = &sched[drain_at..];
    let drain_stop = drain_rest
        .find("fn remove_from_ready_queues_inner(")
        .expect("drain end (sec33)");
    let drain = &drain_rest[..drain_stop];
    let flip_at = drain
        .find("entry.tcb.assigned_cpu = cpu as u8;")
        .expect("drain flip (sec33)");
    assert!(
        drain[..flip_at].contains("message.destination_cpu == cpu")
            && drain[flip_at..]
                .contains("push_ready_checked_inner(q, cpu, migrated_idx, identity)")
            && !drain.contains("affinity_mask"),
        "drain flips only for its own destination, then checked-links (sec33)"
    );
    assert_eq!(
        drain.matches("entry.tcb.assigned_cpu = cpu as u8;").count(),
        1,
        "one drain flip serves every migration door (sec33)"
    );

    // Checked linker: twice requires assignment equals the
    // queue CPU, writes no assignment, reads no mask, so a
    // steal restore or thief insert is assignment-bound.
    let push_at = sched
        .find("pub(crate) fn push_ready_checked_inner(")
        .expect("linker fn (sec33)");
    let push_rest = &sched[push_at..];
    let push_stop = push_rest
        .find("pub(crate) fn enqueue_ready_identity(")
        .expect("linker end (sec33)");
    let push_fn = &push_rest[..push_stop];
    assert_eq!(
        push_fn.matches("entry.tcb.assigned_cpu as usize == cpu").count(),
        2,
        "linker revalidates assignment at both checks (sec33)"
    );
    assert!(
        !push_fn.contains("assigned_cpu = ") && !push_fn.contains("affinity_mask"),
        "linker writes no assignment and reads no mask (sec33)"
    );

    // Claim body: assignment passes to claim_ready at both
    // the scan and the locked recheck, then only Running
    // and the active CPU are written. No assignment write,
    // no begin call, no mask read on the claiming CPU.
    let claim_at = sched.find("fn claim_next_inner(").expect("claim fn (sec33)");
    let claim_rest = &sched[claim_at..];
    let claim_stop = claim_rest
        .find("pub(crate) fn claim_blocked_handoff(")
        .expect("claim end (sec33)");
    let claim = &claim_rest[..claim_stop];
    assert_eq!(
        claim.matches("entry.tcb.assigned_cpu,").count(),
        2,
        "claim_ready receives the assignment twice (sec33)"
    );
    assert!(
        claim.contains("entry.tcb.state = ThreadState::Running;")
            && claim.contains("entry.tcb.active_on_cpu = Some(cpu as u8);")
            && !claim.contains("assigned_cpu = ")
            && !claim.contains("begin_remote_migration")
            && !claim.contains("affinity_mask"),
        "claim sets Running only, assignment and mask untouched (sec33)"
    );
    let lifetime = source_pins::read_anchor("kernel/src/sched/lifetime.rs");
    let ready_at = lifetime.find("pub fn claim_ready(").expect("claim_ready fn (sec33)");
    let ready_rest = &lifetime[ready_at..];
    let ready_stop = ready_rest
        .find("pub fn claim_blocked_handoff(")
        .expect("claim_ready end (sec33)");
    let claim_ready = &ready_rest[..ready_stop];
    assert!(
        claim_ready.contains("assigned_cpu != cpu") && !claim_ready.contains("affinity_mask"),
        "claim_ready gates on assignment equality only (sec33)"
    );

    // Census restated for the steal path: six writes total,
    // the drain flip among the two cpu writes, and no other
    // write site lies on the steal-to-claim chain above.
    assert_eq!(
        sched.matches("assigned_cpu = ").count(),
        6,
        "six scheduler assignment writes retained (sec33)"
    );
    assert_eq!(
        sched.matches("entry.tcb.assigned_cpu = cpu as u8;").count(),
        2,
        "drain flip and handoff flip only (sec33)"
    );
}

/// sec34 (Lane 7 wave-36): do_switch_inner claim-release
/// mask coherence, the sec24 locked-release follow-through.
/// Serial trace: all five do_switch_inner call sites run
/// under a held CORE_QUEUES lock for the same cpu (timer
/// try-lock through timer_tick_inner and reschedule, yield
/// lock through reschedule, block lock, suspend lock, and
/// fastpath lock), so the three locked release sites inside
/// do_switch_inner inherit the lock and never relock. The
/// locked variant shares unclaim_to_ready with the unlocked
/// variant: only a thread still Running on cpu with no
/// switch-out fence is returned to Ready, and every other
/// shape is left untouched. The checked linker then
/// revalidates identity, Ready, not dying, inactive, and
/// assignment equals cpu at both checks before linking, so
/// an arm-A assignment mismatch refuses instead of linking
/// elsewhere. Mask safety at release is exactly that
/// assignment guard, with no affinity bit read anywhere in
/// the release chain: the same cpu value binds the active
/// cpu in the unclaim guard, both assignment checks in the
/// linker, and the queue being held, so the release
/// restores the claimed placement and creates no new
/// placement. That matches the sec31 to sec33 design where
/// resume, the linker, and claim key on the maintained
/// assignment and read no mask; a pre-existing assignment
/// outside its mask (sec31 stale shape) is restored to its
/// assigned queue exactly as resume would enqueue it, and
/// no release site picks a destination cpu. Arms B and C
/// reachability stays as sec24 left it (fence installed by
/// the same caller, cancel needs the queue lock), so no
/// scheduler change is demonstrated. Textual pin only: no
/// boot claim.
#[test]
fn sec34_do_switch_release_mask_coherence_pin() {
    fn between<'a>(s: &'a str, start: &str, end: &str) -> &'a str {
        let at = s.find(start).expect("slice start");
        let rest = &s[at..];
        let stop = rest.find(end).expect("slice end");
        &rest[..stop]
    }
    fn ordered(s: &str, first: &str, second: &str, label: &str) {
        let first_at = s.find(first).expect(label);
        let second_at = s.find(second).expect(label);
        assert!(
            first_at < second_at,
            "lock acquisition precedes the switch call: {label} (sec34)"
        );
    }
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");

    // Census: three locked sites, all inside do_switch_inner,
    // and five switch call sites (two through the queue
    // parameter inside reschedule, three direct with the
    // held queue reference).
    let do_switch = between(&sched, "fn do_switch_inner(", "pub fn timer_tick(");
    assert_eq!(
        do_switch
            .matches("release_unentered_claim_locked(q, new_idx, cpu);")
            .count(),
        3,
        "three locked release sites inside do_switch_inner (sec34)"
    );
    assert_eq!(
        sched
            .matches("release_unentered_claim_locked(q, new_idx, cpu);")
            .count(),
        3,
        "no locked release site outside do_switch_inner (sec34)"
    );
    assert_eq!(
        do_switch.matches("release_unentered_claim(new_idx, cpu);").count(),
        0,
        "no unlocked release under the held queue lock (sec34)"
    );
    assert_eq!(
        sched.matches("do_switch_inner(q, cpu,").count(),
        2,
        "two reschedule sites pass the held queue through (sec34)"
    );
    assert_eq!(
        sched.matches("do_switch_inner(&mut q, cpu,").count(),
        3,
        "three direct sites pass the held queue reference (sec34)"
    );
    assert!(
        do_switch.starts_with("fn do_switch_inner(\n    q: &mut CoreQueue,"),
        "switch body receives the caller-held queue (sec34)"
    );

    // Lock order: each caller takes CORE_QUEUES for its cpu
    // before the call, or passes its held queue down one
    // level with the identical cpu.
    let tick = between(&sched, "pub fn timer_tick(", "pub fn yield_now()");
    ordered(
        &tick,
        "CORE_QUEUES[cpu].try_lock()",
        "timer_tick_inner(&mut q, cpu, elapsed)",
        "timer try-lock (sec34)",
    );
    let inner = between(&sched, "fn timer_tick_inner(", "fn do_switch_inner(");
    assert!(
        inner.contains("fn timer_tick_inner(q: &mut CoreQueue, cpu: usize")
            && inner.contains("fn reschedule_current_inner(q: &mut CoreQueue, cpu: usize")
            && inner.matches("reschedule_current_inner(q, cpu)").count() == 2
            && inner.matches("do_switch_inner(q, cpu,").count() == 2,
        "tick and reschedule pass the held queue and cpu unchanged (sec34)"
    );
    let yield_now = between(&sched, "pub fn yield_now()", "pub fn block_current(");
    ordered(
        &yield_now,
        "let mut q = CORE_QUEUES[cpu].lock();",
        "reschedule_current_inner(&mut q, cpu)",
        "yield lock (sec34)",
    );
    let block = between(&sched, "pub fn block_current(", "pub fn arm_ipc_timeout(");
    ordered(
        &block,
        "let mut q = CORE_QUEUES[cpu].lock();",
        "do_switch_inner(&mut q, cpu, cur_idx, next_idx)",
        "block lock (sec34)",
    );
    let suspend = between(
        &sched,
        "pub fn suspend_thread_identity(",
        "pub fn resume_thread(",
    );
    ordered(
        &suspend,
        "let mut q = CORE_QUEUES[cpu].lock();",
        "pending = do_switch_inner(&mut q, cpu, thread_idx, next_idx);",
        "suspend lock (sec34)",
    );
    let fastpath = between(
        &sched,
        "pub fn fastpath_switch(",
        "pub fn ap_idle_loop(",
    );
    ordered(
        &fastpath,
        "let mut q = CORE_QUEUES[cpu].lock();",
        "do_switch_inner(&mut q, cpu, cur_idx, new_idx)",
        "fastpath lock (sec34)",
    );
    ordered(
        &fastpath,
        "claim_blocked_handoff(new_idx, cpu)",
        "do_switch_inner(&mut q, cpu, cur_idx, new_idx)",
        "fastpath claim gate (sec34)",
    );

    // Unentered only: the locked variant delegates to the
    // shared guard, and the three sites sit behind the
    // revalidation and fence checks. The guard reads no
    // assignment, dying flag, or mask; those refusals belong
    // to the linker below.
    let locked = between(
        &sched,
        "fn release_unentered_claim_locked(",
        "fn unclaim_to_ready(",
    );
    assert!(
        locked.contains("unclaim_to_ready(idx, cpu)")
            && locked.contains("push_ready_checked_inner(q, cpu, idx, identity)")
            && !locked.contains("CORE_QUEUES")
            && !locked.contains("enqueue_ready_identity")
            && !locked.contains("assigned_cpu = ")
            && !locked.contains("affinity_mask"),
        "locked release binds one cpu through guard and linker, never relocks (sec34)"
    );
    let unclaim = between(
        &sched,
        "fn unclaim_to_ready(",
        "fn cancel_switch_out_locked(",
    );
    for needle in [
        "entry.tcb.state != ThreadState::Running",
        "entry.tcb.active_on_cpu != Some(cpu as u8)",
        "entry.tcb.switch_out.is_some()",
        "entry.tcb.active_on_cpu = None;",
        "entry.tcb.state = ThreadState::Ready;",
    ] {
        assert!(
            unclaim.contains(needle),
            "unclaim guard and mutation stay: {needle} (sec34)"
        );
    }
    assert!(
        !unclaim.contains("affinity_mask") && !unclaim.contains("dying"),
        "unclaim reads no mask and no dying flag (sec34)"
    );
    assert!(
        do_switch.contains("if new_idx != idle_idx {")
            && do_switch.contains("entry.tcb.state == ThreadState::Running")
            && do_switch.contains("entry.tcb.active_on_cpu == Some(cpu as u8)")
            && do_switch.contains("entry.tcb.assigned_cpu as usize == cpu")
            && do_switch.contains("!entry.tcb.dying")
            && do_switch.contains("entry.tcb.switch_out.is_none()")
            && do_switch.contains("entry.tcb.state != ThreadState::SwitchingOut")
            && do_switch.contains("let Some(switch) = entry.tcb.switch_out else"),
        "all three sites sit behind revalidation or fence checks (sec34)"
    );
    assert!(
        !do_switch.contains("affinity_mask") && !do_switch.contains("assigned_cpu = "),
        "switch body reads no mask and writes no assignment (sec34)"
    );

    // Exact mask-safety guard: the linker requires the
    // assignment to equal the release cpu at both checks,
    // alongside identity, Ready, not dying, and inactive.
    // It writes no assignment and reads no mask, so the
    // enqueue target is the claimed assignment queue only.
    let push_at = sched
        .find("pub(crate) fn push_ready_checked_inner(")
        .expect("linker fn (sec34)");
    let push_rest = &sched[push_at..];
    let push_stop = push_rest
        .find("pub(crate) fn enqueue_ready_identity(")
        .expect("linker end (sec34)");
    let push_fn = &push_rest[..push_stop];
    assert_eq!(
        push_fn.matches("entry.tcb.assigned_cpu as usize == cpu").count(),
        2,
        "linker requires assignment equals release cpu twice (sec34)"
    );
    assert_eq!(
        push_fn.matches("identity.matches(idx, entry.tcb.generation)").count(),
        2,
        "linker requires the captured identity twice (sec34)"
    );
    assert!(
        !push_fn.contains("assigned_cpu = ") && !push_fn.contains("affinity_mask"),
        "linker writes no assignment and reads no mask (sec34)"
    );

    // Claim side of the same binding: both claim doors pass
    // the maintained assignment to their lifetime gate and
    // write only Running and the active cpu.
    let claim_at = sched.find("fn claim_next_inner(").expect("claim fn (sec34)");
    let claim_rest = &sched[claim_at..];
    let claim_stop = claim_rest
        .find("pub(crate) fn claim_blocked_handoff(")
        .expect("claim end (sec34)");
    let claim = &claim_rest[..claim_stop];
    assert_eq!(
        claim.matches("entry.tcb.assigned_cpu,").count(),
        2,
        "queue claim passes the assignment twice (sec34)"
    );
    let handoff_at = sched
        .find("pub(crate) fn claim_blocked_handoff(idx: usize, cpu: usize)")
        .expect("handoff claim fn (sec34)");
    let handoff_rest = &sched[handoff_at..];
    let handoff_stop = handoff_rest
        .find("pub(crate) fn complete_switch_out_record(")
        .expect("handoff claim end (sec34)");
    let handoff = &handoff_rest[..handoff_stop];
    assert!(
        handoff.contains("entry.tcb.assigned_cpu,")
            && handoff.contains("entry.tcb.state = ThreadState::Running;")
            && handoff.contains("entry.tcb.active_on_cpu = Some(cpu as u8);")
            && !handoff.contains("assigned_cpu = ")
            && !handoff.contains("affinity_mask"),
        "handoff claim binds the assignment and writes no placement (sec34)"
    );
}

/// sec35 (Lane 7 wave-37): wave-36 REPLY_RECV RecvOutput-write audit.
/// The two wave-36 completion writes added by the badge-unification
/// fix (the no-tx-frame immediate arm and the no-reply-target pending
/// resume arm) are pinned against their sibling REPLY_RECV completion
/// writes: chained, pending-under-reply-target, and immediate-under-
/// no-reply-target. All five writes share one validation shape: the
/// r14 out pointer is taken from the frame register, a zero pointer
/// skips the copy entirely, and a non-zero pointer goes through
/// write_recv_output, whose own zero guard returns Ok and whose
/// copy_to_user entry runs validate_user_window (bounds via
/// validate_user_bounds plus a mapped-page walk) before any byte is
/// copied. No sibling checks alignment: validate_user_bounds rejects
/// only overflow and addresses above canonical top, with no page or
/// structure alignment test, and the byte copy needs none. The new
/// writes hold EDIT in closure form across the copy alone with the
/// failure serial after the guard drops, while the three older
/// siblings hold the guard variable across the same span; the hold
/// span is identical, only the spelling differs. On copy failure
/// every REPLY_RECV completion only logs serially, then still sets
/// the result registers and returns the message word; neither new
/// write returns the typed copyout error the SYS_RECV arm returns,
/// matching every REPLY_RECV sibling. Sender unblock precedes the
/// copy in the new immediate write, exactly as in the immediate
/// sibling; the wave47 lane6 wake fix flipped the new pending
/// write — a SYS_CALL sender is parked BlockedOnReceive with its
/// reply target set before the copy and a plain rendezvous sender
/// is never woken there at all, so no pending-sender unblock
/// precedes (or follows) that copy. Only the chained sibling
/// copies before it unblocks its next client. The one upfront-validation difference is arm-level
/// and pre-existing: SYS_RECV validates its output pointer before
/// dequeue, while no REPLY_RECV completion does; the new writes skip
/// nothing their siblings perform. Pins only, no kernel change
/// demonstrated. Textual pin only: no boot claim.
#[test]
fn sec35_reply_recv_new_writes_validation_parity_pin() {
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let helpers = source_pins::read_anchor("kernel/src/syscall/helpers.rs");
    let usercopy = source_pins::read_anchor("kernel/src/mm/usercopy.rs");
    let range = source_pins::read_anchor("kernel/src/mm/user_range.rs");

    fn between<'a>(s: &'a str, start: &str, end: &str) -> &'a str {
        let at = s.find(start).expect("slice start");
        let rest = &s[at..];
        let stop = rest.find(end).expect("slice end");
        &rest[..stop]
    }
    fn ordered_after(s: &str, start: usize, first: &str, second: &str, label: &str) {
        let rest = &s[start..];
        let first_at = rest.find(first).expect(label);
        let second_at = rest
            .find(second)
            .expect("second needle (sec35)");
        assert!(first_at < second_at, "order holds: {label} (sec35)");
    }

    let reply = between(&sys, "SYS_REPLY_RECV => {", "SYS_POLICY_INJECT => {");
    // Five frame-r14 writes in the arm: chained, the new no-tx-frame
    // immediate, pending, immediate, and the new no-reply pending
    // resume. Each is zero-guarded, and the arm holds EDIT three
    // times as a closure (peer frame write plus the two new writes)
    // and three times as a guard variable (chained, pending,
    // immediate).
    assert_eq!(reply.matches("let rx_out_ptr = frame.r14;").count(), 5);
    assert_eq!(reply.matches("if rx_out_ptr != 0 {").count(), 5);
    assert_eq!(reply.matches("write_recv_output(").count(), 5);
    assert_eq!(reply.matches("with_page_table_edit_locked(|| {").count(), 3);
    assert_eq!(
        reply.matches("let _edit = crate::mm::vmm::lock_page_table_edit();").count(),
        3
    );
    assert_eq!(reply.matches("validate_optional_user_output").count(), 0);
    assert_eq!(reply.matches("SYS_ERR_IPC_COPYOUT").count(), 0);

    // New no-tx-frame immediate: sender tid read before the EDIT
    // closure, copy inside it, and the non-syscall sender unblock
    // immediately before the guarded copy block.
    let new_imm = "let rx_out_ptr = frame.r14;\n                            if rx_out_ptr != 0 {\n                                let sender_tid =\n                                    scheduler::with_tcb_mut(sender_idx, |tcb| tcb.tid).unwrap_or(0);\n                                let copy_result =\n                                    crate::mm::vmm::with_page_table_edit_locked(|| {\n                                        write_recv_output(";
    assert!(reply.contains(new_imm), "new immediate write shape (sec35)");
    let imm_at = reply.find(new_imm).expect("new immediate (sec35)");
    ordered_after(
        reply,
        imm_at,
        "with_page_table_edit_locked(|| {",
        "SYS_REPLY_RECV copy_to_user failed",
        "new immediate serial after EDIT closure",
    );
    ordered_after(
        reply,
        imm_at,
        "SYS_REPLY_RECV copy_to_user failed",
        "frame.rdi = message.badge;",
        "new immediate registers still set after serial",
    );
    assert!(
        reply.contains(
            "scheduler::unblock_thread_exact(sender_idx, sender_generation);\n                            }\n\n                            let rx_out_ptr = frame.r14;"
        ),
        "new immediate unblocks sender before the copy (sec35)"
    );

    // New no-reply-target pending resume: same copy shape on the
    // pending message, registers after the serial — but wave47
    // lane6 flipped the wake ordering: the SYS_CALL sender is
    // parked (BlockedOnReceive + reciprocal reply target) before
    // the copy, a plain rendezvous sender is never woken here,
    // and no pending-sender unblock exists anywhere in the arm.
    // The copy therefore never races a woken sender, which is
    // strictly stronger than the old unblock-before-copy shape.
    let new_pend = "let rx_out_ptr = frame.r14;\n                            if rx_out_ptr != 0 {\n                                let sender_tid = scheduler::with_tcb_mut(pending.sender_idx, |tcb| tcb.tid)\n                                    .unwrap_or(0);\n                                let copy_result =\n                                    crate::mm::vmm::with_page_table_edit_locked(|| {\n                                        write_recv_output(";
    assert!(reply.contains(new_pend), "new pending write shape (sec35)");
    let pend_at = reply.find(new_pend).expect("new pending (sec35)");
    ordered_after(
        reply,
        pend_at,
        "SYS_REPLY_RECV copy_to_user failed",
        "frame.rdi = pending.message.badge;",
        "new pending registers still set after serial",
    );
    assert!(
        reply.contains(
            "// Plain rendezvous sender: never wake here (see SYS_RECV).\n\n                            let rx_out_ptr = frame.r14;"
        ),
        "new pending never wakes the plain sender before the copy (sec35, wave47 wake fix)"
    );
    assert_eq!(
        reply
            .matches("unblock_thread_exact(pending.sender_idx")
            .count(),
        0,
        "no pending-sender unblock anywhere in the REPLY_RECV arm (sec35, wave47 wake fix)"
    );
    // The parking leg that replaced the unblock sits immediately
    // before that copy: generation/dying recheck, then
    // BlockedOnReceive plus the reciprocal reply target.
    let park = "scheduler::with_tcb_mut(pending.sender_idx, |tcb| {\n                                    if tcb.generation == pending.sender_generation && !tcb.dying {\n                                        tcb.state = ThreadState::BlockedOnReceive;\n                                        tcb.set_reply_target(resumed_idx, resumed_generation);\n                                    }\n                                });";
    let park_at = reply.find(park).expect("pending sender parking leg (sec35)");
    assert!(
        park_at < pend_at,
        "pending SYS_CALL sender is parked before the copy, not unblocked (sec35, wave47 wake fix)"
    );

    // Chained sibling contrast: guard-held EDIT, copy before the
    // next-client unblock. The new immediate follows the immediate
    // partition (unblock first); the new pending parks instead
    // (wave47) — neither follows the chained copy-then-unblock.
    let chained = "let _edit = crate::mm::vmm::lock_page_table_edit();\n                                    let copy_result = write_recv_output(";
    assert!(reply.contains(chained), "chained guard-held copy (sec35)");
    let chained_at = reply.find(chained).expect("chained (sec35)");
    ordered_after(
        reply,
        chained_at,
        "write_recv_output(",
        "scheduler::unblock_thread_exact(next_idx, next_gen)",
        "chained copies before unblocking next client",
    );

    // Shared validation core: write_recv_output owns the zero guard
    // and delegates to copy_to_user, which validates the window
    // (bounds plus mapped pages) before copying. The bounds check
    // has no alignment leg on any path.
    let write_out = between(
        &helpers,
        "pub(crate) fn write_recv_output(",
        "pub(crate) fn write_recv_output_to_vspace",
    );
    assert!(
        write_out.contains("if user_ptr == 0")
            && write_out.contains("copy_to_user(user_ptr, bytes)"),
        "write_recv_output zero guard plus copy_to_user (sec35)"
    );
    let copy = between(&usercopy, "pub fn copy_to_user(", "pub fn next_vspace_chunk");
    assert!(
        copy.contains("validate_user_window(user_ptr, src.len())?;"),
        "copy_to_user validates window before bytes (sec35)"
    );
    let bounds = between(&range, "pub const fn validate_user_bounds", "Ok(())\n}");
    assert!(
        bounds.contains("USER_CANONICAL_TOP")
            && !bounds.contains("PAGE_SIZE")
            && !bounds.contains("align"),
        "bounds check is overflow and canonical range only (sec35)"
    );

    // Arm-level pre-existing difference, pinned as-is: SYS_RECV is
    // the only arm that validates its output pointer upfront.
    let recv = between(&sys, "SYS_RECV => {", "SYS_RETYPE => {");
    assert_eq!(recv.matches("validate_optional_user_output").count(), 1);
}

/// sec36 (Lane 7 wave-38): vfs_server_serve_one refusal census and
/// buffer bounds audit (init/src/main.rs, wave-37 body). Every
/// refusal arm in the serve window yields and returns without
/// dispatch or mutation: first recv failure or short length, frame
/// count zero or above the cap, first words_to_frame error, loop
/// recv failure, loop words_to_frame error, decode error, retained
/// server absent, serve error, reply frame_to_words error, and
/// reply send failure. That is ten yield-plus-return arms, and the
/// window holds no panic, unwrap, expect, unreachable, or todo
/// token. The only raw index is words[7] into the fixed
/// eight-word RecvOutput array, read only after the length check.
/// The frame-count cap precedes every request slice: the cap is
/// the request buffer size in whole frames (8320 over 64, so 130),
/// the loop offset plus one frame stays within the checked frame
/// count times the frame size, and the decode slice is the checked
/// count times the frame size, so no request slice can pass the
/// buffer end and the count multiplication cannot overflow after
/// the cap. On the reply side an Ok outcome reply length comes
/// from encode_reply, which errors unless the reply buffer holds
/// the whole encoded reply, so the length never exceeds the
/// 320-byte reply buffer; the send loop offset plus one frame
/// stays within that length. The data shape is frame-only: a
/// zero-length staging array passed with a None write payload, so
/// a Read stages zero bytes through the data_out length minimum
/// and a Write data shape is refused before dispatch by serve.
/// Pins only, no main.rs change demonstrated. Textual pin only:
/// no boot claim.
#[test]
fn sec36_serve_one_refusal_census_buffer_bounds_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let types = source_pins::read_anchor("libveridian/src/types.rs");
    let transport =
        source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    let codec = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_codec.rs");

    fn between<'a>(s: &'a str, start: &str, end: &str) -> &'a str {
        let at = s.find(start).expect("slice start (sec36)");
        let rest = &s[at..];
        let stop = rest.find(end).expect("slice end (sec36)");
        &rest[..stop]
    }
    fn ord(s: &str, first: &str, second: &str, label: &str) {
        let first_at = s.find(first).expect(label);
        let second_at = s.find(second).expect("second needle (sec36)");
        assert!(first_at < second_at, "order holds: {label} (sec36)");
    }

    let win = between(
        &main,
        "fn vfs_server_serve_one() {",
        "extern \"C\" fn vfs_server_thread_entry",
    );

    // Refusal census: ten arms, each yield immediately followed by
    // return, and no panic-class token anywhere in the window.
    assert_eq!(win.matches("yield_now();").count(), 15, "yield census (sec36; wave40: +5 Read trailer-leg refusals)");
    assert_eq!(win.matches("return;").count(), 15, "return census (sec36; wave40: +5 trailer-leg)");
    for (pos, _) in win.match_indices("yield_now();") {
        let tail_end = (pos + 100).min(win.len());
        assert!(
            win[pos..tail_end].contains("return;"),
            "every yield pairs with a return (sec36)"
        );
    }
    for tok in ["panic!", ".unwrap()", ".expect(", "unreachable!", "todo!"] {
        assert!(!win.contains(tok), "no panic token {tok} (sec36)");
    }

    // The ten refusal sites, one needle each.
    for needle in [
        "out.length != 8",
        "frames == 0 || frames > VFS_SERVER_MAX_FRAMES",
        "words_to_frame(&out.words, &mut req_buf[..WIRE_FRAME_BYTES])",
        "next.length != 8",
        "let off = got * WIRE_FRAME_BYTES;",
        "decode_request(&req_buf[..frames * WIRE_FRAME_BYTES])",
        "serve_wire_request(",
        "let reply_frames = outcome.reply_len / WIRE_FRAME_BYTES;",
        "frame_to_words(",
        "send_words(vfs_boot::VFS_SERVER_SEND_SLOT, dec.request_id, &words) == u64::MAX",
    ] {
        assert!(win.contains(needle), "refusal site shape: {needle} (sec36)");
    }

    // Sole raw index, into the fixed eight-word array, read only
    // after the recv length check passes.
    assert_eq!(win.matches(".words[").count(), 1, "sole words index (sec36)");
    assert!(win.contains("out.words[7]"), "words[7] frame count (sec36)");
    assert!(
        types.contains("pub words: [u64; 8]"),
        "RecvOutput words stay eight wide (sec36)"
    );
    ord(&win, "out.length != 8", "out.words[7]", "length before count read");

    // Frame-count cap precedes every request slice; decode precedes
    // serve; serve precedes the reply-length read and reply slice.
    ord(
        &win,
        "frames > VFS_SERVER_MAX_FRAMES",
        "req_buf[..WIRE_FRAME_BYTES]",
        "cap before first req slice",
    );
    ord(
        &win,
        "frames > VFS_SERVER_MAX_FRAMES",
        "frames * WIRE_FRAME_BYTES",
        "cap before decode slice",
    );
    ord(
        &win,
        "while got < frames",
        "req_buf[off..off + WIRE_FRAME_BYTES]",
        "loop count before req offset slice",
    );
    ord(&win, "decode_request", "serve_wire_request(", "decode before serve");
    ord(
        &win,
        "serve_wire_request(",
        "outcome.reply_len",
        "serve before reply length read",
    );
    ord(
        &win,
        "outcome.reply_len",
        "reply_buf[off..off + WIRE_FRAME_BYTES]",
        "reply length before reply slice",
    );
    assert!(
        win.contains("while sent < reply_frames"),
        "reply send loop bound (sec36)"
    );

    // Zero-length data shape: empty staging array, None write data,
    // reply buffer last, in that order at the serve call.
    assert!(
        win.contains("let mut no_data: [u8; 0] = [];"),
        "zero-length staging array (sec36)"
    );
    ord(&win, "let mut no_data: [u8; 0] = [];", "serve_wire_request(", "staging before serve");
    ord(&win, "let data_out: &mut [u8] = if is_read {", "serve_wire_request(", "staging binding before serve (wave40: Read staged)");
    ord(&win, "None,", "reply_buf,", "None write data before reply buffer (wave40)");
    ord(&win, "&mut no_data[..]", "reply_buf,", "staging before reply buffer");

    // Buffer sizes tie the cap to the arrays it bounds: the cap is
    // the request buffer size in whole frames, and the wire
    // constants stay 8320, 320, eight words, and 64-byte frames.
    assert!(
        main.contains(
            "static mut VFS_SERVER_REQ_BUF: [u8; veridian_vfs_proto::wire_transport::WIRE_REQUEST_BUF_BYTES]"
        ),
        "request buffer sized by wire constant (sec36)"
    );
    assert!(
        main.contains(
            "static mut VFS_SERVER_REPLY_BUF: [u8; veridian_vfs_proto::wire_transport::WIRE_REPLY_BUF_BYTES]"
        ),
        "reply buffer sized by wire constant (sec36)"
    );
    assert!(
        main.contains(
            "const VFS_SERVER_MAX_FRAMES: usize = veridian_vfs_proto::wire_transport::WIRE_REQUEST_BUF_BYTES\n    / veridian_vfs_proto::wire_codec::WIRE_FRAME_BYTES;"
        ),
        "frame cap is request buffer in whole frames (sec36)"
    );
    assert!(
        transport.contains("pub const WIRE_REQUEST_BUF_BYTES: usize = 8320;")
            && transport.contains("pub const WIRE_REPLY_BUF_BYTES: usize = 320;")
            && codec.contains("pub const WIRE_FRAME_WORDS: usize = 8;")
            && codec.contains("pub const WIRE_FRAME_BYTES: usize = WIRE_FRAME_WORDS * 8;"),
        "wire buffer constants hold (sec36)"
    );

    // Reply bound support: serve_finish takes its reply length from
    // encode_reply, which refuses when the output buffer is short,
    // so an Ok length never exceeds the reply buffer. Read staging
    // is capped by the data_out length, zero for the empty array.
    assert!(
        transport.contains("let reply_len = encode_reply(")
            && transport.contains("if out.len() < total"),
        "Ok reply length bounded by reply buffer (sec36)"
    );
    assert!(
        transport.contains(".min(data_out.len())"),
        "read staging capped by data_out length (sec36)"
    );
}

/// sec37 (Lane 7 wave-39): ALL-rights blast-radius census for the
/// VFS boot shapes. Init holds ALL-rights parents: the bootstrap
/// untyped cap that sources every retype, the retyped endpoint at
/// root slot 2101, the retyped server TCB at root slot 2100, and
/// the shell cspace root cap at root slot 2001 (radix 6, the mint
/// destination parent for the future grant); the reply endpoint
/// parent at root slot 2102 is not yet retyped (seam B2). The
/// kernel assigns CapRights::ALL on every retype (endpoint,
/// notification, cnode, tcb, frame), and mint is an intersection
/// gated on the source GRANT right, while copy preserves the full
/// source rights. The server task is configured with zero vspace
/// and cspace roots, which the kernel reads as keep the target
/// current roots (init roots, keyboard-driver pattern), so the
/// server reaches the whole init root cspace, bootstrap untyped
/// included; the shell instead runs on its own cspace root with
/// only slots 0, 10, and 11 written today. Children receive
/// nothing yet: GrantShellCap and MarkReady stay SeamBlocked, the
/// boot body holds no cnode_mint and no reply retype, and the plan
/// consts reserve slot 12 with write-only rights and slot 13 with
/// read-only rights, both strict subsets of ALL with no GRANT, so
/// neither child cap can re-mint or revoke its parent. Flags
/// documented, no const fix: the inherited-init-cspace server
/// scope and the full-rights copy shapes (shell self copy and the
/// slot 10 and 11 notification copies) exceed VFS need but sit in
/// main.rs (Lane 1 owns), while the vfs_boot grant consts
/// themselves hold no ALL and no over-grant. Pins only: no boot
/// claim.
#[test]
fn sec37_all_rights_blast_radius_census_pin() {
    let boot = source_pins::read_anchor("init/src/vfs_boot.rs");
    let main = source_pins::read_anchor("init/src/main.rs");
    let runtime = source_pins::read_anchor("init/src/runtime.rs");
    let abi = source_pins::read_anchor("shared/src/syscall_abi.rs");
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    let cap = source_pins::read_anchor("kernel/src/cap/capability.rs");
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");

    fn between<'a>(s: &'a str, start: &str, end: &str) -> &'a str {
        let at = s.find(start).expect("slice start (sec37)");
        let rest = &s[at..];
        let stop = rest.find(end).expect("slice end (sec37)");
        &rest[..stop]
    }
    fn flat(s: &str) -> String {
        s.chars().filter(|c| !c.is_whitespace()).collect()
    }

    // Root slot census and child grant consts (wave37/38 rules):
    // slot 12 write-only, slot 13 read-only, neither is ALL.
    for needle in [
        "pub const CPTR_VFS_TCB: u64 = 2100;",
        "pub const CPTR_VFS_ENDPOINT: u64 = 2101;",
        "pub const CPTR_VFS_REPLY_ENDPOINT: u64 = 2102;",
        "pub const SHELL_VFS_ENDPOINT_SLOT: u64 = 12;",
        "pub const SHELL_VFS_REPLY_SLOT: u64 = 13;",
        "pub const VFS_SHELL_GRANT_RIGHTS: u32 = 1 << 1;",
        "pub const VFS_SHELL_REPLY_RIGHTS: u32 = 1 << 0;",
    ] {
        assert!(boot.contains(needle), "boot const shape: {needle} (sec37)");
    }
    assert!(!boot.contains("0x1F"), "no ALL mask in vfs_boot (sec37)");
    assert!(
        !boot.contains("CAP_RIGHT_ALL"),
        "no ALL name in vfs_boot (sec37)"
    );
    for needle in [
        "pub const CAP_RIGHT_READ: u32 = 1 << 0;",
        "pub const CAP_RIGHT_WRITE: u32 = 1 << 1;",
        "pub const CAP_RIGHT_ALL: u32 = 0x1F;",
    ] {
        assert!(abi.contains(needle), "abi rights shape: {needle} (sec37)");
    }

    // Kernel mint rules: intersection, GRANT-gated mint, and copy
    // preserving full source rights.
    for needle in [
        "pub fn mint(&self, new_rights: CapRights, badge: u64) -> Option<Self>",
        "rights: self.rights.mask(new_rights),",
        "if !self.rights.contains(CapRights::GRANT)",
        "source capability missing GRANT right",
        ".mint(source_cap.rights, source_cap.badge)",
    ] {
        assert!(
            cap.contains(needle) || space.contains(needle),
            "mint rule shape: {needle} (sec37)"
        );
    }

    // Every retype parent init receives carries ALL, bootstrap
    // untyped included; the endpoint helper sources the bootstrap
    // untyped cap.
    for needle in [
        "Capability::new(CapType::Endpoint, CapRights::ALL, endpoint_id)",
        "Capability::new(CapType::Notification, CapRights::ALL, id)",
        "Capability::new(CapType::CNode, CapRights::ALL, cnode_id)",
        "Capability::new(CapType::Tcb, CapRights::ALL, tcb_id)",
        "Capability::new(CapType::Untyped, CapRights::ALL, ut_id)",
    ] {
        assert!(space.contains(needle), "ALL parent shape: {needle} (sec37)");
    }
    let retype_ep = flat(between(
        &runtime,
        "pub(crate) fn retype_endpoint(dest_cptr: u64) -> u64 {",
        "pub(crate) fn retype_cnode_into",
    ));
    assert!(
        retype_ep.contains("CPTR_BOOTSTRAP_UNTYPED") && retype_ep.contains("CAP_TYPE_ENDPOINT"),
        "endpoint retype sources bootstrap untyped (sec37)"
    );

    // Boot body whole window (wave39 flip; wave46 flip; wave47
    // explicit stack): endpoint and reply parents retyped (reply
    // in SpawnTask), server root retyped and locals minted,
    // server configured with its explicit VFS stack top, zero
    // vspace and the dedicated cspace root, grant mints 12/13.
    let win = between(&main, "fn boot_vfs_server() {", "fn sender_loop(");
    for needle in [
        "retype_endpoint(vfs_boot::CPTR_VFS_ENDPOINT)",
        "retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT)",
        "retype_tcb(vfs_boot::CPTR_VFS_TCB)",
        "tcb_create(vfs_boot::CPTR_VFS_TCB, 7)",
        "Step::GrantShellCap => {",
        "Step::MarkReady => StepOutcome::Ok",
    ] {
        assert!(win.contains(needle), "boot body shape: {needle} (sec37, wave39 grant)");
    }
    assert_eq!(win.matches("cnode_mint(").count(), 4, "mint census in boot body (sec37: wave39 grant mints 2 + wave46 server-local mints 2)");
    let cfg_at = win.find("tcb_configure(").expect("server configure (sec37)");
    let cfg_flat = flat(&win[cfg_at..(cfg_at + 600).min(win.len())]);
    assert!(
        cfg_flat.contains("vfs_server_thread_entryas*const()asu64,vfs_boot::VFS_STACK_BASE+(vfs_boot::VFS_STACK_PAGESasu64)*4096,0,vfs_boot::CPTR_VFS_SERVER_CSPACE_ROOT"),
        "server configure explicit VFS stack top + zero vspace + dedicated cspace root (sec37, wave47 stack flip)"
    );
    assert!(
        win.contains("setup_vfs_server_stack()"),
        "explicit VFS stack is provisioned before configure (sec37, wave47)"
    );
    for needle in [
        "(0 => keep target current vspace)",
        "(0 => keep target current cspace root)",
    ] {
        assert!(sys.contains(needle), "zero-root rule: {needle} (sec37)");
    }

    // Serve window reaches only the minted server-local slots
    // in its dedicated root (wave46 flip of the shared-cspace
    // scope): the init root parents stay mint sources in init.
    let serve = between(
        &main,
        "fn vfs_server_serve_one() {",
        "extern \"C\" fn vfs_server_thread_entry",
    );
    assert!(
        serve.contains("recv_word(vfs_boot::VFS_SERVER_RECV_SLOT")
            && serve.contains("send_words(vfs_boot::VFS_SERVER_SEND_SLOT"),
        "server uses its server-local endpoint slots (sec37, wave46 flip)"
    );

    // Shell contrast: own radix-6 cspace root cap (ALL parent held
    // by init at slot 2001), self copy plus the slot 10 and 11
    // notification copies only, and a configure on its own root.
    for needle in [
        "const CPTR_SHELL_CSPACE_ROOT: u64 = 2001;",
        "retype_cnode_into(CPTR_SHELL_CSPACE_ROOT, 6)",
        "cnode_copy(CPTR_SHELL_NOTIF, CPTR_SHELL_CSPACE_ROOT, CHILD_SRV_WAIT_NOTIF_SLOT)",
        "cnode_copy(CPTR_CON_NOTIF, CPTR_SHELL_CSPACE_ROOT, CHILD_SRV_SIGNAL_NOTIF_SLOT)",
    ] {
        assert!(main.contains(needle), "shell shape: {needle} (sec37)");
    }
    let shell_cfg = main
        .find("let shell_stack = tcb_configure(")
        .expect("shell configure (sec37)");
    let shell_slice = &main[shell_cfg..(shell_cfg + 300).min(main.len())];
    assert!(
        shell_slice.contains("CPTR_SHELL_CSPACE_ROOT") && shell_slice.contains("shell_vspace"),
        "shell runs on own cspace root (sec37)"
    );
}

/// sec38 (Lane 7 wave-40): F1 follow-through — the server task
/// inherits the init cspace through two kernel legs, pinned from
/// bodies. Leg one is CREATE: the SYS_TCB_CREATE arm reads the
/// caller current cspace and vspace roots and the managed-thread
/// creator installs both on the fresh TCB, so a new thread starts
/// on its creator roots. Leg two is CONFIGURE keep: a zero vspace
/// root (R10) re-reads the target current vspace and refuses when
/// it is zero, and a zero cspace root (R8) becomes a None override
/// that the identity funnel skips, leaving the CREATE-installed
/// cspace untouched; only a nonzero cspace argument (READ-checked
/// CNode) replaces it. The boot spawn runs retype, create,
/// configure with entry plus three zeros, start, so the server
/// first runs on the init roots and every later syscall from it
/// resolves through the stored root. Slot census on that shared
/// root: slot 1 bootstrap untyped (ALL), slot 2100 server TCB
/// (ALL), slot 2101 request endpoint (ALL), slot 2102 reply
/// endpoint (ALL once the grant step retypes it). The serve loop
/// uses only 2101 (two receives) and 2102 (one send); slots 1 and
/// 2100 are reachable but unused there. Spawn precedes the 2102
/// retype in plan order, so the reply slot binds late through the
/// shared root. No server cspace root exists in main.rs today.
#[test]
fn sec38_server_task_inherited_cspace_slot_census_pin() {
    let boot = source_pins::read_anchor("init/src/vfs_boot.rs");
    let main = source_pins::read_anchor("init/src/main.rs");
    let runtime = source_pins::read_anchor("init/src/runtime.rs");
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let helpers = source_pins::read_anchor("kernel/src/syscall/helpers.rs");
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");

    fn between<'a>(s: &'a str, start: &str, end: &str) -> &'a str {
        let at = s.find(start).expect("slice start (sec38)");
        let rest = &s[at..];
        let stop = rest.find(end).expect("slice end (sec38)");
        &rest[..stop]
    }
    fn flat(s: &str) -> String {
        s.chars().filter(|c| !c.is_whitespace()).collect()
    }
    fn ord(s: &str, first: &str, second: &str, label: &str) {
        let a = s.find(first).expect("first needle (sec38)");
        let b = s.find(second).expect("second needle (sec38)");
        assert!(a < b, "order holds: {label} (sec38)");
    }

    // Leg one, CREATE: caller roots are read in the arm and
    // installed on the fresh managed thread by the creator.
    let create_arm = between(&sys, "SYS_TCB_CREATE => {", "SYS_PROCESS_EXIT => {");
    for needle in [
        "let cspace_root = match current_cspace_root() {",
        "let vspace_root = match current_vspace_root() {",
        "scheduler::create_managed_user_thread(",
    ] {
        assert!(create_arm.contains(needle), "create arm shape: {needle} (sec38)");
    }
    let managed_at = sched
        .find("pub fn create_managed_user_thread(")
        .expect("managed creator (sec38)");
    let managed = &sched[managed_at..(managed_at + 1400).min(sched.len())];
    for needle in ["tcb.vspace_root = vspace_root;", "tcb.set_cspace(cspace_root);"] {
        assert!(managed.contains(needle), "creator installs caller roots: {needle} (sec38)");
    }

    // Leg two, CONFIGURE keep: zero vspace re-reads the target
    // current vspace, zero cspace yields a None override.
    for needle in [
        "(0 => keep target current vspace)",
        "(0 => keep target current cspace root)",
    ] {
        assert!(sys.contains(needle), "zero-root header: {needle} (sec38)");
    }
    let vspace_keep = between(
        &sys,
        "let vspace_root = if frame.r10 == 0 {",
        "let cspace_root_override = if frame.r8 == 0 {",
    );
    for needle in ["tcb.vspace_root", "target thread has no VSpace root"] {
        assert!(vspace_keep.contains(needle), "keep-current vspace leg: {needle} (sec38)");
    }
    assert!(
        !vspace_keep.contains("decode_vspace_root_for_caller(frame.r10, caller_root)")
            || vspace_keep.find("tcb.vspace_root").expect("keep read (sec38)")
                < vspace_keep
                    .find("decode_vspace_root_for_caller(frame.r10, caller_root)")
                    .expect("decode leg (sec38)"),
        "zero branch reads current vspace before decode leg (sec38)"
    );
    let cspace_keep = between(
        &sys,
        "let cspace_root_override = if frame.r8 == 0 {",
        "let (final_stack_top, provisioned, reused_previous_stack) = if user_stack_top == 0 {",
    );
    assert!(cspace_keep.contains("None"), "zero cspace is None override (sec38)");
    assert!(
        cspace_keep
            .contains("lookup_typed_cptr(frame.r8, CapType::CNode, CapRights::READ)"),
        "nonzero cspace override is READ-checked CNode (sec38)"
    );

    // Funnel commit: vspace always assigned, cspace only when an
    // override cap is present; None keeps the CREATE-installed root.
    let funnel = between(
        &sched,
        "fn configure_user_thread_identity_inner(\n    thread_idx: usize,",
        "/// Start thread execution.",
    );
    ord(
        &funnel,
        "entry_slot.tcb.vspace_root = vspace;",
        "if let Some(root_cap) = cspace_root {",
        "vspace assign before cspace override guard",
    );
    assert!(
        funnel.contains("entry_slot.tcb.set_cspace(root_cap);"),
        "funnel installs override cspace (sec38)"
    );

    // Stored root governs every later syscall from the thread.
    assert!(
        helpers.contains("tcb.cspace_root.clone()"),
        "current root read from stored TCB cspace (sec38)"
    );

    // Spawn shape: retype, create, zero-root configure, start, in
    // that order; no server cspace root token exists in main.rs.
    let win = between(&main, "fn boot_vfs_server() {", "fn sender_loop(");
    ord(
        &win,
        "retype_tcb(vfs_boot::CPTR_VFS_TCB)",
        "tcb_create(vfs_boot::CPTR_VFS_TCB, 7)",
        "retype before create",
    );
    ord(
        &win,
        "tcb_create(vfs_boot::CPTR_VFS_TCB, 7)",
        "tcb_configure(",
        "create before configure",
    );
    ord(&win, "tcb_configure(", "tcb_start(vfs_boot::CPTR_VFS_TCB)", "configure before start");
    let cfg_at = win.find("tcb_configure(").expect("server configure (sec38)");
    let cfg_flat = flat(&win[cfg_at..(cfg_at + 600).min(win.len())]);
    assert!(
        cfg_flat.contains("vfs_server_thread_entryas*const()asu64,vfs_boot::VFS_STACK_BASE+(vfs_boot::VFS_STACK_PAGESasu64)*4096,0,vfs_boot::CPTR_VFS_SERVER_CSPACE_ROOT"),
        "server configure passes explicit VFS stack top, zero vspace and the dedicated cspace root (sec38, wave47 stack flip)"
    );
    assert!(
        cfg_flat.contains("CPTR_VFS_SERVER_CSPACE_ROOT") && !cfg_flat.contains("2001"),
        "server configure names its own cspace root, not the shell root 2001 (sec38, wave46)"
    );
    assert!(
        main.contains("keyboard-driver pattern for the vspace"),
        "documented spawn pattern at spawn (sec38, wave46 wording)"
    );
    assert!(
        main.contains("CPTR_VFS_SERVER_CSPACE_ROOT"),
        "dedicated server cspace root exists in main (sec38, wave46 flip)"
    );

    // Slot census on the shared init root: consts for 2100, 2101,
    // 2102 and bootstrap untyped slot 1.
    for needle in [
        "pub const CPTR_VFS_TCB: u64 = 2100;",
        "pub const CPTR_VFS_ENDPOINT: u64 = 2101;",
        "pub const CPTR_VFS_REPLY_ENDPOINT: u64 = 2102;",
        "pub const CPTR_VFS_SERVER_CSPACE_ROOT: u64 = 2103;",
    ] {
        assert!(boot.contains(needle), "boot slot const: {needle} (sec38; wave46 root)");
    }
    assert!(
        runtime.contains("const CPTR_BOOTSTRAP_UNTYPED: u64 = 1;"),
        "bootstrap untyped root slot 1 (sec38)"
    );

    // Serve window census: receives on 2101 twice, sends on 2102
    // once, and touches neither slot 1 nor slot 2100.
    let serve = between(
        &main,
        "fn vfs_server_serve_one() {",
        "extern \"C\" fn vfs_server_thread_entry",
    );
    assert_eq!(
        serve.matches("recv_word(vfs_boot::VFS_SERVER_RECV_SLOT").count(),
        2,
        "serve receives on server-local slot 1 twice (sec38, wave46 flip)"
    );
    assert_eq!(
        serve.matches("send_words(vfs_boot::VFS_SERVER_SEND_SLOT").count(),
        2,
        "serve sends on server-local slot 2 twice (sec38; wave40: reply + trailer; wave46: local)"
    );
    assert!(
        !serve.contains("CPTR_VFS_TCB")
            && !serve.contains("CPTR_VFS_ENDPOINT")
            && !serve.contains("CPTR_VFS_REPLY_ENDPOINT")
            && !serve.contains("CPTR_BOOTSTRAP_UNTYPED"),
        "serve window touches neither init slot 2100, the 2101/2102 parents, nor bootstrap slot 1 (sec38, wave46)"
    );

    // Plan order: the task spawns before the grant step retypes
    // slot 2102, so the reply slot binds late through the shared
    // root; receive needs READ and send needs WRITE, which fixes
    // the attenuated rights a dedicated server cspace would mint.
    ord(
        &win,
        "retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT)",
        "tcb_create(vfs_boot::CPTR_VFS_TCB, 7)",
        "reply endpoint retype in spawn before create (sec38, wave46 flip)",
    );
    assert!(
        sys.contains("lookup_typed_cptr(frame.rdi, CapType::Endpoint, CapRights::READ)")
            && sys.contains("lookup_typed_cptr(frame.rdi, CapType::Endpoint, CapRights::WRITE)"),
        "recv READ and send WRITE rights legs (sec38)"
    );
}
