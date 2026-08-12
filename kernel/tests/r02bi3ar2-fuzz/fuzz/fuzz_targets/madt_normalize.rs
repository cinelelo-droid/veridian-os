//! libFuzzer target: MADT bytes -> parse -> normalize -> select -> freeze_with_cardinality.
//!
//! Mirrors `r02bi1_freeze_topology` (kernel/src/main.rs:493): parse the raw
//! MADT table, normalize it against a BSP APIC id, translate the normalized
//! CPUs into a `NormalizedMadtTopology`, run `select_bootstrap_topology`, then
//! `FrozenCpuTopology::freeze_with_cardinality`. Production sources are included
//! by path from the model crate — no rewritten copy.
//!
//! The BSP APIC id is input-derived (first 4 LE bytes of the input, zero-padded)
//! rather than read from CPUID as in production. This is strictly broader than
//! the single host value and documented in FUZZ-STATS.md; it widens fail-closed
//! coverage of the normalize/select/freeze surface without changing any logic.
//!
//! Every successful freeze is checked against fail-closed invariants:
//!   - the frozen set is non-empty;
//!   - its cardinality respects the boot-candidate bound and MAX_CPUS;
//!   - the selected mask is non-zero;
//!   - a singleton freeze is BSP-only;
//!   - mask/index/identity are mutually consistent.
//! Any Err from parse/normalize/push/select/freeze is a legal fail-closed
//! outcome and is not treated as a crash.
#![no_main]

use libfuzzer_sys::fuzz_target;
use r02bi3ar2_fuzz::acpi_madt as madt;
use r02bi3ar2_fuzz::arch::x86_64::smp_bootstrap_model as model;

fuzz_target!(|data: &[u8]| {
    // Input-derived BSP APIC id (first up-to-4 bytes, LE, zero-padded).
    let (head, body) = data.split_at(data.len().min(4));
    let mut id = [0u8; 4];
    id[..head.len()].copy_from_slice(head);
    let bsp = u32::from_le_bytes(id);

    let Ok(parsed) = madt::parse(body) else { return };
    let Ok(topo) = madt::normalize(&parsed, bsp) else { return };

    let mut input = model::NormalizedMadtTopology::valid();
    for cpu in &topo.cpus {
        let kind = match cpu.interface {
            madt::ApicInterface::XApic => model::MadtCpuKind::LocalApic,
            madt::ApicInterface::X2Apic => model::MadtCpuKind::LocalX2Apic,
        };
        let availability = match cpu.availability {
            madt::CpuAvailability::Enabled => model::MadtCpuAvailability::Enabled,
            madt::CpuAvailability::OnlineCapable => model::MadtCpuAvailability::OnlineCapableOnly,
            madt::CpuAvailability::Disabled => model::MadtCpuAvailability::Disabled,
            madt::CpuAvailability::Inconsistent => model::MadtCpuAvailability::Inconsistent,
        };
        if input
            .push(model::NormalizedMadtCpu {
                firmware_uid: cpu.firmware_uid,
                apic_id: cpu.apic_id,
                kind,
                availability,
            })
            .is_err()
        {
            return; // bounded overflow path; legal fail-closed
        }
    }

    let plan = model::select_bootstrap_topology(
        Some(&input),
        bsp,
        model::CurrentApicMode::XApic,
        model::MAX_CPUS,
        1,
    );
    if let Ok(frozen) = model::FrozenCpuTopology::freeze_with_cardinality(&plan, topo.boot_candidate_count) {
        // Fail-closed invariants on every successful freeze.
        assert!(frozen.selected_count() >= 1, "empty freeze");
        assert!(
            frozen.selected_count() as usize
                <= core::cmp::min(topo.boot_candidate_count, model::MAX_CPUS),
            "cardinality violated"
        );
        assert_ne!(frozen.selected_mask().bits(), 0, "zero mask");
        if frozen.selected_count() == 1 {
            assert!(frozen.is_bsp_only(), "non-BSP singleton");
        }
        for i in 0..frozen.selected_count() {
            let l = model::LogicalCpuId::try_new(i).unwrap();
            assert!(frozen.is_selected(l), "mask/index inconsistency");
            let idn = frozen.identity(l).unwrap();
            assert_eq!(idn.logical_id, l, "identity mismatch");
        }
    }
    // Any Err above is a legal fail-closed outcome, not a crash.
});