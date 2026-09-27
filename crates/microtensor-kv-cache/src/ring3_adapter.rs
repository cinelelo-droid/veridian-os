// No std needed here, handled by lib.rs

use crate::error::KvCacheError;
use crate::multi::{MultiSeqKvCache, MultiSeqKvConfig, SequenceId, SequenceState};
use crate::planner::MultiSeqMemoryPlan;
use crate::storage::KvElement;

/// Configuration object provided by the VeridianOS Ring 3 Runtime.
/// It wraps the raw configuration required to spin up the MultiSeqKvCache.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct VeridianKvRuntimeConfig {
    pub config: MultiSeqKvConfig,
}

/// A thin wrapper representing the Userland (Ring 3) KV Cache engine.
/// It abstracts away the raw cache implementation, offering a clean interface
/// that respects the "zero-reservation, host-provided-memory" contract.
/// F-KVCACHE-1-10 adds the missing read surface — a KV runtime that can
/// only write cannot serve an attention pass.
pub struct VeridianKvRuntime<'a, T> {
    inner: MultiSeqKvCache<'a, T>,
}

impl<'a, T: Copy + Default + KvElement> VeridianKvRuntime<'a, T> {
    /// Planners are invoked prior to Cache Initialization to allow the Host
    /// to statically reserve or pre-map exactly the bytes requested.
    pub fn plan_memory(
        config: VeridianKvRuntimeConfig,
    ) -> Result<MultiSeqMemoryPlan, KvCacheError> {
        MultiSeqMemoryPlan::for_element::<T>(config.config)
    }

    /// Initializes a new KV Runtime given the raw slices passed by the Host.
    /// No standard library or heap reservations occur here.
    pub fn new(
        config: VeridianKvRuntimeConfig,
        keys: &'a mut [T],
        values: &'a mut [T],
        sequence_block_table: &'a mut [usize],
        sequence_states: &'a mut [SequenceState],
        free_block_stack: &'a mut [usize],
    ) -> Result<Self, KvCacheError> {
        let inner = MultiSeqKvCache::new(
            config.config,
            keys,
            values,
            sequence_block_table,
            sequence_states,
            free_block_stack,
        )?;
        Ok(Self { inner })
    }

    /// Initializes a new KV Runtime capable of Prefix Sharing (forking).
    /// The Host must provide an additional `block_ref_counts` buffer.
    pub fn new_with_ref_counts(
        config: VeridianKvRuntimeConfig,
        keys: &'a mut [T],
        values: &'a mut [T],
        sequence_block_table: &'a mut [usize],
        sequence_states: &'a mut [SequenceState],
        free_block_stack: &'a mut [usize],
        block_ref_counts: &'a mut [u16],
    ) -> Result<Self, KvCacheError> {
        let inner = MultiSeqKvCache::new_with_ref_counts(
            config.config,
            keys,
            values,
            sequence_block_table,
            sequence_states,
            free_block_stack,
            block_ref_counts,
        )?;
        Ok(Self { inner })
    }

    /// Activates a sequence slot and returns its minted handle — the
    /// generation inside it is what makes a stale handle refuse instead
    /// of aliasing (F-KVCACHE-1-3).
    pub fn start_sequence(&mut self, slot: usize) -> Result<SequenceId, KvCacheError> {
        self.inner.start_sequence(slot)
    }

    /// Terminates a Sequence, releasing its physical blocks back to the pool.
    pub fn end_sequence(&mut self, seq_id: SequenceId) -> Result<(), KvCacheError> {
        self.inner.end_sequence(seq_id)
    }

    /// Appends a fully formed token to the specified Sequence; returns
    /// the physical slot written (F-KVCACHE-1-4 alignment).
    pub fn push_full_token(
        &mut self,
        seq_id: SequenceId,
        keys: &[T],
        values: &[T],
    ) -> Result<usize, KvCacheError> {
        self.inner.push_full_token(seq_id, keys, values)
    }

    /// Transactionally shares `source`'s block-aligned, nonzero prefix to
    /// the inactive `target_slot` and returns the target's minted
    /// handle (F-KVCACHE-1-7: `prefix_tokens == 0` refuses `EmptyPrefix`).
    pub fn fork_sequence_prefix(
        &mut self,
        source: SequenceId,
        target_slot: usize,
        prefix_tokens: usize,
    ) -> Result<SequenceId, KvCacheError> {
        self.inner
            .fork_sequence_prefix(source, target_slot, prefix_tokens)
    }

    /// O(N^2) validation step to ensure physical integrity.
    /// Recommended only during debug/smoke tests to avoid runtime overhead.
    pub fn validate_invariants(&self) -> Result<(), KvCacheError> {
        self.inner.validate_invariants()
    }

    // —— read surface (F-KVCACHE-1-10) ——

    /// Reads one (layer, kv_head) K-slice at a logical token index of
    /// the sequence's committed window.
    pub fn get_key(
        &self,
        seq_id: SequenceId,
        layer: usize,
        kv_head: usize,
        logical_token_index: usize,
    ) -> Result<&[T], KvCacheError> {
        self.inner
            .get_key(seq_id, layer, kv_head, logical_token_index)
    }

    /// Reads one (layer, kv_head) V-slice at a logical token index of
    /// the sequence's committed window.
    pub fn get_value(
        &self,
        seq_id: SequenceId,
        layer: usize,
        kv_head: usize,
        logical_token_index: usize,
    ) -> Result<&[T], KvCacheError> {
        self.inner
            .get_value(seq_id, layer, kv_head, logical_token_index)
    }

    /// The sequence's stored token count.
    pub fn sequence_len(&self, seq_id: SequenceId) -> Result<usize, KvCacheError> {
        self.inner.sequence_len(seq_id)
    }

    /// The sequence's eviction-safe absolute position — next completed
    /// token's index (F-KVCACHE-1-6).
    pub fn sequence_pos_head(&self, seq_id: SequenceId) -> Result<usize, KvCacheError> {
        self.inner.sequence_pos_head(seq_id)
    }

    /// Whether the handle resolves to an active sequence.
    pub fn sequence_is_active(&self, seq_id: SequenceId) -> Result<bool, KvCacheError> {
        self.inner.sequence_is_active(seq_id)
    }

    /// Number of currently active sequences.
    pub fn active_sequences(&self) -> usize {
        self.inner.active_sequences()
    }

    /// Refcount of a physical block (`RefCountsUnavailable` on a
    /// non-refcounted runtime, `BlockOutOfRange` past the arena —
    /// F-KVCACHE-1-8).
    pub fn block_ref_count(&self, physical_block: usize) -> Result<u16, KvCacheError> {
        self.inner.block_ref_count(physical_block)
    }

    /// Unallocated physical blocks remaining.
    pub fn free_physical_blocks(&self) -> usize {
        self.inner.free_physical_blocks()
    }
}
