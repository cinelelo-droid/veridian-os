//! Packed queue state: format selection, descriptor-state classification,
//! acquire ordering, the active packed queue, lifecycle, and read-side polling
//! (VIO-7A).
//!
//! # Operational status
//!
//! VIO-7A provided the read-side foundation (bind, poll, parse). VIO-7B closes
//! the write-side lifecycle: [`super::chain::PackedChainLease::complete`]
//! publishes used buffers with head-last ordering (VIO-INV-080), advances the
//! device ring / `next_used` cursor, and [`super::notify::should_notify_driver`]
//! evaluates packed notification suppression. Operational finalization is
//! permitted ([`ActivePackedQueue::require_operational_finalization`] returns
//! `Ok`), and [`crate::virtio::queue::packed_queue_supported`] is `true`.

use core::fmt;

use crate::virtio::core::{
    DeviceQueueOwner, GuestMemory, MemoryAccess, MemoryDomainId, MemoryError, OperationalDevice,
};

#[cfg(test)]
use crate::virtio::core::{FeatureSet, VIRTIO_F_RING_PACKED};

use crate::virtio::queue::format::require_packed_format;
pub use crate::virtio::queue::format::{QueueFormat, QueueFormatError};

use super::descriptor::PackedDescriptor;
use super::flags::{
    PACKED_DESC_F_AVAIL, PACKED_DESC_F_USED, PackedDescriptorFlags, PackedFlagsError,
};
use super::layout::{PackedArea, PackedConfigError, PackedQueueAddresses, PackedQueueLayout};
use super::position::{PackedQueueSize, PackedRingPosition, PackedWrapCounter};

/// Classification of a packed descriptor against the device's expected wrap counter.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum PackedDescriptorState {
    /// `AVAIL == expected wrap` and `USED != expected wrap`: published, not yet consumed.
    Available,
    /// `AVAIL == expected wrap` and `USED == expected wrap`: already consumed by the device.
    Used,
    /// `AVAIL != expected wrap` and `USED != expected wrap`: not published for this wrap
    /// (initially-zero memory falls here when the expected wrap is `1`).
    Unavailable,
    /// `AVAIL != expected wrap` and `USED == expected wrap`: an invalid combination that
    /// must not be treated as availability.
    InvalidCombination,
}

/// Classify a descriptor's publication state from its **raw** flag word, examining
/// only the `AVAIL`/`USED` bits (availability-first, VIO-7A-R1 / AR1-08).
pub(crate) fn classify_raw_descriptor_state(
    raw_flags: u16,
    expected_wrap: PackedWrapCounter,
) -> PackedDescriptorState {
    let expected = expected_wrap == PackedWrapCounter::One;
    let avail = raw_flags & PACKED_DESC_F_AVAIL != 0;
    let used = raw_flags & PACKED_DESC_F_USED != 0;
    match (avail == expected, used == expected) {
        (true, false) => PackedDescriptorState::Available,
        (true, true) => PackedDescriptorState::Used,
        (false, false) => PackedDescriptorState::Unavailable,
        (false, true) => PackedDescriptorState::InvalidCombination,
    }
}

/// Classify a packed descriptor's publication state against the device's expected
/// wrap counter (pure function).
///
/// Availability is **not** inferred merely because `AVAIL` and `USED` differ
/// globally; the `AVAIL` bit must match the expected wrap. Initially-zero memory is
/// therefore `Unavailable` (not a valid publication) while the expected wrap is `1`.
#[inline]
#[must_use]
pub fn classify_descriptor_state(
    flags: PackedDescriptorFlags,
    expected_wrap: PackedWrapCounter,
) -> PackedDescriptorState {
    let expected = expected_wrap == PackedWrapCounter::One;
    let avail = flags.is_avail();
    let used = flags.is_used();
    match (avail == expected, used == expected) {
        (true, false) => PackedDescriptorState::Available,
        (true, true) => PackedDescriptorState::Used,
        (false, false) => PackedDescriptorState::Unavailable,
        (false, true) => PackedDescriptorState::InvalidCombination,
    }
}

