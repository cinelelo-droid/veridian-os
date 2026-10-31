//! Typed error taxonomy for VirtIO core operations.
//!
//! Guest-derived failures must surface here rather than panic. Error variants
//! intentionally avoid host absolute paths and raw secrets.
//!
//! # Determinism
//!
//! Every failure has exactly one classifying variant: validation checks run
//! in a fixed order and the first failing check alone determines the error.
//! Equal inputs therefore always produce equal errors, which is what the
//! fuzz oracles and negative-baseline evidence rely on. `Display` renders
//! the variant and its cause only - never guest addresses, buffer contents,
//! or host paths.

use core::fmt;

/// Top-level VirtIO core error.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VirtioError {
    /// Address / range arithmetic or alignment failure.
    Address(AddressError),
    /// Feature negotiation failure.
    Feature(FeatureError),
    /// Device status transition failure.
    Status(StatusError),
    /// Memory access / validation failure (adapter-facing class).
    Memory(MemoryError),
    /// Queue configuration or processing failure (used by virtio-queue).
    Queue(QueueError),
}

impl fmt::Display for VirtioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Address(e) => write!(f, "address error: {e}"),
            Self::Feature(e) => write!(f, "feature error: {e}"),
            Self::Status(e) => write!(f, "status error: {e}"),
            Self::Memory(e) => write!(f, "memory error: {e}"),
            Self::Queue(e) => write!(f, "queue error: {e}"),
        }
    }
}

/// Address-space arithmetic errors.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AddressError {
    /// `address + length` overflowed `u64`.
    Overflow,
    /// Alignment parameter was zero or not a power of two.
    InvalidAlignment,
    /// Address was not aligned to the required boundary.
    Misaligned {
        /// Offending address bits.
        address: u64,
        /// Required alignment.
        align: u64,
    },
}

impl fmt::Display for AddressError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Overflow => write!(f, "address overflow"),
            Self::InvalidAlignment => write!(f, "invalid alignment parameter"),
            Self::Misaligned { address, align } => {
                write!(f, "address 0x{address:x} not aligned to {align}")
            }
        }
    }
}

/// Feature negotiation errors (invariants FN-*).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FeatureError {
    /// Driver acknowledged a bit not offered (FN-01).
    NotOffered {
        /// First offending feature bit index (0..127), if known.
        bit: Option<u16>,
    },
    /// Required dependency feature missing (FN-02).
    DependencyMissing {
        /// Feature that was requested.
        feature: u16,
        /// Required dependency that was not acknowledged.
        requires: u16,
    },
    /// Incompatible combination of features (FN-02).
    Incompatible {
        /// First feature in the conflicting pair.
        a: u16,
        /// Second feature in the conflicting pair.
        b: u16,
    },
    /// Renegotiation attempted outside reset/init (FN-03).
    RenegotiationForbidden,
    /// FEATURES_OK rejected by device policy (FN-05/FN-06).
    FeaturesOkRejected,
    /// Operation requires a feature that was not negotiated (FN-07).
    NotNegotiated {
        /// Required feature bit index.
        bit: u16,
    },
    /// Reserved/unknown bits policy violation (FN-08).
    ReservedBits {
        /// Mask of reserved bits that were incorrectly accepted/offered.
        bits_lo: u64,
        /// High 64 bits of the 128-bit feature space.
        bits_hi: u64,
    },
    /// Negotiation identity allocator exhausted (VIO-1R1).
    NegotiationIdentityExhausted,
}

impl fmt::Display for FeatureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotOffered { bit } => match bit {
                Some(b) => write!(f, "feature bit {b} not offered"),
                None => write!(f, "acknowledged features not subset of offered"),
            },
            Self::DependencyMissing { feature, requires } => {
                write!(f, "feature {feature} requires {requires}")
            }
            Self::Incompatible { a, b } => write!(f, "features {a} and {b} are incompatible"),
            Self::RenegotiationForbidden => write!(f, "feature renegotiation forbidden"),
            Self::FeaturesOkRejected => write!(f, "FEATURES_OK rejected"),
            Self::NotNegotiated { bit } => write!(f, "feature {bit} not negotiated"),
            Self::ReservedBits { .. } => write!(f, "reserved feature bits misuse"),
            Self::NegotiationIdentityExhausted => {
                write!(f, "feature negotiation identity space exhausted")
            }
        }
    }
}

