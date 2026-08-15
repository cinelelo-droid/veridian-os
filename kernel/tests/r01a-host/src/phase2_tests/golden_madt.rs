//! S7 — golden + negative tests: real ACPI/MADT → PlatformManifest wiring
//! (kernel/src/platform/wiring.rs, included by #[path] so these tests run the
//! production freeze code, not a copy).
//!
//! Golden vectors = sealed Phase 1 WS4-CANON-1 topology masks:
//! smp1 → 0x1, smp2 → 0x3, smp4 → 0xf (verdict s05-spotcheck-markers), with
//! QEMU q35 apic id sets {0} / {0,1} / {0,1,2,3} and BSP apic 0.

use crate::acpi::madt::{ApicInterface, CpuAvailability, CpuDescriptor, PlatformTopology};
use crate::platform::wiring::{freeze_from_madt, Phase2PlatformState, PHASE2_STATE};

fn topology(cpus: &[(u32, bool)]) -> PlatformTopology {
    let mut t = PlatformTopology {
        local_apic_address: 0xFEE0_0000,
        cpus: heapless_vec(),
        io_apics: heapless_vec(),
        interrupt_overrides: heapless_vec(),
        nmis: heapless_vec(),
        discovered_cpu_count: cpus.len(),
        boot_candidate_count: cpus.len(),
        selected_cpu_count: cpus.len(),
        unknown_entry_count: 0,
    };
    for (i, (apic_id, enabled)) in cpus.iter().enumerate() {
        let availability = if *enabled {
            CpuAvailability::Enabled
        } else {
            CpuAvailability::Disabled
        };
        t.cpus
            .push(CpuDescriptor {
                logical_id: Some(i as u8),
                firmware_uid: i as u32,
                apic_id: *apic_id,
                interface: ApicInterface::XApic,
                availability,
                is_bsp: i == 0,
                selected: *enabled,
            })
            .unwrap();
    }
    t
}

fn heapless_vec<T, const N: usize>() -> heapless::Vec<T, N> {
    heapless::Vec::new()
}

fn ok(t: &PlatformTopology) -> Phase2PlatformState {
    match freeze_from_madt(t) {
        Ok(state) => state,
        Err(e) => panic!("freeze_from_madt failed unexpectedly: {:?}", e),
    }
}

#[test]
fn golden_smp1_mask_0x1() {
    let state = ok(&topology(&[(0, true)]));
    assert_eq!(state.cpu_count, 1);
    assert_eq!(state.cpu_apic_ids[0], 0);
    assert_eq!(state.online_mask(), 0x1);
}

#[test]
fn golden_smp2_mask_0x3() {
    let state = ok(&topology(&[(0, true), (1, true)]));
    assert_eq!(state.cpu_count, 2);
    assert_eq!(state.cpu_apic_ids[0], 0);
    assert_eq!(state.cpu_apic_ids[1], 1);
    assert_eq!(state.online_mask(), 0x3);
}

#[test]
fn golden_smp4_mask_0xf() {
    let state = ok(&topology(&[(0, true), (1, true), (2, true), (3, true)]));
    assert_eq!(state.cpu_count, 4);
    for (i, expected) in [0u32, 1, 2, 3].iter().enumerate() {
        assert_eq!(state.cpu_apic_ids[i], *expected);
    }
    assert_eq!(state.online_mask(), 0xf);
}

#[test]
fn golden_manifest_cpu_nodes_match_madt() {
    let state = ok(&topology(&[(0, true), (2, true)]));
    let mut cpu_nodes = 0;
    for node in state.manifest.iter_nodes() {
        if matches!(
            node,
            crate::platform::canonical::CanonicalNode::Cpu { .. }
        ) {
            cpu_nodes += 1;
        }
    }
    assert_eq!(cpu_nodes, 2);
}

#[test]
fn golden_deterministic_rederivation() {
    let t = topology(&[(0, true), (1, true), (2, true), (3, true)]);
    let a = ok(&t);
    let b = ok(&t);
    assert!(a.manifest.semantically_eq(&b.manifest));
    assert_eq!(a.online_mask(), b.online_mask());
}

#[test]
fn golden_ioapic_becomes_broker_device() {
    let mut t = topology(&[(0, true), (1, true)]);
    t.io_apics
        .push(crate::acpi::madt::IoApicDescriptor {
            id: 0,
            address: 0xFEC0_0000,
            gsi_base: 0,
        })
        .unwrap();
    let state = ok(&t);
    assert_eq!(state.device_tree.devices().count(), 1);
}

// ---- negative vectors (PC-6 4.3): construction fails closed ----

#[test]
fn negative_no_cpu_entries_rejected() {
    let err = match freeze_from_madt(&topology(&[])) {
        Ok(_) => panic!("empty MADT must be rejected"),
        Err(e) => e,
    };
    assert_eq!(err, crate::platform::error::PlatformError::InvalidProperty);
}

#[test]
fn negative_duplicate_apic_ids_rejected() {
    let err = match freeze_from_madt(&topology(&[(0, true), (0, true)])) {
        Ok(_) => panic!("duplicate apic ids must be rejected"),
        Err(e) => e,
    };
    assert_eq!(err, crate::platform::error::PlatformError::DuplicateNode);
}

#[test]
fn negative_missing_bsp_rejected() {
    let mut t = topology(&[(0, true), (1, true)]);
    for cpu in t.cpus.iter_mut() {
        cpu.is_bsp = false;
    }
    match freeze_from_madt(&t) {
        Ok(_) => panic!("missing BSP must be rejected"),
        Err(e) => assert_eq!(e, crate::platform::error::PlatformError::InvalidProperty),
    }
}

#[test]
fn negative_double_bsp_rejected() {
    let mut t = topology(&[(0, true), (1, true)]);
    for cpu in t.cpus.iter_mut() {
        cpu.is_bsp = true;
    }
    match freeze_from_madt(&t) {
        Ok(_) => panic!("double BSP must be rejected"),
        Err(_) => {}
    }
}

#[test]
fn negative_disabled_cpus_excluded_from_mask() {
    let state = ok(&topology(&[(0, true), (1, false)]));
    assert_eq!(state.cpu_count, 2);
    assert_eq!(state.online_mask(), 0x1);
}

#[test]
fn install_is_one_shot() {
    {
        let mut guard = PHASE2_STATE.lock();
        *guard = None; // reset for test isolation
    }
    let a = ok(&topology(&[(0, true)]));
    assert!(crate::platform::wiring::install(a));
    let b = ok(&topology(&[(0, true), (1, true)]));
    assert!(!crate::platform::wiring::install(b)); // second install rejected
    {
        let mut guard = PHASE2_STATE.lock();
        *guard = None; // leave clean for other tests
    }
}
