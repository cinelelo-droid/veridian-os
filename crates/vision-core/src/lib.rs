//! `vision-core` — deterministic, bounded, allocation-aware image processing.
//!
//! The crate is `no_std` + `alloc` and contains no IPC or kernel calls. Every
//! entry point validates dimensions, strides and offsets with checked
//! arithmetic before touching memory, and every dynamic structure is bounded
//! by a caller-supplied [`Limits`] value. Algorithms use integer arithmetic
//! only so results are reproducible across hosts and the freestanding target.
//!
//! Supported input formats are deliberately narrow; see [`decode`] and
//! `docs/vision/PROTOCOL.md`. Decoders reject variants they do not implement
//! instead of guessing.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod components;
pub mod decode;
pub mod edges;
pub mod error;
pub mod filters;
pub mod image;
pub mod morph;
pub mod ocr;
pub mod ops;
pub mod project;
pub mod region;

pub use components::{Component, Connectivity, connected_components};
pub use decode::{BmpVariant, decode, decode_gray, sniff_format};
pub use edges::sobel_magnitude;
pub use error::VisionError;
pub use filters::{box_blur, gaussian3, median3};
pub use image::{
    BinaryImage, Format, GrayImage, ImageBuf, ImageView, Limits, Rect, DEFAULT_LIMITS,
    MAX_CHARS_PER_IMAGE, MAX_REGIONS, MAX_RESULT_BYTES,
};
pub use morph::{dilate3, erode3};
pub use ocr::{
    CharBox, OcrOptions, OcrResult, Recognizer, TextLine, WordBox, recognize_document,
    recognize_line,
};
pub use edges::{EdgeMagnitude, sobel_edges};
pub use ops::{
    ResizeFilter, ThresholdMode, adaptive_threshold, crop, normalize_contrast, resize,
    threshold_global, to_gray,
};
pub use project::{column_sums, row_sums};
pub use region::{group_regions, merge_boxes};
