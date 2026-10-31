//! CM-4C-R2 source -> validated -> canonical mapping truth matrix.

use crate::component_manifest_canonical::{canonicalize_v2, CanonicalEntrypoint};
use crate::component_manifest_types::{
    Architecture, ByteCount, ComponentId, ComponentVersion, DependencyId, DisplayName,
    ExecutionBackend, LinuxGuestExecutable, ManifestVersion, MilliCores, NativeSymbol,
    OptionalLimit, ProvidedServiceDeclarations, RequiredDependencyDeclarations,
    ServiceDependencyDeclarations, ServiceId, SourceEntrypoint, SourceManifestV2,
    SourceManifestV2Parts,
};
use crate::component_manifest_validate::validate_manifest_v2;

#[derive(Clone, Copy)]
enum DependencyExpectation {
    Service(&'static str),
    Component(&'static str),
}

#[derive(Clone, Copy)]
enum EntrypointExpectation {
    Native(&'static str),
    Linux(&'static str),
}

#[derive(Clone, Copy)]
enum LimitExpectation {
    Absent,
    Bytes(u64),
    MilliCores(u32),
}

#[derive(Clone, Copy)]
enum MappingExpectation {
    Architecture(Architecture),
    DisplayAbsent,
    DisplayPresent(&'static str),
    Version {
        major: u32,
        minor: u32,
        patch: u32,
        prerelease: Option<&'static str>,
    },
    Memory(LimitExpectation),
    Cpu(LimitExpectation),
    Storage(LimitExpectation),
    BackendEntrypoint {
        backend: ExecutionBackend,
        entrypoint: EntrypointExpectation,
    },
    BackendArchitecture {
        backend: ExecutionBackend,
        architecture: Architecture,
        entrypoint: EntrypointExpectation,
    },
    AllResources {
        backend: ExecutionBackend,
        entrypoint: EntrypointExpectation,
    },
    ResourceCombination {
        memory: Option<u64>,
        cpu: Option<u32>,
        storage: Option<u64>,
    },
    Dependencies {
        provided_source: &'static [&'static str],
        provided_canonical: &'static [&'static str],
        required_source: &'static [DependencyExpectation],
        required_canonical: &'static [DependencyExpectation],
    },
    NearMax,
    Identity {
        component_id: &'static str,
        major: u32,
        minor: u32,
        patch: u32,
    },
}

struct MappingCase {
    name: &'static str,
    source: SourceManifestV2,
    expectation: MappingExpectation,
}

const EMPTY_PROVIDED: &[&str] = &[];
const PROVIDED_ALPHA: &[&str] = &["org.example.service.alpha"];
const PROVIDED_ALPHA_BETA: &[&str] = &["org.example.service.alpha", "org.example.service.beta"];
const PROVIDED_BETA_ALPHA: &[&str] = &["org.example.service.beta", "org.example.service.alpha"];
const PROVIDED_ALPHA_BETA_GAMMA: &[&str] = &[
    "org.example.service.alpha",
    "org.example.service.beta",
    "org.example.service.gamma",
];
const PROVIDED_ZETA_ALPHA_MU: &[&str] = &[
    "org.example.service.zeta",
    "org.example.service.alpha",
    "org.example.service.mu",
];
const PROVIDED_MAX: &[&str] = &[
    "org.example.service.s00",
    "org.example.service.s01",
    "org.example.service.s02",
    "org.example.service.s03",
    "org.example.service.s04",
    "org.example.service.s05",
    "org.example.service.s06",
    "org.example.service.s07",
    "org.example.service.s08",
    "org.example.service.s09",
    "org.example.service.s10",
    "org.example.service.s11",
    "org.example.service.s12",
    "org.example.service.s13",
    "org.example.service.s14",
    "org.example.service.s15",
];

const REQUIRED_EMPTY: &[DependencyExpectation] = &[];
const REQUIRED_SERVICE_ALPHA: &[DependencyExpectation] =
    &[DependencyExpectation::Service("org.example.service.alpha")];
const REQUIRED_SERVICE_LOGGING: &[DependencyExpectation] = &[DependencyExpectation::Service(
    "org.example.service.logging",
)];
const REQUIRED_COMPONENT_HELPER: &[DependencyExpectation] =
    &[DependencyExpectation::Component("org.example.helper")];
const REQUIRED_MIXED: &[DependencyExpectation] = &[
    DependencyExpectation::Service("org.example.service.alpha"),
    DependencyExpectation::Component("org.example.helper"),
];
const REQUIRED_MIXED_REVERSE: &[DependencyExpectation] = &[
    DependencyExpectation::Component("org.example.helper"),
    DependencyExpectation::Service("org.example.service.alpha"),
];
const REQUIRED_TWO_SORTED: &[DependencyExpectation] = &[
    DependencyExpectation::Service("org.example.service.alpha"),
    DependencyExpectation::Component("org.example.component.zeta"),
];
const REQUIRED_TWO_REVERSE: &[DependencyExpectation] = &[
    DependencyExpectation::Component("org.example.component.zeta"),
    DependencyExpectation::Service("org.example.service.alpha"),
];
const REQUIRED_SAME_TEXT: &[DependencyExpectation] = &[
    DependencyExpectation::Service("org.example.same"),
    DependencyExpectation::Component("org.example.same"),
];
const REQUIRED_MAX_CANONICAL: &[DependencyExpectation] = &[
    DependencyExpectation::Service("org.example.service.s00"),
    DependencyExpectation::Service("org.example.service.s01"),
    DependencyExpectation::Service("org.example.service.s02"),
    DependencyExpectation::Service("org.example.service.s03"),
    DependencyExpectation::Service("org.example.service.s04"),
    DependencyExpectation::Service("org.example.service.s05"),
    DependencyExpectation::Service("org.example.service.s06"),
    DependencyExpectation::Service("org.example.service.s07"),
    DependencyExpectation::Service("org.example.service.s08"),
    DependencyExpectation::Service("org.example.service.s09"),
    DependencyExpectation::Service("org.example.service.s10"),
    DependencyExpectation::Service("org.example.service.s11"),
    DependencyExpectation::Service("org.example.service.s12"),
    DependencyExpectation::Service("org.example.service.s13"),
    DependencyExpectation::Service("org.example.service.s14"),
    DependencyExpectation::Service("org.example.service.s15"),
    DependencyExpectation::Component("org.example.component.c00"),
    DependencyExpectation::Component("org.example.component.c01"),
    DependencyExpectation::Component("org.example.component.c02"),
    DependencyExpectation::Component("org.example.component.c03"),
    DependencyExpectation::Component("org.example.component.c04"),
    DependencyExpectation::Component("org.example.component.c05"),
    DependencyExpectation::Component("org.example.component.c06"),
    DependencyExpectation::Component("org.example.component.c07"),
    DependencyExpectation::Component("org.example.component.c08"),
    DependencyExpectation::Component("org.example.component.c09"),
    DependencyExpectation::Component("org.example.component.c10"),
    DependencyExpectation::Component("org.example.component.c11"),
    DependencyExpectation::Component("org.example.component.c12"),
    DependencyExpectation::Component("org.example.component.c13"),
    DependencyExpectation::Component("org.example.component.c14"),
    DependencyExpectation::Component("org.example.component.c15"),
];

fn provided(values: &[&str]) -> ProvidedServiceDeclarations {
    let ids = values
        .iter()
        .map(|value| ServiceId::new(value).unwrap())
        .collect::<Vec<_>>();
    ProvidedServiceDeclarations::try_from_slice(&ids).unwrap()
}

fn dependency(value: DependencyExpectation) -> DependencyId {
    match value {
        DependencyExpectation::Service(value) => {
            DependencyId::from_service(ServiceId::new(value).unwrap())
        }
        DependencyExpectation::Component(value) => {
            DependencyId::from_component(ComponentId::new(value).unwrap())
        }
    }
}

fn required(values: &[DependencyExpectation]) -> RequiredDependencyDeclarations {
    let ids = values.iter().copied().map(dependency).collect::<Vec<_>>();
    RequiredDependencyDeclarations::try_from_slice(&ids).unwrap()
}

fn base_parts(component_id: &str) -> SourceManifestV2Parts {
    SourceManifestV2Parts {
        manifest_version: ManifestVersion::new(2, 0).unwrap(),
        component_id: ComponentId::new(component_id).unwrap(),
        display_name: None,
        component_version: ComponentVersion::new(1, 0, 0).unwrap(),
        architecture: Architecture::X86_64,
        execution_backend: ExecutionBackend::Native,
        entrypoint: SourceEntrypoint::Native(NativeSymbol::new("main").unwrap()),
        memory_limit: OptionalLimit::Unspecified,
        cpu_limit: OptionalLimit::Unspecified,
        storage_limit: OptionalLimit::Unspecified,
        service_dependencies: ServiceDependencyDeclarations::new(
            provided(EMPTY_PROVIDED),
            required(REQUIRED_EMPTY),
        ),
    }
}

fn mapping_case(
    name: &'static str,
    parts: SourceManifestV2Parts,
    expectation: MappingExpectation,
) -> MappingCase {
    MappingCase {
        name,
        source: SourceManifestV2::try_from_parts(parts).unwrap(),
        expectation,
    }
}

fn case_minimal_native() -> MappingCase {
    mapping_case(
        "minimal_native",
        base_parts("org.example.mapping.minimal.native"),
        MappingExpectation::BackendEntrypoint {
            backend: ExecutionBackend::Native,
            entrypoint: EntrypointExpectation::Native("main"),
        },
    )
}

fn case_minimal_linux() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.minimal.linux");
    parts.execution_backend = ExecutionBackend::LinuxGuest;
    parts.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new("/bin/minimal").unwrap());
    mapping_case(
        "minimal_linux",
        parts,
        MappingExpectation::BackendEntrypoint {
            backend: ExecutionBackend::LinuxGuest,
            entrypoint: EntrypointExpectation::Linux("/bin/minimal"),
        },
    )
}

fn case_architecture_x86_64() -> MappingCase {
    mapping_case(
        "architecture_x86_64",
        base_parts("org.example.mapping.arch.x86"),
        MappingExpectation::Architecture(Architecture::X86_64),
    )
}

fn case_architecture_aarch64() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.arch.aarch64");
    parts.architecture = Architecture::Aarch64;
    mapping_case(
        "architecture_aarch64",
        parts,
        MappingExpectation::Architecture(Architecture::Aarch64),
    )
}

