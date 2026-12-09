// First real test suite for microtensor-kv-cache (previously zero tests).
// Pins ACTUAL behaviour read from every public fn body in this crate:
// construction bounds, insert/lookup/evict invariants, hostile inputs.
// Regression tests for genuine panics found while pinning are named
// `*_no_panic` / `*_no_overflow` and marked REGRESSION.

extern crate std;

use std::vec::Vec;

use crate::error::KvCacheError;
use crate::layout::{KvLayout, KvShape, LlmAttentionShape};
use crate::multi::{
    MultiSeqKvCache, MultiSeqKvConfig, SequenceEvictionPolicy, SequenceId, SequenceState,
};
use crate::paged::{BlockEvictionPolicy, BlockKvCache};
use crate::planner::{block_table_bytes, KvMemoryPlan, KvStorageType, MultiSeqMemoryPlan};
use crate::ring::RingKvCache;
use crate::ring3_adapter::{VeridianKvRuntime, VeridianKvRuntimeConfig};
use crate::ring3_static_buffers_smoke;
use crate::storage::{Bf16Bits, F16Bits, I8Kv, KvElement, U8Kv};
use crate::veridianos_ring3_kv_entry;

fn shape(layers: usize, kv_heads: usize, head_dim: usize, capacity_tokens: usize) -> KvShape {
    KvShape {
        layers,
        kv_heads,
        head_dim,
        capacity_tokens,
    }
}

/// 1 layer, 1 kv head, dim 4, capacity 4 tokens: per_token_len = 4.
fn small_shape() -> KvShape {
    shape(1, 1, 4, 4)
}

fn multi_config(policy: SequenceEvictionPolicy) -> MultiSeqKvConfig {
    MultiSeqKvConfig {
        shape: small_shape(),
        block_size: 2,
        max_sequences: 2,
        max_blocks_per_sequence: 2,
        total_physical_blocks: 4,
        eviction_policy: policy,
    }
}

fn multi_config_total(
    policy: SequenceEvictionPolicy,
    total_physical_blocks: usize,
) -> MultiSeqKvConfig {
    MultiSeqKvConfig {
        total_physical_blocks,
        ..multi_config(policy)
    }
}

#[allow(clippy::too_many_arguments)]
fn make_multi<'a>(
    config: MultiSeqKvConfig,
    keys: &'a mut [f32],
    values: &'a mut [f32],
    table: &'a mut [usize],
    states: &'a mut [SequenceState],
    free: &'a mut [usize],
) -> MultiSeqKvCache<'a, f32> {
    MultiSeqKvCache::new(config, keys, values, table, states, free).expect("multi new")
}

#[allow(clippy::too_many_arguments)]
fn make_multi_rc<'a>(
    config: MultiSeqKvConfig,
    keys: &'a mut [f32],
    values: &'a mut [f32],
    table: &'a mut [usize],
    states: &'a mut [SequenceState],
    free: &'a mut [usize],
    ref_counts: &'a mut [u16],
) -> MultiSeqKvCache<'a, f32> {
    MultiSeqKvCache::new_with_ref_counts(config, keys, values, table, states, free, ref_counts)
        .expect("multi new_with_ref_counts")
}

/// Token for small_shape(): marker in lane 0, rest zero.
fn tok(marker: f32) -> [f32; 4] {
    [marker, 0.0, 0.0, 0.0]
}

fn blocks_with_ref_count(cache: &MultiSeqKvCache<f32>, want: u16) -> Vec<usize> {
    let mut out = Vec::new();
    for b in 0..cache.total_physical_blocks() {
        if cache.block_ref_count(b).unwrap() == want {
            out.push(b);
        }
    }
    out
}

// ===========================================================================
// layout.rs
// ===========================================================================

#[test]
fn layout_new_valid_and_required_len() {
    let s = shape(2, 3, 4, 5);
    let layout = KvLayout::new(s).unwrap();
    assert_eq!(layout.shape, s);
    assert_eq!(KvLayout::required_len(s).unwrap(), 120);
    assert_eq!(KvLayout::required_len(shape(1, 1, 1, 1)).unwrap(), 1);
}

#[test]
fn layout_required_len_zero_any_field_is_invalid_shape() {
    let cases = [
        shape(0, 1, 1, 1),
        shape(1, 0, 1, 1),
        shape(1, 1, 0, 1),
        shape(1, 1, 1, 0),
    ];
    for s in cases {
        assert_eq!(KvLayout::required_len(s), Err(KvCacheError::InvalidShape));
        assert_eq!(KvLayout::new(s).err().unwrap(), KvCacheError::InvalidShape);
    }
}

#[test]
fn layout_required_len_overflow_at_each_stage() {
    // layers * kv_heads overflows
    assert_eq!(
        KvLayout::required_len(shape(usize::MAX, 2, 1, 1)),
        Err(KvCacheError::OffsetOverflow)
    );
    // boundary: 1*1*MAX*1 fits exactly (no overflow)
    assert_eq!(
        KvLayout::required_len(shape(1, 1, 1, usize::MAX)).unwrap(),
        usize::MAX
    );
    // (layers*kv_heads) * capacity overflows: 2 * (MAX/2+1)
    assert_eq!(
        KvLayout::required_len(shape(1, 2, 1, usize::MAX / 2 + 1)),
        Err(KvCacheError::OffsetOverflow)
    );
    assert_eq!(
        KvLayout::required_len(shape(2, 1, 1, usize::MAX)),
        Err(KvCacheError::OffsetOverflow)
    );
    // * head_dim overflows (capacity product itself fits)
    assert_eq!(
        KvLayout::required_len(shape(1, 1, 2, usize::MAX / 2 + 1)),
        Err(KvCacheError::OffsetOverflow)
    );
}

#[test]
fn layout_offset_exact_values() {
    // strides: token=4, head=5*4=20, layer=3*20=60, total=120
    let layout = KvLayout::new(shape(2, 3, 4, 5)).unwrap();
    assert_eq!(layout.offset(0, 0, 0, 0).unwrap(), 0);
    assert_eq!(layout.offset(0, 0, 0, 3).unwrap(), 3);
    assert_eq!(layout.offset(0, 1, 0, 0).unwrap(), 20);
    assert_eq!(layout.offset(1, 0, 0, 0).unwrap(), 60);
    assert_eq!(layout.offset(1, 2, 3, 2).unwrap(), 114);
    assert_eq!(layout.offset(1, 2, 4, 3).unwrap(), 119);
}

#[test]
fn layout_offset_out_of_range_each_and_first_error_wins() {
    let layout = KvLayout::new(shape(2, 3, 4, 5)).unwrap();
    assert_eq!(
        layout.offset(2, 0, 0, 0),
        Err(KvCacheError::LayerOutOfRange)
    );
    assert_eq!(layout.offset(0, 3, 0, 0), Err(KvCacheError::HeadOutOfRange));
    assert_eq!(
        layout.offset(0, 0, 5, 0),
        Err(KvCacheError::TokenOutOfRange)
    );
    assert_eq!(
        layout.offset(0, 0, 0, 4),
        Err(KvCacheError::DimensionMismatch)
    );
    // precedence: layer, then head, then token, then dim
    assert_eq!(
        layout.offset(9, 9, 9, 9),
        Err(KvCacheError::LayerOutOfRange)
    );
    assert_eq!(layout.offset(0, 9, 9, 9), Err(KvCacheError::HeadOutOfRange));
    assert_eq!(
        layout.offset(0, 0, 9, 9),
        Err(KvCacheError::TokenOutOfRange)
    );
    assert_eq!(
        layout.offset(usize::MAX, 0, 0, 0),
        Err(KvCacheError::LayerOutOfRange)
    );
}

#[test]
fn layout_vector_range_exact_and_errors() {
    let layout = KvLayout::new(shape(2, 3, 4, 5)).unwrap();
    assert_eq!(layout.vector_range(0, 0, 0).unwrap(), 0..4);
    assert_eq!(layout.vector_range(1, 2, 3).unwrap(), 112..116);
    assert_eq!(
        layout.vector_range(2, 0, 0),
        Err(KvCacheError::LayerOutOfRange)
    );
    assert_eq!(
        layout.vector_range(0, 0, 5),
        Err(KvCacheError::TokenOutOfRange)
    );
}

#[test]
fn layout_forged_huge_shape_offset_no_panic() {
    // REGRESSION: KvLayout.shape is pub, so a caller can bypass KvLayout::new.
    // offset/vector_range must refuse with OffsetOverflow, never panic/wrap.
    let forged = KvLayout {
        shape: shape(usize::MAX, usize::MAX, usize::MAX, usize::MAX),
    };
    assert_eq!(forged.offset(0, 0, 0, 0), Err(KvCacheError::OffsetOverflow));
    assert_eq!(forged.offset(1, 1, 1, 1), Err(KvCacheError::OffsetOverflow));
    assert_eq!(
        forged.vector_range(0, 0, 0),
        Err(KvCacheError::OffsetOverflow)
    );
    // second forged shape: strides fit but layer*stride overflows
    let forged2 = KvLayout {
        shape: shape(usize::MAX, 1, 1, usize::MAX),
    };
    assert_eq!(
        forged2.offset(usize::MAX - 1, 0, 0, 0),
        Err(KvCacheError::OffsetOverflow)
    );
    // in-range corner of the same forged2 shape still computes exactly
    assert_eq!(forged2.offset(0, 0, 0, 0).unwrap(), 0);
}

#[test]
fn attention_shape_valid_gqa_mha_and_mqa() {
    let gqa = LlmAttentionShape {
        layers: 2,
        query_heads: 8,
        kv_heads: 2,
        head_dim: 16,
        capacity_tokens: 128,
    };
    assert_eq!(gqa.kv_shape().unwrap(), shape(2, 2, 16, 128));
    let mha = LlmAttentionShape {
        query_heads: 4,
        kv_heads: 4,
        ..gqa
    };
    assert_eq!(mha.kv_shape().unwrap().kv_heads, 4);
    let mqa = LlmAttentionShape {
        query_heads: 8,
        kv_heads: 1,
        ..gqa
    };
    assert_eq!(mqa.kv_shape().unwrap().kv_heads, 1);
}

#[test]
fn attention_shape_invalid_zero_and_grouping() {
    let base = LlmAttentionShape {
        layers: 1,
        query_heads: 8,
        kv_heads: 2,
        head_dim: 4,
        capacity_tokens: 16,
    };
    let zeros = [
        LlmAttentionShape { layers: 0, ..base },
        LlmAttentionShape {
            query_heads: 0,
            ..base
        },
        LlmAttentionShape {
            kv_heads: 0,
            ..base
        },
        LlmAttentionShape {
            head_dim: 0,
            ..base
        },
        LlmAttentionShape {
            capacity_tokens: 0,
            ..base
        },
    ];
    for a in zeros {
        assert_eq!(a.kv_shape(), Err(KvCacheError::InvalidAttentionShape));
    }
    // kv_heads > query_heads
    assert_eq!(
        LlmAttentionShape {
            query_heads: 2,
            kv_heads: 8,
            ..base
        }
        .kv_shape(),
        Err(KvCacheError::InvalidAttentionShape)
    );
    // query_heads not a multiple of kv_heads (6 % 4 != 0)
    assert_eq!(
        LlmAttentionShape {
            query_heads: 6,
            kv_heads: 4,
            ..base
        }
        .kv_shape(),
        Err(KvCacheError::InvalidAttentionShape)
    );
}

// ===========================================================================
// storage.rs + KvStorageType
// ===========================================================================

#[test]
fn storage_element_wrappers_roundtrip_and_default() {
    assert_eq!(F16Bits::default().to_bits(), 0);
    assert_eq!(F16Bits::from_bits(0x3c00).to_bits(), 0x3c00);
    assert_eq!(F16Bits(0x7e00).0, 0x7e00);
    assert_eq!(Bf16Bits::default().to_bits(), 0);
    assert_eq!(Bf16Bits::from_bits(0xbf80).to_bits(), 0xbf80);
    assert_eq!(I8Kv::default().get(), 0);
    assert_eq!(I8Kv::new(-5).get(), -5);
    assert_eq!(I8Kv::new(i8::MIN).get(), i8::MIN);
    assert_eq!(U8Kv::default().get(), 0);
    assert_eq!(U8Kv::new(255).get(), 255);
}

