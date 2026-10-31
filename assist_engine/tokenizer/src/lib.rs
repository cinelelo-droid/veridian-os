//! `assistant-tokenizer` — byte-level BPE over a borrowed vocabulary.
//!
//! Vocab shape is the GGUF `tokenizer.ggml.*` convention (the format the
//! Track-G candidate models — Llama-3.2 / Qwen2.5 / TinyLlama GGUFs — ship):
//! a token-string array, an ordered merge-string array, optional token types,
//! BOS/EOS ids and a `pre` pretokenizer selector. The crate itself is
//! container-agnostic: `assistant-model` extracts the slices, this crate
//! consumes them. `no_std`, zero dependencies, no allocation — every buffer
//! is caller-provisioned.

#![no_std]
#![forbid(unsafe_code)]

pub mod bpe;
pub mod bytes;
pub mod error;
pub mod pretok;
pub mod spm;
pub mod vocab;

pub use bpe::BpeTokenizer;
pub use bytes::{byte_to_char, char_to_byte, BYTE_TO_CODEPOINT};
pub use error::TokenizerError;
pub use pretok::{piece_ranges, PretokenizerKind};
pub use spm::{SpmTokenizer, SpmVocab};
pub use vocab::{build_sorted_index, BpeVocab, MergeRule, VocabIndex};
