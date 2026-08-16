//! libFuzzer target: fuzzed op sequences over the full broker lifecycle
//! (provision / bind / activate / revoke / faulty-activation rollback).
//!
//! Retargeted port of the sealed sandbox harness
//! `veridian-device-broker-sandbox/crates/device-broker-fuzz/fuzz_targets/db2_lifecycle_fuzz.rs`
//! @ 143fb827235bb1b897205ffa5b93385bcb2f25f7 (body unchanged; imports
//! re-rooted). Every session handed back in an error tuple is explicitly
//! revoked — the DriverSession Drop bomb must never fire.
#![no_main]
#![allow(dead_code)]

use libfuzzer_sys::fuzz_target;

use phase2_fuzz::platform::attributes::DeviceCapabilities;
use phase2_fuzz::platform::broker::{
    ActiveState, BrokerError, DeviceBroker, DriverInstance, DriverSession, PlatformManifest,
    ResourceBundle,
};
use phase2_fuzz::platform::device_tree::{DeviceId, DeviceType, PlatformDevice};
use phase2_fuzz::platform::interrupt::{InterruptSource, PciBdf};

struct DummyDriver;

impl<const MAX_RANGES: usize> DriverInstance<MAX_RANGES> for DummyDriver {
    fn activate(&mut self, _bundle: &mut ResourceBundle<MAX_RANGES>) -> Result<(), BrokerError> {
        Ok(())
    }
}

struct FaultyDriver;

impl<const MAX_RANGES: usize> DriverInstance<MAX_RANGES> for FaultyDriver {
    fn activate(&mut self, _bundle: &mut ResourceBundle<MAX_RANGES>) -> Result<(), BrokerError> {
        Err(BrokerError::DriverActivationFailed)
    }
}

fuzz_target!(|data: &[u8]| {
    if data.len() < 10 {
        return;
    }

    let mut manifest = PlatformManifest::new();
    let num_devices = (data[0] as usize % 10) + 1;
    let mut dev_ids = vec![];

    for i in 0..num_devices {
        let id_val = u16::from_le_bytes([
            data[1 + (i % (data.len() - 1))],
            data[2 + (i % (data.len() - 2))],
        ]);
        let id = DeviceId::platform(0, id_val as u64);
        let bdf = PciBdf::new(0, 0, 0, 0).unwrap();
        let _ = manifest.register_device(PlatformDevice::new(
            id,
            DeviceType::Generic(0),
            DeviceCapabilities::from_bits(0),
            InterruptSource::PciMsi { bdf, message: 0 },
        ));
        dev_ids.push(id);
    }

    let mut broker = DeviceBroker::new(&manifest);

    // Track active sessions for revocation. Every session handed back by the
    // broker in an error tuple is also explicitly revoked, so no session is
    // ever silently dropped (the DriverSession Drop bomb must not fire).
    let mut active_sessions: Vec<DriverSession<4, ActiveState, DummyDriver>> = Vec::new();

    let mut data_idx = 3;
    while data_idx < data.len() {
        let op = data[data_idx] % 5;
        data_idx += 1;
        if dev_ids.is_empty() {
            break;
        }

        let id = dev_ids[(data[data_idx - 1] as usize) % dev_ids.len()];

        match op {
            0 => {
                // Provision, then immediately revoke.
                if let Ok(sess) = broker.provision_device::<4>(id) {
                    let _ = broker.revoke_device(sess);
                }
            }
            1 => {
                // Provision + Bind, then revoke.
                if let Ok(prov_sess) = broker.provision_device::<4>(id) {
                    match broker.bind_driver(prov_sess, DummyDriver) {
                        Ok(bound_sess) => {
                            let _ = broker.revoke_device(bound_sess);
                        }
                        Err((_e, prov_sess)) => {
                            let _ = broker.revoke_device(prov_sess);
                        }
                    }
                }
            }
            2 => {
                // Provision + Bind + Activate -> Active, held for later revocation.
                if let Ok(prov_sess) = broker.provision_device::<4>(id) {
                    match broker.bind_driver(prov_sess, DummyDriver) {
                        Ok(bound_sess) => match broker.activate_device(bound_sess) {
                            Ok(active_sess) => active_sessions.push(active_sess),
                            Err((_e, bound_sess)) => {
                                let _ = broker.revoke_device(bound_sess);
                            }
                        },
                        Err((_e, prov_sess)) => {
                            let _ = broker.revoke_device(prov_sess);
                        }
                    }
                }
            }
            3 => {
                // Revoke a held active session.
                if !active_sessions.is_empty() {
                    let idx = (data[data_idx - 1] as usize) % active_sessions.len();
                    let sess = active_sessions.remove(idx);
                    let _ = broker.revoke_device(sess);
                }
            }
            4 => {
                // Provision + Bind + Activate with FaultyDriver: activation must
                // fail and the failed session must be rolled back via revoke.
                if let Ok(prov_sess) = broker.provision_device::<4>(id) {
                    match broker.bind_driver(prov_sess, FaultyDriver) {
                        Ok(bound_sess) => match broker.activate_device(bound_sess) {
                            Ok(active_sess) => {
                                let _ = broker.revoke_device(active_sess);
                            }
                            Err((_e, bound_sess)) => {
                                let _ = broker.revoke_device(bound_sess);
                            }
                        },
                        Err((_e, prov_sess)) => {
                            let _ = broker.revoke_device(prov_sess);
                        }
                    }
                }
            }
            _ => {},
        }
    }

    // Roll back every remaining active session before drop.
    for sess in active_sessions {
        let _ = broker.revoke_device(sess);
    }
});
