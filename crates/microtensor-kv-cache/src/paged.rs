use crate::error::KvCacheError;
use crate::layout::{KvLayout, KvShape};
use crate::planner::KvStorageType;
use crate::storage::KvElement;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum BlockEvictionPolicy {
    StopWhenFull,
    SlidingWindow,
}

/// A block-based Key-Value cache that pre-allocates memory and maps tokens
/// through a logical-to-physical block table.
///
/// `block_table` is currently a write-once identity map by design
/// (F-KVCACHE-1-9): the host passes one arena covering exactly
/// `capacity_tokens`, so logical block `i` is physical block `i` and
/// no remap/relocate API exists. The indirection is kept — every read
/// and write resolves through it — as the declared seam where a future
/// remap lands without changing the lookup path.
#[derive(Debug)]
pub struct BlockKvCache<'a, T> {
    layout: KvLayout,
    block_size: usize,
    keys: &'a mut [T],
    values: &'a mut [T],
    block_table: &'a mut [usize],
    len_tokens: usize,
    head_token: usize,
    /// Absolute index the next completed token gets — the same
    /// monotonic, eviction-safe position contract `RingKvCache`
    /// carries for RoPE consumers (F-KVCACHE-1-6). Checked at the
    /// usize::MAX horizon: the completing push refuses
    /// `InvariantViolation` rather than wrapping.
    pos_head: usize,
    eviction_policy: BlockEvictionPolicy,
}

impl<'a, T: Copy + Default> BlockKvCache<'a, T> {
    pub fn new(
        shape: KvShape,
        block_size: usize,
        keys: &'a mut [T],
        values: &'a mut [T],
        block_table: &'a mut [usize],
    ) -> Result<Self, KvCacheError> {
        Self::new_with_policy(
            shape,
            block_size,
            keys,
            values,
            block_table,
            BlockEvictionPolicy::StopWhenFull,
        )
    }

    pub fn new_with_policy(
        shape: KvShape,
        block_size: usize,
        keys: &'a mut [T],
        values: &'a mut [T],
        block_table: &'a mut [usize],
        eviction_policy: BlockEvictionPolicy,
    ) -> Result<Self, KvCacheError> {
        if block_size == 0 || shape.capacity_tokens % block_size != 0 {
            return Err(KvCacheError::InvalidShape);
        }
        let layout = KvLayout::new(shape)?;
        let req = KvLayout::required_len(shape)?;
        if keys.len() < req || values.len() < req {
            return Err(KvCacheError::BufferTooSmall);
        }
        let block_count = shape.capacity_tokens / block_size;
        if block_table.len() < block_count {
            return Err(KvCacheError::BlockTableTooSmall);
        }

        for i in 0..block_count {
            block_table[i] = i;
        }

        Ok(Self {
            layout,
            block_size,
            keys,
            values,
            block_table,
            len_tokens: 0,
            head_token: 0,
            pos_head: 0,
            eviction_policy,
        })
    }

    pub fn eviction_policy(&self) -> BlockEvictionPolicy {
        self.eviction_policy
    }

    pub fn capacity_tokens(&self) -> usize {
        self.layout.shape.capacity_tokens
    }

    pub fn block_size(&self) -> usize {
        self.block_size
    }

    pub fn block_count(&self) -> usize {
        self.capacity_tokens() / self.block_size
    }

    /// Occupancy count — saturating: it stops at `capacity_tokens`
    /// once the ring is full while `head_token` keeps wrapping. It is
    /// NEVER an absolute sequence index: wrap-allowed callers must not
    /// derive `pos` from this — the eviction-safe position is
    /// [`Self::pos_head`].
    pub fn len_tokens(&self) -> usize {
        self.len_tokens
    }

    /// Absolute sequence index the next completed token gets — the
    /// monotonic position `len_tokens` can't provide under wrap
    /// (F-KVCACHE-1-6, same contract as `RingKvCache::pos_head`).
    pub fn pos_head(&self) -> usize {
        self.pos_head
    }

    pub fn is_empty(&self) -> bool {
        self.len_tokens == 0
    }

    pub fn is_full(&self) -> bool {
        self.len_tokens == self.capacity_tokens()
    }

    pub fn per_token_len(&self) -> usize {
        self.layout.shape.layers * self.layout.shape.kv_heads * self.layout.shape.head_dim
    }