/// Semantic memory-ordering contract for packed read-side acquisition (VIO-7A).
///
/// The device must order all descriptor-body and subsequent-descriptor reads after
/// it has observed the available flag: read flags -> classify -> (if available)
/// acquire barrier -> read address/length/id and the rest of the chain.
pub trait PackedQueueMemoryOrdering {
    /// After reading a descriptor's flags and observing `Available`, before reading
    /// the descriptor body (address/length/id) and any further descriptors.
    fn acquire_after_available_flag(&self);

    /// Write-side (VIO-7B): after writing the used marks of every **secondary**
    /// descriptor of a completed chain, and **before** writing the used mark of
    /// the **head** descriptor. This is the release fence that makes the
    /// head-last completion ordering (VIO-INV-080) observable: a driver that
    /// sees the head marked used is guaranteed the secondaries are already
    /// visible. Default is a no-op for single-threaded host tests.
    fn release_before_used_publication(&self) {}
}

/// No-op ordering for single-threaded host tests.
#[derive(Clone, Copy, Debug, Default)]
pub struct NopPackedQueueMemoryOrdering;

impl PackedQueueMemoryOrdering for NopPackedQueueMemoryOrdering {
    #[inline]
    fn acquire_after_available_flag(&self) {}
    #[inline]
    fn release_before_used_publication(&self) {}
}

/// Step codes for [`RecordingPackedQueueMemoryOrdering`].
pub mod packed_order_step {
    /// `acquire_after_available_flag`.
    pub const ACQUIRE_AFTER_AVAILABLE_FLAG: u8 = 1;
    /// `release_before_used_publication` (VIO-7B head-last completion fence).
    pub const RELEASE_BEFORE_USED_PUBLICATION: u8 = 2;
}

/// Maximum recorded ordering steps.
pub const MAX_PACKED_ORDER_STEPS: usize = 64;

/// Host-side recorder of packed ordering calls (tests / evidence).
///
/// Uses `RefCell` so the trait can take `&self` while tests inspect the log.
#[derive(Debug, Default)]
pub struct RecordingPackedQueueMemoryOrdering {
    steps: core::cell::RefCell<PackedStepBuf>,
}

#[derive(Debug)]
struct PackedStepBuf {
    buf: [u8; MAX_PACKED_ORDER_STEPS],
    len: usize,
}

impl Default for PackedStepBuf {
    fn default() -> Self {
        Self {
            buf: [0; MAX_PACKED_ORDER_STEPS],
            len: 0,
        }
    }
}

impl PackedStepBuf {
    fn push(&mut self, code: u8) {
        if self.len < MAX_PACKED_ORDER_STEPS {
            self.buf[self.len] = code;
            self.len += 1;
        }
    }
}

impl RecordingPackedQueueMemoryOrdering {
    /// Create an empty recorder.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of recorded acquire barriers.
    #[must_use]
    pub fn acquire_count(&self) -> usize {
        let g = self.steps.borrow();
        g.buf[..g.len]
            .iter()
            .filter(|&&c| c == packed_order_step::ACQUIRE_AFTER_AVAILABLE_FLAG)
            .count()
    }

    /// Number of recorded head-last release fences (VIO-7B completion).
    #[must_use]
    pub fn release_count(&self) -> usize {
        let g = self.steps.borrow();
        g.buf[..g.len]
            .iter()
            .filter(|&&c| c == packed_order_step::RELEASE_BEFORE_USED_PUBLICATION)
            .count()
    }

    /// Clear the log.
    pub fn clear(&self) {
        self.steps.borrow_mut().len = 0;
    }
}

impl PackedQueueMemoryOrdering for RecordingPackedQueueMemoryOrdering {
    fn acquire_after_available_flag(&self) {
        self.steps
            .borrow_mut()
            .push(packed_order_step::ACQUIRE_AFTER_AVAILABLE_FLAG);
    }
    fn release_before_used_publication(&self) {
        self.steps
            .borrow_mut()
            .push(packed_order_step::RELEASE_BEFORE_USED_PUBLICATION);
    }
}

