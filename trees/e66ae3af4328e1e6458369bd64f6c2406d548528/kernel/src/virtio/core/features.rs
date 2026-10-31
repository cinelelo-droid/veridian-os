//! Feature bit sets and negotiation (VirtIO 1.2).
//!
//! Feature space is 128 bits. Transport selection of which 32-bit word is
//! exposed is adapter-side; the core always reasons about the full set.
//!
//! # VIO-1R1 authority
//!
//! A usable negotiation is bound to a [`DeviceQueueOwner`] (device id + epoch)
//! and a unique [`FeatureNegotiationId`]. [`FeatureNegotiation`] is not
//! `Clone`/`Copy`. Finished proofs carry that binding so status cannot accept
//! foreign or stale negotiations merely because feature bits match.

use core::sync::atomic::{AtomicU64, Ordering};

use crate::virtio::core::error::FeatureError;
use crate::virtio::core::status::DeviceQueueOwner;

/// Monotonic negotiation identity allocator (host process local, non-wrapping).
static NEXT_NEGOTIATION_ID: AtomicU64 = AtomicU64::new(1);

/// Transport-independent feature bit index (0..127).
pub type FeatureBit = u16;

/// Maximum supported feature bit index (inclusive upper bound is 127).
pub const MAX_FEATURE_BIT: FeatureBit = 127;

// --- Reserved / queue-related feature bits (VirtIO 1.2  section 6) ---

/// Negotiate indirect descriptors (`VIRTIO_F_INDIRECT_DESC` = 28).
pub const VIRTIO_F_INDIRECT_DESC: FeatureBit = 28;
/// Enable avail/used event idx notification suppression (`VIRTIO_F_EVENT_IDX` = 29).
pub const VIRTIO_F_EVENT_IDX: FeatureBit = 29;
/// Non-legacy VirtIO 1.0+ (`VIRTIO_F_VERSION_1` = 32).
pub const VIRTIO_F_VERSION_1: FeatureBit = 32;
/// Access platform IOMMU (`VIRTIO_F_ACCESS_PLATFORM` = 33).
pub const VIRTIO_F_ACCESS_PLATFORM: FeatureBit = 33;
/// Ring packed (`VIRTIO_F_RING_PACKED` = 34)  deferred implementation (PQ-00).
pub const VIRTIO_F_RING_PACKED: FeatureBit = 34;
/// In-order descriptors (`VIRTIO_F_IN_ORDER` = 35).
pub const VIRTIO_F_IN_ORDER: FeatureBit = 35;
/// Order platform (`VIRTIO_F_ORDER_PLATFORM` = 36).
pub const VIRTIO_F_ORDER_PLATFORM: FeatureBit = 36;
/// Single notification data resource (`VIRTIO_F_SINGLE_ROOT_IO_VIRTQUEUE` unused here).
/// SR-IOV related bit 37 is transport-specific; listed for completeness.
pub const VIRTIO_F_SR_IOV: FeatureBit = 37;
/// Notification data (`VIRTIO_F_NOTIFICATION_DATA` = 38).
pub const VIRTIO_F_NOTIFICATION_DATA: FeatureBit = 38;
/// Notif config data (`VIRTIO_F_NOTIF_CONFIG_DATA` = 39).
pub const VIRTIO_F_NOTIF_CONFIG_DATA: FeatureBit = 39;
/// Per-queue reset (`VIRTIO_F_RING_RESET` = 40).
pub const VIRTIO_F_RING_RESET: FeatureBit = 40;

/// 128-bit feature bitfield (two `u64` limbs: bits 0..63 and 64..127).
#[derive(Clone, Copy, Default, Eq, PartialEq, Hash)]
pub struct FeatureSet {
    lo: u64,
    hi: u64,
}

impl FeatureSet {
    /// Empty set.
    #[inline]
    #[must_use]
    pub const fn empty() -> Self {
        Self { lo: 0, hi: 0 }
    }

    /// Construct from low/high limbs.
    #[inline]
    #[must_use]
    pub const fn from_limbs(lo: u64, hi: u64) -> Self {
        Self { lo, hi }
    }

    /// Low 64 feature bits.
    #[inline]
    #[must_use]
    pub const fn lo(self) -> u64 {
        self.lo
    }

    /// High 64 feature bits.
    #[inline]
    #[must_use]
    pub const fn hi(self) -> u64 {
        self.hi
    }

