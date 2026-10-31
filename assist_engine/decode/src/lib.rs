//! `assistant-decode` — the autoregressive decode loop.
//!
//! Single-sequence greedy decode on `microtensor-kv-cache`'s `RingKvCache`:
//! the machinery (prefill → sample → decode step, KV append ordering, stop
//! conditions, scratch planning) lives in [`Engine`]; the per-token forward
//! is the [`ForwardModel`] trait. [`stub::TinyTransformer`] is a fabricated
//! tiny transformer (deterministic seeded weights, quantized to the
//! `microtensor-core` INT4 GEMM layout, real RoPE/attention/FFN shape) that
//! pins the loop — it is *not* a trained model. [`gguf_model::GgufModel`]
//! is the real one: a llama-arch forward over a parsed GGUF blob.
//! `no_std`, no allocation.

#![no_std]
#![forbid(unsafe_code)]

pub mod engine;
pub mod error;
pub mod gguf_model;
pub mod model;
pub mod sampler;
pub mod scratch;
pub mod stub;
pub mod weights;

pub use engine::{Engine, EngineConfig, GenerateOutcome, StopReason};
pub use error::DecodeError;
pub use gguf_model::{dequant_row, GgufArena, GgufModel, PULL_WINDOW_BYTES, MAX_LAYERS};
pub use weights::{Pulled, Staged, WeightsSource};
pub use model::{ForwardModel, ModelConfig};
pub use sampler::{Greedy, Sampler};
pub use scratch::{Scratch, ScratchPlan};
pub use stub::{SplitMix64, TinyTransformer, WeightPlan};
