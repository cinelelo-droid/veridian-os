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

    /// Keeps exactly the requested token prefix and returns the removed count.
    /// Keeping zero empties, but does not deactivate, the sequence.
    pub fn truncate_sequence(
        &mut self,
        seq_id: SequenceId,
        keep_tokens: usize,
    ) -> Result<usize, KvCacheError> {
        self.inner.truncate_sequence(seq_id, keep_tokens)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::KvShape;

    #[test]
    fn runtime_truncate_rolls_back_and_allows_append() {
        let config = VeridianKvRuntimeConfig {
            config: MultiSeqKvConfig {
                shape: KvShape {
                    layers: 1,
                    kv_heads: 1,
                    head_dim: 2,
                    capacity_tokens: 4,
                },
                block_size: 2,
                max_sequences: 2,
                max_blocks_per_sequence: 2,
                total_physical_blocks: 4,
                eviction_policy: crate::multi::SequenceEvictionPolicy::StopWhenFull,
            },
        };
        let mut keys = [0.0_f32; 16];
        let mut values = [0.0_f32; 16];
        let mut table = [usize::MAX; 4];
        let mut states = [SequenceState::default(); 2];
        let mut free_stack = [0; 4];
        let mut runtime = VeridianKvRuntime::<f32>::new(
            config,
            &mut keys,
            &mut values,
            &mut table,
            &mut states,
            &mut free_stack,
        )
        .unwrap();
        let sid = SequenceId(0);
        runtime.start_sequence(sid).unwrap();

        for token in 0..3 {
            let token_keys = [token as f32, token as f32 + 0.25];
            let token_values = [token as f32 + 0.5, token as f32 + 0.75];
            runtime
                .push_full_token(sid, &token_keys, &token_values)
                .unwrap();
        }

        assert_eq!(runtime.truncate_sequence(sid, 3), Ok(0));
        assert_eq!(runtime.truncate_sequence(sid, 1), Ok(2));
        assert_eq!(
            runtime.truncate_sequence(sid, 5),
            Err(KvCacheError::PrefixTooLong)
        );
        runtime.validate_invariants().unwrap();

        let appended_keys = [9.0_f32, 9.25];
        let appended_values = [9.5, 9.75];
        assert_eq!(
            runtime.push_full_token(sid, &appended_keys, &appended_values),
            Ok(1)
        );
        runtime.validate_invariants().unwrap();

        assert_eq!(runtime.truncate_sequence(sid, 0), Ok(2));
        runtime.validate_invariants().unwrap();
        assert_eq!(
            runtime.push_full_token(sid, &appended_keys, &appended_values),
            Ok(0)
        );
        runtime.validate_invariants().unwrap();
    }
}