#[test]
fn storage_kv_element_consts_match_storage_type_bytes() {
    assert_eq!(f32::STORAGE_TYPE, KvStorageType::F32);
    assert_eq!(<f32 as KvElement>::BYTES_PER_ELEMENT, 4);
    assert_eq!(F16Bits::STORAGE_TYPE, KvStorageType::F16);
    assert_eq!(<F16Bits as KvElement>::BYTES_PER_ELEMENT, 2);
    assert_eq!(Bf16Bits::STORAGE_TYPE, KvStorageType::Bf16);
    assert_eq!(<Bf16Bits as KvElement>::BYTES_PER_ELEMENT, 2);
    assert_eq!(I8Kv::STORAGE_TYPE, KvStorageType::I8);
    assert_eq!(<I8Kv as KvElement>::BYTES_PER_ELEMENT, 1);
    assert_eq!(U8Kv::STORAGE_TYPE, KvStorageType::U8);
    assert_eq!(<U8Kv as KvElement>::BYTES_PER_ELEMENT, 1);
    for t in [
        KvStorageType::F32,
        KvStorageType::F16,
        KvStorageType::Bf16,
        KvStorageType::I8,
        KvStorageType::U8,
    ] {
        assert_eq!(t.bytes_per_element(), t.bytes_per_element());
    }
    assert_eq!(KvStorageType::F32.bytes_per_element(), 4);
    assert_eq!(KvStorageType::F16.bytes_per_element(), 2);
    assert_eq!(KvStorageType::Bf16.bytes_per_element(), 2);
    assert_eq!(KvStorageType::I8.bytes_per_element(), 1);
    assert_eq!(KvStorageType::U8.bytes_per_element(), 1);
}

// ===========================================================================
// planner.rs: KvMemoryPlan
// ===========================================================================

#[test]
fn plan_new_exact_fields() {
    // per_token=2*2*4=16, key=16*3=48, total=96 elements
    let p = KvMemoryPlan::new(shape(2, 2, 4, 3), KvStorageType::F32).unwrap();
    assert_eq!(p.shape, shape(2, 2, 4, 3));
    assert_eq!(p.storage_type, KvStorageType::F32);
    assert_eq!(p.elements_per_token, 16);
    assert_eq!(p.key_elements_total, 48);
    assert_eq!(p.value_elements_total, 48);
    assert_eq!(p.total_elements, 96);
    assert_eq!(p.key_bytes, 192);
    assert_eq!(p.value_bytes, 192);
    assert_eq!(p.total_bytes, 384);
    let u8p = KvMemoryPlan::new(shape(2, 2, 4, 3), KvStorageType::U8).unwrap();
    assert_eq!(u8p.total_bytes, 96);
    assert_eq!(u8p.total_elements, 96);
}

#[test]
fn plan_new_zero_any_field_is_invalid_shape() {
    for s in [
        shape(0, 1, 1, 1),
        shape(1, 0, 1, 1),
        shape(1, 1, 0, 1),
        shape(1, 1, 1, 0),
    ] {
        assert_eq!(
            KvMemoryPlan::new(s, KvStorageType::F32),
            Err(KvCacheError::InvalidShape)
        );
    }
}

#[test]
fn plan_new_overflow_at_each_stage() {
    // elements_per_token: layers*kv_heads overflows
    assert_eq!(
        KvMemoryPlan::new(shape(usize::MAX, 2, 1, 1), KvStorageType::U8),
        Err(KvCacheError::MemoryPlanOverflow)
    );
    // key_elements_total: elements_per_token * capacity overflows
    assert_eq!(
        KvMemoryPlan::new(shape(1, 1, 2, usize::MAX), KvStorageType::U8),
        Err(KvCacheError::MemoryPlanOverflow)
    );
    // total_elements: key+value addition overflows (2*MAX/2-ish)
    assert_eq!(
        KvMemoryPlan::new(shape(1, 1, 1, usize::MAX / 2 + 1), KvStorageType::U8),
        Err(KvCacheError::MemoryPlanOverflow)
    );
    // key_bytes: elements fit but *4 bytes overflows
    assert_eq!(
        KvMemoryPlan::new(shape(1, 1, 1, usize::MAX / 2), KvStorageType::F32),
        Err(KvCacheError::MemoryPlanOverflow)
    );
}

#[test]
fn plan_for_element_matches_new() {
    let s = shape(2, 1, 8, 4);
    assert_eq!(
        KvMemoryPlan::for_element::<f32>(s).unwrap(),
        KvMemoryPlan::new(s, KvStorageType::F32).unwrap()
    );
    assert_eq!(
        KvMemoryPlan::for_element::<F16Bits>(s).unwrap().total_bytes,
        2 * KvMemoryPlan::for_element::<I8Kv>(s).unwrap().total_bytes
    );
    assert_eq!(
        KvMemoryPlan::for_element::<U8Kv>(s).unwrap().storage_type,
        KvStorageType::U8
    );
}

#[test]
fn plan_total_kib_mib_ceil_and_fits_boundary() {
    // U8, per_token=3, cap=1: total_bytes=6 -> kib ceil 1, mib 1
    let p = KvMemoryPlan::new(shape(1, 1, 3, 1), KvStorageType::U8).unwrap();
    assert_eq!(p.total_bytes, 6);
    assert_eq!(p.total_kib(), 1);
    assert_eq!(p.total_mib_ceil(), 1);
    assert!(p.fits_in_bytes(6));
    assert!(!p.fits_in_bytes(5));
    assert!(!p.fits_in_bytes(0));
    // exactly 1024 bytes -> 1 KiB; 1026 bytes -> 2 KiB
    let exact = KvMemoryPlan::new(shape(1, 1, 1, 512), KvStorageType::U8).unwrap();
    assert_eq!(exact.total_bytes, 1024);
    assert_eq!(exact.total_kib(), 1);
    let over = KvMemoryPlan::new(shape(1, 1, 1, 513), KvStorageType::U8).unwrap();
    assert_eq!(over.total_bytes, 1026);
    assert_eq!(over.total_kib(), 2);
    // exactly 1 MiB -> 1; 1 MiB + 2 bytes -> 2
    let mib = KvMemoryPlan::new(shape(1, 1, 1, 524_288), KvStorageType::U8).unwrap();
    assert_eq!(mib.total_bytes, 1024 * 1024);
    assert_eq!(mib.total_mib_ceil(), 1);
    assert_eq!(mib.total_kib(), 1024);
    let mib_over = KvMemoryPlan::new(shape(1, 1, 1, 524_289), KvStorageType::U8).unwrap();
    assert_eq!(mib_over.total_mib_ceil(), 2);
}

#[test]
fn plan_total_kib_mib_huge_no_overflow() {
    // REGRESSION: total_bytes+1023 / +(1MiB-1) overflowed for valid huge plans.
    // U8 cap = MAX/2-5: total_elements = 2*cap fits, total_bytes == that.
    let p = KvMemoryPlan::new(shape(1, 1, 1, usize::MAX / 2 - 5), KvStorageType::U8).unwrap();
    assert!(p.total_bytes > usize::MAX - 1023);
    assert!(p.total_bytes > usize::MAX - (1024 * 1024 - 1));
    assert_eq!(p.total_kib(), usize::MAX / 1024);
    assert_eq!(p.total_mib_ceil(), usize::MAX / (1024 * 1024));
    assert!(p.fits_in_bytes(usize::MAX));
    assert!(!p.fits_in_bytes(p.total_bytes - 1));
}

#[test]
fn block_table_bytes_exact_zero_and_overflow() {
    let word = core::mem::size_of::<usize>();
    assert_eq!(block_table_bytes(0).unwrap(), 0);
    assert_eq!(block_table_bytes(1).unwrap(), word);
    assert_eq!(block_table_bytes(3).unwrap(), 3 * word);
    assert_eq!(
        block_table_bytes(usize::MAX),
        Err(KvCacheError::MemoryPlanOverflow)
    );
    assert_eq!(
        block_table_bytes(usize::MAX / word + 1),
        Err(KvCacheError::MemoryPlanOverflow)
    );
    assert_eq!(
        block_table_bytes(usize::MAX / word).unwrap(),
        (usize::MAX / word) * word
    );
}

// ===========================================================================
// planner.rs: MultiSeqMemoryPlan
// ===========================================================================

#[test]
fn multiseq_plan_exact_fields() {
    // smoke config: phys=8 tokens, per_token=4, key=32, kv total=64 elem
    let cfg = multi_config(SequenceEvictionPolicy::StopWhenFull);
    let p = MultiSeqMemoryPlan::new(cfg, KvStorageType::F16).unwrap();
    let word = core::mem::size_of::<usize>();
    assert_eq!(p.config, cfg);
    assert_eq!(p.storage_type, KvStorageType::F16);
    assert_eq!(p.physical_capacity_tokens, 8);
    assert_eq!(p.elements_per_token, 4);
    assert_eq!(p.key_elements_total, 32);
    assert_eq!(p.value_elements_total, 32);
    assert_eq!(p.total_kv_elements, 64);
    assert_eq!(p.key_bytes, 64);
    assert_eq!(p.value_bytes, 64);
    assert_eq!(p.total_kv_bytes, 128);
    assert_eq!(p.sequence_block_table_entries, 4);
    assert_eq!(p.sequence_block_table_bytes, 4 * word);
    assert_eq!(p.sequence_state_entries, 2);
    assert_eq!(
        p.sequence_state_bytes,
        2 * core::mem::size_of::<SequenceState>()
    );
    assert_eq!(p.free_block_stack_entries, 4);
    assert_eq!(p.free_block_stack_bytes, 4 * word);
    assert_eq!(p.block_ref_count_entries, 0);
    assert_eq!(p.block_ref_count_bytes, 0);
    assert_eq!(
        p.total_metadata_bytes,
        p.sequence_block_table_bytes + p.sequence_state_bytes + p.free_block_stack_bytes
    );
    assert_eq!(p.total_bytes, p.total_kv_bytes + p.total_metadata_bytes);
}

#[test]
fn multiseq_plan_with_ref_counts_adds_u16_table() {
    let cfg = multi_config(SequenceEvictionPolicy::SlidingWindow);
    let base = MultiSeqMemoryPlan::for_element::<f32>(cfg).unwrap();
    let with_rc = base.with_ref_counts().unwrap();
    let rc_bytes = 4 * core::mem::size_of::<u16>();
    assert_eq!(with_rc.block_ref_count_entries, 4);
    assert_eq!(with_rc.block_ref_count_bytes, rc_bytes);
    assert_eq!(
        with_rc.total_metadata_bytes,
        base.total_metadata_bytes + rc_bytes
    );
    assert_eq!(with_rc.total_bytes, base.total_bytes + rc_bytes);
    // builder consumes a copy; base fields were not mutated through it
    assert_eq!(base.block_ref_count_entries, 0);
    assert_eq!(base.total_bytes + rc_bytes, with_rc.total_bytes);
}

#[test]
fn multiseq_plan_invalid_config_propagates() {
    let bad_block = MultiSeqKvConfig {
        block_size: 0,
        ..multi_config(SequenceEvictionPolicy::StopWhenFull)
    };
    assert_eq!(
        MultiSeqMemoryPlan::new(bad_block, KvStorageType::F32),
        Err(KvCacheError::InvalidMultiSeqConfig)
    );
    let bad_shape = MultiSeqKvConfig {
        shape: shape(0, 1, 4, 4),
        ..multi_config(SequenceEvictionPolicy::StopWhenFull)
    };
    assert_eq!(
        MultiSeqMemoryPlan::new(bad_shape, KvStorageType::F32),
        Err(KvCacheError::InvalidShape)
    );
}

