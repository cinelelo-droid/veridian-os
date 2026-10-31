//! `assistant-model` — a GGUF v3 container reader.
//!
//! Zero-copy over a `&[u8]` (a mapped weight blob): the header, metadata
//! key/value pairs and tensor infos are validated on `parse`, and tensor
//! payload slices are bounds- and alignment-checked on access. Everything is
//! fail-closed — a malformed file produces `GgufError`, never a panic.
//! `no_std`, zero dependencies, no allocation.

#![no_std]
#![forbid(unsafe_code)]

pub mod error;
pub mod ggml;
pub mod reader;
pub mod value;

pub use error::GgufError;
pub use ggml::{
    f16_to_f32, GgmlType, Q4_0Block, Q4_1Block, Q5_0Block, Q5_1Block, Q8_0Block, QK4_0, QK8_0,
};
pub use reader::{GgufFile, TensorInfo, TensorIter};
pub use value::{GgufArray, GgufScalar, GgufValue, GgufValueType, MetadataIter};
