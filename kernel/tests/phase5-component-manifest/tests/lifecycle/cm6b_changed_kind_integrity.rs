#![allow(missing_docs)]
mod common;

use common::cm6b_max::{
    capability_set_a_32, capability_set_b_32, provided_set_a_16, provided_set_b_16,
    required_set_a_32, required_set_b_32,
};
use common::{base_parts, canonical, filesystem_request, service, service_dependency};
use crate::component_manifest_lifecycle_model::{revision_delta_v1, RevisionChangeKindV1};
use crate::component_manifest_types::{
    Architecture, ExecutionBackend, FilesystemAccess, FilesystemScope, LinuxGuestExecutable,
    OptionalLimit, SourceEntrypoint,
};

struct FocusedCase {
    name: &'static str,
    kind: RevisionChangeKindV1,
    before: crate::component_manifest_canonical::CanonicalManifestV3,
    after: crate::component_manifest_canonical::CanonicalManifestV3,
}

fn focused_cases() -> Vec<FocusedCase> {
    let base = base_parts();
    let mut cases = Vec::with_capacity(10);
    let mut p = base_parts();
    p.version = (2, 0, 0, None);
    cases.push(FocusedCase {
        name: "component-version",
        kind: RevisionChangeKindV1::ComponentVersion,
        before: canonical(base),
        after: canonical(p),
    });
    let mut p = base_parts();
    p.display = Some("display");
    cases.push(FocusedCase {
        name: "display-name",
        kind: RevisionChangeKindV1::DisplayName,
        before: canonical(base),
        after: canonical(p),
    });
    let mut p = base_parts();
    p.architecture = Architecture::Aarch64;
    cases.push(FocusedCase {
        name: "architecture",
        kind: RevisionChangeKindV1::Architecture,
        before: canonical(base),
        after: canonical(p),
    });
    let mut p = base_parts();
    p.memory = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(10).unwrap());
    cases.push(FocusedCase {
        name: "memory-limit",
        kind: RevisionChangeKindV1::MemoryLimit,
        before: canonical(base),
        after: canonical(p),
    });
    let mut p = base_parts();
    p.cpu = OptionalLimit::Limited(crate::component_manifest_types::MilliCores::new(10).unwrap());
    cases.push(FocusedCase {
        name: "cpu-limit",
        kind: RevisionChangeKindV1::CpuLimit,
        before: canonical(base),
        after: canonical(p),
    });
    let mut p = base_parts();
    p.storage = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(10).unwrap());
    cases.push(FocusedCase {
        name: "storage-limit",
        kind: RevisionChangeKindV1::StorageLimit,
        before: canonical(base),
        after: canonical(p),
    });
    let mut p = base_parts();
    p.entrypoint = SourceEntrypoint::Native(
        crate::component_manifest_types::NativeSymbol::new("changed_entry").unwrap(),
    );
    cases.push(FocusedCase {
        name: "entrypoint",
        kind: RevisionChangeKindV1::Entrypoint,
        before: canonical(base),
        after: canonical(p),
    });
    let provided = [service("org.example.kind.provided")];
    let mut p = base_parts();
    p.provided = &provided;
    cases.push(FocusedCase {
        name: "provided-services",
        kind: RevisionChangeKindV1::ProvidedServices,
        before: canonical(base),
        after: canonical(p),
    });
    let required = [service_dependency("org.example.kind.required")];
    let mut p = base_parts();
    p.required = &required;
    cases.push(FocusedCase {
        name: "required-dependencies",
        kind: RevisionChangeKindV1::RequiredDependencies,
        before: canonical(base),
        after: canonical(p),
    });
    let capability = [filesystem_request(
        FilesystemScope::ComponentData,
        FilesystemAccess::ReadOnly,
    )];
    let mut p = base_parts();
    p.capabilities = &capability;
    cases.push(FocusedCase {
        name: "capability-requests",
        kind: RevisionChangeKindV1::CapabilityRequests,
        before: canonical(base),
        after: canonical(p),
    });
    cases
}

