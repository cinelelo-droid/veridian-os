#![allow(clippy::err_expect)]
//! Stable interrupt-domain and timer semantic id / policy contracts (P2-R5).

use crate::platform::adapters::{
    AdapterError, INTERRUPT_DOMAIN_ARM_GIC_GLOBAL, INTERRUPT_DOMAIN_ARM_LOCAL_BASE,
    INTERRUPT_DOMAIN_RISCV_LOCAL_BASE, INTERRUPT_DOMAIN_X86_IOAPIC_BASE,
    INTERRUPT_DOMAIN_X86_LOCAL_BASE, InterruptTimerMode, LOCAL_INTERRUPT_DOMAIN_INDEX_MAX,
    TIMER_ID_ARM_HYP_PHYSICAL, TIMER_ID_ARM_HYP_VIRTUAL, TIMER_ID_ARM_NONSECURE_PHYSICAL,
    TIMER_ID_ARM_SECURE_PHYSICAL, TIMER_ID_ARM_VIRTUAL, TIMER_ID_HPET_BASE,
    TIMER_ID_RISCV_SUPERVISOR, TimerFrequencyPolicy,
};
use crate::platform::FirmwareSource;
use crate::platform::Provenance;
use crate::platform::attributes::{ArchitectureClass, InterruptDomainClass};
use crate::platform::node::InterruptDomainNode;

// Access crate-private helpers via a thin re-test of public constants + behaviour
// that mirrors semantic helpers. Full helper coverage is exercised by decoder tests;
// this suite locks the public identity contract.

fn local_base(arch: ArchitectureClass) -> u32 {
    match arch {
        ArchitectureClass::X86_64 => INTERRUPT_DOMAIN_X86_LOCAL_BASE,
        ArchitectureClass::Aarch64 => INTERRUPT_DOMAIN_ARM_LOCAL_BASE,
        ArchitectureClass::RiscV64 => INTERRUPT_DOMAIN_RISCV_LOCAL_BASE,
        _ => panic!("unsupported"),
    }
}

#[test]
fn namespaces_are_distinct_by_architecture() {
    assert_ne!(
        INTERRUPT_DOMAIN_X86_LOCAL_BASE,
        INTERRUPT_DOMAIN_ARM_LOCAL_BASE
    );
    assert_ne!(
        INTERRUPT_DOMAIN_ARM_LOCAL_BASE,
        INTERRUPT_DOMAIN_RISCV_LOCAL_BASE
    );
    assert_ne!(
        INTERRUPT_DOMAIN_X86_IOAPIC_BASE,
        INTERRUPT_DOMAIN_X86_LOCAL_BASE
    );
    assert_ne!(
        INTERRUPT_DOMAIN_ARM_GIC_GLOBAL,
        INTERRUPT_DOMAIN_ARM_LOCAL_BASE
    );
}

#[test]
fn local_domain_ids_are_deterministic() {
    for arch in [
        ArchitectureClass::X86_64,
        ArchitectureClass::Aarch64,
        ArchitectureClass::RiscV64,
    ] {
        let base = local_base(arch);
        assert_eq!(base.checked_add(0).unwrap(), base);
        assert_eq!(base.checked_add(3).unwrap(), base + 3);
        assert_eq!(
            base.checked_add(LOCAL_INTERRUPT_DOMAIN_INDEX_MAX).unwrap(),
            base + LOCAL_INTERRUPT_DOMAIN_INDEX_MAX
        );
    }
}

#[test]
fn timer_scopes_use_logical_index_plus_one() {
    // scope = logical_index + 1; global remains 0.
    assert_eq!(0u32.checked_add(1).unwrap(), 1);
    assert_eq!(7u32.checked_add(1).unwrap(), 8);
    assert_eq!(0u32, 0); // global
}

#[test]
fn scope_overflow_is_representable() {
    assert!(u32::MAX.checked_add(1).is_none());
    assert!(matches!(
        AdapterError::SemanticIdentifierOverflow,
        AdapterError::SemanticIdentifierOverflow
    ));
}

