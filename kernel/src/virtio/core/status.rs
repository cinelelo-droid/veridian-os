//! Device status field and transition rules (VirtIO 1.2  section 2.1,  section 3.1).

use core::sync::atomic::{AtomicU64, Ordering};

use crate::virtio::core::error::{StatusError, StatusStep};
use crate::virtio::core::features::{FeatureNegotiationBinding, FeatureSet, NegotiatedFeatures};

/// Monotonic device identity allocator (host process local).
static NEXT_DEVICE_ID: AtomicU64 = AtomicU64::new(1);

/// Device status bit: ACKNOWLEDGE.
pub const ACKNOWLEDGE: u8 = 1;
/// Device status bit: DRIVER.
pub const DRIVER: u8 = 2;
/// Device status bit: DRIVER_OK.
pub const DRIVER_OK: u8 = 4;
/// Device status bit: FEATURES_OK.
pub const FEATURES_OK: u8 = 8;
/// Device status bit: DEVICE_NEEDS_RESET.
pub const DEVICE_NEEDS_RESET: u8 = 64;
/// Device status bit: FAILED.
pub const FAILED: u8 = 128;

/// Known status bits defined by the specification.
pub(crate) const KNOWN_STATUS_BITS: u8 =
    ACKNOWLEDGE | DRIVER | DRIVER_OK | FEATURES_OK | DEVICE_NEEDS_RESET | FAILED;

/// Device status byte wrapper.
#[derive(Clone, Copy, Default, Eq, PartialEq, Hash)]
pub struct DeviceStatus(u8);

impl DeviceStatus {
    /// Status value 0 (post-reset / pre-init).
    #[inline]
    #[must_use]
    pub const fn zero() -> Self {
        Self(0)
    }

    /// Construct from a raw status byte (unknown bits preserved but flagged by validators).
    #[inline]
    #[must_use]
    pub const fn from_raw(raw: u8) -> Self {
        Self(raw)
    }

    /// Raw status bits.
    #[inline]
    #[must_use]
    pub const fn raw(self) -> u8 {
        self.0
    }

    /// Test a single status bit mask.
    #[inline]
    #[must_use]
    pub const fn contains(self, bit: u8) -> bool {
        self.0 & bit != 0
    }

    /// Whether FAILED is set (DS-02).
    #[inline]
    #[must_use]
    pub const fn is_failed(self) -> bool {
        self.contains(FAILED)
    }

    /// Whether DEVICE_NEEDS_RESET is set.
    #[inline]
    #[must_use]
    pub const fn needs_reset(self) -> bool {
        self.contains(DEVICE_NEEDS_RESET)
    }

    /// Whether DRIVER_OK is set (device may process queues).
    #[inline]
    #[must_use]
    pub const fn is_driver_ok(self) -> bool {
        self.contains(DRIVER_OK)
    }

    /// Whether FEATURES_OK is set.
    #[inline]
    #[must_use]
    pub const fn is_features_ok(self) -> bool {
        self.contains(FEATURES_OK)
    }

    /// Reset to 0 (DS-03).
    #[inline]
    #[must_use]
    pub const fn reset() -> Self {
        Self::zero()
    }

    /// Bits present in `self` that are not in `KNOWN_STATUS_BITS`.
    #[inline]
    #[must_use]
    pub const fn unknown_bits(self) -> u8 {
        self.0 & !KNOWN_STATUS_BITS
    }
}

impl core::fmt::Debug for DeviceStatus {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "DeviceStatus(0x{:02x})", self.0)
    }
}

/// Lifecycle phase derived from status bits (internal model; public status remains the byte).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum DevicePhase {
    /// Status 0 after reset.
    Reset,
    /// ACKNOWLEDGE set.
    Acknowledged,
    /// DRIVER set (and typically ACKNOWLEDGE).
    Driver,
    /// FEATURES_OK set; feature negotiation complete.
    FeaturesOk,
    /// DRIVER_OK set; device live.
    Live,
    /// FAILED set.
    Failed,
    /// DEVICE_NEEDS_RESET set (may coexist with other bits).
    NeedsReset,
}

