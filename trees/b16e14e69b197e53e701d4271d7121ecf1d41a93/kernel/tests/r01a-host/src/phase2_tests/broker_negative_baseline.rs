//! Negative baseline for linear typing enforcement.
//!
//! Port of device-broker-core @ 143fb827 `tests/negative_baseline.rs` (bodies
//! unchanged; imports re-rooted). Kept `#[ignore]`d for the sealed sandbox
//! reason: the test is *supposed to to fail* — its authentic abort output is
//! evidence (sandbox: evidence/DB-NEGATIVE-BASELINE.stderr sealed by
//! DB-FINAL-SEAL.sha256; Phase 2 equivalent captured at
//! kernel/logs/phase2/s6/DB-NEGATIVE-BASELINE-PHASE2.stderr). C-2 disposition
//! recorded in kernel/logs/phase2/TEST-ACCOUNTING.md.
//!
//! Run explicitly and capture:
//! ```text
//! cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml \
//!   broker_negative_baseline -- --ignored --exact \
//!   > kernel/logs/phase2/s6/DB-NEGATIVE-BASELINE-PHASE2.stderr 2>&1
//! ```

use crate::platform::attributes::DeviceCapabilities;
use crate::platform::broker::{DeviceBroker, PlatformManifest};
use crate::platform::device_tree::{DeviceId, DeviceType, PlatformDevice};
use crate::platform::interrupt::{InterruptSource, PciBdf};

#[test]
#[ignore = "intentionally panics: run with --ignored to capture the negative baseline"]
fn dropping_unrevoked_session_panics() {
    let mut manifest = PlatformManifest::new();
    let id = DeviceId::platform(0, 42);
    manifest
        .register_device(PlatformDevice::new(
            id,
            DeviceType::Generic(0),
            DeviceCapabilities::from_bits(0),
            InterruptSource::PciMsi {
                bdf: PciBdf::new(0, 0, 0, 0).unwrap(),
                message: 0,
            },
        ))
        .unwrap();

    let mut broker = DeviceBroker::new(&manifest);
    let session = broker.provision_device::<4>(id).expect("provision failed");

    // Deliberately leak the session: the Drop bomb must panic here.
    drop(session);
    unreachable!("the DriverSession Drop bomb should have panicked");
}
