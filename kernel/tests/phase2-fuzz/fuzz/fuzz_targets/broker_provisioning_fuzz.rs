//! libFuzzer target: fuzzed device ids -> DeviceBroker provisioning +
//! immediate revocation (exclusive-ownership surface).
//!
//! Retargeted port of the sealed sandbox harness
//! `veridian-device-broker-sandbox/crates/device-broker-fuzz/fuzz_targets/db1_broker_provisioning_fuzz.rs`
//! @ 143fb827235bb1b897205ffa5b93385bcb2f25f7 (bodies unchanged; imports
//! re-rooted). Provision-then-revoke exercises exclusivity without leaking
//! a session (the DriverSession Drop bomb must never fire).
#![no_main]
#![allow(dead_code)]

use libfuzzer_sys::fuzz_target;

use phase2_fuzz::platform::attributes::DeviceCapabilities;
use phase2_fuzz::platform::broker::{DeviceBroker, PlatformManifest};
use phase2_fuzz::platform::device_tree::{DeviceId, DeviceType, PlatformDevice};
use phase2_fuzz::platform::interrupt::{InterruptSource, PciBdf};

fuzz_target!(|data: &[u8]| {
    if data.len() < 4 {
        return;
    }

    let mut manifest = PlatformManifest::new();

    for chunk in data.as_chunks::<2>().0.iter().take(10) {
        let id_val = u16::from_le_bytes([chunk[0], chunk[1]]);
        let id = DeviceId::platform(0, id_val as u64);
        let bdf = PciBdf::new(0, 0, 0, 0).unwrap();
        let _ = manifest.register_device(PlatformDevice::new(
            id,
            DeviceType::Generic(0),
            DeviceCapabilities::from_bits(0),
            InterruptSource::PciMsi { bdf, message: 0 },
        ));
    }

    let mut broker = DeviceBroker::new(&manifest);

    for chunk in data.as_chunks::<2>().0.iter() {
        let id_val = u16::from_le_bytes([chunk[0], chunk[1]]);
        let id = DeviceId::platform(0, id_val as u64);

        // Provision, then immediately revoke: exercises exclusive provisioning
        // (double provisioning is rejected by the broker) without leaking a
        // session, which would trip the DriverSession Drop bomb.
        if let Ok(session) = broker.provision_device::<4>(id) {
            let _ = broker.revoke_device(session);
        }
    }
});
