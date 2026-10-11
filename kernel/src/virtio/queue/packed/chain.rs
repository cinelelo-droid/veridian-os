//! Bounded read-side packed chain acquisition (VIO-7A).
//!
//! # Direct chains
//!
//! `NEXT` means "continue at the next **physical** ring position" (advancing with
//! wrap), never "use `id` as the next index". Every descriptor in the list must
//! carry `AVAIL`/`USED` flags consistent with its position's expected wrap; the
//! first descriptor is the publication gate and the rest are still validated. The
//! significant buffer id is the id of the **last** descriptor. Direction ordering
//! is zero-or-more device-readable followed by zero-or-more device-writable.
//!
//! A direct chain cannot pick arbitrary indices, but it can wrap past the end; a
//! chain longer than the queue size is rejected as
//! [`PackedChainError::ChainLongerThanQueue`].
//!
//! # Indirect tables
//!
//! An outer descriptor with `INDIRECT` requires `VIRTIO_F_INDIRECT_DESC`, must not
//! also set `NEXT`, and (per the packed rules) must not set `WRITE`. Its
//! `address`/`length` name a table of consecutive packed descriptors; `length` is
//! non-zero and a multiple of 16. Inside the table only `WRITE` is meaningful -
//! `NEXT`, `INDIRECT`, `AVAIL`, `USED` and `id` are reserved - and every entry
//! belongs to the list (there is no `NEXT`, hence no nested indirect and no cycle).

use core::fmt;

use crate::virtio::core::{
    GuestAddress, GuestMemory, GuestMemoryRange, MemoryAccess, MemoryDomainId, MemoryError,
    NegotiatedFeatures, OperationalDevice, VIRTIO_F_INDIRECT_DESC,
};

use super::descriptor::{PACKED_DESC_SIZE, PackedDescriptor};
use super::flags::{
    PACKED_DESC_F_AVAIL, PACKED_DESC_F_USED, PackedDescriptorFlags, PackedFlagsError,
};
use super::layout::{PackedArea, PackedConfigError, PackedQueueLayout};
use super::position::{PackedPositionError, PackedRingPosition, PackedWrapCounter};
use super::scratch::{
    PackedBufferDirection, PackedChainScratch, PackedDescriptorTableKind, PackedIntervalSlot,
    PackedScratchArea, PackedValidatedDescriptor,
};
use crate::virtio::queue::chain::MAX_INDIRECT_ENTRIES;
use crate::virtio::queue::format::{QueueFormat, require_packed_format};

use super::state::{
    ActivePackedQueue, PackedDescriptorState, PackedInFlight, PackedQueueMemoryOrdering,
    classify_raw_descriptor_state,
};

/// Spec total buffer length ceiling (chains must not exceed 2^32 bytes).
pub const PACKED_SPEC_MAX_TOTAL_BYTES: u64 = 1u64 << 32;

/// Packed chain validation errors (VIO-7A).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PackedChainError {
    /// Head position offset is out of bounds.
    HeadOutOfBounds {
        /// Offending offset.
        offset: u16,
        /// Queue size.
        queue_size: u16,
    },
    /// Memory domain mismatch before any guest access.
    MemoryDomainMismatch {
        /// Expected domain.
        expected: MemoryDomainId,
        /// Actual domain.
        actual: MemoryDomainId,
    },
    /// Descriptor read failed.
    DescriptorRead {
        /// Table kind.
        table: PackedDescriptorTableKind,
        /// Index.
        index: u16,
        /// Underlying error.
        source: MemoryError,
    },
    /// Payload memory validation failed.
    PayloadMemory {
        /// Table kind.
        table: PackedDescriptorTableKind,
        /// Index.
        index: u16,
        /// Underlying error.
        source: MemoryError,
    },
    /// Payload range overflowed.
    PayloadOverflow {
        /// Table kind.
        table: PackedDescriptorTableKind,
        /// Index.
        index: u16,
    },
    /// Descriptor flags invalid.
    InvalidFlags {
        /// Table kind.
        table: PackedDescriptorTableKind,
        /// Index.
        index: u16,
        /// Underlying error.
        source: PackedFlagsError,
    },
    /// Descriptor publication bits do not match the expected position/wrap.
    PublicationMismatch {
        /// Ring offset.
        index: u16,
    },
    /// Outer indirect descriptor also set `NEXT`.
    IndirectWithNext {
        /// Ring offset.
        index: u16,
    },
    /// Outer indirect descriptor set the reserved `WRITE` bit.
    IndirectOuterWrite {
        /// Ring offset.
        index: u16,
    },
    /// Indirect used without `VIRTIO_F_INDIRECT_DESC`.
    IndirectNotNegotiated,
    /// Indirect table length is zero.
    IndirectLengthZero {
        /// Outer ring offset.
        index: u16,
    },
    /// Indirect table length is not a multiple of 16.
    IndirectLengthNotMultiple {
        /// Outer ring offset.
        index: u16,
        /// Length.
        length: u32,
    },
    /// Indirect table address is not 16-byte aligned (mirrors the split
    /// walker's `IndirectAddressMisaligned`).
    IndirectAddressMisaligned {
        /// Outer ring offset.
        index: u16,
    },
    /// Indirect table entry count exceeds `MAX_INDIRECT_ENTRIES`
    /// (mirrors the split walker's `IndirectEntryCountTooLarge`).
    IndirectEntryCountTooLarge {
        /// Outer ring offset.
        index: u16,
        /// Declared entry count (saturated at `u32::MAX`).
        count: u32,
    },
    /// Indirect table range overflowed.
    IndirectRangeOverflow {
        /// Outer ring offset.
        index: u16,
    },
    /// Indirect table memory validation failed.
    IndirectTableMemoryRejected {
        /// Outer ring offset.
        index: u16,
        /// Underlying error.
        source: MemoryError,
    },
    /// A device-readable buffer appeared after a device-writable one.
    WriteBeforeRead {
        /// Offending index.
        index: u16,
    },
    /// Two buffers overlap dangerously (at least one device-writable).
    DangerousOverlap {
        /// First buffer index.
        a: u16,
        /// Second buffer index.
        b: u16,
    },
    /// Payload overlaps queue metadata (descriptor ring / event suppression).
    PayloadOverlapsQueueMetadata {
        /// Offending descriptor index.
        descriptor_index: u16,
        /// Region overlapped.
        area: PackedArea,
    },
    /// Payload overlaps the indirect table that owns it.
    PayloadOverlapsIndirectTable {
        /// Offending descriptor index.
        descriptor_index: u16,
    },
    /// Scratch capacity too small.
    ScratchTooSmall {
        /// Undersized area.
        area: PackedScratchArea,
        /// Needed capacity.
        need: usize,
        /// Available capacity.
        have: usize,
    },
    /// Chain descriptor limit reached.
    WorkLimit {
        /// Configured limit.
        limit: u32,
    },
    /// Chain byte limit reached.
    ByteLimit {
        /// Configured limit.
        limit: u64,
    },
    /// A direct chain wrapped past the whole queue (longer than the queue).
    ChainLongerThanQueue {
        /// Descriptors seen.
        count: u32,
        /// Queue size.
        queue_size: u16,
    },
    /// Limits failed validation.
    InvalidLimits,
    /// Position arithmetic failed.
    Position(super::position::PackedPositionError),
    /// Layout/config error.
    Config(PackedConfigError),
}

