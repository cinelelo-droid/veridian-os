//! CM-4C-R2 exact-one-dimension semantic distinction matrix.

use crate::component_manifest_canonical::{
    canonicalize_v2, encode_v2_into, encoded_len_v2, fingerprint_v2,
};
use crate::component_manifest_types::{
    Architecture, ByteCount, ComponentId, ComponentVersion, DependencyId, DisplayName,
    ExecutionBackend, LinuxGuestExecutable, ManifestVersion, MilliCores, NativeSymbol,
    OptionalLimit, ProvidedServiceDeclarations, RequiredDependencyDeclarations,
    ServiceDependencyDeclarations, ServiceId, SourceEntrypoint, SourceManifestV2,
    SourceManifestV2Parts,
};
use crate::component_manifest_validate::validate_manifest_v2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SemanticDimension {
    ComponentId,
    VersionMajor,
    VersionMinor,
    VersionPatch,
    PrereleasePresence,
    PrereleaseValue,
    DisplayPresence,
    DisplayValue,
    Architecture,
    BackendEntrypointVariant,
    NativeTarget,
    LinuxTarget,
    MemoryPresence,
    MemoryValue,
    CpuPresence,
    CpuValue,
    StoragePresence,
    StorageValue,
    ProvidedServices,
    RequiredDependencies,
}

struct DistinctionCase {
    name: &'static str,
    left: SourceManifestV2,
    right: SourceManifestV2,
    expected_dimension: SemanticDimension,
}

fn provided(values: &[&str]) -> ProvidedServiceDeclarations {
    let ids = values
        .iter()
        .map(|value| ServiceId::new(value).unwrap())
        .collect::<Vec<_>>();
    ProvidedServiceDeclarations::try_from_slice(&ids).unwrap()
}

fn service(value: &str) -> DependencyId {
    DependencyId::from_service(ServiceId::new(value).unwrap())
}

fn component(value: &str) -> DependencyId {
    DependencyId::from_component(ComponentId::new(value).unwrap())
}

fn required(values: &[DependencyId]) -> RequiredDependencyDeclarations {
    RequiredDependencyDeclarations::try_from_slice(values).unwrap()
}

fn base_parts() -> SourceManifestV2Parts {
    SourceManifestV2Parts {
        manifest_version: ManifestVersion::new(2, 0).unwrap(),
        component_id: ComponentId::new("org.example.semantic.base").unwrap(),
        display_name: None,
        component_version: ComponentVersion::new(7, 8, 9).unwrap(),
        architecture: Architecture::X86_64,
        execution_backend: ExecutionBackend::Native,
        entrypoint: SourceEntrypoint::Native(NativeSymbol::new("main").unwrap()),
        memory_limit: OptionalLimit::Unspecified,
        cpu_limit: OptionalLimit::Unspecified,
        storage_limit: OptionalLimit::Unspecified,
        service_dependencies: ServiceDependencyDeclarations::new(provided(&[]), required(&[])),
    }
}

fn source(parts: SourceManifestV2Parts) -> SourceManifestV2 {
    SourceManifestV2::try_from_parts(parts).unwrap()
}

fn pair(
    name: &'static str,
    left: SourceManifestV2,
    right: SourceManifestV2,
    expected_dimension: SemanticDimension,
) -> DistinctionCase {
    DistinctionCase {
        name,
        left,
        right,
        expected_dimension,
    }
}

fn case_component_id() -> DistinctionCase {
    let left = source(base_parts());
    let mut right = base_parts();
    right.component_id = ComponentId::new("org.example.semantic.variant").unwrap();
    pair(
        "component_id",
        left,
        source(right),
        SemanticDimension::ComponentId,
    )
}

fn case_version_major() -> DistinctionCase {
    let left = source(base_parts());
    let mut right = base_parts();
    right.component_version = ComponentVersion::new(8, 8, 9).unwrap();
    pair(
        "version_major",
        left,
        source(right),
        SemanticDimension::VersionMajor,
    )
}

fn case_version_minor() -> DistinctionCase {
    let left = source(base_parts());
    let mut right = base_parts();
    right.component_version = ComponentVersion::new(7, 9, 9).unwrap();
    pair(
        "version_minor",
        left,
        source(right),
        SemanticDimension::VersionMinor,
    )
}

fn case_version_patch() -> DistinctionCase {
    let left = source(base_parts());
    let mut right = base_parts();
    right.component_version = ComponentVersion::new(7, 8, 10).unwrap();
    pair(
        "version_patch",
        left,
        source(right),
        SemanticDimension::VersionPatch,
    )
}

