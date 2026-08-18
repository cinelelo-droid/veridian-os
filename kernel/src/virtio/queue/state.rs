//! Split queue lifecycle: inactive / active with transactional activation.
//!
//! # Authority model (VIO-4R3)
//!
//! - [`ActiveSplitQueue`] / [`SplitQueue`] are not `Copy` or `Clone`.
//! - Queues must be bound to a [`DeviceQueueOwner`] **before** activation.
//! - Runtime operations only validate the operational proof against that owner;
//!   they never establish ownership.
//! - [`QueueGeneration`] is diagnostic only.

use crate::virtio::core::{
    DeviceQueueOwner, GuestMemory, MemoryAccess, MemoryDomainId, OperationalDevice,
    VIRTIO_F_RING_RESET,
};

use crate::virtio::queue::format::{QueueFormat, QueueFormatError, require_split_format};

/// Convert a [`QueueFormatError`] from `require_split_format` into the
/// corresponding
/// [`RingError::QueueFormatMismatch`](crate::virtio::queue::ring::RingError::QueueFormatMismatch).
#[inline]
fn split_format_mismatch(_e: QueueFormatError) -> crate::virtio::queue::ring::RingError {
    crate::virtio::queue::ring::RingError::QueueFormatMismatch {
        expected: QueueFormat::Split,
        actual: QueueFormat::Packed,
    }
}

use crate::virtio::queue::config::{SplitQueueConfig, ValidatedSplitConfig, require_complete};
use crate::virtio::queue::error::{QueueArea, QueueConfigError, Result};
use crate::virtio::queue::layout::SplitQueueLayout;
use crate::virtio::queue::ring::SplitQueueRuntime;
use crate::virtio::queue::size::QueueSize;

/// Diagnostic epoch counter (not a security authority).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub struct QueueGeneration(u64);

impl QueueGeneration {
    /// Current generation value.
    #[inline]
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }

    /// Checked increment; saturates at `u64::MAX` without panicking.
    #[inline]
    #[must_use]
    pub const fn bumped(self) -> Self {
        match self.0.checked_add(1) {
            Some(n) => Self(n),
            None => Self(u64::MAX),
        }
    }
}

/// Active split queue: layout + private runtime + required owner binding.
#[derive(Debug)]
pub struct ActiveSplitQueue {
    size: QueueSize,
    layout: SplitQueueLayout,
    generation: QueueGeneration,
    runtime: SplitQueueRuntime,
    /// Owner established before activation (required).
    owner: DeviceQueueOwner,
    /// Guest address-space domain validated at activation (VIO-4R4).
    memory_domain: MemoryDomainId,
}

impl ActiveSplitQueue {
    /// Queue size.
    #[inline]
    #[must_use]
    pub const fn size(&self) -> QueueSize {
        self.size
    }

    /// Validated layout.
    #[inline]
    #[must_use]
    pub const fn layout(&self) -> SplitQueueLayout {
        self.layout
    }

    /// Diagnostic generation.
    #[inline]
    #[must_use]
    pub const fn generation(&self) -> QueueGeneration {
        self.generation
    }

    /// Bound queue owner (set before activation).
    #[inline]
    #[must_use]
    pub const fn owner(&self) -> DeviceQueueOwner {
        self.owner
    }

    /// Guest memory domain committed at activation (VIO-4R4).
    #[inline]
    #[must_use]
    pub const fn memory_domain(&self) -> MemoryDomainId {
        self.memory_domain
    }

    pub(crate) fn runtime(&self) -> &SplitQueueRuntime {
        &self.runtime
    }

    pub(crate) fn runtime_mut(&mut self) -> &mut SplitQueueRuntime {
        &mut self.runtime
    }

    /// Validate operational proof matches this queue's owner (does **not** set owner).
    pub(crate) fn require_binding(
        &self,
        operational: &OperationalDevice<'_, '_>,
    ) -> core::result::Result<(), crate::virtio::queue::ring::RingError> {
        if operational.binding().matches_owner(self.owner) {
            Ok(())
        } else {
            Err(crate::virtio::queue::ring::RingError::DeviceBindingMismatch)
        }
    }