/// Packed runtime poll/acquire errors.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PackedRingError {
    /// Queue is not active.
    NotReady,
    /// Device is not operational.
    NotOperational,
    /// Operational proof does not match the queue's owner binding.
    DeviceBindingMismatch,
    /// Queue format mismatch: the operational proof negotiates a different ring
    /// format than the queue requires (VIO-7A-R2).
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
    /// Guest memory access failed.
    Memory(MemoryError),
    /// Descriptor flags were invalid.
    InvalidFlags(PackedFlagsError),
    /// Layout / configuration error.
    Config(PackedConfigError),
    /// Packed event-suppression decode/authority error (VIO-7B notification).
    Event(super::event::PackedEventError),
}

impl fmt::Display for PackedRingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotReady => write!(f, "packed queue not ready"),
            Self::NotOperational => write!(f, "device is not operational"),
            Self::DeviceBindingMismatch => {
                write!(f, "operational proof does not match packed queue owner")
            }
            Self::QueueFormatMismatch { expected, actual } => write!(
                f,
                "queue format mismatch (expected {expected:?}, actual {actual:?})"
            ),
            Self::MemoryDomainMismatch { expected, actual } => write!(
                f,
                "packed queue memory domain mismatch (expected {}, actual {})",
                expected.get(),
                actual.get()
            ),
            Self::Memory(e) => write!(f, "packed queue memory: {e}"),
            Self::InvalidFlags(e) => write!(f, "packed descriptor flags: {e}"),
            Self::Config(e) => write!(f, "packed queue config: {e}"),
            Self::Event(e) => write!(f, "packed event suppression: {e}"),
        }
    }
}

impl From<PackedConfigError> for PackedRingError {
    fn from(value: PackedConfigError) -> Self {
        Self::Config(value)
    }
}

/// Outcome of polling a packed queue (read-side peek).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PackedPollOutcome {
    /// No descriptor is available at the current device position.
    Empty,
    /// A descriptor is available at `head` (chain acquisition is a separate step).
    Available {
        /// Ring position of the available head descriptor.
        head: PackedRingPosition,
    },
}

/// Driver-supplied packed configuration before validation / activation.
///
/// VIO-7A-R2: [`Debug`] shows only the size; region addresses (GPAs) are
/// redacted. This is a control-plane configuration type - raw GPAs are
/// visible through [`Self::addresses`] accessor for callers that hold the
/// config value, but never through Debug formatting.
#[derive(Clone, Copy, Eq, PartialEq, Hash)]
pub struct PackedQueueConfig {
    size: PackedQueueSize,
    addrs: PackedQueueAddresses,
}

impl core::fmt::Debug for PackedQueueConfig {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("PackedQueueConfig")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl PackedQueueConfig {
    /// Construct a configuration from a validated size and region addresses.
    #[must_use]
    pub const fn new(size: PackedQueueSize, addrs: PackedQueueAddresses) -> Self {
        Self { size, addrs }
    }

    /// Selected size.
    #[inline]
    #[must_use]
    pub const fn size(&self) -> PackedQueueSize {
        self.size
    }

    /// Region addresses.
    #[inline]
    #[must_use]
    pub const fn addresses(&self) -> PackedQueueAddresses {
        self.addrs
    }

    /// Validate layout arithmetic/alignment/overlap (no guest memory).
    pub fn validate_layout(&self) -> Result<PackedQueueLayout, PackedConfigError> {
        PackedQueueLayout::compute(self.size, self.addrs)
    }
}

/// In-flight packed chain marker (VIO-7A-R1).
///
/// At most one of these exists per queue at any time: it is created by
/// [`ActivePackedQueue::acquire_next`] and consumed when the
/// [`super::chain::PackedChainLease`] is dropped (abort semantics) or - in a later
/// phase - committed. Fields are crate-private: not forgeable, not copyable
/// outside the crate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PackedInFlight {
    pub(crate) head: PackedRingPosition,
    pub(crate) descriptor_count: u16,
    pub(crate) buffer_id: u16,
}

impl PackedInFlight {
    /// Head ring position of the in-flight chain.
    #[inline]
    #[must_use]
    pub const fn head(&self) -> PackedRingPosition {
        self.head
    }

    /// Number of buffers in the in-flight chain.
    #[inline]
    #[must_use]
    pub const fn descriptor_count(&self) -> u16 {
        self.descriptor_count
    }

    /// Significant buffer id of the in-flight chain.
    #[inline]
    #[must_use]
    pub const fn buffer_id(&self) -> u16 {
        self.buffer_id
    }
}

