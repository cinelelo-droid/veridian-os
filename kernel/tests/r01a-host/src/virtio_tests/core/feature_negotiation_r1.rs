//! VIO-1R1 locked regressions: feature negotiation bound to device/epoch/identity.

use crate::virtio::core::{
    DeviceStatus, DeviceStatusMachine, FeatureNegotiation, FeatureSet, FeatureValidationPolicy,
    StatusError, ACKNOWLEDGE, DRIVER, DRIVER_OK, FAILED, FEATURES_OK, VIRTIO_F_VERSION_1,
};

fn offered() -> FeatureSet {
    FeatureSet::empty().with_bit(VIRTIO_F_VERSION_1).unwrap()
}

fn finalize_for(st: &DeviceStatusMachine) -> FeatureNegotiation {
    let mut neg = FeatureNegotiation::try_new(
        st.queue_owner(),
        offered(),
        FeatureValidationPolicy::sandbox_default(),
    )
    .unwrap();
    neg.set_acknowledged(offered()).unwrap();
    neg.accept_features_ok().unwrap();
    neg
}

fn to_driver(st: &mut DeviceStatusMachine) {
    st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE), None)
        .unwrap();
    st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER), None)
        .unwrap();
}

/// FNB-R1-01 — Foreign feature negotiation accepted (must reject after fix).
#[test]
fn fnb_r1_01_foreign_feature_negotiation_rejected() {
    let mut status_a = DeviceStatusMachine::try_new().unwrap();
    let status_b = DeviceStatusMachine::try_new().unwrap();
    let _neg_a = finalize_for(&status_a);
    let neg_b = finalize_for(&status_b);

    to_driver(&mut status_a);
    let before = status_a.snapshot();
    let err = status_a
        .driver_write(
            DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK),
            Some(neg_b.negotiated().unwrap()),
        )
        .unwrap_err();
    assert_eq!(err, StatusError::FeatureNegotiationDeviceMismatch);
    assert_eq!(status_a.snapshot(), before);
    assert!(!status_a.features_accepted());
    assert!(status_a.accepted_negotiation().is_none());
    assert!(!status_a.may_process_queues());
}

/// FNB-R1-02 — Operational proof from another negotiation (same bits, foreign device).
#[test]
fn fnb_r1_02_operational_foreign_negotiation_rejected() {
    let mut status_a = DeviceStatusMachine::try_new().unwrap();
    let status_b = DeviceStatusMachine::try_new().unwrap();
    let neg_a = finalize_for(&status_a);
    let neg_b = finalize_for(&status_b);

    to_driver(&mut status_a);
    status_a
        .driver_write(
            DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK),
            Some(neg_a.negotiated().unwrap()),
        )
        .unwrap();
    status_a
        .driver_write(
            DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK | DRIVER_OK),
            None,
        )
        .unwrap();

    let err = status_a
        .operational(neg_b.negotiated().unwrap())
        .unwrap_err();
    assert_eq!(err, StatusError::FeatureNegotiationDeviceMismatch);
}

/// FNB-R1-03 — FeatureNegotiation is not Clone.
#[test]
fn fnb_r1_03_feature_negotiation_not_clone() {
    // compile_fail covered in features module docs; runtime: distinct ids per try_new.
    let st = DeviceStatusMachine::try_new().unwrap();
    let a = FeatureNegotiation::try_new(
        st.queue_owner(),
        offered(),
        FeatureValidationPolicy::sandbox_default(),
    )
    .unwrap();
    let b = FeatureNegotiation::try_new(
        st.queue_owner(),
        offered(),
        FeatureValidationPolicy::sandbox_default(),
    )
    .unwrap();
    assert_ne!(a.binding().negotiation_id(), b.binding().negotiation_id());
    let _snap = a.snapshot();
}

/// FNB-R1-04 — Stale negotiation across reset.
#[test]
fn fnb_r1_04_stale_negotiation_across_reset() {
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg0 = finalize_for(&st);
    to_driver(&mut st);
    st.driver_write(
        DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK),
        Some(neg0.negotiated().unwrap()),
    )
    .unwrap();
    st.try_reset().unwrap();
    assert_eq!(st.epoch().get(), 1);
    assert!(st.accepted_negotiation().is_none());

    to_driver(&mut st);
    let before = st.snapshot();
    let err = st
        .driver_write(
            DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK),
            Some(neg0.negotiated().unwrap()),
        )
        .unwrap_err();
    assert_eq!(err, StatusError::FeatureNegotiationEpochMismatch);
    assert_eq!(st.snapshot(), before);
}

/// FNB-R1-05 — Multiple negotiations for the same owner.
#[test]
fn fnb_r1_05_multiple_negotiations_identity_mismatch() {
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg1 = finalize_for(&st);
    let mut neg2 = FeatureNegotiation::try_new(
        st.queue_owner(),
        offered(),
        FeatureValidationPolicy::sandbox_default(),
    )
    .unwrap();
    neg2.set_acknowledged(offered()).unwrap();
    neg2.accept_features_ok().unwrap();
    assert_eq!(
        neg1.negotiated().unwrap().bits(),
        neg2.negotiated().unwrap().bits()
    );

    to_driver(&mut st);
    st.driver_write(
        DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK),
        Some(neg1.negotiated().unwrap()),
    )
    .unwrap();
    st.driver_write(
        DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK | DRIVER_OK),
        None,
    )
    .unwrap();

    let err = st.operational(neg2.negotiated().unwrap()).unwrap_err();
    assert_eq!(err, StatusError::FeatureNegotiationIdentityMismatch);
}

/// FNB-R1-06 — FEATURES_OK combined with FAILED (and table-driven progression combos).
#[test]
fn fnb_r1_06_failed_combined_with_progression() {
    let cases: &[(u8, u8)] = &[
        (0, ACKNOWLEDGE | FAILED),
        (ACKNOWLEDGE, ACKNOWLEDGE | DRIVER | FAILED),
        (
            ACKNOWLEDGE | DRIVER,
            ACKNOWLEDGE | DRIVER | FEATURES_OK | FAILED,
        ),
        (
            ACKNOWLEDGE | DRIVER | FEATURES_OK,
            ACKNOWLEDGE | DRIVER | FEATURES_OK | DRIVER_OK | FAILED,
        ),
    ];

    for &(from, to) in cases {
        let mut st = DeviceStatusMachine::try_new().unwrap();
        let neg = finalize_for(&st);
        // Reach `from` without FAILED.
        if from & ACKNOWLEDGE != 0 {
            st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE), None)
                .unwrap();
        }
        if from & DRIVER != 0 {
            st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER), None)
                .unwrap();
        }
        if from & FEATURES_OK != 0 {
            st.driver_write(
                DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK),
                Some(neg.negotiated().unwrap()),
            )
            .unwrap();
        }
        let before = st.snapshot();
        let proof = if (to & FEATURES_OK) != 0 && (from & FEATURES_OK) == 0 {
            Some(neg.negotiated().unwrap())
        } else {
            None
        };
        let err = st
            .driver_write(DeviceStatus::from_raw(to), proof)
            .unwrap_err();
        assert!(
            matches!(err, StatusError::FailedCombinedWithProgression { .. }),
            "from=0x{from:02x} to=0x{to:02x} got {err:?}"
        );
        assert_eq!(st.snapshot(), before);
    }

    // Adding only FAILED to an already-reached state remains allowed.
    let mut st = DeviceStatusMachine::try_new().unwrap();
    to_driver(&mut st);
    st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FAILED), None)
        .unwrap();
    assert!(st.status().is_failed());
}