    /// Whether the set is empty.
    #[inline]
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.lo == 0 && self.hi == 0
    }

    /// Test a single bit.
    #[inline]
    #[must_use]
    pub const fn get(self, bit: FeatureBit) -> bool {
        if bit > MAX_FEATURE_BIT {
            return false;
        }
        if bit < 64 {
            (self.lo & (1u64 << bit)) != 0
        } else {
            (self.hi & (1u64 << (bit - 64))) != 0
        }
    }

    /// Return a copy with `bit` set, or `None` if bit index is out of range.
    #[inline]
    #[must_use]
    pub const fn with_bit(self, bit: FeatureBit) -> Option<Self> {
        if bit > MAX_FEATURE_BIT {
            return None;
        }
        if bit < 64 {
            Some(Self {
                lo: self.lo | (1u64 << bit),
                hi: self.hi,
            })
        } else {
            Some(Self {
                lo: self.lo,
                hi: self.hi | (1u64 << (bit - 64)),
            })
        }
    }

    /// Set a bit in place. Returns error if index invalid.
    #[inline]
    pub fn set(&mut self, bit: FeatureBit) -> core::result::Result<(), FeatureError> {
        *self = self
            .with_bit(bit)
            .ok_or(FeatureError::NotOffered { bit: Some(bit) })?;
        Ok(())
    }

    /// Clear a bit (used on reset paths).
    #[inline]
    pub fn clear_bit(&mut self, bit: FeatureBit) {
        if bit > MAX_FEATURE_BIT {
            return;
        }
        if bit < 64 {
            self.lo &= !(1u64 << bit);
        } else {
            self.hi &= !(1u64 << (bit - 64));
        }
    }

    /// Bitwise AND.
    #[inline]
    #[must_use]
    pub const fn intersection(self, other: Self) -> Self {
        Self {
            lo: self.lo & other.lo,
            hi: self.hi & other.hi,
        }
    }

    /// Bitwise OR.
    #[inline]
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self {
            lo: self.lo | other.lo,
            hi: self.hi | other.hi,
        }
    }

    /// Bits in `self` that are not in `other`.
    #[inline]
    #[must_use]
    pub const fn difference(self, other: Self) -> Self {
        Self {
            lo: self.lo & !other.lo,
            hi: self.hi & !other.hi,
        }
    }

    /// Whether `self` is a subset of `other`.
    #[inline]
    #[must_use]
    pub const fn is_subset_of(self, other: Self) -> bool {
        (self.lo & !other.lo) == 0 && (self.hi & !other.hi) == 0
    }

    /// First set bit, if any.
    #[must_use]
    pub const fn first_set_bit(self) -> Option<FeatureBit> {
        if self.lo != 0 {
            Some(self.lo.trailing_zeros() as FeatureBit)
        } else if self.hi != 0 {
            Some(64 + self.hi.trailing_zeros() as FeatureBit)
        } else {
            None
        }
    }

    /// Iterate set bits (unit-test diagnostics only).
    #[cfg(test)]
    pub(crate) fn iter_bits(self) -> FeatureBitIter {
        FeatureBitIter { set: self, next: 0 }
    }
}

/// Iterator over set feature bits (unit-test diagnostics only).
#[cfg(test)]
#[derive(Clone, Debug)]
pub(crate) struct FeatureBitIter {
    set: FeatureSet,
    next: u16,
}

#[cfg(test)]
impl Iterator for FeatureBitIter {
    type Item = FeatureBit;

    fn next(&mut self) -> Option<Self::Item> {
        while self.next <= MAX_FEATURE_BIT {
            let bit = self.next;
            self.next += 1;
            if self.set.get(bit) {
                return Some(bit);
            }
        }
        None
    }
}

impl core::fmt::Debug for FeatureSet {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "FeatureSet(lo=0x{:016x}, hi=0x{:016x})",
            self.lo, self.hi
        )
    }
}

/// Policy for validating feature combinations.
///
/// Device backends can extend this with device-type rules; the core enforces
/// transport-independent constraints here.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub struct FeatureValidationPolicy {
    /// If true, reject `VIRTIO_F_RING_PACKED` until packed support is enabled.
    pub reject_packed_until_supported: bool,
    /// If true, `VIRTIO_F_VERSION_1` must be present when any modern bits require it.
    pub require_version_1_for_modern: bool,
}

impl FeatureValidationPolicy {
    /// Default sandbox policy: packed rejected (PQ-00), VERSION_1 recommended path.
    #[must_use]
    pub const fn sandbox_default() -> Self {
        Self {
            reject_packed_until_supported: true,
            require_version_1_for_modern: true,
        }
    }
}

