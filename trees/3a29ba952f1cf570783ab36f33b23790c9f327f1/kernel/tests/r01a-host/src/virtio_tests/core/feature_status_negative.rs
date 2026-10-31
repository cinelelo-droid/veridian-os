//! Negative and reset tests for feature negotiation and device status (VIO-1 / VIO-1R1).

use crate::virtio::core::*;

fn modern_offer() -> FeatureSet {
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

fn write_ok(st: &mut DeviceStatusMachine, bits: u8, neg: &FeatureNegotiation) {
    let old = st.status().raw();
    let adding_fok = bits & FEATURES_OK != 0 && old & FEATURES_OK == 0;
    let p = if adding_fok {
        Some(neg.negotiated().unwrap())
    } else {
        None
    };
    st.driver_write(DeviceStatus::from_raw(bits), p).unwrap();
}

fn bound_neg(st: &DeviceStatusMachine, offered: FeatureSet) -> FeatureNegotiation {
    FeatureNegotiation::try_new(
        st.queue_owner(),
        offered,
        FeatureValidationPolicy::sandbox_default(),
    )
    .unwrap()
}

#[test]
fn guest_cannot_enable_unoffered_feature() {
    let offered = modern_offer();
    let mut acked = offered;
    acked.set(VIRTIO_F_NOTIFICATION_DATA).unwrap();
    let offered = modern_offer();
    assert!(matches!(
        validate_acknowledged(offered, acked, FeatureValidationPolicy::sandbox_default()),
        Err(FeatureError::NotOffered { .. })
    ));
}

#[test]
fn reserved_packed_bit_does_not_silently_enable() {
    let offered = FeatureSet::empty()
        .with_bit(VIRTIO_F_VERSION_1)
        .unwrap()
        .with_bit(VIRTIO_F_RING_PACKED)
        .unwrap();
    assert!(matches!(
        validate_acknowledged(offered, offered, FeatureValidationPolicy::sandbox_default()),
        Err(FeatureError::Incompatible { .. })
    ));
}

#[test]
fn renegotiation_after_features_ok_fails() {
    let st = DeviceStatusMachine::try_new().unwrap();
    let mut neg = bound_neg(&st, modern_offer());
    neg.set_acknowledged(FeatureSet::empty().with_bit(VIRTIO_F_VERSION_1).unwrap())
        .unwrap();
    neg.accept_features_ok().unwrap();
    assert_eq!(
        neg.set_acknowledged(modern_offer()).unwrap_err(),
        FeatureError::RenegotiationForbidden
    );
}

#[test]
fn reject_features_ok_is_observable() {
    let st = DeviceStatusMachine::try_new().unwrap();
    let mut neg = bound_neg(&st, modern_offer());
    let err = neg.reject_features_ok();
    assert_eq!(err, FeatureError::FeaturesOkRejected);
    assert!(!neg.is_finalized());
    assert!(neg.negotiated().is_err());
}

#[test]
fn reset_clears_features_and_status() {
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let mut neg = bound_neg(&st, modern_offer());
    neg.set_acknowledged(
        FeatureSet::empty()
            .with_bit(VIRTIO_F_VERSION_1)
            .unwrap()
            .with_bit(VIRTIO_F_INDIRECT_DESC)
            .unwrap(),
    )
    .unwrap();
    neg.accept_features_ok().unwrap();

    write_ok(&mut st, ACKNOWLEDGE, &neg);
    write_ok(&mut st, ACKNOWLEDGE | DRIVER, &neg);
    write_ok(&mut st, ACKNOWLEDGE | DRIVER | FEATURES_OK, &neg);
    write_ok(
        &mut st,
        ACKNOWLEDGE | DRIVER | FEATURES_OK | DRIVER_OK,
        &neg,
    );
    assert!(st.may_process_queues());

    st.try_reset().unwrap();
    // Old negotiation remains finalized but is stale for the new epoch.
    assert!(neg.is_finalized());
    assert_eq!(st.status().raw(), 0);
    assert!(!st.may_process_queues());
    assert_eq!(st.phase(), DevicePhase::Reset);
    assert!(st.accepted_features().is_none());
    assert!(st.accepted_negotiation().is_none());

    // Fresh negotiation required for the new owner.
    let mut neg2 = bound_neg(&st, modern_offer());
    assert!(!neg2.is_finalized());
    assert_ne!(
        neg.binding().negotiation_id(),
        neg2.binding().negotiation_id()
    );
    let _ = &mut neg2;
}

#[test]
fn driver_ok_before_features_ok_fails() {
    let mut st = DeviceStatusMachine::try_new().unwrap();
    st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE), None)
        .unwrap();
    st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER), None)
        .unwrap();
    let err = st
        .driver_write(
            DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | DRIVER_OK),
            None,
        )
        .unwrap_err();
    assert!(
        matches!(
            err,
            StatusError::StepSkipped {
                required: StatusStep::FeaturesOk,
                attempted: StatusStep::DriverOk,
            } | StatusError::DriverOkPreconditions
        ),
        "unexpected: {err:?}"
    );
    assert!(!st.may_process_queues());
}

#[test]
fn failed_is_not_ignored() {
    let mut st = DeviceStatusMachine::try_new().unwrap();
    // FAILED alone may be added after a progression bit is already present.
    st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE), None)
        .unwrap();
    st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE | FAILED), None)
        .unwrap();
    assert_eq!(st.phase(), DevicePhase::Failed);
    assert_eq!(
        st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE | FAILED | DRIVER), None)
            .unwrap_err(),
        StatusError::DeviceFailed
    );
}

#[test]
fn unnegotiated_feature_require_fails() {
    let st = DeviceStatusMachine::try_new().unwrap();
    let mut neg = bound_neg(&st, modern_offer());
    neg.set_acknowledged(FeatureSet::empty().with_bit(VIRTIO_F_VERSION_1).unwrap())
        .unwrap();
    neg.accept_features_ok().unwrap();
    assert_eq!(
        neg.require(VIRTIO_F_INDIRECT_DESC).unwrap_err(),
        FeatureError::NotNegotiated {
            bit: VIRTIO_F_INDIRECT_DESC
        }
    );
}