    pub fn shape(&self) -> KvShape {
        self.layout.shape
    }

    fn logical_to_physical_token_slot(
        &self,
        logical_token_index: usize,
    ) -> Result<usize, KvCacheError> {
        if logical_token_index >= self.len_tokens {
            return Err(KvCacheError::TokenOutOfRange);
        }

        let absolute_token = if self.len_tokens == self.capacity_tokens() {
            (self.head_token + logical_token_index) % self.capacity_tokens()
        } else {
            logical_token_index
        };

        let logical_block_index = absolute_token / self.block_size;
        let offset_inside_block = absolute_token % self.block_size;
        let physical_block_index = self.block_table[logical_block_index];
        Ok(physical_block_index * self.block_size + offset_inside_block)
    }

    pub fn push_full_token(&mut self, keys: &[T], values: &[T]) -> Result<usize, KvCacheError> {
        let expected_len = self.per_token_len();
        if keys.len() != expected_len || values.len() != expected_len {
            return Err(KvCacheError::TokenShapeMismatch);
        }
        if self.is_full() && self.eviction_policy == BlockEvictionPolicy::StopWhenFull {
            return Err(KvCacheError::CacheFull);
        }

        // The usize::MAX horizon refuses before any state moves — a
        // refused push never leaves written cells behind.
        let next_pos = self
            .pos_head
            .checked_add(1)
            .ok_or(KvCacheError::InvariantViolation)?;

        let insert_slot = self.head_token;
        let logical_block_index = insert_slot / self.block_size;
        let offset_inside_block = insert_slot % self.block_size;
        let physical_block_index = self.block_table[logical_block_index];
        let physical_slot = physical_block_index * self.block_size + offset_inside_block;

        let head_dim = self.layout.shape.head_dim;

        for layer in 0..self.layout.shape.layers {
            for kv_head in 0..self.layout.shape.kv_heads {
                let input_offset = (layer * self.layout.shape.kv_heads + kv_head) * head_dim;
                let input_range = input_offset..(input_offset + head_dim);

                let dest_range = self.layout.vector_range(layer, kv_head, physical_slot)?;

                self.keys[dest_range.clone()].copy_from_slice(&keys[input_range.clone()]);
                self.values[dest_range].copy_from_slice(&values[input_range]);
            }
        }

        if self.len_tokens < self.capacity_tokens() {
            self.len_tokens += 1;
        }

        self.head_token = (self.head_token + 1) % self.capacity_tokens();
        self.pos_head = next_pos;

        // Physical slot, matching the ring's return contract — under
        // wrap `len_tokens - 1` was a stored-count index, not the
        // slot just written (F-LLM-1-8).
        Ok(physical_slot)
    }

    pub fn get_key(
        &self,
        layer: usize,
        kv_head: usize,
        logical_token_index: usize,
    ) -> Result<&[T], KvCacheError> {
        if logical_token_index >= self.len_tokens {
            return Err(KvCacheError::TokenOutOfRange);
        }
        let physical_slot = self.logical_to_physical_token_slot(logical_token_index)?;
        let range = self.layout.vector_range(layer, kv_head, physical_slot)?;
        Ok(&self.keys[range])
    }

    pub fn get_value(
        &self,
        layer: usize,
        kv_head: usize,
        logical_token_index: usize,
    ) -> Result<&[T], KvCacheError> {
        if logical_token_index >= self.len_tokens {
            return Err(KvCacheError::TokenOutOfRange);
        }
        let physical_slot = self.logical_to_physical_token_slot(logical_token_index)?;
        let range = self.layout.vector_range(layer, kv_head, physical_slot)?;
        Ok(&self.values[range])
    }

    pub fn clear(&mut self) {
        self.len_tokens = 0;
        self.head_token = 0;
        self.pos_head = 0;
    }

    /// Drives `pos_head` to a chosen value so tests can exercise the
    /// usize::MAX horizon refusal without 2^64 pushes.
    #[cfg(test)]
    pub fn force_pos_head_for_testing(&mut self, pos: usize) {
        self.pos_head = pos;
    }
}

impl<'a, T: KvElement> BlockKvCache<'a, T> {
    pub fn storage_type(&self) -> KvStorageType {
        T::STORAGE_TYPE
    }

    pub fn bytes_per_element(&self) -> usize {
        T::BYTES_PER_ELEMENT
    }
}