#[test]
fn each_non_backend_kind_is_present_only_for_its_focused_dimension_and_absent_after_restore() {
    let cases = focused_cases();
    assert_eq!(cases.len(), 10);
    for case in cases {
        let delta = revision_delta_v1(&case.before, &case.after).unwrap();
        assert_eq!(delta.changed_len(), 1, "{}", case.name);
        assert_eq!(
            delta.changed_iter().collect::<Vec<_>>(),
            vec![case.kind],
            "{}",
            case.name
        );
        let restored = revision_delta_v1(&case.before, &case.before).unwrap();
        assert!(
            !restored.changed_iter().any(|kind| kind == case.kind),
            "{}",
            case.name
        );
    }
}

#[test]
fn backend_change_is_a_separate_structural_pair_and_restore_removes_both_kinds() {
    let mut before = base_parts();
    before.backend = ExecutionBackend::LinuxGuest;
    before.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new("/bin/before").unwrap());
    let mut after = before;
    after.backend = ExecutionBackend::Native;
    after.entrypoint =
        SourceEntrypoint::Native(crate::component_manifest_types::NativeSymbol::new("after").unwrap());
    let before = canonical(before);
    let after = canonical(after);
    let delta = revision_delta_v1(&before, &after).unwrap();
    assert_eq!(
        delta.changed_iter().collect::<Vec<_>>(),
        vec![
            RevisionChangeKindV1::ExecutionBackend,
            RevisionChangeKindV1::Entrypoint
        ]
    );
    let restored = revision_delta_v1(&before, &before).unwrap();
    assert!(!restored
        .changed_iter()
        .any(|kind| kind == RevisionChangeKindV1::ExecutionBackend));
    assert!(!restored
        .changed_iter()
        .any(|kind| kind == RevisionChangeKindV1::Entrypoint));
}

#[test]
fn maximum_case_retains_all_eleven_kinds_with_maximum_set_changes() {
    let provided_a = provided_set_a_16();
    let provided_b = provided_set_b_16();
    let required_a = required_set_a_32();
    let required_b = required_set_b_32();
    let caps_a = capability_set_a_32();
    let caps_b = capability_set_b_32();
    let mut before = base_parts();
    before.provided = &provided_a;
    before.required = &required_a;
    before.capabilities = &caps_a;
    let mut after = base_parts();
    after.version = (2, 0, 0, None);
    after.display = Some("maximum");
    after.architecture = Architecture::Aarch64;
    after.backend = ExecutionBackend::LinuxGuest;
    after.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new("/bin/maximum").unwrap());
    after.memory = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(10).unwrap());
    after.cpu = OptionalLimit::Limited(crate::component_manifest_types::MilliCores::new(10).unwrap());
    after.storage = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(10).unwrap());
    after.provided = &provided_b;
    after.required = &required_b;
    after.capabilities = &caps_b;
    let before = canonical(before);
    let after = canonical(after);
    let delta = revision_delta_v1(&before, &after).unwrap();
    let expected_order = vec![
        RevisionChangeKindV1::ComponentVersion,
        RevisionChangeKindV1::DisplayName,
        RevisionChangeKindV1::Architecture,
        RevisionChangeKindV1::ExecutionBackend,
        RevisionChangeKindV1::MemoryLimit,
        RevisionChangeKindV1::CpuLimit,
        RevisionChangeKindV1::StorageLimit,
        RevisionChangeKindV1::Entrypoint,
        RevisionChangeKindV1::ProvidedServices,
        RevisionChangeKindV1::RequiredDependencies,
        RevisionChangeKindV1::CapabilityRequests,
    ];
    assert_eq!(delta.changed_len(), 11);
    assert_eq!(delta.changed_iter().collect::<Vec<_>>(), expected_order);
    assert_eq!(delta.provided_services().added_len(), 16);
    assert_eq!(delta.provided_services().removed_len(), 16);
    assert_eq!(delta.required_dependencies().added_len(), 32);
    assert_eq!(delta.required_dependencies().removed_len(), 32);
    assert_eq!(delta.capability_requests().added_len(), 32);
    assert_eq!(delta.capability_requests().removed_len(), 32);
    assert_eq!(delta.changed_at(11), None);
    eprintln!("CM6B_R2_CHANGED_KIND_INTEGRITY maximum_changed_kinds_normative_order=true");
}