fn case_architecture_independent() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.arch.independent");
    parts.architecture = Architecture::ArchitectureIndependent;
    mapping_case(
        "architecture_independent",
        parts,
        MappingExpectation::Architecture(Architecture::ArchitectureIndependent),
    )
}

fn case_display_absent() -> MappingCase {
    mapping_case(
        "display_absent",
        base_parts("org.example.mapping.display.absent"),
        MappingExpectation::DisplayAbsent,
    )
}

fn case_display_ascii() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.display.ascii");
    parts.display_name = Some(DisplayName::new("Matrix ASCII").unwrap());
    mapping_case(
        "display_ascii",
        parts,
        MappingExpectation::DisplayPresent("Matrix ASCII"),
    )
}

fn case_display_utf8() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.display.utf8");
    parts.display_name = Some(DisplayName::new("Matriz UTF-8 Ω").unwrap());
    mapping_case(
        "display_utf8",
        parts,
        MappingExpectation::DisplayPresent("Matriz UTF-8 Ω"),
    )
}

fn case_display_near_max() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.display.nearmax");
    parts.display_name = Some(DisplayName::new(&"D".repeat(96)).unwrap());
    mapping_case(
        "display_near_max",
        parts,
        MappingExpectation::DisplayPresent("DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD"),
    )
}

