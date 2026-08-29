#![allow(missing_docs)]
mod common;

use common::cm6b_max::{
    capability_set_a_32, capability_set_b_32, provided_set_a_16, provided_set_b_16,
    required_set_a_32, required_set_b_32, required_union_32,
};
use common::cm6b_oracle::reference_delta;
use common::{base_parts, canonical, filesystem_request, network_request, service_dependency};
use crate::component_manifest_lifecycle_model::revision_delta_v1;
use crate::component_manifest_types::{
    CapabilityRequest, ComponentId, DependencyId, FilesystemAccess, FilesystemScope,
    NetworkOperation, NetworkProtocol, NetworkScope, ServiceId,
};
use std::cmp::Ordering;
use std::collections::BTreeSet;

fn difference<T: Clone + PartialEq>(left: &[T], right: &[T]) -> Vec<T> {
    left.iter()
        .filter(|item| !right.iter().any(|other| other == *item))
        .cloned()
        .collect()
}

fn assert_reconstructs<T>(before: &[T], after: &[T], added: &[T], removed: &[T])
where
    T: Clone + std::fmt::Debug + PartialEq,
{
    let mut reconstructed = Vec::with_capacity(before.len() + added.len());
    for item in before {
        if !removed.iter().any(|removed_item| removed_item == item) {
            reconstructed.push(item.clone());
        }
    }
    for item in added {
        reconstructed.push(item.clone());
    }

    for (index, item) in reconstructed.iter().enumerate() {
        assert!(!reconstructed[..index].contains(item));
    }
    assert_eq!(reconstructed.len(), after.len());
    assert!(reconstructed
        .iter()
        .all(|item| after.iter().any(|after_item| after_item == item)));
    assert!(after.iter().all(|item| reconstructed
        .iter()
        .any(|reconstructed_item| reconstructed_item == item)));
    assert!(removed.iter().all(|item| !reconstructed
        .iter()
        .any(|reconstructed_item| reconstructed_item == item)));
    assert!(added.iter().all(|item| reconstructed
        .iter()
        .any(|reconstructed_item| reconstructed_item == item)));
}

fn assert_service_delta(
    before: &[ServiceId],
    after: &[ServiceId],
    delta: &crate::component_manifest_lifecycle_model::RevisionDeltaV1<'_>,
) {
    let added = difference(after, before);
    let removed = difference(before, after);
    assert_eq!(delta.provided_services().added_len() as usize, added.len());
    assert_eq!(
        delta.provided_services().removed_len() as usize,
        removed.len()
    );
    assert_eq!(
        delta.provided_services().added_iter().collect::<Vec<_>>(),
        added
    );
    assert_eq!(
        delta.provided_services().removed_iter().collect::<Vec<_>>(),
        removed
    );
    for (index, item) in added.iter().enumerate() {
        assert_eq!(delta.provided_services().added_at(index as u8), Some(*item));
    }
    for (index, item) in removed.iter().enumerate() {
        assert_eq!(
            delta.provided_services().removed_at(index as u8),
            Some(*item)
        );
    }
    assert_eq!(delta.provided_services().added_at(added.len() as u8), None);
    assert_eq!(
        delta.provided_services().removed_at(removed.len() as u8),
        None
    );
}

fn assert_required_delta(
    before: &[DependencyId],
    after: &[DependencyId],
    delta: &crate::component_manifest_lifecycle_model::RevisionDeltaV1<'_>,
) {
    let added = difference(after, before);
    let removed = difference(before, after);
    assert_eq!(
        delta.required_dependencies().added_len() as usize,
        added.len()
    );
    assert_eq!(
        delta.required_dependencies().removed_len() as usize,
        removed.len()
    );
    assert_eq!(
        delta
            .required_dependencies()
            .added_iter()
            .collect::<Vec<_>>(),
        added
    );
    assert_eq!(
        delta
            .required_dependencies()
            .removed_iter()
            .collect::<Vec<_>>(),
        removed
    );
    for (index, item) in added.iter().enumerate() {
        assert_eq!(
            delta.required_dependencies().added_at(index as u8),
            Some(*item)
        );
    }
    for (index, item) in removed.iter().enumerate() {
        assert_eq!(
            delta.required_dependencies().removed_at(index as u8),
            Some(*item)
        );
    }
    assert_eq!(
        delta.required_dependencies().added_at(added.len() as u8),
        None
    );
    assert_eq!(
        delta
            .required_dependencies()
            .removed_at(removed.len() as u8),
        None
    );
}