impl fmt::Display for PackedChainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HeadOutOfBounds { offset, queue_size } => {
                write!(
                    f,
                    "packed head offset {offset} out of bounds (size {queue_size})"
                )
            }
            Self::MemoryDomainMismatch { expected, actual } => write!(
                f,
                "packed chain memory domain mismatch (expected {}, actual {})",
                expected.get(),
                actual.get()
            ),
            Self::DescriptorRead {
                table,
                index,
                source,
            } => {
                write!(f, "packed {table:?} descriptor {index} read: {source}")
            }
            Self::PayloadMemory {
                table,
                index,
                source,
            } => {
                write!(f, "packed {table:?} descriptor {index} payload: {source}")
            }
            Self::PayloadOverflow { table, index } => {
                write!(f, "packed {table:?} descriptor {index} payload overflow")
            }
            Self::InvalidFlags {
                table,
                index,
                source,
            } => {
                write!(f, "packed {table:?} descriptor {index} flags: {source}")
            }
            Self::PublicationMismatch { index } => {
                write!(f, "packed descriptor {index} publication bits mismatch")
            }
            Self::IndirectWithNext { index } => {
                write!(f, "packed indirect descriptor {index} also has NEXT")
            }
            Self::IndirectOuterWrite { index } => {
                write!(f, "packed indirect descriptor {index} has reserved WRITE")
            }
            Self::IndirectNotNegotiated => write!(f, "packed indirect not negotiated"),
            Self::IndirectLengthZero { index } => {
                write!(f, "packed indirect table {index} has zero length")
            }
            Self::IndirectLengthNotMultiple { index, length } => {
                write!(
                    f,
                    "packed indirect table {index} length {length} not a multiple of 16"
                )
            }
            Self::IndirectAddressMisaligned { index } => {
                write!(f, "packed indirect table {index} address misaligned")
            }
            Self::IndirectEntryCountTooLarge { index, count } => write!(
                f,
                "packed indirect table {index} entry count {count} too large"
            ),
            Self::IndirectRangeOverflow { index } => {
                write!(f, "packed indirect table {index} range overflow")
            }
            Self::IndirectTableMemoryRejected { index, source } => {
                write!(f, "packed indirect table {index} memory: {source}")
            }
            Self::WriteBeforeRead { index } => {
                write!(f, "packed readable buffer after writable at {index}")
            }
            Self::DangerousOverlap { a, b } => {
                write!(f, "packed buffers {a} and {b} overlap dangerously")
            }
            Self::PayloadOverlapsQueueMetadata {
                descriptor_index,
                area,
            } => write!(f, "packed buffer {descriptor_index} overlaps {area}"),
            Self::PayloadOverlapsIndirectTable { descriptor_index } => {
                write!(
                    f,
                    "packed buffer {descriptor_index} overlaps its indirect table"
                )
            }
            Self::ScratchTooSmall { area, need, have } => {
                write!(
                    f,
                    "packed scratch {area:?} too small (need {need}, have {have})"
                )
            }
            Self::WorkLimit { limit } => write!(f, "packed chain work limit {limit}"),
            Self::ByteLimit { limit } => write!(f, "packed chain byte limit {limit}"),
            Self::ChainLongerThanQueue { count, queue_size } => {
                write!(f, "packed chain longer than queue ({count} > {queue_size})")
            }
            Self::InvalidLimits => write!(f, "packed chain limits invalid"),
            Self::Position(e) => write!(f, "packed position: {e}"),
            Self::Config(e) => write!(f, "packed config: {e}"),
        }
    }
}

impl From<PackedConfigError> for PackedChainError {
    fn from(value: PackedConfigError) -> Self {
        Self::Config(value)
    }
}

/// Exclusive packed acquisition errors (VIO-7A-R1).
///
/// The authority checks run **in this exact order** on every
/// [`ActivePackedQueue::acquire_next`] call, before any guest data influences
/// control flow.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PackedAcquireError {
    /// Device is not operational (`DRIVER_OK` etc. not satisfied).
    NotOperational,
    /// Operational proof carries a different device identity than the queue owner.
    DeviceBindingMismatch,
    /// Operational proof was issued for a different lifecycle epoch than the
    /// queue owner binding (stale proof after a device reset).
    EpochMismatch,
    /// The accepted negotiation proof does not contain `VIRTIO_F_RING_PACKED`
    /// (the queue epoch is not packed).
    PackedFeatureNotNegotiated,
    /// Memory handle belongs to a different address-space domain than the one
    /// committed at activation.
    MemoryDomainMismatch {
        /// Expected domain.
        expected: MemoryDomainId,
        /// Actual domain.
        actual: MemoryDomainId,
    },
    /// Another chain lease is live (or leaked via `core::mem::forget`).
    AlreadyInFlight,
    /// Chain validation error after the head was observed available at the cursor.
    Chain(PackedChainError),
}

impl fmt::Display for PackedAcquireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotOperational => write!(f, "device is not operational"),
            Self::DeviceBindingMismatch => {
                write!(f, "operational proof device does not own this packed queue")
            }
            Self::EpochMismatch => write!(f, "operational proof epoch is stale for this queue"),
            Self::PackedFeatureNotNegotiated => {
                write!(f, "VIRTIO_F_RING_PACKED was not negotiated for this epoch")
            }
            Self::MemoryDomainMismatch { expected, actual } => write!(
                f,
                "packed queue memory domain mismatch (expected {}, actual {})",
                expected.get(),
                actual.get()
            ),
            Self::AlreadyInFlight => write!(f, "a packed chain lease is already in flight"),
            Self::Chain(e) => write!(f, "packed chain: {e}"),
        }
    }
}

/// Outcome of an exclusive packed acquisition (VIO-7A-R1).
pub enum PackedAcquireOutcome<'queue, 'scratch, 'buf> {
    /// No descriptor is published at the current queue cursor. No state was
    /// staged and no in-flight marker exists.
    Empty,
    /// One validated chain lease was granted (the queue cannot grant another
    /// until this one is dropped).
    Acquired(PackedChainLease<'queue, 'scratch, 'buf>),
}

impl<'queue, 'scratch, 'buf> core::fmt::Debug for PackedAcquireOutcome<'queue, 'scratch, 'buf> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Empty => f.debug_tuple("Empty").finish(),
            Self::Acquired(lease) => f.debug_tuple("Acquired").field(lease).finish(),
        }
    }
}

/// Work limits for one packed chain walk.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PackedChainLimits {
    max_descriptors: u32,
    max_total_bytes: u64,
}

impl PackedChainLimits {
    /// Validate limits.
    ///
    /// `max_descriptors` must be `> 0` and `<= queue_size`; `max_total_bytes` must
    /// be `> 0` and `<= 2^32`.
    pub fn new(
        queue_size: u16,
        max_descriptors: u32,
        max_total_bytes: u64,
    ) -> Result<Self, PackedChainError> {
        if max_descriptors == 0 || max_total_bytes == 0 {
            return Err(PackedChainError::InvalidLimits);
        }
        if max_descriptors > u32::from(queue_size) {
            return Err(PackedChainError::InvalidLimits);
        }
        if max_total_bytes > PACKED_SPEC_MAX_TOTAL_BYTES {
            return Err(PackedChainError::InvalidLimits);
        }
        Ok(Self {
            max_descriptors,
            max_total_bytes,
        })
    }

    /// Full-queue defaults.
    pub fn for_queue(queue_size: u16) -> Result<Self, PackedChainError> {
        Self::new(
            queue_size,
            u32::from(queue_size),
            PACKED_SPEC_MAX_TOTAL_BYTES,
        )
    }

    /// Maximum descriptors.
    #[inline]
    #[must_use]
    pub const fn max_descriptors(self) -> u32 {
        self.max_descriptors
    }

    /// Maximum total bytes.
    #[inline]
    #[must_use]
    pub const fn max_total_bytes(self) -> u64 {
        self.max_total_bytes
    }
}

/// Mutable parse state threaded through the walk.
struct ParseState {
    count: u32,
    staging: usize,
    interval_len: usize,
    readable_count: u16,
    writable_count: u16,
    readable_bytes: u64,
    writable_bytes: u64,
    total_bytes: u64,
    seen_write: bool,
    buffer_id: u16,
    /// Active indirect table range (payload must not overlap it).
    indirect_table: Option<GuestMemoryRange>,
}

impl ParseState {
    fn new() -> Self {
        Self {
            count: 0,
            staging: 0,
            interval_len: 0,
            readable_count: 0,
            writable_count: 0,
            readable_bytes: 0,
            writable_bytes: 0,
            total_bytes: 0,
            seen_write: false,
            buffer_id: 0,
            indirect_table: None,
        }
    }
}

/// Crate-internal result of a validated walk (statistics carried by the lease).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ParsedChainStats {
    pub(crate) head: PackedRingPosition,
    pub(crate) descriptor_count: u16,
    pub(crate) buffer_id: u16,
    pub(crate) readable_count: u16,
    pub(crate) writable_count: u16,
    pub(crate) readable_bytes: u64,
    pub(crate) writable_bytes: u64,
}