/// Validate that `acked` is an acceptable subset of `offered` under `policy`.
///
/// Enforces FN-01, FN-02, FN-08 (reserved silent behaviour avoided by explicit checks).
pub fn validate_acknowledged(
    offered: FeatureSet,
    acked: FeatureSet,
    policy: FeatureValidationPolicy,
) -> core::result::Result<(), FeatureError> {
    // FN-01: acked  offered
    if !acked.is_subset_of(offered) {
        let extra = acked.difference(offered);
        return Err(FeatureError::NotOffered {
            bit: extra.first_set_bit(),
        });
    }

    // FN-02: packed forbidden until VIO-7
    if policy.reject_packed_until_supported && acked.get(VIRTIO_F_RING_PACKED) {
        return Err(FeatureError::Incompatible {
            a: VIRTIO_F_RING_PACKED,
            b: VIRTIO_F_VERSION_1,
        });
    }

    // Modern bits that we treat as requiring VERSION_1 when the policy says so.
    if policy.require_version_1_for_modern {
        let modern = acked.get(VIRTIO_F_RING_RESET)
            || acked.get(VIRTIO_F_NOTIFICATION_DATA)
            || acked.get(VIRTIO_F_NOTIF_CONFIG_DATA)
            || acked.get(VIRTIO_F_IN_ORDER)
            || acked.get(VIRTIO_F_ORDER_PLATFORM);
        if modern && !acked.get(VIRTIO_F_VERSION_1) {
            return Err(FeatureError::DependencyMissing {
                feature: modern_bit_example(acked),
                requires: VIRTIO_F_VERSION_1,
            });
        }
    }

    // EVENT_IDX does not require VERSION_1 historically; leave unconstrained.

    Ok(())
}

fn modern_bit_example(acked: FeatureSet) -> FeatureBit {
    for b in [
        VIRTIO_F_RING_RESET,
        VIRTIO_F_NOTIFICATION_DATA,
        VIRTIO_F_NOTIF_CONFIG_DATA,
        VIRTIO_F_IN_ORDER,
        VIRTIO_F_ORDER_PLATFORM,
    ] {
        if acked.get(b) {
            return b;
        }
    }
    VIRTIO_F_VERSION_1
}

/// Opaque negotiation identity (VIO-1R1). Not a capability by itself.
///
/// Allocated only via [`FeatureNegotiation::try_new`]. Does not wrap.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct FeatureNegotiationId(u64);

impl FeatureNegotiationId {
    /// Raw value for diagnostics only.
    #[inline]
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Complete binding of a negotiation to device identity and epoch (VIO-1R1).
///
/// Fields are private. No public arbitrary constructor. The binding identifies
/// device, lifecycle epoch, and negotiation instance together.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct FeatureNegotiationBinding {
    owner: DeviceQueueOwner,
    negotiation_id: FeatureNegotiationId,
}

impl FeatureNegotiationBinding {
    /// Device/queue owner (device id + epoch) this negotiation is bound to.
    #[inline]
    #[must_use]
    pub const fn owner(self) -> DeviceQueueOwner {
        self.owner
    }

    /// Negotiation instance id.
    #[inline]
    #[must_use]
    pub const fn negotiation_id(self) -> FeatureNegotiationId {
        self.negotiation_id
    }
}

/// Non-authoritative diagnostic snapshot (cannot mint [`NegotiatedFeatures`]).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FeatureNegotiationSnapshot {
    /// Offered bits.
    pub offered: FeatureSet,
    /// Acknowledged bits.
    pub acknowledged: FeatureSet,
    /// Whether finalized.
    pub finalized: bool,
    /// Binding at snapshot time.
    pub binding: FeatureNegotiationBinding,
}

/// Negotiation state machine for offered / acknowledged features.
///
/// **Not** `Clone` / `Copy` (VIO-1R1): cloning would duplicate authority under
/// the same negotiation identity.
///
/// ```compile_fail
/// use virtio_core::FeatureNegotiation;
/// fn assert_clone<T: Clone>(_: &T) {}
/// fn demo(n: &FeatureNegotiation) {
///     assert_clone(n);
/// }
/// ```
#[derive(Debug, Eq, PartialEq)]
pub struct FeatureNegotiation {
    offered: FeatureSet,
    acknowledged: FeatureSet,
    /// True after FEATURES_OK has been successfully accepted.
    finalized: bool,
    policy: FeatureValidationPolicy,
    binding: FeatureNegotiationBinding,
}

