use crate::error::KvCacheError;
use crate::layout::{KvLayout, KvShape};
use crate::planner::KvStorageType;
use crate::storage::KvElement;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SequenceId(pub usize);

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SequenceEvictionPolicy {
    StopWhenFull,
    SlidingWindow,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MultiSeqKvConfig {
    pub shape: KvShape,
    pub block_size: usize,
    pub max_sequences: usize,
    pub max_blocks_per_sequence: usize,
    pub total_physical_blocks: usize,
    pub eviction_policy: SequenceEvictionPolicy,
}

impl MultiSeqKvConfig {
    pub fn validate(&self) -> Result<(), KvCacheError> {
        if self.shape.layers == 0
            || self.shape.kv_heads == 0
            || self.shape.head_dim == 0
            || self.shape.capacity_tokens == 0
        {
            return Err(KvCacheError::InvalidShape);
        }
        if self.block_size == 0 {
            return Err(KvCacheError::InvalidMultiSeqConfig);
        }
        if self.shape.capacity_tokens % self.block_size != 0 {
            return Err(KvCacheError::InvalidMultiSeqConfig);
        }
        if self.max_sequences == 0 {
            return Err(KvCacheError::InvalidMultiSeqConfig);
        }
        if self.max_blocks_per_sequence == 0 {
            return Err(KvCacheError::InvalidMultiSeqConfig);
        }
        if self.max_blocks_per_sequence != self.shape.capacity_tokens / self.block_size {
            return Err(KvCacheError::InvalidMultiSeqConfig);
        }
        if self.total_physical_blocks == 0 {
            return Err(KvCacheError::InvalidMultiSeqConfig);
        }
        if self.total_physical_blocks < self.max_blocks_per_sequence {
            return Err(KvCacheError::InvalidMultiSeqConfig);
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct SequenceState {
    pub active: bool,
    pub len_tokens: usize,
    pub head_token: usize,
    pub block_count: usize,
}

/// A multi-sequence Key-Value cache that dynamically allocates and isolates
/// physical blocks across multiple logical sequences.
pub struct MultiSeqKvCache<'a, T> {
    config: MultiSeqKvConfig,
    layout: KvLayout,
    keys: &'a mut [T],
    values: &'a mut [T],
    sequence_block_table: &'a mut [usize],
    sequence_states: &'a mut [SequenceState],
    free_block_stack: &'a mut [usize],
    free_block_count: usize,
    block_ref_counts: Option<&'a mut [u16]>,
}

impl<'a, T: Copy + Default> MultiSeqKvCache<'a, T> {
    pub fn new(
        config: MultiSeqKvConfig,
        keys: &'a mut [T],
        values: &'a mut [T],
        sequence_block_table: &'a mut [usize],
        sequence_states: &'a mut [SequenceState],
        free_block_stack: &'a mut [usize],
    ) -> Result<Self, KvCacheError> {
        Self::new_internal(
            config,
            keys,
            values,
            sequence_block_table,
            sequence_states,
            free_block_stack,
            None,
        )
    }

    /// Constructs the cache with reference counting enabled, unlocking the ability
    /// to share prefixes via `fork_sequence_prefix`.
    pub fn new_with_ref_counts(
        config: MultiSeqKvConfig,
        keys: &'a mut [T],
        values: &'a mut [T],
        sequence_block_table: &'a mut [usize],
        sequence_states: &'a mut [SequenceState],
        free_block_stack: &'a mut [usize],
        block_ref_counts: &'a mut [u16],
    ) -> Result<Self, KvCacheError> {
        Self::new_internal(
            config,
            keys,
            values,
            sequence_block_table,
            sequence_states,
            free_block_stack,
            Some(block_ref_counts),
        )
    }

    fn new_internal(
        config: MultiSeqKvConfig,
        keys: &'a mut [T],
        values: &'a mut [T],
        sequence_block_table: &'a mut [usize],
        sequence_states: &'a mut [SequenceState],
        free_block_stack: &'a mut [usize],
        mut block_ref_counts: Option<&'a mut [u16]>,
    ) -> Result<Self, KvCacheError> {
        config.validate()?;

        let per_token_len = config.shape.layers * config.shape.kv_heads * config.shape.head_dim;
        let physical_capacity_tokens = config
            .total_physical_blocks
            .checked_mul(config.block_size)
            .ok_or(KvCacheError::MemoryPlanOverflow)?;

        let mut layout_shape = config.shape;
        layout_shape.capacity_tokens = physical_capacity_tokens;
        let layout = KvLayout::new(layout_shape)?;

        let req_elements = physical_capacity_tokens
            .checked_mul(per_token_len)
            .ok_or(KvCacheError::MemoryPlanOverflow)?;

        if keys.len() < req_elements || values.len() < req_elements {
            return Err(KvCacheError::BufferTooSmall);
        }

        let required_table_len = config
            .max_sequences
            .checked_mul(config.max_blocks_per_sequence)
            .ok_or(KvCacheError::MemoryPlanOverflow)?;

        if sequence_block_table.len() < required_table_len {
            return Err(KvCacheError::BlockTableTooSmall);
        }

        if sequence_states.len() < config.max_sequences {
            return Err(KvCacheError::BufferTooSmall);
        }

        if free_block_stack.len() < config.total_physical_blocks {
            return Err(KvCacheError::BufferTooSmall);
        }

        if let Some(ref mut ref_counts) = block_ref_counts {
            if ref_counts.len() < config.total_physical_blocks {
                return Err(KvCacheError::BufferTooSmall);
            }
            for rc in ref_counts.iter_mut() {
                *rc = 0;
            }
        }

        for state in sequence_states.iter_mut() {
            *state = SequenceState::default();
        }

        for entry in sequence_block_table.iter_mut() {
            *entry = usize::MAX;
        }

        for i in 0..config.total_physical_blocks {
            free_block_stack[i] = i;
        }

        Ok(Self {
            config,
            layout,
            keys,
            values,
            sequence_block_table,
            sequence_states,
            free_block_stack,
            free_block_count: config.total_physical_blocks,
            block_ref_counts,
        })
    }

    pub fn config(&self) -> MultiSeqKvConfig {
        self.config
    }

    pub fn max_sequences(&self) -> usize {
        self.config.max_sequences
    }

    pub fn total_physical_blocks(&self) -> usize {
        self.config.total_physical_blocks
    }

    pub fn free_physical_blocks(&self) -> usize {
        self.free_block_count
    }

    pub fn active_sequences(&self) -> usize {
        self.sequence_states.iter().filter(|s| s.active).count()
    }

    pub fn start_sequence(&mut self, sequence_id: SequenceId) -> Result<(), KvCacheError> {
        let sid = sequence_id.0;
        if sid >= self.config.max_sequences {
            return Err(KvCacheError::InvalidSequence);
        }
        if self.sequence_states[sid].active {
            return Err(KvCacheError::SequenceAlreadyActive);
        }

        self.sequence_states[sid] = SequenceState {
            active: true,
            len_tokens: 0,
            head_token: 0,
            block_count: 0,
        };

        Ok(())
    }

    pub fn end_sequence(&mut self, sequence_id: SequenceId) -> Result<(), KvCacheError> {
        self.clear_sequence(sequence_id)?;
        self.sequence_states[sequence_id.0].active = false;
        Ok(())
    }

    pub fn clear_sequence(&mut self, sequence_id: SequenceId) -> Result<(), KvCacheError> {
        self.truncate_sequence(sequence_id, 0)?;
        Ok(())
    }

    /// Keeps exactly the first `keep_tokens` tokens of an active sequence.
    ///
    /// Returns the number of removed tokens. Keeping the current length is a
    /// no-op, while keeping zero empties the sequence without deactivating it.
    /// Blocks that are still referenced by another sequence are not returned to
    /// the free pool. A retained partial block is not rewritten; a later append
    /// copies it to a private block when it is still shared.
    pub fn truncate_sequence(
        &mut self,
        sequence_id: SequenceId,
        keep_tokens: usize,
    ) -> Result<usize, KvCacheError> {
        let sid = sequence_id.0;
        if sid >= self.config.max_sequences {
            return Err(KvCacheError::InvalidSequence);
        }

        let state = self.sequence_states[sid];
        if !state.active {
            return Err(KvCacheError::SequenceInactive);
        }

        let capacity = self.config.shape.capacity_tokens;
        if state.len_tokens > capacity
            || state.head_token >= capacity
            || state.block_count > self.config.max_blocks_per_sequence
        {
            return Err(KvCacheError::InvariantViolation);
        }
        if keep_tokens > state.len_tokens {
            return Err(KvCacheError::PrefixTooLong);
        }
        if keep_tokens == state.len_tokens {
            return Ok(0);
        }

        let start_token = Self::sequence_start_token(state, capacity);
        let table_offset = sid * self.config.max_blocks_per_sequence;
        let mut actual_blocks = 0;
        let mut blocks_to_remove = 0;
        let mut blocks_to_free = 0;

        // Validate every table entry before changing metadata. In particular,
        // reject duplicate entries so a non-refcounted block cannot be freed
        // twice, and reserve enough free-stack space for the mutation pass.
        for i in 0..self.config.max_blocks_per_sequence {
            let p_block = self.sequence_block_table[table_offset + i];
            let in_current_sequence =
                Self::block_intersects_tokens(i, start_token, state.len_tokens, &self.config);
            let in_kept_prefix =
                Self::block_intersects_tokens(i, start_token, keep_tokens, &self.config);

            if p_block == usize::MAX {
                if in_current_sequence {
                    return Err(KvCacheError::InvariantViolation);
                }
                continue;
            }

            actual_blocks += 1;
            if p_block >= self.config.total_physical_blocks || !in_current_sequence {
                return Err(KvCacheError::InvariantViolation);
            }
            for previous in 0..i {
                if self.sequence_block_table[table_offset + previous] == p_block {
                    return Err(KvCacheError::InvariantViolation);
                }
            }
            for free_index in 0..self.free_block_count {
                if self.free_block_stack[free_index] == p_block {
                    return Err(KvCacheError::InvariantViolation);
                }
            }

            let actual_refs = self.physical_block_reference_count(p_block);
            if let Some(ref ref_counts) = self.block_ref_counts {
                if actual_refs != ref_counts[p_block] as usize {
                    return Err(KvCacheError::InvariantViolation);
                }
                if !in_kept_prefix {
                    blocks_to_remove += 1;
                    if ref_counts[p_block] == 1 {
                        blocks_to_free += 1;
                    }
                }
            } else {
                if actual_refs != 1 {
                    return Err(KvCacheError::InvariantViolation);
                }
                if !in_kept_prefix {
                    blocks_to_remove += 1;
                    blocks_to_free += 1;
                }
            }
        }

        if actual_blocks != state.block_count
            || self.free_block_count > self.config.total_physical_blocks
            || blocks_to_free > self.config.total_physical_blocks - self.free_block_count
        {
            return Err(KvCacheError::InvariantViolation);
        }

        // Mutation is infallible after the validation pass above.
        for i in 0..self.config.max_blocks_per_sequence {
            if Self::block_intersects_tokens(i, start_token, keep_tokens, &self.config) {
                continue;
            }
            let p_block = self.sequence_block_table[table_offset + i];
            if p_block == usize::MAX {
                continue;
            }

            let mut return_to_pool = true;
            if let Some(ref mut ref_counts) = self.block_ref_counts {
                ref_counts[p_block] -= 1;
                if ref_counts[p_block] > 0 {
                    return_to_pool = false;
                }
            }
            if return_to_pool {
                self.free_block_stack[self.free_block_count] = p_block;
                self.free_block_count += 1;
            }
            self.sequence_block_table[table_offset + i] = usize::MAX;
        }

        self.sequence_states[sid].len_tokens = keep_tokens;
        self.sequence_states[sid].head_token = if keep_tokens == 0 {
            0
        } else if keep_tokens >= capacity - start_token {
            keep_tokens - (capacity - start_token)
        } else {
            start_token + keep_tokens
        };
        self.sequence_states[sid].block_count = actual_blocks - blocks_to_remove;

        Ok(state.len_tokens - keep_tokens)
    }

    fn sequence_start_token(state: SequenceState, capacity: usize) -> usize {
        if state.len_tokens == capacity {
            state.head_token
        } else if state.head_token >= state.len_tokens {
            state.head_token - state.len_tokens
        } else {
            capacity - (state.len_tokens - state.head_token)
        }
    }

    fn block_intersects_tokens(
        logical_block_index: usize,
        start_token: usize,
        len_tokens: usize,
        config: &MultiSeqKvConfig,
    ) -> bool {
        if len_tokens == 0 {
            return false;
        }

        let block_start = logical_block_index * config.block_size;
        let block_end = block_start + config.block_size;
        let until_wrap = core::cmp::min(len_tokens, config.shape.capacity_tokens - start_token);
        let first_end = start_token + until_wrap;

        if start_token < block_end && block_start < first_end {
            return true;
        }

        let wrapped_len = len_tokens - until_wrap;
        wrapped_len > 0 && block_start < wrapped_len
    }

    fn physical_block_reference_count(&self, physical_block: usize) -> usize {
        let mut references = 0;
        for sid in 0..self.config.max_sequences {
            let table_offset = sid * self.config.max_blocks_per_sequence;
            for i in 0..self.config.max_blocks_per_sequence {
                if self.sequence_block_table[table_offset + i] == physical_block {
                    references += 1;
                }
            }
        }
        references
    }

    pub fn ref_counts_enabled(&self) -> bool {
        self.block_ref_counts.is_some()
    }

    pub fn block_ref_count(&self, physical_block: usize) -> Result<u16, KvCacheError> {
        if physical_block >= self.config.total_physical_blocks {
            return Err(KvCacheError::InvariantViolation);
        }
        if let Some(ref ref_counts) = self.block_ref_counts {
            Ok(ref_counts[physical_block])
        } else {
            Err(KvCacheError::RefCountsUnavailable)
        }
    }

    /// Transactionally shares a block-aligned prefix from a `source` sequence
    /// to an inactive `target` sequence without copying data. The source's
    /// current logical start must also be block-aligned; otherwise
    /// [`KvCacheError::PrefixLengthNotBlockAligned`] is returned.
    pub fn fork_sequence_prefix(
        &mut self,
        source: SequenceId,
        target: SequenceId,
        prefix_tokens: usize,
    ) -> Result<(), KvCacheError> {
        if !self.ref_counts_enabled() {
            return Err(KvCacheError::RefCountsUnavailable);
        }

        let sid = source.0;
        let tid = target.0;

        if sid >= self.config.max_sequences || tid >= self.config.max_sequences {
            return Err(KvCacheError::InvalidSequence);
        }

        if !self.sequence_states[sid].active {
            return Err(KvCacheError::SequenceInactive);
        }

        if self.sequence_states[tid].active {
            return Err(KvCacheError::SequenceAlreadyActive);
        }

        if prefix_tokens > self.sequence_states[sid].len_tokens {
            return Err(KvCacheError::PrefixTooLong);
        }

        if prefix_tokens > self.config.shape.capacity_tokens {
            return Err(KvCacheError::PrefixTooLong);
        }

        if prefix_tokens % self.config.block_size != 0 {
            return Err(KvCacheError::PrefixLengthNotBlockAligned);
        }

        let blocks_to_share = prefix_tokens / self.config.block_size;
        let src_start_token = Self::sequence_start_token(
            self.sequence_states[sid],
            self.config.shape.capacity_tokens,
        );
        if blocks_to_share > 0 && src_start_token % self.config.block_size != 0 {
            return Err(KvCacheError::PrefixLengthNotBlockAligned);
        }
        let src_table_offset = sid * self.config.max_blocks_per_sequence;
        let tgt_table_offset = tid * self.config.max_blocks_per_sequence;

        // Validation pass
        for i in 0..blocks_to_share {
            let logical_token = i * self.config.block_size;
            let absolute_token_src =
                if logical_token >= self.config.shape.capacity_tokens - src_start_token {
                    logical_token - (self.config.shape.capacity_tokens - src_start_token)
                } else {
                    src_start_token + logical_token
                };
            let logical_block_idx = absolute_token_src / self.config.block_size;
            let p_block = self.sequence_block_table[src_table_offset + logical_block_idx];
            if p_block >= self.config.total_physical_blocks {
                return Err(KvCacheError::InvariantViolation);
            }
            if let Some(ref ref_counts) = self.block_ref_counts {
                if ref_counts[p_block] == u16::MAX {
                    return Err(KvCacheError::RefCountOverflow);
                }
            }
        }

        // Mutation pass
        for i in 0..blocks_to_share {
            let logical_token = i * self.config.block_size;
            let absolute_token_src =
                if logical_token >= self.config.shape.capacity_tokens - src_start_token {
                    logical_token - (self.config.shape.capacity_tokens - src_start_token)
                } else {
                    src_start_token + logical_token
                };
            let logical_block_idx_src = absolute_token_src / self.config.block_size;
            let logical_block_idx_tgt = i;
            let p_block = self.sequence_block_table[src_table_offset + logical_block_idx_src];

            self.sequence_block_table[tgt_table_offset + logical_block_idx_tgt] = p_block;
            if let Some(ref mut ref_counts) = self.block_ref_counts {
                ref_counts[p_block] += 1;
            }
        }

        self.sequence_states[tid] = SequenceState {
            active: true,
            len_tokens: prefix_tokens,
            head_token: prefix_tokens % self.config.shape.capacity_tokens,
            block_count: blocks_to_share,
        };

        Ok(())
    }

    pub fn sequence_len(&self, sequence_id: SequenceId) -> Result<usize, KvCacheError> {
        let sid = sequence_id.0;
        if sid >= self.config.max_sequences {
            return Err(KvCacheError::InvalidSequence);
        }
        if !self.sequence_states[sid].active {
            return Err(KvCacheError::SequenceInactive);
        }
        Ok(self.sequence_states[sid].len_tokens)
    }

    pub fn sequence_is_active(&self, sequence_id: SequenceId) -> Result<bool, KvCacheError> {
        if sequence_id.0 >= self.config.max_sequences {
            return Err(KvCacheError::InvalidSequence);
        }
        Ok(self.sequence_states[sequence_id.0].active)
    }

    fn per_token_len(&self) -> usize {
        self.config.shape.layers * self.config.shape.kv_heads * self.config.shape.head_dim
    }

    fn copy_physical_block(
        &mut self,
        source_block: usize,
        destination_block: usize,
    ) -> Result<(), KvCacheError> {
        let source_start = source_block * self.config.block_size;
        let destination_start = destination_block * self.config.block_size;
        let head_dim = self.config.shape.head_dim;

        for layer in 0..self.config.shape.layers {
            for kv_head in 0..self.config.shape.kv_heads {
                for offset in 0..self.config.block_size {
                    let source_range =
                        self.layout
                            .vector_range(layer, kv_head, source_start + offset)?;
                    let destination_range =
                        self.layout
                            .vector_range(layer, kv_head, destination_start + offset)?;
                    for dim in 0..head_dim {
                        self.keys[destination_range.start + dim] =
                            self.keys[source_range.start + dim];
                        self.values[destination_range.start + dim] =
                            self.values[source_range.start + dim];
                    }
                }
            }
        }

        Ok(())
    }

    /// Appends one token, copying a shared destination block to a free physical
    /// block first. The copy includes stale tail slots and leaves every other
    /// sequence's block untouched. If no block is free, the cache is unchanged.
    pub fn push_full_token(
        &mut self,
        sequence_id: SequenceId,
        keys: &[T],
        values: &[T],
    ) -> Result<usize, KvCacheError> {
        let expected_len = self.per_token_len();
        if keys.len() != expected_len || values.len() != expected_len {
            return Err(KvCacheError::TokenShapeMismatch);
        }

        let sid = sequence_id.0;
        if sid >= self.config.max_sequences {
            return Err(KvCacheError::InvalidSequence);
        }
        if !self.sequence_states[sid].active {
            return Err(KvCacheError::SequenceInactive);
        }

        let state = self.sequence_states[sid];
        let capacity = self.config.shape.capacity_tokens;
        if state.len_tokens > capacity
            || state.head_token >= capacity
            || state.block_count > self.config.max_blocks_per_sequence
        {
            return Err(KvCacheError::InvariantViolation);
        }
        let is_full = state.len_tokens == capacity;

        if is_full && self.config.eviction_policy == SequenceEvictionPolicy::StopWhenFull {
            return Err(KvCacheError::SequenceFull);
        }

        let insert_slot = state.head_token;
        let logical_block_index = insert_slot / self.config.block_size;
        let offset_inside_block = insert_slot % self.config.block_size;

        let table_offset = sid * self.config.max_blocks_per_sequence;
        let table_idx = table_offset + logical_block_index;

        let mut physical_block_index = self.sequence_block_table[table_idx];
        let mut allocate_new_block = false;
        let mut copy_on_write_source = None;

        if physical_block_index == usize::MAX {
            if self.free_block_count == 0 {
                return Err(KvCacheError::OutOfPhysicalBlocks);
            }
            allocate_new_block = true;
            physical_block_index = self.free_block_stack[self.free_block_count - 1];
        } else if let Some(ref ref_counts) = self.block_ref_counts {
            if physical_block_index >= self.config.total_physical_blocks {
                return Err(KvCacheError::InvariantViolation);
            }
            if ref_counts[physical_block_index] > 1 {
                if self.free_block_count == 0 {
                    return Err(KvCacheError::OutOfPhysicalBlocks);
                }
                let destination_block = self.free_block_stack[self.free_block_count - 1];
                if destination_block >= self.config.total_physical_blocks
                    || ref_counts[destination_block] != 0
                {
                    return Err(KvCacheError::InvariantViolation);
                }
                copy_on_write_source = Some(physical_block_index);
                physical_block_index = destination_block;
            }
        }

        if physical_block_index >= self.config.total_physical_blocks {
            return Err(KvCacheError::InvariantViolation);
        }

        if let Some(source_block) = copy_on_write_source {
            self.copy_physical_block(source_block, physical_block_index)?;
            self.free_block_count -= 1;
            if let Some(ref mut ref_counts) = self.block_ref_counts {
                ref_counts[source_block] -= 1;
                ref_counts[physical_block_index] = 1;
            }
            self.sequence_block_table[table_idx] = physical_block_index;
        } else if allocate_new_block {
            self.free_block_count -= 1;
            self.sequence_block_table[table_idx] = physical_block_index;
            self.sequence_states[sid].block_count += 1;
            if let Some(ref mut ref_counts) = self.block_ref_counts {
                ref_counts[physical_block_index] = 1;
            }
        }

        let physical_slot = physical_block_index * self.config.block_size + offset_inside_block;
        let head_dim = self.config.shape.head_dim;

        for layer in 0..self.config.shape.layers {
            for kv_head in 0..self.config.shape.kv_heads {
                let input_offset = (layer * self.config.shape.kv_heads + kv_head) * head_dim;
                let input_range = input_offset..(input_offset + head_dim);

                let dest_range = self.layout.vector_range(layer, kv_head, physical_slot)?;

                self.keys[dest_range.clone()].copy_from_slice(&keys[input_range.clone()]);
                self.values[dest_range].copy_from_slice(&values[input_range]);
            }
        }

        let mut next_len = state.len_tokens;
        if next_len < capacity {
            next_len += 1;
        }

        self.sequence_states[sid].len_tokens = next_len;
        self.sequence_states[sid].head_token = (state.head_token + 1) % capacity;

        Ok(next_len - 1)
    }

    fn logical_to_physical_token_slot(
        &self,
        sequence_id: SequenceId,
        logical_token_index: usize,
    ) -> Result<usize, KvCacheError> {
        let sid = sequence_id.0;
        if sid >= self.config.max_sequences {
            return Err(KvCacheError::InvalidSequence);
        }
        if !self.sequence_states[sid].active {
            return Err(KvCacheError::SequenceInactive);
        }

        let state = self.sequence_states[sid];
        if logical_token_index >= state.len_tokens {
            return Err(KvCacheError::TokenOutOfRange);
        }

        let capacity = self.config.shape.capacity_tokens;
        let start_token = Self::sequence_start_token(state, capacity);
        let absolute_token = if logical_token_index >= capacity - start_token {
            logical_token_index - (capacity - start_token)
        } else {
            start_token + logical_token_index
        };

        let logical_block_index = absolute_token / self.config.block_size;
        let offset_inside_block = absolute_token % self.config.block_size;

        let table_offset = sid * self.config.max_blocks_per_sequence;
        let physical_block_index = self.sequence_block_table[table_offset + logical_block_index];

        if physical_block_index == usize::MAX {
            return Err(KvCacheError::BlockOutOfRange);
        }

        Ok(physical_block_index * self.config.block_size + offset_inside_block)
    }

    pub fn get_key(
        &self,
        sequence_id: SequenceId,
        layer: usize,
        kv_head: usize,
        logical_token_index: usize,
    ) -> Result<&[T], KvCacheError> {
        let physical_slot =
            self.logical_to_physical_token_slot(sequence_id, logical_token_index)?;
        let range = self.layout.vector_range(layer, kv_head, physical_slot)?;
        Ok(&self.keys[range])
    }

    pub fn get_value(
        &self,
        sequence_id: SequenceId,
        layer: usize,
        kv_head: usize,
        logical_token_index: usize,
    ) -> Result<&[T], KvCacheError> {
        let physical_slot =
            self.logical_to_physical_token_slot(sequence_id, logical_token_index)?;
        let range = self.layout.vector_range(layer, kv_head, physical_slot)?;
        Ok(&self.values[range])
    }

    /// Validates all internal invariants `O(N^2)`. Useful for Host-side debugging
    /// and smoke testing to ensure no blocks are leaked, double-freed, or incorrectly shared.
    pub fn validate_invariants(&self) -> Result<(), KvCacheError> {
        let mut allocated_blocks = 0;

        // 1. Verify inactive sequences are completely clean.
        // 2. Count actual active references for each sequence.
        for sid in 0..self.config.max_sequences {
            let state = self.sequence_states[sid];
            let table_offset = sid * self.config.max_blocks_per_sequence;

            if !state.active {
                if state.block_count != 0 || state.len_tokens != 0 || state.head_token != 0 {
                    return Err(KvCacheError::InvariantViolation);
                }
                for i in 0..self.config.max_blocks_per_sequence {
                    if self.sequence_block_table[table_offset + i] != usize::MAX {
                        return Err(KvCacheError::InvariantViolation);
                    }
                }
            } else {
                if state.len_tokens > self.config.shape.capacity_tokens {
                    return Err(KvCacheError::InvariantViolation);
                }
                if state.block_count > self.config.max_blocks_per_sequence {
                    return Err(KvCacheError::InvariantViolation);
                }
                if self.config.shape.capacity_tokens > 0
                    && state.head_token >= self.config.shape.capacity_tokens
                {
                    return Err(KvCacheError::InvariantViolation);
                }

                let mut actual_blocks = 0;
                for i in 0..self.config.max_blocks_per_sequence {
                    let p_block = self.sequence_block_table[table_offset + i];
                    let in_current_sequence = Self::block_intersects_tokens(
                        i,
                        Self::sequence_start_token(state, self.config.shape.capacity_tokens),
                        state.len_tokens,
                        &self.config,
                    );
                    if (p_block == usize::MAX) == in_current_sequence {
                        return Err(KvCacheError::InvariantViolation);
                    }
                    if p_block != usize::MAX {
                        if p_block >= self.config.total_physical_blocks {
                            return Err(KvCacheError::InvariantViolation);
                        }
                        actual_blocks += 1;

                        if !self.ref_counts_enabled() {
                            allocated_blocks += 1;
                            // Check duplicate in same sequence or other sequences
                            for other_sid in 0..self.config.max_sequences {
                                let other_offset = other_sid * self.config.max_blocks_per_sequence;
                                for j in 0..self.config.max_blocks_per_sequence {
                                    if sid == other_sid && i == j {
                                        continue;
                                    }
                                    if self.sequence_block_table[other_offset + j] == p_block {
                                        return Err(KvCacheError::InvariantViolation);
                                    }
                                }
                            }
                        }

                        // Check not in free stack
                        for f in 0..self.free_block_count {
                            if self.free_block_stack[f] == p_block {
                                return Err(KvCacheError::InvariantViolation);
                            }
                        }
                    }
                }

                if actual_blocks != state.block_count {
                    return Err(KvCacheError::InvariantViolation);
                }
            }
        }

        if self.ref_counts_enabled() {
            let ref_counts = self.block_ref_counts.as_ref().unwrap();
            for p_block in 0..self.config.total_physical_blocks {
                let mut actual_refs = 0;
                for sid in 0..self.config.max_sequences {
                    let table_offset = sid * self.config.max_blocks_per_sequence;
                    for i in 0..self.config.max_blocks_per_sequence {
                        if self.sequence_block_table[table_offset + i] == p_block {
                            actual_refs += 1;
                        }
                    }
                }
                if actual_refs != ref_counts[p_block] {
                    return Err(KvCacheError::InvariantViolation);
                }
                if ref_counts[p_block] > 0 {
                    allocated_blocks += 1;
                    // Already checked it's not in free stack above, but can also check here
                }
            }
        }

        if self.free_block_count + allocated_blocks != self.config.total_physical_blocks {
            return Err(KvCacheError::InvariantViolation);
        }

        // Check duplicates in free stack
        for i in 0..self.free_block_count {
            let p_block = self.free_block_stack[i];
            if p_block >= self.config.total_physical_blocks {
                return Err(KvCacheError::InvariantViolation);
            }
            for j in (i + 1)..self.free_block_count {
                if self.free_block_stack[j] == p_block {
                    return Err(KvCacheError::InvariantViolation);
                }
            }
        }

        Ok(())
    }

    #[cfg(test)]
    pub fn corrupt_state_for_testing(&mut self, action: u8) {
        match action {
            1 => {
                // duplicate block in a sequence
                if self.sequence_states[0].active && self.sequence_states[0].block_count > 0 {
                    let mut first_valid = usize::MAX;
                    for i in 0..self.config.max_blocks_per_sequence {
                        if self.sequence_block_table[i] != usize::MAX {
                            first_valid = self.sequence_block_table[i];
                            break;
                        }
                    }
                    if first_valid != usize::MAX {
                        for i in 0..self.config.max_blocks_per_sequence {
                            if self.sequence_block_table[i] == usize::MAX {
                                self.sequence_block_table[i] = first_valid;
                                break;
                            }
                        }
                    }
                }
            }
            2 => {
                // duplicate block in free stack
                if self.free_block_count > 0
                    && self.free_block_count < self.config.total_physical_blocks
                {
                    let first = self.free_block_stack[0];
                    self.free_block_stack[self.free_block_count] = first;
                    self.free_block_count += 1;
                }
            }
            3 => {
                // block both owned and free
                if self.free_block_count > 0 && self.sequence_states[0].active {
                    let first_free = self.free_block_stack[0];
                    for i in 0..self.config.max_blocks_per_sequence {
                        if self.sequence_block_table[i] == usize::MAX {
                            self.sequence_block_table[i] = first_free;
                            self.sequence_states[0].block_count += 1;
                            break;
                        }
                    }
                }
            }
            4 => {
                // physical block out of range
                if self.sequence_states[0].active {
                    for i in 0..self.config.max_blocks_per_sequence {
                        if self.sequence_block_table[i] != usize::MAX {
                            self.sequence_block_table[i] = self.config.total_physical_blocks + 100;
                            break;
                        }
                    }
                }
            }
            5 => {
                // bad block count
                if self.sequence_states[0].active {
                    self.sequence_states[0].block_count += 10;
                }
            }
            6 => {
                // len over capacity
                if self.sequence_states[0].active {
                    self.sequence_states[0].len_tokens = self.config.shape.capacity_tokens + 1;
                }
            }
            7 => {
                // bad head token
                if self.sequence_states[0].active {
                    self.sequence_states[0].head_token = self.config.shape.capacity_tokens + 1;
                }
            }
            8 => {
                // bad refcount
                if let Some(ref mut ref_counts) = self.block_ref_counts {
                    ref_counts[0] = ref_counts[0].wrapping_add(1);
                }
            }
            9 => {
                // shared block in free stack
                if let Some(ref mut ref_counts) = self.block_ref_counts {
                    if self.free_block_count < self.config.total_physical_blocks {
                        // find a block that is shared or used
                        let mut used_block = usize::MAX;
                        for i in 0..self.config.total_physical_blocks {
                            if ref_counts[i] > 0 {
                                used_block = i;
                                break;
                            }
                        }
                        if used_block != usize::MAX {
                            self.free_block_stack[self.free_block_count] = used_block;
                            self.free_block_count += 1;
                        }
                    }
                }
            }
            10 => {
                // zero refcount owned block
                if let Some(ref mut ref_counts) = self.block_ref_counts {
                    let mut used_block = usize::MAX;
                    for i in 0..self.config.total_physical_blocks {
                        if ref_counts[i] > 0 {
                            used_block = i;
                            break;
                        }
                    }
                    if used_block != usize::MAX {
                        ref_counts[used_block] = 0;
                    }
                }
            }
            11 => {
                // refcounted free block
                if let Some(ref mut ref_counts) = self.block_ref_counts {
                    if self.free_block_count > 0 {
                        let f = self.free_block_stack[0];
                        ref_counts[f] = 1;
                    }
                }
            }
            12 => {
                // MAX refcount
                if let Some(ref mut ref_counts) = self.block_ref_counts {
                    for i in 0..self.config.total_physical_blocks {
                        if ref_counts[i] > 0 {
                            ref_counts[i] = u16::MAX;
                            break;
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

impl<'a, T: KvElement> MultiSeqKvCache<'a, T> {
    pub fn storage_type(&self) -> KvStorageType {
        T::STORAGE_TYPE
    }

    pub fn bytes_per_element(&self) -> usize {
        T::BYTES_PER_ELEMENT
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::KvShape;

    const TEST_SEQUENCES: usize = 3;
    const TEST_BLOCKS_PER_SEQUENCE: usize = 4;
    const TEST_PHYSICAL_BLOCKS: usize = 6;
    const TEST_TOKEN_ELEMENTS: usize = 2;
    const TEST_KV_ELEMENTS: usize = TEST_PHYSICAL_BLOCKS * 2 * TEST_TOKEN_ELEMENTS;

    struct TestCache {
        keys: [f32; TEST_KV_ELEMENTS],
        values: [f32; TEST_KV_ELEMENTS],
        table: [usize; TEST_SEQUENCES * TEST_BLOCKS_PER_SEQUENCE],
        states: [SequenceState; TEST_SEQUENCES],
        free_stack: [usize; TEST_PHYSICAL_BLOCKS],
        ref_counts: [u16; TEST_PHYSICAL_BLOCKS],
    }

    struct CacheSnapshot {
        keys: [f32; TEST_KV_ELEMENTS],
        values: [f32; TEST_KV_ELEMENTS],
        table: [usize; TEST_SEQUENCES * TEST_BLOCKS_PER_SEQUENCE],
        states: [SequenceState; TEST_SEQUENCES],
        free_stack: [usize; TEST_PHYSICAL_BLOCKS],
        ref_counts: [u16; TEST_PHYSICAL_BLOCKS],
        free_count: usize,
    }

    impl CacheSnapshot {
        fn capture(cache: &MultiSeqKvCache<'_, f32>) -> Self {
            let mut snapshot = Self {
                keys: [0.0; TEST_KV_ELEMENTS],
                values: [0.0; TEST_KV_ELEMENTS],
                table: [0; TEST_SEQUENCES * TEST_BLOCKS_PER_SEQUENCE],
                states: [SequenceState::default(); TEST_SEQUENCES],
                free_stack: [0; TEST_PHYSICAL_BLOCKS],
                ref_counts: [0; TEST_PHYSICAL_BLOCKS],
                free_count: cache.free_physical_blocks(),
            };
            snapshot.keys.copy_from_slice(cache.keys);
            snapshot.values.copy_from_slice(cache.values);
            snapshot.table.copy_from_slice(cache.sequence_block_table);
            snapshot.states.copy_from_slice(cache.sequence_states);
            snapshot.free_stack.copy_from_slice(cache.free_block_stack);
            snapshot
                .ref_counts
                .copy_from_slice(cache.block_ref_counts.as_ref().unwrap());
            snapshot
        }

        fn assert_unchanged(&self, cache: &MultiSeqKvCache<'_, f32>) {
            for (actual, expected) in cache.keys.iter().zip(&self.keys) {
                assert_eq!(actual.to_bits(), expected.to_bits());
            }
            for (actual, expected) in cache.values.iter().zip(&self.values) {
                assert_eq!(actual.to_bits(), expected.to_bits());
            }
            assert_eq!(cache.sequence_block_table, &self.table);
            assert_eq!(cache.sequence_states, &self.states);
            assert_eq!(cache.free_block_stack, &self.free_stack);
            assert_eq!(cache.block_ref_counts.as_ref().unwrap(), &self.ref_counts);
            assert_eq!(cache.free_physical_blocks(), self.free_count);
        }
    }

    impl TestCache {
        fn new() -> Self {
            Self {
                keys: [0.0; TEST_KV_ELEMENTS],
                values: [0.0; TEST_KV_ELEMENTS],
                table: [usize::MAX; TEST_SEQUENCES * TEST_BLOCKS_PER_SEQUENCE],
                states: [SequenceState::default(); TEST_SEQUENCES],
                free_stack: [0; TEST_PHYSICAL_BLOCKS],
                ref_counts: [0; TEST_PHYSICAL_BLOCKS],
            }
        }

        fn cache(
            &mut self,
            with_ref_counts: bool,
            eviction_policy: SequenceEvictionPolicy,
        ) -> MultiSeqKvCache<'_, f32> {
            let config = MultiSeqKvConfig {
                shape: KvShape {
                    layers: 1,
                    kv_heads: 1,
                    head_dim: TEST_TOKEN_ELEMENTS,
                    capacity_tokens: 8,
                },
                block_size: 2,
                max_sequences: TEST_SEQUENCES,
                max_blocks_per_sequence: TEST_BLOCKS_PER_SEQUENCE,
                total_physical_blocks: TEST_PHYSICAL_BLOCKS,
                eviction_policy,
            };
            if with_ref_counts {
                MultiSeqKvCache::new_with_ref_counts(
                    config,
                    &mut self.keys,
                    &mut self.values,
                    &mut self.table,
                    &mut self.states,
                    &mut self.free_stack,
                    &mut self.ref_counts,
                )
            } else {
                MultiSeqKvCache::new(
                    config,
                    &mut self.keys,
                    &mut self.values,
                    &mut self.table,
                    &mut self.states,
                    &mut self.free_stack,
                )
            }
            .unwrap()
        }
    }

    fn push_token(
        cache: &mut MultiSeqKvCache<'_, f32>,
        sequence_id: SequenceId,
        token: usize,
    ) -> Result<usize, KvCacheError> {
        let keys = [token as f32, token as f32 + 0.25];
        let values = [token as f32 + 0.5, token as f32 + 0.75];
        cache.push_full_token(sequence_id, &keys, &values)
    }

    fn push_range(cache: &mut MultiSeqKvCache<'_, f32>, sequence_id: SequenceId, count: usize) {
        for token in 0..count {
            push_token(cache, sequence_id, token).unwrap();
        }
    }

    fn assert_tokens(
        cache: &MultiSeqKvCache<'_, f32>,
        sequence_id: SequenceId,
        expected: &[usize],
    ) {
        for (index, token) in expected.iter().copied().enumerate() {
            assert_eq!(
                cache.get_key(sequence_id, 0, 0, index).unwrap(),
                &[token as f32, token as f32 + 0.25]
            );
            assert_eq!(
                cache.get_value(sequence_id, 0, 0, index).unwrap(),
                &[token as f32 + 0.5, token as f32 + 0.75]
            );
        }
        assert_eq!(
            cache.get_key(sequence_id, 0, 0, expected.len()),
            Err(KvCacheError::TokenOutOfRange)
        );
    }

    const MODEL_CAPACITY_TOKENS: usize = 8;
    const MODEL_RANDOM_STEPS: usize = 512;
    const MODEL_SEEDS: [u64; 4] = [
        0x9e37_79b9_7f4a_7c15,
        0xd1b5_4a32_d192_ed03,
        0x94d0_49bb_1331_11eb,
        0x243f_6a88_85a3_08d3,
    ];

    struct DeterministicPrng(u64);

    impl DeterministicPrng {
        fn new(seed: u64) -> Self {
            assert_ne!(seed, 0);
            Self(seed)
        }

        fn next_u64(&mut self) -> u64 {
            let mut value = self.0;
            value ^= value << 13;
            value ^= value >> 7;
            value ^= value << 17;
            self.0 = value;
            value
        }

        fn next_usize(&mut self, bound: usize) -> usize {
            assert!(bound > 0);
            (self.next_u64() % bound as u64) as usize
        }

        fn next_token(&mut self, serial: usize) -> usize {
            // Each serial occupies a disjoint range, so tokens remain unique
            // while their payloads still depend on the deterministic PRNG.
            1 + serial * 1024 + self.next_usize(1024)
        }
    }

    #[derive(Copy, Clone)]
    struct LogicalSequence {
        active: bool,
        len: usize,
        tokens: [usize; MODEL_CAPACITY_TOKENS],
    }

    impl Default for LogicalSequence {
        fn default() -> Self {
            Self {
                active: false,
                len: 0,
                tokens: [0; MODEL_CAPACITY_TOKENS],
            }
        }
    }

    impl LogicalSequence {
        fn start(&mut self) {
            assert!(!self.active);
            *self = Self::default();
            self.active = true;
        }

        fn push(&mut self, token: usize, policy: SequenceEvictionPolicy) {
            assert!(self.active);
            if self.len == MODEL_CAPACITY_TOKENS {
                assert_eq!(policy, SequenceEvictionPolicy::SlidingWindow);
                for index in 0..MODEL_CAPACITY_TOKENS - 1 {
                    self.tokens[index] = self.tokens[index + 1];
                }
                self.tokens[MODEL_CAPACITY_TOKENS - 1] = token;
            } else {
                self.tokens[self.len] = token;
                self.len += 1;
            }
        }

        fn truncate(&mut self, keep_tokens: usize) {
            assert!(self.active);
            assert!(keep_tokens <= self.len);
            self.len = keep_tokens;
        }

        fn clear(&mut self) {
            assert!(self.active);
            self.len = 0;
        }

        fn end(&mut self) {
            assert!(self.active);
            self.clear();
            self.active = false;
        }

        fn fork(&mut self, source: &Self, prefix_tokens: usize) {
            assert!(!self.active);
            assert!(source.active);
            assert!(prefix_tokens <= source.len);
            *self = Self::default();
            self.active = true;
            self.len = prefix_tokens;
            for index in 0..prefix_tokens {
                self.tokens[index] = source.tokens[index];
            }
        }
    }

    #[derive(Copy, Clone, Default)]
    struct LogicalModel {
        sequences: [LogicalSequence; TEST_SEQUENCES],
    }

    impl LogicalModel {
        fn assert_matches(
            &self,
            cache: &MultiSeqKvCache<'_, f32>,
            policy: SequenceEvictionPolicy,
            seed: u64,
            step: usize,
        ) {
            let context = format_args!("policy={policy:?} seed={seed:#x} step={step}");
            assert_eq!(cache.validate_invariants(), Ok(()), "{context}");
            assert_eq!(
                cache.active_sequences(),
                self.sequences
                    .iter()
                    .filter(|sequence| sequence.active)
                    .count(),
                "{context}"
            );

            for (sid, sequence) in self.sequences.iter().copied().enumerate() {
                let sid_context = format_args!("{context} sid={sid}");
                let state = cache.sequence_states[sid];
                assert_eq!(state.active, sequence.active, "{sid_context}");
                assert_eq!(state.len_tokens, sequence.len, "{sid_context}");
                assert_eq!(
                    cache.sequence_is_active(SequenceId(sid)),
                    Ok(sequence.active),
                    "{sid_context}"
                );

                if !sequence.active {
                    assert_eq!(sequence.len, 0, "{sid_context}");
                    assert_eq!(state, SequenceState::default(), "{sid_context}");
                    assert_eq!(
                        cache.sequence_len(SequenceId(sid)),
                        Err(KvCacheError::SequenceInactive),
                        "{sid_context}"
                    );
                    assert_eq!(
                        cache.get_key(SequenceId(sid), 0, 0, 0),
                        Err(KvCacheError::SequenceInactive),
                        "{sid_context}"
                    );
                    assert_eq!(
                        cache.get_value(SequenceId(sid), 0, 0, 0),
                        Err(KvCacheError::SequenceInactive),
                        "{sid_context}"
                    );
                    continue;
                }

                assert!(sequence.len <= MODEL_CAPACITY_TOKENS, "{sid_context}");
                assert_eq!(
                    cache.sequence_len(SequenceId(sid)),
                    Ok(sequence.len),
                    "{sid_context}"
                );
                for index in 0..sequence.len {
                    let token = sequence.tokens[index];
                    let token_context = format_args!("{sid_context} index={index} token={token}");
                    let expected_keys = [token as f32, token as f32 + 0.25];
                    let expected_values = [token as f32 + 0.5, token as f32 + 0.75];
                    assert_eq!(
                        cache.get_key(SequenceId(sid), 0, 0, index).unwrap(),
                        &expected_keys[..],
                        "{token_context}"
                    );
                    assert_eq!(
                        cache.get_value(SequenceId(sid), 0, 0, index).unwrap(),
                        &expected_values[..],
                        "{token_context}"
                    );
                }
                assert_eq!(
                    cache.get_key(SequenceId(sid), 0, 0, sequence.len),
                    Err(KvCacheError::TokenOutOfRange),
                    "{sid_context}"
                );
                assert_eq!(
                    cache.get_value(SequenceId(sid), 0, 0, sequence.len),
                    Err(KvCacheError::TokenOutOfRange),
                    "{sid_context}"
                );
            }
        }
    }

    #[derive(Debug, Default)]
    struct ModelCoverage {
        starts: usize,
        pushes: usize,
        truncates: usize,
        forks: usize,
        clears: usize,
        ends: usize,
        wraps: usize,
        full_rejections: usize,
        repeated_forks: usize,
        shared_truncates: usize,
        cow_pushes: usize,
        exhaustions: usize,
    }

    #[derive(Copy, Clone)]
    struct ModelContext {
        policy: SequenceEvictionPolicy,
        seed: u64,
        step: usize,
        sid: usize,
    }

    impl core::fmt::Display for ModelContext {
        fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            write!(
                formatter,
                "policy={:?} seed={:#x} step={} sid={}",
                self.policy, self.seed, self.step, self.sid
            )
        }
    }

    struct ModelTest<'a, 'm, 'r> {
        cache: MultiSeqKvCache<'a, f32>,
        model: &'m mut LogicalModel,
        rng: &'r mut DeterministicPrng,
        policy: SequenceEvictionPolicy,
        seed: u64,
        step: usize,
        next_token_serial: usize,
        fork_counts: [usize; TEST_SEQUENCES],
        coverage: ModelCoverage,
    }

    impl<'a, 'm, 'r> ModelTest<'a, 'm, 'r> {
        fn new(
            cache: MultiSeqKvCache<'a, f32>,
            model: &'m mut LogicalModel,
            rng: &'r mut DeterministicPrng,
            policy: SequenceEvictionPolicy,
            seed: u64,
        ) -> Self {
            Self {
                cache,
                model,
                rng,
                policy,
                seed,
                step: 0,
                next_token_serial: 1,
                fork_counts: [0; TEST_SEQUENCES],
                coverage: ModelCoverage::default(),
            }
        }

        fn context(&self, sid: usize) -> ModelContext {
            ModelContext {
                policy: self.policy,
                seed: self.seed,
                step: self.step,
                sid,
            }
        }

        fn check(&self) {
            self.model
                .assert_matches(&self.cache, self.policy, self.seed, self.step);
        }

        fn finish_step(&mut self) {
            self.step += 1;
            self.check();
        }

        fn sequence_has_shared_block(&self, sid: usize) -> bool {
            let offset = sid * self.cache.config.max_blocks_per_sequence;
            for index in 0..self.cache.config.max_blocks_per_sequence {
                let block = self.cache.sequence_block_table[offset + index];
                if block != usize::MAX && self.cache.block_ref_count(block).unwrap() > 1 {
                    return true;
                }
            }
            false
        }

        fn start(&mut self, sid: usize) {
            let context = self.context(sid);
            let active = self.model.sequences[sid].active;
            let snapshot = CacheSnapshot::capture(&self.cache);
            let result = self.cache.start_sequence(SequenceId(sid));
            if active {
                assert_eq!(
                    result,
                    Err(KvCacheError::SequenceAlreadyActive),
                    "{context}"
                );
                snapshot.assert_unchanged(&self.cache);
            } else {
                assert_eq!(result, Ok(()), "{context}");
                self.model.sequences[sid].start();
                self.coverage.starts += 1;
            }
            self.finish_step();
        }

        fn push(&mut self, sid: usize) {
            let context = self.context(sid);
            let active = self.model.sequences[sid].active;
            let old_len = self.model.sequences[sid].len;
            let old_state = self.cache.sequence_states[sid];
            let old_block = if active {
                let table_index = sid * self.cache.config.max_blocks_per_sequence
                    + old_state.head_token / self.cache.config.block_size;
                self.cache.sequence_block_table[table_index]
            } else {
                usize::MAX
            };
            let cow = active
                && old_block != usize::MAX
                && self.cache.block_ref_count(old_block).unwrap() > 1;
            let free_before = self.cache.free_physical_blocks();
            let snapshot = CacheSnapshot::capture(&self.cache);
            let token = self.rng.next_token(self.next_token_serial);
            self.next_token_serial += 1;
            let result = push_token(&mut self.cache, SequenceId(sid), token);

            if !active {
                assert_eq!(result, Err(KvCacheError::SequenceInactive), "{context}");
                snapshot.assert_unchanged(&self.cache);
            } else if old_len == MODEL_CAPACITY_TOKENS
                && self.policy == SequenceEvictionPolicy::StopWhenFull
            {
                assert_eq!(result, Err(KvCacheError::SequenceFull), "{context}");
                snapshot.assert_unchanged(&self.cache);
                self.coverage.full_rejections += 1;
            } else {
                match result {
                    Ok(index) => {
                        let expected_index = if old_len < MODEL_CAPACITY_TOKENS {
                            old_len
                        } else {
                            MODEL_CAPACITY_TOKENS - 1
                        };
                        assert_eq!(index, expected_index, "{context}");
                        if old_len == MODEL_CAPACITY_TOKENS {
                            self.coverage.wraps += 1;
                        }
                        if cow {
                            let table_index = sid * self.cache.config.max_blocks_per_sequence
                                + old_state.head_token / self.cache.config.block_size;
                            assert_ne!(
                                self.cache.sequence_block_table[table_index], old_block,
                                "{context}"
                            );
                            self.coverage.cow_pushes += 1;
                        }
                        self.model.sequences[sid].push(token, self.policy);
                        self.coverage.pushes += 1;
                    }
                    Err(error) => {
                        assert_eq!(error, KvCacheError::OutOfPhysicalBlocks, "{context}");
                        assert_eq!(free_before, 0, "{context}");
                        snapshot.assert_unchanged(&self.cache);
                        self.coverage.exhaustions += 1;
                    }
                }
            }
            self.finish_step();
        }

        fn truncate(&mut self, sid: usize, keep_tokens: usize) {
            let context = self.context(sid);
            let active = self.model.sequences[sid].active;
            let old_len = self.model.sequences[sid].len;
            let shared = active && self.sequence_has_shared_block(sid);
            let snapshot = CacheSnapshot::capture(&self.cache);
            let result = self.cache.truncate_sequence(SequenceId(sid), keep_tokens);
            if !active {
                assert_eq!(result, Err(KvCacheError::SequenceInactive), "{context}");
                snapshot.assert_unchanged(&self.cache);
            } else if keep_tokens > old_len {
                assert_eq!(result, Err(KvCacheError::PrefixTooLong), "{context}");
                snapshot.assert_unchanged(&self.cache);
            } else {
                assert_eq!(result, Ok(old_len - keep_tokens), "{context}");
                self.model.sequences[sid].truncate(keep_tokens);
                self.coverage.truncates += 1;
                if shared {
                    self.coverage.shared_truncates += 1;
                }
            }
            self.finish_step();
        }

        fn fork(&mut self, source: usize, target: usize, prefix_tokens: usize) {
            let context = self.context(source);
            let source_state = self.cache.sequence_states[source];
            let target_active = self.model.sequences[target].active;
            let source_start = MultiSeqKvCache::<f32>::sequence_start_token(
                source_state,
                self.cache.config.shape.capacity_tokens,
            );
            let expected_error = if !source_state.active {
                Some(KvCacheError::SequenceInactive)
            } else if target_active {
                Some(KvCacheError::SequenceAlreadyActive)
            } else if prefix_tokens > source_state.len_tokens {
                Some(KvCacheError::PrefixTooLong)
            } else if prefix_tokens % self.cache.config.block_size != 0 {
                Some(KvCacheError::PrefixLengthNotBlockAligned)
            } else if prefix_tokens > 0 && source_start % self.cache.config.block_size != 0 {
                Some(KvCacheError::PrefixLengthNotBlockAligned)
            } else {
                None
            };
            let snapshot = CacheSnapshot::capture(&self.cache);
            let result = self.cache.fork_sequence_prefix(
                SequenceId(source),
                SequenceId(target),
                prefix_tokens,
            );
            if let Some(expected) = expected_error {
                assert_eq!(result, Err(expected), "{context}");
                snapshot.assert_unchanged(&self.cache);
            } else {
                assert_eq!(result, Ok(()), "{context}");
                let source_sequence = self.model.sequences[source];
                self.model.sequences[target].fork(&source_sequence, prefix_tokens);
                self.coverage.forks += 1;
                self.fork_counts[source] += 1;
                if self.fork_counts[source] > 1 {
                    self.coverage.repeated_forks += 1;
                }
            }
            self.finish_step();
        }

        fn clear(&mut self, sid: usize) {
            let context = self.context(sid);
            let active = self.model.sequences[sid].active;
            let snapshot = CacheSnapshot::capture(&self.cache);
            let result = self.cache.clear_sequence(SequenceId(sid));
            if active {
                assert_eq!(result, Ok(()), "{context}");
                self.model.sequences[sid].clear();
                self.coverage.clears += 1;
            } else {
                assert_eq!(result, Err(KvCacheError::SequenceInactive), "{context}");
                snapshot.assert_unchanged(&self.cache);
            }
            self.finish_step();
        }

        fn end(&mut self, sid: usize) {
            let context = self.context(sid);
            let active = self.model.sequences[sid].active;
            let snapshot = CacheSnapshot::capture(&self.cache);
            let result = self.cache.end_sequence(SequenceId(sid));
            if active {
                assert_eq!(result, Ok(()), "{context}");
                self.model.sequences[sid].end();
                self.coverage.ends += 1;
            } else {
                assert_eq!(result, Err(KvCacheError::SequenceInactive), "{context}");
                snapshot.assert_unchanged(&self.cache);
            }
            self.finish_step();
        }

        fn random_step(&mut self) {
            match self.rng.next_usize(8) {
                0 | 1 | 2 => {
                    let sid = self.rng.next_usize(TEST_SEQUENCES);
                    self.push(sid);
                }
                3 => {
                    let sid = self.rng.next_usize(TEST_SEQUENCES);
                    self.start(sid);
                }
                4 => {
                    let sid = self.rng.next_usize(TEST_SEQUENCES);
                    let keep_tokens = if self.model.sequences[sid].active {
                        self.rng.next_usize(self.model.sequences[sid].len + 2)
                    } else {
                        self.rng.next_usize(MODEL_CAPACITY_TOKENS + 2)
                    };
                    self.truncate(sid, keep_tokens);
                }
                5 => {
                    let source = self.rng.next_usize(TEST_SEQUENCES);
                    let target = self.rng.next_usize(TEST_SEQUENCES);
                    let prefix_tokens = self.rng.next_usize(TEST_BLOCKS_PER_SEQUENCE + 2)
                        * self.cache.config.block_size;
                    self.fork(source, target, prefix_tokens);
                }
                6 => {
                    let sid = self.rng.next_usize(TEST_SEQUENCES);
                    self.clear(sid);
                }
                _ => {
                    let sid = self.rng.next_usize(TEST_SEQUENCES);
                    self.end(sid);
                }
            }
        }

        fn finish(&mut self) {
            for sid in 0..TEST_SEQUENCES {
                let active = self.model.sequences[sid].active;
                if active {
                    self.end(sid);
                }
            }
            self.check();
            assert_eq!(self.cache.active_sequences(), 0);
            assert_eq!(
                self.cache.free_physical_blocks(),
                self.cache.total_physical_blocks()
            );
        }
    }

    fn run_deterministic_model(policy: SequenceEvictionPolicy, seed: u64) -> ModelCoverage {
        let mut host = TestCache::new();
        let cache = host.cache(true, policy);
        let mut model = LogicalModel::default();
        let mut rng = DeterministicPrng::new(seed);
        let mut test = ModelTest::new(cache, &mut model, &mut rng, policy, seed);

        // Directed prologue: repeated forks, truncation of shared blocks, COW,
        // clear/end, a full window, and exhaustion all occur before randomness.
        test.start(0);
        for _ in 0..6 {
            test.push(0);
        }
        test.fork(0, 1, 4);
        test.fork(0, 2, 4);
        test.truncate(0, 3);
        test.truncate(1, 1);
        test.push(1);
        test.truncate(2, 1);
        test.push(2);
        test.clear(1);
        test.end(2);
        test.start(2);
        for _ in 0..8 {
            test.push(2);
        }
        test.push(2);
        test.push(0);
        test.push(0);
        test.clear(0);

        for _ in 0..MODEL_RANDOM_STEPS {
            test.random_step();
        }
        test.finish();
        test.coverage
    }

    fn assert_model_coverage(policy: SequenceEvictionPolicy, coverage: &ModelCoverage) {
        assert!(coverage.starts > 0, "start not exercised");
        assert!(coverage.pushes > 0, "push not exercised");
        assert!(coverage.truncates > 0, "truncate not exercised");
        assert!(coverage.forks >= 2, "repeated forks not exercised");
        assert!(coverage.clears > 0, "clear not exercised");
        assert!(coverage.ends > 0, "end not exercised");
        assert!(coverage.repeated_forks > 0, "repeated fork not recorded");
        assert!(
            coverage.shared_truncates > 0,
            "shared truncate not exercised"
        );
        assert!(coverage.cow_pushes > 0, "COW not exercised");
        assert!(coverage.exhaustions > 0, "exhaustion not exercised");
        match policy {
            SequenceEvictionPolicy::StopWhenFull => {
                assert!(coverage.full_rejections > 0, "full rejection not exercised");
                assert_eq!(coverage.wraps, 0);
            }
            SequenceEvictionPolicy::SlidingWindow => {
                assert!(coverage.wraps > 0, "wrap not exercised");
                assert_eq!(coverage.full_rejections, 0);
            }
        }
    }

    #[test]
    fn deterministic_model_stop_when_full_mixed_operations() {
        for seed in MODEL_SEEDS {
            let coverage = run_deterministic_model(SequenceEvictionPolicy::StopWhenFull, seed);
            assert_model_coverage(SequenceEvictionPolicy::StopWhenFull, &coverage);
        }
    }

    #[test]
    fn deterministic_model_sliding_window_mixed_operations() {
        for seed in MODEL_SEEDS {
            let coverage = run_deterministic_model(SequenceEvictionPolicy::SlidingWindow, seed);
            assert_model_coverage(SequenceEvictionPolicy::SlidingWindow, &coverage);
        }
    }

    fn assert_physical_block_bits(
        cache: &MultiSeqKvCache<'_, f32>,
        physical_block: usize,
        expected_keys: &[f32],
        expected_values: &[f32],
    ) {
        let start = physical_block * cache.config.block_size;
        for layer in 0..cache.config.shape.layers {
            for kv_head in 0..cache.config.shape.kv_heads {
                for offset in 0..cache.config.block_size {
                    let range = cache
                        .layout
                        .vector_range(layer, kv_head, start + offset)
                        .unwrap();
                    for dim in 0..cache.config.shape.head_dim {
                        assert_eq!(
                            cache.keys[range.start + dim].to_bits(),
                            expected_keys[range.start + dim].to_bits()
                        );
                        assert_eq!(
                            cache.values[range.start + dim].to_bits(),
                            expected_values[range.start + dim].to_bits()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn truncate_noop_preserves_state() {
        let mut host = TestCache::new();
        let mut cache = host.cache(true, SequenceEvictionPolicy::StopWhenFull);
        let sid = SequenceId(0);
        cache.start_sequence(sid).unwrap();
        push_range(&mut cache, sid, 5);

        let state = cache.sequence_states[sid.0];
        let mut table = [usize::MAX; TEST_SEQUENCES * TEST_BLOCKS_PER_SEQUENCE];
        table.copy_from_slice(cache.sequence_block_table);
        let mut free_stack = [0; TEST_PHYSICAL_BLOCKS];
        free_stack.copy_from_slice(cache.free_block_stack);
        let free_count = cache.free_physical_blocks();
        let mut refs = [0; TEST_PHYSICAL_BLOCKS];
        for (block, count) in refs.iter_mut().enumerate() {
            *count = cache.block_ref_count(block).unwrap();
        }

        assert_eq!(cache.truncate_sequence(sid, 5), Ok(0));
        assert_eq!(cache.sequence_states[sid.0], state);
        assert_eq!(&cache.sequence_block_table[..], &table);
        assert_eq!(&cache.free_block_stack[..], &free_stack);
        assert_eq!(cache.free_physical_blocks(), free_count);
        for (block, expected) in refs.iter().copied().enumerate() {
            assert_eq!(cache.block_ref_count(block), Ok(expected));
        }
        cache.validate_invariants().unwrap();
    }

    #[test]
    fn truncate_zero_clears_but_keeps_active_without_ref_counts() {
        let mut host = TestCache::new();
        let mut cache = host.cache(false, SequenceEvictionPolicy::StopWhenFull);
        let sid = SequenceId(0);
        cache.start_sequence(sid).unwrap();
        push_range(&mut cache, sid, 5);
        assert_eq!(cache.free_physical_blocks(), 3);

        assert_eq!(cache.truncate_sequence(sid, 0), Ok(5));
        assert_eq!(cache.sequence_len(sid), Ok(0));
        assert!(cache.sequence_is_active(sid).unwrap());
        assert_eq!(cache.free_physical_blocks(), TEST_PHYSICAL_BLOCKS);
        cache.validate_invariants().unwrap();

        assert_eq!(push_token(&mut cache, sid, 9), Ok(0));
        assert_tokens(&cache, sid, &[9]);
        assert_eq!(cache.free_physical_blocks(), 5);
        cache.validate_invariants().unwrap();
    }

    #[test]
    fn truncate_partial_block_preserves_prefix_and_append() {
        let mut host = TestCache::new();
        let mut cache = host.cache(false, SequenceEvictionPolicy::StopWhenFull);
        let sid = SequenceId(0);
        cache.start_sequence(sid).unwrap();
        push_range(&mut cache, sid, 5);

        assert_eq!(cache.truncate_sequence(sid, 3), Ok(2));
        assert_eq!(cache.sequence_len(sid), Ok(3));
        assert_eq!(cache.free_physical_blocks(), 4);
        assert_ne!(cache.sequence_block_table[0], usize::MAX);
        assert_ne!(cache.sequence_block_table[1], usize::MAX);
        assert_eq!(cache.sequence_block_table[2], usize::MAX);
        assert_tokens(&cache, sid, &[0, 1, 2]);
        cache.validate_invariants().unwrap();

        assert_eq!(push_token(&mut cache, sid, 9), Ok(3));
        assert_tokens(&cache, sid, &[0, 1, 2, 9]);
        assert_eq!(cache.free_physical_blocks(), 4);
        cache.validate_invariants().unwrap();

        assert_eq!(push_token(&mut cache, sid, 10), Ok(4));
        assert_tokens(&cache, sid, &[0, 1, 2, 9, 10]);
        assert_eq!(cache.free_physical_blocks(), 3);
        cache.validate_invariants().unwrap();
    }

    #[test]
    fn truncate_block_boundary_releases_exact_blocks() {
        let mut host = TestCache::new();
        let mut cache = host.cache(false, SequenceEvictionPolicy::StopWhenFull);
        let sid = SequenceId(0);
        cache.start_sequence(sid).unwrap();
        push_range(&mut cache, sid, 6);

        assert_eq!(cache.truncate_sequence(sid, 4), Ok(2));
        assert_eq!(cache.free_physical_blocks(), 4);
        assert_ne!(cache.sequence_block_table[0], usize::MAX);
        assert_ne!(cache.sequence_block_table[1], usize::MAX);
        assert_eq!(cache.sequence_block_table[2], usize::MAX);
        assert_tokens(&cache, sid, &[0, 1, 2, 3]);
        cache.validate_invariants().unwrap();
    }

    #[test]
    fn truncate_rejects_invalid_inputs_without_mutation() {
        let mut host = TestCache::new();
        let mut cache = host.cache(false, SequenceEvictionPolicy::StopWhenFull);
        let sid = SequenceId(0);
        cache.start_sequence(sid).unwrap();
        push_range(&mut cache, sid, 5);
        let state = cache.sequence_states[sid.0];
        let mut table = [usize::MAX; TEST_SEQUENCES * TEST_BLOCKS_PER_SEQUENCE];
        table.copy_from_slice(cache.sequence_block_table);
        let free_count = cache.free_physical_blocks();

        assert_eq!(
            cache.truncate_sequence(SequenceId(TEST_SEQUENCES), 0),
            Err(KvCacheError::InvalidSequence)
        );
        assert_eq!(
            cache.truncate_sequence(SequenceId(1), 0),
            Err(KvCacheError::SequenceInactive)
        );
        assert_eq!(
            cache.truncate_sequence(sid, 9),
            Err(KvCacheError::PrefixTooLong)
        );
        assert_eq!(cache.sequence_states[sid.0], state);
        assert_eq!(&cache.sequence_block_table[..], &table);
        assert_eq!(cache.free_physical_blocks(), free_count);
        cache.validate_invariants().unwrap();
    }

    #[test]
    fn truncate_shared_blocks_preserves_fork_isolation() {
        let mut host = TestCache::new();
        let mut cache = host.cache(true, SequenceEvictionPolicy::StopWhenFull);
        let source = SequenceId(0);
        let target = SequenceId(1);
        cache.start_sequence(source).unwrap();
        push_range(&mut cache, source, 6);
        cache.fork_sequence_prefix(source, target, 4).unwrap();

        let shared_first = cache.sequence_block_table[0];
        let shared_second = cache.sequence_block_table[1];
        let source_only = cache.sequence_block_table[2];
        assert_eq!(cache.block_ref_count(shared_first), Ok(2));
        assert_eq!(cache.block_ref_count(shared_second), Ok(2));
        assert_eq!(cache.block_ref_count(source_only), Ok(1));

        assert_eq!(cache.truncate_sequence(source, 2), Ok(4));
        assert_eq!(cache.block_ref_count(shared_first), Ok(2));
        assert_eq!(cache.block_ref_count(shared_second), Ok(1));
        assert_eq!(cache.block_ref_count(source_only), Ok(0));
        assert_eq!(cache.free_physical_blocks(), 4);
        assert_tokens(&cache, source, &[0, 1]);
        assert_tokens(&cache, target, &[0, 1, 2, 3]);
        cache.validate_invariants().unwrap();

        assert_eq!(cache.truncate_sequence(target, 1), Ok(3));
        assert_eq!(cache.block_ref_count(shared_first), Ok(2));
        assert_eq!(cache.block_ref_count(shared_second), Ok(0));
        assert_eq!(cache.free_physical_blocks(), 5);
        let source_snapshot = CacheSnapshot::capture(&cache);
        let target_block_before = cache.sequence_block_table[TEST_BLOCKS_PER_SEQUENCE];
        let free_before = cache.free_physical_blocks();

        assert_eq!(push_token(&mut cache, target, 8), Ok(1));
        let target_block_after = cache.sequence_block_table[TEST_BLOCKS_PER_SEQUENCE];
        assert_ne!(target_block_after, target_block_before);
        assert_eq!(cache.block_ref_count(target_block_before), Ok(1));
        assert_eq!(cache.block_ref_count(target_block_after), Ok(1));
        assert_eq!(cache.free_physical_blocks(), free_before - 1);
        assert_eq!(cache.sequence_states[target.0].block_count, 1);
        assert_physical_block_bits(
            &cache,
            target_block_before,
            &source_snapshot.keys,
            &source_snapshot.values,
        );
        assert_tokens(&cache, source, &[0, 1]);
        assert_tokens(&cache, target, &[0, 8]);
        cache.validate_invariants().unwrap();

        cache.end_sequence(source).unwrap();
        cache.end_sequence(target).unwrap();
        assert_eq!(cache.free_physical_blocks(), TEST_PHYSICAL_BLOCKS);
        cache.validate_invariants().unwrap();
    }

    fn multi_layer_token(token: usize) -> ([f32; 8], [f32; 8]) {
        let mut keys = [0.0; 8];
        let mut values = [0.0; 8];
        for layer in 0..2 {
            for kv_head in 0..2 {
                for dim in 0..2 {
                    let index = (layer * 2 + kv_head) * 2 + dim;
                    keys[index] = token as f32 * 100.0
                        + layer as f32 * 10.0
                        + kv_head as f32 * 2.0
                        + dim as f32
                        + 0.25;
                    values[index] = keys[index] + 0.5;
                }
            }
        }
        (keys, values)
    }

    #[test]
    fn cow_refcount_transitions_preserve_block_count() {
        let mut host = TestCache::new();
        let mut cache = host.cache(true, SequenceEvictionPolicy::StopWhenFull);
        let source = SequenceId(0);
        let target = SequenceId(1);
        cache.start_sequence(source).unwrap();
        push_range(&mut cache, source, 3);
        cache.fork_sequence_prefix(source, target, 2).unwrap();

        let shared_block = cache.sequence_block_table[0];
        let source_only_block = cache.sequence_block_table[1];
        let snapshot = CacheSnapshot::capture(&cache);
        assert_eq!(cache.truncate_sequence(target, 1), Ok(1));
        assert_eq!(push_token(&mut cache, target, 8), Ok(1));

        let private_block = cache.sequence_block_table[TEST_BLOCKS_PER_SEQUENCE];
        assert_ne!(private_block, shared_block);
        assert_eq!(cache.block_ref_count(shared_block), Ok(1));
        assert_eq!(cache.block_ref_count(source_only_block), Ok(1));
        assert_eq!(cache.block_ref_count(private_block), Ok(1));
        assert_eq!(cache.free_physical_blocks(), 3);
        assert_eq!(cache.sequence_states[target.0].block_count, 1);
        assert_physical_block_bits(&cache, shared_block, &snapshot.keys, &snapshot.values);
        assert_tokens(&cache, source, &[0, 1, 2]);
        assert_tokens(&cache, target, &[0, 8]);

        assert_eq!(cache.truncate_sequence(target, 1), Ok(1));
        assert_eq!(push_token(&mut cache, target, 9), Ok(1));
        assert_eq!(
            cache.sequence_block_table[TEST_BLOCKS_PER_SEQUENCE],
            private_block
        );
        assert_eq!(cache.block_ref_count(private_block), Ok(1));
        assert_eq!(cache.free_physical_blocks(), 3);
        assert_eq!(cache.sequence_states[target.0].block_count, 1);
        assert_tokens(&cache, target, &[0, 9]);

        assert_eq!(push_token(&mut cache, target, 10), Ok(2));
        assert_eq!(cache.free_physical_blocks(), 2);
        assert_eq!(cache.sequence_states[target.0].block_count, 2);
        assert_eq!(cache.block_ref_count(private_block), Ok(1));
        cache.validate_invariants().unwrap();

        cache.end_sequence(source).unwrap();
        cache.end_sequence(target).unwrap();
        assert_eq!(cache.free_physical_blocks(), TEST_PHYSICAL_BLOCKS);
        cache.validate_invariants().unwrap();
    }

    #[test]
    fn cow_no_free_block_is_atomic() {
        let mut host = TestCache::new();
        let mut cache = host.cache(true, SequenceEvictionPolicy::StopWhenFull);
        let source = SequenceId(0);
        let target = SequenceId(1);
        let other = SequenceId(2);
        cache.start_sequence(source).unwrap();
        push_range(&mut cache, source, 8);
        cache.fork_sequence_prefix(source, target, 4).unwrap();
        cache.start_sequence(other).unwrap();
        push_range(&mut cache, other, 4);
        assert_eq!(cache.free_physical_blocks(), 0);

        assert_eq!(cache.truncate_sequence(target, 3), Ok(1));
        let snapshot = CacheSnapshot::capture(&cache);
        assert_eq!(
            push_token(&mut cache, target, 8),
            Err(KvCacheError::OutOfPhysicalBlocks)
        );
        snapshot.assert_unchanged(&cache);
        assert_tokens(&cache, source, &[0, 1, 2, 3, 4, 5, 6, 7]);
        assert_tokens(&cache, target, &[0, 1, 2]);
        assert_tokens(&cache, other, &[0, 1, 2, 3]);
        cache.validate_invariants().unwrap();
    }

    #[test]
    fn cow_repeated_forks_isolate_each_sequence() {
        let mut host = TestCache::new();
        let mut cache = host.cache(true, SequenceEvictionPolicy::StopWhenFull);
        let source = SequenceId(0);
        let first = SequenceId(1);
        let second = SequenceId(2);
        cache.start_sequence(source).unwrap();
        push_range(&mut cache, source, 2);
        cache.fork_sequence_prefix(source, first, 2).unwrap();
        cache.fork_sequence_prefix(source, second, 2).unwrap();

        let shared_block = cache.sequence_block_table[0];
        let snapshot = CacheSnapshot::capture(&cache);
        assert_eq!(cache.block_ref_count(shared_block), Ok(3));
        assert_eq!(cache.truncate_sequence(first, 1), Ok(1));
        assert_eq!(push_token(&mut cache, first, 10), Ok(1));
        let first_private = cache.sequence_block_table[TEST_BLOCKS_PER_SEQUENCE];
        assert_eq!(cache.block_ref_count(shared_block), Ok(2));
        assert_eq!(cache.block_ref_count(first_private), Ok(1));
        assert_physical_block_bits(&cache, shared_block, &snapshot.keys, &snapshot.values);

        assert_eq!(cache.truncate_sequence(second, 1), Ok(1));
        assert_eq!(push_token(&mut cache, second, 20), Ok(1));
        let second_private = cache.sequence_block_table[2 * TEST_BLOCKS_PER_SEQUENCE];
        assert_ne!(first_private, second_private);
        assert_ne!(second_private, shared_block);
        assert_eq!(cache.block_ref_count(shared_block), Ok(1));
        assert_eq!(cache.block_ref_count(first_private), Ok(1));
        assert_eq!(cache.block_ref_count(second_private), Ok(1));
        assert_eq!(cache.free_physical_blocks(), 3);
        assert_physical_block_bits(&cache, shared_block, &snapshot.keys, &snapshot.values);
        assert_tokens(&cache, source, &[0, 1]);
        assert_tokens(&cache, first, &[0, 10]);
        assert_tokens(&cache, second, &[0, 20]);
        cache.validate_invariants().unwrap();

        cache.end_sequence(first).unwrap();
        cache.end_sequence(second).unwrap();
        cache.end_sequence(source).unwrap();
        assert_eq!(cache.free_physical_blocks(), TEST_PHYSICAL_BLOCKS);
        cache.validate_invariants().unwrap();
    }

    #[test]
    fn cow_wrapped_sliding_window_preserves_source() {
        let mut host = TestCache::new();
        let mut cache = host.cache(true, SequenceEvictionPolicy::SlidingWindow);
        let source = SequenceId(0);
        let target = SequenceId(1);
        cache.start_sequence(source).unwrap();
        push_range(&mut cache, source, 10);
        assert_tokens(&cache, source, &[2, 3, 4, 5, 6, 7, 8, 9]);
        cache.fork_sequence_prefix(source, target, 8).unwrap();

        let shared_block = cache.sequence_block_table[TEST_BLOCKS_PER_SEQUENCE];
        let snapshot = CacheSnapshot::capture(&cache);
        assert_eq!(cache.block_ref_count(shared_block), Ok(2));
        assert_eq!(cache.free_physical_blocks(), 2);
        assert_eq!(push_token(&mut cache, target, 10), Ok(7));

        let private_block = cache.sequence_block_table[TEST_BLOCKS_PER_SEQUENCE];
        assert_ne!(private_block, shared_block);
        assert_eq!(cache.block_ref_count(shared_block), Ok(1));
        assert_eq!(cache.block_ref_count(private_block), Ok(1));
        assert_eq!(cache.free_physical_blocks(), 1);
        assert_eq!(cache.sequence_states[target.0].block_count, 4);
        assert_physical_block_bits(&cache, shared_block, &snapshot.keys, &snapshot.values);
        assert_tokens(&cache, source, &[2, 3, 4, 5, 6, 7, 8, 9]);
        assert_tokens(&cache, target, &[3, 4, 5, 6, 7, 8, 9, 10]);
        cache.validate_invariants().unwrap();

        cache.end_sequence(source).unwrap();
        cache.end_sequence(target).unwrap();
        assert_eq!(cache.free_physical_blocks(), TEST_PHYSICAL_BLOCKS);
        cache.validate_invariants().unwrap();
    }

    #[test]
    fn cow_append_after_truncate_copies_full_shared_block() {
        let mut keys = [0.0; 128];
        let mut values = [0.0; 128];
        let mut table = [usize::MAX; 4];
        let mut states = [SequenceState::default(); 2];
        let mut free_stack = [0; 4];
        let mut ref_counts = [0; 4];
        let config = MultiSeqKvConfig {
            shape: KvShape {
                layers: 2,
                kv_heads: 2,
                head_dim: 2,
                capacity_tokens: 8,
            },
            block_size: 4,
            max_sequences: 2,
            max_blocks_per_sequence: 2,
            total_physical_blocks: 4,
            eviction_policy: SequenceEvictionPolicy::StopWhenFull,
        };
        let mut cache = MultiSeqKvCache::new_with_ref_counts(
            config,
            &mut keys,
            &mut values,
            &mut table,
            &mut states,
            &mut free_stack,
            &mut ref_counts,
        )
        .unwrap();
        let source = SequenceId(0);
        let target = SequenceId(1);
        cache.start_sequence(source).unwrap();
        for token in 0..6 {
            let (token_keys, token_values) = multi_layer_token(token);
            cache
                .push_full_token(source, &token_keys, &token_values)
                .unwrap();
        }
        cache.fork_sequence_prefix(source, target, 4).unwrap();

        let shared_block = cache.sequence_block_table[0];
        let source_only_block = cache.sequence_block_table[1];
        let mut keys_before = [0.0; 128];
        let mut values_before = [0.0; 128];
        keys_before.copy_from_slice(cache.keys);
        values_before.copy_from_slice(cache.values);
        assert_eq!(cache.truncate_sequence(target, 1), Ok(3));
        assert_eq!(cache.free_physical_blocks(), 2);

        let (token_keys, token_values) = multi_layer_token(8);
        assert_eq!(
            cache.push_full_token(target, &token_keys, &token_values),
            Ok(1)
        );
        let private_block = cache.sequence_block_table[2];
        assert_ne!(private_block, shared_block);
        assert_eq!(cache.block_ref_count(shared_block), Ok(1));
        assert_eq!(cache.block_ref_count(private_block), Ok(1));
        assert_eq!(cache.free_physical_blocks(), 1);
        assert_eq!(cache.sequence_states[target.0].block_count, 1);
        assert_physical_block_bits(&cache, shared_block, &keys_before, &values_before);
        assert_physical_block_bits(&cache, source_only_block, &keys_before, &values_before);

        for layer in 0..2 {
            for kv_head in 0..2 {
                for offset in [0, 2, 3] {
                    let range = cache
                        .layout
                        .vector_range(layer, kv_head, private_block * 4 + offset)
                        .unwrap();
                    let source_range = cache
                        .layout
                        .vector_range(layer, kv_head, shared_block * 4 + offset)
                        .unwrap();
                    for dim in 0..2 {
                        assert_eq!(
                            cache.keys[range.start + dim].to_bits(),
                            keys_before[source_range.start + dim].to_bits()
                        );
                        assert_eq!(
                            cache.values[range.start + dim].to_bits(),
                            values_before[source_range.start + dim].to_bits()
                        );
                    }
                }
                for (index, token) in [0, 8].into_iter().enumerate() {
                    let (expected_keys, expected_values) = multi_layer_token(token);
                    let input_offset = (layer * 2 + kv_head) * 2;
                    assert_eq!(
                        cache.get_key(target, layer, kv_head, index).unwrap(),
                        &expected_keys[input_offset..input_offset + 2]
                    );
                    assert_eq!(
                        cache.get_value(target, layer, kv_head, index).unwrap(),
                        &expected_values[input_offset..input_offset + 2]
                    );
                }
            }
        }
        for (index, token) in (0..6).enumerate() {
            let (expected_keys, _) = multi_layer_token(token);
            assert_eq!(
                cache.get_key(source, 0, 0, index).unwrap(),
                &expected_keys[0..2]
            );
        }
        cache.validate_invariants().unwrap();

        cache.end_sequence(source).unwrap();
        cache.end_sequence(target).unwrap();
        assert_eq!(cache.free_physical_blocks(), 4);
        cache.validate_invariants().unwrap();
    }

    #[test]
    fn truncate_sliding_window_wrapped_prefix() {
        let mut host = TestCache::new();
        let mut cache = host.cache(false, SequenceEvictionPolicy::SlidingWindow);
        let sid = SequenceId(0);
        cache.start_sequence(sid).unwrap();
        push_range(&mut cache, sid, 10);
        assert_tokens(&cache, sid, &[2, 3, 4, 5, 6, 7, 8, 9]);

        assert_eq!(cache.truncate_sequence(sid, 5), Ok(3));
        assert_eq!(cache.free_physical_blocks(), 3);
        assert_tokens(&cache, sid, &[2, 3, 4, 5, 6]);
        cache.validate_invariants().unwrap();

        assert_eq!(push_token(&mut cache, sid, 10), Ok(5));
        assert_tokens(&cache, sid, &[2, 3, 4, 5, 6, 10]);
        cache.validate_invariants().unwrap();

        assert_eq!(cache.truncate_sequence(sid, 2), Ok(4));
        assert_eq!(cache.free_physical_blocks(), 5);
        assert_tokens(&cache, sid, &[2, 3]);
        cache.validate_invariants().unwrap();
    }

    #[test]
    fn truncate_unaligned_wrapped_source_rejects_fork() {
        let mut host = TestCache::new();
        let mut cache = host.cache(true, SequenceEvictionPolicy::SlidingWindow);
        let source = SequenceId(0);
        let target = SequenceId(1);
        cache.start_sequence(source).unwrap();
        push_range(&mut cache, source, 9);
        assert_tokens(&cache, source, &[1, 2, 3, 4, 5, 6, 7, 8]);

        assert_eq!(cache.truncate_sequence(source, 3), Ok(5));
        assert_tokens(&cache, source, &[1, 2, 3]);
        assert_eq!(
            cache.fork_sequence_prefix(source, target, 2),
            Err(KvCacheError::PrefixLengthNotBlockAligned)
        );
        assert!(!cache.sequence_is_active(target).unwrap());
        cache.validate_invariants().unwrap();
    }

    #[test]
    fn truncate_all_prefixes_maintains_invariants_with_ref_counts() {
        let mut host = TestCache::new();
        let mut cache = host.cache(true, SequenceEvictionPolicy::StopWhenFull);
        let sid = SequenceId(0);
        cache.start_sequence(sid).unwrap();
        push_range(&mut cache, sid, 8);

        for keep in (0..=8).rev() {
            let expected_removed = cache.sequence_len(sid).unwrap() - keep;
            assert_eq!(cache.truncate_sequence(sid, keep), Ok(expected_removed));
            assert_eq!(cache.sequence_len(sid), Ok(keep));
            let expected_blocks = (keep + 1) / 2;
            assert_eq!(
                cache.free_physical_blocks(),
                TEST_PHYSICAL_BLOCKS - expected_blocks
            );
            assert_eq!(cache.sequence_states[sid.0].block_count, expected_blocks);
            for block in 0..expected_blocks {
                assert_ne!(cache.sequence_block_table[block], usize::MAX);
            }
            for block in expected_blocks..TEST_BLOCKS_PER_SEQUENCE {
                assert_eq!(cache.sequence_block_table[block], usize::MAX);
            }
            cache.validate_invariants().unwrap();
        }
    }
}