#[test]
fn multiseq_plan_overflow_stages() {
    // physical_capacity_tokens: total_blocks * block_size overflows
    let huge_total = multi_config_total(SequenceEvictionPolicy::StopWhenFull, usize::MAX / 2 + 1);
    assert_eq!(
        MultiSeqMemoryPlan::new(huge_total, KvStorageType::U8),
        Err(KvCacheError::MultiSeqMemoryPlanOverflow)
    );
    // elements_per_token: layers * kv_heads overflows
    let huge_layers = MultiSeqKvConfig {
        shape: shape(usize::MAX, 2, 4, 4),
        ..multi_config(SequenceEvictionPolicy::StopWhenFull)
    };
    assert_eq!(
        MultiSeqMemoryPlan::new(huge_layers, KvStorageType::U8),
        Err(KvCacheError::MultiSeqMemoryPlanOverflow)
    );
    // key_bytes: kv elements fit, *4 overflows.
    // phys = total(2^62)*block(1)... use block_size=1 via custom config:
    // shape cap=2, block=1, max_blocks=2, total = MAX/2 (fits *1), per_token=1
    // total_kv_elements = 2*(MAX/2) fits-ish, key_bytes=(MAX/2)*4 overflows.
    let byte_overflow = MultiSeqKvConfig {
        shape: shape(1, 1, 1, 2),
        block_size: 1,
        max_sequences: 1,
        max_blocks_per_sequence: 2,
        total_physical_blocks: usize::MAX / 2,
        eviction_policy: SequenceEvictionPolicy::StopWhenFull,
    };
    assert_eq!(
        MultiSeqMemoryPlan::new(byte_overflow, KvStorageType::F32),
        Err(KvCacheError::MultiSeqMemoryPlanOverflow)
    );
}

#[test]
fn multiseq_plan_for_element_kib_mib_fits() {
    let cfg = multi_config(SequenceEvictionPolicy::StopWhenFull);
    let f32p = MultiSeqMemoryPlan::for_element::<f32>(cfg).unwrap();
    let f16p = MultiSeqMemoryPlan::for_element::<F16Bits>(cfg).unwrap();
    assert_eq!(f32p.storage_type, KvStorageType::F32);
    assert_eq!(f16p.total_kv_bytes, f32p.total_kv_bytes / 2);
    // metadata identical for both element types
    assert_eq!(f16p.total_metadata_bytes, f32p.total_metadata_bytes);
    assert_eq!(f32p.total_kib(), (f32p.total_bytes + 1023) / 1024);
    assert_eq!(f32p.total_mib_ceil(), 1);
    assert!(f32p.fits_in_bytes(f32p.total_bytes));
    assert!(!f32p.fits_in_bytes(f32p.total_bytes - 1));
}

#[test]
fn multiseq_plan_total_kib_mib_huge_no_overflow() {
    // REGRESSION: same overflow-add as KvMemoryPlan, via a valid config.
    // block_size == capacity (max_blocks=1), total_blocks=1, per_token=1, U8.
    let block = usize::MAX / 2 - 300;
    let cfg = MultiSeqKvConfig {
        shape: shape(1, 1, 1, block),
        block_size: block,
        max_sequences: 1,
        max_blocks_per_sequence: 1,
        total_physical_blocks: 1,
        eviction_policy: SequenceEvictionPolicy::StopWhenFull,
    };
    let p = MultiSeqMemoryPlan::new(cfg, KvStorageType::U8).unwrap();
    assert!(p.total_bytes > usize::MAX - 1023, "total={}", p.total_bytes);
    assert_eq!(p.total_kib(), usize::MAX / 1024);
    assert_eq!(p.total_mib_ceil(), usize::MAX / (1024 * 1024));
    assert!(p.fits_in_bytes(usize::MAX));
    assert!(!p.fits_in_bytes(p.total_bytes - 1));
}

// ===========================================================================
// ring.rs: RingKvCache
// ===========================================================================

#[test]
fn ring_new_exact_and_oversized_buffers_accessors() {
    let s = shape(2, 2, 2, 3); // req = 24, per_token = 8
    let mut keys = [0f32; 24];
    let mut values = [0f32; 24];
    let c = RingKvCache::new(s, &mut keys, &mut values).unwrap();
    assert_eq!(c.capacity_tokens(), 3);
    assert_eq!(c.per_token_len(), 8);
    assert_eq!(c.shape(), s);
    assert_eq!(c.len_tokens(), 0);
    assert!(c.is_empty());
    assert!(!c.is_full());

    let mut keys = [0f32; 25];
    let mut values = [0f32; 100];
    assert!(RingKvCache::new(s, &mut keys, &mut values).is_ok());
}

#[test]
fn ring_new_buffer_too_small_keys_or_values() {
    let s = shape(2, 2, 2, 3); // req 24
    let mut short = [0f32; 23];
    let mut exact = [0f32; 24];
    assert_eq!(
        RingKvCache::new(s, &mut short, &mut exact).err().unwrap(),
        KvCacheError::BufferTooSmall
    );
    let mut exact2 = [0f32; 24];
    let mut short2 = [0f32; 23];
    assert_eq!(
        RingKvCache::new(s, &mut exact2, &mut short2).err().unwrap(),
        KvCacheError::BufferTooSmall
    );
    let mut empty: [f32; 0] = [];
    let mut exact3 = [0f32; 24];
    assert_eq!(
        RingKvCache::new(s, &mut empty, &mut exact3).err().unwrap(),
        KvCacheError::BufferTooSmall
    );
}

#[test]
fn ring_new_invalid_and_overflow_shape() {
    let mut buf = [0f32; 4];
    let mut buf2 = [0f32; 4];
    assert_eq!(
        RingKvCache::new(shape(0, 1, 1, 1), &mut buf, &mut buf2)
            .err()
            .unwrap(),
        KvCacheError::InvalidShape
    );
    assert_eq!(
        RingKvCache::new(shape(usize::MAX, 2, 1, 1), &mut buf, &mut buf2)
            .err()
            .unwrap(),
        KvCacheError::OffsetOverflow
    );
}

#[test]
fn ring_push_token_errors_do_not_advance() {
    let mut keys = [0f32; 24];
    let mut values = [0f32; 24];
    let mut c = RingKvCache::new(shape(2, 2, 2, 3), &mut keys, &mut values).unwrap();
    let good = [1.0f32, 2.0];
    assert_eq!(
        c.push_token(2, 0, &good, &good).err().unwrap(),
        KvCacheError::LayerOutOfRange
    );
    assert_eq!(
        c.push_token(0, 2, &good, &good).err().unwrap(),
        KvCacheError::HeadOutOfRange
    );
    assert_eq!(
        c.push_token(0, 0, &[1.0], &good).err().unwrap(),
        KvCacheError::DimensionMismatch
    );
    assert_eq!(
        c.push_token(0, 0, &[1.0, 2.0, 3.0], &good).err().unwrap(),
        KvCacheError::DimensionMismatch
    );
    assert_eq!(
        c.push_token(0, 0, &good, &[1.0]).err().unwrap(),
        KvCacheError::DimensionMismatch
    );
    assert_eq!(c.len_tokens(), 0);
    assert!(c.is_empty());
    assert_eq!(
        c.get_key(0, 0, 0).err().unwrap(),
        KvCacheError::TokenOutOfRange
    );
}

#[test]
fn ring_push_token_partial_does_not_advance_until_last_head() {
    let mut keys = [0f32; 24];
    let mut values = [0f32; 24];
    let mut c = RingKvCache::new(shape(2, 2, 2, 3), &mut keys, &mut values).unwrap();
    // token 0: three of four (layer,head) cells; len must stay 0
    assert_eq!(
        c.push_token(0, 0, &[10.0, 11.0], &[110.0, 111.0]).unwrap(),
        0
    );
    assert_eq!(c.len_tokens(), 0);
    assert_eq!(
        c.push_token(0, 1, &[12.0, 13.0], &[112.0, 113.0]).unwrap(),
        0
    );
    assert_eq!(
        c.push_token(1, 0, &[14.0, 15.0], &[114.0, 115.0]).unwrap(),
        0
    );
    assert_eq!(c.len_tokens(), 0);
    // last cell completes the token: len -> 1, slot returned is still 0
    assert_eq!(
        c.push_token(1, 1, &[16.0, 17.0], &[116.0, 117.0]).unwrap(),
        0
    );
    assert_eq!(c.len_tokens(), 1);
    assert_eq!(c.get_key(0, 0, 0).unwrap(), &[10.0, 11.0][..]);
    assert_eq!(c.get_value(0, 1, 0).unwrap(), &[112.0, 113.0][..]);
    assert_eq!(c.get_key(1, 0, 0).unwrap(), &[14.0, 15.0][..]);
    assert_eq!(c.get_key(1, 1, 0).unwrap(), &[16.0, 17.0][..]);
    // token 1 partial push also reports slot 1 without completing len
    assert_eq!(
        c.push_token(0, 0, &[20.0, 21.0], &[120.0, 121.0]).unwrap(),
        1
    );
    assert_eq!(c.len_tokens(), 1);
}

