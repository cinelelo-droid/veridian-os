//! Split virtqueue avail/used runtime (VIO-4R2).
//!
//! Runtime state lives inside [ActiveSplitQueue]. A live [AcquiredChain] holds:
//! - exclusive borrow of the active queue (blocks reset);
//! - the original [OperationalDevice] proof (blocks status/feature reset);
//! - validated descriptor storage via exclusive scratch slot borrow;
//! - lease state enabling pre-commit retry of [AcquiredChain::complete].

#![allow(clippy::too_many_arguments)]
#![allow(clippy::type_complexity)]

use core::marker::PhantomData;

use crate::virtio::core::{
    GuestAddress, GuestMemory, MemoryAccess, MemoryDomainId, MemoryError, NegotiatedFeatures,
    OperationalDevice, QueueControlMemory, QueueMemoryOrdering, VIRTIO_F_EVENT_IDX,
};

use crate::virtio::queue::format::{QueueFormat, QueueFormatError, require_split_format};

/// Convert a [`QueueFormatError`] from `require_split_format` into the
/// corresponding [`RingError::QueueFormatMismatch`].
#[inline]
fn split_format_mismatch(_e: QueueFormatError) -> RingError {
    RingError::QueueFormatMismatch {
        expected: QueueFormat::Split,
        actual: QueueFormat::Packed,
    }
}
use crate::virtio::queue::chain::{
    BufferDirection, ChainCommit, ChainError, ChainLimits, ChainScratch, ValidatedChainData,
    ValidatedDescriptor, ValidatedDescriptorIter,
};
use crate::virtio::queue::error::QueueConfigError;
use crate::virtio::queue::state::{ActiveSplitQueue, SplitQueue};

/// Avail ring: flags at +0, idx at +2, ring at +4, used_event after ring.
pub const AVAIL_F_NO_INTERRUPT: u16 = 1;
/// Used ring: flags at +0, idx at +2, elements at +4, avail_event after.
pub const USED_F_NO_NOTIFY: u16 = 1;

const AVAIL_FLAGS_KNOWN: u16 = AVAIL_F_NO_INTERRUPT;

/// Runtime / ring processing errors.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RingError {
    /// Queue not ready.
    NotReady,
    /// Device not operational.
    NotOperational,
    /// Operational proof does not match this queue's device binding.
    DeviceBindingMismatch,
    /// A chain is already in flight on this queue.
    AlreadyInFlight,
    /// No in-flight chain to complete / abort.
    NotInFlight,
    /// Lease is not in the acquired state.
    LeaseNotAcquired,
    /// Lease already committed used.idx.
    AlreadyCommitted,
    /// Lease was aborted.
    LeaseAborted,
    /// Avail ring overrun / impossible delta.
    AvailOverrun {
        /// Last.
        last: u16,
        /// Observed.
        observed: u16,
    },
    /// Head index out of queue size.
    HeadOutOfBounds {
        /// Head.
        head: u16,
        /// Queue size.
        queue_size: u16,
    },
    /// Descriptor chain validation failed.
    Chain(ChainError),
    /// used_len exceeds device-writable capacity.
    UsedLenExceedsWritable {
        /// Requested.
        used_len: u32,
        /// Capacity.
        capacity: u32,
    },
    /// Memory access.
    Memory(MemoryError),
    /// Layout/config.
    Config(QueueConfigError),
    /// Feature missing or incompatible.
    FeatureNotNegotiated,
    /// Guest memory domain does not match the domain bound at activation (VIO-4R4).
    MemoryDomainMismatch {
        /// Domain stored on the active queue.
        expected: MemoryDomainId,
        /// Domain of the provided handle.
        actual: MemoryDomainId,
    },
    /// Notification policy incompatible with negotiated features.
    NotificationPolicyInvalid,
    /// Queue format mismatch: the operational proof negotiates a different ring
    /// format than the queue requires (VIO-7A-R2).
    QueueFormatMismatch {
        /// Format required by this queue type.
        expected: QueueFormat,
        /// Format negotiated in the operational proof.
        actual: QueueFormat,
    },
    /// Reserved bits in a flags field.
    ReservedFlags {
        /// Offending bits.
        bits: u16,
    },
    /// Avail index address overflow.
    AvailIndexAddressOverflow,
    /// Avail ring entry address overflow.
    AvailEntryAddressOverflow,
    /// Used element address overflow.
    UsedElementAddressOverflow,
    /// Used index address overflow.
    UsedIndexAddressOverflow,
    /// Used event address overflow.
    UsedEventAddressOverflow,
    /// Avail event address overflow.
    AvailEventAddressOverflow,
    /// Buffer I/O error.
    BufferIo(BufferIoError),
}

