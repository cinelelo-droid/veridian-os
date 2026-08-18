//! Fixed-capacity multi-queue registry for device reset (DS-04).
//!
//! No heap. Capacity is a const generic. Not `Clone` (would duplicate active authority).
//! Queues are bound to a shared [`DeviceQueueOwner`] at construction (VIO-4R3/R4).

use core::fmt;

use crate::virtio::core::{DeviceQueueOwner, GuestMemory};
use crate::virtio::queue::{QueueConfigError, SplitQueue, SplitQueueConfig};

/// Errors for [`QueueSet`] construction (VIO-4R4).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QueueSetError {
    /// Const capacity exceeds `u16::MAX` (no silent truncation).
    CapacityExceedsU16 {
        /// Requested const capacity.
        n: usize,
    },
    /// Zero-capacity sets are not useful for device models.
    ZeroCapacity,
}

impl fmt::Display for QueueSetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CapacityExceedsU16 { n } => {
                write!(f, "queue set capacity {n} exceeds u16::MAX")
            }
            Self::ZeroCapacity => write!(f, "queue set capacity must be non-zero"),
        }
    }
}

/// Fixed set of split queues owned by one device identity.
///
/// After [`Self::device_reset_all`], [`Self::owner`] returns `None` until
/// [`Self::rebind_owner`] publishes a new shared owner (VIO-4R4).
#[derive(Debug)]
pub struct QueueSet<const N: usize> {
    owner: Option<DeviceQueueOwner>,
    /// Capacity proven `<= u16::MAX` at construction.
    capacity_u16: u16,
    queues: [SplitQueue; N],
}

impl<const N: usize> QueueSet<N> {
    /// Create N inactive queues bound to `owner` before any runtime use.
    ///
    /// Rejects `N == 0` and `N > u16::MAX` with a typed error (no `N as u16`
    /// truncation). Prefer this over any infallible constructor.
    pub fn try_new(owner: DeviceQueueOwner) -> core::result::Result<Self, QueueSetError> {
        if N == 0 {
            return Err(QueueSetError::ZeroCapacity);
        }
        let capacity_u16 = match u16::try_from(N) {
            Ok(c) if c > 0 => c,
            Ok(_) => return Err(QueueSetError::ZeroCapacity),
            Err(_) => return Err(QueueSetError::CapacityExceedsU16 { n: N }),
        };
        let queues = core::array::from_fn(|_| SplitQueue::new_bound(owner));
        Ok(Self {
            owner: Some(owner),
            capacity_u16,
            queues,
        })
    }

    /// Shared device owner for all queues in this set, if currently bound.
    ///
    /// Returns `None` after [`Self::device_reset_all`] until rebind.
    #[inline]
    #[must_use]
    pub const fn owner(&self) -> Option<DeviceQueueOwner> {
        self.owner
    }

    /// Number of queue slots (validated at construction).
    #[inline]
    #[must_use]
    pub const fn capacity(&self) -> u16 {
        self.capacity_u16
    }

    /// Immutable queue reference.
    pub fn get(&self, index: u16) -> core::result::Result<&SplitQueue, QueueConfigError> {
        self.queues
            .get(usize::from(index))
            .ok_or(QueueConfigError::QueueIndexOutOfBounds {
                index,
                capacity: self.capacity_u16,
            })
    }

    /// Mutable queue reference.
    pub fn get_mut(
        &mut self,
        index: u16,
    ) -> core::result::Result<&mut SplitQueue, QueueConfigError> {
        let cap = self.capacity_u16;
        self.queues
            .get_mut(usize::from(index))
            .ok_or(QueueConfigError::QueueIndexOutOfBounds {
                index,
                capacity: cap,
            })
    }

    /// Stage configuration for one queue.
    pub fn stage(
        &mut self,
        index: u16,
        config: SplitQueueConfig,
    ) -> core::result::Result<(), QueueConfigError> {
        self.get_mut(index)?.stage_config(config)
    }

    /// Activate one queue.
    pub fn activate<M: GuestMemory>(
        &mut self,
        index: u16,
        memory: &M,
    ) -> core::result::Result<(), QueueConfigError> {
        self.get_mut(index)?.activate(memory)
    }

