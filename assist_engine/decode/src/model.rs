//! The model-facing surface of the decode loop: `ModelConfig` geometry +
//! the `ForwardModel` trait a model implements. The engine owns sequencing;
//! the model owns per-token forward math and appends its own K/V.

use microtensor_kv_cache::ring::RingKvCache;

use crate::error::DecodeError;
use crate::scratch::Scratch;

/// Static model geometry. `vocab` bounds logits; `context` bounds the KV
/// ring; `n_heads`/`kv_heads`/`head_dim` fix attention shape (GQA: `n_heads`
/// is a multiple of `kv_heads`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModelConfig {
    pub vocab: usize,
    pub dim: usize,
    pub n_layers: usize,
    pub n_heads: usize,
    pub kv_heads: usize,
    pub head_dim: usize,
    /// FFN hidden width.
    pub hidden: usize,
    /// Max sequence length the KV ring holds (its `capacity_tokens`).
    pub context: usize,
}

impl ModelConfig {
    pub fn validate(&self) -> Result<(), DecodeError> {
        if self.vocab == 0 || self.dim == 0 || self.n_layers == 0 {
            return Err(DecodeError::BadConfig("vocab/dim/n_layers must be nonzero"));
        }
        if self.n_heads == 0 || self.kv_heads == 0 || self.head_dim == 0 {
            return Err(DecodeError::BadConfig("head counts/dim must be nonzero"));
        }
        if self.n_heads % self.kv_heads != 0 || self.kv_heads > self.n_heads {
            return Err(DecodeError::BadConfig("n_heads must be a multiple of kv_heads"));
        }
        if self.hidden == 0 || self.context == 0 {
            return Err(DecodeError::BadConfig("hidden/context must be nonzero"));
        }
        Ok(())
    }

    /// f32 elements in one token's key (or value) payload across all layers.
    pub fn kv_per_token(&self) -> usize {
        self.n_layers * self.kv_heads * self.head_dim
    }

    /// The `KvShape` this config implies for `RingKvCache`.
    pub fn kv_shape(&self) -> microtensor_kv_cache::layout::KvShape {
        microtensor_kv_cache::layout::KvShape {
            layers: self.n_layers,
            kv_heads: self.kv_heads,
            head_dim: self.head_dim,
            capacity_tokens: self.context,
        }
    }
}

/// What the engine asks of a model: one token in → logits out, with the
/// token's K/V appended to `kv` as a side effect.
pub trait ForwardModel {
    fn config(&self) -> &ModelConfig;

    /// Forward `token` at the sequence's next position: append its K/V into
    /// `kv` (position = `kv.len_tokens()` at entry), run the layer stack,
    /// and write next-token logits into `scratch.logits` (len =
    /// `config.vocab`).
    ///
    /// Called by the engine for every prompt token (prefill) and every
    /// sampled token (decode step) — there is exactly one forward path.
    fn forward(
        &mut self,
        token: u32,
        kv: &mut RingKvCache<'_, f32>,
        scratch: &mut Scratch<'_>,
    ) -> Result<(), DecodeError>;
}