/// Buffer I/O errors for lifetime-bound proxies.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BufferIoError {
    /// Offset outside descriptor.
    OffsetOutOfRange,
    /// Length exceeds remaining.
    LengthExceedsDescriptor,
    /// Non-empty I/O on zero-length descriptor.
    EmptyDescriptor,
    /// Guest memory domain mismatch (VIO-4R4).
    MemoryDomainMismatch {
        /// Domain bound on the lease / queue.
        expected: MemoryDomainId,
        /// Domain of the provided handle.
        actual: MemoryDomainId,
    },
    /// Backend memory.
    Memory(MemoryError),
}

/// Suppression policy update outcome.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SuppressionUpdateOutcome {
    /// Policy requested.
    pub policy: AvailableNotificationPolicy,
    /// Partial advisory guest field published without full success.
    ///
    /// A-VIRT-1-2 (documented): never set — every update path
    /// publishes a full outcome; the field is kept for the outcome
    /// record's shape (observability only, dead by design).
    pub partial_advisory_update: bool,
}

/// Completion errors (same taxonomy as [RingError]).
pub type CompletionError = RingError;

/// Notification intent produced by runtime (adapter delivers).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NotificationIntent {
    /// Driver should not be interrupted for this used update.
    Suppressed,
    /// Used-buffer notification should be delivered (fail-open default).
    Required,
}

/// Typed post-commit diagnostic (used publication already committed).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PostCommitIssue {
    /// vail.flags range validation failed.
    AvailFlagsValidationFailed,
    /// vail.flags read failed.
    AvailFlagsReadFailed,
    /// Reserved bits set in vail.flags (cannot suppress).
    ReservedAvailFlags {
        /// Reserved bits observed.
        bits: u16,
    },
    /// used_event range validation failed.
    UsedEventValidationFailed,
    /// used_event read failed.
    UsedEventReadFailed,
}

/// Result of a used publication after used.idx commit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CompletionOutcome {
    /// Notification decision (fail-open -> [NotificationIntent::Required]).
    pub notification: NotificationIntent,
    /// Optional post-commit diagnostic; never reverts the used commit.
    pub post_commit_issue: Option<PostCommitIssue>,
}

/// Poll for the next available chain.
#[derive(Debug)]
pub enum PollResult<T> {
    /// No pending available buffers.
    Empty,
    /// One fully validated chain leased exclusively to the caller.
    Acquired(T),
}

/// Device policy for available-buffer notifications toward the driver.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AvailableNotificationPolicy {
    /// Notifications enabled (used.flags = 0).
    Enabled,
    /// Suppress available notifications when EVENT_IDX is absent.
    Suppressed,
    /// EVENT_IDX threshold written to vail_event.
    EventThreshold(u16),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum LeaseState {
    Acquired,
    Committed,
    Aborted,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct InFlight {
    head: u16,
    candidate_next_avail: u16,
    // A-VIRT-1-2 (documented): write-only snapshot of the chain's
    // writable span, read back only by the `writable_capacity()`
    // observability accessor — no safety decision consults it.
    writable_capacity: u64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct SplitQueueRuntime {
    next_avail: u16,
    next_used: u16,
    in_flight: Option<InFlight>,
    used_flags: u16,
    avail_event: u16,
    avail_event_valid: bool,
}

impl SplitQueueRuntime {
    pub(crate) const fn new() -> Self {
        Self {
            next_avail: 0,
            next_used: 0,
            in_flight: None,
            used_flags: 0,
            avail_event: 0,
            avail_event_valid: false,
        }
    }
}

/// Diagnostic snapshot of private runtime (atomicity / equality tests).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QueueRuntimeSnapshot {
    /// Next avail cursor.
    pub next_avail: u16,
    /// Next used shadow.
    pub next_used: u16,
    /// Whether a chain is in flight.
    pub in_flight: bool,
    /// In-flight head, if any.
    pub in_flight_head: Option<u16>,
    /// Device used.flags shadow.
    pub used_flags: u16,
    /// Device avail_event shadow.
    pub avail_event: u16,
    /// Whether avail_event has been written.
    pub avail_event_valid: bool,
}

/// Lifetime-bound readable buffer proxy (not Copy/Clone).
#[derive(Debug)]
pub struct ReadableBuffer<'lease> {
    desc: &'lease ValidatedDescriptor,
    expected_domain: MemoryDomainId,
    _marker: PhantomData<&'lease ()>,
}

