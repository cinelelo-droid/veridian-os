//! kvcache-r3-corr regression tests — the corrupt-state shapes the
//! kvcache-r2-rev-1 review pinned (REVIEW-KVCACHE-R2.md), exercised
//! through the crate's public API plus the in-crate corruption
//! harness (actions 14–18):
//!
//! * R-KVCACHE-R2-1 — a wrap-crafted `sequence_block_table` entry
//!   (`entry * block_size ≥ 2^64`) is bounded at the RAW value inside
//!   `logical_to_physical_token_slot` before the multiply is formed:
//!   both fork legs and the read verbs answer `InvariantViolation`
//!   typed — no debug panic, no release alias — and the refusal is
//!   dry (no refbump, no pop, no mint).
//! * R-KVCACHE-R2-2 — generation is `checked_add` at all three mint/
//!   retire sites: a slot at the u64::MAX horizon refuses
//!   `InvariantViolation` instead of wrapping to the never-minted
//!   sentinel; the fork-target mint is priced in the validation pass,
//!   so a horizon refusal commits nothing (shared refs, free pool,
//!   target slot all untouched). The gen-0 sentinel and the
//!   `InvalidSequence`/`SequenceInactive` split are preserved.
//! * R-KVCACHE-R2-3 — the share leg's refcount bound is
//!   compositional: the probe counts the whole-leg increment per
//!   block, so duplicate table entries at `u16::MAX - 1` refuse
//!   `RefCountOverflow` dry instead of wrapping the cell mid-leg.

use crate::error::KvCacheError;
use crate::layout::KvShape;
use crate::multi::{
    MultiSeqKvCache, MultiSeqKvConfig, SequenceEvictionPolicy, SequenceId, SequenceState,
};

/// Same shape as the sibling regression suites: capacity 4,
/// block size 2.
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

fn ref_counts_snapshot<const N: usize>(cache: &MultiSeqKvCache<u8>, total: usize) -> [u16; N] {
    let mut out = [0u16; N];
    for (i, cell) in out.iter_mut().enumerate().take(total) {
        *cell = cache.block_ref_count(i).unwrap();
    }
    out
}

// ── R-KVCACHE-R2-1: raw entry bound inside the translation ───────

/// A table entry whose `entry * block_size` product overflows usize
/// (e.g. 2^63 at bs=2) folds back into range when multiplied — the
/// pre-fix bound validated the folded product and missed it. Now the
/// raw entry is bounded inside l2p: the share probe refuses
/// `InvariantViolation` typed (in BOTH debug and release — the check
/// precedes the multiply), and nothing mutates.
#[test]
fn wrap_crafted_entry_refuses_typed_on_share_leg() {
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

    // Partial source (len 2) — the whole-block share path.
    let src = cache.start_sequence(0).unwrap();
    cache.push_full_token(src, &[1, 1], &[17, 17]).unwrap();
    cache.push_full_token(src, &[2, 2], &[18, 18]).unwrap();

    let free_before = cache.free_physical_blocks();
    let refs_before = ref_counts_snapshot::<4>(&cache, 4);
    let active_before = cache.active_sequences();

    // Craft the wrap entry into the source's first table slot.
    cache.corrupt_state_for_testing(14);

    // Typed refusal, never a wrapped-product pass or a panic.
    assert_eq!(
        cache.fork_sequence_prefix(src, 1, 2),
        Err(KvCacheError::InvariantViolation)
    );
    // Dry: no refbump, no pop, no mint.
    assert_eq!(cache.free_physical_blocks(), free_before);
    assert_eq!(ref_counts_snapshot::<4>(&cache, 4), refs_before);
    assert_eq!(cache.active_sequences(), active_before);

    // The read verbs bound the same raw entry — no silent alias to a
    // folded slot.
    assert_eq!(
        cache.get_key(src, 0, 0, 0),
        Err(KvCacheError::InvariantViolation)
    );
    assert_eq!(
        cache.get_value(src, 0, 0, 1),
        Err(KvCacheError::InvariantViolation)
    );
}

/// Same wrap-craft under the copy leg: an unaligned full source runs
/// the whole-range token probe — the crafted entry refuses typed
/// before a single block pops.
#[test]
fn wrap_crafted_entry_refuses_typed_on_copy_leg() {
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

    // Five pushes over capacity 4 → full, head 1 (unaligned): the
    // fork takes the copy leg.
    let src = cache.start_sequence(0).unwrap();
    for token in [1u8, 2, 3, 4, 5] {
        cache
            .push_full_token(src, &[token, token], &[9, 9])
            .unwrap();
    }

    let free_before = cache.free_physical_blocks();
    let active_before = cache.active_sequences();

    cache.corrupt_state_for_testing(14);

    assert_eq!(
        cache.fork_sequence_prefix(src, 1, 2),
        Err(KvCacheError::InvariantViolation)
    );
    // Transactional: no block popped, nothing minted.
    assert_eq!(cache.free_physical_blocks(), free_before);
    assert_eq!(cache.active_sequences(), active_before);
}

// ── R-KVCACHE-R2-2: epoch mints never wrap to the sentinel ───────

