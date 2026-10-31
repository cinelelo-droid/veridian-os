//! kvcache-r2-corr regression tests — the corrupt-state shapes the
//! kvcache-r1-rev1 review pinned (REVIEW-KVCACHE-R1.md), exercised
//! through the crate's public API plus the in-crate corruption
//! harness:
//!
//! * R-KVCACHE-R1-2 — a corrupt `sequence_block_table` entry
//!   (`>= total_physical_blocks`) in the fork's share path answers
//!   `InvariantViolation` dry: `ref_counts[p_block]` is never an
//!   unchecked index.
//! * R-KVCACHE-R1-3 — the same corrupt entry under the copy path
//!   refuses before a single block pops: free pool, refcounts, and
//!   the unminted target are untouched, so no half-written mint
//!   leaks. The free-stack pop tail is bounded for the same reason.
//! * R-KVCACHE-R1-1 — the gen-0 never-minted sentinel and the
//!   `active` gate inside `resolve()` distinguish never-minted from
//!   ended fabrications; `Ok(false)` is no longer reachable.

use crate::error::KvCacheError;
use crate::layout::KvShape;
use crate::multi::{
    MultiSeqKvCache, MultiSeqKvConfig, SequenceEvictionPolicy, SequenceId, SequenceState,
};

/// Same shape as `r1_regression_tests`: capacity 4, block size 2.
fn multi_config(max_sequences: usize, total_blocks: usize) -> MultiSeqKvConfig {
    MultiSeqKvConfig {
        shape: KvShape {
            layers: 1,
            kv_heads: 1,
            head_dim: 2,
            capacity_tokens: 4,
        },
        block_size: 2,
        max_sequences,
        max_blocks_per_sequence: 2,
        total_physical_blocks: total_blocks,
        eviction_policy: SequenceEvictionPolicy::SlidingWindow,
    }
}

fn ref_counts_snapshot(cache: &MultiSeqKvCache<u8>) -> [u16; 4] {
    let mut out = [0u16; 4];
    for (i, cell) in out.iter_mut().enumerate() {
        *cell = cache.block_ref_count(i).unwrap();
    }
    out
}

#[test]
fn share_fork_of_corrupt_table_entry_refuses_typed() {
    let config = multi_config(3, 4);
    let mut keys = [0u8; 16];
    let mut values = [0u8; 16];
    let mut table = [usize::MAX; 6];
    let mut states = [SequenceState::default(); 3];
    let mut stack = [0usize; 4];
    let mut ref_counts = [0u16; 4];

    let mut cache = MultiSeqKvCache::new_with_ref_counts(
        config,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut stack,
        &mut ref_counts,
    )
    .unwrap();

    // Partial source (len 2, not full) — the share path.
    let src = cache.start_sequence(0).unwrap();
    cache.push_full_token(src, &[1, 1], &[17, 17]).unwrap();
    cache.push_full_token(src, &[2, 2], &[18, 18]).unwrap();

    let free_before = cache.free_physical_blocks();
    let refs_before = ref_counts_snapshot(&cache);
    let active_before = cache.active_sequences();

    // Corrupt the first table entry of slot 0 to an out-of-pool block.
    cache.corrupt_state_for_testing(4);

    // Typed refusal — never an unchecked `ref_counts` index.
    assert_eq!(
        cache.fork_sequence_prefix(src, 1, 2),
        Err(KvCacheError::InvariantViolation)
    );
    // Nothing moved: the refusal is dry.
    assert_eq!(cache.free_physical_blocks(), free_before);
    assert_eq!(ref_counts_snapshot(&cache), refs_before);
    assert_eq!(cache.active_sequences(), active_before);
}

