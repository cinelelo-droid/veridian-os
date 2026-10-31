// No std needed here, handled by lib.rs

use crate::error::KvCacheError;
use crate::layout::KvShape;
use crate::multi::{MultiSeqKvConfig, SequenceEvictionPolicy, SequenceState};
use crate::storage::F16Bits;

#[path = "ring3_adapter.rs"]
pub mod ring3_adapter;

use ring3_adapter::{VeridianKvRuntime, VeridianKvRuntimeConfig};

/// Simulates the VeridianOS userland (Ring 3) reserving fixed global buffers
/// and supplying them to the KV Runtime. Proves we can spawn, fork, mutate,
/// read back, and clean the Cache Engine entirely within standard-less
/// isolation — the readback pass (F-KVCACHE-1-10) fails typed rather than
/// trusting writes blindly.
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

    // Start Main Sequence — the runtime mints the handle (F-KVCACHE-1-3)
    let seq0 = runtime.start_sequence(0)?;

    let mut t_keys = [F16Bits::from_bits(0); 4];
    let t_values = [F16Bits::from_bits(0); 4];

    // Push two tokens to fill exactly ONE block (block_size = 2)
    t_keys[0] = F16Bits::from_bits(111);
    runtime.push_full_token(seq0, &t_keys, &t_values)?;
    t_keys[0] = F16Bits::from_bits(222);
    runtime.push_full_token(seq0, &t_keys, &t_values)?;

    // Read back what was written — a write-only smoke never proved it.
    if runtime.get_key(seq0, 0, 0, 0)?[0] != F16Bits::from_bits(111)
        || runtime.get_key(seq0, 0, 0, 1)?[0] != F16Bits::from_bits(222)
        || runtime.get_value(seq0, 0, 0, 1)?[0] != F16Bits::from_bits(0)
        || runtime.sequence_len(seq0)? != 2
        || runtime.sequence_pos_head(seq0)? != 2
        || !runtime.sequence_is_active(seq0)?
    {
        return Err(KvCacheError::InvariantViolation);
    }

    // Validate state so far
    runtime.validate_invariants()?;

    // Fork the completed first block into Sequence 1
    // prefix_tokens = 2
    let seq1 = runtime.fork_sequence_prefix(seq0, 1, 2)?;

    // The forked prefix reads back identically through the new handle.
    if runtime.get_key(seq1, 0, 0, 0)?[0] != F16Bits::from_bits(111)
        || runtime.get_key(seq1, 0, 0, 1)?[0] != F16Bits::from_bits(222)
        || runtime.sequence_len(seq1)? != 2
        || runtime.sequence_pos_head(seq1)? != 2
        || runtime.active_sequences() != 2
    {
        return Err(KvCacheError::InvariantViolation);
    }

    // Validate shared blocks
    runtime.validate_invariants()?;

    // Now push independently to Sequence 1
    t_keys[0] = F16Bits::from_bits(333);
    runtime.push_full_token(seq1, &t_keys, &t_values)?;

    // seq0 is untouched by seq1's push; seq1's own token reads back.
    if runtime.get_key(seq0, 0, 0, 1)?[0] != F16Bits::from_bits(222)
        || runtime.get_key(seq1, 0, 0, 2)?[0] != F16Bits::from_bits(333)
    {
        return Err(KvCacheError::InvariantViolation);
    }

    // The host must properly clean up state
    runtime.end_sequence(seq0)?;
    runtime.end_sequence(seq1)?;

    // Stale handles refuse — they can never alias a recycled slot.
    if runtime.sequence_is_active(seq0).is_ok() || runtime.sequence_len(seq1).is_ok() {
        return Err(KvCacheError::InvariantViolation);
    }

    // Final clean state verification
    runtime.validate_invariants()?;

    Ok(())
}