fn case_prerelease_presence() -> DistinctionCase {
    let left = source(base_parts());
    let mut right = base_parts();
    right.component_version = ComponentVersion::with_prerelease(7, 8, 9, Some("rc")).unwrap();
    pair(
        "prerelease_absent_present",
        left,
        source(right),
        SemanticDimension::PrereleasePresence,
    )
}

fn case_prerelease_value() -> DistinctionCase {
    let mut left = base_parts();
    let mut right = base_parts();
    left.component_version = ComponentVersion::with_prerelease(7, 8, 9, Some("rc.1")).unwrap();
    right.component_version = ComponentVersion::with_prerelease(7, 8, 9, Some("rc.2")).unwrap();
    pair(
        "prerelease_value",
        source(left),
        source(right),
        SemanticDimension::PrereleaseValue,
    )
}

fn case_display_presence() -> DistinctionCase {
    let left = source(base_parts());
    let mut right = base_parts();
    right.display_name = Some(DisplayName::new("Semantic display").unwrap());
    pair(
        "display_absent_present",
        left,
        source(right),
        SemanticDimension::DisplayPresence,
    )
}

fn case_display_value() -> DistinctionCase {
    let mut left = base_parts();
    let mut right = base_parts();
    left.display_name = Some(DisplayName::new("Display A").unwrap());
    right.display_name = Some(DisplayName::new("Display B").unwrap());
    pair(
        "display_value",
        source(left),
        source(right),
        SemanticDimension::DisplayValue,
    )
}

fn case_architecture() -> DistinctionCase {
    let left = source(base_parts());
    let mut right = base_parts();
    right.architecture = Architecture::Aarch64;
    pair(
        "architecture",
        left,
        source(right),
        SemanticDimension::Architecture,
    )
}

fn case_backend_entrypoint_variant() -> DistinctionCase {
    let left = source(base_parts());
    let mut right = base_parts();
    right.execution_backend = ExecutionBackend::LinuxGuest;
    right.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new("/bin/app").unwrap());
    pair(
        "backend_entrypoint_variant",
        left,
        source(right),
        SemanticDimension::BackendEntrypointVariant,
    )
}

fn case_native_target() -> DistinctionCase {
    let mut left = base_parts();
    let mut right = base_parts();
    left.entrypoint = SourceEntrypoint::Native(NativeSymbol::new("main").unwrap());
    right.entrypoint = SourceEntrypoint::Native(NativeSymbol::new("worker").unwrap());
    pair(
        "native_target",
        source(left),
        source(right),
        SemanticDimension::NativeTarget,
    )
}

fn case_linux_target() -> DistinctionCase {
    let mut left = base_parts();
    let mut right = base_parts();
    left.execution_backend = ExecutionBackend::LinuxGuest;
    right.execution_backend = ExecutionBackend::LinuxGuest;
    left.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new("/bin/left").unwrap());
    right.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new("/bin/right").unwrap());
    pair(
        "linux_target",
        source(left),
        source(right),
        SemanticDimension::LinuxTarget,
    )
}

fn case_memory_presence() -> DistinctionCase {
    let left = source(base_parts());
    let mut right = base_parts();
    right.memory_limit = OptionalLimit::Limited(ByteCount::new(1024).unwrap());
    pair(
        "memory_absent_present",
        left,
        source(right),
        SemanticDimension::MemoryPresence,
    )
}

fn case_memory_value() -> DistinctionCase {
    let mut left = base_parts();
    let mut right = base_parts();
    left.memory_limit = OptionalLimit::Limited(ByteCount::new(1024).unwrap());
    right.memory_limit = OptionalLimit::Limited(ByteCount::new(2048).unwrap());
    pair(
        "memory_value",
        source(left),
        source(right),
        SemanticDimension::MemoryValue,
    )
}

fn case_cpu_presence() -> DistinctionCase {
    let left = source(base_parts());
    let mut right = base_parts();
    right.cpu_limit = OptionalLimit::Limited(MilliCores::new(500).unwrap());
    pair(
        "cpu_absent_present",
        left,
        source(right),
        SemanticDimension::CpuPresence,
    )
}

fn case_cpu_value() -> DistinctionCase {
    let mut left = base_parts();
    let mut right = base_parts();
    left.cpu_limit = OptionalLimit::Limited(MilliCores::new(500).unwrap());
    right.cpu_limit = OptionalLimit::Limited(MilliCores::new(750).unwrap());
    pair(
        "cpu_value",
        source(left),
        source(right),
        SemanticDimension::CpuValue,
    )
}