fn case_release_version() -> MappingCase {
    mapping_case(
        "release_version",
        base_parts("org.example.mapping.version.release"),
        MappingExpectation::Version {
            major: 1,
            minor: 0,
            patch: 0,
            prerelease: None,
        },
    )
}

fn case_prerelease_version() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.version.prerelease");
    parts.component_version = ComponentVersion::with_prerelease(1, 2, 3, Some("rc.1")).unwrap();
    mapping_case(
        "prerelease_version",
        parts,
        MappingExpectation::Version {
            major: 1,
            minor: 2,
            patch: 3,
            prerelease: Some("rc.1"),
        },
    )
}

fn case_prerelease_near_max() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.version.prerelease.max");
    parts.component_version = ComponentVersion::with_prerelease(
        999_999_999,
        999_999_999,
        999_999_999,
        Some("pppppppppppppppppppppppppppppppp"),
    )
    .unwrap();
    mapping_case(
        "prerelease_near_max",
        parts,
        MappingExpectation::Version {
            major: 999_999_999,
            minor: 999_999_999,
            patch: 999_999_999,
            prerelease: Some("pppppppppppppppppppppppppppppppp"),
        },
    )
}

fn case_version_major_variant() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.version.major");
    parts.component_version = ComponentVersion::new(9, 0, 0).unwrap();
    mapping_case(
        "version_major_variant",
        parts,
        MappingExpectation::Version {
            major: 9,
            minor: 0,
            patch: 0,
            prerelease: None,
        },
    )
}

fn case_version_minor_variant() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.version.minor");
    parts.component_version = ComponentVersion::new(1, 9, 0).unwrap();
    mapping_case(
        "version_minor_variant",
        parts,
        MappingExpectation::Version {
            major: 1,
            minor: 9,
            patch: 0,
            prerelease: None,
        },
    )
}

fn case_version_patch_variant() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.version.patch");
    parts.component_version = ComponentVersion::new(1, 0, 9).unwrap();
    mapping_case(
        "version_patch_variant",
        parts,
        MappingExpectation::Version {
            major: 1,
            minor: 0,
            patch: 9,
            prerelease: None,
        },
    )
}

fn case_memory_absent() -> MappingCase {
    mapping_case(
        "memory_absent",
        base_parts("org.example.mapping.memory.absent"),
        MappingExpectation::Memory(LimitExpectation::Absent),
    )
}

fn case_memory_present() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.memory.present");
    parts.memory_limit = OptionalLimit::Limited(ByteCount::new(4096).unwrap());
    mapping_case(
        "memory_present",
        parts,
        MappingExpectation::Memory(LimitExpectation::Bytes(4096)),
    )
}

fn case_memory_max() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.memory.max");
    parts.memory_limit = OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap());
    mapping_case(
        "memory_max",
        parts,
        MappingExpectation::Memory(LimitExpectation::Bytes(u64::MAX)),
    )
}

fn case_cpu_absent() -> MappingCase {
    mapping_case(
        "cpu_absent",
        base_parts("org.example.mapping.cpu.absent"),
        MappingExpectation::Cpu(LimitExpectation::Absent),
    )
}

fn case_cpu_present() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.cpu.present");
    parts.cpu_limit = OptionalLimit::Limited(MilliCores::new(750).unwrap());
    mapping_case(
        "cpu_present",
        parts,
        MappingExpectation::Cpu(LimitExpectation::MilliCores(750)),
    )
}

fn case_cpu_max() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.cpu.max");
    parts.cpu_limit = OptionalLimit::Limited(MilliCores::new(u32::MAX).unwrap());
    mapping_case(
        "cpu_max",
        parts,
        MappingExpectation::Cpu(LimitExpectation::MilliCores(u32::MAX)),
    )
}

fn case_storage_absent() -> MappingCase {
    mapping_case(
        "storage_absent",
        base_parts("org.example.mapping.storage.absent"),
        MappingExpectation::Storage(LimitExpectation::Absent),
    )
}

fn case_storage_present() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.storage.present");
    parts.storage_limit = OptionalLimit::Limited(ByteCount::new(8192).unwrap());
    mapping_case(
        "storage_present",
        parts,
        MappingExpectation::Storage(LimitExpectation::Bytes(8192)),
    )
}

fn case_storage_max() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.storage.max");
    parts.storage_limit = OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap());
    mapping_case(
        "storage_max",
        parts,
        MappingExpectation::Storage(LimitExpectation::Bytes(u64::MAX)),
    )
}

fn case_memory_cpu_present() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.resources.memory.cpu");
    parts.memory_limit = OptionalLimit::Limited(ByteCount::new(1024).unwrap());
    parts.cpu_limit = OptionalLimit::Limited(MilliCores::new(500).unwrap());
    mapping_case(
        "memory_cpu_present",
        parts,
        MappingExpectation::ResourceCombination {
            memory: Some(1024),
            cpu: Some(500),
            storage: None,
        },
    )
}