#[test]
fn ring_push_full_token_partition_and_mismatch() {
    let mut keys = [0f32; 24];
    let mut values = [0f32; 24];
    let mut c = RingKvCache::new(shape(2, 2, 2, 3), &mut keys, &mut values).unwrap();
    let k = [0.0f32, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
    let v = [100.0f32, 101.0, 102.0, 103.0, 104.0, 105.0, 106.0, 107.0];
    assert_eq!(c.push_full_token(&k, &v).unwrap(), 0);
    assert_eq!(c.len_tokens(), 1);
    // input order is (layer,head) row-major, dim contiguous
    assert_eq!(c.get_key(0, 0, 0).unwrap(), &[0.0, 1.0][..]);
    assert_eq!(c.get_key(0, 1, 0).unwrap(), &[2.0, 3.0][..]);
    assert_eq!(c.get_key(1, 0, 0).unwrap(), &[4.0, 5.0][..]);
    assert_eq!(c.get_value(1, 1, 0).unwrap(), &[106.0, 107.0][..]);
    assert_eq!(
        c.push_full_token(&k[..7], &v).err().unwrap(),
        KvCacheError::TokenShapeMismatch
    );
    assert_eq!(
        c.push_full_token(&k, &v[..7]).err().unwrap(),
        KvCacheError::TokenShapeMismatch
    );
    let long = [0.0f32; 9];
    assert_eq!(
        c.push_full_token(&long, &v).err().unwrap(),
        KvCacheError::TokenShapeMismatch
    );
    assert_eq!(c.len_tokens(), 1);
}

#[test]
fn ring_wraparound_evicts_oldest_logical_order() {
    // 1x1 dim2 cap3, per_token=2, req=6
    let mut keys = [0f32; 6];
    let mut values = [0f32; 6];
    let mut c = RingKvCache::new(shape(1, 1, 2, 3), &mut keys, &mut values).unwrap();
    assert_eq!(
        c.push_full_token(&[10.0, 10.0], &[110.0, 110.0]).unwrap(),
        0
    );
    assert_eq!(
        c.push_full_token(&[20.0, 20.0], &[120.0, 120.0]).unwrap(),
        1
    );
    assert_eq!(
        c.push_full_token(&[30.0, 30.0], &[130.0, 130.0]).unwrap(),
        2
    );
    assert!(c.is_full());
    assert_eq!(c.get_key(0, 0, 0).unwrap(), &[10.0, 10.0][..]);
    // 4th token wraps into slot 0, evicting token 10 logically
    assert_eq!(
        c.push_full_token(&[40.0, 40.0], &[140.0, 140.0]).unwrap(),
        0
    );
    assert_eq!(c.len_tokens(), 3);
    assert_eq!(c.get_key(0, 0, 0).unwrap(), &[20.0, 20.0][..]);
    assert_eq!(c.get_key(0, 0, 1).unwrap(), &[30.0, 30.0][..]);
    assert_eq!(c.get_value(0, 0, 2).unwrap(), &[140.0, 140.0][..]);
    assert_eq!(
        c.push_full_token(&[50.0, 50.0], &[150.0, 150.0]).unwrap(),
        1
    );
    assert_eq!(c.get_key(0, 0, 0).unwrap(), &[30.0, 30.0][..]);
    assert_eq!(c.get_key(0, 0, 2).unwrap(), &[50.0, 50.0][..]);
}

#[test]
fn ring_get_errors_and_precedence() {
    let mut keys = [0f32; 6];
    let mut values = [0f32; 6];
    let mut c = RingKvCache::new(shape(1, 1, 2, 3), &mut keys, &mut values).unwrap();
    assert_eq!(
        c.get_key(0, 0, 0).err().unwrap(),
        KvCacheError::TokenOutOfRange
    );
    assert_eq!(c.push_full_token(&[1.0, 2.0], &[3.0, 4.0]).unwrap(), 0);
    assert_eq!(
        c.get_value(0, 0, 1).err().unwrap(),
        KvCacheError::TokenOutOfRange
    );
    // logical index is validated before layer/head (pin order)
    assert_eq!(
        c.get_key(99, 99, 99).err().unwrap(),
        KvCacheError::TokenOutOfRange
    );
    assert_eq!(
        c.get_key(1, 0, 0).err().unwrap(),
        KvCacheError::LayerOutOfRange
    );
    assert_eq!(
        c.get_key(0, 1, 0).err().unwrap(),
        KvCacheError::HeadOutOfRange
    );
    assert_eq!(
        c.get_value(usize::MAX, 0, 0).err().unwrap(),
        KvCacheError::LayerOutOfRange
    );
}

#[test]
fn ring_clear_resets_len_head_and_slot_reuse() {
    let mut keys = [0f32; 6];
    let mut values = [0f32; 6];
    let mut c = RingKvCache::new(shape(1, 1, 2, 3), &mut keys, &mut values).unwrap();
    assert_eq!(
        c.push_full_token(&[10.0, 10.0], &[110.0, 110.0]).unwrap(),
        0
    );
    assert_eq!(
        c.push_full_token(&[20.0, 20.0], &[120.0, 120.0]).unwrap(),
        1
    );
    c.clear();
    assert_eq!(c.len_tokens(), 0);
    assert!(c.is_empty());
    assert!(!c.is_full());
    assert_eq!(
        c.get_key(0, 0, 0).err().unwrap(),
        KvCacheError::TokenOutOfRange
    );
    // head reset: next push reuses slot 0 and is logical token 0
    assert_eq!(
        c.push_full_token(&[99.0, 99.0], &[199.0, 199.0]).unwrap(),
        0
    );
    assert_eq!(c.get_key(0, 0, 0).unwrap(), &[99.0, 99.0][..]);
}

#[test]
fn ring_capacity_one_token_edge() {
    let mut keys = [0f32; 2];
    let mut values = [0f32; 2];
    let mut c = RingKvCache::new(shape(1, 1, 2, 1), &mut keys, &mut values).unwrap();
    assert_eq!(c.push_full_token(&[1.0, 1.0], &[2.0, 2.0]).unwrap(), 0);
    assert!(c.is_full());
    assert_eq!(c.push_full_token(&[3.0, 3.0], &[4.0, 4.0]).unwrap(), 0);
    assert_eq!(c.len_tokens(), 1);
    assert_eq!(c.get_key(0, 0, 0).unwrap(), &[3.0, 3.0][..]);
}

#[test]
fn ring_storage_type_and_bytes_per_element() {
    let mut k32 = [0f32; 4];
    let mut v32 = [0f32; 4];
    let c = RingKvCache::new(shape(1, 1, 1, 4), &mut k32, &mut v32).unwrap();
    assert_eq!(c.storage_type(), KvStorageType::F32);
    assert_eq!(c.bytes_per_element(), 4);
    drop(c);
    let mut k16 = [F16Bits::from_bits(0); 4];
    let mut v16 = [F16Bits::from_bits(0); 4];
    let c = RingKvCache::new(shape(1, 1, 1, 4), &mut k16, &mut v16).unwrap();
    assert_eq!(c.storage_type(), KvStorageType::F16);
    assert_eq!(c.bytes_per_element(), 2);
}

// ===========================================================================
// paged.rs: BlockKvCache
// ===========================================================================

#[test]
fn paged_new_defaults_and_accessors() {
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [usize::MAX; 2];
    let c = BlockKvCache::new(shape(2, 2, 2, 4), 2, &mut keys, &mut values, &mut table).unwrap();
    assert_eq!(c.eviction_policy(), BlockEvictionPolicy::StopWhenFull);
    assert_eq!(c.block_size(), 2);
    assert_eq!(c.block_count(), 2);
    assert_eq!(c.capacity_tokens(), 4);
    assert_eq!(c.per_token_len(), 8);
    assert_eq!(c.shape(), shape(2, 2, 2, 4));
    assert_eq!(c.len_tokens(), 0);
    assert!(c.is_empty());
    assert!(!c.is_full());
    assert_eq!(c.storage_type(), KvStorageType::F32);
    assert_eq!(c.bytes_per_element(), 4);
}

#[test]
fn paged_new_invalid_block_size_and_alignment() {
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 4];
    assert_eq!(
        BlockKvCache::new(shape(2, 2, 2, 4), 0, &mut keys, &mut values, &mut table)
            .err()
            .unwrap(),
        KvCacheError::InvalidShape
    );
    // capacity 5 % block 2 != 0
    let mut k5 = [0f32; 40];
    let mut v5 = [0f32; 40];
    assert_eq!(
        BlockKvCache::new(shape(2, 2, 2, 5), 2, &mut k5, &mut v5, &mut table)
            .err()
            .unwrap(),
        KvCacheError::InvalidShape
    );
    // block check runs before shape validation: block 0 + zero shape still InvalidShape
    assert_eq!(
        BlockKvCache::new(shape(0, 2, 2, 4), 0, &mut keys, &mut values, &mut table)
            .err()
            .unwrap(),
        KvCacheError::InvalidShape
    );
    // valid block, zero shape -> InvalidShape from layout
    assert_eq!(
        BlockKvCache::new(shape(0, 2, 2, 4), 2, &mut keys, &mut values, &mut table)
            .err()
            .unwrap(),
        KvCacheError::InvalidShape
    );
    // overflow shape with valid block -> OffsetOverflow
    assert_eq!(
        BlockKvCache::new(
            shape(usize::MAX, 2, 1, 4),
            2,
            &mut keys,
            &mut values,
            &mut table
        )
        .err()
        .unwrap(),
        KvCacheError::OffsetOverflow
    );
}

#[test]
fn paged_new_buffer_and_table_too_small() {
    let s = shape(2, 2, 2, 4); // req 32, block_count 2
    let mut short = [0f32; 31];
    let mut exact = [0f32; 32];
    let mut table = [0usize; 2];
    assert_eq!(
        BlockKvCache::new(s, 2, &mut short, &mut exact, &mut table)
            .err()
            .unwrap(),
        KvCacheError::BufferTooSmall
    );
    let mut exact2 = [0f32; 32];
    let mut short2 = [0f32; 31];
    assert_eq!(
        BlockKvCache::new(s, 2, &mut exact2, &mut short2, &mut table)
            .err()
            .unwrap(),
        KvCacheError::BufferTooSmall
    );
    let mut k3 = [0f32; 32];
    let mut v3 = [0f32; 32];
    let mut short_table = [0usize; 1];
    assert_eq!(
        BlockKvCache::new(s, 2, &mut k3, &mut v3, &mut short_table)
            .err()
            .unwrap(),
        KvCacheError::BlockTableTooSmall
    );
    // oversized table is accepted
    let mut k4 = [0f32; 32];
    let mut v4 = [0f32; 32];
    let mut big_table = [0usize; 9];
    assert!(BlockKvCache::new(s, 2, &mut k4, &mut v4, &mut big_table).is_ok());
}

#[test]
fn paged_push_full_partition_and_return_is_len_minus_one() {
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 2];
    let mut c =
        BlockKvCache::new(shape(2, 2, 2, 4), 2, &mut keys, &mut values, &mut table).unwrap();
    let k0 = [0.0f32, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
    let v0 = [100.0f32, 101.0, 102.0, 103.0, 104.0, 105.0, 106.0, 107.0];
    // paged push returns len-1 after insert (0, 1, ...), unlike ring slot
    assert_eq!(c.push_full_token(&k0, &v0).unwrap(), 0);
    let k1 = [10.0f32, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 17.0];
    assert_eq!(c.push_full_token(&k1, &v0).unwrap(), 1);
    assert_eq!(c.len_tokens(), 2);
    assert_eq!(c.get_key(0, 0, 0).unwrap(), &[0.0, 1.0][..]);
    assert_eq!(c.get_key(0, 1, 1).unwrap(), &[12.0, 13.0][..]);
    assert_eq!(c.get_key(1, 1, 1).unwrap(), &[16.0, 17.0][..]);
    assert_eq!(c.get_value(1, 0, 0).unwrap(), &[104.0, 105.0][..]);
}

#[test]
fn paged_stop_when_full_refuses_and_mismatch_checked_first() {
    // 1x1 dim1 cap2 block1: req2 reg=2 per_token1
    let mut keys = [0f32; 2];
    let mut values = [0f32; 2];
    let mut table = [0usize; 2];
    let mut c =
        BlockKvCache::new(shape(1, 1, 1, 2), 1, &mut keys, &mut values, &mut table).unwrap();
    assert_eq!(c.push_full_token(&[10.0], &[110.0]).unwrap(), 0);
    assert_eq!(c.push_full_token(&[20.0], &[120.0]).unwrap(), 1);
    assert!(c.is_full());
    // shape mismatch is checked before CacheFull (pin order)
    assert_eq!(
        c.push_full_token(&[1.0, 2.0], &[3.0]).err().unwrap(),
        KvCacheError::TokenShapeMismatch
    );
    assert_eq!(
        c.push_full_token(&[30.0], &[130.0]).err().unwrap(),
        KvCacheError::CacheFull
    );
    assert_eq!(c.len_tokens(), 2);
    assert_eq!(c.get_key(0, 0, 0).unwrap(), &[10.0][..]);
    assert_eq!(c.get_key(0, 0, 1).unwrap(), &[20.0][..]);
}

#[test]
fn paged_sliding_window_wraps_oldest() {
    let mut keys = [0f32; 4];
    let mut values = [0f32; 4];
    let mut table = [0usize; 2];
    let mut c = BlockKvCache::new_with_policy(
        shape(1, 1, 1, 4),
        2,
        &mut keys,
        &mut values,
        &mut table,
        BlockEvictionPolicy::SlidingWindow,
    )
    .unwrap();
    assert_eq!(c.eviction_policy(), BlockEvictionPolicy::SlidingWindow);
    assert_eq!(c.push_full_token(&[10.0], &[110.0]).unwrap(), 0);
    assert_eq!(c.push_full_token(&[20.0], &[120.0]).unwrap(), 1);
    assert_eq!(c.push_full_token(&[30.0], &[130.0]).unwrap(), 2);
    assert_eq!(c.push_full_token(&[40.0], &[140.0]).unwrap(), 3);
    // full + sliding: returns len-1 == 3 again (pin actual return)
    assert_eq!(c.push_full_token(&[50.0], &[150.0]).unwrap(), 3);
    assert_eq!(c.len_tokens(), 4);
    assert_eq!(c.get_key(0, 0, 0).unwrap(), &[20.0][..]);
    assert_eq!(c.get_key(0, 0, 3).unwrap(), &[50.0][..]);
    assert_eq!(c.push_full_token(&[60.0], &[160.0]).unwrap(), 3);
    assert_eq!(c.get_key(0, 0, 0).unwrap(), &[30.0][..]);
    assert_eq!(c.get_value(0, 0, 3).unwrap(), &[160.0][..]);
}

#[test]
fn paged_get_errors_and_clear() {
    let mut keys = [0f32; 4];
    let mut values = [0f32; 4];
    let mut table = [0usize; 2];
    let mut c =
        BlockKvCache::new(shape(1, 1, 1, 4), 2, &mut keys, &mut values, &mut table).unwrap();
    assert_eq!(
        c.get_key(0, 0, 0).err().unwrap(),
        KvCacheError::TokenOutOfRange
    );
    assert_eq!(c.push_full_token(&[7.0], &[8.0]).unwrap(), 0);
    // index validated before layer/head
    assert_eq!(
        c.get_key(9, 9, 5).err().unwrap(),
        KvCacheError::TokenOutOfRange
    );
    assert_eq!(
        c.get_key(1, 0, 0).err().unwrap(),
        KvCacheError::LayerOutOfRange
    );
    assert_eq!(
        c.get_value(0, 1, 0).err().unwrap(),
        KvCacheError::HeadOutOfRange
    );
    c.clear();
    assert_eq!(c.len_tokens(), 0);
    assert!(c.is_empty());
    assert_eq!(
        c.get_key(0, 0, 0).err().unwrap(),
        KvCacheError::TokenOutOfRange
    );
    assert_eq!(c.push_full_token(&[9.0], &[10.0]).unwrap(), 0);
    assert_eq!(c.get_key(0, 0, 0).unwrap(), &[9.0][..]);
}

