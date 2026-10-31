//! VirtIO queue processing (split queues).
//!
//! # Surface
//!
//! - **VIO-2 / 2R1:** configuration, layout, activation, reset with feature proof
//! - **VIO-3 / 3R1 / 3R2:** descriptor-chain parsing (transactional scratch + chain data)
//! - **VIO-4R1:** avail/used runtime, operational lease, retryable completion
//! - **VIO-7A/7A-R1/7A-R2:** packed read-side foundation, authority, format gate
//! - **VIO-7B:** packed write-side lifecycle (completion + used publication,
//!   device ring / `next_used` progress, packed notification suppression);
//!   [`packed_queue_supported`] is `true`
//! - **VIO-8:** public API stabilization and documentation freeze
//!
//! # Integration surface (VIO-8 stabilization)
//!
//! Two format-isolated facades over one transport-neutral contract (split
//! proofs can never drive packed queues and vice versa - VIO-INV-020/021):
//!
//! - **Split:** [`SplitQueue`] -> [`ActiveSplitQueue`] ->
//!   [`AcquiredChain`] -> completion via [`CompletionOutcome`]; notification
//!   suppression via [`AvailableNotificationPolicy`].
//! - **Packed:** [`packed::PackedQueue`] -> [`packed::ActivePackedQueue`] ->
//!   [`packed::PackedChainLease`] -> [`packed::PackedChainLease::complete`]
//!   publishes used buffers head-last (VIO-INV-080) and yields a
//!   [`packed::CompletedPackedChain`]; driver notification via
//!   [`packed::should_notify_driver`].
//! - **Capability gate:** [`packed_queue_supported`] reports packed
//!   readiness to transport drivers.
//! - **Errors:** [`QueueConfigError`], [`QueueSizeError`],
//!   [`RingError`], [`ChainError`], and the [`packed`] error enums are
//!   exhaustive and deterministic; authority violations (device, epoch,
//!   memory domain, format) fail closed before any guest write.
//!
//! Scratch storage is caller-provided ([`ChainScratch`],
//! [`packed::PackedChainScratch`]): the production path performs zero heap
//! allocation (VIO-INV-003) and contains no `unsafe` (VIO-INV-001/002).
//! Debug output redacts guest physical addresses throughout.

#![forbid(unsafe_code)]

pub mod chain;
pub mod config;
pub mod desc;
pub mod error;
pub mod format;
pub mod layout;
pub mod ring;
pub mod size;
pub mod state;

// Packed virtqueue implementation (VIO-7A read-side foundation + VIO-7B write-side
// lifecycle). The module source lives in `packed/` but is declared under a
// non-`packed`-prefixed name and re-exported as `packed`, keeping a single
// canonical public path (`virtio_queue::packed`) while the split-era regressions
// that pre-date VIO-7 stay undisturbed. As of VIO-7B packed is operational:
// `packed_queue_supported()` is `true` and operational finalization is permitted.
#[path = "packed/mod.rs"]
#[doc(hidden)]
pub mod pq_impl;
pub use pq_impl as packed;

pub use chain::{
    BufferDirection, ChainError, ChainLimits, ChainScratch, DescriptorSlot, DescriptorTableKind,
    IntervalSlot, MAX_INDIRECT_ENTRIES, SPEC_MAX_TOTAL_BYTES, ScratchArea, ValidatedChainData,
    ValidatedDescriptor, ValidatedDescriptorChain, ValidatedDescriptorIter, visited_words_for,
};
pub use config::{SplitQueueConfig, ValidatedSplitConfig};
pub use desc::{
    DESC_SIZE, DescriptorFlags, RawDescriptor, VIRTQ_DESC_F_INDIRECT, VIRTQ_DESC_F_NEXT,
    VIRTQ_DESC_F_WRITE, encode_descriptor,
};
pub use error::{QueueArea, QueueConfigError, QueueSizeError, Result};
pub use format::{
    QueueFormat, QueueFormatError, require_packed_format, require_queue_format,
    require_split_format,
};
pub use layout::{
    AVAIL_ALIGN, DESC_ALIGN, SplitQueueAddresses, SplitQueueLayout, USED_ALIGN, avail_ring_bytes,
    desc_table_bytes, used_ring_bytes,
};
pub use ring::{
    AVAIL_F_NO_INTERRUPT, AcquiredChain, AvailableNotificationPolicy, BufferIoError,
    CompletionError, CompletionOutcome, NotificationIntent, PollResult, PostCommitIssue,
    QueueRuntimeSnapshot, ReadableBuffer, RingError, SuppressionUpdateOutcome, USED_F_NO_NOTIFY,
    WritableBuffer, need_event, peek_avail_idx, pending_avail, require_active, require_active_mut,
};
pub use size::{MAX_QUEUE_SIZE, QueueMaxSize, QueueSize};
pub use state::{ActiveSplitQueue, QueueGeneration, SplitQueue};

/// Re-export core version for queue consumers.
pub use crate::virtio::core::VERSION as CORE_VERSION;

/// Queue crate phase marker.
pub const PHASE: &str = "VIO-4R4";

/// Packed virtqueue support is enabled from VIO-7B (full write-side lifecycle:
/// transactional completion with head-last used publication, device ring /
/// `next_used` progress, and packed notification suppression).
#[must_use]
pub const fn packed_queue_supported() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_queues_are_enabled_from_vio7b() {
        assert!(packed_queue_supported());
    }

    #[test]
    fn depends_on_virtio_core() {
        assert!(!CORE_VERSION.is_empty());
    }

    #[test]
    fn phase_marker() {
        assert!(PHASE.starts_with("VIO-"));
    }
}