impl ActivePackedQueue {
    /// **The single public packed chain acquisition verb** (VIO-7A-R1).
    ///
    /// Authority requirements, in order:
    ///
    /// 1. `operational.status_machine().may_process_queues()`;
    /// 2. operational proof device matches the queue owner device
    ///    ([`PackedAcquireError::DeviceBindingMismatch`]);
    /// 3. operational proof epoch matches the queue owner epoch
    ///    ([`PackedAcquireError::EpochMismatch`] - the negotiation id identity is
    ///    already enforced by `OperationalDevice` construction);
    /// 4. the accepted negotiation selected the packed format for this epoch
    ///    ([`PackedAcquireError::PackedFeatureNotNegotiated`]);
    /// 5. `memory` belongs to the domain committed at activation;
    /// 6. no other lease is live or leaked ([`PackedAcquireError::AlreadyInFlight`]).
    ///
    /// The head is **always** `self.runtime().next_available()`; the caller cannot
    /// pick a position. Availability is classified from the raw `AVAIL`/`USED`
    /// bits before any reserved-bit validation (AR1-08): an unavailable head
    /// yields [`PackedAcquireOutcome::Empty`] even if reserved bits are set.
    ///
    /// Requires `&mut self` so at most one [`PackedChainLease`] exists per queue
    /// at a time. VIO-7A-R1 has no commit path: dropping the lease aborts (the
    /// cursor does not advance, scratch is cleared, no guest memory is written).
    #[allow(clippy::too_many_arguments)]
    pub fn acquire_next<'q, 's, 'b: 's, M: GuestMemory, O: PackedQueueMemoryOrdering>(
        &'q mut self,
        operational: &OperationalDevice<'_, '_>,
        memory: &M,
        limits: PackedChainLimits,
        scratch: &'s mut PackedChainScratch<'b>,
        ordering: &O,
    ) -> Result<PackedAcquireOutcome<'q, 's, 'b>, PackedAcquireError> {
        // 1-3. Lifecycle binding: operational status, exact device, exact epoch.
        if !operational.status_machine().may_process_queues() {
            return Err(PackedAcquireError::NotOperational);
        }
        let owner = self.device_owner();
        let binding = operational.binding();
        if binding.device_id() != owner.device_id() {
            return Err(PackedAcquireError::DeviceBindingMismatch);
        }
        if binding.epoch() != owner.epoch() {
            return Err(PackedAcquireError::EpochMismatch);
        }

        // 4. Exact format binding from the accepted negotiation proof (the
        //    negotiation id identity is enforced by `OperationalDevice`).
        //    VIO-7A-R2: use the unified format gate.
        require_packed_format(operational)
            .map_err(|_| PackedAcquireError::PackedFeatureNotNegotiated)?;
        let features = operational.features();

        // 5. Memory domain committed at activation.
        let actual = memory.domain_id();
        if actual != self.memory_domain() {
            return Err(PackedAcquireError::MemoryDomainMismatch {
                expected: self.memory_domain(),
                actual,
            });
        }

        // 6. Exclusive authority: at most one lease per queue.
        if self.runtime.in_flight.is_some() {
            return Err(PackedAcquireError::AlreadyInFlight);
        }

        // 7. Availability-first probe of the cursor position (no reserved
        //    validation on a slot that is not a current publication).
        let head = self.runtime.next_available;
        let desc_addr = self
            .layout()
            .descriptor_slot_address(head.offset())
            .map_err(|e| PackedAcquireError::Chain(PackedChainError::Config(e)))?;
        let flags_addr = desc_addr.checked_add(14).map_err(|_| {
            PackedAcquireError::Chain(PackedChainError::Config(PackedConfigError::RangeOverflow {
                area: PackedArea::DescriptorRing,
            }))
        })?;
        let mut fb = [0u8; 2];
        memory.read_bytes(flags_addr, &mut fb).map_err(|source| {
            PackedAcquireError::Chain(PackedChainError::DescriptorRead {
                table: PackedDescriptorTableKind::Direct,
                index: head.offset(),
                source,
            })
        })?;
        let state = classify_raw_descriptor_state(u16::from_le_bytes(fb), head.wrap());
        if state != PackedDescriptorState::Available {
            return Ok(PackedAcquireOutcome::Empty);
        }

        // 8. Full validation under the negotiated proof (private parser only).
        let stats = self
            .parse_packed_chain(head, features, memory, limits, scratch, ordering, false)
            .map_err(PackedAcquireError::Chain)?;