    /// Require that `memory` belongs to the domain validated at activation (VIO-4R4).
    ///
    /// Must run before any guest-memory call on the active queue.
    pub(crate) fn require_memory_domain<M: GuestMemory>(
        &self,
        memory: &M,
    ) -> core::result::Result<(), crate::virtio::queue::ring::RingError> {
        let actual = memory.domain_id();
        if actual == self.memory_domain {
            Ok(())
        } else {
            Err(
                crate::virtio::queue::ring::RingError::MemoryDomainMismatch {
                    expected: self.memory_domain,
                    actual,
                },
            )
        }
    }
}

/// Lifecycle state of one split virtqueue.
#[derive(Debug)]
pub enum SplitQueue {
    /// Reset / never activated.
    Inactive {
        /// Diagnostic generation after last reset.
        generation: QueueGeneration,
        /// Optional staged raw config.
        staged: Option<SplitQueueConfig>,
        /// Owner bound before stage/activate (VIO-4R3).
        owner: Option<DeviceQueueOwner>,
    },
    /// Fully validated and active.
    Active(ActiveSplitQueue),
}

impl Default for SplitQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl SplitQueue {
    /// Create an unbound inactive queue.
    #[must_use]
    pub const fn new() -> Self {
        Self::Inactive {
            generation: QueueGeneration(0),
            staged: None,
            owner: None,
        }
    }

    /// Create an inactive queue already bound to `owner` (VIO-4R4).
    ///
    /// Preferred over `new` + `bind_owner` when the only valid initial state is bound.
    #[must_use]
    pub const fn new_bound(owner: DeviceQueueOwner) -> Self {
        Self::Inactive {
            generation: QueueGeneration(0),
            staged: None,
            owner: Some(owner),
        }
    }

    /// Whether fully validated and active.
    #[inline]
    #[must_use]
    pub const fn is_ready(&self) -> bool {
        matches!(self, Self::Active(_))
    }

    /// Borrow active authority.
    #[inline]
    #[must_use]
    pub const fn active(&self) -> Option<&ActiveSplitQueue> {
        match self {
            Self::Active(a) => Some(a),
            Self::Inactive { .. } => None,
        }
    }

    /// Mutable active authority.
    #[inline]
    #[must_use]
    pub fn active_mut(&mut self) -> Option<&mut ActiveSplitQueue> {
        match self {
            Self::Active(a) => Some(a),
            Self::Inactive { .. } => None,
        }
    }

    /// Current diagnostic generation.
    #[must_use]
    pub const fn generation(&self) -> QueueGeneration {
        match self {
            Self::Inactive { generation, .. } => *generation,
            Self::Active(a) => a.generation,
        }
    }

    /// Current owner binding if set.
    #[must_use]
    pub const fn owner(&self) -> Option<DeviceQueueOwner> {
        match self {
            Self::Inactive { owner, .. } => *owner,
            Self::Active(a) => Some(a.owner),
        }
    }

    /// Bind a device queue owner before staging/activation (VIO-4R3).
    ///
    /// Rejects rebind while active or when already bound to a different owner.
    pub fn bind_owner(&mut self, owner: DeviceQueueOwner) -> Result<()> {
        match self {
            Self::Active(_) => Err(QueueConfigError::ReconfigureWhileActive),
            Self::Inactive {
                owner: slot,
                staged: _,
                generation: _,
            } => {
                if let Some(existing) = *slot {
                    if existing != owner {
                        return Err(QueueConfigError::OwnerMismatch);
                    }
                }
                *slot = Some(owner);
                Ok(())
            }
        }
    }

    /// Stage configuration while inactive. Requires prior [`Self::bind_owner`].
    pub fn stage_config(&mut self, config: SplitQueueConfig) -> Result<()> {
        match self {
            Self::Active(_) => Err(QueueConfigError::ReconfigureWhileActive),
            Self::Inactive {
                staged,
                owner,
                generation: _,
            } => {
                if owner.is_none() {
                    return Err(QueueConfigError::OwnerNotBound);
                }
                *staged = Some(config);
                Ok(())
            }
        }
    }