fn case_storage_presence() -> DistinctionCase {
    let left = source(base_parts());
    let mut right = base_parts();
    right.storage_limit = OptionalLimit::Limited(ByteCount::new(2048).unwrap());
    pair(
        "storage_absent_present",
        left,
        source(right),
        SemanticDimension::StoragePresence,
    )
}

fn case_storage_value() -> DistinctionCase {
    let mut left = base_parts();
    let mut right = base_parts();
    left.storage_limit = OptionalLimit::Limited(ByteCount::new(2048).unwrap());
    right.storage_limit = OptionalLimit::Limited(ByteCount::new(4096).unwrap());
    pair(
        "storage_value",
        source(left),
        source(right),
        SemanticDimension::StorageValue,
    )
}

fn dependency_pair(
    name: &'static str,
    left_provided: &[&str],
    left_required: &[DependencyId],
    right_provided: &[&str],
    right_required: &[DependencyId],
) -> (SourceManifestV2, SourceManifestV2) {
    let mut left = base_parts();
    let mut right = base_parts();
    left.service_dependencies =
        ServiceDependencyDeclarations::new(provided(left_provided), required(left_required));
    right.service_dependencies =
        ServiceDependencyDeclarations::new(provided(right_provided), required(right_required));
    let _ = name;
    (source(left), source(right))
}

fn case_provided_empty_one() -> DistinctionCase {
    let (left, right) = dependency_pair(
        "provided_empty_one",
        &[],
        &[],
        &["org.example.service.alpha"],
        &[],
    );
    pair(
        "provided_empty_one",
        left,
        right,
        SemanticDimension::ProvidedServices,
    )
}

fn case_provided_value() -> DistinctionCase {
    let (left, right) = dependency_pair(
        "provided_value",
        &["org.example.service.alpha"],
        &[],
        &["org.example.service.beta"],
        &[],
    );
    pair(
        "provided_value",
        left,
        right,
        SemanticDimension::ProvidedServices,
    )
}

fn case_provided_one_two() -> DistinctionCase {
    let (left, right) = dependency_pair(
        "provided_one_two",
        &["org.example.service.alpha"],
        &[],
        &["org.example.service.alpha", "org.example.service.beta"],
        &[],
    );
    pair(
        "provided_one_two",
        left,
        right,
        SemanticDimension::ProvidedServices,
    )
}

fn case_provided_membership() -> DistinctionCase {
    let (left, right) = dependency_pair(
        "provided_membership",
        &["org.example.service.alpha", "org.example.service.beta"],
        &[],
        &["org.example.service.alpha", "org.example.service.gamma"],
        &[],
    );
    pair(
        "provided_membership",
        left,
        right,
        SemanticDimension::ProvidedServices,
    )
}

fn case_provided_no_provided() -> DistinctionCase {
    let (left, right) = dependency_pair(
        "provided_no_provided",
        &["org.example.service.beta"],
        &[],
        &[],
        &[],
    );
    pair(
        "provided_no_provided",
        left,
        right,
        SemanticDimension::ProvidedServices,
    )
}

fn case_required_empty_service() -> DistinctionCase {
    let (left, right) = dependency_pair(
        "required_empty_service",
        &[],
        &[],
        &[],
        &[service("org.example.service.alpha")],
    );
    pair(
        "required_empty_service",
        left,
        right,
        SemanticDimension::RequiredDependencies,
    )
}

fn case_required_service_value() -> DistinctionCase {
    let (left, right) = dependency_pair(
        "required_service_value",
        &[],
        &[service("org.example.service.alpha")],
        &[],
        &[service("org.example.service.beta")],
    );
    pair(
        "required_service_value",
        left,
        right,
        SemanticDimension::RequiredDependencies,
    )
}

fn case_required_empty_component() -> DistinctionCase {
    let (left, right) = dependency_pair(
        "required_empty_component",
        &[],
        &[],
        &[],
        &[component("org.example.helper")],
    );
    pair(
        "required_empty_component",
        left,
        right,
        SemanticDimension::RequiredDependencies,
    )
}

fn case_required_component_value() -> DistinctionCase {
    let (left, right) = dependency_pair(
        "required_component_value",
        &[],
        &[component("org.example.helper")],
        &[],
        &[component("org.example.other")],
    );
    pair(
        "required_component_value",
        left,
        right,
        SemanticDimension::RequiredDependencies,
    )
}

fn case_required_same_text_kind() -> DistinctionCase {
    let (left, right) = dependency_pair(
        "required_same_text_kind",
        &[],
        &[service("org.example.same")],
        &[],
        &[component("org.example.same")],
    );
    pair(
        "required_same_text_kind",
        left,
        right,
        SemanticDimension::RequiredDependencies,
    )
}

