//! Notification and virtual interrupt abstractions.
//!
//! Delivery mechanisms (MSI-X, MMIO irq, IPC) are adapter concerns. The core
//! only records *intent* when a notification should be sent.

use crate::virtio::core::error::VirtioError;

/// Queue selector used in notifications (transport-independent index).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct QueueIndex(pub u16);

/// Driver → device: buffers may be available on a virtqueue.
pub trait AvailableBufferNotify {
    /// Signal that the driver may have published available buffers.
    fn notify_available(&mut self, queue: QueueIndex) -> Result<(), VirtioError>;
}

/// Device → driver: used buffers and configuration change events.
pub trait VirtualInterrupt {
    /// Signal that used buffers may be available on `queue`.
    fn interrupt_used(&mut self, queue: QueueIndex) -> Result<(), VirtioError>;

    /// Signal a device configuration change.
    fn interrupt_config(&mut self) -> Result<(), VirtioError>;
}

/// Optional publication barrier between guest-visible memory writes.
///
/// Real adapters map this to fence / store-release semantics. Tests may no-op.
///
/// Prefer [`QueueMemoryOrdering`] for virtqueue acquire/used publish paths (VIO-4R0).
pub trait MemoryBarrier {
    /// Ensure prior writes are visible before subsequent writes or notifications.
    fn publish(&self);
}

/// No-op barrier for single-threaded host tests.
#[derive(Clone, Copy, Debug, Default)]
pub struct NopBarrier;

impl MemoryBarrier for NopBarrier {
    #[inline]
    fn publish(&self) {}
}

/// Semantic memory-ordering contracts for split virtqueue runtime (VIO-4R0).
///
/// The four methods are intentionally distinct so adapters and recorders can
/// prove the correct fence is used at each commit point. The core never emits
/// architecture-specific fences; adapters map these hooks.
pub trait QueueMemoryOrdering {
    /// After reading `avail.idx`, before reading avail ring entries / descriptors.
    fn acquire_after_avail_idx(&self);
    /// After writing the used element, before writing `used.idx` (used commit).
    fn release_before_used_idx(&self);
    /// After `used.idx` is visible, before reading notification suppression state.
    fn barrier_before_notification_check(&self);
    /// After the device writes suppression fields (`used.flags` / `avail_event`).
    fn release_after_suppression_write(&self);
}

/// No-op ordering for single-threaded host tests.
#[derive(Clone, Copy, Debug, Default)]
pub struct NopQueueMemoryOrdering;

impl QueueMemoryOrdering for NopQueueMemoryOrdering {
    #[inline]
    fn acquire_after_avail_idx(&self) {}
    #[inline]
    fn release_before_used_idx(&self) {}
    #[inline]
    fn barrier_before_notification_check(&self) {}
    #[inline]
    fn release_after_suppression_write(&self) {}
}

/// Step codes for [`RecordingQueueMemoryOrdering`].
pub mod order_step {
    /// `acquire_after_avail_idx`
    pub const ACQUIRE_AFTER_AVAIL_IDX: u8 = 1;
    /// `release_before_used_idx`
    pub const RELEASE_BEFORE_USED_IDX: u8 = 2;
    /// `barrier_before_notification_check`
    pub const BARRIER_BEFORE_NOTIFY_CHECK: u8 = 3;
    /// `release_after_suppression_write`
    pub const RELEASE_AFTER_SUPPRESSION_WRITE: u8 = 4;
}

/// Max recorded ordering steps.
pub(crate) const MAX_ORDER_STEPS: usize = 64;

/// Host-side recorder of ordering calls (tests / evidence).
///
/// Uses `RefCell` so the trait can take `&self` while tests inspect the log.
#[derive(Debug, Default)]
pub struct RecordingQueueMemoryOrdering {
    steps: core::cell::RefCell<heapless_steps::StepBuf>,
}

mod heapless_steps {
    use super::MAX_ORDER_STEPS;

    #[derive(Debug)]
    pub struct StepBuf {
        buf: [u8; MAX_ORDER_STEPS],
        len: usize,
    }

    impl Default for StepBuf {
        fn default() -> Self {
            Self {
                buf: [0; MAX_ORDER_STEPS],
                len: 0,
            }
        }
    }

    impl StepBuf {
        pub fn push(&mut self, code: u8) {
            if self.len < MAX_ORDER_STEPS {
                self.buf[self.len] = code;
                self.len += 1;
            }
        }
        pub fn clear(&mut self) {
            self.len = 0;
        }
        pub fn as_slice(&self) -> &[u8] {
            &self.buf[..self.len]
        }
    }
}

impl RecordingQueueMemoryOrdering {
    /// Create an empty recorder.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Snapshot of recorded step codes.
    #[must_use]
    pub fn snapshot(&self) -> heapless_vec::StepSnap {
        let g = self.steps.borrow();
        heapless_vec::StepSnap::from_slice(g.as_slice())
    }

    /// Clear the log.
    pub fn clear(&self) {
        self.steps.borrow_mut().clear();
    }
}

/// Small owned snapshot of step codes (no alloc).
pub mod heapless_vec {
    use super::MAX_ORDER_STEPS;

    /// Owned copy of recorded steps.
    #[derive(Clone, Debug, Eq, PartialEq)]
    pub struct StepSnap {
        buf: [u8; MAX_ORDER_STEPS],
        len: usize,
    }

    impl StepSnap {
        /// From a slice (truncated to capacity).
        #[must_use]
        pub fn from_slice(s: &[u8]) -> Self {
            let mut buf = [0u8; MAX_ORDER_STEPS];
            let len = s.len().min(MAX_ORDER_STEPS);
            buf[..len].copy_from_slice(&s[..len]);
            Self { buf, len }
        }
        /// As slice.
        #[must_use]
        pub fn as_slice(&self) -> &[u8] {
            &self.buf[..self.len]
        }
        /// Len.
        #[must_use]
        pub const fn len(&self) -> usize {
            self.len
        }
        /// Empty?
        #[must_use]
        pub const fn is_empty(&self) -> bool {
            self.len == 0
        }
    }
}

impl QueueMemoryOrdering for RecordingQueueMemoryOrdering {
    fn acquire_after_avail_idx(&self) {
        self.steps
            .borrow_mut()
            .push(order_step::ACQUIRE_AFTER_AVAIL_IDX);
    }
    fn release_before_used_idx(&self) {
        self.steps
            .borrow_mut()
            .push(order_step::RELEASE_BEFORE_USED_IDX);
    }
    fn barrier_before_notification_check(&self) {
        self.steps
            .borrow_mut()
            .push(order_step::BARRIER_BEFORE_NOTIFY_CHECK);
    }
    fn release_after_suppression_write(&self) {
        self.steps
            .borrow_mut()
            .push(order_step::RELEASE_AFTER_SUPPRESSION_WRITE);
    }
}