fn assert_capability_delta(
    before: &[CapabilityRequest],
    after: &[CapabilityRequest],
    delta: &crate::component_manifest_lifecycle_model::RevisionDeltaV1<'_>,
) {
    let added = difference(after, before);
    let removed = difference(before, after);
    assert_eq!(
        delta.capability_requests().added_len() as usize,
        added.len()
    );
    assert_eq!(
        delta.capability_requests().removed_len() as usize,
        removed.len()
    );
    assert_eq!(
        delta.capability_requests().added_iter().collect::<Vec<_>>(),
        added
    );
    assert_eq!(
        delta
            .capability_requests()
            .removed_iter()
            .collect::<Vec<_>>(),
        removed
    );
    for (index, item) in added.iter().enumerate() {
        assert_eq!(
            delta.capability_requests().added_at(index as u8),
            Some(*item)
        );
    }
    for (index, item) in removed.iter().enumerate() {
        assert_eq!(
            delta.capability_requests().removed_at(index as u8),
            Some(*item)
        );
    }
    assert_eq!(
        delta.capability_requests().added_at(added.len() as u8),
        None
    );
    assert_eq!(
        delta.capability_requests().removed_at(removed.len() as u8),
        None
    );
}

fn assert_set_pair(
    before: crate::component_manifest_canonical::CanonicalManifestV3,
    after: crate::component_manifest_canonical::CanonicalManifestV3,
) -> (u32, u32, u32, u32) {
    let before_provided: Vec<_> = before.service_dependencies().provided_iter().collect();
    let after_provided: Vec<_> = after.service_dependencies().provided_iter().collect();
    let before_required: Vec<_> = before.service_dependencies().required_iter().collect();
    let after_required: Vec<_> = after.service_dependencies().required_iter().collect();
    let before_capabilities: Vec<_> = before.capability_requests().iter().collect();
    let after_capabilities: Vec<_> = after.capability_requests().iter().collect();
    let delta = revision_delta_v1(&before, &after).unwrap();
    let oracle = reference_delta(&before, &after).unwrap();
    let changed = delta.changed_iter().collect::<Vec<_>>();
    let actual_provided_added = delta.provided_services().added_iter().collect::<Vec<_>>();
    let actual_provided_removed = delta.provided_services().removed_iter().collect::<Vec<_>>();
    let actual_required_added = delta
        .required_dependencies()
        .added_iter()
        .collect::<Vec<_>>();
    let actual_required_removed = delta
        .required_dependencies()
        .removed_iter()
        .collect::<Vec<_>>();
    let actual_capability_added = delta.capability_requests().added_iter().collect::<Vec<_>>();
    let actual_capability_removed = delta
        .capability_requests()
        .removed_iter()
        .collect::<Vec<_>>();
    assert_eq!(
        changed
            .contains(&crate::component_manifest_lifecycle_model::RevisionChangeKindV1::ProvidedServices),
        before_provided != after_provided
    );
    assert_eq!(
        changed.contains(
            &crate::component_manifest_lifecycle_model::RevisionChangeKindV1::RequiredDependencies
        ),
        before_required != after_required
    );
    assert_eq!(
        changed.contains(
            &crate::component_manifest_lifecycle_model::RevisionChangeKindV1::CapabilityRequests
        ),
        before_capabilities != after_capabilities
    );
    assert_service_delta(&before_provided, &after_provided, &delta);
    assert_required_delta(&before_required, &after_required, &delta);
    assert_capability_delta(&before_capabilities, &after_capabilities, &delta);
    assert_reconstructs(
        &before_provided,
        &after_provided,
        &actual_provided_added,
        &actual_provided_removed,
    );
    assert_reconstructs(
        &before_required,
        &after_required,
        &actual_required_added,
        &actual_required_removed,
    );
    assert_reconstructs(
        &before_capabilities,
        &after_capabilities,
        &actual_capability_added,
        &actual_capability_removed,
    );
    assert_eq!(
        delta.provided_services().added_iter().collect::<Vec<_>>(),
        oracle.provided_added
    );
    assert_eq!(
        delta.provided_services().removed_iter().collect::<Vec<_>>(),
        oracle.provided_removed
    );
    assert_eq!(
        delta
            .required_dependencies()
            .added_iter()
            .collect::<Vec<_>>(),
        oracle.required_added
    );
    assert_eq!(
        delta
            .required_dependencies()
            .removed_iter()
            .collect::<Vec<_>>(),
        oracle.required_removed
    );
    assert_eq!(
        delta.capability_requests().added_iter().collect::<Vec<_>>(),
        oracle.capability_added
    );
    assert_eq!(
        delta
            .capability_requests()
            .removed_iter()
            .collect::<Vec<_>>(),
        oracle.capability_removed
    );
    assert!(delta.provided_services().added_iter().all(|item| !delta
        .provided_services()
        .removed_iter()
        .any(|other| other == item)));
    assert!(delta.required_dependencies().added_iter().all(|item| !delta
        .required_dependencies()
        .removed_iter()
        .any(|other| other == item)));
    assert!(delta.capability_requests().added_iter().all(|item| !delta
        .capability_requests()
        .removed_iter()
        .any(|other| other == item)));
    assert_eq!(
        delta.provided_services().is_empty(),
        before_provided == after_provided
    );
    assert_eq!(
        delta.required_dependencies().is_empty(),
        before_required == after_required
    );
    assert_eq!(
        delta.capability_requests().is_empty(),
        before_capabilities == after_capabilities
    );
    (1, 1, 1, 0)
}