        // 9. Record the in-flight marker and hand over the exclusive lease.
        self.runtime.in_flight = Some(PackedInFlight {
            head,
            descriptor_count: stats.descriptor_count,
            buffer_id: stats.buffer_id,
        });
        Ok(PackedAcquireOutcome::Acquired(PackedChainLease {
            queue: self,
            scratch,
            head: stats.head,
            descriptor_count: stats.descriptor_count,
            buffer_id: stats.buffer_id,
            readable_count: stats.readable_count,
            writable_count: stats.writable_count,
            readable_bytes: stats.readable_bytes,
            writable_bytes: stats.writable_bytes,
        }))
    }

    /// Parse and fully validate the packed descriptor chain starting at `head`.
    ///
    /// **Crate-private**: the only public acquisition path is
    /// [`Self::acquire_next`], which feeds this walker the queue's own cursor and
    /// the accepted negotiation proof. `head` is never caller-chosen in public
    /// API terms; the argument exists only so the authenticated acquisition can
    /// pin the exact position it already probed.
    ///
    /// The acquire barrier is applied once, after the first descriptor is
    /// observed `Available` (and validated), before any descriptor body /
    /// subsequent descriptor is read. On any error the scratch is aborted
    /// (`committed_len` returns to `0`) and no statistics are produced.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn parse_packed_chain<M: GuestMemory, O: PackedQueueMemoryOrdering>(
        &self,
        head: PackedRingPosition,
        features: NegotiatedFeatures<'_>,
        memory: &M,
        limits: PackedChainLimits,
        scratch: &mut PackedChainScratch<'_>,
        ordering: &O,
        barrier_done: bool,
    ) -> Result<ParsedChainStats, PackedChainError> {
        // Domain check FIRST - before any guest memory access.
        let actual = memory.domain_id();
        if actual != self.memory_domain() {
            return Err(PackedChainError::MemoryDomainMismatch {
                expected: self.memory_domain(),
                actual,
            });
        }

        scratch.reset_for_parse();

        let need = limits.max_descriptors as usize;
        check_scratch(scratch, need)?;

        if head.offset() >= self.size().get() {
            return Err(PackedChainError::HeadOutOfBounds {
                offset: head.offset(),
                queue_size: self.size().get(),
            });
        }

        let mut st = ParseState::new();
        let result = self.walk_direct(
            head,
            features,
            memory,
            limits,
            scratch,
            ordering,
            barrier_done,
            &mut st,
        );
        match result {
            Ok(()) => {
                detect_packed_overlaps(scratch, st.interval_len)?;
                scratch.set_committed_len(st.staging);
                // A-VIRT-1-6 (documented): the u16 counters cannot wrap
                // — the acquire bound caps descriptor totals at
                // queue_size (≤32768), inside half the u16 range.
                Ok(ParsedChainStats {
                    head,
                    descriptor_count: st.readable_count + st.writable_count,
                    buffer_id: st.buffer_id,
                    readable_count: st.readable_count,
                    writable_count: st.writable_count,
                    readable_bytes: st.readable_bytes,
                    writable_bytes: st.writable_bytes,
                })
            }
            Err(e) => {
                scratch.abort();
                Err(e)
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn walk_direct<M: GuestMemory, O: PackedQueueMemoryOrdering>(
        &self,
        head: PackedRingPosition,
        features: NegotiatedFeatures<'_>,
        memory: &M,
        limits: PackedChainLimits,
        scratch: &mut PackedChainScratch<'_>,
        ordering: &O,
        mut barrier_done: bool,
        st: &mut ParseState,
    ) -> Result<(), PackedChainError> {
        let size = self.size();
        let qsz = size.get();
        let layout = self.layout();
        let mut pos = head;

        loop {
            // A direct chain that wraps past the whole queue is a cycle-equivalent.
            // This structural limit takes precedence over the configured work limit
            // at `count == queue_size` so an endlessly-wrapping chain is classified
            // as ChainLongerThanQueue rather than WorkLimit.
            if st.count >= u32::from(qsz) {
                return Err(PackedChainError::ChainLongerThanQueue {
                    count: st.count,
                    queue_size: qsz,
                });
            }
            if st.count >= limits.max_descriptors {
                return Err(PackedChainError::WorkLimit {
                    limit: limits.max_descriptors,
                });
            }

            let desc_addr = layout.descriptor_slot_address(pos.offset())?;

            // Read ONLY the flags first.
            let flags_addr = desc_addr.checked_add(14).map_err(|_| {
                PackedChainError::Config(PackedConfigError::RangeOverflow {
                    area: PackedArea::DescriptorRing,
                })
            })?;
            let mut fb = [0u8; 2];
            memory.read_bytes(flags_addr, &mut fb).map_err(|source| {
                PackedChainError::DescriptorRead {
                    table: PackedDescriptorTableKind::Direct,
                    index: pos.offset(),
                    source,
                }
            })?;
            let flags_raw = u16::from_le_bytes(fb);

            // Publication gate (availability-first, AR1-08): classify AVAIL/USED
            // against the expected wrap WITHOUT validating reserved bits. Bits on
            // a descriptor that does not carry a current publication are ignored.
            let state = classify_raw_descriptor_state(flags_raw, pos.wrap());
            if state != PackedDescriptorState::Available {
                return Err(PackedChainError::PublicationMismatch {
                    index: pos.offset(),
                });
            }

            // The descriptor claims publication at this position: validate
            // reserved bits only now.
            let flags = PackedDescriptorFlags::from_raw_direct(flags_raw).map_err(|source| {
                PackedChainError::InvalidFlags {
                    table: PackedDescriptorTableKind::Direct,
                    index: pos.offset(),
                    source,
                }
            })?;

            // Acquire barrier once, after the first available (and validated)
            // detection, before any descriptor body is read.
            if !barrier_done {
                ordering.acquire_after_available_flag();
                barrier_done = true;
            }

            // Only now read address / length / id.
            let mut body = [0u8; 14];
            memory.read_bytes(desc_addr, &mut body).map_err(|source| {
                PackedChainError::DescriptorRead {
                    table: PackedDescriptorTableKind::Direct,
                    index: pos.offset(),
                    source,
                }
            })?;
            let addr = GuestAddress::new(u64::from_le_bytes([
                body[0], body[1], body[2], body[3], body[4], body[5], body[6], body[7],
            ]));
            let len = u32::from_le_bytes([body[8], body[9], body[10], body[11]]);
            // A-VIRT-1-3 (documented): the entry's `id` is decoded for
            // the record and deliberately not MBZ-enforced — a
            // tolerant parse; the kernel consumes only addr/len.
            let id = u16::from_le_bytes([body[12], body[13]]);

            if flags.is_indirect() {
                if flags.has_next() {
                    return Err(PackedChainError::IndirectWithNext {
                        index: pos.offset(),
                    });
                }
                if flags.is_write() {
                    return Err(PackedChainError::IndirectOuterWrite {
                        index: pos.offset(),
                    });
                }
                features
                    .require(VIRTIO_F_INDIRECT_DESC)
                    .map_err(|_| PackedChainError::IndirectNotNegotiated)?;
                st.count += 1; // outer descriptor counts as work
                st.buffer_id = id; // the outer descriptor is the list's id
                self.walk_indirect(pos.offset(), addr, len, memory, limits, layout, scratch, st)?;
                break; // an indirect descriptor ends the chain (no NEXT)
            }

            // Direct buffer.
            self.push_payload(
                memory,
                PackedDescriptorTableKind::Direct,
                pos.offset(),
                addr,
                len,
                flags.is_write(),
                id,
                layout,
                limits,
                scratch,
                st,
            )?;
            st.buffer_id = id; // last direct descriptor's id wins
            st.count += 1;

            if flags.has_next() {
                pos = pos.advance(size, 1).map_err(PackedChainError::Position)?;
            } else {
                break;
            }
        }

        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn walk_indirect<M: GuestMemory>(
        &self,
        outer_index: u16,
        table_addr: GuestAddress,
        table_len: u32,
        memory: &M,
        limits: PackedChainLimits,
        layout: PackedQueueLayout,
        scratch: &mut PackedChainScratch<'_>,
        st: &mut ParseState,
    ) -> Result<(), PackedChainError> {
        if table_len == 0 {
            return Err(PackedChainError::IndirectLengthZero { index: outer_index });
        }
        if table_len % (PACKED_DESC_SIZE as u32) != 0 {
            return Err(PackedChainError::IndirectLengthNotMultiple {
                index: outer_index,
                length: table_len,
            });
        }
        // corr-w25-virtio (F-VIO-4): the split walker's two indirect-table
        // guards were missing here -- the table address must be
        // 16-byte aligned, and the declared entry count must not exceed
        // `MAX_INDIRECT_ENTRIES`, or the whole declared span (up to
        // ~4GiB) is handed to `validate_range` on every acquire attempt.
        if table_addr
            .require_aligned_to(PACKED_DESC_SIZE)
            .is_err()
        {
            return Err(PackedChainError::IndirectAddressMisaligned {
                index: outer_index,
            });
        }
        let entries_u64 = u64::from(table_len) / PACKED_DESC_SIZE;
        if entries_u64 > u64::from(MAX_INDIRECT_ENTRIES) {
            return Err(PackedChainError::IndirectEntryCountTooLarge {
                index: outer_index,
                count: entries_u64.min(u64::from(u32::MAX)) as u32,
            });
        }
        let table_len_u64 = u64::from(table_len);
        let table_range = GuestMemoryRange::new(table_addr, table_len_u64)
            .map_err(|_| PackedChainError::IndirectRangeOverflow { index: outer_index })?;
        // Table must be device-readable.
        memory
            .validate_range(table_addr, table_len_u64, MemoryAccess::Read)
            .map_err(|source| PackedChainError::IndirectTableMemoryRejected {
                index: outer_index,
                source,
            })?;
        // Table must not overlap queue metadata.
        check_metadata(outer_index, table_range, layout)?;

        let entries = (table_len / (PACKED_DESC_SIZE as u32)) as usize;
        st.indirect_table = Some(table_range);

        // All entries belong to the list (no NEXT in packed tables).
        for i in 0..entries {
            if st.count >= limits.max_descriptors {
                return Err(PackedChainError::WorkLimit {
                    limit: limits.max_descriptors,
                });
            }
            let idx = u16::try_from(i).unwrap_or(u16::MAX);
            let off = (i as u64)
                .checked_mul(PACKED_DESC_SIZE)
                .ok_or(PackedChainError::IndirectRangeOverflow { index: outer_index })?;
            let entry_addr = table_addr
                .checked_add(off)
                .map_err(|_| PackedChainError::IndirectRangeOverflow { index: outer_index })?;
            let mut bytes = [0u8; 16];
            memory
                .read_bytes(entry_addr, &mut bytes)
                .map_err(|source| PackedChainError::DescriptorRead {
                    table: PackedDescriptorTableKind::Indirect,
                    index: idx,
                    source,
                })?;
            // decode_indirect_entry rejects NEXT / INDIRECT (nested) / AVAIL / USED.
            let entry = PackedDescriptor::decode_indirect_entry(&bytes).map_err(|source| {
                PackedChainError::InvalidFlags {
                    table: PackedDescriptorTableKind::Indirect,
                    index: idx,
                    source,
                }
            })?;

            self.push_payload(
                memory,
                PackedDescriptorTableKind::Indirect,
                idx,
                entry.address(),
                entry.length(),
                entry.flags().is_write(),
                entry.id(),
                layout,
                limits,
                scratch,
                st,
            )?;
            st.count += 1;
        }

        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn push_payload<M: GuestMemory>(
        &self,
        memory: &M,
        table: PackedDescriptorTableKind,
        index: u16,
        addr: GuestAddress,
        length: u32,
        writable: bool,
        id: u16,
        layout: PackedQueueLayout,
        limits: PackedChainLimits,
        scratch: &mut PackedChainScratch<'_>,
        st: &mut ParseState,
    ) -> Result<(), PackedChainError> {
        // Byte limit (checked).
        let new_total =
            st.total_bytes
                .checked_add(u64::from(length))
                .ok_or(PackedChainError::ByteLimit {
                    limit: limits.max_total_bytes,
                })?;
        if new_total > limits.max_total_bytes {
            return Err(PackedChainError::ByteLimit {
                limit: limits.max_total_bytes,
            });
        }

        // Direction ordering: readable after writable is rejected.
        if writable {
            st.seen_write = true;
        } else if st.seen_write {
            return Err(PackedChainError::WriteBeforeRead { index });
        }
        st.total_bytes = new_total;

        if length > 0 {
            let prange = GuestMemoryRange::new(addr, u64::from(length))
                .map_err(|_| PackedChainError::PayloadOverflow { table, index })?;
            // Payload must not overlap queue metadata.
            check_metadata(index, prange, layout)?;
            // Payload must not overlap the owning indirect table.
            if let Some(tr) = st.indirect_table {
                if prange.overlaps(tr).unwrap_or(false) {
                    return Err(PackedChainError::PayloadOverlapsIndirectTable {
                        descriptor_index: index,
                    });
                }
            }
            // Permission check.
            let access = if writable {
                MemoryAccess::Write
            } else {
                MemoryAccess::Read
            };
            memory
                .validate_range(addr, u64::from(length), access)
                .map_err(|source| PackedChainError::PayloadMemory {
                    table,
                    index,
                    source,
                })?;

            // Record interval for overlap detection — a full intervals
            // buffer refuses typed, never silently drops a buffer's
            // range (A-VIRT-1-1).
            if st.interval_len >= scratch.intervals_mut().len() {
                return Err(PackedChainError::ScratchTooSmall {
                    area: PackedScratchArea::Intervals,
                    need: st.interval_len + 1,
                    have: scratch.intervals_mut().len(),
                });
            }
            let end = addr
                .checked_end(u64::from(length))
                .map_err(|_| PackedChainError::PayloadOverflow { table, index })?;
            scratch.intervals_mut()[st.interval_len] = PackedIntervalSlot {
                start: addr.raw(),
                end: end.raw(),
                out_index: index,
                writable,
            };
            st.interval_len += 1;
        }

        // Stage the validated descriptor.
        if st.staging >= scratch.slots_mut().len() {
            return Err(PackedChainError::ScratchTooSmall {
                area: PackedScratchArea::Descriptors,
                need: st.staging + 1,
                have: scratch.slots_mut().len(),
            });
        }
        let direction = if writable {
            PackedBufferDirection::DeviceWritable
        } else {
            PackedBufferDirection::DeviceReadable
        };
        scratch.slots_mut()[st.staging].set(PackedValidatedDescriptor::new(
            addr, length, direction, table, index, id,
        ));
        st.staging += 1;

        if writable {
            st.writable_count += 1;
            st.writable_bytes += u64::from(length);
        } else {
            st.readable_count += 1;
            st.readable_bytes += u64::from(length);
        }

        Ok(())
    }
}

fn check_scratch(scratch: &PackedChainScratch<'_>, need: usize) -> Result<(), PackedChainError> {
    if scratch.slots().len() < need {
        return Err(PackedChainError::ScratchTooSmall {
            area: PackedScratchArea::Descriptors,
            need,
            have: scratch.slots().len(),
        });
    }
    if scratch.intervals().len() < need {
        return Err(PackedChainError::ScratchTooSmall {
            area: PackedScratchArea::Intervals,
            need,
            have: scratch.intervals().len(),
        });
    }
    if scratch.event_buf().len() < need.saturating_mul(2) {
        return Err(PackedChainError::ScratchTooSmall {
            area: PackedScratchArea::SortScratch,
            need: need.saturating_mul(2),
            have: scratch.event_buf().len(),
        });
    }
    Ok(())
}

/// Reject a payload/table range that overlaps any queue metadata region.
fn check_metadata(
    index: u16,
    range: GuestMemoryRange,
    layout: PackedQueueLayout,
) -> Result<(), PackedChainError> {
    for (region, area) in [
        (layout.descriptor_ring(), PackedArea::DescriptorRing),
        (layout.driver_event(), PackedArea::DriverEvent),
        (layout.device_event(), PackedArea::DeviceEvent),
    ] {
        if range.overlaps(region).unwrap_or(false) {
            return Err(PackedChainError::PayloadOverlapsQueueMetadata {
                descriptor_index: index,
                area,
            });
        }
    }
    Ok(())
}

/// Detect dangerous buffer overlaps (at least one device-writable) via a sweep line.
///
/// Bounded by the scratch interval/event capacity; comparisons are counted for
/// diagnostics. Read/read overlaps are permitted. Events encode the coordinate in
/// `start`, the buffer descriptor index in `out_index`, the writable flag in
/// `writable`, and start-vs-end in the high bit of `end` (end events sort before
/// start events at an equal coordinate so half-open adjacent ranges do not clash).
fn detect_packed_overlaps(
    scratch: &mut PackedChainScratch<'_>,
    interval_len: usize,
) -> Result<(), PackedChainError> {
    if interval_len < 2 {
        return Ok(());
    }
    let ev_needed = interval_len.saturating_mul(2);
    if scratch.event_buf_mut().len() < ev_needed {
        return Err(PackedChainError::ScratchTooSmall {
            area: PackedScratchArea::SortScratch,
            need: ev_needed,
            have: scratch.event_buf_mut().len(),
        });
    }

    // Snapshot intervals into the event buffer (two events per interval).
    const END_BIT: u64 = 1u64 << 63;
    for i in 0..interval_len {
        let iv = scratch.intervals_mut()[i];
        let e = i * 2;
        scratch.event_buf_mut()[e] = PackedIntervalSlot {
            start: iv.start,
            end: 0, // start event
            out_index: iv.out_index,
            writable: iv.writable,
        };
        scratch.event_buf_mut()[e + 1] = PackedIntervalSlot {
            start: iv.end,
            end: END_BIT, // end event
            out_index: iv.out_index,
            writable: iv.writable,
        };
    }

    // Heapsort by (coordinate, kind) with end (kind 0) before start
    // (kind 1) — the split side's O(n log n) algorithm (F-VIRT-1-5): a
    // quadratic kernel spin per acquire is engineered out.
    let mut comparisons = 0u64;
    heapsort_events(
        &mut scratch.event_buf_mut()[..ev_needed],
        &mut comparisons,
    );
    scratch.bump_comparisons(comparisons);

    // Sweep.
    let mut active_total = 0u32;
    let mut active_writable = 0u32;
    let mut last_active_idx = 0u16;
    let mut last_active_writable_idx = 0u16;

    for k in 0..ev_needed {
        let ev = scratch.event_buf_mut()[k];
        let is_end = ev.end & END_BIT != 0;
        let idx = ev.out_index;
        let writable = ev.writable;
        if is_end {
            active_total = active_total.saturating_sub(1);
            if writable {
                active_writable = active_writable.saturating_sub(1);
            }
        } else {
            if writable && active_total > 0 {
                return Err(PackedChainError::DangerousOverlap {
                    a: idx,
                    b: last_active_idx,
                });
            }
            if !writable && active_writable > 0 {
                return Err(PackedChainError::DangerousOverlap {
                    a: idx,
                    b: last_active_writable_idx,
                });
            }
            active_total += 1;
            last_active_idx = idx;
            if writable {
                active_writable += 1;
                last_active_writable_idx = idx;
            }
        }
    }

    Ok(())
}

/// Sort key `(coordinate, kind)`; end events (kind 0) precede start events (kind 1)
/// at an equal coordinate so half-open `[start, end)` ranges that merely touch do
/// not register as overlaps.
fn event_key(ev: &PackedIntervalSlot) -> (u64, u8) {
    let kind = if ev.end >> 63 != 0 { 0u8 } else { 1u8 };
    (ev.start, kind)
}

/// Order two events by `(coordinate, kind)`, counting comparisons.
fn event_less(x: &PackedIntervalSlot, y: &PackedIntervalSlot, comps: &mut u64) -> bool {
    *comps = match comps.checked_add(1) {
        Some(v) => v,
        None => u64::MAX,
    };
    event_key(x) < event_key(y)
}

fn sift_down(a: &mut [PackedIntervalSlot], mut root: usize, end: usize, comps: &mut u64) {
    loop {
        let left = 2 * root + 1;
        if left >= end {
            break;
        }
        let mut swap = root;
        if event_less(&a[swap], &a[left], comps) {
            swap = left;
        }
        let right = left + 1;
        if right < end && event_less(&a[swap], &a[right], comps) {
            swap = right;
        }
        if swap == root {
            break;
        }
        a.swap(root, swap);
        root = swap;
    }
}

/// O(n log n) sort of the event buffer — the split side's algorithm
/// (F-VIRT-1-5). The event count is bounded by 2·queue_size and a
/// quadratic kernel spin per acquire is engineered out.
fn heapsort_events(a: &mut [PackedIntervalSlot], comps: &mut u64) {
    let n = a.len();
    if n < 2 {
        return;
    }
    for i in (0..n / 2).rev() {
        sift_down(a, i, n, comps);
    }
    for end in (1..n).rev() {
        a.swap(0, end);
        sift_down(a, 0, end, comps);
    }
}

/// GPA-free diagnostic view of one staged descriptor (VIO-7A-R1).
///
/// Carries only length/direction/table-kind/index. There is deliberately **no**
/// guest address, no buffer id and no flag bits: backends must never observe raw
/// GPAs through the authority path.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PackedDescriptorSummary {
    length: u32,
    direction: PackedBufferDirection,
    table: PackedDescriptorTableKind,
    index: u16,
}

impl PackedDescriptorSummary {
    /// Buffer length in bytes.
    #[inline]
    #[must_use]
    pub const fn length(&self) -> u32 {
        self.length
    }

    /// Direction from the device perspective.
    #[inline]
    #[must_use]
    pub const fn direction(&self) -> PackedBufferDirection {
        self.direction
    }

    /// Which table the descriptor lives in.
    #[inline]
    #[must_use]
    pub const fn table(&self) -> PackedDescriptorTableKind {
        self.table
    }

    /// Ring offset (direct) or table entry index (indirect).
    #[inline]
    #[must_use]
    pub const fn index(&self) -> u16 {
        self.index
    }
}

/// The single exclusive packed chain authority (VIO-7A-R1).
///
/// Only constructible by [`ActivePackedQueue::acquire_next`]. Not `Clone`, not
/// `Copy`, no public constructor. Holds an **exclusive** borrow of the queue
/// (blocking any second lease, reset, or reconfiguration at the type level) and
/// an exclusive borrow of the scratch (cleared on drop). A leaked lease leaves
/// the queue's in-flight marker set, which blocks further acquisition at
/// runtime until a device reset.
///
/// VIO-7A-R1 has no commit: drop = abort. Dropping the lease clears the scratch
/// and the queue's in-flight marker, does **not** advance the cursor, does not
/// publish USED, and never writes guest memory.
///
/// VIO-7A-R2: [`Debug`] redacts raw GPAs and internal scratch; only head,
/// descriptor counts, buffer_id, byte counts, and memory_domain are shown.
///
/// ```compile_fail
/// use virtio_queue::packed::PackedChainLease;
/// fn assert_clone<T: Clone>(_: &T) {}
/// fn demo(c: &PackedChainLease<'_, '_, '_>) {
///     assert_clone(c);
/// }
/// ```
///
/// ```compile_fail
/// use virtio_queue::packed::PackedChainLease;
/// // The VIO-6/VIO-7A draft accessor `get()` no longer exists on the authority.
/// fn leak(c: &PackedChainLease<'_, '_, '_>) {
///     let _d = c.get(0).unwrap();
/// }
/// ```
///
/// ```compile_fail
/// use virtio_queue::packed::PackedChainLease;
/// // Summaries carry no raw GPA.
/// fn leak(c: &PackedChainLease<'_, '_, '_>) {
///     let _gpa = c.descriptor_summary(0).unwrap().address();
/// }
/// ```
///
/// ```compile_fail
/// use virtio_queue::packed::PackedReadableBuffer;
/// // Direction-safe proxies never expose the raw GPA.
/// fn leak(b: &PackedReadableBuffer<'_>) {
///     let _gpa = b.address();
/// }
/// ```
pub struct PackedChainLease<'queue, 'scratch, 'buf> {
    queue: &'queue mut ActivePackedQueue,
    scratch: &'scratch mut PackedChainScratch<'buf>,
    head: PackedRingPosition,
    descriptor_count: u16,
    buffer_id: u16,
    readable_count: u16,
    writable_count: u16,
    readable_bytes: u64,
    writable_bytes: u64,
}

impl Drop for PackedChainLease<'_, '_, '_> {
    fn drop(&mut self) {
        self.scratch.clear_committed_authority();
        self.queue.runtime.in_flight = None;
    }
}

impl<'queue, 'scratch, 'buf> core::fmt::Debug for PackedChainLease<'queue, 'scratch, 'buf> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("PackedChainLease")
            .field("head", &self.head)
            .field("descriptor_count", &self.descriptor_count)
            .field("buffer_id", &self.buffer_id)
            .field("readable_count", &self.readable_count)
            .field("writable_count", &self.writable_count)
            .field("readable_bytes", &self.readable_bytes)
            .field("writable_bytes", &self.writable_bytes)
            .field("memory_domain", &self.queue.memory_domain())
            .finish_non_exhaustive()
    }
}