impl DevicePhase {
    /// Derive a coarse phase from status bits.
    ///
    /// Priority: FAILED > NEEDS_RESET > DRIVER_OK > FEATURES_OK > DRIVER > ACKNOWLEDGE > Reset.
    #[must_use]
    pub const fn from_status(status: DeviceStatus) -> Self {
        if status.is_failed() {
            return Self::Failed;
        }
        if status.needs_reset() {
            return Self::NeedsReset;
        }
        if status.is_driver_ok() {
            return Self::Live;
        }
        if status.is_features_ok() {
            return Self::FeaturesOk;
        }
        if status.contains(DRIVER) {
            return Self::Driver;
        }
        if status.contains(ACKNOWLEDGE) {
            return Self::Acknowledged;
        }
        Self::Reset
    }
}

/// Device-side view of status transitions driven by driver writes.
///
/// VirtIO drivers set bits but do not clear them except via device reset.
/// This machine validates driver-originated status updates (DS-01, DS-02, DS-06).
///
/// # VIO-4R0
///
/// When `FEATURES_OK` is accepted, the exact negotiated [`FeatureSet`] is stored.
/// Operational queue processing requires an [`OperationalDevice`] proof that
/// re-presents those exact bits under a live `DRIVER_OK` status.
/// Opaque device identity (VIO-4R3). No public arbitrary constructor.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct DeviceId(u64);

impl DeviceId {
    /// Raw value for diagnostics only (not a capability).
    #[inline]
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Opaque lifecycle epoch (VIO-4R3). No public arbitrary constructor.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct DeviceEpoch(u64);

impl DeviceEpoch {
    /// Raw value for diagnostics only (not a capability).
    #[inline]
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Queue owner token issued by a device before activation (VIO-4R3).
///
/// Contains device id + current epoch only (no features). Not forgeable:
/// constructed only via [`DeviceStatusMachine::queue_owner`].
///
/// ```compile_fail
/// use virtio_core::DeviceQueueOwner;
/// let _ = DeviceQueueOwner { device_id: virtio_core::DeviceId(0), epoch: virtio_core::DeviceEpoch(0) };
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct DeviceQueueOwner {
    device_id: DeviceId,
    epoch: DeviceEpoch,
}

impl DeviceQueueOwner {
    /// Device identity.
    #[inline]
    #[must_use]
    pub const fn device_id(self) -> DeviceId {
        self.device_id
    }
    /// Lifecycle epoch at issuance.
    #[inline]
    #[must_use]
    pub const fn epoch(self) -> DeviceEpoch {
        self.epoch
    }
}

/// Opaque device + lifecycle + features binding for operational proofs (VIO-4R2/R3).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct DeviceBinding {
    device_id: DeviceId,
    epoch: DeviceEpoch,
    features: FeatureSet,
}

impl DeviceBinding {
    /// Device identity.
    #[inline]
    #[must_use]
    pub const fn device_id(self) -> DeviceId {
        self.device_id
    }

    /// Lifecycle epoch.
    #[inline]
    #[must_use]
    pub const fn epoch(self) -> DeviceEpoch {
        self.epoch
    }

    /// Accepted feature bits at FEATURES_OK for this epoch.
    #[inline]
    #[must_use]
    pub const fn features(self) -> FeatureSet {
        self.features
    }

    /// Whether this operational binding matches a pre-activation queue owner.
    #[inline]
    #[must_use]
    pub const fn matches_owner(self, owner: DeviceQueueOwner) -> bool {
        self.device_id.0 == owner.device_id.0 && self.epoch.0 == owner.epoch.0
    }
}

/// Non-authoritative diagnostic snapshot of status machine state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DeviceStatusSnapshot {
    /// Status byte.
    pub status: DeviceStatus,
    /// Coarse phase.
    pub phase: DevicePhase,
    /// Accepted features if any.
    pub accepted_features: Option<FeatureSet>,
    /// Accepted negotiation binding if FEATURES_OK was entered (VIO-1R1).
    pub accepted_negotiation: Option<FeatureNegotiationBinding>,
    /// Device id.
    pub device_id: DeviceId,
    /// Epoch.
    pub epoch: DeviceEpoch,
}