#[test]
fn copy_fork_of_corrupt_table_entry_is_transactional() {
    let config = multi_config(3, 4);
    let mut keys = [0u8; 16];
    let mut values = [0u8; 16];
    let mut table = [usize::MAX; 6];
    let mut states = [SequenceState::default(); 3];
    let mut stack = [0usize; 4];
    let mut ref_counts = [0u16; 4];

    let mut cache = MultiSeqKvCache::new_with_ref_counts(
        config,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut stack,
        &mut ref_counts,
    )
    .unwrap();

    // cap-4 ring, 7 pushes → full, head = 3 (block-UNALIGNED): the
    // fork takes the copy path. The corrupt entry below sits in
    // logical block 0 — consulted by the copy's second token but NOT
    // by the per-block probe at token 0 (absolute slot 3 → block 1),
    // so only the whole-range token validation catches it.
    let src = cache.start_sequence(0).unwrap();
    for t in 1..=7u8 {
        cache
            .push_full_token(src, &[t, t], &[t + 16, t + 16])
            .unwrap();
    }

    let free_before = cache.free_physical_blocks();
    let refs_before = ref_counts_snapshot(&cache);
    let active_before = cache.active_sequences();

    cache.corrupt_state_for_testing(4);

    assert_eq!(
        cache.fork_sequence_prefix(src, 1, 2),
        Err(KvCacheError::InvariantViolation)
    );

    // Transactional: no block popped, no refcount written, no mint —
    // slot 1 is still never-minted (a fresh mint lands at epoch 1).
    assert_eq!(cache.free_physical_blocks(), free_before);
    assert_eq!(ref_counts_snapshot(&cache), refs_before);
    assert_eq!(cache.active_sequences(), active_before);
    let fresh = cache.start_sequence(1).unwrap();
    assert_eq!(fresh.generation, 1, "target slot half-minted");
}

#[test]
fn copy_fork_of_corrupt_free_stack_is_transactional() {
    let config = multi_config(3, 4);
    let mut keys = [0u8; 16];
    let mut values = [0u8; 16];
    let mut table = [usize::MAX; 6];
    let mut states = [SequenceState::default(); 3];
    let mut stack = [0usize; 4];
    let mut ref_counts = [0u16; 4];

    let mut cache = MultiSeqKvCache::new_with_ref_counts(
        config,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut stack,
        &mut ref_counts,
    )
    .unwrap();

    // Same unaligned-full shape, but the corruption is in the free
    // stack's pop tail — the index the copy leg's
    // `ref_counts[p_block] = 1` would have trusted unchecked.
    let src = cache.start_sequence(0).unwrap();
    for t in 1..=5u8 {
        cache
            .push_full_token(src, &[t, t], &[t + 16, t + 16])
            .unwrap();
    }

    let free_before = cache.free_physical_blocks();
    let active_before = cache.active_sequences();
    cache.corrupt_state_for_testing(13);

    assert_eq!(
        cache.fork_sequence_prefix(src, 1, 2),
        Err(KvCacheError::InvariantViolation)
    );
    // Nothing popped and nothing minted.
    assert_eq!(cache.free_physical_blocks(), free_before);
    assert_eq!(cache.active_sequences(), active_before);
    let fresh = cache.start_sequence(1).unwrap();
    assert_eq!(fresh.generation, 1, "target slot half-minted");
}

#[test]
fn never_minted_and_ended_fabrications_are_distinguished() {
    let config = multi_config(3, 4);
    let mut keys = [0u8; 16];
    let mut values = [0u8; 16];
    let mut table = [usize::MAX; 6];
    let mut states = [SequenceState::default(); 3];
    let mut stack = [0usize; 4];
    let mut ref_counts = [0u16; 4];

    let mut cache = MultiSeqKvCache::new_with_ref_counts(
        config,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut stack,
        &mut ref_counts,
    )
    .unwrap();

    // R-KVCACHE-R1-1: a gen-0 fabrication on a never-minted slot
    // refuses `InvalidSequence` at the sentinel — `Ok(false)` is no
    // longer reachable.
    let fab0 = SequenceId {
        slot: 1,
        generation: 0,
    };
    assert_eq!(
        cache.sequence_is_active(fab0),
        Err(KvCacheError::InvalidSequence)
    );
    assert_eq!(
        cache.sequence_len(fab0),
        Err(KvCacheError::InvalidSequence)
    );

    // Mint then end slot 0 (epoch 1 → 2): a fabrication carrying the
    // slot's CURRENT post-end epoch resolves on generation and
    // answers `SequenceInactive` — the ended/never-minted split.
    let real = cache.start_sequence(0).unwrap();
    cache.end_sequence(real).unwrap();
    let fab_end = SequenceId {
        slot: 0,
        generation: 2,
    };
    assert_eq!(
        cache.sequence_is_active(fab_end),
        Err(KvCacheError::SequenceInactive)
    );
    assert_eq!(
        cache.sequence_len(fab_end),
        Err(KvCacheError::SequenceInactive)
    );
    // The minted-then-ended real handle is simply stale.
    assert_eq!(
        cache.sequence_is_active(real),
        Err(KvCacheError::InvalidSequence)
    );
    cache.validate_invariants().unwrap();
}