fn case_storage_cpu_present() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.resources.storage.cpu");
    parts.storage_limit = OptionalLimit::Limited(ByteCount::new(2048).unwrap());
    parts.cpu_limit = OptionalLimit::Limited(MilliCores::new(500).unwrap());
    mapping_case(
        "storage_cpu_present",
        parts,
        MappingExpectation::ResourceCombination {
            memory: None,
            cpu: Some(500),
            storage: Some(2048),
        },
    )
}

fn case_all_resources_native() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.resources.all.native");
    parts.display_name = Some(DisplayName::new("All resources native").unwrap());
    parts.memory_limit = OptionalLimit::Limited(ByteCount::new(1024).unwrap());
    parts.cpu_limit = OptionalLimit::Limited(MilliCores::new(500).unwrap());
    parts.storage_limit = OptionalLimit::Limited(ByteCount::new(2048).unwrap());
    mapping_case(
        "all_resources_native",
        parts,
        MappingExpectation::AllResources {
            backend: ExecutionBackend::Native,
            entrypoint: EntrypointExpectation::Native("main"),
        },
    )
}

fn case_all_resources_linux() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.resources.all.linux");
    parts.display_name = Some(DisplayName::new("All resources linux").unwrap());
    parts.memory_limit = OptionalLimit::Limited(ByteCount::new(1024).unwrap());
    parts.cpu_limit = OptionalLimit::Limited(MilliCores::new(500).unwrap());
    parts.storage_limit = OptionalLimit::Limited(ByteCount::new(2048).unwrap());
    parts.execution_backend = ExecutionBackend::LinuxGuest;
    parts.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new("/usr/bin/all").unwrap());
    mapping_case(
        "all_resources_linux",
        parts,
        MappingExpectation::AllResources {
            backend: ExecutionBackend::LinuxGuest,
            entrypoint: EntrypointExpectation::Linux("/usr/bin/all"),
        },
    )
}

fn dependency_case(
    name: &'static str,
    component_id: &'static str,
    provided_source: &'static [&'static str],
    provided_canonical: &'static [&'static str],
    required_source: &'static [DependencyExpectation],
    required_canonical: &'static [DependencyExpectation],
) -> MappingCase {
    let mut parts = base_parts(component_id);
    parts.service_dependencies =
        ServiceDependencyDeclarations::new(provided(provided_source), required(required_source));
    mapping_case(
        name,
        parts,
        MappingExpectation::Dependencies {
            provided_source,
            provided_canonical,
            required_source,
            required_canonical,
        },
    )
}

fn case_provided_empty() -> MappingCase {
    dependency_case(
        "provided_empty",
        "org.example.mapping.provided.empty",
        EMPTY_PROVIDED,
        EMPTY_PROVIDED,
        REQUIRED_EMPTY,
        REQUIRED_EMPTY,
    )
}

fn case_provided_one() -> MappingCase {
    dependency_case(
        "provided_one",
        "org.example.mapping.provided.one",
        PROVIDED_ALPHA,
        PROVIDED_ALPHA,
        REQUIRED_EMPTY,
        REQUIRED_EMPTY,
    )
}

fn case_provided_multiple() -> MappingCase {
    dependency_case(
        "provided_multiple",
        "org.example.mapping.provided.multiple",
        PROVIDED_ALPHA_BETA_GAMMA,
        PROVIDED_ALPHA_BETA_GAMMA,
        REQUIRED_EMPTY,
        REQUIRED_EMPTY,
    )
}

fn case_provided_max() -> MappingCase {
    dependency_case(
        "provided_max",
        "org.example.mapping.provided.max",
        PROVIDED_MAX,
        PROVIDED_MAX,
        REQUIRED_EMPTY,
        REQUIRED_EMPTY,
    )
}

fn case_provided_two_sorted() -> MappingCase {
    dependency_case(
        "provided_two_sorted",
        "org.example.mapping.provided.two.sorted",
        PROVIDED_ALPHA_BETA,
        PROVIDED_ALPHA_BETA,
        REQUIRED_EMPTY,
        REQUIRED_EMPTY,
    )
}

fn case_provided_two_reverse() -> MappingCase {
    dependency_case(
        "provided_two_reverse",
        "org.example.mapping.provided.two.reverse",
        PROVIDED_BETA_ALPHA,
        PROVIDED_ALPHA_BETA,
        REQUIRED_EMPTY,
        REQUIRED_EMPTY,
    )
}

fn case_required_service() -> MappingCase {
    dependency_case(
        "required_service",
        "org.example.mapping.required.service",
        EMPTY_PROVIDED,
        EMPTY_PROVIDED,
        REQUIRED_SERVICE_LOGGING,
        REQUIRED_SERVICE_LOGGING,
    )
}

fn case_required_component() -> MappingCase {
    dependency_case(
        "required_component",
        "org.example.mapping.required.component",
        EMPTY_PROVIDED,
        EMPTY_PROVIDED,
        REQUIRED_COMPONENT_HELPER,
        REQUIRED_COMPONENT_HELPER,
    )
}

fn case_required_mixed() -> MappingCase {
    dependency_case(
        "required_mixed",
        "org.example.mapping.required.mixed",
        EMPTY_PROVIDED,
        EMPTY_PROVIDED,
        REQUIRED_MIXED,
        REQUIRED_MIXED,
    )
}

fn case_required_max() -> MappingCase {
    dependency_case(
        "required_max",
        "org.example.mapping.required.max",
        EMPTY_PROVIDED,
        EMPTY_PROVIDED,
        REQUIRED_MAX_CANONICAL,
        REQUIRED_MAX_CANONICAL,
    )
}