/// Explicit runtime state of an active packed queue (VIO-7A-R1 / VIO-7B).
///
/// `next_available` is the only legal head for acquisition: the caller never
/// picks it. `in_flight` enforces the exclusive lease: at most one validated
/// chain authority exists per queue at any time (borrowing enforces it at the
/// type level; the marker catches `core::mem::forget` leaks at runtime).
///
/// VIO-7B: `next_used` is the device's used-publication cursor. A packed device
/// completes chains **in order**, so `next_used` and `next_available` always
/// occupy the same ring position; [`super::chain::PackedChainLease::complete`]
/// advances both in lockstep by the chain's physical ring length. The pair is
/// never mutated independently - a divergence would be an internal invariant
/// violation, not a reachable state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PackedQueueRuntime {
    pub(crate) next_available: PackedRingPosition,
    pub(crate) next_used: PackedRingPosition,
    pub(crate) in_flight: Option<PackedInFlight>,
}

impl PackedQueueRuntime {
    /// Fresh runtime: both cursors at (offset 0, wrap 1), nothing in flight.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            next_available: PackedRingPosition::initial(),
            next_used: PackedRingPosition::initial(),
            in_flight: None,
        }
    }

    /// Current device-side next-available position (offset + wrap).
    #[inline]
    #[must_use]
    pub const fn next_available(&self) -> PackedRingPosition {
        self.next_available
    }

    /// Current device-side next-used position (offset + wrap).
    ///
    /// For an in-order packed device this equals [`Self::next_available`]; it is
    /// tracked explicitly so the used-publication cursor and its wrap counter
    /// transitions are observable and assertable.
    #[inline]
    #[must_use]
    pub const fn next_used(&self) -> PackedRingPosition {
        self.next_used
    }

    /// In-flight chain marker, if a lease is live (or leaked).
    #[inline]
    #[must_use]
    pub const fn in_flight(&self) -> Option<PackedInFlight> {
        self.in_flight
    }

    /// Whether acquisition is currently possible.
    #[inline]
    #[must_use]
    pub const fn can_acquire(&self) -> bool {
        self.in_flight.is_none()
    }
}

impl Default for PackedQueueRuntime {
    fn default() -> Self {
        Self::new()
    }
}

/// Active packed queue: layout + explicit runtime + required owner/domain binding.
///
/// Not `Clone`, not `Copy`. The device-side consumer cursor starts at offset `0`
/// with wrap counter `1` (VirtIO 1.2 section 2.8). Read-side acquisition is
/// exclusive: [`Self::acquire_next`] lends at most one
/// [`super::chain::PackedChainLease`] per queue. Dropping a lease aborts (no
/// cursor advance, no USED publication, no guest writes); VIO-7B adds the commit
/// path via [`super::chain::PackedChainLease::complete`], which publishes used
/// buffers head-last, advances the ring cursor, and releases the lease.
///
/// VIO-7A-R2: [`Debug`] redacts GPAs and layout internals; only size, owner,
/// memory domain, and runtime state are shown. This is an authority-bearing
/// type - raw GPAs must never escape through its debug output.
///
/// ```compile_fail
/// use virtio_queue::packed::ActivePackedQueue;
/// fn assert_clone<T: Clone>(_: &T) {}
/// fn demo(q: &ActivePackedQueue) {
///     assert_clone(q);
/// }
/// ```
pub struct ActivePackedQueue {
    layout: PackedQueueLayout,
    pub(crate) runtime: PackedQueueRuntime,
    device_owner: DeviceQueueOwner,
    memory_domain: MemoryDomainId,
}

impl core::fmt::Debug for ActivePackedQueue {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("ActivePackedQueue")
            .field("size", &self.layout.size())
            .field("runtime", &self.runtime)
            .field("memory_domain", &self.memory_domain)
            .finish_non_exhaustive()
    }
}

impl ActivePackedQueue {
    /// Validated layout.
    #[inline]
    #[must_use]
    pub(crate) const fn layout(&self) -> PackedQueueLayout {
        self.layout
    }

    /// Current device-side next-available position (offset + wrap).
    #[inline]
    #[must_use]
    pub const fn next_available(&self) -> PackedRingPosition {
        self.runtime.next_available
    }

