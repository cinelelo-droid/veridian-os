//! VeridianOS decoder-only LLM inference engine.
//!
//! Scope is deliberately narrow: one documented architecture family
//! (`veridian.llama1`), one checkpoint format (`VDLM` v1), one tokenizer
//! (`byte-bpe-v1`), F32 and row-wise symmetric INT4 weights. Anything outside
//! that contract is rejected by the loader with a typed error.
//!
//! The crate is `no_std` + `alloc` by default; enable `std` for host tools and
//! integration tests. It never uses SIMD: MicroTensor's portable scalar path
//! is selected explicitly.

#![cfg_attr(not(feature = "std"), no_std)]
#![deny(clippy::undocumented_unsafe_blocks)]

extern crate alloc;

pub mod engine;
pub mod error;
pub mod format;
pub mod ops;
pub mod sampling;
pub mod session;
pub mod sha256;
pub mod tokenizer;
mod util;
pub mod workspace;

pub use engine::{Engine, KernelPolicy};
pub use format::Model;
pub use error::{InferError, LoadError, SessionError, TokenError};
pub use format::{
    ARCH_VERIDIAN_LLAMA1, ModelConfig, VDLM_MAGIC, VDLM_VERSION, MAX_CONTEXT, MAX_D_MODEL,
    MAX_LAYERS, MAX_TOKEN_BYTES, MAX_VOCAB,
};
pub use sampling::{FinishReason, SamplingParams, StepOutcome};
pub use session::{GenerationState, SessionLimits};
pub use tokenizer::{Tokenizer, Utf8Stream};
