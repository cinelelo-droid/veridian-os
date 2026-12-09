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

        // Checked: validate() only rejects zero fields, so a hostile shape
        // (e.g. layers=usize::MAX) must refuse here instead of panicking.
        let per_token_len = config
            .shape
            .layers
            .checked_mul(config.shape.kv_heads)
            .and_then(|x| x.checked_mul(config.shape.head_dim))
            .ok_or(KvCacheError::MemoryPlanOverflow)?;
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
        let sid = sequence_id.0;
        if sid >= self.config.max_sequences {
            return Err(KvCacheError::InvalidSequence);
        }
        if !self.sequence_states[sid].active {
            return Err(KvCacheError::SequenceInactive);
        }

        let block_count = self.sequence_states[sid].block_count;
        let table_offset = sid * self.config.max_blocks_per_sequence;

        for i in 0..block_count {
            let p_block = self.sequence_block_table[table_offset + i];
            if p_block != usize::MAX {
                let mut return_to_pool = true;
                if let Some(ref mut ref_counts) = self.block_ref_counts {
                    if ref_counts[p_block] > 0 {
                        ref_counts[p_block] -= 1;
                    }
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
        }

        self.sequence_states[sid].len_tokens = 0;
        self.sequence_states[sid].head_token = 0;
        self.sequence_states[sid].block_count = 0;

        Ok(())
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
    /// to an inactive `target` sequence without copying data.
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
        let src_table_offset = sid * self.config.max_blocks_per_sequence;
        let tgt_table_offset = tid * self.config.max_blocks_per_sequence;

        let src_is_full = self.sequence_states[sid].len_tokens == self.config.shape.capacity_tokens;
        let src_head = self.sequence_states[sid].head_token;

        // A full (wrapped) source whose head sits mid-block has its logical
        // prefix starting mid-block; whole-block sharing would then expose
        // the wrong tokens to the target. Refuse instead of corrupting.
        if prefix_tokens > 0 && src_is_full && src_head % self.config.block_size != 0 {
            return Err(KvCacheError::PrefixLengthNotBlockAligned);
        }

        // Validation pass
        for i in 0..blocks_to_share {
            let logical_token = i * self.config.block_size;
            let absolute_token_src = if src_is_full {
                (src_head + logical_token) % self.config.shape.capacity_tokens
            } else {
                logical_token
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
            let absolute_token_src = if src_is_full {
                (src_head + logical_token) % self.config.shape.capacity_tokens
            } else {
                logical_token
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
        let is_full = state.len_tokens == self.config.shape.capacity_tokens;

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

        if physical_block_index == usize::MAX {
            if self.free_block_count == 0 {
                return Err(KvCacheError::OutOfPhysicalBlocks);
            }
            allocate_new_block = true;
            physical_block_index = self.free_block_stack[self.free_block_count - 1];
        } else if let Some(ref ref_counts) = self.block_ref_counts {
            // Existing physical block: check if it's shared.
            if ref_counts[physical_block_index] > 1 {
                return Err(KvCacheError::SharedBlockWrite);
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
        if next_len < self.config.shape.capacity_tokens {
            next_len += 1;
        }

        if allocate_new_block {
            self.free_block_count -= 1;
            self.sequence_block_table[table_idx] = physical_block_index;
            self.sequence_states[sid].block_count += 1;
            if let Some(ref mut ref_counts) = self.block_ref_counts {
                ref_counts[physical_block_index] = 1;
            }
        }

        self.sequence_states[sid].len_tokens = next_len;
        self.sequence_states[sid].head_token =
            (state.head_token + 1) % self.config.shape.capacity_tokens;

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

        let absolute_token = if state.len_tokens == self.config.shape.capacity_tokens {
            (state.head_token + logical_token_index) % self.config.shape.capacity_tokens
        } else {
            logical_token_index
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