/// Progression bits that must not be combined with newly set `FAILED` (VIO-1R1).
pub const STATUS_PROGRESSION_BITS: u8 = ACKNOWLEDGE | DRIVER | FEATURES_OK | DRIVER_OK;

/// Device identity allocator exhausted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct IdentityExhausted;

/// Lifecycle epoch space exhausted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EpochExhausted;

/// Device-side view of status transitions driven by driver writes (DS-*).
///
/// Each instance has a unique [`DeviceId`] and a lifecycle [`DeviceEpoch`]
/// bumped on successful reset. **Not** `Clone`/`Copy`: cloning would duplicate
/// mutable authority under the same logical identity (VIO-4R3).
///
/// ```compile_fail
/// use virtio_core::DeviceStatusMachine;
/// fn assert_clone<T: Clone>(_: &T) {}
/// fn demo(m: &DeviceStatusMachine) {
///     assert_clone(m);
/// }
/// ```
#[derive(Debug, Eq, PartialEq)]
pub struct DeviceStatusMachine {
    /// Unique id for this machine instance (not reused after construction).
    device_id: DeviceId,
    /// Bumped on every successful [`Self::try_reset`].
    epoch: DeviceEpoch,
    status: DeviceStatus,
    /// Exact features accepted when FEATURES_OK was entered (VIO-4R0).
    accepted_features: Option<FeatureSet>,
    /// Negotiation binding accepted with FEATURES_OK (VIO-1R1).
    accepted_negotiation: Option<FeatureNegotiationBinding>,
}

impl DeviceStatusMachine {
    /// Allocate a machine with a unique non-wrapping device id.
    ///
    /// Production paths must use this fallible constructor; there is no panicking
    /// `new` / `Default` (VIO-1R1).
    pub fn try_new() -> core::result::Result<Self, IdentityExhausted> {
        loop {
            let cur = NEXT_DEVICE_ID.load(Ordering::Relaxed);
            if cur == u64::MAX {
                return Err(IdentityExhausted);
            }
            match NEXT_DEVICE_ID.compare_exchange_weak(
                cur,
                cur + 1,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => {
                    return Ok(Self {
                        device_id: DeviceId(cur),
                        epoch: DeviceEpoch(0),
                        status: DeviceStatus::zero(),
                        accepted_features: None,
                        accepted_negotiation: None,
                    });
                }
                Err(_) => continue,
            }
        }
    }

    /// Device identity.
    #[inline]
    #[must_use]
    pub const fn device_id(&self) -> DeviceId {
        self.device_id
    }

    /// Current lifecycle epoch.
    #[inline]
    #[must_use]
    pub const fn epoch(&self) -> DeviceEpoch {
        self.epoch
    }

    /// Issue a queue-owner token for the current device id and epoch.
    ///
    /// Must be used to bind queues **before** runtime operations (VIO-4R3).
    #[inline]
    #[must_use]
    pub const fn queue_owner(&self) -> DeviceQueueOwner {
        DeviceQueueOwner {
            device_id: self.device_id,
            epoch: self.epoch,
        }
    }

    /// Diagnostic snapshot (not a capability).
    #[must_use]
    pub fn snapshot(&self) -> DeviceStatusSnapshot {
        DeviceStatusSnapshot {
            status: self.status,
            phase: self.phase(),
            accepted_features: self.accepted_features,
            accepted_negotiation: self.accepted_negotiation,
            device_id: self.device_id,
            epoch: self.epoch,
        }
    }

    /// Current status byte.
    #[inline]
    #[must_use]
    pub const fn status(&self) -> DeviceStatus {
        self.status
    }

