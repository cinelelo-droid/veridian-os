//! Packed virtqueue foundation (VIO-7A) - read-side acquisition only.
//!
//! This module implements the packed virtqueue **foundation**: the feature model,
//! wire types, layout validation, wrap/position arithmetic, descriptor-state
//! classification, polling with acquire ordering, and bounded read-side
//! direct/indirect chain acquisition.
//!
//! # Operational status
//!
//! VIO-7A delivered the read-side foundation (feature model, wire types, layout,
//! wrap/position arithmetic, classification, acquire-ordering poll, and bounded
//! direct/indirect acquisition). VIO-7B closes the write-side lifecycle:
//! [`chain::PackedChainLease::complete`] publishes used buffers with head-last
//! ordering (VIO-INV-080) and advances the device ring / `next_used` cursor, and
//! [`notify::should_notify_driver`] evaluates packed notification suppression.
//! The crate-level [`crate::virtio::queue::packed_queue_supported`] gate is `true` and
//! operational finalization is permitted.
//!
//! # Normative source
//!
//! OASIS Virtual I/O Device, VIRTIO Version 1.2, Section 2.8 (Packed Virtqueues),
//! section section 2.8.1-2.8.19. Clean-room implementation; no code copied from QEMU, Linux, or
//! rust-vmm. See `docs/PROVENANCE.md` and `docs/VIO7A_CONTRACTS.md`.

pub mod chain;
pub mod descriptor;
pub mod event;
pub mod flags;
pub mod layout;
pub mod notify;
pub mod position;
pub mod scratch;
pub mod state;

/// Packed foundation phase marker (independent of the split crate `PHASE`).
pub const PHASE: &str = "VIO-7A";

pub use chain::{
    CompletedPackedChain, PACKED_SPEC_MAX_TOTAL_BYTES, PackedAcquireError, PackedAcquireOutcome,
    PackedBufferError, PackedChainError, PackedChainLease, PackedChainLimits,
    PackedCompletionError, PackedDescriptorSummary, PackedReadableBuffer, PackedWritableBuffer,
};
pub use descriptor::{PACKED_DESC_SIZE, PackedDescriptor, encode_packed_descriptor};
pub use event::{PackedEventError, PackedEventMode};
pub use flags::{
    PACKED_DESC_F_AVAIL, PACKED_DESC_F_INDIRECT, PACKED_DESC_F_KNOWN, PACKED_DESC_F_NEXT,
    PACKED_DESC_F_USED, PACKED_DESC_F_WRITE, PACKED_INDIRECT_ENTRY_F_KNOWN, PackedDescriptorFlags,
    PackedFlagsError,
};
pub use layout::{
    PACKED_DESC_RING_ALIGN, PACKED_EVENT_ALIGN, PACKED_EVENT_LEN, PackedArea, PackedConfigError,
    PackedQueueAddresses, PackedQueueLayout, desc_ring_bytes,
};
pub use notify::{packed_need_event, should_notify_driver};
pub use position::{
    PACKED_MAX_QUEUE_SIZE, PackedPositionError, PackedQueueSize, PackedRingPosition,
    PackedSizeError, PackedWrapCounter,
};
pub use scratch::{
    PackedBufferDirection, PackedChainScratch, PackedDescriptorSlot, PackedDescriptorTableKind,
    PackedIntervalSlot, PackedScratchArea, PackedValidatedDescriptor,
};
pub use state::{
    ActivePackedQueue, MAX_PACKED_ORDER_STEPS, NopPackedQueueMemoryOrdering, PackedDescriptorState,
    PackedInFlight, PackedPollOutcome, PackedQueue, PackedQueueConfig, PackedQueueMemoryOrdering,
    PackedQueueRuntime, PackedRingError, QueueFormat, QueueFormatError,
    RecordingPackedQueueMemoryOrdering, classify_descriptor_state, packed_order_step,
};