impl FeatureNegotiation {
    /// Start negotiation bound to a device owner (VIO-1R1).
    ///
    /// There is no public unbound constructor that can produce a proof accepted
    /// by [`crate::virtio::core::status::DeviceStatusMachine`].
    pub fn try_new(
        owner: DeviceQueueOwner,
        offered: FeatureSet,
        policy: FeatureValidationPolicy,
    ) -> core::result::Result<Self, FeatureError> {
        let negotiation_id = alloc_negotiation_id()?;
        Ok(Self {
            offered,
            acknowledged: FeatureSet::empty(),
            finalized: false,
            policy,
            binding: FeatureNegotiationBinding {
                owner,
                negotiation_id,
            },
        })
    }

    /// Features currently offered by the device.
    #[inline]
    #[must_use]
    pub const fn offered(&self) -> FeatureSet {
        self.offered
    }

    /// Features acknowledged by the driver (may be provisional before FEATURES_OK).
    #[inline]
    #[must_use]
    pub const fn acknowledged(&self) -> FeatureSet {
        self.acknowledged
    }

    /// Whether FEATURES_OK has finalized the set.
    #[inline]
    #[must_use]
    pub const fn is_finalized(&self) -> bool {
        self.finalized
    }

    /// Device/epoch/negotiation binding for this instance.
    #[inline]
    #[must_use]
    pub const fn binding(&self) -> FeatureNegotiationBinding {
        self.binding
    }

    /// Diagnostic snapshot (not a capability; cannot emit proofs).
    #[must_use]
    pub fn snapshot(&self) -> FeatureNegotiationSnapshot {
        FeatureNegotiationSnapshot {
            offered: self.offered,
            acknowledged: self.acknowledged,
            finalized: self.finalized,
            binding: self.binding,
        }
    }

    /// Driver writes an acknowledge mask (subset selection).
    ///
    /// Forbidden after finalization without a new negotiation (FN-03).
    pub fn set_acknowledged(
        &mut self,
        acked: FeatureSet,
    ) -> core::result::Result<(), FeatureError> {
        if self.finalized {
            return Err(FeatureError::RenegotiationForbidden);
        }
        validate_acknowledged(self.offered, acked, self.policy)?;
        self.acknowledged = acked;
        Ok(())
    }

    /// Accept FEATURES_OK for the current acknowledged set (FN-05).
    pub fn accept_features_ok(&mut self) -> core::result::Result<(), FeatureError> {
        if self.finalized {
            return Err(FeatureError::RenegotiationForbidden);
        }
        validate_acknowledged(self.offered, self.acknowledged, self.policy)?;
        self.finalized = true;
        Ok(())
    }

    /// Explicitly reject FEATURES_OK (FN-06): leaves finalized=false and records rejection.
    pub fn reject_features_ok(&mut self) -> FeatureError {
        self.finalized = false;
        FeatureError::FeaturesOkRejected
    }

    /// Borrowed proof of a finalized negotiation (VIO-2R1 / VIO-1R1).
    ///
    /// There is no public constructor for [`NegotiatedFeatures`]. The proof is
    /// tied by lifetime to this negotiation and carries the binding privately.
    /// Copies remain borrows of the same non-clonable negotiation.
    pub fn negotiated(&self) -> core::result::Result<NegotiatedFeatures<'_>, FeatureError> {
        if self.finalized {
            Ok(NegotiatedFeatures { negotiation: self })
        } else {
            Err(FeatureError::FeaturesOkRejected)
        }
    }

    /// Require a negotiated feature bit (FN-07).
    pub fn require(&self, bit: FeatureBit) -> core::result::Result<(), FeatureError> {
        self.negotiated()?.require(bit)
    }

    /// Clear driver-side ack/finalized without changing identity (pre-finalize only).
    ///
    /// After finalization this is forbidden - create a new negotiation for a new
    /// owner/epoch after device reset instead of silently rebinding.
    pub fn reset_driver_state(&mut self) -> core::result::Result<(), FeatureError> {
        if self.finalized {
            return Err(FeatureError::RenegotiationForbidden);
        }
        self.acknowledged = FeatureSet::empty();
        Ok(())
    }
}