    /// Current device-side next-used position (offset + wrap, VIO-7B).
    ///
    /// Equal to [`Self::next_available`] for the in-order packed device; exposed
    /// so used-publication progress and wrap transitions are observable.
    #[inline]
    #[must_use]
    pub const fn next_used(&self) -> PackedRingPosition {
        self.runtime.next_used
    }

    /// Borrow the runtime model (cursor + in-flight marker).
    #[inline]
    #[must_use]
    pub const fn runtime(&self) -> &PackedQueueRuntime {
        &self.runtime
    }

    /// Bound device owner.
    #[inline]
    #[must_use]
    pub const fn device_owner(&self) -> DeviceQueueOwner {
        self.device_owner
    }

    /// Guest memory domain committed at activation.
    #[inline]
    #[must_use]
    pub const fn memory_domain(&self) -> MemoryDomainId {
        self.memory_domain
    }

    /// Queue size.
    #[inline]
    #[must_use]
    pub const fn size(&self) -> PackedQueueSize {
        self.layout.size()
    }

    /// Operational packed finalization gate (VIO-7B).
    ///
    /// The VIO-7A foundation was read-side only and returned
    /// [`PackedConfigError::PackedRuntimeIncomplete`]. VIO-7B closes the
    /// write-side lifecycle (transactional completion with head-last used
    /// publication, device ring / `next_used` progress, and packed notification
    /// suppression), so operational finalization is now permitted and this
    /// returns `Ok(())`. The per-operation authority checks (operational proof,
    /// exact device/epoch binding, packed format, memory domain) still gate
    /// every acquire / complete / notify call individually.
    #[inline]
    pub const fn require_operational_finalization(&self) -> Result<(), PackedConfigError> {
        Ok(())
    }

    /// Validate operational proof matches this queue's owner (does **not** set owner).
    pub(crate) fn require_binding(
        &self,
        operational: &OperationalDevice<'_, '_>,
    ) -> Result<(), PackedRingError> {
        if operational.binding().matches_owner(self.device_owner) {
            Ok(())
        } else {
            Err(PackedRingError::DeviceBindingMismatch)
        }
    }

    /// Require that `memory` belongs to the domain committed at activation.
    pub(crate) fn require_memory_domain<M: GuestMemory>(
        &self,
        memory: &M,
    ) -> Result<(), PackedRingError> {
        let actual = memory.domain_id();
        if actual == self.memory_domain {
            Ok(())
        } else {
            Err(PackedRingError::MemoryDomainMismatch {
                expected: self.memory_domain,
                actual,
            })
        }
    }

