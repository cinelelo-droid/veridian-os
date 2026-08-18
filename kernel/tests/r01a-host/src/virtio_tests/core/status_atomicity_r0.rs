//! VIO-1R0 regression locks: status sequencing and transactional writes.
//!
//! ST-R0-01 … ST-R0-06. Updated for VIO-4R0 / VIO-1R1 proofs.

use crate::virtio::core::*;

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

fn proof(neg: &FeatureNegotiation) -> NegotiatedFeatures<'_> {
    neg.negotiated().unwrap()
}

fn write_ok(m: &mut DeviceStatusMachine, bits: u8, neg: &FeatureNegotiation) {
    let old = m.status().raw();
    let adding_fok = bits & FEATURES_OK != 0 && old & FEATURES_OK == 0;
    let p = if adding_fok { Some(proof(neg)) } else { None };
    m.driver_write(DeviceStatus::from_raw(bits), p).unwrap();
}

/// ST-R0-01 — cannot jump 0 → ACKNOWLEDGE | DRIVER in one write.
#[test]
fn st_r0_01_skip_acknowledge_step() {
    let mut m = DeviceStatusMachine::try_new().unwrap();
    let before = m.snapshot();
    let res = m.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER), None);
    assert!(
        res.is_err(),
        "ST-R0-01: multi-step jump 0→ACK|DRIVER must be rejected, got Ok"
    );
    assert_eq!(m.snapshot(), before, "ST-R0-01: state must remain zero");
    assert_eq!(m.status().raw(), 0);
    assert!(!m.features_accepted());
    assert_eq!(m.phase(), DevicePhase::Reset);
    assert!(!m.may_process_queues());
}

/// ST-R0-02 — FEATURES_OK without DRIVER.
#[test]
fn st_r0_02_features_ok_without_driver() {
    let mut m = DeviceStatusMachine::try_new().unwrap();
    let neg = make_neg(&m);
    write_ok(&mut m, ACKNOWLEDGE, &neg);
    let before = m.snapshot();
    let err = m
        .driver_write(
            DeviceStatus::from_raw(ACKNOWLEDGE | FEATURES_OK),
            Some(proof(&neg)),
        )
        .unwrap_err();
    assert!(matches!(
        err,
        StatusError::StepSkipped {
            required: StatusStep::Driver,
            attempted: StatusStep::FeaturesOk,
        } | StatusError::FeaturesOkPreconditions
    ));
    assert_eq!(m.snapshot(), before);
}

/// ST-R0-03 — DRIVER_OK without FEATURES_OK.
#[test]
fn st_r0_03_driver_ok_without_features_ok() {
    let mut m = DeviceStatusMachine::try_new().unwrap();
    let neg = make_neg(&m);
    write_ok(&mut m, ACKNOWLEDGE, &neg);
    write_ok(&mut m, ACKNOWLEDGE | DRIVER, &neg);
    let before = m.snapshot();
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
    assert_eq!(m.snapshot(), before);
}

/// ST-R0-04 — same-write FEATURES_OK | DRIVER_OK rejected.
#[test]
fn st_r0_04_features_ok_and_driver_ok_same_write() {
    let mut m = DeviceStatusMachine::try_new().unwrap();
    let neg = make_neg(&m);
    write_ok(&mut m, ACKNOWLEDGE, &neg);
    write_ok(&mut m, ACKNOWLEDGE | DRIVER, &neg);
    let before = m.snapshot();
    let err = m
        .driver_write(
            DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK | DRIVER_OK),
            Some(proof(&neg)),
        )
        .unwrap_err();
    assert!(
        matches!(
            err,
            StatusError::StepSkipped { .. } | StatusError::DriverOkPreconditions
        ),
        "unexpected: {err:?}"
    );
    assert_eq!(m.snapshot(), before);
}

/// ST-R0-05 — happy path sequential steps.
#[test]
fn st_r0_05_happy_path() {
    let mut m = DeviceStatusMachine::try_new().unwrap();
    let neg = make_neg(&m);
    write_ok(&mut m, ACKNOWLEDGE, &neg);
    write_ok(&mut m, ACKNOWLEDGE | DRIVER, &neg);
    write_ok(&mut m, ACKNOWLEDGE | DRIVER | FEATURES_OK, &neg);
    write_ok(&mut m, ACKNOWLEDGE | DRIVER | FEATURES_OK | DRIVER_OK, &neg);
    assert!(m.may_process_queues());
    assert!(m.accepted_negotiation().is_some());
    m.operational(proof(&neg)).unwrap();
}

/// ST-R0-06 — FAILED after progress blocks further progress.
#[test]
fn st_r0_06_failed_blocks() {
    let mut m = DeviceStatusMachine::try_new().unwrap();
    let neg = make_neg(&m);
    write_ok(&mut m, ACKNOWLEDGE, &neg);
    write_ok(&mut m, ACKNOWLEDGE | DRIVER, &neg);
    m.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FAILED), None)
        .unwrap();
    let before = m.snapshot();
    let err = m
        .driver_write(
            DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FAILED | FEATURES_OK),
            Some(proof(&neg)),
        )
        .unwrap_err();
    assert_eq!(err, StatusError::DeviceFailed);
    assert_eq!(m.snapshot(), before);
}

/// FEATURES_OK without proof is atomic.
#[test]
fn features_ok_without_proof_atomic() {
    let mut m = DeviceStatusMachine::try_new().unwrap();
    let neg = make_neg(&m);
    write_ok(&mut m, ACKNOWLEDGE, &neg);
    write_ok(&mut m, ACKNOWLEDGE | DRIVER, &neg);
    let before = m.snapshot();
    let err = m
        .driver_write(
            DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK),
            None,
        )
        .unwrap_err();
    assert_eq!(err, StatusError::FeaturesProofRequired);
    assert_eq!(m.snapshot(), before);
}