    /// Coarse phase (DS-05 helper).
    #[inline]
    #[must_use]
    pub const fn phase(&self) -> DevicePhase {
        DevicePhase::from_status(self.status)
    }

    /// Whether features were accepted for FEATURES_OK.
    #[inline]
    #[must_use]
    pub const fn features_accepted(&self) -> bool {
        self.accepted_features.is_some()
    }

    /// Exact feature bits stored when FEATURES_OK was accepted.
    #[inline]
    #[must_use]
    pub const fn accepted_features(&self) -> Option<FeatureSet> {
        self.accepted_features
    }

    /// Accepted negotiation binding after FEATURES_OK (VIO-1R1).
    #[inline]
    #[must_use]
    pub const fn accepted_negotiation(&self) -> Option<FeatureNegotiationBinding> {
        self.accepted_negotiation
    }

    /// Full device reset (DS-03). Blocked while an [`OperationalDevice`] borrow lives.
    ///
    /// Bumps the lifecycle epoch so previously issued operational proofs and
    /// queue owners become invalid. Clears accepted features and negotiation
    /// binding. Fails without mutation if epoch space is exhausted.
    ///
    /// Production paths must use this fallible API (no panicking `reset`).
    pub fn try_reset(&mut self) -> core::result::Result<(), EpochExhausted> {
        let next = match self.epoch.0.checked_add(1) {
            Some(n) => DeviceEpoch(n),
            None => return Err(EpochExhausted),
        };
        self.status = DeviceStatus::zero();
        self.accepted_features = None;
        self.accepted_negotiation = None;
        self.epoch = next;
        Ok(())
    }

    /// Device sets DEVICE_NEEDS_RESET (may be ORed into status).
    pub fn set_needs_reset(&mut self) {
        self.status = DeviceStatus::from_raw(self.status.raw() | DEVICE_NEEDS_RESET);
    }

