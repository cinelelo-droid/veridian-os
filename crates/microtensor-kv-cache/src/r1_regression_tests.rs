//! kvcache-r1-corr regression tests — the two functional shapes the
//! kvcache-rev-1 review pinned as live defects, exercised through the
//! crate's public API:
//!
//! * R-KVCACHE-REV-1-2 — `fork_sequence_prefix` on a wrapped source
//!   whose head isn't block-aligned must give the target the source's
//!   LOGICAL prefix tokens in order, not a physically rotated window.
//! * R-KVCACHE-REV-1-1 — the `pos_head` `checked_add` precedes every
//!   write in all three flavours: a refused push at the usize::MAX
//!   horizon leaves the cache untouched (no written victim cell, no
//!   wedged in-flight cursor).

use crate::error::KvCacheError;
use crate::layout::KvShape;
use crate::multi::{
    MultiSeqKvCache, MultiSeqKvConfig, SequenceEvictionPolicy, SequenceState,
};
use crate::paged::{BlockEvictionPolicy, BlockKvCache};
use crate::ring::RingKvCache;

/// The review's failing shape: capacity 4, block size 2.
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

#[test]
fn wrapped_unaligned_source_fork_serves_logical_prefix() {
    // cap=4 / bs=2 / head=1 — the review's concrete run verbatim.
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

    let src = cache.start_sequence(0).unwrap();
    // Pushes 1..=5 on a cap-4 ring wrap: window = {2,3,4,5}, head = 1.
    for t in 1..=5u8 {
        cache
            .push_full_token(src, &[t, t], &[t + 16, t + 16])
            .unwrap();
    }

    // The logical prefix of the window is {2,3}. Pre-fix this shared
    // the physical block holding the window's start — the target's
    // logical 0 answered 5 (the newest token) and logical 1 answered 2.
    let dst = cache.fork_sequence_prefix(src, 1, 2).unwrap();
    assert_eq!(cache.get_key(dst, 0, 0, 0).unwrap(), [2, 2].as_slice());
    assert_eq!(cache.get_key(dst, 0, 0, 1).unwrap(), [3, 3].as_slice());
    assert_eq!(cache.get_value(dst, 0, 0, 1).unwrap(), [19, 19].as_slice());
    assert_eq!(cache.sequence_len(dst).unwrap(), 2);
    assert_eq!(cache.sequence_pos_head(dst).unwrap(), 2);
    cache.validate_invariants().unwrap();

    // The source's own window is untouched — reads stay in order.
    assert_eq!(cache.get_key(src, 0, 0, 0).unwrap(), [2, 2].as_slice());
    assert_eq!(cache.get_key(src, 0, 0, 3).unwrap(), [5, 5].as_slice());

    // The copied fork is independently owned: a target push lands on
    // its own blocks and never disturbs the source's prefix.
    cache.push_full_token(dst, &[9, 9], &[25, 25]).unwrap();
    assert_eq!(cache.get_key(dst, 0, 0, 2).unwrap(), [9, 9].as_slice());
    assert_eq!(cache.get_key(src, 0, 0, 0).unwrap(), [2, 2].as_slice());
    cache.validate_invariants().unwrap();

    // A dry pool refuses the copy fork typed before anything moves.
    assert_eq!(
        cache.fork_sequence_prefix(src, 2, 4),
        Err(KvCacheError::OutOfPhysicalBlocks)
    );
    assert_eq!(cache.active_sequences(), 2);
    cache.validate_invariants().unwrap();
}

#[test]
fn aligned_wrapped_source_fork_still_shares() {
    // cap=4 / bs=2 / head=2 — block-aligned wrap stays on the
    // share path: no fresh blocks needed, the shared prefix reads the
    // logical window tokens in order.
    let config = multi_config(2, 4);
    let mut keys = [0u8; 16];
    let mut values = [0u8; 16];
    let mut table = [usize::MAX; 4];
    let mut states = [SequenceState::default(); 2];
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

    let src = cache.start_sequence(0).unwrap();
    // Pushes 1..=6: window = {3,4,5,6}, head = 2 (block-aligned).
    for t in 1..=6u8 {
        cache
            .push_full_token(src, &[t, t], &[t + 16, t + 16])
            .unwrap();
    }

    // The whole 4-token prefix shares both source blocks — the pool
    // only has the other 2 free, but a share needs none.
    let dst = cache.fork_sequence_prefix(src, 1, 4).unwrap();
    for (i, want) in [3u8, 4, 5, 6].iter().enumerate() {
        assert_eq!(
            cache.get_key(dst, 0, 0, i).unwrap(),
            [*want, *want].as_slice()
        );
    }
    // Both source blocks are now shared (refcount 2).
    assert_eq!(cache.active_sequences(), 2);
    cache.validate_invariants().unwrap();

    // The share is real: a source-side write into the shared window
    // unshares copy-on-write, so the target keeps its prefix.
    cache.push_full_token(src, &[40, 40], &[56, 56]).unwrap();
    assert_eq!(cache.get_key(dst, 0, 0, 0).unwrap(), [3, 3].as_slice());
    assert_eq!(cache.get_key(dst, 0, 0, 3).unwrap(), [6, 6].as_slice());
    cache.validate_invariants().unwrap();
}

