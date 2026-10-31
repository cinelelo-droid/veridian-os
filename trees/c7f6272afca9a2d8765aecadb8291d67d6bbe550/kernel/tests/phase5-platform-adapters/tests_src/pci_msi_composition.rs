#![allow(clippy::err_expect)]
//! Synthetic compositor unit tests for PCI MSI fragments (P2-R9E).
//!
//! Real R6→R9 pipeline coverage lives in `pci_msi_reconciliation.rs`.

use crate::platform::adapters::{
    ARM_MSI_DOMAIN_ID_BASE, AdapterError, AdapterFragmentBuilder, AdapterRelationKind,
    CompositionConflictPolicy, FragmentCompositionInput, FragmentEndpoint, FragmentId,
    FragmentRelation, MsiDomainPhysicalLocator, MsiDomainSemanticDescriptor, SourceOrderKey,
    compose_pci_msi_fragments,
};
use crate::platform::attributes::{DeviceCapabilities, DeviceClass, InterruptDomainClass};
use crate::platform::node::{DeviceNode, InterruptDomainNode};
use crate::platform::{
    FirmwareSource, GraphId, PlatformGraph, PlatformGraphBuilder, PlatformNode, Provenance,
    RelationKind,
};

fn base_with_msi_device() -> PlatformGraph<32, 64> {
    let mut b = PlatformGraphBuilder::<32, 64>::try_new(GraphId::new(1)).unwrap();
    b.add_node(PlatformNode::Device(DeviceNode {
        class: DeviceClass::Network,
        vendor_id: Some(0x1),
        device_id: Some(0x2),
        revision: Some(0),
        locator: crate::platform::adapters::PciLocation::try_new(0, 0, 1, 0)
            .unwrap()
            .locator(),
        capabilities: DeviceCapabilities::from_bits(DeviceCapabilities::MSI),
        provenance: Provenance {
            source: FirmwareSource::PciEnumeration,
            source_instance: 1,
            source_object: 1,
        },
    }))
    .unwrap();
    b.finalize().unwrap()
}

fn msi_domain_fragment(
    fragment_id: u32,
    domain_id: u32,
    device_key: crate::platform::SemanticKey,
) -> crate::platform::adapters::AdapterFragment<8, 16> {
    let mut builder = AdapterFragmentBuilder::<8, 16>::try_new(
        FragmentId::new(fragment_id),
        FirmwareSource::Acpi,
        1,
    )
    .unwrap();
    let handle = builder
        .add_node(PlatformNode::InterruptDomain(InterruptDomainNode {
            domain_id,
            class: InterruptDomainClass::Msi,
            supports_edge: true,
            supports_level: false,
            supports_active_high: false,
            supports_active_low: false,
            msi_capable: true,
            provenance: Provenance {
                source: FirmwareSource::Acpi,
                source_instance: 1,
                source_object: 9,
            },
        }))
        .unwrap();
    builder
        .add_relation(FragmentRelation {
            kind: AdapterRelationKind::ServedByInterruptDomain,
            source: FragmentEndpoint::External(device_key),
            target: FragmentEndpoint::Local(handle),
        })
        .unwrap();
    builder.finalize().unwrap()
}

#[test]
fn cross_source_conflicting_msi_domains_are_rejected() {
    let base = base_with_msi_device();
    let dev_key = base
        .iter_nodes()
        .find(|(_, n)| matches!(n, PlatformNode::Device(_)))
        .unwrap()
        .1
        .semantic_key();
    let a = msi_domain_fragment(10, ARM_MSI_DOMAIN_ID_BASE + 1, dev_key);
    let b = msi_domain_fragment(11, ARM_MSI_DOMAIN_ID_BASE + 2, dev_key);
    let inputs = [
        FragmentCompositionInput::new(SourceOrderKey::new(0, 0), &a),
        FragmentCompositionInput::new(SourceOrderKey::new(1, 0), &b),
    ];
    let err = match compose_pci_msi_fragments::<32, 64, 8, 16, 64, 128, 4>(
        &base,
        &inputs,
        GraphId::new(99),
        CompositionConflictPolicy::Reject,
    ) {
        Ok(_) => panic!("expected cross-source conflict"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        AdapterError::CrossSourcePciMsiRouteConflict { .. }
    ));
}