/// Named initialization step for status sequencing errors (VIO-1R0).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum StatusStep {
    /// ACKNOWLEDGE must already be present before later steps.
    Acknowledge,
    /// DRIVER must already be present before FEATURES_OK.
    Driver,
    /// FEATURES_OK must already be accepted before DRIVER_OK.
    FeaturesOk,
    /// DRIVER_OK live step.
    DriverOk,
}

impl fmt::Display for StatusStep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Acknowledge => write!(f, "ACKNOWLEDGE"),
            Self::Driver => write!(f, "DRIVER"),
            Self::FeaturesOk => write!(f, "FEATURES_OK"),
            Self::DriverOk => write!(f, "DRIVER_OK"),
        }
    }
}

/// Device status transition errors (invariants DS-*).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StatusError {
    /// Attempted illegal status bit transition (DS-01).
    InvalidTransition {
        /// Status before the write.
        from: u8,
        /// Requested status after the write.
        to: u8,
    },
    /// A required prior step was not completed before adding a later bit (VIO-1R0).
    StepSkipped {
        /// Step that must already be present in the prior status.
        required: StatusStep,
        /// Step the driver attempted to enter in this write.
        attempted: StatusStep,
    },
    /// Operation blocked because FAILED is set (DS-02).
    DeviceFailed,
    /// DRIVER_OK requested without preconditions (DS-06).
    DriverOkPreconditions,
    /// FEATURES_OK requested without preconditions.
    FeaturesOkPreconditions,
    /// Device needs reset before further progress.
    NeedsReset,
    /// Status bit clear attempted (drivers must not clear bits except via reset).
    BitClearForbidden {
        /// Bits that would have been cleared.
        cleared: u8,
    },
    /// FEATURES_OK was set without a finalized negotiation proof (VIO-4R0).
    FeaturesProofRequired,
    /// Provided feature bits do not match those stored at FEATURES_OK (VIO-4R0).
    FeatureSetMismatch,
    /// Device is not operational (DRIVER_OK / failed / needs reset) (VIO-4R0).
    NotOperational,
    /// Operational proof does not match the queue's device binding (VIO-4R2).
    DeviceBindingMismatch,
    /// Feature proof belongs to a different device identity (VIO-1R1).
    FeatureNegotiationDeviceMismatch,
    /// Feature proof belongs to a different lifecycle epoch (VIO-1R1).
    FeatureNegotiationEpochMismatch,
    /// Feature proof negotiation identity does not match the accepted one (VIO-1R1).
    FeatureNegotiationIdentityMismatch,
    /// Write combined `FAILED` with new progression bits in one update (VIO-1R1).
    FailedCombinedWithProgression {
        /// Progression bits that would have been newly set with FAILED.
        progression: u8,
    },
    /// Driver attempted to set a device-owned status bit (VIO-4R5).
    ///
    /// `DEVICE_NEEDS_RESET` is published only via [`crate::virtio::core::status::DeviceStatusMachine::set_needs_reset`].
    DeviceOwnedBitSetByDriver {
        /// Device-owned bits the driver attempted to newly set.
        bits: u8,
    },
}

impl fmt::Display for StatusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTransition { from, to } => {
                write!(f, "invalid status transition 0x{from:02x} -> 0x{to:02x}")
            }
            Self::StepSkipped {
                required,
                attempted,
            } => write!(
                f,
                "status step {attempted} skipped; requires prior {required}"
            ),
            Self::DeviceFailed => write!(f, "device is in FAILED state"),
            Self::DriverOkPreconditions => write!(f, "DRIVER_OK preconditions not met"),
            Self::FeaturesOkPreconditions => write!(f, "FEATURES_OK preconditions not met"),
            Self::NeedsReset => write!(f, "device needs reset"),
            Self::BitClearForbidden { cleared } => {
                write!(f, "status bit clear forbidden (mask 0x{cleared:02x})")
            }
            Self::FeaturesProofRequired => {
                write!(f, "FEATURES_OK requires finalized negotiation proof")
            }
            Self::FeatureSetMismatch => {
                write!(f, "negotiated features do not match accepted set")
            }
            Self::NotOperational => write!(f, "device is not operational"),
            Self::DeviceBindingMismatch => {
                write!(f, "operational proof does not match queue device binding")
            }
            Self::FeatureNegotiationDeviceMismatch => {
                write!(f, "feature negotiation proof device mismatch")
            }
            Self::FeatureNegotiationEpochMismatch => {
                write!(f, "feature negotiation proof epoch mismatch")
            }
            Self::FeatureNegotiationIdentityMismatch => {
                write!(f, "feature negotiation proof identity mismatch")
            }
            Self::FailedCombinedWithProgression { progression } => write!(
                f,
                "FAILED cannot combine with new progression bits (0x{progression:02x})"
            ),
            Self::DeviceOwnedBitSetByDriver { bits } => write!(
                f,
                "driver cannot set device-owned status bits (0x{bits:02x})"
            ),
        }
    }
}

