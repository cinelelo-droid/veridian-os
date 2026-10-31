//! Explicit multi-unit inventory and per-unit completion tests over the
//! production `iommu::invalidation` module.

use crate::iommu_contract::error::IommuBackendKind::{AmdVi, IntelVtd};
use crate::iommu_contract::error::IommuError;
use crate::iommu_contract::invalidation::{
    FlushUnitOutcome, UnitInventoryEntry, build_inventory, run_invalidation,
};

fn unit(
    index: usize,
    backend: crate::iommu_contract::error::IommuBackendKind,
    enabled: bool,
) -> UnitInventoryEntry {
    UnitInventoryEntry {
        unit_index: index,
        backend,
        segment: 0,
        register_base: 0xfed0_0000 + index as u64 * 0x1000,
        translation_enabled: enabled,
    }
}

#[test]
fn inventory_filters_disabled_and_foreign_backend_units() {
    let entries = [
        unit(0, IntelVtd, true),
        unit(1, IntelVtd, false),
        unit(2, AmdVi, true),
        unit(3, AmdVi, true),
    ];
    let intel = build_inventory(&entries, Some(IntelVtd)).expect("intel inventory");
    assert_eq!(intel.len(), 1);
    assert_eq!(intel[0].unit_index, 0);

    let amd = build_inventory(&entries, Some(AmdVi)).expect("amd inventory");
    assert_eq!(amd.len(), 2);
    assert_eq!(amd[0].unit_index, 2);
    assert_eq!(amd[1].unit_index, 3);

    let global = build_inventory(&entries, None).expect("global inventory");
    assert_eq!(global.len(), 3, "disabled unit is never a target");
}

#[test]
fn inventory_capacity_is_bounded() {
    let entries: Vec<UnitInventoryEntry> = (0..9).map(|i| unit(i, IntelVtd, true)).collect();
    assert_eq!(
        build_inventory(&entries, Some(IntelVtd)),
        Err(IommuError::CapacityFull)
    );
}

#[test]
fn invalidation_visits_every_target_and_never_hides_partial_failure() {
    let targets = build_inventory(
        &[
            unit(0, IntelVtd, true),
            unit(1, AmdVi, true),
            unit(2, IntelVtd, true),
            unit(3, AmdVi, true),
        ],
        None,
    )
    .expect("inventory");
    let mut calls = Vec::new();
    let report = run_invalidation(&targets, |target| {
        calls.push(target.unit_index);
        match target.unit_index {
            1 => Err(IommuError::HardwareTimeout),
            2 => Err(IommuError::InvalidationProtocolError),
            _ => Ok(()),
        }
    });
    assert_eq!(calls, vec![0, 1, 2, 3], "all units visited, no early exit");
    assert_eq!(report.targets(), 4);
    assert_eq!(report.confirmed_units(), 2);
    assert_eq!(report.failed_units(), 2);
    assert_eq!(report.timeouts(), 1);
    assert_eq!(report.protocol_errors(), 1);
    assert!(!report.is_complete());
    assert_eq!(report.error(), Some(IommuError::InvalidationProtocolError));
    assert_eq!(
        report.result(0).map(|result| result.outcome),
        Some(FlushUnitOutcome::Confirmed)
    );
    assert_eq!(
        report.result(1).map(|result| result.outcome),
        Some(FlushUnitOutcome::Timeout)
    );
}

#[test]
fn invalidation_distinguishes_timeout_from_incomplete_and_empty() {
    let targets = build_inventory(&[unit(0, AmdVi, true), unit(1, AmdVi, true)], Some(AmdVi))
        .expect("inventory");
    let all_timeout = run_invalidation(&targets, |_| Err(IommuError::HardwareTimeout));
    assert_eq!(all_timeout.error(), Some(IommuError::InvalidationTimeout));
    assert_eq!(all_timeout.timeouts(), 2);

    let partial = run_invalidation(&targets, |target| {
        if target.unit_index == 0 {
            Err(IommuError::HardwareTimeout)
        } else {
            Ok(())
        }
    });
    assert_eq!(partial.error(), Some(IommuError::InvalidationIncomplete));
    assert!(!partial.is_complete());

    let none = run_invalidation(&[], |_| Ok(()));
    assert_eq!(none.error(), Some(IommuError::InvalidationTargetMissing));
}

#[test]
fn duplicate_delayed_completion_is_a_protocol_error_not_success() {
    let targets = build_inventory(&[unit(0, AmdVi, true)], Some(AmdVi)).expect("inventory");
    let report = run_invalidation(&targets, |_| Err(IommuError::InvalidationProtocolError));
    assert_eq!(report.confirmed_units(), 0);
    assert_eq!(report.protocol_errors(), 1);
    assert_eq!(report.error(), Some(IommuError::InvalidationProtocolError));
}

#[test]
fn failures_on_first_middle_and_last_units_all_visit_the_whole_inventory() {
    for fail_at in [0usize, 3, 6] {
        let entries: Vec<UnitInventoryEntry> = (0..7).map(|i| unit(i, IntelVtd, true)).collect();
        let targets = build_inventory(&entries, Some(IntelVtd)).expect("inventory");
        let mut calls = Vec::new();
        let report = run_invalidation(&targets, |target| {
            calls.push(target.unit_index);
            if target.unit_index == fail_at {
                Err(IommuError::HardwareTimeout)
            } else {
                Ok(())
            }
        });
        assert_eq!(calls, (0..7).collect::<Vec<_>>());
        assert_eq!(report.confirmed_units(), 6);
        assert_eq!(report.failed_units(), 1);
        assert_eq!(report.error(), Some(IommuError::InvalidationIncomplete));
    }
}