fn alloc_negotiation_id() -> core::result::Result<FeatureNegotiationId, FeatureError> {
    loop {
        let cur = NEXT_NEGOTIATION_ID.load(Ordering::Relaxed);
        if cur == u64::MAX {
            return Err(FeatureError::NegotiationIdentityExhausted);
        }
        match NEXT_NEGOTIATION_ID.compare_exchange_weak(
            cur,
            cur + 1,
            Ordering::Relaxed,
            Ordering::Relaxed,
        ) {
            Ok(_) => return Ok(FeatureNegotiationId(cur)),
            Err(_) => continue,
        }
    }
}

/// Proof that feature negotiation completed successfully (FEATURES_OK accepted).
///
/// Fields are private. Construct only via [`FeatureNegotiation::negotiated`].
/// Holding this value borrows the negotiation, so Rust rejects concurrent
/// mutation that needs `&mut FeatureNegotiation`. Carries owner, negotiation
/// id, and finalized bits via that borrow (VIO-1R1).
///
/// `Copy` is allowed only because every copy remains a borrow of the same
/// non-clonable [`FeatureNegotiation`].
#[derive(Clone, Copy, Debug)]
pub struct NegotiatedFeatures<'a> {
    negotiation: &'a FeatureNegotiation,
}

impl<'a> NegotiatedFeatures<'a> {
    /// Whether `bit` is in the finalized acknowledged set.
    #[inline]
    #[must_use]
    pub fn contains(self, bit: FeatureBit) -> bool {
        self.negotiation.is_finalized() && self.negotiation.acknowledged().get(bit)
    }

    /// Require `bit` in the finalized set (FN-07).
    pub fn require(self, bit: FeatureBit) -> core::result::Result<(), FeatureError> {
        if self.contains(bit) {
            Ok(())
        } else if !self.negotiation.is_finalized() {
            Err(FeatureError::FeaturesOkRejected)
        } else {
            Err(FeatureError::NotNegotiated { bit })
        }
    }

    /// Snapshot of the finalized feature bits (copy of the set, not a forgeable proof).
    #[inline]
    #[must_use]
    pub fn bits(self) -> FeatureSet {
        self.negotiation.acknowledged()
    }

    /// Full negotiation binding (crate-internal status validation).
    #[inline]
    #[must_use]
    pub(crate) fn binding(self) -> FeatureNegotiationBinding {
        self.negotiation.binding()
    }