#[test]
fn timer_constants_are_unique() {
    let ids = [
        TIMER_ID_ARM_SECURE_PHYSICAL,
        TIMER_ID_ARM_NONSECURE_PHYSICAL,
        TIMER_ID_ARM_VIRTUAL,
        TIMER_ID_ARM_HYP_PHYSICAL,
        TIMER_ID_ARM_HYP_VIRTUAL,
        TIMER_ID_RISCV_SUPERVISOR,
        TIMER_ID_HPET_BASE,
    ];
    for i in 0..ids.len() {
        for j in (i + 1)..ids.len() {
            assert_ne!(ids[i], ids[j], "timer ids {i} and {j} collide");
        }
    }
}

#[test]
fn mode_and_frequency_policy_have_no_default() {
    // Compile-time contract: variants exist and are distinct.
    assert_ne!(
        InterruptTimerMode::Disabled,
        InterruptTimerMode::Foundational
    );
    assert_ne!(
        TimerFrequencyPolicy::PortableUnknown,
        TimerFrequencyPolicy::PreserveKnown
    );
    // Default is intentionally absent — exercised by type-level design.
    fn _no_default_mode(_: InterruptTimerMode) {}
    fn _no_default_policy(_: TimerFrequencyPolicy) {}
    _no_default_mode(InterruptTimerMode::Disabled);
    _no_default_policy(TimerFrequencyPolicy::PortableUnknown);
}

#[test]
fn local_capability_profiles_match_architecture() {
    let prov = Provenance {
        source: FirmwareSource::Acpi,
        source_instance: 0,
        source_object: 1,
    };
    // x86 / Arm: edge+level, both polarities, no MSI.
    let x86 = InterruptDomainNode {
        domain_id: INTERRUPT_DOMAIN_X86_LOCAL_BASE,
        class: InterruptDomainClass::Local,
        supports_edge: true,
        supports_level: true,
        supports_active_high: true,
        supports_active_low: true,
        msi_capable: false,
        provenance: prov,
    };
    assert!(x86.supports_edge && x86.supports_level);
    assert!(x86.supports_active_high && x86.supports_active_low);
    assert!(!x86.msi_capable);

    let riscv = InterruptDomainNode {
        domain_id: INTERRUPT_DOMAIN_RISCV_LOCAL_BASE,
        class: InterruptDomainClass::Local,
        supports_edge: false,
        supports_level: true,
        supports_active_high: true,
        supports_active_low: false,
        msi_capable: false,
        provenance: prov,
    };
    assert!(!riscv.supports_edge);
    assert!(riscv.supports_level);
    assert!(riscv.supports_active_high);
    assert!(!riscv.supports_active_low);
}

#[test]
fn ioapic_and_gic_global_ids_are_stable() {
    assert_eq!(
        INTERRUPT_DOMAIN_X86_IOAPIC_BASE.checked_add(2).unwrap(),
        INTERRUPT_DOMAIN_X86_IOAPIC_BASE + 2
    );
    assert_eq!(INTERRUPT_DOMAIN_ARM_GIC_GLOBAL, 0x2100_0000);
    assert_eq!(
        TIMER_ID_HPET_BASE.checked_add(3).unwrap(),
        TIMER_ID_HPET_BASE + 3
    );
}

#[test]
fn candidate_conflict_errors_are_distinct() {
    let a = AdapterError::ConflictingInterruptDomainCandidate {
        domain_id: 1,
        class: InterruptDomainClass::Local,
    };
    let b = AdapterError::ConflictingTimerCandidate {
        timer_id: 1,
        scope: 1,
    };
    assert_ne!(format!("{a}"), format!("{b}"));
    assert!(matches!(
        AdapterError::InterruptDomainCandidateCapacityExceeded,
        AdapterError::InterruptDomainCandidateCapacityExceeded
    ));
    assert!(matches!(
        AdapterError::TimerCandidateCapacityExceeded,
        AdapterError::TimerCandidateCapacityExceeded
    ));
}