/// Guest memory access errors.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MemoryError {
    /// Range is outside mapped guest memory.
    OutOfRange,
    /// Permissions do not allow the requested access.
    PermissionDenied,
    /// Backend failed for an unspecified recoverable reason.
    Backend,
    /// Access would be partial / torn relative to the contract.
    PartialAccess,
    /// Guest memory handle belongs to a different address-space domain (VIO-4R4).
    DomainMismatch {
        /// Domain bound at activation / acquire.
        expected: u64,
        /// Domain of the provided handle.
        actual: u64,
    },
}

impl fmt::Display for MemoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfRange => write!(f, "guest memory out of range"),
            Self::PermissionDenied => write!(f, "guest memory permission denied"),
            Self::Backend => write!(f, "guest memory backend error"),
            Self::PartialAccess => write!(f, "partial guest memory access"),
            Self::DomainMismatch { expected, actual } => write!(
                f,
                "guest memory domain mismatch (expected {expected}, actual {actual})"
            ),
        }
    }
}

/// Queue-related errors (filled by virtio-queue; defined here for shared taxonomy).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QueueError {
    /// Queue size invalid (not power of two, zero, or too large).
    InvalidSize {
        /// Requested size.
        size: u16,
    },
    /// Queue is not enabled / not configured.
    NotReady,
    /// Descriptor index out of bounds.
    DescriptorIndex,
    /// Descriptor chain cycle detected.
    Cycle,
    /// Descriptor chain exceeded work limit.
    WorkLimit,
    /// Indirect descriptor misuse.
    Indirect,
    /// Layout / overlap / alignment failure.
    Layout,
    /// Feature-gated queue path used without negotiation.
    FeatureNotNegotiated,
    /// Generic malformed guest structure.
    Malformed,
}

impl fmt::Display for QueueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSize { size } => write!(f, "invalid queue size {size}"),
            Self::NotReady => write!(f, "queue not ready"),
            Self::DescriptorIndex => write!(f, "descriptor index out of bounds"),
            Self::Cycle => write!(f, "descriptor chain cycle"),
            Self::WorkLimit => write!(f, "descriptor chain work limit exceeded"),
            Self::Indirect => write!(f, "invalid indirect descriptor"),
            Self::Layout => write!(f, "invalid queue layout"),
            Self::FeatureNotNegotiated => write!(f, "queue feature not negotiated"),
            Self::Malformed => write!(f, "malformed queue structure"),
        }
    }
}

impl From<AddressError> for VirtioError {
    fn from(value: AddressError) -> Self {
        Self::Address(value)
    }
}

impl From<FeatureError> for VirtioError {
    fn from(value: FeatureError) -> Self {
        Self::Feature(value)
    }
}

impl From<StatusError> for VirtioError {
    fn from(value: StatusError) -> Self {
        Self::Status(value)
    }
}

impl From<MemoryError> for VirtioError {
    fn from(value: MemoryError) -> Self {
        Self::Memory(value)
    }
}

impl From<QueueError> for VirtioError {
    fn from(value: QueueError) -> Self {
        Self::Queue(value)
    }
}

/// Result alias for core operations.
pub type Result<T> = core::result::Result<T, VirtioError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_does_not_panic() {
        let errors = [
            VirtioError::Address(AddressError::Overflow),
            VirtioError::Feature(FeatureError::NotOffered { bit: Some(1) }),
            VirtioError::Status(StatusError::DeviceFailed),
            VirtioError::Memory(MemoryError::OutOfRange),
            VirtioError::Queue(QueueError::Cycle),
        ];
        for e in errors {
            let _ = alloc_display(&e);
        }
    }

    fn alloc_display(e: &VirtioError) -> usize {
        // no_std: just ensure format_args works via write! to a sink length count
        use core::fmt::Write;
        struct Counter(usize);
        impl Write for Counter {
            fn write_str(&mut self, s: &str) -> fmt::Result {
                self.0 += s.len();
                Ok(())
            }
        }
        let mut c = Counter(0);
        write!(&mut c, "{e}").unwrap();
        assert!(c.0 > 0);
        c.0
    }
}