impl PackedChainLease<'_, '_, '_> {
    /// Head ring position of the chain.
    #[inline]
    #[must_use]
    pub const fn head(&self) -> PackedRingPosition {
        self.head
    }

    /// Total number of buffers in the chain.
    #[inline]
    #[must_use]
    pub const fn descriptor_count(&self) -> u16 {
        self.descriptor_count
    }

    /// Significant buffer id (the last direct descriptor's id, or the outer
    /// descriptor's id for an indirect chain).
    #[inline]
    #[must_use]
    pub const fn buffer_id(&self) -> u16 {
        self.buffer_id
    }

    /// Number of device-readable buffers.
    #[inline]
    #[must_use]
    pub const fn readable_count(&self) -> u16 {
        self.readable_count
    }

    /// Number of device-writable buffers.
    #[inline]
    #[must_use]
    pub const fn writable_count(&self) -> u16 {
        self.writable_count
    }

    /// Total device-readable bytes.
    #[inline]
    #[must_use]
    pub const fn readable_bytes(&self) -> u64 {
        self.readable_bytes
    }

    /// Total device-writable bytes.
    #[inline]
    #[must_use]
    pub const fn writable_bytes(&self) -> u64 {
        self.writable_bytes
    }

    /// Number of buffers (alias).
    #[inline]
    #[must_use]
    pub const fn len(&self) -> usize {
        self.descriptor_count as usize
    }

    /// Whether the chain is empty.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.descriptor_count == 0
    }

    /// GPA-free diagnostic summary of the staged descriptor at `index`.
    ///
    /// This is the ONLY per-descriptor view handed to backends: it carries
    /// length/direction/table/index and never a guest address.
    #[must_use]
    pub fn descriptor_summary(&self, index: usize) -> Option<PackedDescriptorSummary> {
        if index >= self.descriptor_count as usize {
            return None;
        }
        let d = self.scratch.slots()[index].value_ref()?;
        Some(PackedDescriptorSummary {
            length: d.length(),
            direction: d.direction(),
            table: d.table(),
            index: d.index(),
        })
    }

    /// Iterate device-readable buffers as direction-safe proxies (no raw GPA).
    pub fn for_each_readable<F>(&self, mut f: F)
    where
        F: FnMut(PackedReadableBuffer<'_>),
    {
        for i in 0..self.descriptor_count as usize {
            if let Some(d) = self.scratch.slots()[i].value_ref() {
                if d.direction() == PackedBufferDirection::DeviceReadable {
                    f(PackedReadableBuffer {
                        desc: d,
                        expected_domain: self.queue.memory_domain(),
                    });
                }
            }
        }
    }

    /// Iterate device-writable buffers as direction-safe proxies (no raw GPA).
    pub fn for_each_writable<F>(&self, mut f: F)
    where
        F: FnMut(PackedWritableBuffer<'_>),
    {
        for i in 0..self.descriptor_count as usize {
            if let Some(d) = self.scratch.slots()[i].value_ref() {
                if d.direction() == PackedBufferDirection::DeviceWritable {
                    f(PackedWritableBuffer {
                        desc: d,
                        expected_domain: self.queue.memory_domain(),
                    });
                }
            }
        }
    }
}

// ===========================================================================
// VIO-7B: write-side transactional completion with head-last used publication.
// ===========================================================================

/// Packed completion errors (VIO-7B write side).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PackedCompletionError {
    /// Device is not operational.
    NotOperational,
    /// Operational proof device does not match the queue owner device.
    DeviceBindingMismatch,
    /// Operational proof epoch does not match the queue owner epoch.
    EpochMismatch,
    /// The accepted negotiation did not select the packed format for this epoch.
    QueueFormatMismatch {
        /// Format required by this queue type.
        expected: QueueFormat,
        /// Format negotiated in the operational proof.
        actual: QueueFormat,
    },
    /// Memory handle belongs to a different address-space domain.
    MemoryDomainMismatch {
        /// Domain bound at activation.
        expected: MemoryDomainId,
        /// Domain of the provided handle.
        actual: MemoryDomainId,
    },
    /// No in-flight lease marker matches this lease's head (double-complete or
    /// leaked/reset queue).
    NotInFlight,
    /// `bytes_written` exceeds the chain's device-writable capacity.
    UsedLenExceedsWritable {
        /// Requested write-back length.
        used_len: u32,
        /// Writable capacity (saturated to `u32::MAX`).
        capacity: u32,
    },
    /// Guest memory access failed during used publication.
    Memory(MemoryError),
    /// Layout / addressing error.
    Config(PackedConfigError),
    /// Ring position arithmetic overflow.
    Position(PackedPositionError),
}

