//! Lane 7 Wave-9: `copy_to_user_in_vspace` chunk-plan fault pins.
//!
//! The production entry point is all-or-nothing: it validates the whole
//! window through the pure helpers (`validate_vspace_copy` /
//! `next_vspace_chunk`, mounted from `kernel/src/mm/usercopy.rs`) before
//! writing any byte. These tests drive those exact helpers through a
//! fault-injecting translator and a byte-addressable physical-memory
//! model, pinning every fault position: first chunk, middle chunk, last
//! chunk, direct-map overflow, and address-range overflow. On every
//! fault the destination memory must remain byte-for-byte untouched —
//! the pre-fix loop wrote earlier page chunks before faulting, leaving
//! a torn prefix the (log-and-wake-anyway) caller would expose.

use crate::mm::address::{DIRECT_MAP_OFFSET, PAGE_SIZE};
use crate::mm::usercopy::{next_vspace_chunk, validate_vspace_copy, UserCopyError};

const MEM_LEN: usize = 0x8000;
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

/// Host model of the production two-pass copy: validate the full window
/// first (no writes on fault), then apply each planned chunk.
fn model_copy_to_vspace(
    mem: &mut [u8],
    user_ptr: u64,
    src: &[u8],
    translate: &dyn Fn(u64) -> Option<u64>,
) -> Result<(), UserCopyError> {
    validate_vspace_copy(user_ptr, src.len(), PAGE_SIZE, DIRECT_MAP_OFFSET, translate)?;
    let mut copied = 0usize;
    while copied < src.len() {
        let chunk = next_vspace_chunk(
            user_ptr,
            src.len(),
            copied,
            PAGE_SIZE,
            DIRECT_MAP_OFFSET,
            translate,
        )?
        .expect("chunk validated in pass 1");
        let off = (chunk.dst_direct - DIRECT_MAP_OFFSET) as usize;
        mem[off..off + chunk.len]
            .copy_from_slice(&src[chunk.src_offset..chunk.src_offset + chunk.len]);
        copied += chunk.len;
    }
    Ok(())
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