// ===========================================================================
// multi.rs: config validation
// ===========================================================================

#[test]
fn multiconfig_validate_valid() {
    assert!(multi_config(SequenceEvictionPolicy::StopWhenFull)
        .validate()
        .is_ok());
    assert!(multi_config(SequenceEvictionPolicy::SlidingWindow)
        .validate()
        .is_ok());
}

#[test]
fn multiconfig_validate_zero_shape_field_is_invalid_shape_first() {
    let base = multi_config(SequenceEvictionPolicy::StopWhenFull);
    let cases = [
        MultiSeqKvConfig {
            shape: shape(0, 1, 4, 4),
            ..base
        },
        MultiSeqKvConfig {
            shape: shape(1, 0, 4, 4),
            ..base
        },
        MultiSeqKvConfig {
            shape: shape(1, 1, 0, 4),
            ..base
        },
        MultiSeqKvConfig {
            shape: shape(1, 1, 4, 0),
            ..base
        },
    ];
    for c in cases {
        assert_eq!(c.validate(), Err(KvCacheError::InvalidShape));
    }
    // shape check precedes block_size check (pin order): all-zero -> InvalidShape
    let all_zero = MultiSeqKvConfig {
        shape: shape(0, 0, 0, 0),
        block_size: 0,
        max_sequences: 0,
        max_blocks_per_sequence: 0,
        total_physical_blocks: 0,
        eviction_policy: SequenceEvictionPolicy::StopWhenFull,
    };
    assert_eq!(all_zero.validate(), Err(KvCacheError::InvalidShape));
}

#[test]
fn multiconfig_validate_invalid_multi_fields() {
    let base = multi_config(SequenceEvictionPolicy::StopWhenFull);
    let cases = [
        // block_size == 0 (also avoids modulo-by-zero)
        MultiSeqKvConfig {
            block_size: 0,
            ..base
        },
        // capacity 4 % block 3 != 0
        MultiSeqKvConfig {
            block_size: 3,
            ..base
        },
        MultiSeqKvConfig {
            max_sequences: 0,
            ..base
        },
        MultiSeqKvConfig {
            max_blocks_per_sequence: 0,
            ..base
        },
        // max_blocks (3) != capacity/block (2)
        MultiSeqKvConfig {
            max_blocks_per_sequence: 3,
            ..base
        },
        MultiSeqKvConfig {
            max_blocks_per_sequence: 1,
            ..base
        },
        MultiSeqKvConfig {
            total_physical_blocks: 0,
            ..base
        },
        // total (1) < max_blocks_per_sequence (2)
        MultiSeqKvConfig {
            total_physical_blocks: 1,
            ..base
        },
    ];
    for c in cases {
        assert_eq!(c.validate(), Err(KvCacheError::InvalidMultiSeqConfig));
    }
}

// ===========================================================================
// multi.rs: construction
// ===========================================================================

#[test]
fn multi_new_valid_accessors_and_initial_state() {
    let cfg = multi_config(SequenceEvictionPolicy::StopWhenFull);
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [123usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [999usize; 4];
    let c = make_multi(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
    );
    assert_eq!(c.config(), cfg);
    assert_eq!(c.max_sequences(), 2);
    assert_eq!(c.total_physical_blocks(), 4);
    assert_eq!(c.free_physical_blocks(), 4);
    assert_eq!(c.active_sequences(), 0);
    assert!(!c.ref_counts_enabled());
    assert_eq!(c.storage_type(), KvStorageType::F32);
    assert_eq!(c.bytes_per_element(), 4);
    assert_eq!(c.sequence_is_active(SequenceId(0)).unwrap(), false);
    assert_eq!(c.sequence_is_active(SequenceId(1)).unwrap(), false);
    assert_eq!(
        c.sequence_is_active(SequenceId(2)).err().unwrap(),
        KvCacheError::InvalidSequence
    );
    assert_eq!(
        c.sequence_is_active(SequenceId(usize::MAX)).err().unwrap(),
        KvCacheError::InvalidSequence
    );
    assert!(c.validate_invariants().is_ok());
}

#[test]
fn multi_new_invalid_config_propagates() {
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let bad = MultiSeqKvConfig {
        block_size: 0,
        ..multi_config(SequenceEvictionPolicy::StopWhenFull)
    };
    assert_eq!(
        MultiSeqKvCache::new(
            bad,
            &mut keys,
            &mut values,
            &mut table,
            &mut states,
            &mut free
        )
        .err()
        .unwrap(),
        KvCacheError::InvalidMultiSeqConfig
    );
    let bad_shape = MultiSeqKvConfig {
        shape: shape(1, 1, 4, 0),
        ..multi_config(SequenceEvictionPolicy::StopWhenFull)
    };
    assert_eq!(
        MultiSeqKvCache::new(
            bad_shape,
            &mut keys,
            &mut values,
            &mut table,
            &mut states,
            &mut free
        )
        .err()
        .unwrap(),
        KvCacheError::InvalidShape
    );
}

#[test]
fn multi_new_overflow_shape_no_panic() {
    // REGRESSION: per_token_len used unchecked `layers * kv_heads * head_dim`
    // before any checked layout step; this validate()-passing config panicked
    // in debug builds. Must refuse with MemoryPlanOverflow.
    let mut keys = [0f32; 4];
    let mut values = [0f32; 4];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let cfg = MultiSeqKvConfig {
        shape: shape(usize::MAX, 2, 4, 4),
        ..multi_config(SequenceEvictionPolicy::StopWhenFull)
    };
    assert!(cfg.validate().is_ok());
    assert_eq!(
        MultiSeqKvCache::new(
            cfg,
            &mut keys,
            &mut values,
            &mut table,
            &mut states,
            &mut free
        )
        .err()
        .unwrap(),
        KvCacheError::MemoryPlanOverflow
    );
    // second stage: layers*kv_heads fits, *head_dim overflows
    let cfg2 = MultiSeqKvConfig {
        shape: shape(usize::MAX / 2 + 1, 1, 2, 4),
        ..multi_config(SequenceEvictionPolicy::StopWhenFull)
    };
    assert_eq!(
        MultiSeqKvCache::new(
            cfg2,
            &mut keys,
            &mut values,
            &mut table,
            &mut states,
            &mut free
        )
        .err()
        .unwrap(),
        KvCacheError::MemoryPlanOverflow
    );
}

#[test]
fn multi_new_physical_capacity_overflow() {
    // validate() passes, then total_blocks * block_size overflows -> MemoryPlanOverflow
    let cfg = multi_config_total(SequenceEvictionPolicy::StopWhenFull, usize::MAX / 2 + 1);
    let mut keys = [0f32; 4];
    let mut values = [0f32; 4];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    assert_eq!(
        MultiSeqKvCache::new(
            cfg,
            &mut keys,
            &mut values,
            &mut table,
            &mut states,
            &mut free
        )
        .err()
        .unwrap(),
        KvCacheError::MemoryPlanOverflow
    );
}

#[test]
fn multi_new_buffer_too_small_each_buffer() {
    let cfg = multi_config(SequenceEvictionPolicy::StopWhenFull);
    // req_elements = phys_tokens(8) * per_token(4) = 32
    let mut short = [0f32; 31];
    let mut exact = [0f32; 32];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    assert_eq!(
        MultiSeqKvCache::new(
            cfg,
            &mut short,
            &mut exact,
            &mut table,
            &mut states,
            &mut free
        )
        .err()
        .unwrap(),
        KvCacheError::BufferTooSmall
    );
    let mut exact2 = [0f32; 32];
    let mut short2 = [0f32; 31];
    assert_eq!(
        MultiSeqKvCache::new(
            cfg,
            &mut exact2,
            &mut short2,
            &mut table,
            &mut states,
            &mut free
        )
        .err()
        .unwrap(),
        KvCacheError::BufferTooSmall
    );
    // sequence_block_table: needs max_seq*max_blocks = 4
    let mut k3 = [0f32; 32];
    let mut v3 = [0f32; 32];
    let mut short_table = [0usize; 3];
    assert_eq!(
        MultiSeqKvCache::new(
            cfg,
            &mut k3,
            &mut v3,
            &mut short_table,
            &mut states,
            &mut free
        )
        .err()
        .unwrap(),
        KvCacheError::BlockTableTooSmall
    );
    // sequence_states: needs 2
    let mut k4 = [0f32; 32];
    let mut v4 = [0f32; 32];
    let mut short_states = [SequenceState::default(); 1];
    assert_eq!(
        MultiSeqKvCache::new(
            cfg,
            &mut k4,
            &mut v4,
            &mut table,
            &mut short_states,
            &mut free
        )
        .err()
        .unwrap(),
        KvCacheError::BufferTooSmall
    );
    // free_block_stack: needs total_blocks = 4
    let mut k5 = [0f32; 32];
    let mut v5 = [0f32; 32];
    let mut short_free = [0usize; 3];
    assert_eq!(
        MultiSeqKvCache::new(
            cfg,
            &mut k5,
            &mut v5,
            &mut table,
            &mut states,
            &mut short_free
        )
        .err()
        .unwrap(),
        KvCacheError::BufferTooSmall
    );
}

#[test]
fn multi_new_with_ref_counts_buffer_bounds() {
    let cfg = multi_config(SequenceEvictionPolicy::StopWhenFull);
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let mut short_rc = [0u16; 3];
    assert_eq!(
        MultiSeqKvCache::new_with_ref_counts(
            cfg,
            &mut keys,
            &mut values,
            &mut table,
            &mut states,
            &mut free,
            &mut short_rc
        )
        .err()
        .unwrap(),
        KvCacheError::BufferTooSmall
    );
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let mut rc = [7u16; 4];
    let c = make_multi_rc(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
        &mut rc,
    );
    assert!(c.ref_counts_enabled());
    // constructor zeroes ref counts
    for b in 0..4 {
        assert_eq!(c.block_ref_count(b).unwrap(), 0);
    }
}

// ===========================================================================
// multi.rs: sequence lifecycle, push/get, eviction
// ===========================================================================

#[test]
fn multi_start_end_clear_lifecycle_and_errors() {
    let cfg = multi_config(SequenceEvictionPolicy::StopWhenFull);
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let mut c = make_multi(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
    );
    assert_eq!(
        c.end_sequence(SequenceId(0)).err().unwrap(),
        KvCacheError::SequenceInactive
    );
    assert_eq!(
        c.clear_sequence(SequenceId(0)).err().unwrap(),
        KvCacheError::SequenceInactive
    );
    assert_eq!(
        c.start_sequence(SequenceId(2)).err().unwrap(),
        KvCacheError::InvalidSequence
    );
    assert_eq!(
        c.start_sequence(SequenceId(usize::MAX)).err().unwrap(),
        KvCacheError::InvalidSequence
    );
    assert_eq!(
        c.end_sequence(SequenceId(99)).err().unwrap(),
        KvCacheError::InvalidSequence
    );
    assert_eq!(
        c.clear_sequence(SequenceId(usize::MAX)).err().unwrap(),
        KvCacheError::InvalidSequence
    );
    c.start_sequence(SequenceId(0)).unwrap();
    assert!(c.sequence_is_active(SequenceId(0)).unwrap());
    assert_eq!(c.active_sequences(), 1);
    assert_eq!(c.sequence_len(SequenceId(0)).unwrap(), 0);
    assert_eq!(
        c.start_sequence(SequenceId(0)).err().unwrap(),
        KvCacheError::SequenceAlreadyActive
    );
    c.start_sequence(SequenceId(1)).unwrap();
    assert_eq!(c.active_sequences(), 2);
    c.end_sequence(SequenceId(0)).unwrap();
    assert!(!c.sequence_is_active(SequenceId(0)).unwrap());
    assert_eq!(
        c.sequence_len(SequenceId(0)).err().unwrap(),
        KvCacheError::SequenceInactive
    );
    assert_eq!(
        c.sequence_len(SequenceId(7)).err().unwrap(),
        KvCacheError::InvalidSequence
    );
    // ended sequence can be restarted and is empty
    c.start_sequence(SequenceId(0)).unwrap();
    assert_eq!(c.sequence_len(SequenceId(0)).unwrap(), 0);
    assert!(c.validate_invariants().is_ok());
}

#[test]
fn multi_push_get_roundtrip_and_sequence_isolation() {
    let cfg = multi_config(SequenceEvictionPolicy::StopWhenFull);
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let mut c = make_multi(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
    );
    c.start_sequence(SequenceId(0)).unwrap();
    c.start_sequence(SequenceId(1)).unwrap();
    assert_eq!(
        c.push_full_token(SequenceId(0), &tok(10.0), &tok(110.0))
            .unwrap(),
        0
    );
    assert_eq!(
        c.push_full_token(SequenceId(0), &tok(20.0), &tok(120.0))
            .unwrap(),
        1
    );
    assert_eq!(
        c.push_full_token(SequenceId(1), &tok(99.0), &tok(199.0))
            .unwrap(),
        0
    );
    assert_eq!(c.sequence_len(SequenceId(0)).unwrap(), 2);
    assert_eq!(c.sequence_len(SequenceId(1)).unwrap(), 1);
    assert_eq!(
        c.get_key(SequenceId(0), 0, 0, 0).unwrap(),
        &[10.0, 0.0, 0.0, 0.0][..]
    );
    assert_eq!(
        c.get_value(SequenceId(0), 0, 0, 1).unwrap(),
        &[120.0, 0.0, 0.0, 0.0][..]
    );
    // seq1 writes must not clobber seq0 (distinct physical blocks)
    assert_eq!(
        c.get_key(SequenceId(1), 0, 0, 0).unwrap(),
        &[99.0, 0.0, 0.0, 0.0][..]
    );
    assert_eq!(
        c.get_key(SequenceId(0), 0, 0, 1).unwrap(),
        &[20.0, 0.0, 0.0, 0.0][..]
    );
    assert!(c.validate_invariants().is_ok());
}

#[test]
fn multi_push_errors_precedence_and_no_advance() {
    let cfg = multi_config(SequenceEvictionPolicy::StopWhenFull);
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let mut c = make_multi(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
    );
    // shape mismatch checked before sequence validity (pin order)
    assert_eq!(
        c.push_full_token(SequenceId(99), &[1.0], &tok(1.0))
            .err()
            .unwrap(),
        KvCacheError::TokenShapeMismatch
    );
    assert_eq!(
        c.push_full_token(SequenceId(99), &tok(1.0), &tok(1.0))
            .err()
            .unwrap(),
        KvCacheError::InvalidSequence
    );
    assert_eq!(
        c.push_full_token(SequenceId(usize::MAX), &tok(1.0), &tok(1.0))
            .err()
            .unwrap(),
        KvCacheError::InvalidSequence
    );
    // inactive sequence
    assert_eq!(
        c.push_full_token(SequenceId(0), &tok(1.0), &tok(1.0))
            .err()
            .unwrap(),
        KvCacheError::SequenceInactive
    );
    c.start_sequence(SequenceId(0)).unwrap();
    assert_eq!(
        c.push_full_token(SequenceId(0), &tok(1.0), &[1.0, 2.0])
            .err()
            .unwrap(),
        KvCacheError::TokenShapeMismatch
    );
    let long = [0.0f32; 5];
    assert_eq!(
        c.push_full_token(SequenceId(0), &long, &tok(1.0))
            .err()
            .unwrap(),
        KvCacheError::TokenShapeMismatch
    );
    assert_eq!(c.sequence_len(SequenceId(0)).unwrap(), 0);
    assert_eq!(c.free_physical_blocks(), 4);
    assert!(c.validate_invariants().is_ok());
}

#[test]
fn multi_get_errors_and_precedence() {
    let cfg = multi_config(SequenceEvictionPolicy::StopWhenFull);
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let mut c = make_multi(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
    );
    // inactive beats index/layer checks
    assert_eq!(
        c.get_key(SequenceId(0), 9, 9, 9).err().unwrap(),
        KvCacheError::SequenceInactive
    );
    assert_eq!(
        c.get_key(SequenceId(9), 0, 0, 0).err().unwrap(),
        KvCacheError::InvalidSequence
    );
    assert_eq!(
        c.get_value(SequenceId(usize::MAX), 0, 0, 0).err().unwrap(),
        KvCacheError::InvalidSequence
    );
    c.start_sequence(SequenceId(0)).unwrap();
    assert_eq!(
        c.push_full_token(SequenceId(0), &tok(5.0), &tok(6.0))
            .unwrap(),
        0
    );
    // active but index >= len: TokenOutOfRange before layer/head (pin order)
    assert_eq!(
        c.get_key(SequenceId(0), 9, 9, 1).err().unwrap(),
        KvCacheError::TokenOutOfRange
    );
    assert_eq!(
        c.get_key(SequenceId(0), 1, 0, 0).err().unwrap(),
        KvCacheError::LayerOutOfRange
    );
    assert_eq!(
        c.get_value(SequenceId(0), 0, 1, 0).err().unwrap(),
        KvCacheError::HeadOutOfRange
    );
}

#[test]
fn multi_stop_when_full_sequence_full() {
    let cfg = multi_config(SequenceEvictionPolicy::StopWhenFull);
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let mut c = make_multi(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
    );
    c.start_sequence(SequenceId(0)).unwrap();
    for i in 0..4 {
        let m = 10.0 * (i as f32 + 1.0);
        assert_eq!(
            c.push_full_token(SequenceId(0), &tok(m), &tok(m)).unwrap(),
            i
        );
    }
    assert_eq!(c.sequence_len(SequenceId(0)).unwrap(), 4);
    // two blocks allocated for 4 tokens (block_size 2)
    assert_eq!(c.free_physical_blocks(), 2);
    assert_eq!(
        c.push_full_token(SequenceId(0), &tok(50.0), &tok(50.0))
            .err()
            .unwrap(),
        KvCacheError::SequenceFull
    );
    assert_eq!(c.sequence_len(SequenceId(0)).unwrap(), 4);
    assert_eq!(
        c.get_key(SequenceId(0), 0, 0, 3).unwrap(),
        &[40.0, 0.0, 0.0, 0.0][..]
    );
    assert!(c.validate_invariants().is_ok());
}

#[test]
fn multi_sliding_window_wraparound() {
    let cfg = multi_config(SequenceEvictionPolicy::SlidingWindow);
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let mut c = make_multi(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
    );
    c.start_sequence(SequenceId(0)).unwrap();
    for (expect, m) in [(0, 10.0), (1, 20.0), (2, 30.0), (3, 40.0), (3, 50.0)] {
        assert_eq!(
            c.push_full_token(SequenceId(0), &tok(m), &tok(m + 100.0))
                .unwrap(),
            expect
        );
    }
    assert_eq!(c.sequence_len(SequenceId(0)).unwrap(), 4);
    assert_eq!(
        c.get_key(SequenceId(0), 0, 0, 0).unwrap(),
        &[20.0, 0.0, 0.0, 0.0][..]
    );
    assert_eq!(
        c.get_value(SequenceId(0), 0, 0, 3).unwrap(),
        &[150.0, 0.0, 0.0, 0.0][..]
    );
    assert!(c.validate_invariants().is_ok());
}

#[test]
fn multi_out_of_physical_blocks_and_recovery() {
    // total=2 blocks only: seq0 can consume both (4 tokens); seq1 starves.
    let cfg = multi_config_total(SequenceEvictionPolicy::StopWhenFull, 2);
    let mut keys = [0f32; 16];
    let mut values = [0f32; 16];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 2];
    let mut c = make_multi(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
    );
    c.start_sequence(SequenceId(0)).unwrap();
    c.start_sequence(SequenceId(1)).unwrap();
    for m in [10.0, 20.0, 30.0, 40.0] {
        c.push_full_token(SequenceId(0), &tok(m), &tok(m)).unwrap();
    }
    assert_eq!(c.free_physical_blocks(), 0);
    assert_eq!(
        c.push_full_token(SequenceId(1), &tok(99.0), &tok(99.0))
            .err()
            .unwrap(),
        KvCacheError::OutOfPhysicalBlocks
    );
    // failed allocation leaves seq1 empty and invariants intact
    assert_eq!(c.sequence_len(SequenceId(1)).unwrap(), 0);
    assert!(c.validate_invariants().is_ok());
    // freeing seq0 makes room again
    c.end_sequence(SequenceId(0)).unwrap();
    assert_eq!(c.free_physical_blocks(), 2);
    assert_eq!(
        c.push_full_token(SequenceId(1), &tok(99.0), &tok(99.0))
            .unwrap(),
        0
    );
    assert_eq!(
        c.get_key(SequenceId(1), 0, 0, 0).unwrap(),
        &[99.0, 0.0, 0.0, 0.0][..]
    );
    assert!(c.validate_invariants().is_ok());
}