impl fmt::Display for PackedCompletionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotOperational => write!(f, "device is not operational"),
            Self::DeviceBindingMismatch => {
                write!(f, "operational proof does not match packed queue owner")
            }
            Self::EpochMismatch => {
                write!(
                    f,
                    "operational proof epoch does not match packed queue owner"
                )
            }
            Self::QueueFormatMismatch { expected, actual } => write!(
                f,
                "queue format mismatch (expected {expected:?}, actual {actual:?})"
            ),
            Self::MemoryDomainMismatch { expected, actual } => write!(
                f,
                "packed completion memory domain mismatch (expected {}, actual {})",
                expected.get(),
                actual.get()
            ),
            Self::NotInFlight => write!(f, "no matching in-flight packed chain lease"),
            Self::UsedLenExceedsWritable { used_len, capacity } => write!(
                f,
                "bytes_written {used_len} exceeds writable capacity {capacity}"
            ),
            Self::Memory(e) => write!(f, "packed completion memory: {e}"),
            Self::Config(e) => write!(f, "packed completion config: {e}"),
            Self::Position(e) => write!(f, "packed completion position: {e}"),
        }
    }
}

impl From<PackedConfigError> for PackedCompletionError {
    fn from(value: PackedConfigError) -> Self {
        Self::Config(value)
    }
}