    /// Apply a driver status write.
    ///
    /// Validation is fully transactional (VIO-1R0/R1): no internal field is mutated until
    /// the entire candidate has been accepted. Initialization steps must be completed
    /// one driver write at a time:
    ///
    /// ```text
    /// ACKNOWLEDGE → DRIVER → FEATURES_OK → DRIVER_OK
    /// ```
    ///
    /// When newly entering `FEATURES_OK`, `negotiated` must be `Some(proof)` with
    /// matching device id, epoch, and a finalized negotiation; the machine stores
    /// both feature bits and the negotiation binding. `DRIVER_OK` requires
    /// previously accepted features. Combining newly set `FAILED` with any new
    /// progression bit is rejected atomically (VIO-1R1).
    pub fn driver_write(
        &mut self,
        new_status: DeviceStatus,
        negotiated: Option<NegotiatedFeatures<'_>>,
    ) -> core::result::Result<(), StatusError> {
        let old_status = self.status;
        let old = old_status.raw();
        let new = new_status.raw();
        let mut next_accepted = self.accepted_features;
        let mut next_binding = self.accepted_negotiation;

        let cleared = old & !new;
        if cleared != 0 {
            return Err(StatusError::BitClearForbidden { cleared });
        }

        if new_status.unknown_bits() != 0 {
            return Err(StatusError::InvalidTransition { from: old, to: new });
        }

        if old & FAILED != 0 && (new & !old) != 0 {
            return Err(StatusError::DeviceFailed);
        }

        if old & DEVICE_NEEDS_RESET != 0 && new & DRIVER_OK != 0 && old & DRIVER_OK == 0 {
            return Err(StatusError::NeedsReset);
        }

        let added = new & !old;

        // VIO-4R5: DEVICE_NEEDS_RESET is device-owned; drivers must not fabricate it.
        // Preserving a bit already published by set_needs_reset() is allowed.
        if added & DEVICE_NEEDS_RESET != 0 {
            return Err(StatusError::DeviceOwnedBitSetByDriver {
                bits: DEVICE_NEEDS_RESET,
            });
        }

        // VIO-1R1: FAILED may only be added alone (or with non-progression bits);
        // never combined with newly set progression bits in the same write.
        if added & FAILED != 0 {
            let progression = added & STATUS_PROGRESSION_BITS;
            if progression != 0 {
                return Err(StatusError::FailedCombinedWithProgression { progression });
            }
        }

        if added & DRIVER != 0 {
            if old & ACKNOWLEDGE == 0 {
                return Err(StatusError::StepSkipped {
                    required: StatusStep::Acknowledge,
                    attempted: StatusStep::Driver,
                });
            }
            if new & ACKNOWLEDGE == 0 {
                return Err(StatusError::InvalidTransition { from: old, to: new });
            }
        }

        if added & FEATURES_OK != 0 {
            if old & DRIVER == 0 {
                return Err(StatusError::StepSkipped {
                    required: StatusStep::Driver,
                    attempted: StatusStep::FeaturesOk,
                });
            }
            if new & (ACKNOWLEDGE | DRIVER) != (ACKNOWLEDGE | DRIVER) {
                return Err(StatusError::FeaturesOkPreconditions);
            }
            let proof = negotiated.ok_or(StatusError::FeaturesProofRequired)?;
            if !proof.is_finalized() {
                return Err(StatusError::FeaturesProofRequired);
            }
            let binding = proof.binding();
            if binding.owner().device_id() != self.device_id {
                return Err(StatusError::FeatureNegotiationDeviceMismatch);
            }
            if binding.owner().epoch() != self.epoch {
                return Err(StatusError::FeatureNegotiationEpochMismatch);
            }
            next_accepted = Some(proof.bits());
            next_binding = Some(binding);
        }

        if added & DRIVER_OK != 0 {
            if old & FEATURES_OK == 0 {
                return Err(StatusError::StepSkipped {
                    required: StatusStep::FeaturesOk,
                    attempted: StatusStep::DriverOk,
                });
            }
            if new & (ACKNOWLEDGE | DRIVER | FEATURES_OK) != (ACKNOWLEDGE | DRIVER | FEATURES_OK) {
                return Err(StatusError::DriverOkPreconditions);
            }
            if self.accepted_features.is_none() || self.accepted_negotiation.is_none() {
                return Err(StatusError::DriverOkPreconditions);
            }
            if new & FAILED != 0 {
                return Err(StatusError::DeviceFailed);
            }
        }

        // Commit once.
        self.status = new_status;
        self.accepted_features = next_accepted;
        self.accepted_negotiation = next_binding;
        Ok(())
    }

    /// Whether the device may process queues / publish used buffers.
    #[inline]
    #[must_use]
    pub const fn may_process_queues(&self) -> bool {
        self.status.is_driver_ok()
            && !self.status.is_failed()
            && !self.status.needs_reset()
            && self.accepted_features.is_some()
    }

    /// Build an operational proof for queue runtime (VIO-4R0 / VIO-1R1).
    ///
    /// Requires `DRIVER_OK`, `FEATURES_OK`, no `FAILED` / `DEVICE_NEEDS_RESET`,
    /// prior acceptance, and an **exact** match of device id, epoch, negotiation
    /// id, and accepted feature bits. Equality of `FeatureSet` alone is not enough.
    ///
    /// The returned value is not `Copy`/`Clone` and holds borrows of `self` and
    /// the negotiation, blocking `try_reset` while live.
    pub fn operational<'s, 'f>(
        &'s self,
        features: NegotiatedFeatures<'f>,
    ) -> core::result::Result<OperationalDevice<'s, 'f>, StatusError> {
        if !self.may_process_queues() {
            return Err(StatusError::NotOperational);
        }
        if !self.status.is_features_ok() {
            return Err(StatusError::NotOperational);
        }
        let stored = self.accepted_features.ok_or(StatusError::NotOperational)?;
        let accepted = self
            .accepted_negotiation
            .ok_or(StatusError::NotOperational)?;
        if !features.is_finalized() {
            return Err(StatusError::FeaturesProofRequired);
        }
        let proof_binding = features.binding();
        if proof_binding.owner().device_id() != self.device_id {
            return Err(StatusError::FeatureNegotiationDeviceMismatch);
        }
        if proof_binding.owner().epoch() != self.epoch {
            return Err(StatusError::FeatureNegotiationEpochMismatch);
        }
        if proof_binding.negotiation_id() != accepted.negotiation_id() {
            return Err(StatusError::FeatureNegotiationIdentityMismatch);
        }
        if features.bits() != stored {
            return Err(StatusError::FeatureSetMismatch);
        }
        Ok(OperationalDevice {
            status: self,
            features,
            binding: DeviceBinding {
                device_id: self.device_id,
                epoch: self.epoch,
                features: stored,
            },
        })
    }
}