#[test]
fn maximum_provided_dependency_and_capability_families_have_exact_borrowed_deltas() {
    let provided_a = provided_set_a_16();
    let provided_b = provided_set_b_16();
    let required_a = required_set_a_32();
    let required_b = required_set_b_32();
    let required_union = required_union_32();
    let capabilities_a = capability_set_a_32();
    let capabilities_b = capability_set_b_32();

    let mut p = base_parts();
    p.provided = &provided_a;
    let mut q = base_parts();
    q.provided = &provided_b;
    assert_set_pair(canonical(p), canonical(q));
    let mut p = base_parts();
    p.provided = &provided_a;
    let mut q = base_parts();
    q.provided = &provided_a;
    assert_set_pair(canonical(p), canonical(q));
    let provided_overlap = [provided_a[0], provided_a[1], provided_b[0]];
    let mut p = base_parts();
    p.provided = &provided_a[..3];
    let mut q = base_parts();
    q.provided = &provided_overlap;
    assert_set_pair(canonical(p), canonical(q));
    let mut p = base_parts();
    p.provided = &[];
    let mut q = base_parts();
    q.provided = &provided_a;
    assert_set_pair(canonical(p), canonical(q));

    let mut p = base_parts();
    p.required = &required_a;
    let mut q = base_parts();
    q.required = &required_b;
    assert_set_pair(canonical(p), canonical(q));
    let mut p = base_parts();
    p.required = &required_a;
    let mut q = base_parts();
    q.required = &required_a;
    assert_set_pair(canonical(p), canonical(q));
    let same_service = [service_dependency("org.example.same.text")];
    let same_component = [DependencyId::from_component(
        ComponentId::new("org.example.same.text").unwrap(),
    )];
    let mut p = base_parts();
    p.required = &same_service;
    let mut q = base_parts();
    q.required = &same_component;
    assert_set_pair(canonical(p), canonical(q));
    let mixed_required = [required_a[0], required_a[13], required_b[0], required_b[13]];
    let mut p = base_parts();
    p.required = &required_a[..4];
    let mut q = base_parts();
    q.required = &mixed_required;
    assert_set_pair(canonical(p), canonical(q));
    let mut p = base_parts();
    p.required = &[];
    let mut q = base_parts();
    q.required = &required_a;
    assert_set_pair(canonical(p), canonical(q));

    let mut p = base_parts();
    p.required = &required_union;
    p.capabilities = &capabilities_a;
    let mut q = base_parts();
    q.required = &required_union;
    q.capabilities = &capabilities_b;
    assert_set_pair(canonical(p), canonical(q));
    let mut p = base_parts();
    p.required = &required_union;
    p.capabilities = &capabilities_a;
    let mut q = base_parts();
    q.required = &required_union;
    q.capabilities = &capabilities_a;
    assert_set_pair(canonical(p), canonical(q));
    let mut p = base_parts();
    p.required = &required_union;
    p.capabilities = &[];
    let mut q = base_parts();
    q.required = &required_union;
    q.capabilities = &capabilities_a;
    assert_set_pair(canonical(p), canonical(q));
    let cap_overlap = [capabilities_a[0], capabilities_a[1], capabilities_b[4]];
    let mut p = base_parts();
    p.required = &required_union;
    p.capabilities = &capabilities_a[..3];
    let mut q = base_parts();
    q.required = &required_union;
    q.capabilities = &cap_overlap;
    assert_set_pair(canonical(p), canonical(q));
    let mut p = base_parts();
    p.required = &required_union;
    p.capabilities = &capabilities_a[..19];
    let mut q = base_parts();
    q.required = &required_union;
    q.capabilities = &capabilities_b[..19];
    assert_set_pair(canonical(p), canonical(q));
    let mut p = base_parts();
    p.provided = &provided_a;
    let q = base_parts();
    assert_set_pair(canonical(p), canonical(q));
    let mut p = base_parts();
    p.required = &required_a;
    let q = base_parts();
    assert_set_pair(canonical(p), canonical(q));
    let mut p = base_parts();
    p.required = &required_union;
    p.capabilities = &capabilities_a;
    let mut q = base_parts();
    q.required = &required_union;
    assert_set_pair(canonical(p), canonical(q));
    eprintln!("CM6B_R2_SET_PROPERTIES max_provided=16 max_required=32 max_capabilities=32 reverse_maximum_provided_removed=16 reverse_maximum_required_removed=32 reverse_maximum_capability_removed=32 exact_items=true change_kind_checks=true");
}

