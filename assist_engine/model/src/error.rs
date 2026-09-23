use core::fmt;

/// Every way a GGUF parse/access can fail — always fail-closed, never panic.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GgufError {
    /// Buffer ends before the required read.
    Truncated,
    /// Magic was not `GGUF`.
    BadMagic,
    /// Version field not supported (this reader handles 3).
    UnsupportedVersion(u32),
    /// Metadata value-type tag outside the v3 enum (0..=12).
    BadValueType(u32),
    /// Array element type outside the v3 enum.
    BadArrayType(u32),
    /// `general.alignment` not a nonzero power of two within sanity bound.
    BadAlignment(u64),
    /// Tensor `n_dims` exceeds the GGML 4-dim limit.
    TooManyDims(u32),
    /// Element count of a tensor overflows usize.
    DimOverflow,
    /// Tensor data offset is not a multiple of the file alignment.
    TensorOffsetUnaligned,
    /// Tensor payload range falls outside the file.
    TensorDataOutOfBounds,
    /// A tensor's payload overlaps a previously declared region —
    /// under metadata order, file offsets must be non-decreasing
    /// with no shared bytes (F-LLM-1-6(e)).
    TensorDataOverlap,
    /// `ggml` quantization type this reader doesn't model (fail-closed).
    UnsupportedGgmlType(u32),
    /// A length/offset computation overflowed usize.
    OffsetOverflow,
    /// Value has a different type than the getter expects.
    ValueTypeMismatch,
    /// Slice provided to a typed-array accessor doesn't match the element type.
    ArrayTypeMismatch,
}

impl fmt::Display for GgufError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => write!(f, "buffer ends mid-structure"),
            Self::BadMagic => write!(f, "not a GGUF file"),
            Self::UnsupportedVersion(v) => write!(f, "GGUF version {v} unsupported (want 3)"),
            Self::BadValueType(t) => write!(f, "metadata value type {t} unknown"),
            Self::BadArrayType(t) => write!(f, "array element type {t} unknown"),
            Self::BadAlignment(a) => write!(f, "alignment {a} not a sane power of two"),
            Self::TooManyDims(n) => write!(f, "tensor has {n} dims (max 4)"),
            Self::DimOverflow => write!(f, "tensor element count overflows"),
            Self::TensorOffsetUnaligned => write!(f, "tensor offset not aligned"),
            Self::TensorDataOutOfBounds => write!(f, "tensor data out of bounds"),
            Self::TensorDataOverlap => write!(f, "tensor data overlaps a declared region"),
            Self::UnsupportedGgmlType(t) => write!(f, "ggml type {t} unsupported"),
            Self::OffsetOverflow => write!(f, "offset arithmetic overflowed"),
            Self::ValueTypeMismatch => write!(f, "metadata value type mismatch"),
            Self::ArrayTypeMismatch => write!(f, "array element type mismatch"),
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for GgufError {}