fn case_required_two_sorted() -> MappingCase {
    dependency_case(
        "required_two_sorted",
        "org.example.mapping.required.two.sorted",
        EMPTY_PROVIDED,
        EMPTY_PROVIDED,
        REQUIRED_TWO_SORTED,
        REQUIRED_TWO_SORTED,
    )
}

fn case_required_two_reverse() -> MappingCase {
    dependency_case(
        "required_two_reverse",
        "org.example.mapping.required.two.reverse",
        EMPTY_PROVIDED,
        EMPTY_PROVIDED,
        REQUIRED_TWO_REVERSE,
        REQUIRED_TWO_SORTED,
    )
}

fn case_same_text_service_component() -> MappingCase {
    dependency_case(
        "same_text_service_component",
        "org.example.mapping.required.same.text",
        EMPTY_PROVIDED,
        EMPTY_PROVIDED,
        REQUIRED_SAME_TEXT,
        REQUIRED_SAME_TEXT,
    )
}

fn case_provided_and_required_same_service() -> MappingCase {
    dependency_case(
        "provided_and_required_same_service",
        "org.example.mapping.dependencies.same.service",
        PROVIDED_ALPHA,
        PROVIDED_ALPHA,
        REQUIRED_SERVICE_ALPHA,
        REQUIRED_SERVICE_ALPHA,
    )
}

fn case_mixed_service_first() -> MappingCase {
    dependency_case(
        "mixed_service_first",
        "org.example.mapping.required.mixed.service.first",
        EMPTY_PROVIDED,
        EMPTY_PROVIDED,
        REQUIRED_MIXED,
        REQUIRED_MIXED,
    )
}

fn case_mixed_component_first() -> MappingCase {
    dependency_case(
        "mixed_component_first",
        "org.example.mapping.required.mixed.component.first",
        EMPTY_PROVIDED,
        EMPTY_PROVIDED,
        REQUIRED_MIXED_REVERSE,
        REQUIRED_MIXED,
    )
}

fn case_empty_required_nonempty_provided() -> MappingCase {
    dependency_case(
        "empty_required_nonempty_provided",
        "org.example.mapping.dependencies.provided.only",
        PROVIDED_ALPHA,
        PROVIDED_ALPHA,
        REQUIRED_EMPTY,
        REQUIRED_EMPTY,
    )
}

fn case_nonempty_required_empty_provided() -> MappingCase {
    dependency_case(
        "nonempty_required_empty_provided",
        "org.example.mapping.dependencies.required.only",
        EMPTY_PROVIDED,
        EMPTY_PROVIDED,
        REQUIRED_SERVICE_ALPHA,
        REQUIRED_SERVICE_ALPHA,
    )
}

fn case_provided_source_order() -> MappingCase {
    dependency_case(
        "provided_source_order",
        "org.example.mapping.order.provided",
        PROVIDED_ZETA_ALPHA_MU,
        &[
            "org.example.service.alpha",
            "org.example.service.mu",
            "org.example.service.zeta",
        ],
        REQUIRED_EMPTY,
        REQUIRED_EMPTY,
    )
}

fn case_required_source_order() -> MappingCase {
    dependency_case(
        "required_source_order",
        "org.example.mapping.order.required",
        EMPTY_PROVIDED,
        EMPTY_PROVIDED,
        REQUIRED_MIXED_REVERSE,
        REQUIRED_MIXED,
    )
}

fn case_source_order_permutations() -> MappingCase {
    dependency_case(
        "source_order_permutations",
        "org.example.mapping.order.permutations",
        PROVIDED_BETA_ALPHA,
        PROVIDED_ALPHA_BETA,
        REQUIRED_TWO_REVERSE,
        REQUIRED_TWO_SORTED,
    )
}

fn case_native_target() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.target.native");
    parts.entrypoint = SourceEntrypoint::Native(NativeSymbol::new("worker").unwrap());
    mapping_case(
        "native_target",
        parts,
        MappingExpectation::BackendEntrypoint {
            backend: ExecutionBackend::Native,
            entrypoint: EntrypointExpectation::Native("worker"),
        },
    )
}

fn case_linux_target() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.target.linux");
    parts.execution_backend = ExecutionBackend::LinuxGuest;
    parts.entrypoint =
        SourceEntrypoint::Linux(LinuxGuestExecutable::new("/usr/bin/target").unwrap());
    mapping_case(
        "linux_target",
        parts,
        MappingExpectation::BackendEntrypoint {
            backend: ExecutionBackend::LinuxGuest,
            entrypoint: EntrypointExpectation::Linux("/usr/bin/target"),
        },
    )
}

fn case_native_architecture_independent() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.native.independent");
    parts.architecture = Architecture::ArchitectureIndependent;
    mapping_case(
        "native_architecture_independent",
        parts,
        MappingExpectation::BackendArchitecture {
            backend: ExecutionBackend::Native,
            architecture: Architecture::ArchitectureIndependent,
            entrypoint: EntrypointExpectation::Native("main"),
        },
    )
}

fn case_linux_aarch64() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.linux.aarch64");
    parts.architecture = Architecture::Aarch64;
    parts.execution_backend = ExecutionBackend::LinuxGuest;
    parts.entrypoint =
        SourceEntrypoint::Linux(LinuxGuestExecutable::new("/usr/bin/aarch64").unwrap());
    mapping_case(
        "linux_aarch64",
        parts,
        MappingExpectation::BackendArchitecture {
            backend: ExecutionBackend::LinuxGuest,
            architecture: Architecture::Aarch64,
            entrypoint: EntrypointExpectation::Linux("/usr/bin/aarch64"),
        },
    )
}

