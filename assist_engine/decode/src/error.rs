use core::fmt;
use microtensor_core::MicroTensorError;
use microtensor_kv_cache::error::KvCacheError;

#[derive(Debug, PartialEq)]
pub enum DecodeError {
    /// A KV-cache operation failed.
    Kv(KvCacheError),
    /// A microtensor-core GEMM call failed.
    MicroTensor(MicroTensorError),
    /// Empty prompt — nothing to prefill.
    EmptyPrompt,
    /// Sampled/emitted token id ≥ vocab size.
    TokenOutOfVocab(u32),
    /// A caller-provided arena is undersized for the plan.
    BufferTooSmall,
    /// Model config is internally inconsistent.
    BadConfig(&'static str),
    /// Weight/scratch region undersized during fabrication or forward.
    WeightArenaTooSmall,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Kv(e) => write!(f, "kv-cache: {e:?}"),
            Self::MicroTensor(e) => write!(f, "microtensor: {e}"),
            Self::EmptyPrompt => write!(f, "empty prompt"),
            Self::TokenOutOfVocab(id) => write!(f, "token id {id} ≥ vocab"),
            Self::BufferTooSmall => write!(f, "scratch/arena too small"),
            Self::BadConfig(what) => write!(f, "bad model config: {what}"),
            Self::WeightArenaTooSmall => write!(f, "weight arena too small"),
        }
    }
}

impl From<KvCacheError> for DecodeError {
    fn from(e: KvCacheError) -> Self {
        Self::Kv(e)
    }
}

impl From<MicroTensorError> for DecodeError {
    fn from(e: MicroTensorError) -> Self {
        Self::MicroTensor(e)
    }
}