/// A slot whose generation sits at u64::MAX refuses `start_sequence`
/// typed — the epoch never lands on the never-minted sentinel. The
/// slot stays inactive-and-refusing (distinguishable from a live
/// wedge), and no handle is ever handed out at generation 0.
#[test]
fn generation_horizon_start_and_fork_refuse_typed() {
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

    // Park every inactive slot's generation at the horizon.
    cache.corrupt_state_for_testing(15);
    assert_eq!(
        cache.start_sequence(0),
        Err(KvCacheError::InvariantViolation),
        "the horizon mint refuses instead of wrapping to sentinel 0"
    );
    // The slot never went active — a fabrication carrying the MAX
    // epoch resolves on generation and answers SequenceInactive.
    let horizon_fab = SequenceId {
        slot: 0,
        generation: u64::MAX,
    };
    assert_eq!(
        cache.sequence_is_active(horizon_fab),
        Err(KvCacheError::SequenceInactive)
    );
    assert_eq!(cache.active_sequences(), 0);

    // Fork-target variant, fresh arena: source healthy on slot 0,
    // target slot 1 at the horizon — the mint is priced BEFORE the
    // mutation pass, so the refusal is dry: shared refs, pool, and
    // target all unmoved.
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
    cache.push_full_token(src, &[5, 5], &[5, 5]).unwrap();
    cache.push_full_token(src, &[6, 6], &[6, 6]).unwrap();
    // u64::MAX onto every inactive slot — slots 1 and 2 here.
    cache.corrupt_state_for_testing(15);

    let free_before = cache.free_physical_blocks();
    let refs_before = ref_counts_snapshot::<4>(&cache, 4);
    assert_eq!(
        cache.fork_sequence_prefix(src, 1, 2),
        Err(KvCacheError::InvariantViolation),
        "fork-target mint at the horizon refuses before mutating"
    );
    assert_eq!(cache.free_physical_blocks(), free_before);
    assert_eq!(ref_counts_snapshot::<4>(&cache, 4), refs_before);
    assert_eq!(cache.active_sequences(), 1);
    let target_fab = SequenceId {
        slot: 1,
        generation: u64::MAX,
    };
    assert_eq!(
        cache.sequence_is_active(target_fab),
        Err(KvCacheError::SequenceInactive)
    );
}

/// `end_sequence` prices the retiring bump before `clear_sequence`
/// moves anything: at the horizon the refusal is dry — the sequence
/// stays live, blocks owned, generation unbumped.
#[test]
fn generation_horizon_end_refuses_before_clear() {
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
    cache.push_full_token(src, &[1, 1], &[1, 1]).unwrap();

    // Drive the LIVE slot to the horizon (action 18 writes active
    // slot 0's generation). The minted epoch-1 handle goes stale; a
    // fabrication carrying MAX resolves.
    cache.corrupt_state_for_testing(18);
    let horizon = SequenceId {
        slot: 0,
        generation: u64::MAX,
    };
    let free_before = cache.free_physical_blocks();
    let refs_before = ref_counts_snapshot::<4>(&cache, 4);
    assert_eq!(
        cache.end_sequence(horizon),
        Err(KvCacheError::InvariantViolation)
    );
    // Nothing cleared: the block is still owned and refcounted, the
    // sequence still resolves live at the MAX epoch.
    assert_eq!(cache.free_physical_blocks(), free_before);
    assert_eq!(ref_counts_snapshot::<4>(&cache, 4), refs_before);
    assert_eq!(cache.sequence_is_active(horizon), Ok(true));
    // And the gen-1 handle it displaced is stale as ever.
    assert_eq!(
        cache.sequence_is_active(src),
        Err(KvCacheError::InvalidSequence)
    );
}

// ── R-KVCACHE-R2-3: compositional share-leg bound ────────────────

/// Duplicate table entries naming one shared block at `u16::MAX - 1`
/// pass a per-entry `== MAX` check but overflow the cell on the
/// second bump — the compositional bound counts the whole-leg
/// increment and refuses `RefCountOverflow` dry, in both profiles.
#[test]
fn share_leg_duplicate_entries_at_max_refuse_dry() {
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

    // Full aligned source — share leg.
    let src = cache.start_sequence(0).unwrap();
    for token in [1u8, 2, 3, 4] {
        cache
            .push_full_token(src, &[token, token], &[0, 0])
            .unwrap();
    }
    // table[0] duplicated into table[1] — the share set bumps that
    // one cell twice — and the cell starts at u16::MAX - 1.
    cache.corrupt_state_for_testing(16);
    cache.corrupt_state_for_testing(17);

    let free_before = cache.free_physical_blocks();
    let refs_before = ref_counts_snapshot::<4>(&cache, 4);
    let active_before = cache.active_sequences();
    assert_eq!(
        cache.fork_sequence_prefix(src, 1, 4),
        Err(KvCacheError::RefCountOverflow),
        "duplicate share set at MAX-1 must refuse compositionally"
    );
    // Dry: no bump ran, nothing minted.
    assert_eq!(cache.free_physical_blocks(), free_before);
    assert_eq!(ref_counts_snapshot::<4>(&cache, 4), refs_before);
    assert_eq!(cache.active_sequences(), active_before);
}

/// The same duplicate set with headroom shares correctly — the bound
/// is exact, not paranoid: the block's refcount lands at 3 (source +
/// two target entries) and both target slots read the source bytes.
#[test]
fn share_leg_duplicate_entries_with_headroom_share_correctly() {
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
    for token in [1u8, 2, 3, 4] {
        cache
            .push_full_token(src, &[token, token], &[0, 0])
            .unwrap();
    }
    cache.corrupt_state_for_testing(16);

    let tgt = cache.fork_sequence_prefix(src, 1, 4).unwrap();
    // The duplicated block now carries source + two target entries.
    assert_eq!(cache.block_ref_count(3), Ok(3));
    assert_eq!(cache.get_key(tgt, 0, 0, 0).unwrap(), &[1, 1][..]);
    assert_eq!(cache.get_key(tgt, 0, 0, 1).unwrap(), &[2, 2][..]);
}
