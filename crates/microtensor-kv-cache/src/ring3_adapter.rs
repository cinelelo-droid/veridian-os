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

    /// Activates a new Sequence context.
    pub fn start_sequence(&mut self, seq_id: SequenceId) -> Result<(), KvCacheError> {
        self.inner.start_sequence(seq_id)
    }

    /// Terminates a Sequence, releasing its physical blocks back to the pool.
    pub fn end_sequence(&mut self, seq_id: SequenceId) -> Result<(), KvCacheError> {
        self.inner.end_sequence(seq_id)
    }

    /// Appends a fully formed token to the specified Sequence.
    pub fn push_full_token(
        &mut self,
        seq_id: SequenceId,
        keys: &[T],
        values: &[T],
    ) -> Result<usize, KvCacheError> {
        self.inner.push_full_token(seq_id, keys, values)
    }

    /// Transactionally shares a block-aligned prefix from `source` to an inactive `target`.
    pub fn fork_sequence_prefix(
        &mut self,
        source: SequenceId,
        target: SequenceId,
        prefix_tokens: usize,
    ) -> Result<(), KvCacheError> {
        self.inner
            .fork_sequence_prefix(source, target, prefix_tokens)
    }

    /// O(N^2) validation step to ensure physical integrity.
    /// Recommended only during debug/smoke tests to avoid runtime overhead.
    pub fn validate_invariants(&self) -> Result<(), KvCacheError> {
        self.inner.validate_invariants()
    }
}