    /// Transactional activation against guest memory.
    ///
    /// Requires owner binding and complete staged config.
    pub fn activate<M: GuestMemory>(&mut self, memory: &M) -> Result<()> {
        if self.is_ready() {
            return Err(QueueConfigError::AlreadyActive);
        }
        let (config, owner, generation) = match self {
            Self::Inactive {
                staged: Some(c),
                owner: Some(o),
                generation,
            } => (*c, *o, *generation),
            Self::Inactive {
                owner: None,
                staged: _,
                generation: _,
            } => {
                return Err(QueueConfigError::OwnerNotBound);
            }
            Self::Inactive {
                staged: None,
                owner: _,
                generation: _,
            } => {
                return Err(QueueConfigError::IncompleteConfig);
            }
            Self::Active(_) => return Err(QueueConfigError::AlreadyActive),
        };
        require_complete(&config)?;

        let validated = ValidatedSplitConfig::from_config(&config)?;
        let layout = validated.layout();

        memory
            .validate_range(
                layout.desc().start(),
                layout.desc().length(),
                MemoryAccess::Read,
            )
            .map_err(|source| QueueConfigError::Memory {
                area: QueueArea::Descriptor,
                source,
            })?;
        memory
            .validate_range(
                layout.avail().start(),
                layout.avail().length(),
                MemoryAccess::Read,
            )
            .map_err(|source| QueueConfigError::Memory {
                area: QueueArea::Available,
                source,
            })?;
        memory
            .validate_range(
                layout.used().start(),
                layout.used().length(),
                MemoryAccess::Write,
            )
            .map_err(|source| QueueConfigError::Memory {
                area: QueueArea::Used,
                source,
            })?;

        // Domain is committed only after all layout/permission validations pass.
        let memory_domain = memory.domain_id();

        *self = Self::Active(ActiveSplitQueue {
            size: validated.size(),
            layout,
            generation,
            runtime: SplitQueueRuntime::new(),
            owner,
            memory_domain,
        });
        Ok(())
    }

    /// Device reset: inactive with bumped generation; owner cleared (must rebind).
    pub fn device_reset(&mut self) {
        let next = self.generation().bumped();
        *self = Self::Inactive {
            generation: next,
            staged: None,
            owner: None,
        };
    }

    /// Per-queue reset bound to matching operational proof (VIO-4R2/R3).
    ///
    /// VIO-7A-R2: rejects packed operational proofs with
    /// [`RingError::QueueFormatMismatch`](crate::virtio::queue::ring::RingError::QueueFormatMismatch)
    /// even when `VIRTIO_F_RING_RESET` is negotiated.
    pub fn queue_reset_bound(
        &mut self,
        operational: &OperationalDevice<'_, '_>,
    ) -> core::result::Result<(), crate::virtio::queue::ring::RingError> {
        if !operational.contains(VIRTIO_F_RING_RESET) {
            return Err(crate::virtio::queue::ring::RingError::FeatureNotNegotiated);
        }
        let active = self
            .active()
            .ok_or(crate::virtio::queue::ring::RingError::NotReady)?;
        active.require_binding(operational)?;
        // Exact-format gate (VIO-7A-R2): packed proof cannot reset a split queue.
        require_split_format(operational).map_err(split_format_mismatch)?;
        self.device_reset();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::virtio::core::{
        ACKNOWLEDGE, DRIVER, DRIVER_OK, DeviceStatus, DeviceStatusMachine, FEATURES_OK,
        FeatureNegotiation, FeatureSet, FeatureValidationPolicy, GuestAddress, MemoryError,
        VIRTIO_F_RING_RESET, VIRTIO_F_VERSION_1,
    };
    use crate::virtio::queue::layout::SplitQueueAddresses;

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
            _address: GuestAddress,
            length: u64,
            _access: MemoryAccess,
        ) -> core::result::Result<(), MemoryError> {
            if length == 0 {
                return Err(MemoryError::OutOfRange);
            }
            Ok(())
        }

        fn read_bytes(
            &self,
            _address: GuestAddress,
            _output: &mut [u8],
        ) -> core::result::Result<(), MemoryError> {
            Err(MemoryError::Backend)
        }