    /// Device reset: deactivate all queues and clear the set owner (DS-04 / VIO-4R4).
    ///
    /// Individual queues lose their binding; [`Self::owner`] becomes `None`.
    pub fn device_reset_all(&mut self) {
        for q in &mut self.queues {
            q.device_reset();
        }
        self.owner = None;
    }

    /// Rebind all queues to a new owner (after device epoch change).
    ///
    /// Transactional: validates capacity state, rebuilds every queue bound to
    /// `owner`, then publishes the set owner. A failure cannot leave a mixed
    /// owner view (rebuild is local and infallible once capacity is known).
    pub fn rebind_owner(
        &mut self,
        owner: DeviceQueueOwner,
    ) -> core::result::Result<(), QueueConfigError> {
        // Capacity already proven at try_new; rebuild all queues then publish.
        let rebuilt = core::array::from_fn(|_| SplitQueue::new_bound(owner));
        self.queues = rebuilt;
        self.owner = Some(owner);
        Ok(())
    }

    /// Whether any queue is ready.
    #[must_use]
    pub fn any_ready(&self) -> bool {
        self.queues.iter().any(|q| q.is_ready())
    }

    /// Count of ready queues.
    #[must_use]
    pub fn ready_count(&self) -> usize {
        self.queues.iter().filter(|q| q.is_ready()).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::virtio::core::{
        DeviceStatusMachine, GuestAddress, GuestMemory, MemoryAccess, MemoryDomainId, MemoryError,
    };
    use crate::virtio::queue::SplitQueueAddresses;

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
            _: GuestAddress,
            length: u64,
            _: MemoryAccess,
        ) -> core::result::Result<(), MemoryError> {
            if length == 0 {
                Err(MemoryError::OutOfRange)
            } else {
                Ok(())
            }
        }
        fn read_bytes(
            &self,
            _: GuestAddress,
            _: &mut [u8],
        ) -> core::result::Result<(), MemoryError> {
            Err(MemoryError::Backend)
        }
        fn write_bytes(
            &mut self,
            _: GuestAddress,
            _: &[u8],
        ) -> core::result::Result<(), MemoryError> {
            Err(MemoryError::Backend)
        }
    }

    fn cfg(base: u64) -> SplitQueueConfig {
        SplitQueueConfig::new(
            4,
            64,
            SplitQueueAddresses {
                desc: GuestAddress::new(base),
                avail: GuestAddress::new(base + 0x1000),
                used: GuestAddress::new(base + 0x2000),
            },
        )
    }

    #[test]
    fn ds04_device_reset_clears_all_queues() {
        let st = DeviceStatusMachine::try_new().unwrap();
        let mut set = QueueSet::<4>::try_new(st.queue_owner()).unwrap();
        set.stage(0, cfg(0x1000)).unwrap();
        set.stage(1, cfg(0x10000)).unwrap();
        set.activate(0, &AllowAll::new()).unwrap();
        set.activate(1, &AllowAll::new()).unwrap();
        assert_eq!(set.ready_count(), 2);
        set.device_reset_all();
        assert!(!set.any_ready());
        assert!(!set.get(0).unwrap().is_ready());
        assert!(!set.get(1).unwrap().is_ready());
        assert!(set.owner().is_none());
        assert!(set.get(0).unwrap().owner().is_none());
    }

    #[test]
    fn index_bounds() {
        let st = DeviceStatusMachine::try_new().unwrap();
        let set = QueueSet::<2>::try_new(st.queue_owner()).unwrap();
        assert!(matches!(
            set.get(2),
            Err(QueueConfigError::QueueIndexOutOfBounds { .. })
        ));
    }

    #[test]
    fn rebind_after_reset_is_transactional() {
        let st = DeviceStatusMachine::try_new().unwrap();
        let mut set = QueueSet::<2>::try_new(st.queue_owner()).unwrap();
        set.device_reset_all();
        assert!(set.owner().is_none());
        let st2 = DeviceStatusMachine::try_new().unwrap();
        set.rebind_owner(st2.queue_owner()).unwrap();
        assert_eq!(set.owner(), Some(st2.queue_owner()));
        assert_eq!(set.get(0).unwrap().owner(), Some(st2.queue_owner()));
        assert_eq!(set.get(1).unwrap().owner(), Some(st2.queue_owner()));
    }
}
