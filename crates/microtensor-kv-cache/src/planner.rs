use crate::error::KvCacheError;
use crate::layout::KvShape;
use crate::storage::KvElement;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KvStorageType {
    F32,
    F16,
    Bf16,
    I8,
    U8,
}

impl KvStorageType {
    pub fn bytes_per_element(self) -> usize {
        match self {
            Self::F32 => 4,
            Self::F16 => 2,
            Self::Bf16 => 2,
            Self::I8 => 1,
            Self::U8 => 1,
        }
    }
}

/// Calculates exact physical bytes needed for a single standard key-value cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KvMemoryPlan {
    pub shape: KvShape,
    pub storage_type: KvStorageType,
    pub elements_per_token: usize,
    pub key_elements_total: usize,
    pub value_elements_total: usize,
    pub total_elements: usize,
    pub key_bytes: usize,
    pub value_bytes: usize,
    pub total_bytes: usize,
}

impl KvMemoryPlan {
    pub fn for_element<T: KvElement>(shape: KvShape) -> Result<Self, KvCacheError> {
        Self::new(shape, T::STORAGE_TYPE)
    }

    pub fn new(shape: KvShape, storage_type: KvStorageType) -> Result<Self, KvCacheError> {
        if shape.layers == 0
            || shape.kv_heads == 0
            || shape.head_dim == 0
            || shape.capacity_tokens == 0
        {
            return Err(KvCacheError::InvalidShape);
        }

        let elements_per_token = shape
            .layers
            .checked_mul(shape.kv_heads)
            .and_then(|x| x.checked_mul(shape.head_dim))
            .ok_or(KvCacheError::MemoryPlanOverflow)?;

        let key_elements_total = elements_per_token
            .checked_mul(shape.capacity_tokens)
            .ok_or(KvCacheError::MemoryPlanOverflow)?;

        let value_elements_total = key_elements_total;

        let total_elements = key_elements_total
            .checked_add(value_elements_total)
            .ok_or(KvCacheError::MemoryPlanOverflow)?;

        let bytes_per_element = storage_type.bytes_per_element();

        let key_bytes = key_elements_total
            .checked_mul(bytes_per_element)
            .ok_or(KvCacheError::MemoryPlanOverflow)?;

        let value_bytes = value_elements_total
            .checked_mul(bytes_per_element)
            .ok_or(KvCacheError::MemoryPlanOverflow)?;

        let total_bytes = total_elements
            .checked_mul(bytes_per_element)
            .ok_or(KvCacheError::MemoryPlanOverflow)?;

        Ok(Self {
            shape,
            storage_type,
            elements_per_token,
            key_elements_total,
            value_elements_total,
            total_elements,
            key_bytes,
            value_bytes,
            total_bytes,
        })
    }

    pub fn total_kib(&self) -> usize {
        self.total_bytes.saturating_add(1023) / 1024
    }

    pub fn total_mib_ceil(&self) -> usize {
        self.total_bytes.saturating_add(1024 * 1024 - 1) / (1024 * 1024)
    }

    pub fn fits_in_bytes(&self, budget_bytes: usize) -> bool {
        self.total_bytes <= budget_bytes
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockTablePlan {
    pub block_count: usize,
    pub bytes: usize,
}

pub fn block_table_bytes(block_count: usize) -> Result<usize, KvCacheError> {
    block_count
        .checked_mul(core::mem::size_of::<usize>())
        .ok_or(KvCacheError::MemoryPlanOverflow)
}

use crate::multi::{MultiSeqKvConfig, SequenceState};

/// Calculates exact physical bytes needed for the `MultiSeqKvCache` metadata and buffers.
/// The host must use this to determine static allocation bounds before instantiating the cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MultiSeqMemoryPlan {
    pub config: MultiSeqKvConfig,
    pub storage_type: KvStorageType,

    pub physical_capacity_tokens: usize,
    pub elements_per_token: usize,

    pub key_elements_total: usize,
    pub value_elements_total: usize,
    pub total_kv_elements: usize,

    pub key_bytes: usize,
    pub value_bytes: usize,
    pub total_kv_bytes: usize,

    pub sequence_block_table_entries: usize,
    pub sequence_block_table_bytes: usize,

    pub sequence_state_entries: usize,
    pub sequence_state_bytes: usize,

    pub free_block_stack_entries: usize,
    pub free_block_stack_bytes: usize,

    pub block_ref_count_entries: usize,
    pub block_ref_count_bytes: usize,

    pub total_metadata_bytes: usize,
    pub total_bytes: usize,
}

impl MultiSeqMemoryPlan {
    pub fn for_element<T: KvElement>(config: MultiSeqKvConfig) -> Result<Self, KvCacheError> {
        Self::new(config, T::STORAGE_TYPE)
    }