        fn write_bytes(
            &mut self,
            _address: GuestAddress,
            _input: &[u8],
        ) -> core::result::Result<(), MemoryError> {
            Err(MemoryError::Backend)
        }
    }

    fn good_config() -> SplitQueueConfig {
        SplitQueueConfig::new(
            4,
            256,
            SplitQueueAddresses {
                desc: GuestAddress::new(0x1000),
                avail: GuestAddress::new(0x2000),
                used: GuestAddress::new(0x3000),
            },
        )
    }

    fn live_with_ring_reset() -> (DeviceStatusMachine, FeatureNegotiation) {
        let mut st = DeviceStatusMachine::try_new().unwrap();
        let offered = FeatureSet::empty()
            .with_bit(VIRTIO_F_VERSION_1)
            .unwrap()
            .with_bit(VIRTIO_F_RING_RESET)
            .unwrap();
        let mut neg = FeatureNegotiation::try_new(
            st.queue_owner(),
            offered,
            FeatureValidationPolicy::sandbox_default(),
        )
        .unwrap();
        neg.set_acknowledged(offered).unwrap();
        neg.accept_features_ok().unwrap();
        st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE), None)
            .unwrap();
        st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER), None)
            .unwrap();
        st.driver_write(
            DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK),
            Some(neg.negotiated().unwrap()),
        )
        .unwrap();
        st.driver_write(
            DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK | DRIVER_OK),
            None,
        )
        .unwrap();
        (st, neg)
    }

    #[test]
    fn activate_requires_owner() {
        let mut q = SplitQueue::new();
        assert_eq!(
            q.stage_config(good_config()).unwrap_err(),
            QueueConfigError::OwnerNotBound
        );
        let st = DeviceStatusMachine::try_new().unwrap();
        q.bind_owner(st.queue_owner()).unwrap();
        q.stage_config(good_config()).unwrap();
        q.activate(&AllowAll::new()).unwrap();
        assert!(q.is_ready());
    }

    #[test]
    fn activate_and_reset_clears_owner() {
        let st = DeviceStatusMachine::try_new().unwrap();
        let mut q = SplitQueue::new_bound(st.queue_owner());
        q.stage_config(good_config()).unwrap();
        q.activate(&AllowAll::new()).unwrap();
        q.device_reset();
        assert!(!q.is_ready());
        assert!(q.owner().is_none());
    }

    #[test]
    fn queue_reset_bound_requires_ring_reset() {
        let (st, neg) = live_with_ring_reset();
        let op = st.operational(neg.negotiated().unwrap()).unwrap();
        let mut q = SplitQueue::new_bound(st.queue_owner());
        q.stage_config(good_config()).unwrap();
        q.activate(&AllowAll::new()).unwrap();
        q.queue_reset_bound(&op).unwrap();
        assert!(!q.is_ready());
    }

    #[test]
    fn foreign_owner_rejected_on_operational() {
        let st_a = DeviceStatusMachine::try_new().unwrap();
        let st_b = DeviceStatusMachine::try_new().unwrap();
        let mut q = SplitQueue::new_bound(st_a.queue_owner());
        q.stage_config(good_config()).unwrap();
        q.activate(&AllowAll::new()).unwrap();
        // Build operational for B after features
        let offered = FeatureSet::empty().with_bit(VIRTIO_F_VERSION_1).unwrap();
        let mut neg = FeatureNegotiation::try_new(
            st_b.queue_owner(),
            offered,
            FeatureValidationPolicy::sandbox_default(),
        )
        .unwrap();
        neg.set_acknowledged(offered).unwrap();
        neg.accept_features_ok().unwrap();
        let mut st_b = st_b;
        st_b.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE), None)
            .unwrap();
        st_b.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER), None)
            .unwrap();
        st_b.driver_write(
            DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK),
            Some(neg.negotiated().unwrap()),
        )
        .unwrap();
        st_b.driver_write(
            DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK | DRIVER_OK),
            None,
        )
        .unwrap();
        let op_b = st_b.operational(neg.negotiated().unwrap()).unwrap();
        assert!(matches!(
            q.active().unwrap().require_binding(&op_b),
            Err(crate::virtio::queue::ring::RingError::DeviceBindingMismatch)
        ));
    }
}