fn case_required_one_two() -> DistinctionCase {
    let (left, right) = dependency_pair(
        "required_one_two",
        &[],
        &[service("org.example.service.alpha")],
        &[],
        &[
            service("org.example.service.alpha"),
            service("org.example.service.beta"),
        ],
    );
    pair(
        "required_one_two",
        left,
        right,
        SemanticDimension::RequiredDependencies,
    )
}

fn case_required_membership() -> DistinctionCase {
    let (left, right) = dependency_pair(
        "required_membership",
        &[],
        &[
            service("org.example.service.alpha"),
            service("org.example.service.beta"),
        ],
        &[],
        &[
            service("org.example.service.alpha"),
            service("org.example.service.gamma"),
        ],
    );
    pair(
        "required_membership",
        left,
        right,
        SemanticDimension::RequiredDependencies,
    )
}

fn case_required_mixed_membership() -> DistinctionCase {
    let (left, right) = dependency_pair(
        "required_mixed_membership",
        &[],
        &[
            service("org.example.service.alpha"),
            component("org.example.helper"),
        ],
        &[],
        &[
            service("org.example.service.beta"),
            component("org.example.helper"),
        ],
    );
    pair(
        "required_mixed_membership",
        left,
        right,
        SemanticDimension::RequiredDependencies,
    )
}

fn case_required_no_required() -> DistinctionCase {
    let (left, right) = dependency_pair(
        "required_no_required",
        &[],
        &[service("org.example.service.alpha")],
        &[],
        &[],
    );
    pair(
        "required_no_required",
        left,
        right,
        SemanticDimension::RequiredDependencies,
    )
}

fn case_provided_placement() -> DistinctionCase {
    let (left, right) = dependency_pair(
        "provided_placement",
        &["org.example.service.placement"],
        &[],
        &[],
        &[],
    );
    pair(
        "provided_placement",
        left,
        right,
        SemanticDimension::ProvidedServices,
    )
}

fn case_required_placement() -> DistinctionCase {
    let (left, right) = dependency_pair(
        "required_placement",
        &[],
        &[service("org.example.service.placement")],
        &[],
        &[],
    );
    pair(
        "required_placement",
        left,
        right,
        SemanticDimension::RequiredDependencies,
    )
}

fn distinction_cases() -> Vec<DistinctionCase> {
    vec![
        case_component_id(),
        case_version_major(),
        case_version_minor(),
        case_version_patch(),
        case_prerelease_presence(),
        case_prerelease_value(),
        case_display_presence(),
        case_display_value(),
        case_architecture(),
        case_backend_entrypoint_variant(),
        case_native_target(),
        case_linux_target(),
        case_memory_presence(),
        case_memory_value(),
        case_cpu_presence(),
        case_cpu_value(),
        case_storage_presence(),
        case_storage_value(),
        case_provided_empty_one(),
        case_provided_value(),
        case_provided_one_two(),
        case_provided_membership(),
        case_provided_no_provided(),
        case_required_empty_service(),
        case_required_service_value(),
        case_required_empty_component(),
        case_required_component_value(),
        case_required_same_text_kind(),
        case_required_one_two(),
        case_required_membership(),
        case_required_mixed_membership(),
        case_required_no_required(),
        case_provided_placement(),
        case_required_placement(),
    ]
}