#[test]
fn multi_clear_and_end_return_blocks_for_reuse() {
    let cfg = multi_config(SequenceEvictionPolicy::StopWhenFull);
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let mut c = make_multi(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
    );
    c.start_sequence(SequenceId(0)).unwrap();
    c.push_full_token(SequenceId(0), &tok(10.0), &tok(10.0))
        .unwrap();
    assert_eq!(c.free_physical_blocks(), 3); // 1 block allocated
    c.push_full_token(SequenceId(0), &tok(20.0), &tok(20.0))
        .unwrap();
    c.push_full_token(SequenceId(0), &tok(30.0), &tok(30.0))
        .unwrap();
    assert_eq!(c.free_physical_blocks(), 2); // 2 blocks allocated
                                             // clear: blocks returned, sequence stays active and empty
    c.clear_sequence(SequenceId(0)).unwrap();
    assert!(c.sequence_is_active(SequenceId(0)).unwrap());
    assert_eq!(c.sequence_len(SequenceId(0)).unwrap(), 0);
    assert_eq!(c.free_physical_blocks(), 4);
    assert_eq!(
        c.get_key(SequenceId(0), 0, 0, 0).err().unwrap(),
        KvCacheError::TokenOutOfRange
    );
    assert!(c.validate_invariants().is_ok());
    // push again, then end: blocks returned and sequence inactive
    assert_eq!(
        c.push_full_token(SequenceId(0), &tok(77.0), &tok(77.0))
            .unwrap(),
        0
    );
    assert_eq!(
        c.get_key(SequenceId(0), 0, 0, 0).unwrap(),
        &[77.0, 0.0, 0.0, 0.0][..]
    );
    c.end_sequence(SequenceId(0)).unwrap();
    assert_eq!(c.free_physical_blocks(), 4);
    assert_eq!(c.active_sequences(), 0);
    assert!(c.validate_invariants().is_ok());
}

#[test]
fn multi_block_allocation_only_on_new_block_boundary() {
    let cfg = multi_config(SequenceEvictionPolicy::StopWhenFull);
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let mut c = make_multi(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
    );
    c.start_sequence(SequenceId(0)).unwrap();
    // token0 allocates block (free 4->3); token1 same block (3); token2 new block (2)
    c.push_full_token(SequenceId(0), &tok(1.0), &tok(1.0))
        .unwrap();
    assert_eq!(c.free_physical_blocks(), 3);
    c.push_full_token(SequenceId(0), &tok(2.0), &tok(2.0))
        .unwrap();
    assert_eq!(c.free_physical_blocks(), 3);
    c.push_full_token(SequenceId(0), &tok(3.0), &tok(3.0))
        .unwrap();
    assert_eq!(c.free_physical_blocks(), 2);
    c.push_full_token(SequenceId(0), &tok(4.0), &tok(4.0))
        .unwrap();
    assert_eq!(c.free_physical_blocks(), 2);
    assert!(c.validate_invariants().is_ok());
}

// ===========================================================================
// multi.rs: ref counts and fork_sequence_prefix
// ===========================================================================