    /// Whether the proof is finalized (always true for values from `negotiated`).
    #[inline]
    #[must_use]
    pub(crate) fn is_finalized(self) -> bool {
        self.negotiation.is_finalized()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::virtio::core::status::DeviceStatusMachine;

    fn offered_basic() -> FeatureSet {
        FeatureSet::empty()
            .with_bit(VIRTIO_F_VERSION_1)
            .unwrap()
            .with_bit(VIRTIO_F_INDIRECT_DESC)
            .unwrap()
            .with_bit(VIRTIO_F_EVENT_IDX)
            .unwrap()
            .with_bit(VIRTIO_F_RING_RESET)
            .unwrap()
    }

    fn make_neg(offered: FeatureSet) -> FeatureNegotiation {
        let st = DeviceStatusMachine::try_new().unwrap();
        FeatureNegotiation::try_new(
            st.queue_owner(),
            offered,
            FeatureValidationPolicy::sandbox_default(),
        )
        .unwrap()
    }

    #[test]
    fn fn01_rejects_unoffered_bits() {
        let offered = offered_basic();
        let acked = offered.with_bit(VIRTIO_F_NOTIFICATION_DATA).unwrap();
        let err = validate_acknowledged(offered, acked, FeatureValidationPolicy::sandbox_default())
            .unwrap_err();
        assert!(matches!(err, FeatureError::NotOffered { .. }));
    }

    #[test]
    fn fn02_rejects_packed_under_policy() {
        let offered = FeatureSet::empty()
            .with_bit(VIRTIO_F_VERSION_1)
            .unwrap()
            .with_bit(VIRTIO_F_RING_PACKED)
            .unwrap();
        let err =
            validate_acknowledged(offered, offered, FeatureValidationPolicy::sandbox_default())
                .unwrap_err();
        assert!(matches!(err, FeatureError::Incompatible { .. }));
    }

    #[test]
    fn fn02_dependency_version1() {
        let offered = FeatureSet::empty()
            .with_bit(VIRTIO_F_RING_RESET)
            .unwrap()
            .with_bit(VIRTIO_F_VERSION_1)
            .unwrap();
        let acked = FeatureSet::empty().with_bit(VIRTIO_F_RING_RESET).unwrap();
        let err = validate_acknowledged(offered, acked, FeatureValidationPolicy::sandbox_default())
            .unwrap_err();
        assert!(matches!(err, FeatureError::DependencyMissing { .. }));
    }

    #[test]
    fn fn03_renegotiation_after_finalize_fails() {
        let mut neg = make_neg(offered_basic());
        let acked = FeatureSet::empty()
            .with_bit(VIRTIO_F_VERSION_1)
            .unwrap()
            .with_bit(VIRTIO_F_INDIRECT_DESC)
            .unwrap();
        neg.set_acknowledged(acked).unwrap();
        neg.accept_features_ok().unwrap();
        let err = neg
            .set_acknowledged(FeatureSet::empty().with_bit(VIRTIO_F_VERSION_1).unwrap())
            .unwrap_err();
        assert_eq!(err, FeatureError::RenegotiationForbidden);
    }

    #[test]
    fn fn04_new_negotiation_after_owner_epoch_change() {
        let mut st = DeviceStatusMachine::try_new().unwrap();
        let mut neg = FeatureNegotiation::try_new(
            st.queue_owner(),
            offered_basic(),
            FeatureValidationPolicy::sandbox_default(),
        )
        .unwrap();
        let acked = FeatureSet::empty().with_bit(VIRTIO_F_VERSION_1).unwrap();
        neg.set_acknowledged(acked).unwrap();
        neg.accept_features_ok().unwrap();
        st.try_reset().unwrap();
        let neg2 = FeatureNegotiation::try_new(
            st.queue_owner(),
            offered_basic(),
            FeatureValidationPolicy::sandbox_default(),
        )
        .unwrap();
        assert!(!neg2.is_finalized());
        assert_ne!(
            neg.binding().negotiation_id(),
            neg2.binding().negotiation_id()
        );
        assert_ne!(
            neg.binding().owner().epoch(),
            neg2.binding().owner().epoch()
        );
    }

    #[test]
    fn fn05_features_ok_validates() {
        let mut neg = make_neg(offered_basic());
        neg.set_acknowledged(FeatureSet::empty().with_bit(VIRTIO_F_VERSION_1).unwrap())
            .unwrap();
        neg.accept_features_ok().unwrap();
        assert!(neg.is_finalized());
    }

    #[test]
    fn fn06_reject_features_ok_is_explicit() {
        let mut neg = make_neg(offered_basic());
        let err = neg.reject_features_ok();
        assert_eq!(err, FeatureError::FeaturesOkRejected);
        assert!(!neg.is_finalized());
    }

    #[test]
    fn fn07_require_negotiated() {
        let mut neg = make_neg(offered_basic());
        neg.set_acknowledged(
            FeatureSet::empty()
                .with_bit(VIRTIO_F_VERSION_1)
                .unwrap()
                .with_bit(VIRTIO_F_INDIRECT_DESC)
                .unwrap(),
        )
        .unwrap();
        neg.accept_features_ok().unwrap();
        assert!(neg.require(VIRTIO_F_INDIRECT_DESC).is_ok());
        assert!(matches!(
            neg.require(VIRTIO_F_EVENT_IDX),
            Err(FeatureError::NotNegotiated {
                bit: VIRTIO_F_EVENT_IDX
            })
        ));
    }

    #[test]
    fn subset_accepts_empty() {
        let offered = offered_basic();
        assert!(
            validate_acknowledged(
                offered,
                FeatureSet::empty(),
                FeatureValidationPolicy::sandbox_default()
            )
            .is_ok()
        );
    }

    #[test]
    fn bit_iter_lists_set_bits() {
        let s = FeatureSet::empty()
            .with_bit(1)
            .unwrap()
            .with_bit(70)
            .unwrap();
        let mut iter = s.iter_bits();
        assert_eq!(iter.next(), Some(1));
        assert_eq!(iter.next(), Some(70));
        assert_eq!(iter.next(), None);
    }

    #[test]
    fn snapshot_cannot_be_confused_with_proof_api() {
        let mut neg = make_neg(offered_basic());
        neg.set_acknowledged(FeatureSet::empty().with_bit(VIRTIO_F_VERSION_1).unwrap())
            .unwrap();
        neg.accept_features_ok().unwrap();
        let snap = neg.snapshot();
        assert!(snap.finalized);
        assert_eq!(snap.binding, neg.binding());
        // Snapshot is not NegotiatedFeatures; proof still only from negotiated().
        let _proof = neg.negotiated().unwrap();
    }
}