fn semantic_differences(
    left: &SourceManifestV2,
    right: &SourceManifestV2,
) -> Vec<SemanticDimension> {
    let mut differences = Vec::new();

    if left.component_id() != right.component_id() {
        differences.push(SemanticDimension::ComponentId);
    }

    let left_version = left.component_version();
    let right_version = right.component_version();
    if left_version.major() != right_version.major() {
        differences.push(SemanticDimension::VersionMajor);
    } else if left_version.minor() != right_version.minor() {
        differences.push(SemanticDimension::VersionMinor);
    } else if left_version.patch() != right_version.patch() {
        differences.push(SemanticDimension::VersionPatch);
    } else if left_version.is_prerelease() != right_version.is_prerelease() {
        differences.push(SemanticDimension::PrereleasePresence);
    } else if left_version.prerelease_bytes() != right_version.prerelease_bytes() {
        differences.push(SemanticDimension::PrereleaseValue);
    }

    let left_display = left.display_name();
    let right_display = right.display_name();
    if left_display.is_some() != right_display.is_some() {
        differences.push(SemanticDimension::DisplayPresence);
    } else if left_display != right_display {
        differences.push(SemanticDimension::DisplayValue);
    }

    if left.architecture() != right.architecture() {
        differences.push(SemanticDimension::Architecture);
    }

    let entrypoint_variant_diff = left.execution_backend() != right.execution_backend()
        || matches!(
            (left.entrypoint(), right.entrypoint()),
            (SourceEntrypoint::Native(_), SourceEntrypoint::Linux(_))
                | (SourceEntrypoint::Linux(_), SourceEntrypoint::Native(_))
        );
    if entrypoint_variant_diff {
        differences.push(SemanticDimension::BackendEntrypointVariant);
    } else {
        match (left.entrypoint(), right.entrypoint()) {
            (SourceEntrypoint::Native(left), SourceEntrypoint::Native(right)) if left != right => {
                differences.push(SemanticDimension::NativeTarget)
            }
            (SourceEntrypoint::Linux(left), SourceEntrypoint::Linux(right)) if left != right => {
                differences.push(SemanticDimension::LinuxTarget)
            }
            _ => {}
        }
    }

    if left.memory_limit().is_unspecified() != right.memory_limit().is_unspecified() {
        differences.push(SemanticDimension::MemoryPresence);
    } else if left.memory_limit() != right.memory_limit() {
        differences.push(SemanticDimension::MemoryValue);
    }
    if left.cpu_limit().is_unspecified() != right.cpu_limit().is_unspecified() {
        differences.push(SemanticDimension::CpuPresence);
    } else if left.cpu_limit() != right.cpu_limit() {
        differences.push(SemanticDimension::CpuValue);
    }
    if left.storage_limit().is_unspecified() != right.storage_limit().is_unspecified() {
        differences.push(SemanticDimension::StoragePresence);
    } else if left.storage_limit() != right.storage_limit() {
        differences.push(SemanticDimension::StorageValue);
    }

    if left
        .service_dependencies()
        .provided()
        .iter()
        .ne(right.service_dependencies().provided().iter())
    {
        differences.push(SemanticDimension::ProvidedServices);
    }
    if left
        .service_dependencies()
        .required()
        .iter()
        .ne(right.service_dependencies().required().iter())
    {
        differences.push(SemanticDimension::RequiredDependencies);
    }

    differences
}

fn frame(manifest: &SourceManifestV2) -> Vec<u8> {
    let canonical = canonicalize_v2(&validate_manifest_v2(manifest).unwrap());
    let mut output = vec![0u8; encoded_len_v2(&canonical) as usize];
    encode_v2_into(&canonical, &mut output).unwrap();
    output
}

#[test]
fn every_distinction_pair_changes_exactly_one_declared_dimension() {
    let cases = distinction_cases();
    let mut canonical_equalities = 0usize;
    let mut frame_equalities = 0usize;
    let mut fingerprint_equalities = 0usize;
    let mut mislabeled = 0usize;
    let mut multi_dimension = 0usize;

    for case in &cases {
        let differences = semantic_differences(&case.left, &case.right);
        if differences != vec![case.expected_dimension] {
            if differences.len() != 1 {
                multi_dimension += 1;
            } else {
                mislabeled += 1;
            }
            continue;
        }

        let left_validated = validate_manifest_v2(&case.left).unwrap();
        let right_validated = validate_manifest_v2(&case.right).unwrap();
        let left_canonical = canonicalize_v2(&left_validated);
        let right_canonical = canonicalize_v2(&right_validated);
        let left_frame = frame(&case.left);
        let right_frame = frame(&case.right);
        let left_fingerprint = fingerprint_v2(&left_canonical);
        let right_fingerprint = fingerprint_v2(&right_canonical);

        canonical_equalities += usize::from(left_canonical == right_canonical);
        frame_equalities += usize::from(left_frame == right_frame);
        fingerprint_equalities += usize::from(left_fingerprint == right_fingerprint);

        assert_ne!(
            left_canonical, right_canonical,
            "canonical equality: {}",
            case.name
        );
        assert_ne!(left_frame, right_frame, "frame equality: {}", case.name);
        assert_ne!(
            left_fingerprint, right_fingerprint,
            "fingerprint equality: {}",
            case.name
        );
    }

    assert_eq!(cases.len(), 34);
    assert_eq!(mislabeled, 0);
    assert_eq!(multi_dimension, 0);
    assert_eq!(canonical_equalities, 0);
    assert_eq!(frame_equalities, 0);
    assert_eq!(fingerprint_equalities, 0);
    println!(
        "cm4c_r2_semantic_pairs={} exact_one_dimension={} mislabeled={} multi_dimension={} canonical_equalities={} frame_equalities={} fingerprint_equalities={}",
        cases.len(),
        cases.len(),
        mislabeled,
        multi_dimension,
        canonical_equalities,
        frame_equalities,
        fingerprint_equalities
    );
}