#[test]
fn multi_block_ref_count_errors_and_precedence() {
    // without ref counts
    let cfg = multi_config(SequenceEvictionPolicy::StopWhenFull);
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let c = make_multi(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
    );
    assert_eq!(
        c.block_ref_count(0).err().unwrap(),
        KvCacheError::RefCountsUnavailable
    );
    // range check precedes availability check (pin order)
    assert_eq!(
        c.block_ref_count(4).err().unwrap(),
        KvCacheError::InvariantViolation
    );
    assert_eq!(
        c.block_ref_count(usize::MAX).err().unwrap(),
        KvCacheError::InvariantViolation
    );
    drop(c);
    // with ref counts
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let mut rc = [0u16; 4];
    let c = make_multi_rc(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
        &mut rc,
    );
    assert_eq!(c.block_ref_count(0).unwrap(), 0);
    assert_eq!(
        c.block_ref_count(4).err().unwrap(),
        KvCacheError::InvariantViolation
    );
}

#[test]
fn multi_fork_happy_path_shared_reads_and_refcounts() {
    let cfg = multi_config(SequenceEvictionPolicy::StopWhenFull);
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let mut rc = [0u16; 4];
    let mut c = make_multi_rc(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
        &mut rc,
    );
    c.start_sequence(SequenceId(0)).unwrap();
    c.push_full_token(SequenceId(0), &tok(10.0), &tok(110.0))
        .unwrap();
    c.push_full_token(SequenceId(0), &tok(20.0), &tok(120.0))
        .unwrap();
    assert_eq!(blocks_with_ref_count(&c, 1).len(), 1);
    c.fork_sequence_prefix(SequenceId(0), SequenceId(1), 2)
        .unwrap();
    assert!(c.sequence_is_active(SequenceId(1)).unwrap());
    assert_eq!(c.sequence_len(SequenceId(1)).unwrap(), 2);
    // exactly one physical block now shared with refcount 2; fork allocates none
    assert_eq!(blocks_with_ref_count(&c, 2).len(), 1);
    assert_eq!(c.free_physical_blocks(), 3);
    assert_eq!(
        c.get_key(SequenceId(1), 0, 0, 0).unwrap(),
        &[10.0, 0.0, 0.0, 0.0][..]
    );
    assert_eq!(
        c.get_value(SequenceId(1), 0, 0, 1).unwrap(),
        &[120.0, 0.0, 0.0, 0.0][..]
    );
    // target appends into a fresh block; source data unaffected
    assert_eq!(
        c.push_full_token(SequenceId(1), &tok(30.0), &tok(130.0))
            .unwrap(),
        2
    );
    assert_eq!(c.sequence_len(SequenceId(0)).unwrap(), 2);
    assert_eq!(c.free_physical_blocks(), 2);
    assert_eq!(
        c.get_key(SequenceId(1), 0, 0, 2).unwrap(),
        &[30.0, 0.0, 0.0, 0.0][..]
    );
    assert_eq!(
        c.get_key(SequenceId(0), 0, 0, 0).unwrap(),
        &[10.0, 0.0, 0.0, 0.0][..]
    );
    assert!(c.validate_invariants().is_ok());
}

#[test]
fn multi_fork_errors_are_transactional() {
    let cfg = multi_config(SequenceEvictionPolicy::StopWhenFull);
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let mut rc = [0u16; 4];
    let mut c = make_multi_rc(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
        &mut rc,
    );
    // source inactive
    assert_eq!(
        c.fork_sequence_prefix(SequenceId(0), SequenceId(1), 0)
            .err()
            .unwrap(),
        KvCacheError::SequenceInactive
    );
    c.start_sequence(SequenceId(0)).unwrap();
    c.push_full_token(SequenceId(0), &tok(10.0), &tok(10.0))
        .unwrap();
    // invalid ids (source checked in same condition as target)
    assert_eq!(
        c.fork_sequence_prefix(SequenceId(9), SequenceId(1), 0)
            .err()
            .unwrap(),
        KvCacheError::InvalidSequence
    );
    assert_eq!(
        c.fork_sequence_prefix(SequenceId(0), SequenceId(9), 0)
            .err()
            .unwrap(),
        KvCacheError::InvalidSequence
    );
    assert_eq!(
        c.fork_sequence_prefix(SequenceId(usize::MAX), SequenceId(usize::MAX), 0)
            .err()
            .unwrap(),
        KvCacheError::InvalidSequence
    );
    // prefix longer than source len (1) -> PrefixTooLong, even if block-aligned
    assert_eq!(
        c.fork_sequence_prefix(SequenceId(0), SequenceId(1), 2)
            .err()
            .unwrap(),
        KvCacheError::PrefixTooLong
    );
    // too-long beats unaligned: prefix 3 > len 1 and 3 % 2 != 0
    assert_eq!(
        c.fork_sequence_prefix(SequenceId(0), SequenceId(1), 3)
            .err()
            .unwrap(),
        KvCacheError::PrefixTooLong
    );
    // unaligned within len: push one more (len 2), prefix 1 is unaligned
    c.push_full_token(SequenceId(0), &tok(20.0), &tok(20.0))
        .unwrap();
    assert_eq!(
        c.fork_sequence_prefix(SequenceId(0), SequenceId(1), 1)
            .err()
            .unwrap(),
        KvCacheError::PrefixLengthNotBlockAligned
    );
    // target already active
    c.start_sequence(SequenceId(1)).unwrap();
    assert_eq!(
        c.fork_sequence_prefix(SequenceId(0), SequenceId(1), 2)
            .err()
            .unwrap(),
        KvCacheError::SequenceAlreadyActive
    );
    // every failure above left state untouched: end target, fork succeeds
    c.end_sequence(SequenceId(1)).unwrap();
    assert!(!c.sequence_is_active(SequenceId(1)).unwrap());
    assert_eq!(blocks_with_ref_count(&c, 2).len(), 0);
    assert!(c.validate_invariants().is_ok());
    c.fork_sequence_prefix(SequenceId(0), SequenceId(1), 2)
        .unwrap();
    assert_eq!(c.sequence_len(SequenceId(1)).unwrap(), 2);
    assert!(c.validate_invariants().is_ok());
}

#[test]
fn multi_fork_without_ref_counts_unavailable_first() {
    let cfg = multi_config(SequenceEvictionPolicy::StopWhenFull);
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let mut c = make_multi(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
    );
    c.start_sequence(SequenceId(0)).unwrap();
    c.push_full_token(SequenceId(0), &tok(10.0), &tok(10.0))
        .unwrap();
    c.push_full_token(SequenceId(0), &tok(20.0), &tok(20.0))
        .unwrap();
    // availability checked before id validity (pin order)
    assert_eq!(
        c.fork_sequence_prefix(SequenceId(0), SequenceId(1), 2)
            .err()
            .unwrap(),
        KvCacheError::RefCountsUnavailable
    );
    assert_eq!(
        c.fork_sequence_prefix(SequenceId(99), SequenceId(99), 2)
            .err()
            .unwrap(),
        KvCacheError::RefCountsUnavailable
    );
    assert!(!c.sequence_is_active(SequenceId(1)).unwrap());
}

#[test]
fn multi_fork_zero_prefix_activates_empty_target() {
    let cfg = multi_config(SequenceEvictionPolicy::StopWhenFull);
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let mut rc = [0u16; 4];
    let mut c = make_multi_rc(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
        &mut rc,
    );
    c.start_sequence(SequenceId(0)).unwrap();
    c.push_full_token(SequenceId(0), &tok(10.0), &tok(10.0))
        .unwrap();
    // 0 is block-aligned and shares nothing, yet activates target (pin actual)
    c.fork_sequence_prefix(SequenceId(0), SequenceId(1), 0)
        .unwrap();
    assert!(c.sequence_is_active(SequenceId(1)).unwrap());
    assert_eq!(c.sequence_len(SequenceId(1)).unwrap(), 0);
    assert_eq!(c.free_physical_blocks(), 3);
    assert_eq!(
        c.push_full_token(SequenceId(1), &tok(5.0), &tok(5.0))
            .unwrap(),
        0
    );
    assert!(c.validate_invariants().is_ok());
}

#[test]
fn multi_fork_from_sliding_full_source_aligned_head_shares_logical_prefix() {
    let cfg = multi_config(SequenceEvictionPolicy::SlidingWindow);
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let mut rc = [0u16; 4];
    let mut c = make_multi_rc(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
        &mut rc,
    );
    c.start_sequence(SequenceId(0)).unwrap();
    for m in [10.0, 20.0, 30.0, 40.0, 50.0, 60.0] {
        c.push_full_token(SequenceId(0), &tok(m), &tok(m)).unwrap();
    }
    // source logical window is [30,40,50,60], head_token=2 (block-aligned)
    c.fork_sequence_prefix(SequenceId(0), SequenceId(1), 2)
        .unwrap();
    // fork shares the LOGICAL prefix (oldest surviving tokens)
    assert_eq!(
        c.get_key(SequenceId(1), 0, 0, 0).unwrap(),
        &[30.0, 0.0, 0.0, 0.0][..]
    );
    assert_eq!(
        c.get_key(SequenceId(1), 0, 0, 1).unwrap(),
        &[40.0, 0.0, 0.0, 0.0][..]
    );
    assert_eq!(blocks_with_ref_count(&c, 2).len(), 1);
    assert!(c.validate_invariants().is_ok());
}

#[test]
fn multi_fork_from_sliding_full_source_midblock_head_refused() {
    // REGRESSION (data corruption): with head_token=1 (mid-block) the old
    // code shared the head's physical block as target block 0, so the
    // target read tokens [50,20] instead of the logical prefix [20,30].
    // Fork must now refuse transactionally.
    let cfg = multi_config(SequenceEvictionPolicy::SlidingWindow);
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let mut rc = [0u16; 4];
    let mut c = make_multi_rc(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
        &mut rc,
    );
    c.start_sequence(SequenceId(0)).unwrap();
    for m in [10.0, 20.0, 30.0, 40.0, 50.0] {
        c.push_full_token(SequenceId(0), &tok(m), &tok(m)).unwrap();
    }
    // source logical window is [20,30,40,50], head_token=1 (mid-block)
    assert_eq!(
        c.fork_sequence_prefix(SequenceId(0), SequenceId(1), 2)
            .err()
            .unwrap(),
        KvCacheError::PrefixLengthNotBlockAligned
    );
    assert!(!c.sequence_is_active(SequenceId(1)).unwrap());
    assert_eq!(blocks_with_ref_count(&c, 2).len(), 0);
    assert_eq!(blocks_with_ref_count(&c, 1).len(), 2);
    assert_eq!(c.sequence_len(SequenceId(0)).unwrap(), 4);
    assert!(c.validate_invariants().is_ok());
    // zero-length fork shares nothing and remains accepted (exact boundary)
    c.fork_sequence_prefix(SequenceId(0), SequenceId(1), 0)
        .unwrap();
    assert!(c.sequence_is_active(SequenceId(1)).unwrap());
    assert_eq!(c.sequence_len(SequenceId(1)).unwrap(), 0);
    assert!(c.validate_invariants().is_ok());
}

#[test]
fn multi_shared_block_write_refused_for_both_owners() {
    let cfg = multi_config(SequenceEvictionPolicy::SlidingWindow);
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let mut rc = [0u16; 4];
    let mut c = make_multi_rc(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
        &mut rc,
    );
    c.start_sequence(SequenceId(0)).unwrap();
    for m in [10.0, 20.0, 30.0, 40.0] {
        c.push_full_token(SequenceId(0), &tok(m), &tok(m)).unwrap();
    }
    c.fork_sequence_prefix(SequenceId(0), SequenceId(1), 4)
        .unwrap();
    assert_eq!(blocks_with_ref_count(&c, 2).len(), 2);
    // both owners are full+sliding with head at slot 0 inside a shared block:
    // writes must refuse with SharedBlockWrite and change nothing
    assert_eq!(
        c.push_full_token(SequenceId(1), &tok(99.0), &tok(99.0))
            .err()
            .unwrap(),
        KvCacheError::SharedBlockWrite
    );
    assert_eq!(
        c.push_full_token(SequenceId(0), &tok(99.0), &tok(99.0))
            .err()
            .unwrap(),
        KvCacheError::SharedBlockWrite
    );
    assert_eq!(c.sequence_len(SequenceId(0)).unwrap(), 4);
    assert_eq!(c.sequence_len(SequenceId(1)).unwrap(), 4);
    assert_eq!(
        c.get_key(SequenceId(0), 0, 0, 0).unwrap(),
        &[10.0, 0.0, 0.0, 0.0][..]
    );
    assert_eq!(
        c.get_key(SequenceId(1), 0, 0, 3).unwrap(),
        &[40.0, 0.0, 0.0, 0.0][..]
    );
    assert!(c.validate_invariants().is_ok());
}