fn case_near_max_base_fields() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.near.max.base");
    parts.display_name = Some(DisplayName::new(&"N".repeat(90)).unwrap());
    parts.component_version =
        ComponentVersion::with_prerelease(999_999_999, 999_999_999, 999_999_999, Some("p.32"))
            .unwrap();
    parts.memory_limit = OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap());
    parts.cpu_limit = OptionalLimit::Limited(MilliCores::new(u32::MAX).unwrap());
    parts.storage_limit = OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap());
    mapping_case("near_max_base_fields", parts, MappingExpectation::NearMax)
}

fn case_identity_variant() -> MappingCase {
    let mut parts = base_parts("org.example.mapping.identity.variant");
    parts.component_version = ComponentVersion::new(4, 5, 6).unwrap();
    mapping_case(
        "identity_variant",
        parts,
        MappingExpectation::Identity {
            component_id: "org.example.mapping.identity.variant",
            major: 4,
            minor: 5,
            patch: 6,
        },
    )
}

fn mapping_cases() -> Vec<MappingCase> {
    vec![
        case_minimal_native(),
        case_minimal_linux(),
        case_architecture_x86_64(),
        case_architecture_aarch64(),
        case_architecture_independent(),
        case_display_absent(),
        case_display_ascii(),
        case_display_utf8(),
        case_display_near_max(),
        case_release_version(),
        case_prerelease_version(),
        case_prerelease_near_max(),
        case_version_major_variant(),
        case_version_minor_variant(),
        case_version_patch_variant(),
        case_memory_absent(),
        case_memory_present(),
        case_memory_max(),
        case_cpu_absent(),
        case_cpu_present(),
        case_cpu_max(),
        case_storage_absent(),
        case_storage_present(),
        case_storage_max(),
        case_memory_cpu_present(),
        case_storage_cpu_present(),
        case_all_resources_native(),
        case_all_resources_linux(),
        case_provided_empty(),
        case_provided_one(),
        case_provided_multiple(),
        case_provided_max(),
        case_provided_two_sorted(),
        case_provided_two_reverse(),
        case_required_service(),
        case_required_component(),
        case_required_mixed(),
        case_required_max(),
        case_required_two_sorted(),
        case_required_two_reverse(),
        case_same_text_service_component(),
        case_provided_and_required_same_service(),
        case_mixed_service_first(),
        case_mixed_component_first(),
        case_empty_required_nonempty_provided(),
        case_nonempty_required_empty_provided(),
        case_provided_source_order(),
        case_required_source_order(),
        case_source_order_permutations(),
        case_native_target(),
        case_linux_target(),
        case_native_architecture_independent(),
        case_linux_aarch64(),
        case_near_max_base_fields(),
        case_identity_variant(),
    ]
}

fn assert_limit(actual: OptionalLimit<ByteCount>, expected: LimitExpectation, name: &str) {
    match expected {
        LimitExpectation::Absent => assert_eq!(actual, OptionalLimit::Unspecified, "{name}"),
        LimitExpectation::Bytes(value) => {
            assert_eq!(
                actual,
                OptionalLimit::Limited(ByteCount::new(value).unwrap()),
                "{name}"
            )
        }
        LimitExpectation::MilliCores(_) => panic!("byte limit received CPU expectation: {name}"),
    }
}

fn assert_cpu(actual: OptionalLimit<MilliCores>, expected: LimitExpectation, name: &str) {
    match expected {
        LimitExpectation::Absent => assert_eq!(actual, OptionalLimit::Unspecified, "{name}"),
        LimitExpectation::MilliCores(value) => assert_eq!(
            actual,
            OptionalLimit::Limited(MilliCores::new(value).unwrap()),
            "{name}"
        ),
        LimitExpectation::Bytes(_) => panic!("CPU limit received byte expectation: {name}"),
    }
}

fn assert_entrypoint(
    backend: ExecutionBackend,
    entrypoint: SourceEntrypoint,
    expected_backend: ExecutionBackend,
    expected_entrypoint: EntrypointExpectation,
    name: &str,
) {
    assert_eq!(backend, expected_backend, "{name}");
    match (entrypoint, expected_entrypoint) {
        (SourceEntrypoint::Native(symbol), EntrypointExpectation::Native(expected)) => {
            assert_eq!(symbol, NativeSymbol::new(expected).unwrap(), "{name}");
        }
        (SourceEntrypoint::Linux(path), EntrypointExpectation::Linux(expected)) => {
            assert_eq!(path, LinuxGuestExecutable::new(expected).unwrap(), "{name}");
        }
        _ => panic!("entrypoint expectation mismatch: {name}"),
    }
}

fn assert_dependency_expectations(
    actual: impl Iterator<Item = DependencyId>,
    expected: &[DependencyExpectation],
    name: &str,
) {
    let actual = actual.collect::<Vec<_>>();
    let expected = expected.iter().copied().map(dependency).collect::<Vec<_>>();
    assert_eq!(actual, expected, "{name}");
}