/// Successful packed completion result (VIO-7B).
///
/// Carries no raw GPA: only ring positions, counts, and the write-back
/// length / buffer id. The used cursor transitions (`used_before` ->
/// `used_after`) are exposed so notification suppression can evaluate the
/// exact interval of descriptors this completion published.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CompletedPackedChain {
    head: PackedRingPosition,
    buffer_id: u16,
    bytes_written: u32,
    descriptor_count: u16,
    ring_len: u16,
    indirect: bool,
    used_before: PackedRingPosition,
    used_after: PackedRingPosition,
}

impl CompletedPackedChain {
    /// Head ring position of the completed chain.
    #[inline]
    #[must_use]
    pub const fn head(&self) -> PackedRingPosition {
        self.head
    }

    /// Significant buffer id written back to the head descriptor.
    #[inline]
    #[must_use]
    pub const fn buffer_id(&self) -> u16 {
        self.buffer_id
    }

    /// Byte length written back to the head descriptor.
    #[inline]
    #[must_use]
    pub const fn bytes_written(&self) -> u32 {
        self.bytes_written
    }

    /// Number of buffers in the chain.
    #[inline]
    #[must_use]
    pub const fn descriptor_count(&self) -> u16 {
        self.descriptor_count
    }

    /// Physical ring slots the chain occupied (direct: descriptor count;
    /// indirect: `1`).
    #[inline]
    #[must_use]
    pub const fn ring_len(&self) -> u16 {
        self.ring_len
    }

    /// Whether the chain was indirect (a single ring slot referencing a table).
    #[inline]
    #[must_use]
    pub const fn indirect(&self) -> bool {
        self.indirect
    }

    /// Used cursor before this completion.
    #[inline]
    #[must_use]
    pub const fn used_before(&self) -> PackedRingPosition {
        self.used_before
    }

    /// Used cursor after this completion (equals the queue's new `next_used`).
    #[inline]
    #[must_use]
    pub const fn used_after(&self) -> PackedRingPosition {
        self.used_after
    }
}

/// Read-modify-write a descriptor slot's `AVAIL`/`USED` bits to the device's
/// used mark (`avail_used_bits`), preserving every other flag bit.
fn mark_slot_used<M: GuestMemory>(
    layout: PackedQueueLayout,
    memory: &mut M,
    offset: u16,
    avail_used_bits: u16,
) -> Result<(), PackedCompletionError> {
    let addr = layout.descriptor_slot_address(offset)?;
    let flags_addr = addr
        .checked_add(14)
        .map_err(|_| PackedConfigError::RangeOverflow {
            area: PackedArea::DescriptorRing,
        })?;
    let mut fb = [0u8; 2];
    memory
        .read_bytes(flags_addr, &mut fb)
        .map_err(PackedCompletionError::Memory)?;
    let old = u16::from_le_bytes(fb);
    let new = (old & !(PACKED_DESC_F_AVAIL | PACKED_DESC_F_USED)) | avail_used_bits;
    memory
        .write_bytes(flags_addr, &new.to_le_bytes())
        .map_err(PackedCompletionError::Memory)?;
    Ok(())
}

/// Write the head descriptor's used record: `len` then `id`, and the `AVAIL`/
/// `USED` flags **last** (the driver polls the head flags to detect completion,
/// so they must be published after the body is visible).
fn publish_head_used<M: GuestMemory>(
    layout: PackedQueueLayout,
    memory: &mut M,
    offset: u16,
    buffer_id: u16,
    bytes_written: u32,
    avail_used_bits: u16,
) -> Result<(), PackedCompletionError> {
    let addr = layout.descriptor_slot_address(offset)?;
    let len_addr = addr
        .checked_add(8)
        .map_err(|_| PackedConfigError::RangeOverflow {
            area: PackedArea::DescriptorRing,
        })?;
    memory
        .write_bytes(len_addr, &bytes_written.to_le_bytes())
        .map_err(PackedCompletionError::Memory)?;
    let id_addr = addr
        .checked_add(12)
        .map_err(|_| PackedConfigError::RangeOverflow {
            area: PackedArea::DescriptorRing,
        })?;
    memory
        .write_bytes(id_addr, &buffer_id.to_le_bytes())
        .map_err(PackedCompletionError::Memory)?;
    mark_slot_used(layout, memory, offset, avail_used_bits)
}