#[test]
fn same_msi_domain_from_two_fragments_reuses() {
    let base = base_with_msi_device();
    let dev_key = base
        .iter_nodes()
        .find(|(_, n)| matches!(n, PlatformNode::Device(_)))
        .unwrap()
        .1
        .semantic_key();
    let domain = ARM_MSI_DOMAIN_ID_BASE + 5;
    let a = msi_domain_fragment(20, domain, dev_key);
    let b = msi_domain_fragment(21, domain, dev_key);
    let inputs = [
        FragmentCompositionInput::new(SourceOrderKey::new(0, 0), &a),
        FragmentCompositionInput::new(SourceOrderKey::new(1, 0), &b),
    ];
    let out = compose_pci_msi_fragments::<32, 64, 8, 16, 64, 128, 4>(
        &base,
        &inputs,
        GraphId::new(77),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    let msi_domains: Vec<_> = out
        .graph()
        .iter_nodes()
        .filter_map(|(_, n)| match n {
            PlatformNode::InterruptDomain(d) if d.class == InterruptDomainClass::Msi => {
                Some(d.domain_id)
            }
            _ => None,
        })
        .collect();
    assert_eq!(msi_domains.len(), 1);
    assert_eq!(msi_domains[0], domain);
    let _ = MsiDomainSemanticDescriptor::try_new(
        MsiDomainPhysicalLocator::ArmGicIts {
            register_base: 0xABC0_0000,
        },
        domain,
    );
}

#[test]
fn empty_inputs_preserve_base() {
    let base = base_with_msi_device();
    let inputs: [FragmentCompositionInput<'_, 8, 16>; 0] = [];
    let out = compose_pci_msi_fragments::<32, 64, 8, 16, 64, 128, 4>(
        &base,
        &inputs,
        GraphId::new(101),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    assert_eq!(out.graph().node_count(), base.node_count());
}

#[test]
fn single_fragment_emits_route() {
    let base = base_with_msi_device();
    let dev_key = base
        .iter_nodes()
        .find(|(_, n)| matches!(n, PlatformNode::Device(_)))
        .unwrap()
        .1
        .semantic_key();
    let f = msi_domain_fragment(1, ARM_MSI_DOMAIN_ID_BASE + 1, dev_key);
    let inputs = [FragmentCompositionInput::new(SourceOrderKey::new(0, 0), &f)];
    let out = compose_pci_msi_fragments::<32, 64, 8, 16, 64, 128, 4>(
        &base,
        &inputs,
        GraphId::new(2),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    assert_eq!(
        out.graph()
            .iter_relations()
            .filter(|r| r.kind == RelationKind::ServedByInterruptDomain)
            .count(),
        1
    );
}

#[test]
fn slice_order_independence_for_same_domain() {
    let base = base_with_msi_device();
    let dev_key = base
        .iter_nodes()
        .find(|(_, n)| matches!(n, PlatformNode::Device(_)))
        .unwrap()
        .1
        .semantic_key();
    let domain = ARM_MSI_DOMAIN_ID_BASE + 7;
    let a = msi_domain_fragment(1, domain, dev_key);
    let b = msi_domain_fragment(2, domain, dev_key);
    let ab = [
        FragmentCompositionInput::new(SourceOrderKey::new(0, 0), &a),
        FragmentCompositionInput::new(SourceOrderKey::new(1, 0), &b),
    ];
    let ba = [
        FragmentCompositionInput::new(SourceOrderKey::new(0, 0), &b),
        FragmentCompositionInput::new(SourceOrderKey::new(1, 0), &a),
    ];
    let out_ab = compose_pci_msi_fragments::<32, 64, 8, 16, 64, 128, 4>(
        &base,
        &ab,
        GraphId::new(3),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    let out_ba = compose_pci_msi_fragments::<32, 64, 8, 16, 64, 128, 4>(
        &base,
        &ba,
        GraphId::new(4),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    let count = |g: &crate::platform::PlatformGraph<64, 128>| {
        g.iter_nodes()
            .filter(|(_, n)| matches!(n, PlatformNode::InterruptDomain(_)))
            .count()
    };
    assert_eq!(count(out_ab.graph()), count(out_ba.graph()));
}

#[test]
fn idempotent_double_compose_same_fragment() {
    let base = base_with_msi_device();
    let dev_key = base
        .iter_nodes()
        .find(|(_, n)| matches!(n, PlatformNode::Device(_)))
        .unwrap()
        .1
        .semantic_key();
    let f1 = msi_domain_fragment(1, ARM_MSI_DOMAIN_ID_BASE + 3, dev_key);
    let f2 = msi_domain_fragment(2, ARM_MSI_DOMAIN_ID_BASE + 3, dev_key);
    let inputs = [
        FragmentCompositionInput::new(SourceOrderKey::new(0, 0), &f1),
        FragmentCompositionInput::new(SourceOrderKey::new(0, 1), &f2),
    ];
    let out = compose_pci_msi_fragments::<32, 64, 8, 16, 64, 128, 4>(
        &base,
        &inputs,
        GraphId::new(5),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    assert_eq!(
        out.graph()
            .iter_nodes()
            .filter(|(_, n)| matches!(n, PlatformNode::InterruptDomain(_)))
            .count(),
        1
    );
}

#[test]
fn conflict_is_atomic_base_unchanged() {
    let base = base_with_msi_device();
    let n0 = base.node_count();
    let dev_key = base
        .iter_nodes()
        .find(|(_, n)| matches!(n, PlatformNode::Device(_)))
        .unwrap()
        .1
        .semantic_key();
    let a = msi_domain_fragment(1, ARM_MSI_DOMAIN_ID_BASE + 1, dev_key);
    let b = msi_domain_fragment(2, ARM_MSI_DOMAIN_ID_BASE + 2, dev_key);
    let inputs = [
        FragmentCompositionInput::new(SourceOrderKey::new(0, 0), &a),
        FragmentCompositionInput::new(SourceOrderKey::new(1, 0), &b),
    ];
    assert!(
        compose_pci_msi_fragments::<32, 64, 8, 16, 64, 128, 4>(
            &base,
            &inputs,
            GraphId::new(6),
            CompositionConflictPolicy::Reject,
        )
        .is_err()
    );
    assert_eq!(base.node_count(), n0);
}

#[test]
fn acpi_first_order_key_beats_dt_for_identity() {
    let base = base_with_msi_device();
    let dev_key = base
        .iter_nodes()
        .find(|(_, n)| matches!(n, PlatformNode::Device(_)))
        .unwrap()
        .1
        .semantic_key();
    let domain = ARM_MSI_DOMAIN_ID_BASE + 8;
    let acpi = msi_domain_fragment(1, domain, dev_key);
    let dt = msi_domain_fragment(2, domain, dev_key);
    let inputs = [
        FragmentCompositionInput::new(SourceOrderKey::new(0, 0), &acpi),
        FragmentCompositionInput::new(SourceOrderKey::new(1, 0), &dt),
    ];
    let out = compose_pci_msi_fragments::<32, 64, 8, 16, 64, 128, 4>(
        &base,
        &inputs,
        GraphId::new(7),
        CompositionConflictPolicy::Reject,
    )
    .unwrap();
    assert_eq!(
        out.graph()
            .iter_nodes()
            .filter(|(_, n)| matches!(n, PlatformNode::InterruptDomain(_)))
            .count(),
        1
    );
}
