//! VIO-4R5: DEVICE_NEEDS_RESET is device-owned (DS-R5-01..05).

use crate::virtio::core::*;

fn offered() -> FeatureSet {
    FeatureSet::empty().with_bit(VIRTIO_F_VERSION_1).unwrap()
}

fn finalize(st: &DeviceStatusMachine) -> FeatureNegotiation {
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

/// DS-R5-01 — 0 → DEVICE_NEEDS_RESET rejected without mutation.
#[test]
fn ds_r5_01_zero_to_needs_reset_rejected() {
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let before = st.snapshot();
    let err = st
        .driver_write(DeviceStatus::from_raw(DEVICE_NEEDS_RESET), None)
        .unwrap_err();
    assert_eq!(
        err,
        StatusError::DeviceOwnedBitSetByDriver {
            bits: DEVICE_NEEDS_RESET
        }
    );
    assert_eq!(st.snapshot(), before);
    assert_eq!(st.status().raw(), 0);
}

/// DS-R5-02 — ACKNOWLEDGE → ACKNOWLEDGE | DEVICE_NEEDS_RESET rejected.
#[test]
fn ds_r5_02_acknowledge_plus_needs_reset_rejected() {
    let mut st = DeviceStatusMachine::try_new().unwrap();
    st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE), None)
        .unwrap();
    let before = st.snapshot();
    let err = st
        .driver_write(
            DeviceStatus::from_raw(ACKNOWLEDGE | DEVICE_NEEDS_RESET),
            None,
        )
        .unwrap_err();
    assert_eq!(
        err,
        StatusError::DeviceOwnedBitSetByDriver {
            bits: DEVICE_NEEDS_RESET
        }
    );
    assert_eq!(st.snapshot(), before);
}

/// DS-R5-03 — FEATURES_OK path cannot add DEVICE_NEEDS_RESET even with valid proof.
#[test]
fn ds_r5_03_features_ok_path_cannot_add_needs_reset() {
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = finalize(&st);
    st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE), None)
        .unwrap();
    st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER), None)
        .unwrap();
    st.driver_write(
        DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK),
        Some(neg.negotiated().unwrap()),
    )
    .unwrap();
    let before = st.snapshot();
    let err = st
        .driver_write(
            DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK | DEVICE_NEEDS_RESET),
            None,
        )
        .unwrap_err();
    assert_eq!(
        err,
        StatusError::DeviceOwnedBitSetByDriver {
            bits: DEVICE_NEEDS_RESET
        }
    );
    assert_eq!(st.snapshot(), before);
    assert!(st.accepted_features().is_some());
    assert!(st.accepted_negotiation().is_some());
}

/// DS-R5-04 — preserving a device-published bit is not fabrication.
#[test]
fn ds_r5_04_preserving_device_published_bit_ok() {
    let mut st = DeviceStatusMachine::try_new().unwrap();
    st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE), None)
        .unwrap();
    st.set_needs_reset();
    assert!(st.status().needs_reset());
    // Driver rewrites same status including the already-set bit: no new bit.
    st.driver_write(
        DeviceStatus::from_raw(ACKNOWLEDGE | DEVICE_NEEDS_RESET),
        None,
    )
    .unwrap();
    assert_eq!(st.status().raw(), ACKNOWLEDGE | DEVICE_NEEDS_RESET);
}

/// DS-R5-05 — rejection preserves full machine snapshot.
#[test]
fn ds_r5_05_rejection_preserves_identity_and_acceptance() {
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = finalize(&st);
    st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE), None)
        .unwrap();
    st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER), None)
        .unwrap();
    st.driver_write(
        DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK),
        Some(neg.negotiated().unwrap()),
    )
    .unwrap();
    let id = st.device_id();
    let epoch = st.epoch();
    let before = st.snapshot();
    let _ = st
        .driver_write(
            DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK | DEVICE_NEEDS_RESET),
            None,
        )
        .unwrap_err();
    assert_eq!(st.device_id(), id);
    assert_eq!(st.epoch(), epoch);
    assert_eq!(st.snapshot(), before);
    assert_eq!(st.phase(), DevicePhase::FeaturesOk);
}

/// Device may still publish DEVICE_NEEDS_RESET via set_needs_reset.
#[test]
fn device_can_publish_needs_reset() {
    let mut st = DeviceStatusMachine::try_new().unwrap();
    st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE), None)
        .unwrap();
    st.set_needs_reset();
    assert!(st.status().needs_reset());
    assert_eq!(st.phase(), DevicePhase::NeedsReset);
}