    /// Poll for an available descriptor at the current device position (read-side peek).
    ///
    /// Sequence (VIO-7A acquire ordering):
    /// 1. validate owner binding, operational proof, exact format, and memory domain;
    /// 2. compute the address of the next descriptor;
    /// 3. read **only the flags**;
    /// 4. classify against the current device wrap;
    /// 5. if not `Available` -> [`PackedPollOutcome::Empty`] with no further reads;
    /// 6. execute the acquire barrier;
    /// 7. only then read address/length/id.
    ///
    /// Polling does not advance the cursor, does not create a lease, and `Empty`
    /// leaves all state unchanged.
    pub fn poll_next<M: GuestMemory, O: PackedQueueMemoryOrdering>(
        &self,
        operational: &OperationalDevice<'_, '_>,
        memory: &M,
        ordering: &O,
    ) -> Result<PackedPollOutcome, PackedRingError> {
        // 1. owner / operational / format / domain validation.
        if !operational.status_machine().may_process_queues() {
            return Err(PackedRingError::NotOperational);
        }
        self.require_binding(operational)?;
        // Exact-format gate (VIO-7A-R2): split proof cannot poll a packed queue.
        require_packed_format(operational).map_err(|_| PackedRingError::QueueFormatMismatch {
            expected: QueueFormat::Packed,
            actual: QueueFormat::Split,
        })?;
        self.require_memory_domain(memory)?;

        // 2. address of the next descriptor.
        let head = self.runtime.next_available;
        let desc_addr = self.layout.descriptor_slot_address(head.offset())?;

        // 3. read ONLY the flags (2 bytes at offset 14).
        let flags_addr = desc_addr.checked_add(14).map_err(|_| {
            PackedRingError::Config(PackedConfigError::RangeOverflow {
                area: PackedArea::DescriptorRing,
            })
        })?;
        let mut flags_bytes = [0u8; 2];
        memory
            .read_bytes(flags_addr, &mut flags_bytes)
            .map_err(PackedRingError::Memory)?;
        let flags_raw = u16::from_le_bytes(flags_bytes);

        // 4. availability-first (AR1-08): classify AVAIL/USED against the current
        //    wrap WITHOUT validating reserved bits. Bits on a slot that does not
        //    carry a current publication are never validated.
        let state = classify_raw_descriptor_state(flags_raw, head.wrap());

        // 5. not available -> Empty: no reserved validation, no barrier, no body.
        if state != PackedDescriptorState::Available {
            return Ok(PackedPollOutcome::Empty);
        }

        // 6. the descriptor claims publication at the cursor: NOW validate
        //    reserved bits.
        let _flags = PackedDescriptorFlags::from_raw_direct(flags_raw)
            .map_err(PackedRingError::InvalidFlags)?;

        // 7. acquire barrier.
        ordering.acquire_after_available_flag();

        // 8. only now read address / length / id (14 bytes at offset 0).
        let mut body = [0u8; 14];
        memory
            .read_bytes(desc_addr, &mut body)
            .map_err(PackedRingError::Memory)?;
        // Decode to ensure the read is meaningful (address/length/id), but the poll
        // returns only the head position; chain acquisition is a separate step.
        let mut full = [0u8; 16];
        full[..14].copy_from_slice(&body);
        full[14..16].copy_from_slice(&flags_bytes);
        let _desc =
            PackedDescriptor::decode_direct(&full).map_err(PackedRingError::InvalidFlags)?;

        Ok(PackedPollOutcome::Available { head })
    }
}

/// Lifecycle state of one packed virtqueue.
///
/// Not `Clone`, not `Copy`.
///
/// VIO-7A-R2: [`Debug`] redacts GPAs. Inactive shows only whether a config is
/// staged and whether an owner is bound; Active delegates to
/// [`ActivePackedQueue`]'s redacted Debug.
pub enum PackedQueue {
    /// Reset / never activated.
    Inactive {
        /// Optional staged configuration.
        staged: Option<PackedQueueConfig>,
        /// Owner bound before stage/activate.
        owner: Option<DeviceQueueOwner>,
    },
    /// Fully validated and active (read-side; operational finalization still blocked).
    Active(ActivePackedQueue),
}

impl core::fmt::Debug for PackedQueue {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Inactive { staged, owner } => f
                .debug_struct("PackedQueue::Inactive")
                .field("has_config", &staged.is_some())
                .field("has_owner", &owner.is_some())
                .finish(),
            Self::Active(a) => f.debug_tuple("PackedQueue::Active").field(a).finish(),
        }
    }
}

impl Default for PackedQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl PackedQueue {
    /// Create an unbound inactive queue.
    #[must_use]
    pub const fn new() -> Self {
        Self::Inactive {
            staged: None,
            owner: None,
        }
    }

    /// Create an inactive queue already bound to `owner`.
    #[must_use]
    pub const fn new_bound(owner: DeviceQueueOwner) -> Self {
        Self::Inactive {
            staged: None,
            owner: Some(owner),
        }
    }

    /// Whether active.
    #[inline]
    #[must_use]
    pub const fn is_ready(&self) -> bool {
        matches!(self, Self::Active(_))
    }

    /// Borrow active authority.
    #[inline]
    #[must_use]
    pub const fn active(&self) -> Option<&ActivePackedQueue> {
        match self {
            Self::Active(a) => Some(a),
            Self::Inactive { .. } => None,
        }
    }

    /// Mutable active authority.
    #[inline]
    #[must_use]
    pub fn active_mut(&mut self) -> Option<&mut ActivePackedQueue> {
        match self {
            Self::Active(a) => Some(a),
            Self::Inactive { .. } => None,
        }
    }