/// Proof that the device is live and bound to exact accepted features (VIO-4R0/R2).
///
/// - No public constructor
/// - Not `Copy` / not `Clone`
/// - Holds borrows of status and negotiation (blocks concurrent reset)
/// - Carries a [`DeviceBinding`] for queue epoch matching
/// - Exposes only safe feature queries
///
/// ```compile_fail
/// use virtio_core::OperationalDevice;
/// fn assert_copy<T: Copy>(_: T) {}
/// fn demo(op: OperationalDevice<'_, '_>) {
///     assert_copy(op);
/// }
/// ```
#[derive(Debug)]
pub struct OperationalDevice<'status, 'features> {
    status: &'status DeviceStatusMachine,
    features: NegotiatedFeatures<'features>,
    binding: DeviceBinding,
}

impl<'status, 'features> OperationalDevice<'status, 'features> {
    /// Whether a feature bit is in the accepted negotiated set.
    #[inline]
    #[must_use]
    pub fn contains(&self, bit: crate::virtio::core::features::FeatureBit) -> bool {
        self.features.contains(bit)
    }

    /// Borrowed negotiated features.
    #[inline]
    #[must_use]
    pub fn features(&self) -> NegotiatedFeatures<'features> {
        self.features
    }

    /// Snapshot of accepted bits.
    #[inline]
    #[must_use]
    pub fn bits(&self) -> FeatureSet {
        self.features.bits()
    }

    /// Device/lifecycle/feature binding for queue matching.
    #[inline]
    #[must_use]
    pub const fn binding(&self) -> DeviceBinding {
        self.binding
    }

    /// Borrow of the status machine (shared).
    #[inline]
    #[must_use]
    pub fn status_machine(&self) -> &'status DeviceStatusMachine {
        self.status
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::virtio::core::features::{
        FeatureNegotiation, FeatureSet, FeatureValidationPolicy, VIRTIO_F_VERSION_1,
    };

    fn machine() -> DeviceStatusMachine {
        DeviceStatusMachine::try_new().unwrap()
    }

    fn make_neg(m: &DeviceStatusMachine) -> FeatureNegotiation {
        let offered = FeatureSet::empty().with_bit(VIRTIO_F_VERSION_1).unwrap();
        let mut neg = FeatureNegotiation::try_new(
            m.queue_owner(),
            offered,
            FeatureValidationPolicy::sandbox_default(),
        )
        .unwrap();
        neg.set_acknowledged(offered).unwrap();
        neg.accept_features_ok().unwrap();
        neg
    }

    fn write_step(m: &mut DeviceStatusMachine, bits: u8, neg: &FeatureNegotiation) {
        let old = m.status().raw();
        let adding_features_ok = bits & FEATURES_OK != 0 && old & FEATURES_OK == 0;
        let proof = if adding_features_ok {
            Some(neg.negotiated().unwrap())
        } else {
            None
        };
        m.driver_write(DeviceStatus::from_raw(bits), proof).unwrap();
    }

    #[test]
    fn ds01_rejects_driver_without_acknowledge() {
        let mut m = machine();
        let err = m
            .driver_write(DeviceStatus::from_raw(DRIVER), None)
            .unwrap_err();
        assert!(matches!(
            err,
            StatusError::StepSkipped {
                required: StatusStep::Acknowledge,
                attempted: StatusStep::Driver,
            }
        ));
    }

    #[test]
    fn r0_rejects_ack_driver_combo_from_zero() {
        let mut m = machine();
        let err = m
            .driver_write(DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER), None)
            .unwrap_err();
        assert!(matches!(err, StatusError::StepSkipped { .. }));
        assert_eq!(m.status().raw(), 0);
    }

    #[test]
    fn ds01_happy_path_to_driver_ok() {
        let mut m = machine();
        let neg = make_neg(&m);
        write_step(&mut m, ACKNOWLEDGE, &neg);
        write_step(&mut m, ACKNOWLEDGE | DRIVER, &neg);
        write_step(&mut m, ACKNOWLEDGE | DRIVER | FEATURES_OK, &neg);
        write_step(&mut m, ACKNOWLEDGE | DRIVER | FEATURES_OK | DRIVER_OK, &neg);
        assert!(m.may_process_queues());
        assert_eq!(m.phase(), DevicePhase::Live);
        let op = m.operational(neg.negotiated().unwrap()).unwrap();
        assert!(op.contains(VIRTIO_F_VERSION_1));
    }

    #[test]
    fn features_ok_requires_proof() {
        let mut m = machine();
        let neg = make_neg(&m);
        write_step(&mut m, ACKNOWLEDGE, &neg);
        write_step(&mut m, ACKNOWLEDGE | DRIVER, &neg);
        let err = m
            .driver_write(
                DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK),
                None,
            )
            .unwrap_err();
        assert_eq!(err, StatusError::FeaturesProofRequired);
        assert!(!m.features_accepted());
    }

    #[test]
    fn ds02_failed_blocks_progress() {
        let mut m = machine();
        let neg = make_neg(&m);
        write_step(&mut m, ACKNOWLEDGE, &neg);
        write_step(&mut m, ACKNOWLEDGE | FAILED, &neg);
        let err = m
            .driver_write(DeviceStatus::from_raw(ACKNOWLEDGE | FAILED | DRIVER), None)
            .unwrap_err();
        // Already FAILED: further progress is DeviceFailed (not combo rule).
        assert_eq!(err, StatusError::DeviceFailed);
    }

    #[test]
    fn failed_combined_with_progression_rejected() {
        let mut m = machine();
        m.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE), None)
            .unwrap();
        m.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER), None)
            .unwrap();
        let neg = make_neg(&m);
        let before = m.snapshot();
        let err = m
            .driver_write(
                DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK | FAILED),
                Some(neg.negotiated().unwrap()),
            )
            .unwrap_err();
        assert!(matches!(
            err,
            StatusError::FailedCombinedWithProgression { .. }
        ));
        assert_eq!(m.snapshot(), before);
    }

    #[test]
    fn ds03_reset_clears_all() {
        let mut m = machine();
        let neg = make_neg(&m);
        write_step(&mut m, ACKNOWLEDGE, &neg);
        write_step(&mut m, ACKNOWLEDGE | DRIVER, &neg);
        write_step(&mut m, ACKNOWLEDGE | DRIVER | FEATURES_OK, &neg);
        m.try_reset().unwrap();
        assert_eq!(m.status(), DeviceStatus::zero());
        assert!(!m.features_accepted());
        assert!(m.accepted_features().is_none());
        assert!(m.accepted_negotiation().is_none());
        assert_eq!(m.phase(), DevicePhase::Reset);
        assert!(!m.may_process_queues());
    }

    #[test]
    fn ds06_driver_ok_requires_features_ok() {
        let mut m = machine();
        let neg = make_neg(&m);
        write_step(&mut m, ACKNOWLEDGE, &neg);
        write_step(&mut m, ACKNOWLEDGE | DRIVER, &neg);
        let err = m
            .driver_write(
                DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | DRIVER_OK),
                None,
            )
            .unwrap_err();
        assert!(matches!(
            err,
            StatusError::StepSkipped {
                required: StatusStep::FeaturesOk,
                attempted: StatusStep::DriverOk,
            } | StatusError::DriverOkPreconditions
        ));
    }

    #[test]
    fn bit_clear_forbidden() {
        let mut m = machine();
        let neg = make_neg(&m);
        write_step(&mut m, ACKNOWLEDGE, &neg);
        write_step(&mut m, ACKNOWLEDGE | DRIVER, &neg);
        let err = m
            .driver_write(DeviceStatus::from_raw(ACKNOWLEDGE), None)
            .unwrap_err();
        assert!(matches!(err, StatusError::BitClearForbidden { .. }));
    }

    #[test]
    fn unknown_status_bits_rejected() {
        let mut m = machine();
        let err = m
            .driver_write(DeviceStatus::from_raw(ACKNOWLEDGE | 0x10), None)
            .unwrap_err();
        assert!(matches!(err, StatusError::InvalidTransition { .. }));
    }

    #[test]
    fn needs_reset_blocks_new_driver_ok() {
        let mut m = machine();
        let neg = make_neg(&m);
        write_step(&mut m, ACKNOWLEDGE, &neg);
        write_step(&mut m, ACKNOWLEDGE | DRIVER, &neg);
        write_step(&mut m, ACKNOWLEDGE | DRIVER | FEATURES_OK, &neg);
        m.set_needs_reset();
        // DRIVER_OK while NEEDS_RESET is already set is rejected as NeedsReset
        // (bit is already present, so not DeviceOwnedBitSetByDriver).
        let err = m
            .driver_write(
                DeviceStatus::from_raw(
                    ACKNOWLEDGE | DRIVER | FEATURES_OK | DRIVER_OK | DEVICE_NEEDS_RESET,
                ),
                None,
            )
            .unwrap_err();
        assert_eq!(err, StatusError::NeedsReset);
    }

    #[test]
    fn operational_rejects_foreign_negotiation_same_bits() {
        let mut m = machine();
        let neg = make_neg(&m);
        write_step(&mut m, ACKNOWLEDGE, &neg);
        write_step(&mut m, ACKNOWLEDGE | DRIVER, &neg);
        write_step(&mut m, ACKNOWLEDGE | DRIVER | FEATURES_OK, &neg);
        write_step(&mut m, ACKNOWLEDGE | DRIVER | FEATURES_OK | DRIVER_OK, &neg);
        let mut neg2 = FeatureNegotiation::try_new(
            m.queue_owner(),
            FeatureSet::empty().with_bit(VIRTIO_F_VERSION_1).unwrap(),
            FeatureValidationPolicy::sandbox_default(),
        )
        .unwrap();
        neg2.set_acknowledged(FeatureSet::empty().with_bit(VIRTIO_F_VERSION_1).unwrap())
            .unwrap();
        neg2.accept_features_ok().unwrap();
        let err = m.operational(neg2.negotiated().unwrap()).unwrap_err();
        assert_eq!(err, StatusError::FeatureNegotiationIdentityMismatch);
    }

    #[test]
    fn operational_binding_stable_until_reset() {
        let mut m = machine();
        let neg = make_neg(&m);
        write_step(&mut m, ACKNOWLEDGE, &neg);
        write_step(&mut m, ACKNOWLEDGE | DRIVER, &neg);
        write_step(&mut m, ACKNOWLEDGE | DRIVER | FEATURES_OK, &neg);
        write_step(&mut m, ACKNOWLEDGE | DRIVER | FEATURES_OK | DRIVER_OK, &neg);
        let id = m.device_id();
        let epoch_before = m.epoch();
        {
            let op = m.operational(neg.negotiated().unwrap()).unwrap();
            let b = op.binding();
            assert_eq!(b.device_id(), id);
            assert_eq!(b.epoch(), epoch_before);
            assert_eq!(b.features(), op.bits());
        }
        m.try_reset().unwrap();
        assert_eq!(m.device_id(), id);
        assert_eq!(m.epoch().get(), epoch_before.get() + 1);
        assert!(m.accepted_negotiation().is_none());
    }
}
