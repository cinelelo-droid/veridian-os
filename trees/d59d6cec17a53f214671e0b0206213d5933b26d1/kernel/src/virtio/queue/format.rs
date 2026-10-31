//! Unified virtqueue ring format selection and runtime gate (VIO-7A-R2).
//!
//! The format is selected **exclusively** from the negotiated features -
//! never by free caller choice after negotiation. A device uses a single
//! format for all its queues within one negotiation epoch (no mixed
//! split/packed). The runtime gate [`require_queue_format`] must be called
//! before any split or packed queue I/O that accepts an
//! [`OperationalDevice`] proof.

use core::fmt;

use crate::virtio::core::{
    FeatureSet, NegotiatedFeatures, OperationalDevice, VIRTIO_F_RING_PACKED,
};

/// Virtqueue ring format (VirtIO 1.2).
///
/// The format is selected **exclusively** from the negotiated features - never by
/// free caller choice after negotiation. A device uses a single format for all its
/// queues within one negotiation epoch (no mixed split/packed).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum QueueFormat {
    /// Split virtqueue (default when `VIRTIO_F_RING_PACKED` is not negotiated).
    Split,
    /// Packed virtqueue (`VIRTIO_F_RING_PACKED` negotiated).
    Packed,
}

impl QueueFormat {
    /// Select the format from a feature set (pure helper for layout/config code).
    ///
    /// This is **not** an authority: queue-processing gates must use
    /// [`Self::from_negotiated`] on the accepted negotiation proof instead of a
    /// free-standing [`FeatureSet`].
    #[inline]
    #[must_use]
    pub fn from_features(features: FeatureSet) -> Self {
        if features.get(VIRTIO_F_RING_PACKED) {
            Self::Packed
        } else {
            Self::Split
        }
    }

    /// Select the format from the **accepted negotiation proof** (authority).
    ///
    /// A queue epoch has exactly one format: mixed split/packed operation within a
    /// single negotiation is impossible to express through this proof.
    #[inline]
    #[must_use]
    pub fn from_negotiated(negotiated: &NegotiatedFeatures<'_>) -> Self {
        if negotiated.contains(VIRTIO_F_RING_PACKED) {
            Self::Packed
        } else {
            Self::Split
        }
    }

    /// Whether this is the packed format.
    #[inline]
    #[must_use]
    pub const fn is_packed(self) -> bool {
        matches!(self, Self::Packed)
    }

    /// Whether this is the split format.
    #[inline]
    #[must_use]
    pub const fn is_split(self) -> bool {
        matches!(self, Self::Split)
    }
}

/// Queue-format mismatch error (VIO-7A-R2).
///
/// Returned when a runtime entry point receives an [`OperationalDevice`] whose
/// negotiated format does not match the expected format for that queue type.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QueueFormatError {
    /// A split queue entry point received a packed operational proof.
    ExpectedSplit,
    /// A packed queue entry point received a split operational proof.
    ExpectedPacked,
}

impl fmt::Display for QueueFormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ExpectedSplit => write!(f, "expected split queue format, got packed"),
            Self::ExpectedPacked => write!(f, "expected packed queue format, got split"),
        }
    }
}

/// Reject an operational proof whose negotiated format does not match `expected`.
///
/// # Panics
///
/// Never panics.
#[inline]
pub fn require_queue_format(
    operational: &OperationalDevice<'_, '_>,
    expected: QueueFormat,
) -> Result<(), QueueFormatError> {
    let actual = QueueFormat::from_negotiated(&operational.features());
    if actual == expected {
        Ok(())
    } else {
        match expected {
            QueueFormat::Split => Err(QueueFormatError::ExpectedSplit),
            QueueFormat::Packed => Err(QueueFormatError::ExpectedPacked),
        }
    }
}

/// Convenience: reject unless the operational proof selects the split format.
#[inline]
pub fn require_split_format(
    operational: &OperationalDevice<'_, '_>,
) -> Result<(), QueueFormatError> {
    require_queue_format(operational, QueueFormat::Split)
}

/// Convenience: reject unless the operational proof selects the packed format.
#[inline]
pub fn require_packed_format(
    operational: &OperationalDevice<'_, '_>,
) -> Result<(), QueueFormatError> {
    require_queue_format(operational, QueueFormat::Packed)
}