#[test]
fn multi_fork_refcount_overflow_is_transactional() {
    let cfg = multi_config(SequenceEvictionPolicy::StopWhenFull);
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let mut rc = [0u16; 4];
    let mut c = make_multi_rc(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
        &mut rc,
    );
    c.start_sequence(SequenceId(0)).unwrap();
    c.push_full_token(SequenceId(0), &tok(10.0), &tok(10.0))
        .unwrap();
    c.push_full_token(SequenceId(0), &tok(20.0), &tok(20.0))
        .unwrap();
    // saturate the used block's refcount (test-only corruption hook, action 12)
    c.corrupt_state_for_testing(12);
    assert_eq!(
        c.fork_sequence_prefix(SequenceId(0), SequenceId(1), 2)
            .err()
            .unwrap(),
        KvCacheError::RefCountOverflow
    );
    // validation pass runs before mutation: target never activated
    assert!(!c.sequence_is_active(SequenceId(1)).unwrap());
    assert_eq!(c.free_physical_blocks(), 3);
}

#[test]
fn multi_refcount_lifecycle_shared_block_freed_only_at_zero() {
    let cfg = multi_config(SequenceEvictionPolicy::StopWhenFull);
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let mut rc = [0u16; 4];
    let mut c = make_multi_rc(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
        &mut rc,
    );
    c.start_sequence(SequenceId(0)).unwrap();
    c.push_full_token(SequenceId(0), &tok(10.0), &tok(10.0))
        .unwrap();
    c.push_full_token(SequenceId(0), &tok(20.0), &tok(20.0))
        .unwrap();
    c.fork_sequence_prefix(SequenceId(0), SequenceId(1), 2)
        .unwrap();
    let shared = blocks_with_ref_count(&c, 2);
    assert_eq!(shared.len(), 1);
    let block = shared[0];
    // ending source decrements to 1 but does NOT return block to free pool
    c.end_sequence(SequenceId(0)).unwrap();
    assert_eq!(c.block_ref_count(block).unwrap(), 1);
    assert_eq!(c.free_physical_blocks(), 3);
    // target still reads the shared prefix
    assert_eq!(
        c.get_key(SequenceId(1), 0, 0, 1).unwrap(),
        &[20.0, 0.0, 0.0, 0.0][..]
    );
    assert!(c.validate_invariants().is_ok());
    // ending target drops to 0 and returns the block
    c.end_sequence(SequenceId(1)).unwrap();
    assert_eq!(c.block_ref_count(block).unwrap(), 0);
    assert_eq!(c.free_physical_blocks(), 4);
    assert_eq!(c.active_sequences(), 0);
    assert!(c.validate_invariants().is_ok());
}

#[test]
fn multi_clear_shared_sequence_keeps_block_alive() {
    let cfg = multi_config(SequenceEvictionPolicy::StopWhenFull);
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let mut rc = [0u16; 4];
    let mut c = make_multi_rc(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
        &mut rc,
    );
    c.start_sequence(SequenceId(0)).unwrap();
    c.push_full_token(SequenceId(0), &tok(10.0), &tok(10.0))
        .unwrap();
    c.push_full_token(SequenceId(0), &tok(20.0), &tok(20.0))
        .unwrap();
    c.fork_sequence_prefix(SequenceId(0), SequenceId(1), 2)
        .unwrap();
    // clearing source (still active) decrements refcount, keeps block pooled-out
    c.clear_sequence(SequenceId(0)).unwrap();
    assert_eq!(c.sequence_len(SequenceId(0)).unwrap(), 0);
    assert_eq!(blocks_with_ref_count(&c, 1).len(), 1);
    assert_eq!(blocks_with_ref_count(&c, 2).len(), 0);
    assert_eq!(c.free_physical_blocks(), 3);
    assert_eq!(
        c.get_key(SequenceId(1), 0, 0, 0).unwrap(),
        &[10.0, 0.0, 0.0, 0.0][..]
    );
    assert!(c.validate_invariants().is_ok());
}

// ===========================================================================
// multi.rs: validate_invariants vs corrupt_state_for_testing (cfg(test) hook)
// ===========================================================================

#[test]
fn multi_validate_invariants_healthy_through_lifecycle() {
    let cfg = multi_config(SequenceEvictionPolicy::SlidingWindow);
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let mut rc = [0u16; 4];
    let mut c = make_multi_rc(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
        &mut rc,
    );
    assert!(c.validate_invariants().is_ok());
    c.start_sequence(SequenceId(0)).unwrap();
    assert!(c.validate_invariants().is_ok());
    for m in [10.0, 20.0, 30.0, 40.0, 50.0, 60.0] {
        c.push_full_token(SequenceId(0), &tok(m), &tok(m)).unwrap();
        assert!(c.validate_invariants().is_ok());
    }
    // 6 pushes leave head_token=2 (block-aligned), so fork is accepted
    c.fork_sequence_prefix(SequenceId(0), SequenceId(1), 2)
        .unwrap();
    assert!(c.validate_invariants().is_ok());
    c.end_sequence(SequenceId(0)).unwrap();
    assert!(c.validate_invariants().is_ok());
    c.end_sequence(SequenceId(1)).unwrap();
    assert!(c.validate_invariants().is_ok());
}

#[test]
fn multi_corrupt_actions_detected_without_ref_counts() {
    // actions 1..=7 each corrupt a distinct invariant; validate must refuse.
    for action in [1u8, 2, 3, 4, 5, 6, 7] {
        let cfg = multi_config(SequenceEvictionPolicy::StopWhenFull);
        let mut keys = [0f32; 32];
        let mut values = [0f32; 32];
        let mut table = [0usize; 4];
        let mut states = [SequenceState::default(); 2];
        let mut free = [0usize; 4];
        let mut c = make_multi(
            cfg,
            &mut keys,
            &mut values,
            &mut table,
            &mut states,
            &mut free,
        );
        c.start_sequence(SequenceId(0)).unwrap();
        c.push_full_token(SequenceId(0), &tok(10.0), &tok(10.0))
            .unwrap();
        c.push_full_token(SequenceId(0), &tok(20.0), &tok(20.0))
            .unwrap();
        assert!(
            c.validate_invariants().is_ok(),
            "precondition healthy before action {action}"
        );
        c.corrupt_state_for_testing(action);
        assert_eq!(
            c.validate_invariants(),
            Err(KvCacheError::InvariantViolation),
            "action {action} must be detected"
        );
    }
}

#[test]
fn multi_corrupt_actions_detected_with_ref_counts() {
    // actions 1, 8..=12: refcount-table corruption must be detected.
    for action in [1u8, 8, 9, 10, 11, 12] {
        let cfg = multi_config(SequenceEvictionPolicy::StopWhenFull);
        let mut keys = [0f32; 32];
        let mut values = [0f32; 32];
        let mut table = [0usize; 4];
        let mut states = [SequenceState::default(); 2];
        let mut free = [0usize; 4];
        let mut rc = [0u16; 4];
        let mut c = make_multi_rc(
            cfg,
            &mut keys,
            &mut values,
            &mut table,
            &mut states,
            &mut free,
            &mut rc,
        );
        c.start_sequence(SequenceId(0)).unwrap();
        c.push_full_token(SequenceId(0), &tok(10.0), &tok(10.0))
            .unwrap();
        c.push_full_token(SequenceId(0), &tok(20.0), &tok(20.0))
            .unwrap();
        assert!(
            c.validate_invariants().is_ok(),
            "precondition healthy before action {action}"
        );
        c.corrupt_state_for_testing(action);
        assert_eq!(
            c.validate_invariants(),
            Err(KvCacheError::InvariantViolation),
            "action {action} must be detected"
        );
    }
}

#[test]
fn multi_corrupt_unknown_action_is_noop() {
    let cfg = multi_config(SequenceEvictionPolicy::StopWhenFull);
    let mut keys = [0f32; 32];
    let mut values = [0f32; 32];
    let mut table = [0usize; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let mut c = make_multi(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
    );
    c.start_sequence(SequenceId(0)).unwrap();
    c.push_full_token(SequenceId(0), &tok(10.0), &tok(10.0))
        .unwrap();
    c.corrupt_state_for_testing(0);
    c.corrupt_state_for_testing(200);
    assert!(c.validate_invariants().is_ok());
}

// ===========================================================================
// ring3_adapter.rs + smoke entry points
// ===========================================================================

#[test]
fn adapter_plan_memory_matches_direct_plan_and_rejects_bad_config() {
    let cfg = VeridianKvRuntimeConfig {
        config: multi_config(SequenceEvictionPolicy::StopWhenFull),
    };
    let via_adapter = VeridianKvRuntime::<F16Bits>::plan_memory(cfg).unwrap();
    let direct = MultiSeqMemoryPlan::for_element::<F16Bits>(cfg.config).unwrap();
    assert_eq!(via_adapter, direct);
    let bad = VeridianKvRuntimeConfig {
        config: MultiSeqKvConfig {
            block_size: 0,
            ..cfg.config
        },
    };
    assert_eq!(
        VeridianKvRuntime::<F16Bits>::plan_memory(bad)
            .err()
            .unwrap(),
        KvCacheError::InvalidMultiSeqConfig
    );
}

#[test]
fn adapter_lifecycle_with_and_without_ref_counts() {
    let cfg = VeridianKvRuntimeConfig {
        config: multi_config(SequenceEvictionPolicy::StopWhenFull),
    };
    // with ref counts: start, push one block, fork, append to target, end all
    let mut keys = [F16Bits::from_bits(0); 32];
    let mut values = [F16Bits::from_bits(0); 32];
    let mut table = [usize::MAX; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let mut rc = [0u16; 4];
    let mut rt = VeridianKvRuntime::new_with_ref_counts(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
        &mut rc,
    )
    .unwrap();
    rt.start_sequence(SequenceId(0)).unwrap();
    let tk = [
        F16Bits::from_bits(111),
        F16Bits::from_bits(0),
        F16Bits::from_bits(0),
        F16Bits::from_bits(0),
    ];
    let tv = [F16Bits::from_bits(0); 4];
    assert_eq!(rt.push_full_token(SequenceId(0), &tk, &tv).unwrap(), 0);
    assert_eq!(rt.push_full_token(SequenceId(0), &tk, &tv).unwrap(), 1);
    assert!(rt.validate_invariants().is_ok());
    rt.fork_sequence_prefix(SequenceId(0), SequenceId(1), 2)
        .unwrap();
    assert!(rt.validate_invariants().is_ok());
    assert_eq!(rt.push_full_token(SequenceId(1), &tk, &tv).unwrap(), 2);
    rt.end_sequence(SequenceId(0)).unwrap();
    rt.end_sequence(SequenceId(1)).unwrap();
    assert!(rt.validate_invariants().is_ok());

    // without ref counts
    let mut keys = [F16Bits::from_bits(0); 32];
    let mut values = [F16Bits::from_bits(0); 32];
    let mut table = [usize::MAX; 4];
    let mut states = [SequenceState::default(); 2];
    let mut free = [0usize; 4];
    let mut rt = VeridianKvRuntime::new(
        cfg,
        &mut keys,
        &mut values,
        &mut table,
        &mut states,
        &mut free,
    )
    .unwrap();
    rt.start_sequence(SequenceId(1)).unwrap();
    assert_eq!(rt.push_full_token(SequenceId(1), &tk, &tv).unwrap(), 0);
    assert_eq!(
        rt.fork_sequence_prefix(SequenceId(1), SequenceId(0), 2)
            .err()
            .unwrap(),
        KvCacheError::RefCountsUnavailable
    );
    rt.end_sequence(SequenceId(1)).unwrap();
    assert!(rt.validate_invariants().is_ok());
}

#[test]
fn smoke_entry_points_run_end_to_end() {
    assert!(ring3_static_buffers_smoke::run_ring3_smoke_test().is_ok());
    assert!(veridianos_ring3_kv_entry::veridianos_ring3_kv_cache_smoke_entry().is_ok());
}