fn assert_focus(
    case: &MappingCase,
    validated: &crate::component_manifest_validate::ValidatedManifestV2,
    canonical: &crate::component_manifest_canonical::CanonicalManifestV2,
) {
    match case.expectation {
        MappingExpectation::Architecture(expected) => {
            assert_eq!(case.source.architecture(), expected, "{}", case.name);
            assert_eq!(validated.architecture(), expected, "{}", case.name);
            assert_eq!(canonical.architecture(), expected, "{}", case.name);
        }
        MappingExpectation::DisplayAbsent => {
            assert_eq!(case.source.display_name(), None, "{}", case.name);
            assert_eq!(validated.display_name(), None, "{}", case.name);
            assert_eq!(canonical.display_name(), None, "{}", case.name);
        }
        MappingExpectation::DisplayPresent(expected) => {
            let expected = DisplayName::new(expected).unwrap();
            assert_eq!(case.source.display_name(), Some(expected), "{}", case.name);
            assert_eq!(validated.display_name(), Some(expected), "{}", case.name);
            assert_eq!(canonical.display_name(), Some(expected), "{}", case.name);
        }
        MappingExpectation::Version {
            major,
            minor,
            patch,
            prerelease,
        } => {
            let expected =
                ComponentVersion::with_prerelease(major, minor, patch, prerelease).unwrap();
            assert_eq!(case.source.component_version(), expected, "{}", case.name);
            assert_eq!(validated.component_version(), expected, "{}", case.name);
            assert_eq!(canonical.component_version(), expected, "{}", case.name);
        }
        MappingExpectation::Memory(expected) => {
            assert_limit(case.source.memory_limit(), expected, case.name);
            assert_limit(validated.memory_limit(), expected, case.name);
            assert_limit(canonical.resource_limits().memory(), expected, case.name);
        }
        MappingExpectation::Cpu(expected) => {
            assert_cpu(case.source.cpu_limit(), expected, case.name);
            assert_cpu(validated.cpu_limit(), expected, case.name);
            assert_cpu(canonical.resource_limits().cpu(), expected, case.name);
        }
        MappingExpectation::Storage(expected) => {
            assert_limit(case.source.storage_limit(), expected, case.name);
            assert_limit(validated.storage_limit(), expected, case.name);
            assert_limit(canonical.resource_limits().storage(), expected, case.name);
        }
        MappingExpectation::BackendEntrypoint {
            backend,
            entrypoint,
        } => {
            assert_entrypoint(
                case.source.execution_backend(),
                case.source.entrypoint(),
                backend,
                entrypoint,
                case.name,
            );
            assert_entrypoint(
                validated.execution_backend(),
                validated.entrypoint(),
                backend,
                entrypoint,
                case.name,
            );
        }
        MappingExpectation::BackendArchitecture {
            backend,
            architecture,
            entrypoint,
        } => {
            assert_eq!(case.source.architecture(), architecture, "{}", case.name);
            assert_eq!(validated.architecture(), architecture, "{}", case.name);
            assert_eq!(canonical.architecture(), architecture, "{}", case.name);
            assert_entrypoint(
                case.source.execution_backend(),
                case.source.entrypoint(),
                backend,
                entrypoint,
                case.name,
            );
        }
        MappingExpectation::AllResources {
            backend,
            entrypoint,
        } => {
            assert_entrypoint(
                case.source.execution_backend(),
                case.source.entrypoint(),
                backend,
                entrypoint,
                case.name,
            );
            assert_ne!(
                case.source.memory_limit(),
                OptionalLimit::Unspecified,
                "{}",
                case.name
            );
            assert_ne!(
                case.source.cpu_limit(),
                OptionalLimit::Unspecified,
                "{}",
                case.name
            );
            assert_ne!(
                case.source.storage_limit(),
                OptionalLimit::Unspecified,
                "{}",
                case.name
            );
        }
        MappingExpectation::ResourceCombination {
            memory,
            cpu,
            storage,
        } => {
            let memory = memory.map_or(LimitExpectation::Absent, LimitExpectation::Bytes);
            let cpu = cpu.map_or(LimitExpectation::Absent, LimitExpectation::MilliCores);
            let storage = storage.map_or(LimitExpectation::Absent, LimitExpectation::Bytes);
            assert_limit(case.source.memory_limit(), memory, case.name);
            assert_cpu(case.source.cpu_limit(), cpu, case.name);
            assert_limit(case.source.storage_limit(), storage, case.name);
            assert_limit(validated.memory_limit(), memory, case.name);
            assert_cpu(validated.cpu_limit(), cpu, case.name);
            assert_limit(validated.storage_limit(), storage, case.name);
            assert_limit(canonical.resource_limits().memory(), memory, case.name);
            assert_cpu(canonical.resource_limits().cpu(), cpu, case.name);
            assert_limit(canonical.resource_limits().storage(), storage, case.name);
        }
        MappingExpectation::Dependencies {
            provided_source,
            provided_canonical,
            required_source,
            required_canonical,
        } => {
            assert_dependency_expectations(
                case.source
                    .service_dependencies()
                    .provided()
                    .iter()
                    .map(DependencyId::from_service),
                &provided_source
                    .iter()
                    .map(|value| DependencyExpectation::Service(value))
                    .collect::<Vec<_>>(),
                case.name,
            );
            assert_dependency_expectations(
                validated
                    .service_dependencies()
                    .provided_iter()
                    .map(DependencyId::from_service),
                &provided_canonical
                    .iter()
                    .map(|value| DependencyExpectation::Service(value))
                    .collect::<Vec<_>>(),
                case.name,
            );
            assert_dependency_expectations(
                case.source.service_dependencies().required().iter(),
                required_source,
                case.name,
            );
            assert_dependency_expectations(
                canonical.service_dependencies().required_iter(),
                required_canonical,
                case.name,
            );
        }
        MappingExpectation::NearMax => {
            assert_eq!(
                case.source.display_name().unwrap().as_str().len(),
                90,
                "{}",
                case.name
            );
            assert_eq!(
                case.source.component_version().prerelease_str().len(),
                4,
                "{}",
                case.name
            );
            assert_eq!(
                case.source.memory_limit(),
                OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap()),
                "{}",
                case.name
            );
            assert_eq!(
                case.source.cpu_limit(),
                OptionalLimit::Limited(MilliCores::new(u32::MAX).unwrap()),
                "{}",
                case.name
            );
            assert_eq!(
                case.source.storage_limit(),
                OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap()),
                "{}",
                case.name
            );
        }
        MappingExpectation::Identity {
            component_id,
            major,
            minor,
            patch,
        } => {
            assert_eq!(
                case.source.component_id(),
                ComponentId::new(component_id).unwrap(),
                "{}",
                case.name
            );
            assert_eq!(
                case.source.component_version().major(),
                major,
                "{}",
                case.name
            );
            assert_eq!(
                case.source.component_version().minor(),
                minor,
                "{}",
                case.name
            );
            assert_eq!(
                case.source.component_version().patch(),
                patch,
                "{}",
                case.name
            );
            assert_eq!(
                canonical.component_id(),
                ComponentId::new(component_id).unwrap(),
                "{}",
                case.name
            );
        }
    }
}