    /// Current owner binding if set.
    #[must_use]
    pub const fn owner(&self) -> Option<DeviceQueueOwner> {
        match self {
            Self::Inactive { owner, .. } => *owner,
            Self::Active(a) => Some(a.device_owner),
        }
    }

    /// Bind a device queue owner before staging/activation.
    pub fn bind_owner(&mut self, owner: DeviceQueueOwner) -> Result<(), PackedConfigError> {
        match self {
            Self::Active(_) => Err(PackedConfigError::ReconfigureWhileActive),
            Self::Inactive { owner: slot, .. } => {
                if let Some(existing) = *slot {
                    if existing != owner {
                        return Err(PackedConfigError::OwnerMismatch);
                    }
                }
                *slot = Some(owner);
                Ok(())
            }
        }
    }

    /// Stage configuration while inactive. Requires prior [`Self::bind_owner`].
    pub fn stage_config(&mut self, config: PackedQueueConfig) -> Result<(), PackedConfigError> {
        match self {
            Self::Active(_) => Err(PackedConfigError::ReconfigureWhileActive),
            Self::Inactive { staged, owner } => {
                if owner.is_none() {
                    return Err(PackedConfigError::OwnerNotBound);
                }
                *staged = Some(config);
                Ok(())
            }
        }
    }

    /// Transactional read-side activation against guest memory.
    ///
    /// Validates layout and region permissions, then commits the memory domain only
    /// after all validations pass (no partial state). This establishes the queue
    /// authority for acquire/complete/notify; from VIO-7B operational packed
    /// finalization is permitted ([`Self::require_operational_finalization`]).
    pub fn activate<M: GuestMemory>(&mut self, memory: &M) -> Result<(), PackedConfigError> {
        if self.is_ready() {
            return Err(PackedConfigError::AlreadyActive);
        }
        let (config, owner) = match self {
            Self::Inactive {
                staged: Some(c),
                owner: Some(o),
            } => (*c, *o),
            Self::Inactive { owner: None, .. } => return Err(PackedConfigError::OwnerNotBound),
            Self::Inactive { staged: None, .. } => return Err(PackedConfigError::IncompleteConfig),
            Self::Active(_) => return Err(PackedConfigError::AlreadyActive),
        };

        let layout = config.validate_layout()?;

        // Descriptor ring: device reads and writes.
        memory
            .validate_range(
                layout.descriptor_ring().start(),
                layout.descriptor_ring().length(),
                MemoryAccess::ReadWrite,
            )
            .map_err(|source| PackedConfigError::Memory {
                area: PackedArea::DescriptorRing,
                source,
            })?;
        // Driver event suppression: device reads.
        memory
            .validate_range(
                layout.driver_event().start(),
                layout.driver_event().length(),
                MemoryAccess::Read,
            )
            .map_err(|source| PackedConfigError::Memory {
                area: PackedArea::DriverEvent,
                source,
            })?;
        // Device event suppression: device writes.
        memory
            .validate_range(
                layout.device_event().start(),
                layout.device_event().length(),
                MemoryAccess::Write,
            )
            .map_err(|source| PackedConfigError::Memory {
                area: PackedArea::DeviceEvent,
                source,
            })?;

        // Domain committed only after all validations pass.
        let memory_domain = memory.domain_id();

        *self = Self::Active(ActivePackedQueue {
            layout,
            runtime: PackedQueueRuntime::new(),
            device_owner: owner,
            memory_domain,
        });
        Ok(())
    }