#[test]
fn ring_refuses_at_horizon_before_any_write() {
    let shape = KvShape {
        layers: 1,
        kv_heads: 1,
        head_dim: 2,
        capacity_tokens: 2,
    };
    let mut keys = [0u8; 4];
    let mut values = [0u8; 4];
    let mut cache = RingKvCache::new(shape, &mut keys, &mut values).unwrap();

    cache.push_full_token(&[10, 11], &[12, 13]).unwrap();
    cache.push_full_token(&[20, 21], &[22, 23]).unwrap();
    cache.force_pos_head_for_testing(usize::MAX);

    // The write target is the slot still answering logical 0 — the
    // refusal must run before that cell is touched.
    assert_eq!(
        cache.push_full_token(&[90, 91], &[92, 93]),
        Err(KvCacheError::InvariantViolation)
    );
    assert_eq!(cache.get_key(0, 0, 0).unwrap(), [10, 11].as_slice());
    assert_eq!(cache.get_value(0, 0, 0).unwrap(), [12, 13].as_slice());
    assert_eq!(cache.pos_head(), usize::MAX);

    // The slice arm refuses before its first write too — no in-flight
    // cursor wedges, so the whole-token arm still reaches its own
    // horizon refusal rather than a PushOrderViolation.
    assert_eq!(
        cache.push_token(0, 0, &[94, 95], &[96, 97]),
        Err(KvCacheError::InvariantViolation)
    );
    assert_eq!(
        cache.push_full_token(&[90, 91], &[92, 93]),
        Err(KvCacheError::InvariantViolation)
    );
    assert_eq!(cache.get_key(0, 0, 0).unwrap(), [10, 11].as_slice());
    assert_eq!(cache.len_tokens(), 2);
    assert_eq!(cache.pos_head(), usize::MAX);
}

#[test]
fn paged_refuses_at_horizon_before_any_write() {
    let shape = KvShape {
        layers: 1,
        kv_heads: 1,
        head_dim: 2,
        capacity_tokens: 2,
    };
    let mut keys = [0u8; 4];
    let mut values = [0u8; 4];
    let mut table = [usize::MAX; 1];
    let mut cache = BlockKvCache::new_with_policy(
        shape,
        2,
        &mut keys,
        &mut values,
        &mut table,
        BlockEvictionPolicy::SlidingWindow,
    )
    .unwrap();

    // Three pushes on a cap-2 window: window = {20,30} at physical
    // slots {1,0}; the next push would overwrite physical slot 1,
    // still answering logical 0.
    cache.push_full_token(&[10, 11], &[12, 13]).unwrap();
    cache.push_full_token(&[20, 21], &[22, 23]).unwrap();
    cache.push_full_token(&[30, 31], &[32, 33]).unwrap();
    cache.force_pos_head_for_testing(usize::MAX);

    assert_eq!(
        cache.push_full_token(&[90, 91], &[92, 93]),
        Err(KvCacheError::InvariantViolation)
    );
    assert_eq!(cache.get_key(0, 0, 0).unwrap(), [20, 21].as_slice());
    assert_eq!(cache.get_value(0, 0, 0).unwrap(), [22, 23].as_slice());
    assert_eq!(cache.len_tokens(), 2);
    assert_eq!(cache.pos_head(), usize::MAX);
}

#[test]
fn multi_refuses_at_horizon_before_any_write() {
    let config = multi_config(2, 4);
    let mut keys = [0u8; 16];
    let mut values = [0u8; 16];
    let mut table = [usize::MAX; 4];
    let mut states = [SequenceState::default(); 2];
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

    let seq = cache.start_sequence(0).unwrap();
    // cap-4 ring, SlidingWindow: pushes 1..=5 wrap, head=1, and the
    // next push would land on the slot still answering logical 0.
    for t in 1..=5u8 {
        cache
            .push_full_token(seq, &[t, t], &[t + 16, t + 16])
            .unwrap();
    }
    cache.force_seq_pos_head_for_testing(0, usize::MAX);

    assert_eq!(
        cache.push_full_token(seq, &[90, 91], &[92, 93]),
        Err(KvCacheError::InvariantViolation)
    );
    assert_eq!(cache.get_key(seq, 0, 0, 0).unwrap(), [2, 2].as_slice());
    assert_eq!(cache.get_value(seq, 0, 0, 0).unwrap(), [18, 18].as_slice());
    assert_eq!(cache.sequence_pos_head(seq).unwrap(), usize::MAX);
    cache.validate_invariants().unwrap();
}