impl ReadableBuffer<'_> {
    /// Length.
    #[inline]
    #[must_use]
    pub const fn length(&self) -> u32 {
        self.desc.length()
    }
    /// Read payload at offset (domain checked before I/O).
    pub fn read<M: GuestMemory>(
        &self,
        memory: &M,
        offset: u32,
        output: &mut [u8],
    ) -> core::result::Result<(), BufferIoError> {
        buffer_io_read(self.desc, self.expected_domain, memory, offset, output)
    }
}

/// Lifetime-bound writable buffer proxy (not Copy/Clone).
#[derive(Debug)]
pub struct WritableBuffer<'lease> {
    desc: &'lease ValidatedDescriptor,
    expected_domain: MemoryDomainId,
    _marker: PhantomData<&'lease mut ()>,
}

impl WritableBuffer<'_> {
    /// Length.
    #[inline]
    #[must_use]
    pub const fn length(&self) -> u32 {
        self.desc.length()
    }
    /// Write payload at offset (domain checked before I/O).
    pub fn write<M: GuestMemory>(
        &mut self,
        memory: &mut M,
        offset: u32,
        input: &[u8],
    ) -> core::result::Result<(), BufferIoError> {
        buffer_io_write(self.desc, self.expected_domain, memory, offset, input)
    }
}

fn check_buffer_domain<M: GuestMemory>(
    expected: MemoryDomainId,
    memory: &M,
) -> core::result::Result<(), BufferIoError> {
    let actual = memory.domain_id();
    if actual == expected {
        Ok(())
    } else {
        Err(BufferIoError::MemoryDomainMismatch { expected, actual })
    }
}

fn buffer_io_read<M: GuestMemory>(
    desc: &ValidatedDescriptor,
    expected_domain: MemoryDomainId,
    memory: &M,
    offset: u32,
    output: &mut [u8],
) -> core::result::Result<(), BufferIoError> {
    check_buffer_domain(expected_domain, memory)?;
    if output.is_empty() {
        return Ok(());
    }
    let len = desc.length();
    if len == 0 {
        return Err(BufferIoError::EmptyDescriptor);
    }
    if offset >= len {
        return Err(BufferIoError::OffsetOutOfRange);
    }
    let remain = (len - offset) as usize;
    if output.len() > remain {
        return Err(BufferIoError::LengthExceedsDescriptor);
    }
    let addr = desc
        .address()
        .checked_add(u64::from(offset))
        .map_err(|_| BufferIoError::OffsetOutOfRange)?;
    memory
        .read_bytes(addr, output)
        .map_err(BufferIoError::Memory)
}

fn buffer_io_write<M: GuestMemory>(
    desc: &ValidatedDescriptor,
    expected_domain: MemoryDomainId,
    memory: &mut M,
    offset: u32,
    input: &[u8],
) -> core::result::Result<(), BufferIoError> {
    check_buffer_domain(expected_domain, memory)?;
    if input.is_empty() {
        return Ok(());
    }
    let len = desc.length();
    if len == 0 {
        return Err(BufferIoError::EmptyDescriptor);
    }
    if offset >= len {
        return Err(BufferIoError::OffsetOutOfRange);
    }
    let remain = (len - offset) as usize;
    if input.len() > remain {
        return Err(BufferIoError::LengthExceedsDescriptor);
    }
    let addr = desc
        .address()
        .checked_add(u64::from(offset))
        .map_err(|_| BufferIoError::OffsetOutOfRange)?;
    memory
        .write_bytes(addr, input)
        .map_err(BufferIoError::Memory)
}

/// Fully acquired, exclusive lease over one descriptor chain.
///
/// Holds the original [OperationalDevice] proof used at acquire. Completion does
/// **not** accept a substitute proof. Not Copy/Clone. No public constructor.
///
/// ```compile_fail
/// use virtio_queue::AcquiredChain;
/// fn assert_copy<T: Copy>(_: T) {}
/// fn demo(a: AcquiredChain<'_, '_, '_, '_, '_, '_>) {
///     assert_copy(a);
/// }
/// ```
#[derive(Debug)]
pub struct AcquiredChain<'queue, 'scratch, 'sc, 'op, 'status, 'features> {
    queue: &'queue mut ActiveSplitQueue,
    operational: &'op OperationalDevice<'status, 'features>,
    scratch: &'scratch mut ChainScratch<'sc>,
    head: u16,
    candidate_next_avail: u16,
    commit: ChainCommit,
    state: LeaseState,
}