    /// Device reset: inactive; owner cleared (must rebind).
    pub fn device_reset(&mut self) {
        *self = Self::Inactive {
            staged: None,
            owner: None,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::virtio::queue::packed::flags::{PACKED_DESC_F_AVAIL, PACKED_DESC_F_USED};
    use crate::virtio::queue::packed::position::PACKED_MAX_QUEUE_SIZE;

    fn flags(avail: bool, used: bool) -> PackedDescriptorFlags {
        let mut raw = 0u16;
        if avail {
            raw |= PACKED_DESC_F_AVAIL;
        }
        if used {
            raw |= PACKED_DESC_F_USED;
        }
        PackedDescriptorFlags::from_raw_direct(raw).unwrap()
    }

    #[test]
    fn classification_exhaustive_table() {
        use PackedDescriptorState::*;
        use PackedWrapCounter::*;
        // expected wrap One
        assert_eq!(
            classify_descriptor_state(flags(false, false), One),
            Unavailable
        );
        assert_eq!(
            classify_descriptor_state(flags(false, true), One),
            InvalidCombination
        );
        assert_eq!(
            classify_descriptor_state(flags(true, false), One),
            Available
        );
        assert_eq!(classify_descriptor_state(flags(true, true), One), Used);
        // expected wrap Zero
        assert_eq!(classify_descriptor_state(flags(false, false), Zero), Used);
        assert_eq!(
            classify_descriptor_state(flags(false, true), Zero),
            Available
        );
        assert_eq!(
            classify_descriptor_state(flags(true, false), Zero),
            InvalidCombination
        );
        assert_eq!(
            classify_descriptor_state(flags(true, true), Zero),
            Unavailable
        );
    }

    #[test]
    fn zero_memory_not_available_at_initial_wrap() {
        // Initially-zero memory with the device's initial wrap (One) is Unavailable.
        let zero = PackedDescriptorFlags::from_raw_direct(0).unwrap();
        assert_eq!(
            classify_descriptor_state(zero, PackedWrapCounter::initial()),
            PackedDescriptorState::Unavailable
        );
    }

    #[test]
    fn queue_format_selection_from_features() {
        assert_eq!(
            QueueFormat::from_features(FeatureSet::empty()),
            QueueFormat::Split
        );
        let packed = FeatureSet::empty().with_bit(VIRTIO_F_RING_PACKED).unwrap();
        assert_eq!(QueueFormat::from_features(packed), QueueFormat::Packed);
        // A non-packed bit does not select packed.
        let other = FeatureSet::empty()
            .with_bit(crate::virtio::core::VIRTIO_F_VERSION_1)
            .unwrap();
        assert_eq!(QueueFormat::from_features(other), QueueFormat::Split);
    }

    #[test]
    fn active_initial_cursor_is_offset_zero_wrap_one() {
        let st = crate::virtio::core::DeviceStatusMachine::try_new().unwrap();
        let mut q = PackedQueue::new_bound(st.queue_owner());
        let size = PackedQueueSize::new(4, PACKED_MAX_QUEUE_SIZE).unwrap();
        let cfg = PackedQueueConfig::new(
            size,
            PackedQueueAddresses {
                descriptor_ring: crate::virtio::core::GuestAddress::new(0x1000),
                driver_event: crate::virtio::core::GuestAddress::new(0x2000),
                device_event: crate::virtio::core::GuestAddress::new(0x3000),
            },
        );
        q.stage_config(cfg).unwrap();
        q.activate(&AllowAll::new()).unwrap();
        let a = q.active().unwrap();
        assert_eq!(a.next_available().offset(), 0);
        assert_eq!(a.next_available().wrap(), PackedWrapCounter::One);
        // VIO-7B: used cursor starts aligned with the available cursor.
        assert_eq!(a.next_used(), a.next_available());
        // Operational finalization is permitted (write-side lifecycle complete).
        assert_eq!(a.require_operational_finalization(), Ok(()));
    }

    struct AllowAll {
        domain: MemoryDomainId,
    }
    impl AllowAll {
        fn new() -> Self {
            Self {
                domain: MemoryDomainId::allocate().unwrap(),
            }
        }
    }
    impl GuestMemory for AllowAll {
        fn domain_id(&self) -> MemoryDomainId {
            self.domain
        }
        fn validate_range(
            &self,
            _address: crate::virtio::core::GuestAddress,
            length: u64,
            _access: MemoryAccess,
        ) -> Result<(), MemoryError> {
            if length == 0 {
                return Err(MemoryError::OutOfRange);
            }
            Ok(())
        }
        fn read_bytes(
            &self,
            _address: crate::virtio::core::GuestAddress,
            _output: &mut [u8],
        ) -> Result<(), MemoryError> {
            Err(MemoryError::Backend)
        }
        fn write_bytes(
            &mut self,
            _address: crate::virtio::core::GuestAddress,
            _input: &[u8],
        ) -> Result<(), MemoryError> {
            Err(MemoryError::Backend)
        }
    }
}
