//! Typed configuration and lifecycle errors for split virtqueues (VIO-2).
//!
//! Kept in `virtio-queue` (not collapsed into `crate::virtio::core::QueueError::Layout`)
//! so activation failures remain precise without bloating the core taxonomy.
//! Conversion to `VirtioError::Queue` is available for shared surfaces.

use core::fmt;

use crate::virtio::core::{MemoryError, QueueError, VirtioError};

/// Which split-queue memory area a failure refers to.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum QueueArea {
    /// Descriptor table (Descriptor Area).
    Descriptor,
    /// Available ring (Driver Area).
    Available,
    /// Used ring (Device Area).
    Used,
}

impl fmt::Display for QueueArea {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Descriptor => write!(f, "descriptor"),
            Self::Available => write!(f, "available"),
            Self::Used => write!(f, "used"),
        }
    }
}

/// Queue size validation failure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QueueSizeError {
    /// Selected size is zero.
    Zero,
    /// Selected size is not a power of two.
    NotPowerOfTwo {
        /// Offending size.
        size: u16,
    },
    /// Selected size exceeds the global VirtIO maximum (32768).
    AboveGlobalMax {
        /// Offending size.
        size: u16,
    },
    /// Selected size exceeds the device-announced maximum for this queue.
    AboveDeviceMax {
        /// Selected size.
        selected: u16,
        /// Device maximum.
        device_max: u16,
    },
    /// Device maximum itself is invalid (zero / not power of two / > 32768).
    InvalidDeviceMax {
        /// Offending device maximum.
        device_max: u16,
    },
}

impl fmt::Display for QueueSizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Zero => write!(f, "queue size is zero"),
            Self::NotPowerOfTwo { size } => write!(f, "queue size {size} is not a power of two"),
            Self::AboveGlobalMax { size } => {
                write!(f, "queue size {size} exceeds global max 32768")
            }
            Self::AboveDeviceMax {
                selected,
                device_max,
            } => write!(f, "queue size {selected} exceeds device max {device_max}"),
            Self::InvalidDeviceMax { device_max } => {
                write!(f, "invalid device queue max {device_max}")
            }
        }
    }
}

/// Split queue configuration / activation errors (VIO-2).
#[derive(Clone, Copy, Eq, PartialEq)]
pub enum QueueConfigError {
    /// Queue size validation failed.
    Size(QueueSizeError),
    /// Area base address is misaligned.
    Misaligned {
        /// Affected area.
        area: QueueArea,
        /// Required alignment in bytes.
        align: u64,
        /// Offending address.
        address: u64,
    },
    /// `address + length` overflowed for an area.
    RangeOverflow {
        /// Affected area.
        area: QueueArea,
    },
    /// Two areas overlap unsafely.
    Overlap {
        /// First area.
        a: QueueArea,
        /// Second area.
        b: QueueArea,
    },
    /// Guest memory validation failed for an area.
    Memory {
        /// Affected area.
        area: QueueArea,
        /// Underlying memory error.
        source: MemoryError,
    },
    /// Activation attempted without a complete configuration.
    IncompleteConfig,
    /// Reconfiguration attempted while the queue is active.
    ReconfigureWhileActive,
    /// Activation attempted while already active.
    AlreadyActive,
    /// Per-queue reset without negotiated `VIRTIO_F_RING_RESET`.
    RingResetNotNegotiated,
    /// Queue index out of bounds in a multi-queue registry.
    QueueIndexOutOfBounds {
        /// Requested index.
        index: u16,
        /// Registry capacity.
        capacity: u16,
    },
    /// Queue is not active / not ready for an operation that requires readiness.
    NotReady,
    /// Queue owner not bound before stage/activate (VIO-4R3).
    OwnerNotBound,
    /// Attempted to rebind a different device owner (VIO-4R3).
    OwnerMismatch,
}

