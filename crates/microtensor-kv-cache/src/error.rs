#[derive(Debug, PartialEq, Eq)]
pub enum KvCacheError {
    InvalidShape,
    BufferTooSmall,
    OffsetOverflow,
    TokenOutOfRange,
    LayerOutOfRange,
    HeadOutOfRange,
    DimensionMismatch,
    TokenShapeMismatch,
    BlockTableTooSmall,
    BlockOutOfRange,
    InvalidAttentionShape,
    InvalidStorageType,
    MemoryPlanOverflow,
    MemoryBudgetExceeded,
    CacheFull,
    InvalidSequence,
    SequenceAlreadyActive,
    SequenceInactive,
    SequenceFull,
    OutOfPhysicalBlocks,
    InvalidMultiSeqConfig,
    MultiSeqMemoryPlanOverflow,
    InvariantViolation,
    RefCountsUnavailable,
    RefCountOverflow,
    PrefixLengthNotBlockAligned,
    PrefixTooLong,
    SharedBlockWrite,
    /// A `RingKvCache::push_token` coordinate that is not the next
    /// expected (layer, head) slice in lexicographic order, or a
    /// `push_full_token` issued while a per-slice token is in flight
    /// (F-KVCACHE-1-5).
    PushOrderViolation,
    /// A read of the in-flight token at a (layer, head) slice that has
    /// not been pushed yet this step (F-KVCACHE-1-1).
    SliceNotCommitted,
    /// `fork_sequence_prefix` called with `prefix_tokens == 0` — an
    /// active sequence with no shared blocks (F-KVCACHE-1-7).
    EmptyPrefix,
}