    pub fn new(
        config: MultiSeqKvConfig,
        storage_type: KvStorageType,
    ) -> Result<Self, KvCacheError> {
        config.validate()?;

        let physical_capacity_tokens = config
            .total_physical_blocks
            .checked_mul(config.block_size)
            .ok_or(KvCacheError::MultiSeqMemoryPlanOverflow)?;

        let elements_per_token = config
            .shape
            .layers
            .checked_mul(config.shape.kv_heads)
            .and_then(|x| x.checked_mul(config.shape.head_dim))
            .ok_or(KvCacheError::MultiSeqMemoryPlanOverflow)?;

        let key_elements_total = elements_per_token
            .checked_mul(physical_capacity_tokens)
            .ok_or(KvCacheError::MultiSeqMemoryPlanOverflow)?;

        let value_elements_total = key_elements_total;

        let total_kv_elements = key_elements_total
            .checked_add(value_elements_total)
            .ok_or(KvCacheError::MultiSeqMemoryPlanOverflow)?;

        let bytes_per_element = storage_type.bytes_per_element();

        let key_bytes = key_elements_total
            .checked_mul(bytes_per_element)
            .ok_or(KvCacheError::MultiSeqMemoryPlanOverflow)?;

        let value_bytes = value_elements_total
            .checked_mul(bytes_per_element)
            .ok_or(KvCacheError::MultiSeqMemoryPlanOverflow)?;

        let total_kv_bytes = total_kv_elements
            .checked_mul(bytes_per_element)
            .ok_or(KvCacheError::MultiSeqMemoryPlanOverflow)?;

        let sequence_block_table_entries = config
            .max_sequences
            .checked_mul(config.max_blocks_per_sequence)
            .ok_or(KvCacheError::MultiSeqMemoryPlanOverflow)?;
        let sequence_block_table_bytes = sequence_block_table_entries
            .checked_mul(core::mem::size_of::<usize>())
            .ok_or(KvCacheError::MultiSeqMemoryPlanOverflow)?;

        let sequence_state_entries = config.max_sequences;
        let sequence_state_bytes = sequence_state_entries
            .checked_mul(core::mem::size_of::<SequenceState>())
            .ok_or(KvCacheError::MultiSeqMemoryPlanOverflow)?;

        let free_block_stack_entries = config.total_physical_blocks;
        let free_block_stack_bytes = free_block_stack_entries
            .checked_mul(core::mem::size_of::<usize>())
            .ok_or(KvCacheError::MultiSeqMemoryPlanOverflow)?;

        let total_metadata_bytes = sequence_block_table_bytes
            .checked_add(sequence_state_bytes)
            .and_then(|x| x.checked_add(free_block_stack_bytes))
            .ok_or(KvCacheError::MultiSeqMemoryPlanOverflow)?;

        let total_bytes = total_kv_bytes
            .checked_add(total_metadata_bytes)
            .ok_or(KvCacheError::MultiSeqMemoryPlanOverflow)?;

        Ok(Self {
            config,
            storage_type,
            physical_capacity_tokens,
            elements_per_token,
            key_elements_total,
            value_elements_total,
            total_kv_elements,
            key_bytes,
            value_bytes,
            total_kv_bytes,
            sequence_block_table_entries,
            sequence_block_table_bytes,
            sequence_state_entries,
            sequence_state_bytes,
            free_block_stack_entries,
            free_block_stack_bytes,
            block_ref_count_entries: 0,
            block_ref_count_bytes: 0,
            total_metadata_bytes,
            total_bytes,
        })
    }

    pub fn with_ref_counts(mut self) -> Result<Self, KvCacheError> {
        let entries = self.config.total_physical_blocks;
        let bytes = entries
            .checked_mul(core::mem::size_of::<u16>())
            .ok_or(KvCacheError::MultiSeqMemoryPlanOverflow)?;

        self.block_ref_count_entries = entries;
        self.block_ref_count_bytes = bytes;

        self.total_metadata_bytes = self
            .total_metadata_bytes
            .checked_add(bytes)
            .ok_or(KvCacheError::MultiSeqMemoryPlanOverflow)?;

        self.total_bytes = self
            .total_bytes
            .checked_add(bytes)
            .ok_or(KvCacheError::MultiSeqMemoryPlanOverflow)?;

        Ok(self)
    }

    pub fn total_kib(&self) -> usize {
        self.total_bytes.saturating_add(1023) / 1024
    }

    pub fn total_mib_ceil(&self) -> usize {
        self.total_bytes.saturating_add(1024 * 1024 - 1) / (1024 * 1024)
    }

    pub fn fits_in_bytes(&self, budget_bytes: usize) -> bool {
        self.total_bytes <= budget_bytes
    }
}