impl PackedChainLease<'_, '_, '_> {
    /// **The single public packed chain completion verb** (VIO-7B).
    ///
    /// Consumes the lease. Authority requirements, in order:
    ///
    /// 1. `operational.status_machine().may_process_queues()`;
    /// 2. operational proof device matches the queue owner device
    ///    ([`PackedCompletionError::DeviceBindingMismatch`]);
    /// 3. operational proof epoch matches the queue owner epoch
    ///    ([`PackedCompletionError::EpochMismatch`]);
    /// 4. the accepted negotiation selected the packed format
    ///    ([`PackedCompletionError::QueueFormatMismatch`]);
    /// 5. `memory` belongs to the domain committed at activation
    ///    ([`PackedCompletionError::MemoryDomainMismatch`]);
    /// 6. the in-flight marker matches this lease's head
    ///    ([`PackedCompletionError::NotInFlight`]);
    /// 7. `bytes_written` does not exceed the chain's writable capacity
    ///    ([`PackedCompletionError::UsedLenExceedsWritable`]).
    ///
    /// # Publication order (VIO-INV-080, head-last)
    ///
    /// Every target slot is write-permission validated **before** any guest
    /// write (so a fault cannot tear the chain). Then each **secondary**
    /// descriptor of a direct chain is marked used (`AVAIL == USED == wrap`
    /// counter at consumption), a release fence fires
    /// ([`PackedQueueMemoryOrdering::release_before_used_publication`]), and
    /// **only then** is the **head** descriptor updated with `bytes_written`,
    /// the buffer id, and the used flags - head last, so a driver observing the
    /// head's used mark is guaranteed the secondaries are already visible. An
    /// indirect chain occupies a single ring slot (the head); its table entries
    /// carry no publication bits, so the head-last invariant holds trivially.
    ///
    /// On success the device ring cursor and `next_used` advance by the chain's
    /// physical ring length (toggling the wrap counter across a lap) and the
    /// in-flight lease is released. On any error the lease is dropped (abort
    /// semantics): the cursor does not advance and no used mark persists.
    pub fn complete<M: GuestMemory, O: PackedQueueMemoryOrdering>(
        self,
        operational: &OperationalDevice<'_, '_>,
        memory: &mut M,
        ordering: &O,
        bytes_written: u32,
    ) -> Result<CompletedPackedChain, PackedCompletionError> {
        // 1. Operational liveness.
        if !operational.status_machine().may_process_queues() {
            return Err(PackedCompletionError::NotOperational);
        }
        // 2-3. Exact device + exact epoch binding.
        let owner = self.queue.device_owner();
        let binding = operational.binding();
        if binding.device_id() != owner.device_id() {
            return Err(PackedCompletionError::DeviceBindingMismatch);
        }
        if binding.epoch() != owner.epoch() {
            return Err(PackedCompletionError::EpochMismatch);
        }
        // 4. Exact packed format from the accepted negotiation proof.
        require_packed_format(operational).map_err(|_| {
            PackedCompletionError::QueueFormatMismatch {
                expected: QueueFormat::Packed,
                actual: QueueFormat::Split,
            }
        })?;
        // 5. Memory domain committed at activation.
        let actual = memory.domain_id();
        if actual != self.queue.memory_domain() {
            return Err(PackedCompletionError::MemoryDomainMismatch {
                expected: self.queue.memory_domain(),
                actual,
            });
        }
        // 6. Exclusive lease authority: in-flight marker must match this lease.
        match self.queue.runtime.in_flight {
            Some(inf) if inf.head == self.head => {}
            _ => return Err(PackedCompletionError::NotInFlight),
        }
        // 7. Capacity: never write back more than the writable capacity.
        if u64::from(bytes_written) > self.writable_bytes {
            return Err(PackedCompletionError::UsedLenExceedsWritable {
                used_len: bytes_written,
                capacity: u32::try_from(self.writable_bytes.min(u64::from(u32::MAX)))
                    .unwrap_or(u32::MAX),
            });
        }

        let layout = self.queue.layout();
        let size = self.queue.size();
        // Indirect chains occupy one ring slot (the head); direct chains occupy
        // `descriptor_count` contiguous physical slots.
        let indirect = self
            .descriptor_summary(0)
            .map(|s| s.table() == PackedDescriptorTableKind::Indirect)
            .unwrap_or(false);
        let ring_len = if indirect { 1 } else { self.descriptor_count };

        // Used marks match the wrap counter at which the chain was consumed.
        let avail_used_bits = if self.head.wrap() == PackedWrapCounter::One {
            PACKED_DESC_F_AVAIL | PACKED_DESC_F_USED
        } else {
            0
        };

        // 8. Pre-validate every slot we will touch (all-or-nothing before the
        //    first guest write).
        for i in 0..ring_len {
            let pos = self
                .head
                .advance(size, i)
                .map_err(PackedCompletionError::Position)?;
            let addr = layout.descriptor_slot_address(pos.offset())?;
            memory
                .validate_range(addr, PACKED_DESC_SIZE, MemoryAccess::ReadWrite)
                .map_err(PackedCompletionError::Memory)?;
        }

        // 9. Head-last (VIO-INV-080): mark every SECONDARY descriptor used first.
        for i in 1..ring_len {
            let pos = self
                .head
                .advance(size, i)
                .map_err(PackedCompletionError::Position)?;
            // F-VIRT-1-3: the used mark derives from THIS position's
            // wrap — a lap-crossing chain stamps each post-boundary
            // slot with its own counter, never the head's.
            let bits = if pos.wrap() == PackedWrapCounter::One {
                PACKED_DESC_F_AVAIL | PACKED_DESC_F_USED
            } else {
                0
            };
            mark_slot_used(layout, memory, pos.offset(), bits)?;
        }

        // 10. Release fence: secondaries visible before the head publication.
        ordering.release_before_used_publication();

        // 11. Head descriptor LAST: len + id, then flags.
        publish_head_used(
            layout,
            memory,
            self.head.offset(),
            self.buffer_id,
            bytes_written,
            avail_used_bits,
        )?;

        // 12. Advance the device ring cursor + used cursor, release the lease.
        let used_before = self.queue.runtime.next_available;
        let used_after = used_before
            .advance(size, ring_len)
            .map_err(PackedCompletionError::Position)?;
        self.queue.runtime.next_available = used_after;
        self.queue.runtime.next_used = used_after;
        self.queue.runtime.in_flight = None;

        Ok(CompletedPackedChain {
            head: self.head,
            buffer_id: self.buffer_id,
            bytes_written,
            descriptor_count: self.descriptor_count,
            ring_len,
            indirect,
            used_before,
            used_after,
        })
    }
}

/// Packed buffer I/O error (direction-safe proxies).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PackedBufferError {
    /// Offset out of range.
    OffsetOutOfRange,
    /// Length exceeds the descriptor.
    LengthExceedsDescriptor,
    /// Empty descriptor.
    EmptyDescriptor,
    /// Memory domain mismatch.
    MemoryDomainMismatch {
        /// Expected domain.
        expected: MemoryDomainId,
        /// Actual domain.
        actual: MemoryDomainId,
    },
    /// Underlying memory error.
    Memory(MemoryError),
}

impl fmt::Display for PackedBufferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OffsetOutOfRange => write!(f, "packed buffer offset out of range"),
            Self::LengthExceedsDescriptor => write!(f, "packed buffer length exceeds descriptor"),
            Self::EmptyDescriptor => write!(f, "packed buffer descriptor is empty"),
            Self::MemoryDomainMismatch { expected, actual } => write!(
                f,
                "packed buffer domain mismatch (expected {}, actual {})",
                expected.get(),
                actual.get()
            ),
            Self::Memory(e) => write!(f, "packed buffer memory: {e}"),
        }
    }
}

/// Direction-safe readable buffer proxy (hides raw GPA from the backend path).
pub struct PackedReadableBuffer<'a> {
    desc: &'a PackedValidatedDescriptor,
    expected_domain: MemoryDomainId,
}

impl<'a> core::fmt::Debug for PackedReadableBuffer<'a> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("PackedReadableBuffer")
            .field("length", &self.desc.length())
            .field("direction", &self.desc.direction())
            .finish_non_exhaustive()
    }
}

impl PackedReadableBuffer<'_> {
    /// Buffer length.
    #[inline]
    #[must_use]
    pub const fn length(&self) -> u32 {
        self.desc.length()
    }

    /// Read `output.len()` bytes at `offset` within the buffer (domain-checked).
    pub fn read<M: GuestMemory>(
        &self,
        memory: &M,
        offset: u32,
        output: &mut [u8],
    ) -> Result<(), PackedBufferError> {
        buffer_read(self.desc, self.expected_domain, memory, offset, output)
    }
}

/// Direction-safe writable buffer proxy (hides raw GPA from the backend path).
pub struct PackedWritableBuffer<'a> {
    desc: &'a PackedValidatedDescriptor,
    expected_domain: MemoryDomainId,
}

impl<'a> core::fmt::Debug for PackedWritableBuffer<'a> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("PackedWritableBuffer")
            .field("length", &self.desc.length())
            .field("direction", &self.desc.direction())
            .finish_non_exhaustive()
    }
}

impl PackedWritableBuffer<'_> {
    /// Buffer length.
    #[inline]
    #[must_use]
    pub const fn length(&self) -> u32 {
        self.desc.length()
    }

    /// Write `input.len()` bytes at `offset` within the buffer (domain-checked).
    pub fn write<M: GuestMemory>(
        &mut self,
        memory: &mut M,
        offset: u32,
        input: &[u8],
    ) -> Result<(), PackedBufferError> {
        buffer_write(self.desc, self.expected_domain, memory, offset, input)
    }
}

fn buffer_read<M: GuestMemory>(
    desc: &PackedValidatedDescriptor,
    expected_domain: MemoryDomainId,
    memory: &M,
    offset: u32,
    output: &mut [u8],
) -> Result<(), PackedBufferError> {
    if memory.domain_id() != expected_domain {
        return Err(PackedBufferError::MemoryDomainMismatch {
            expected: expected_domain,
            actual: memory.domain_id(),
        });
    }
    if desc.length() == 0 {
        return Err(PackedBufferError::EmptyDescriptor);
    }
    let end = (offset as u64)
        .checked_add(output.len() as u64)
        .ok_or(PackedBufferError::OffsetOutOfRange)?;
    if end > u64::from(desc.length()) {
        return Err(PackedBufferError::LengthExceedsDescriptor);
    }
    let addr = desc
        .address()
        .checked_add(u64::from(offset))
        .map_err(|_| PackedBufferError::OffsetOutOfRange)?;
    memory
        .read_bytes(addr, output)
        .map_err(PackedBufferError::Memory)
}

fn buffer_write<M: GuestMemory>(
    desc: &PackedValidatedDescriptor,
    expected_domain: MemoryDomainId,
    memory: &mut M,
    offset: u32,
    input: &[u8],
) -> Result<(), PackedBufferError> {
    if memory.domain_id() != expected_domain {
        return Err(PackedBufferError::MemoryDomainMismatch {
            expected: expected_domain,
            actual: memory.domain_id(),
        });
    }
    if desc.length() == 0 {
        return Err(PackedBufferError::EmptyDescriptor);
    }
    let end = (offset as u64)
        .checked_add(input.len() as u64)
        .ok_or(PackedBufferError::OffsetOutOfRange)?;
    if end > u64::from(desc.length()) {
        return Err(PackedBufferError::LengthExceedsDescriptor);
    }
    let addr = desc
        .address()
        .checked_add(u64::from(offset))
        .map_err(|_| PackedBufferError::OffsetOutOfRange)?;
    memory
        .write_bytes(addr, input)
        .map_err(PackedBufferError::Memory)
}