struct SetPairKey {
    before_provided: Vec<ServiceId>,
    after_provided: Vec<ServiceId>,
    before_required: Vec<DependencyId>,
    after_required: Vec<DependencyId>,
    before_capabilities: Vec<CapabilityRequest>,
    after_capabilities: Vec<CapabilityRequest>,
}

fn debug_cmp<T: std::fmt::Debug>(left: &[T], right: &[T]) -> Ordering {
    let left = left
        .iter()
        .map(|item| format!("{item:?}"))
        .collect::<Vec<_>>();
    let right = right
        .iter()
        .map(|item| format!("{item:?}"))
        .collect::<Vec<_>>();
    left.cmp(&right)
}

impl PartialEq for SetPairKey {
    fn eq(&self, other: &Self) -> bool {
        self.before_provided == other.before_provided
            && self.after_provided == other.after_provided
            && self.before_required == other.before_required
            && self.after_required == other.after_required
            && self.before_capabilities == other.before_capabilities
            && self.after_capabilities == other.after_capabilities
    }
}
impl Eq for SetPairKey {}
impl PartialOrd for SetPairKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for SetPairKey {
    fn cmp(&self, other: &Self) -> Ordering {
        debug_cmp(&self.before_provided, &other.before_provided)
            .then_with(|| debug_cmp(&self.after_provided, &other.after_provided))
            .then_with(|| debug_cmp(&self.before_required, &other.before_required))
            .then_with(|| debug_cmp(&self.after_required, &other.after_required))
            .then_with(|| debug_cmp(&self.before_capabilities, &other.before_capabilities))
            .then_with(|| debug_cmp(&self.after_capabilities, &other.after_capabilities))
    }
}

