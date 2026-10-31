use core::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoadError {
    TooShort,
    BadMagic,
    UnsupportedVersion { got: u32 },
    UnsupportedArch { got: u32 },
    BadFileLen { header: u64, payload: usize },
    FileTooLarge { len: u64, max: u64 },
    Overflow { what: &'static str },
    BadHeader { field: &'static str },
    BadConfig { field: &'static str, value: u64 },
    BadTable,
    DuplicateTensor,
    MissingTensor,
    UnexpectedTensor,
    BadTensorName,
    BadDtype { name: &'static str },
    BadDims { name: &'static str },
    BadRange { name: &'static str },
    Misaligned { name: &'static str },
    NumericInvalid { name: &'static str },
    BadScale { name: &'static str },
    BadVocab,
    BadToken { id: usize },
    BadMerges,
    HashMismatch,
    OutOfMemory,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooShort => write!(f, "checkpoint shorter than header+trailer"),
            Self::BadMagic => write!(f, "bad VDLM magic"),
            Self::UnsupportedVersion { got } => write!(f, "unsupported VDLM version {got}"),
            Self::UnsupportedArch { got } => write!(f, "unsupported architecture id {got}"),
            Self::BadFileLen { header, payload } => write!(
                f,
                "checkpoint length mismatch: header={header} payload={payload}"
            ),
            Self::FileTooLarge { len, max } => {
                write!(f, "checkpoint too large: {len} > {max}")
            }
            Self::Overflow { what } => write!(f, "arithmetic overflow in {what}"),
            Self::BadHeader { field } => write!(f, "invalid header field {field}"),
            Self::BadConfig { field, value } => {
                write!(f, "unsupported model configuration {field}={value}")
            }
            Self::BadTable => write!(f, "invalid tensor table"),
            Self::DuplicateTensor => write!(f, "duplicate tensor"),
            Self::MissingTensor => write!(f, "missing required tensor"),
            Self::UnexpectedTensor => write!(f, "unexpected tensor"),
            Self::BadTensorName => write!(f, "invalid tensor name"),
            Self::BadDtype { name } => write!(f, "invalid dtype for tensor {name}"),
            Self::BadDims { name } => write!(f, "invalid dimensions for tensor {name}"),
            Self::BadRange { name } => write!(f, "tensor range outside payload: {name}"),
            Self::Misaligned { name } => write!(f, "tensor data misaligned: {name}"),
            Self::NumericInvalid { name } => {
                write!(f, "non-finite or out-of-range weight in {name}")
            }
            Self::BadScale { name } => write!(f, "invalid INT4 scale in {name}"),
            Self::BadVocab => write!(f, "invalid tokenizer vocabulary"),
            Self::BadToken { id } => write!(f, "invalid token id {id}"),
            Self::BadMerges => write!(f, "invalid BPE merge table"),
            Self::HashMismatch => write!(f, "checkpoint SHA-256 mismatch"),
            Self::OutOfMemory => write!(f, "out of memory while loading checkpoint"),
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for LoadError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TokenError {
    InvalidUtf8,
    OutputTooSmall { need: usize, have: usize },
    UnknownToken { id: u32 },
    SpecialTokenInText,
}

impl fmt::Display for TokenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUtf8 => write!(f, "input is not valid UTF-8"),
            Self::OutputTooSmall { need, have } => {
                write!(f, "token output too small: need {need}, have {have}")
            }
            Self::UnknownToken { id } => write!(f, "unknown token id {id}"),
            Self::SpecialTokenInText => write!(f, "special token text cannot be encoded as bytes"),
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for TokenError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InferError {
    Model(LoadError),
    PromptTooLong { bytes: usize, max: usize },
    PromptTooManyTokens { tokens: usize, max: usize },
    ContextLimit { needed: usize, capacity: usize },
    TokenLimit { requested: u32, max: u32 },
    InvalidParams,
    InvalidUtf8,
    NotStarted,
    Finished,
    OutOfMemory,
    Kv(&'static str),
    Kernel(&'static str),
}

impl fmt::Display for InferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Model(err) => write!(f, "model error: {err}"),
            Self::PromptTooLong { bytes, max } => {
                write!(f, "prompt too long: {bytes} bytes > {max}")
            }
            Self::PromptTooManyTokens { tokens, max } => {
                write!(f, "prompt too many tokens: {tokens} > {max}")
            }
            Self::ContextLimit { needed, capacity } => {
                write!(f, "context limit: need {needed}, capacity {capacity}")
            }
            Self::TokenLimit { requested, max } => {
                write!(f, "token limit: requested {requested}, max {max}")
            }
            Self::InvalidParams => write!(f, "invalid sampling parameters"),
            Self::InvalidUtf8 => write!(f, "prompt is not valid UTF-8"),
            Self::NotStarted => write!(f, "generation not started"),
            Self::Finished => write!(f, "generation already finished"),
            Self::OutOfMemory => write!(f, "out of memory"),
            Self::Kv(name) => write!(f, "kv cache error: {name}"),
            Self::Kernel(name) => write!(f, "microtensor error: {name}"),
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for InferError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionError {
    NoSlots,
    OwnerQuota,
    UnknownSession,
    Unauthorized,
    StaleRequest,
    PromptIncomplete,
    PromptOverflow,
    InvalidState,
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSlots => write!(f, "no free inference session slots"),
            Self::OwnerQuota => write!(f, "client session quota exhausted"),
            Self::UnknownSession => write!(f, "unknown session"),
            Self::Unauthorized => write!(f, "session belongs to another client"),
            Self::StaleRequest => write!(f, "stale or replayed request id"),
            Self::PromptIncomplete => write!(f, "prompt byte count does not match declaration"),
            Self::PromptOverflow => write!(f, "prompt exceeds session buffer"),
            Self::InvalidState => write!(f, "operation invalid in current session state"),
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for SessionError {}