impl fmt::Display for QueueConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Size(e) => write!(f, "queue size: {e}"),
            Self::Misaligned { area, align, .. } => {
                write!(f, "{area} base misaligned (need {align})")
            }
            Self::RangeOverflow { area } => write!(f, "{area} range overflow"),
            Self::Overlap { a, b } => write!(f, "queue areas overlap: {a} and {b}"),
            Self::Memory { area, source } => write!(f, "{area} memory: {source}"),
            Self::IncompleteConfig => write!(f, "incomplete queue configuration"),
            Self::ReconfigureWhileActive => write!(f, "cannot reconfigure active queue"),
            Self::AlreadyActive => write!(f, "queue already active"),
            Self::RingResetNotNegotiated => {
                write!(f, "per-queue reset requires VIRTIO_F_RING_RESET")
            }
            Self::QueueIndexOutOfBounds { index, capacity } => {
                write!(f, "queue index {index} out of bounds (cap {capacity})")
            }
            Self::NotReady => write!(f, "queue not ready"),
            Self::OwnerNotBound => write!(f, "queue owner not bound"),
            Self::OwnerMismatch => write!(f, "queue owner mismatch"),
        }
    }
}

impl fmt::Debug for QueueConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Size(e) => f.debug_tuple("Size").field(e).finish(),
            Self::Misaligned { area, align, .. } => f
                .debug_struct("Misaligned")
                .field("area", area)
                .field("align", align)
                .finish_non_exhaustive(),
            Self::RangeOverflow { area } => {
                f.debug_struct("RangeOverflow").field("area", area).finish()
            }
            Self::Overlap { a, b } => f
                .debug_struct("Overlap")
                .field("a", a)
                .field("b", b)
                .finish(),
            Self::Memory { area, source } => f
                .debug_struct("Memory")
                .field("area", area)
                .field("source", source)
                .finish(),
            Self::IncompleteConfig => f.write_str("IncompleteConfig"),
            Self::ReconfigureWhileActive => f.write_str("ReconfigureWhileActive"),
            Self::AlreadyActive => f.write_str("AlreadyActive"),
            Self::RingResetNotNegotiated => f.write_str("RingResetNotNegotiated"),
            Self::QueueIndexOutOfBounds { index, capacity } => f
                .debug_struct("QueueIndexOutOfBounds")
                .field("index", index)
                .field("capacity", capacity)
                .finish(),
            Self::NotReady => f.write_str("NotReady"),
            Self::OwnerNotBound => f.write_str("OwnerNotBound"),
            Self::OwnerMismatch => f.write_str("OwnerMismatch"),
        }
    }
}

impl From<QueueSizeError> for QueueConfigError {
    fn from(value: QueueSizeError) -> Self {
        Self::Size(value)
    }
}

impl From<QueueConfigError> for VirtioError {
    fn from(value: QueueConfigError) -> Self {
        // Map to coarse core taxonomy; prefer `QueueConfigError` at call sites for detail.
        let q = match value {
            QueueConfigError::Size(QueueSizeError::Zero) => QueueError::InvalidSize { size: 0 },
            QueueConfigError::Size(QueueSizeError::NotPowerOfTwo { size })
            | QueueConfigError::Size(QueueSizeError::AboveGlobalMax { size }) => {
                QueueError::InvalidSize { size }
            }
            QueueConfigError::Size(QueueSizeError::AboveDeviceMax { selected, .. }) => {
                QueueError::InvalidSize { size: selected }
            }
            QueueConfigError::Size(QueueSizeError::InvalidDeviceMax { device_max }) => {
                QueueError::InvalidSize { size: device_max }
            }
            QueueConfigError::RingResetNotNegotiated => QueueError::FeatureNotNegotiated,
            QueueConfigError::NotReady | QueueConfigError::IncompleteConfig => QueueError::NotReady,
            QueueConfigError::Misaligned { .. }
            | QueueConfigError::RangeOverflow { .. }
            | QueueConfigError::Overlap { .. }
            | QueueConfigError::Memory { .. }
            | QueueConfigError::ReconfigureWhileActive
            | QueueConfigError::AlreadyActive
            | QueueConfigError::QueueIndexOutOfBounds { .. }
            | QueueConfigError::OwnerNotBound
            | QueueConfigError::OwnerMismatch => QueueError::Layout,
        };
        VirtioError::Queue(q)
    }
}

/// Result alias for queue configuration operations.
pub type Result<T> = core::result::Result<T, QueueConfigError>;