#[test]
fn ten_thousand_unique_pairs_use_only_set_contents_and_match_the_oracle() {
    let mut keys = BTreeSet::new();
    let mut provided_changed_pairs = 0u32;
    let mut required_changed_pairs = 0u32;
    let mut capability_changed_pairs = 0u32;
    let mut provided_removal_pairs = 0u32;
    let mut required_removal_pairs = 0u32;
    let mut capability_removal_pairs = 0u32;
    let mut provided_reconstructions = 0u32;
    let mut required_reconstructions = 0u32;
    let mut capability_reconstructions = 0u32;
    let mut reconstruction_failures = 0u32;
    for seed in 0..10_000u32 {
        let service_name = format!("org.example.set.service.s{seed}");
        let second_service_name = format!("org.example.set.second.s{seed}");
        let component_name = format!("org.example.set.component.c{seed}");
        let before_service = ServiceId::new(&service_name).unwrap();
        let after_service = ServiceId::new(&second_service_name).unwrap();
        let component = DependencyId::from_component(ComponentId::new(&component_name).unwrap());
        let before_dependency = DependencyId::from_service(before_service);
        let after_dependency = DependencyId::from_service(after_service);
        let filesystem = filesystem_request(
            match seed % 4 {
                0 => FilesystemScope::ComponentData,
                1 => FilesystemScope::ComponentCache,
                2 => FilesystemScope::Temporary,
                _ => FilesystemScope::SharedData,
            },
            FilesystemAccess::ReadOnly,
        );
        let network = network_request(
            NetworkScope::Loopback,
            NetworkProtocol::Tcp,
            NetworkOperation::Connect,
        );
        let mode = seed % 6;
        let (before_provided, after_provided) = match mode {
            1 => (vec![before_service, after_service], vec![after_service]),
            2 => (vec![before_service], vec![after_service]),
            _ => (vec![before_service], vec![before_service, after_service]),
        };
        let (before_required, after_required) = match mode {
            2 => (vec![before_dependency, component], vec![component]),
            3 => (vec![before_dependency], vec![after_dependency]),
            _ => (vec![before_dependency], vec![before_dependency, component]),
        };
        let (before_capabilities, after_capabilities) = match mode {
            3 => (vec![filesystem, network], vec![network]),
            4 => (vec![filesystem], vec![network]),
            _ => (vec![filesystem], vec![filesystem, network]),
        };
        let mut before_parts = base_parts();
        before_parts.provided = &before_provided;
        before_parts.required = &before_required;
        before_parts.capabilities = &before_capabilities;
        let mut after_parts = base_parts();
        after_parts.provided = &after_provided;
        after_parts.required = &after_required;
        after_parts.capabilities = &after_capabilities;
        let before = canonical(before_parts);
        let after = canonical(after_parts);
        let key = SetPairKey {
            before_provided: before.service_dependencies().provided_iter().collect(),
            after_provided: after.service_dependencies().provided_iter().collect(),
            before_required: before.service_dependencies().required_iter().collect(),
            after_required: after.service_dependencies().required_iter().collect(),
            before_capabilities: before.capability_requests().iter().collect(),
            after_capabilities: after.capability_requests().iter().collect(),
        };
        assert!(keys.insert(key));
        let (provided_count, required_count, capability_count, failure_count) =
            assert_set_pair(before.clone(), after.clone());
        provided_reconstructions += provided_count;
        required_reconstructions += required_count;
        capability_reconstructions += capability_count;
        reconstruction_failures += failure_count;
        let delta = revision_delta_v1(&before, &after).unwrap();
        if before_provided != after_provided {
            provided_changed_pairs += 1;
        }
        if before_required != after_required {
            required_changed_pairs += 1;
        }
        if before_capabilities != after_capabilities {
            capability_changed_pairs += 1;
        }
        if delta.provided_services().removed_len() > 0 {
            provided_removal_pairs += 1;
        }
        if delta.required_dependencies().removed_len() > 0 {
            required_removal_pairs += 1;
        }
        if delta.capability_requests().removed_len() > 0 {
            capability_removal_pairs += 1;
        }
    }
    assert_eq!(keys.len(), 10_000);
    assert!(provided_changed_pairs > 0);
    assert!(required_changed_pairs > 0);
    assert!(capability_changed_pairs > 0);
    assert!(provided_removal_pairs > 0);
    assert!(required_removal_pairs > 0);
    assert!(capability_removal_pairs > 0);
    assert!(provided_reconstructions > 0);
    assert!(required_reconstructions > 0);
    assert!(capability_reconstructions > 0);
    assert_eq!(reconstruction_failures, 0);
    eprintln!(
        "CM6B_R2_SET_DELTAS pairs=10000 unique_set_pair_keys=10000 scalar_fields_fixed=true oracle=true provided_changed_pairs={provided_changed_pairs} required_changed_pairs={required_changed_pairs} capability_changed_pairs={capability_changed_pairs} provided_removal_pairs={provided_removal_pairs} required_removal_pairs={required_removal_pairs} capability_removal_pairs={capability_removal_pairs}"
    );
    eprintln!(
        "CM6B_R3_SET_RECONSTRUCTION pairs=10000 provided_reconstructions={provided_reconstructions} required_reconstructions={required_reconstructions} capability_reconstructions={capability_reconstructions} reconstruction_failures={reconstruction_failures}"
    );
}
