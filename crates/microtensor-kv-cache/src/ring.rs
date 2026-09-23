use crate::error::KvCacheError;
use crate::layout::{KvLayout, KvShape};
use crate::planner::KvStorageType;
use crate::storage::KvElement;

/// A continuous, token-granular circular Key-Value cache.
/// Ideal for single agents with a fixed context window.
#[derive(Debug)]
pub struct RingKvCache<'a, T> {
    layout: KvLayout,
    keys: &'a mut [T],
    values: &'a mut [T],
    head_token: usize,
    len_tokens: usize,
    /// Absolute index the next completed token gets — a monotonic
    /// counter that never saturates and never wraps short of
    /// usize::MAX (F-LLM-1-2). Unlike `len_tokens`/`head_token` it
    /// stays unique across evictions, so wrap-allowed callers can
    /// derive RoPE `pos` from it.
    pos_head: usize,
}

impl<'a, T: Copy + Default> RingKvCache<'a, T> {
    pub fn new(
        shape: KvShape,
        keys: &'a mut [T],
        values: &'a mut [T],
    ) -> Result<Self, KvCacheError> {
        let layout = KvLayout::new(shape)?;
        let req = KvLayout::required_len(shape)?;
        if keys.len() < req || values.len() < req {
            return Err(KvCacheError::BufferTooSmall);
        }
        Ok(Self {
            layout,
            keys,
            values,
            head_token: 0,
            len_tokens: 0,
            pos_head: 0,
        })
    }

    pub fn capacity_tokens(&self) -> usize {
        self.layout.shape.capacity_tokens
    }

    pub fn per_token_len(&self) -> usize {
        self.layout.shape.layers * self.layout.shape.kv_heads * self.layout.shape.head_dim
    }

    pub fn shape(&self) -> KvShape {
        self.layout.shape
    }

    /// Occupancy count — saturating: it stops at `capacity_tokens`
    /// once the ring is full while `head_token` keeps wrapping
    /// (m-G-2). It is NEVER an absolute sequence index:
    /// wrap-allowed callers must not derive `pos` from this — the
    /// eviction-safe position is [`Self::pos_head`].
    pub fn len_tokens(&self) -> usize {
        self.len_tokens
    }

    /// Absolute sequence index the next completed token gets — the
    /// monotonic position `len_tokens` can't provide under wrap
    /// (F-LLM-1-2). Readers needing the eviction position — RoPE
    /// `pos` — derive it from this; it counts completed token
    /// pushes, not stored slots.
    pub fn pos_head(&self) -> usize {
        self.pos_head
    }

    pub fn is_empty(&self) -> bool {
        self.len_tokens == 0
    }

    pub fn is_full(&self) -> bool {
        self.len_tokens == self.capacity_tokens()
    }

    pub fn clear(&mut self) {
        self.len_tokens = 0;
        self.head_token = 0;
        self.pos_head = 0;
    }

    pub fn push_token(
        &mut self,
        layer: usize,
        head: usize,
        key: &[T],
        value: &[T],
    ) -> Result<usize, KvCacheError> {
        if layer >= self.layout.shape.layers {
            return Err(KvCacheError::LayerOutOfRange);
        }
        if head >= self.layout.shape.kv_heads {
            return Err(KvCacheError::HeadOutOfRange);
        }
        if key.len() != self.layout.shape.head_dim || value.len() != self.layout.shape.head_dim {
            return Err(KvCacheError::DimensionMismatch);
        }

        let slot = self.head_token;
        let range = self.layout.vector_range(layer, head, slot)?;

        self.keys[range.clone()].copy_from_slice(key);
        self.values[range].copy_from_slice(value);

        if layer == self.layout.shape.layers - 1 && head == self.layout.shape.kv_heads - 1 {
            if self.len_tokens < self.capacity_tokens() {
                self.len_tokens += 1;
            }
            self.head_token = (self.head_token + 1) % self.capacity_tokens();
            self.pos_head += 1;
        }

        Ok(slot)
    }

    pub fn push_full_token(&mut self, keys: &[T], values: &[T]) -> Result<usize, KvCacheError> {
        let expected_len = self.per_token_len();
        if keys.len() != expected_len || values.len() != expected_len {
            return Err(KvCacheError::TokenShapeMismatch);
        }

        let slot = self.head_token;
        let shape = self.shape();
        let head_dim = shape.head_dim;

        for layer in 0..shape.layers {
            for head in 0..shape.kv_heads {
                let input_offset = (layer * shape.kv_heads + head) * head_dim;
                let input_range = input_offset..(input_offset + head_dim);
                let dest_range = self.layout.vector_range(layer, head, slot)?;

                self.keys[dest_range.clone()].copy_from_slice(&keys[input_range.clone()]);
                self.values[dest_range].copy_from_slice(&values[input_range]);
            }
        }

        if self.len_tokens < self.capacity_tokens() {
            self.len_tokens += 1;
        }
        self.head_token = (self.head_token + 1) % self.capacity_tokens();
        self.pos_head += 1;

        Ok(slot)
    }

    fn logical_to_physical(&self, logical_token_index: usize) -> Result<usize, KvCacheError> {
        if logical_token_index >= self.len_tokens {
            return Err(KvCacheError::TokenOutOfRange);
        }
        if self.len_tokens < self.capacity_tokens() {
            Ok(logical_token_index)
        } else {
            Ok((self.head_token + logical_token_index) % self.capacity_tokens())
        }
    }

    pub fn get_key(
        &self,
        layer: usize,
        head: usize,
        logical_token_index: usize,
    ) -> Result<&[T], KvCacheError> {
        let slot = self.logical_to_physical(logical_token_index)?;
        let range = self.layout.vector_range(layer, head, slot)?;
        Ok(&self.keys[range])
    }

    pub fn get_value(
        &self,
        layer: usize,
        head: usize,
        logical_token_index: usize,
    ) -> Result<&[T], KvCacheError> {
        let slot = self.logical_to_physical(logical_token_index)?;
        let range = self.layout.vector_range(layer, head, slot)?;
        Ok(&self.values[range])
    }
}

impl<'a, T: KvElement> RingKvCache<'a, T> {
    pub fn storage_type(&self) -> KvStorageType {
        T::STORAGE_TYPE
    }

    pub fn bytes_per_element(&self) -> usize {
        T::BYTES_PER_ELEMENT
    }
}