impl<'queue, 'scratch, 'sc, 'op, 'status, 'features>
    AcquiredChain<'queue, 'scratch, 'sc, 'op, 'status, 'features>
{
    /// Head descriptor index from the avail ring.
    #[inline]
    #[must_use]
    pub const fn head(&self) -> u16 {
        self.head
    }

    /// Device-writable byte capacity of the chain.
    #[inline]
    #[must_use]
    pub const fn writable_capacity(&self) -> u64 {
        self.commit.writable_bytes
    }

    /// Descriptor count.
    #[inline]
    #[must_use]
    pub const fn len(&self) -> usize {
        self.commit.len
    }

    /// Empty chain?
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.commit.len == 0
    }

    /// Readable bytes.
    #[inline]
    #[must_use]
    pub const fn readable_bytes(&self) -> u64 {
        self.commit.readable_bytes
    }

    /// Writable bytes.
    #[inline]
    #[must_use]
    pub const fn writable_bytes(&self) -> u64 {
        self.commit.writable_bytes
    }

    /// Total payload bytes.
    #[inline]
    #[must_use]
    pub const fn total_bytes(&self) -> u64 {
        self.commit.total_bytes
    }

    /// Readable descriptor count.
    #[inline]
    #[must_use]
    pub const fn readable_count(&self) -> usize {
        self.commit.readable_count
    }

    /// Writable descriptor count.
    #[inline]
    #[must_use]
    pub const fn writable_count(&self) -> usize {
        self.commit.writable_count
    }

    /// Whether this lease is still acquired (not committed/aborted).
    #[inline]
    #[must_use]
    pub const fn is_acquired(&self) -> bool {
        matches!(self.state, LeaseState::Acquired)
    }

    /// Borrow of the operational proof fixed at acquire.
    #[inline]
    #[must_use]
    pub fn operational(&self) -> &'op OperationalDevice<'status, 'features> {
        self.operational
    }

    /// Descriptor at index (parser diagnostic only; not the VIO-5 backend path).
    #[inline]
    #[must_use]
    #[allow(dead_code)]
    pub(crate) fn descriptor(&self, index: usize) -> Option<&ValidatedDescriptor> {
        if !matches!(self.state, LeaseState::Acquired) || index >= self.commit.len {
            return None;
        }
        self.scratch.slots()[index].value_ref()
    }

    /// Ordered iterator of validated descriptors (diagnostic; not the backend path).
    #[inline]
    #[must_use]
    #[allow(dead_code)]
    pub(crate) fn descriptors(&self) -> ValidatedDescriptorIter<'_> {
        if matches!(self.state, LeaseState::Acquired) {
            ValidatedDescriptorIter::from_slots(&self.scratch.slots()[..self.commit.len])
        } else {
            ValidatedDescriptorIter::from_slots(&[])
        }
    }

    /// Chain data view (diagnostic; not the backend path).
    #[inline]
    #[must_use]
    #[allow(dead_code)]
    pub(crate) fn chain_data(&self) -> Option<ValidatedChainData<'_>> {
        if !matches!(self.state, LeaseState::Acquired) {
            return None;
        }
        Some(ValidatedChainData::from_parts(
            &self.scratch.slots()[..self.commit.len],
            self.commit.len,
            self.commit.readable_count,
            self.commit.writable_count,
            self.commit.readable_bytes,
            self.commit.writable_bytes,
            self.commit.total_bytes,
        ))
    }

    /// Collect readable buffer metadata (stack-friendly via callback).
    pub fn for_each_readable<F>(&self, mut f: F)
    where
        F: FnMut(ReadableBuffer<'_>),
    {
        if !matches!(self.state, LeaseState::Acquired) {
            return;
        }
        let domain = self.queue.memory_domain();
        for i in 0..self.commit.len {
            if let Some(d) = self.scratch.slots()[i].value_ref() {
                if d.direction() == BufferDirection::DeviceReadable {
                    f(ReadableBuffer {
                        desc: d,
                        expected_domain: domain,
                        _marker: PhantomData,
                    });
                }
            }
        }
    }

    /// Collect writable buffer metadata via callback.
    pub fn for_each_writable<F>(&self, mut f: F)
    where
        F: FnMut(WritableBuffer<'_>),
    {
        if !matches!(self.state, LeaseState::Acquired) {
            return;
        }
        let domain = self.queue.memory_domain();
        for i in 0..self.commit.len {
            if let Some(d) = self.scratch.slots()[i].value_ref() {
                if d.direction() == BufferDirection::DeviceWritable {
                    f(WritableBuffer {
                        desc: d,
                        expected_domain: domain,
                        _marker: PhantomData,
                    });
                }
            }
        }
    }

    /// Abort without publishing used: buffer remains available for retry.
    pub fn abort(mut self) {
        if matches!(self.state, LeaseState::Acquired) {
            self.release_inflight();
            self.clear_chain_storage();
            self.state = LeaseState::Aborted;
        }
    }

    fn release_inflight(&mut self) {
        if let Some(inf) = self.queue.runtime_mut().in_flight {
            if inf.head == self.head {
                self.queue.runtime_mut().in_flight = None;
            }
        }
    }

    fn clear_chain_storage(&mut self) {
        self.scratch.clear_committed_authority();
    }

    /// Scratch committed_len for closeout tests.
    #[must_use]
    pub fn scratch_committed_len(&self) -> usize {
        self.scratch.committed_len()
    }

    /// Complete (publish used) while keeping the lease value for pre-commit retry.
    pub fn complete<M: QueueControlMemory, O: QueueMemoryOrdering>(
        &mut self,
        mem: &mut M,
        ordering: &O,
        used_len: u32,
    ) -> core::result::Result<CompletionOutcome, CompletionError> {
        match self.state {
            LeaseState::Committed => return Err(RingError::AlreadyCommitted),
            LeaseState::Aborted => return Err(RingError::LeaseAborted),
            LeaseState::Acquired => {}
        }

        if !self.operational.status_machine().may_process_queues() {
            return Err(RingError::NotOperational);
        }
        // Domain check before any guest write / used-element validation (VIO-4R4).
        self.queue.require_memory_domain(mem)?;
        if used_len as u64 > self.commit.writable_bytes {
            return Err(RingError::UsedLenExceedsWritable {
                used_len,
                capacity: u32::try_from(self.commit.writable_bytes.min(u64::from(u32::MAX)))
                    .unwrap_or(u32::MAX),
            });
        }

        let used_idx = self.queue.runtime().next_used;
        let elem = used_elem_addr(self.queue, used_idx)?;
        mem.validate_range(elem, 8, MemoryAccess::Write)
            .map_err(RingError::Memory)?;
        write_u32(mem, elem, u32::from(self.head))?;
        let len_addr = elem
            .checked_add(4)
            .map_err(|_| RingError::UsedElementAddressOverflow)?;
        write_u32(mem, len_addr, used_len)?;

        ordering.release_before_used_idx();

        let new_idx = used_idx.wrapping_add(1);
        let idx_addr = used_idx_addr(self.queue)?;
        mem.store_le16_control(idx_addr, new_idx)
            .map_err(RingError::Memory)?;

        {
            let rt = self.queue.runtime_mut();
            rt.next_used = new_idx;
            rt.next_avail = self.candidate_next_avail;
            rt.in_flight = None;
        }
        self.state = LeaseState::Committed;
        self.clear_chain_storage();

        ordering.barrier_before_notification_check();

        let (notification, post_commit_issue) = used_notification_intent_fail_open(
            self.queue,
            mem,
            self.operational.features(),
            used_idx,
            new_idx,
        );

        Ok(CompletionOutcome {
            notification,
            post_commit_issue,
        })
    }
}

impl Drop for AcquiredChain<'_, '_, '_, '_, '_, '_> {
    fn drop(&mut self) {
        if matches!(self.state, LeaseState::Acquired) {
            self.release_inflight();
            self.clear_chain_storage();
            self.state = LeaseState::Aborted;
        }
    }
}

fn read_u16<M: GuestMemory>(mem: &M, addr: GuestAddress) -> core::result::Result<u16, RingError> {
    let mut b = [0u8; 2];
    mem.read_bytes(addr, &mut b).map_err(RingError::Memory)?;
    Ok(u16::from_le_bytes(b))
}

fn write_u32<M: GuestMemory>(
    mem: &mut M,
    addr: GuestAddress,
    v: u32,
) -> core::result::Result<(), RingError> {
    mem.write_bytes(addr, &v.to_le_bytes())
        .map_err(RingError::Memory)
}

fn avail_idx_addr(active: &ActiveSplitQueue) -> core::result::Result<GuestAddress, RingError> {
    active
        .layout()
        .avail()
        .start()
        .checked_add(2)
        .map_err(|_| RingError::AvailIndexAddressOverflow)
}

fn avail_ring_entry(
    active: &ActiveSplitQueue,
    index: u16,
) -> core::result::Result<GuestAddress, RingError> {
    let q = active.size().get();
    let slot = index % q;
    active
        .layout()
        .avail()
        .start()
        .checked_add(4 + 2 * u64::from(slot))
        .map_err(|_| RingError::AvailEntryAddressOverflow)
}

fn avail_flags_addr(active: &ActiveSplitQueue) -> GuestAddress {
    active.layout().avail().start()
}

fn used_event_addr(active: &ActiveSplitQueue) -> core::result::Result<GuestAddress, RingError> {
    let q = active.size().get();
    active
        .layout()
        .avail()
        .start()
        .checked_add(4 + 2 * u64::from(q))
        .map_err(|_| RingError::UsedEventAddressOverflow)
}

fn used_idx_addr(active: &ActiveSplitQueue) -> core::result::Result<GuestAddress, RingError> {
    active
        .layout()
        .used()
        .start()
        .checked_add(2)
        .map_err(|_| RingError::UsedIndexAddressOverflow)
}

fn used_flags_addr(active: &ActiveSplitQueue) -> GuestAddress {
    active.layout().used().start()
}

fn used_elem_addr(
    active: &ActiveSplitQueue,
    index: u16,
) -> core::result::Result<GuestAddress, RingError> {
    let q = active.size().get();
    let slot = index % q;
    active
        .layout()
        .used()
        .start()
        .checked_add(4 + 8 * u64::from(slot))
        .map_err(|_| RingError::UsedElementAddressOverflow)
}

fn avail_event_addr(active: &ActiveSplitQueue) -> core::result::Result<GuestAddress, RingError> {
    let q = active.size().get();
    active
        .layout()
        .used()
        .start()
        .checked_add(4 + 8 * u64::from(q))
        .map_err(|_| RingError::AvailEventAddressOverflow)
}

/// Snapshot avail idx without advancing cursor.
///
/// VIO-7A-R2: this is a **pure diagnostic helper**. It creates no authority,
/// does not alter state, and must never be used by backends as an alternative
/// to the runtime format gate. It does not require an [`OperationalDevice`]
/// proof because it only reads a control register.
pub fn peek_avail_idx<M: QueueControlMemory>(
    active: &ActiveSplitQueue,
    mem: &M,
) -> core::result::Result<u16, RingError> {
    active.require_memory_domain(mem)?;
    let addr = avail_idx_addr(active)?;
    mem.load_le16_control(addr).map_err(RingError::Memory)
}

/// Number of pending available buffers (wrapping).
#[must_use]
pub fn pending_avail(last: u16, avail_idx: u16) -> u16 {
    avail_idx.wrapping_sub(last)
}

/// VirtIO EVENT_IDX helper: notify if event_idx is in (old_idx, new_idx] wrapping.
#[must_use]
pub fn need_event(event_idx: u16, new_idx: u16, old_idx: u16) -> bool {
    new_idx.wrapping_sub(event_idx).wrapping_sub(1) < new_idx.wrapping_sub(old_idx)
}

fn used_notification_intent_fail_open<M: QueueControlMemory>(
    active: &ActiveSplitQueue,
    mem: &M,
    features: NegotiatedFeatures<'_>,
    old_used: u16,
    new_used: u16,
) -> (NotificationIntent, Option<PostCommitIssue>) {
    if features.contains(VIRTIO_F_EVENT_IDX) {
        let ue = match used_event_addr(active) {
            Ok(a) => a,
            Err(_) => {
                return (
                    NotificationIntent::Required,
                    Some(PostCommitIssue::UsedEventValidationFailed),
                );
            }
        };
        match mem.load_le16_control(ue) {
            Ok(used_event) => {
                if need_event(used_event, new_used, old_used) {
                    (NotificationIntent::Required, None)
                } else {
                    (NotificationIntent::Suppressed, None)
                }
            }
            Err(_) => (
                NotificationIntent::Required,
                Some(PostCommitIssue::UsedEventReadFailed),
            ),
        }
    } else {
        let flags_addr = avail_flags_addr(active);
        match mem.load_le16_control(flags_addr) {
            Ok(flags) => {
                let reserved = flags & !AVAIL_FLAGS_KNOWN;
                if reserved != 0 {
                    return (
                        NotificationIntent::Required,
                        Some(PostCommitIssue::ReservedAvailFlags { bits: reserved }),
                    );
                }
                if flags & AVAIL_F_NO_INTERRUPT != 0 {
                    (NotificationIntent::Suppressed, None)
                } else {
                    (NotificationIntent::Required, None)
                }
            }
            Err(_) => (
                NotificationIntent::Required,
                Some(PostCommitIssue::AvailFlagsReadFailed),
            ),
        }
    }
}

impl ActiveSplitQueue {
    /// Device next-avail cursor (diagnostic).
    #[inline]
    #[must_use]
    pub fn next_avail_idx(&self) -> u16 {
        self.runtime().next_avail
    }

    /// Device next-used shadow (diagnostic).
    #[inline]
    #[must_use]
    pub fn next_used_idx(&self) -> u16 {
        self.runtime().next_used
    }

    /// Whether a lease is currently in flight.
    #[inline]
    #[must_use]
    pub fn has_in_flight(&self) -> bool {
        self.runtime().in_flight.is_some()
    }

    /// Full runtime snapshot for atomicity tests.
    #[must_use]
    pub fn runtime_snapshot(&self) -> QueueRuntimeSnapshot {
        let rt = self.runtime();
        QueueRuntimeSnapshot {
            next_avail: rt.next_avail,
            next_used: rt.next_used,
            in_flight: rt.in_flight.is_some(),
            in_flight_head: rt.in_flight.map(|i| i.head),
            used_flags: rt.used_flags,
            avail_event: rt.avail_event,
            avail_event_valid: rt.avail_event_valid,
        }
    }

    /// Install available-notification policy (feature-aware; requires operational proof).
    pub fn set_available_notification_policy<M: QueueControlMemory, O: QueueMemoryOrdering>(
        &mut self,
        operational: &OperationalDevice<'_, '_>,
        mem: &mut M,
        ordering: &O,
        policy: AvailableNotificationPolicy,
    ) -> core::result::Result<SuppressionUpdateOutcome, RingError> {
        if !operational.status_machine().may_process_queues() {
            return Err(RingError::NotOperational);
        }
        self.require_binding(operational)?;
        // Exact-format gate (VIO-7A-R2): packed proof cannot operate a split queue.
        require_split_format(operational).map_err(split_format_mismatch)?;
        // Domain before any control write or shadow mutation (VIO-4R4).
        self.require_memory_domain(mem)?;
        let event_idx = operational.contains(VIRTIO_F_EVENT_IDX);
        match policy {
            AvailableNotificationPolicy::Enabled if !event_idx => {
                let addr = used_flags_addr(self);
                mem.store_le16_control(addr, 0).map_err(RingError::Memory)?;
                ordering.release_after_suppression_write();
                self.runtime_mut().used_flags = 0;
                Ok(SuppressionUpdateOutcome {
                    policy,
                    partial_advisory_update: false,
                })
            }
            AvailableNotificationPolicy::Suppressed if !event_idx => {
                let addr = used_flags_addr(self);
                mem.store_le16_control(addr, USED_F_NO_NOTIFY)
                    .map_err(RingError::Memory)?;
                ordering.release_after_suppression_write();
                self.runtime_mut().used_flags = USED_F_NO_NOTIFY;
                Ok(SuppressionUpdateOutcome {
                    policy,
                    partial_advisory_update: false,
                })
            }
            AvailableNotificationPolicy::Suppressed if event_idx => {
                Err(RingError::NotificationPolicyInvalid)
            }
            AvailableNotificationPolicy::Enabled if event_idx => {
                // Only avail_event; used.flags ignored when EVENT_IDX is negotiated.
                let threshold = self.runtime().next_avail;
                let ae = avail_event_addr(self)?;
                mem.store_le16_control(ae, threshold)
                    .map_err(RingError::Memory)?;
                ordering.release_after_suppression_write();
                let rt = self.runtime_mut();
                rt.avail_event = threshold;
                rt.avail_event_valid = true;
                Ok(SuppressionUpdateOutcome {
                    policy,
                    partial_advisory_update: false,
                })
            }
            AvailableNotificationPolicy::EventThreshold(ev) if event_idx => {
                let ae = avail_event_addr(self)?;
                mem.store_le16_control(ae, ev).map_err(RingError::Memory)?;
                ordering.release_after_suppression_write();
                let rt = self.runtime_mut();
                rt.avail_event = ev;
                rt.avail_event_valid = true;
                Ok(SuppressionUpdateOutcome {
                    policy,
                    partial_advisory_update: false,
                })
            }
            AvailableNotificationPolicy::EventThreshold(_) => Err(RingError::FeatureNotNegotiated),
            _ => Err(RingError::NotificationPolicyInvalid),
        }
    }

    /// Acquire the next available chain after full descriptor validation.
    pub fn acquire_next<
        'q,
        's,
        'sc,
        'op,
        'st,
        'f,
        M: QueueControlMemory,
        O: QueueMemoryOrdering,
    >(
        &'q mut self,
        operational: &'op OperationalDevice<'st, 'f>,
        memory: &M,
        limits: ChainLimits,
        scratch: &'s mut ChainScratch<'sc>,
        ordering: &O,
    ) -> core::result::Result<PollResult<AcquiredChain<'q, 's, 'sc, 'op, 'st, 'f>>, RingError> {
        if !operational.status_machine().may_process_queues() {
            return Err(RingError::NotOperational);
        }
        self.require_binding(operational)?;
        // Exact-format gate (VIO-7A-R2): packed proof cannot operate a split queue.
        require_split_format(operational).map_err(split_format_mismatch)?;
        // Domain before any control load / descriptor parse (VIO-4R4).
        self.require_memory_domain(memory)?;
        if self.runtime().in_flight.is_some() {
            return Err(RingError::AlreadyInFlight);
        }

        let avail_idx = peek_avail_idx(self, memory)?;
        ordering.acquire_after_avail_idx();

        let last = self.runtime().next_avail;
        let pending = pending_avail(last, avail_idx);
        let q = self.size().get();
        if u32::from(pending) > u32::from(q) {
            return Err(RingError::AvailOverrun {
                last,
                observed: avail_idx,
            });
        }
        if pending == 0 {
            return Ok(PollResult::Empty);
        }

        let entry_addr = avail_ring_entry(self, last)?;
        memory
            .validate_range(entry_addr, 2, MemoryAccess::Read)
            .map_err(RingError::Memory)?;
        let head = read_u16(memory, entry_addr)?;
        if head >= q {
            return Err(RingError::HeadOutOfBounds {
                head,
                queue_size: q,
            });
        }

        let features = operational.features();
        let commit = self
            .parse_into_scratch(head, features, memory, limits, scratch)
            .map_err(RingError::Chain)?;

        let candidate_next_avail = last.wrapping_add(1);
        self.runtime_mut().in_flight = Some(InFlight {
            head,
            candidate_next_avail,
            writable_capacity: commit.writable_bytes,
        });

        Ok(PollResult::Acquired(AcquiredChain {
            queue: self,
            operational,
            scratch,
            head,
            candidate_next_avail,
            commit,
            state: LeaseState::Acquired,
        }))
    }
}

/// Ensure split queue is active.
pub fn require_active(q: &SplitQueue) -> core::result::Result<&ActiveSplitQueue, RingError> {
    q.active().ok_or(RingError::NotReady)
}

/// Mutable active borrow.
pub fn require_active_mut(
    q: &mut SplitQueue,
) -> core::result::Result<&mut ActiveSplitQueue, RingError> {
    q.active_mut().ok_or(RingError::NotReady)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapping_pending() {
        assert_eq!(pending_avail(0xfffe, 1), 3);
        assert_eq!(pending_avail(5, 5), 0);
    }

    #[test]
    fn need_event_basic() {
        assert!(need_event(0, 1, 0));
        assert!(!need_event(0, 2, 1));
    }

    #[test]
    fn need_event_wrapping() {
        assert!(need_event(0xffff, 1, 0xfffe));
        assert!(!need_event(0, 2, 1));
    }

    #[test]
    fn packed_enabled_split_unaffected() {
        // VIO-7B: packed is now supported; split ring semantics are unchanged
        // and independent of the packed capability gate.
        assert!(crate::virtio::queue::packed_queue_supported());
    }
}