fn assert_mapping(case: &MappingCase) {
    let validated = validate_manifest_v2(&case.source).unwrap();
    let canonical = canonicalize_v2(&validated);

    assert_eq!(
        validated.manifest_version(),
        case.source.manifest_version(),
        "{}",
        case.name
    );
    assert_eq!(
        validated.component_id(),
        case.source.component_id(),
        "{}",
        case.name
    );
    assert_eq!(
        validated.component_version(),
        case.source.component_version(),
        "{}",
        case.name
    );
    assert_eq!(
        validated.display_name(),
        case.source.display_name(),
        "{}",
        case.name
    );
    assert_eq!(
        validated.architecture(),
        case.source.architecture(),
        "{}",
        case.name
    );
    assert_eq!(
        validated.execution_backend(),
        case.source.execution_backend(),
        "{}",
        case.name
    );
    assert_eq!(
        validated.entrypoint(),
        case.source.entrypoint(),
        "{}",
        case.name
    );
    assert_eq!(
        validated.memory_limit(),
        case.source.memory_limit(),
        "{}",
        case.name
    );
    assert_eq!(
        validated.cpu_limit(),
        case.source.cpu_limit(),
        "{}",
        case.name
    );
    assert_eq!(
        validated.storage_limit(),
        case.source.storage_limit(),
        "{}",
        case.name
    );

    assert_eq!(
        canonical.manifest_version(),
        case.source.manifest_version(),
        "{}",
        case.name
    );
    assert_eq!(
        canonical.component_id(),
        case.source.component_id(),
        "{}",
        case.name
    );
    assert_eq!(
        canonical.component_version(),
        case.source.component_version(),
        "{}",
        case.name
    );
    assert_eq!(
        canonical.display_name(),
        case.source.display_name(),
        "{}",
        case.name
    );
    assert_eq!(
        canonical.architecture(),
        case.source.architecture(),
        "{}",
        case.name
    );
    assert_eq!(
        canonical.execution_backend(),
        case.source.execution_backend(),
        "{}",
        case.name
    );
    assert_eq!(
        canonical.resource_limits().memory(),
        case.source.memory_limit(),
        "{}",
        case.name
    );
    assert_eq!(
        canonical.resource_limits().cpu(),
        case.source.cpu_limit(),
        "{}",
        case.name
    );
    assert_eq!(
        canonical.resource_limits().storage(),
        case.source.storage_limit(),
        "{}",
        case.name
    );

    match (case.source.entrypoint(), canonical.entrypoint()) {
        (SourceEntrypoint::Native(expected), CanonicalEntrypoint::Native(observed)) => {
            assert_eq!(expected, observed, "{}", case.name)
        }
        (SourceEntrypoint::Linux(expected), CanonicalEntrypoint::LinuxGuest(observed)) => {
            assert_eq!(expected, observed, "{}", case.name)
        }
        _ => panic!("entrypoint kind changed: {}", case.name),
    }

    let expected_provided = case
        .source
        .service_dependencies()
        .provided()
        .iter()
        .collect::<Vec<_>>();
    let mut canonical_provided = expected_provided.clone();
    canonical_provided.sort();
    assert_eq!(
        validated
            .service_dependencies()
            .provided_iter()
            .collect::<Vec<_>>(),
        canonical_provided,
        "{}",
        case.name
    );
    assert_eq!(
        canonical
            .service_dependencies()
            .provided_iter()
            .collect::<Vec<_>>(),
        canonical_provided,
        "{}",
        case.name
    );

    let expected_required = case
        .source
        .service_dependencies()
        .required()
        .iter()
        .collect::<Vec<_>>();
    let mut canonical_required = expected_required.clone();
    canonical_required.sort();
    assert_eq!(
        validated
            .service_dependencies()
            .required_iter()
            .collect::<Vec<_>>(),
        canonical_required,
        "{}",
        case.name
    );
    assert_eq!(
        canonical
            .service_dependencies()
            .required_iter()
            .collect::<Vec<_>>(),
        canonical_required,
        "{}",
        case.name
    );

    assert_focus(case, &validated, &canonical);
}

#[test]
fn cm4c_r2_mapping_matrix_has_55_real_named_vectors() {
    let cases = mapping_cases();
    assert_eq!(cases.len(), 55);
    for case in &cases {
        assert_mapping(case);
    }
}

#[test]
fn all_mapping_cases_have_unique_source_manifests() {
    let cases = mapping_cases();
    let mut duplicates = 0usize;
    for left in 0..cases.len() {
        for right in (left + 1)..cases.len() {
            if cases[left].source == cases[right].source {
                duplicates += 1;
                duplicates += 1;
            }
        }
    }
    assert_eq!(duplicates, 0);
    assert!(cases.len() >= 50);
}
