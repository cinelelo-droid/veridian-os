use crate::error::KvCacheError;

/// The static physical shape of a Key-Value cache.
/// Determines the layout constraints for storing the tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KvShape {
    pub layers: usize,
    pub kv_heads: usize,
    pub head_dim: usize,
    pub capacity_tokens: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct KvLayout {
    pub shape: KvShape,
}

impl KvLayout {
    pub fn new(shape: KvShape) -> Result<Self, KvCacheError> {
        Self::required_len(shape)?;
        Ok(Self { shape })
    }

    pub fn required_len(shape: KvShape) -> Result<usize, KvCacheError> {
        if shape.layers == 0
            || shape.kv_heads == 0
            || shape.head_dim == 0
            || shape.capacity_tokens == 0
        {
            return Err(KvCacheError::InvalidShape);
        }
        let l = shape
            .layers
            .checked_mul(shape.kv_heads)
            .ok_or(KvCacheError::OffsetOverflow)?;
        let lt = l
            .checked_mul(shape.capacity_tokens)
            .ok_or(KvCacheError::OffsetOverflow)?;
        lt.checked_mul(shape.head_dim)
            .ok_or(KvCacheError::OffsetOverflow)
    }

    pub fn offset(
        &self,
        layer: usize,
        head: usize,
        token_slot: usize,
        dim: usize,
    ) -> Result<usize, KvCacheError> {
        if layer >= self.shape.layers {
            return Err(KvCacheError::LayerOutOfRange);
        }
        if head >= self.shape.kv_heads {
            return Err(KvCacheError::HeadOutOfRange);
        }
        if token_slot >= self.shape.capacity_tokens {
            return Err(KvCacheError::TokenOutOfRange);
        }
        if dim >= self.shape.head_dim {
            return Err(KvCacheError::DimensionMismatch);
        }

        // Checked arithmetic: shape is pub and may bypass KvLayout::new, so a
        // forged huge shape must refuse here instead of panicking/wrapping.
        let head_stride = self
            .shape
            .capacity_tokens
            .checked_mul(self.shape.head_dim)
            .ok_or(KvCacheError::OffsetOverflow)?;
        let layer_stride = self
            .shape
            .kv_heads
            .checked_mul(head_stride)
            .ok_or(KvCacheError::OffsetOverflow)?;
        let head_part = head
            .checked_mul(head_stride)
            .ok_or(KvCacheError::OffsetOverflow)?;
        let token_part = token_slot
            .checked_mul(self.shape.head_dim)
            .ok_or(KvCacheError::OffsetOverflow)?;
        let offset = layer
            .checked_mul(layer_stride)
            .ok_or(KvCacheError::OffsetOverflow)?
            .checked_add(head_part)
            .ok_or(KvCacheError::OffsetOverflow)?
            .checked_add(token_part)
            .ok_or(KvCacheError::OffsetOverflow)?
            .checked_add(dim)
            .ok_or(KvCacheError::OffsetOverflow)?;
        Ok(offset)
    }

    pub fn vector_range(
        &self,
        layer: usize,
        head: usize,
        token_slot: usize,
    ) -> Result<core::ops::Range<usize>, KvCacheError> {
        let start = self.offset(layer, head, token_slot, 0)?;
        let end = start
            .checked_add(self.shape.head_dim)
            .ok_or(KvCacheError::OffsetOverflow)?;
        Ok(start..end)
    }
}

/// Represents the complete attention shape of an LLM.
/// Ensures that Grouped-Query Attention (GQA) mapping constraints are valid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LlmAttentionShape {
    pub layers: usize,
    pub query_heads: usize,
    pub kv_heads: usize,
    pub head_dim: usize,
    pub capacity_tokens: usize,
}

impl LlmAttentionShape {
    pub fn kv_shape(&self) -> Result<KvShape, KvCacheError> {
        if self.layers == 0
            || self.query_heads == 0
            || self.kv_heads == 0
            || self.head_dim == 0
            || self.capacity_tokens == 0
        {
            return Err(KvCacheError::InvalidAttentionShape);
        }
        if self.kv_heads > self.query_heads {
            return Err(KvCacheError::InvalidAttentionShape);
        }
        if self.query_heads % self.kv_heads != 0 {
            return Err(KvCacheError::InvalidAttentionShape);
        }
        Ok(KvShape {
            layers: self.layers,
            kv_heads: self.kv_heads,
            head_dim: self.head_dim,
            capacity_tokens: self.capacity_tokens,
        })
    }
}
