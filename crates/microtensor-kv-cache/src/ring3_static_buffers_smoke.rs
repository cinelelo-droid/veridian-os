// No std needed here, handled by lib.rs

use crate::error::KvCacheError;
use crate::layout::KvShape;
use crate::multi::{MultiSeqKvConfig, SequenceEvictionPolicy, SequenceId, SequenceState};
use crate::storage::F16Bits;

#[path = "ring3_adapter.rs"]
pub mod ring3_adapter;

use ring3_adapter::{VeridianKvRuntime, VeridianKvRuntimeConfig};

/// Simulates the VeridianOS userland (Ring 3) reserving fixed global buffers
/// and supplying them to the KV Runtime. Proves we can spawn, fork, mutate and clean
/// the Cache Engine entirely within standard-less isolation.
pub fn run_ring3_smoke_test() -> Result<(), KvCacheError> {
    let config = VeridianKvRuntimeConfig {
        config: MultiSeqKvConfig {
            shape: KvShape {
                layers: 1,
                kv_heads: 1,
                head_dim: 4,
                capacity_tokens: 4,
            },
            block_size: 2,
            max_sequences: 2,
            max_blocks_per_sequence: 2,
            total_physical_blocks: 4,
            eviction_policy: SequenceEvictionPolicy::StopWhenFull,
        },
    };

    // The Host can optionally ask for exactly how many bytes it needs.
    let _plan = VeridianKvRuntime::<F16Bits>::plan_memory(config)?;

    // Static buffers simulating Host Memory Mapper
    let mut keys = [F16Bits::from_bits(0); 32];
    let mut values = [F16Bits::from_bits(0); 32];
    let mut table = [usize::MAX; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free_stack = [0; 4];
    let mut ref_counts = [0; 4];

    // Booting the Runtime Adapter
    let mut runtime = VeridianKvRuntime::new_with_ref_counts(
        config,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free_stack,
        &mut ref_counts,
    )?;

    // Start Main Sequence
    runtime.start_sequence(SequenceId(0))?;

    let mut t_keys = [F16Bits::from_bits(0); 4];
    let t_values = [F16Bits::from_bits(0); 4];

    // Push two tokens to fill exactly ONE block (block_size = 2)
    t_keys[0] = F16Bits::from_bits(111);
    runtime.push_full_token(SequenceId(0), &t_keys, &t_values)?;
    t_keys[0] = F16Bits::from_bits(222);
    runtime.push_full_token(SequenceId(0), &t_keys, &t_values)?;

    // Validate state so far
    runtime.validate_invariants()?;

    // Fork the completed first block into Sequence 1
    // prefix_tokens = 2
    runtime.fork_sequence_prefix(SequenceId(0), SequenceId(1), 2)?;

    // Validate shared blocks
    runtime.validate_invariants()?;

    // Now push independently to Sequence 1
    t_keys[0] = F16Bits::from_bits(333);
    runtime.push_full_token(SequenceId(1), &t_keys, &t_values)?;

    // The host must properly clean up state
    runtime.end_sequence(SequenceId(0))?;
    runtime.end_sequence(SequenceId(1))?;

    // Final clean state verification
    runtime.validate_invariants()?;

    Ok(())
}
