use assistant_model::GgufError;
use core::fmt;
use microtensor_core::MicroTensorError;
use microtensor_kv_cache::error::KvCacheError;

#[derive(Debug, PartialEq)]
pub enum DecodeError {
    /// A KV-cache operation failed.
    Kv(KvCacheError),
    /// A microtensor-core GEMM call failed.
    MicroTensor(MicroTensorError),
    /// A GGUF container/structure operation failed.
    Gguf(GgufError),
    /// Empty prompt — nothing to prefill.
    EmptyPrompt,
    /// Sampled/emitted token id ≥ vocab size.
    TokenOutOfVocab(u32),
    /// A caller-provided arena is undersized for the plan.
    BufferTooSmall,
    /// Model config is internally inconsistent.
    BadConfig(&'static str),
    /// A GGUF model file is absent a field or carries a shape this
    /// forward path doesn't implement.
    BadModel(&'static str),
    /// Weight/scratch region undersized during fabrication or forward.
    WeightArenaTooSmall,
    /// A weights-source read reached past the file's declared length.
    Truncated,
    /// The weights-source fetch leg refused (provider IO fault class —
    /// the typed code stays on the caller's side of the door).
    Io,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Kv(e) => write!(f, "kv-cache: {e:?}"),
            Self::MicroTensor(e) => write!(f, "microtensor: {e}"),
            Self::Gguf(e) => write!(f, "gguf: {e}"),
            Self::EmptyPrompt => write!(f, "empty prompt"),
            Self::TokenOutOfVocab(id) => write!(f, "token id {id} ≥ vocab"),
            Self::BufferTooSmall => write!(f, "scratch/arena too small"),
            Self::BadConfig(what) => write!(f, "bad model config: {what}"),
            Self::BadModel(what) => write!(f, "bad model file: {what}"),
            Self::WeightArenaTooSmall => write!(f, "weight arena too small"),
            Self::Truncated => write!(f, "weights read past file end"),
            Self::Io => write!(f, "weights fetch refused"),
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

impl From<GgufError> for DecodeError {
    fn from(e: GgufError) -> Self {
        Self::Gguf(e)
    }
}
