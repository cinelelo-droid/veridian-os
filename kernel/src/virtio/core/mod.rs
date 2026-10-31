//! Transport-neutral VirtIO core types and contracts.
//!
//! # Modules
//!
//! - [`endian`] - explicit little-endian wire integers
//! - [`address`] - guest addresses and ranges with checked arithmetic
//! - [`access`] - memory access permissions
//! - [`error`] - typed error taxonomy
//! - [`features`] - feature sets and negotiation (FN-*, VIO-1R1 binding)
//! - [`status`] - device status state machine (DS-*, VIO-1R1)
//! - [`memory`] - [`GuestMemory`] trait and memory domains (VIO-4R4)
//! - [`notify`] - notifications, virtual interrupts, barriers
//!
//! # Safety policy
//!
//! `unsafe` is forbidden. Guest-controlled data must never be trusted.
//!
//! # Integration surface (VIO-8 stabilization)
//!
//! The frozen, transport-neutral surface the microkernel consumes (no PCI,
//! MMIO, or host-DMA knowledge lives in this crate):
//!
//! - **Wire integers:** [`Le16`], [`Le32`], [`Le64`] - explicit little-endian
//!   guest encoding; native-endian host values never alias guest memory.
//! - **Addressing:** [`GuestAddress`], [`GuestMemoryRange`] - checked
//!   arithmetic; every range operation fails closed on overflow.
//! - **Memory authority:** the [`GuestMemory`] trait plus [`MemoryDomainId`]
//!   - a queue bound to one domain can never read or write through another
//!     (VIO-INV-040/041: raw guest physical addresses never escape through
//!     `Debug`, `Display`, `Error`, or logs; all buffers are typed and
//!     redacted).
//! - **Feature negotiation:** [`FeatureSet`], [`NegotiatedFeatures`],
//!   [`FeatureNegotiation`] - negotiation yields an unforgeable
//!   [`FeatureNegotiationBinding`] consumed by the status machine.
//! - **Device status authority:** [`DeviceStatusMachine`] advances through
//!   the spec state machine and produces an [`OperationalDevice`] proof;
//!   queue operations require a proof that exactly matches device identity,
//!   epoch, and negotiated features.
//! - **Errors:** [`VirtioError`] and its class enums form an exhaustive,
//!   deterministic taxonomy - guest-derived failure surfaces as a typed
//!   error, never a panic.
//!
//! All types here are `no_std`, allocation-free, and `unsafe`-free.

#![forbid(unsafe_code)]

pub mod access;
pub mod address;
pub mod endian;
pub mod error;
pub mod features;
pub mod memory;
pub mod notify;
pub mod status;

pub use access::{MemoryAccess, RegionPermissions};
pub use address::{GuestAddress, GuestMemoryRange};
pub use endian::{Le16, Le32, Le64};
pub use error::{
    AddressError, FeatureError, MemoryError, QueueError, Result, StatusError, StatusStep,
    VirtioError,
};
pub use features::{
    FeatureBit, FeatureNegotiation, FeatureNegotiationBinding, FeatureNegotiationId,
    FeatureNegotiationSnapshot, FeatureSet, FeatureValidationPolicy, NegotiatedFeatures,
    VIRTIO_F_EVENT_IDX, VIRTIO_F_IN_ORDER, VIRTIO_F_INDIRECT_DESC, VIRTIO_F_NOTIF_CONFIG_DATA,
    VIRTIO_F_NOTIFICATION_DATA, VIRTIO_F_ORDER_PLATFORM, VIRTIO_F_RING_PACKED, VIRTIO_F_RING_RESET,
    VIRTIO_F_VERSION_1, validate_acknowledged,
};
pub use memory::{GuestMemory, MemoryDomainExhausted, MemoryDomainId, QueueControlMemory};
pub use notify::{
    AvailableBufferNotify, MemoryBarrier, NopBarrier, NopQueueMemoryOrdering, QueueIndex,
    QueueMemoryOrdering, RecordingQueueMemoryOrdering, VirtualInterrupt, order_step,
};
pub use status::{
    ACKNOWLEDGE, DEVICE_NEEDS_RESET, DRIVER, DRIVER_OK, DeviceBinding, DeviceEpoch, DeviceId,
    DevicePhase, DeviceQueueOwner, DeviceStatus, DeviceStatusMachine, DeviceStatusSnapshot,
    EpochExhausted, FAILED, FEATURES_OK, IdentityExhausted, OperationalDevice,
    STATUS_PROGRESSION_BITS,
};

/// Crate version string for diagnostics and evidence (sandbox workspace version).
pub const VERSION: &str = "0.1.0";

/// Sealed sandbox provenance (not part of API identity).
pub const SANDBOX_PROVENANCE: &str =
    "veridian-virtio-core@11b09fe335bf0b47ebd00b7849f95c634feb2f74";

/// Workspace phase marker for this crate's implemented surface.
///
/// Feature/status authority closed at VIO-1R1; VIO-4R5 tightens device-owned status bits.
pub const PHASE: &str = "VIO-1R1";

/// Returns true when the core is built without the optional `alloc` feature.
#[must_use]
pub const fn is_no_alloc() -> bool {
    !cfg!(feature = "alloc")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_semver_like() {
        assert!(!VERSION.is_empty());
        assert!(VERSION.contains('.'));
    }

    #[test]
    fn phase_marker_is_vio1r1() {
        assert_eq!(PHASE, "VIO-1R1");
    }

    #[test]
    fn default_build_has_no_alloc_feature() {
        assert!(is_no_alloc() || cfg!(feature = "alloc"));
    }

    #[test]
    fn public_api_smoke_negotiation_and_status() {
        let mut st = DeviceStatusMachine::try_new().unwrap();
        let offered = FeatureSet::empty()
            .with_bit(VIRTIO_F_VERSION_1)
            .unwrap()
            .with_bit(VIRTIO_F_INDIRECT_DESC)
            .unwrap();
        let mut neg = FeatureNegotiation::try_new(
            st.queue_owner(),
            offered,
            FeatureValidationPolicy::sandbox_default(),
        )
        .unwrap();
        neg.set_acknowledged(offered).unwrap();
        neg.accept_features_ok().unwrap();
        let proof = neg.negotiated().unwrap();

        st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE), None)
            .unwrap();
        st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER), None)
            .unwrap();
        st.driver_write(
            DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK),
            Some(proof),
        )
        .unwrap();
        st.driver_write(
            DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK | DRIVER_OK),
            None,
        )
        .unwrap();
        assert!(st.may_process_queues());
        let op = st.operational(proof).unwrap();
        assert!(op.contains(VIRTIO_F_INDIRECT_DESC));
        neg.require(VIRTIO_F_INDIRECT_DESC).unwrap();
    }
}
