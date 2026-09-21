use core::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TokenizerError {
    /// Input text is not valid UTF-8 (pretokenizers work on `char`s).
    InvalidUtf8,
    /// Vocab has no tokens.
    VocabEmpty,
    /// A merge string was not `"<left> <right>"` (split on the first ASCII space).
    MergeMalformed,
    /// A merge half, or the merged concat, is absent from the vocab.
    MergeRefersUnknownToken,
    /// A byte-level token the encoder needs is absent from the vocab.
    ByteTokenMissing { byte: u8 },
    /// Caller-provided sorted index is not a sorted permutation of `0..vocab_len`.
    IndexInvalid,
    /// `syms`/`out`/`merges` scratch too small; retry with a bigger arena.
    BufferTooSmall,
    /// Token id out of range on decode.
    TokenIdOutOfRange { id: u32 },
}

impl fmt::Display for TokenizerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUtf8 => write!(f, "input is not valid UTF-8"),
            Self::VocabEmpty => write!(f, "vocab is empty"),
            Self::MergeMalformed => write!(f, "merge entry is not '<left> <right>'"),
            Self::MergeRefersUnknownToken => {
                write!(f, "merge refers to a token absent from the vocab")
            }
            Self::ByteTokenMissing { byte } => {
                write!(f, "vocab has no token for byte {byte:#04x}")
            }
            Self::IndexInvalid => write!(f, "sorted index is not a sorted permutation"),
            Self::BufferTooSmall => write!(f, "caller-provided buffer too small"),
            Self::TokenIdOutOfRange { id } => write!(f, "token id {id} out of range"),
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for TokenizerError {}
