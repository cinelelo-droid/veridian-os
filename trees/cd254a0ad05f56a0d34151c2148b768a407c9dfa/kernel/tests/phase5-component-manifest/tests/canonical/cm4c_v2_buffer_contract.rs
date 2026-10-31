//! CM-4C-R1 complete atomic buffer and tail contract.

use crate::component_manifest_canonical::{canonicalize_v2, encode_v2_into, encoded_len_v2, EncodeError};
use crate::component_manifest_types::{
    Architecture, ByteCount, ComponentId, ComponentVersion, DependencyId, DisplayName,
    ExecutionBackend, LinuxGuestExecutable, ManifestVersion, MilliCores, NativeSymbol,
    OptionalLimit, ProvidedServiceDeclarations, RequiredDependencyDeclarations,
    ServiceDependencyDeclarations, ServiceId, SourceEntrypoint, SourceManifestV2,
    SourceManifestV2Parts,
};
use crate::component_manifest_validate::validate_manifest_v2;

fn make_profile(profile: usize) -> SourceManifestV2 {
    let (component_id, display_name, version, entrypoint, limits) = if profile == 2 {
        let max_id = format!("{}.{}.c", "a".repeat(63), "b".repeat(62));
        let max_path = format!("/{}/{}/{}", "a".repeat(63), "b".repeat(63), "c".repeat(63));
        (
            ComponentId::new(&max_id).unwrap(),
            Some(DisplayName::new(&"D".repeat(96)).unwrap()),
            ComponentVersion::with_prerelease(
                999_999_999,
                999_999_999,
                999_999_999,
                Some(&"p".repeat(32)),
            )
            .unwrap(),
            SourceEntrypoint::Linux(LinuxGuestExecutable::new(&max_path).unwrap()),
            (
                OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap()),
                OptionalLimit::Limited(MilliCores::new(u32::MAX).unwrap()),
                OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap()),
            ),
        )
    } else if profile == 1 {
        (
            ComponentId::new("org.example.mixed").unwrap(),
            Some(DisplayName::new("Mixed profile").unwrap()),
            ComponentVersion::with_prerelease(2, 3, 4, Some("rc.1")).unwrap(),
            SourceEntrypoint::Native(NativeSymbol::new("mixed_main").unwrap()),
            (
                OptionalLimit::Limited(ByteCount::new(4096).unwrap()),
                OptionalLimit::Unspecified,
                OptionalLimit::Limited(ByteCount::new(8192).unwrap()),
            ),
        )
    } else {
        (
            ComponentId::new("org.example.minimal").unwrap(),
            None,
            ComponentVersion::new(1, 0, 0).unwrap(),
            SourceEntrypoint::Native(NativeSymbol::new("main").unwrap()),
            (
                OptionalLimit::Unspecified,
                OptionalLimit::Unspecified,
                OptionalLimit::Unspecified,
            ),
        )
    };
    let (provided, required) = match profile {
        0 => (Vec::new(), Vec::new()),
        1 => (
            vec![
                ServiceId::new("org.example.service.z").unwrap(),
                ServiceId::new("org.example.service.a").unwrap(),
            ],
            vec![
                DependencyId::from_component(ComponentId::new("org.example.helper").unwrap()),
                DependencyId::from_service(ServiceId::new("org.example.service.audio").unwrap()),
            ],
        ),
        _ => {
            let provided = (0..16)
                .map(|index| {
                    let id = format!("{}.{}{:02}.c", "s".repeat(63), "p".repeat(60), index);
                    ServiceId::new(&id).unwrap()
                })
                .collect::<Vec<_>>();
            let required = (0..32)
                .map(|index| {
                    let id = format!(
                        "{}.{}{:02}.c",
                        (if index % 2 == 0 { "r" } else { "c" }).repeat(63),
                        "q".repeat(60),
                        index
                    );
                    if index % 2 == 0 {
                        DependencyId::from_service(ServiceId::new(&id).unwrap())
                    } else {
                        DependencyId::from_component(ComponentId::new(&id).unwrap())
                    }
                })
                .collect::<Vec<_>>();
            (provided, required)
        }
    };
    SourceManifestV2::try_from_parts(SourceManifestV2Parts {
        manifest_version: ManifestVersion::new(2, 0).unwrap(),
        component_id,
        display_name,
        component_version: version,
        architecture: Architecture::X86_64,
        execution_backend: if profile == 2 {
            ExecutionBackend::LinuxGuest
        } else {
            ExecutionBackend::Native
        },
        entrypoint,
        memory_limit: limits.0,
        cpu_limit: limits.1,
        storage_limit: limits.2,
        service_dependencies: ServiceDependencyDeclarations::new(
            ProvidedServiceDeclarations::try_from_slice(&provided).unwrap(),
            RequiredDependencyDeclarations::try_from_slice(&required).unwrap(),
        ),
    })
    .unwrap()
}

#[test]
fn every_undersized_capacity_is_atomic_for_minimal_mixed_and_maximum() {
    for profile in 0..=2 {
        let validated = validate_manifest_v2(&make_profile(profile)).unwrap();
        let canonical = canonicalize_v2(&validated);
        let required = encoded_len_v2(&canonical) as usize;
        if profile == 2 {
            assert_eq!(required, 6780);
        }
        for capacity in 0..required {
            let mut output = vec![0xA5; capacity];
            let before = output.clone();
            let result = encode_v2_into(&canonical, &mut output);
            assert_eq!(
                result,
                Err(EncodeError::BufferTooSmall {
                    required: required as u16,
                    available: capacity as u32,
                    available_saturated: false,
                }),
                "profile={profile} capacity={capacity}"
            );
            assert_eq!(output, before, "profile={profile} capacity={capacity}");
        }
        println!("buffer_profile={profile} required={required} undersized_cases={required}");
    }
}

#[test]
fn exact_capacity_passes_and_all_tail_sentinels_remain_untouched() {
    for profile in 0..=2 {
        let validated = validate_manifest_v2(&make_profile(profile)).unwrap();
        let canonical = canonicalize_v2(&validated);
        let required = encoded_len_v2(&canonical) as usize;
        let mut exact_output = vec![0u8; required];
        let exact = encode_v2_into(&canonical, &mut exact_output).unwrap();
        assert_eq!(exact.len(), required, "profile={profile}");
        for sentinel in [0x00, 0xA5, 0xFF] {
            let mut output = vec![sentinel; required + 31];
            let frame = encode_v2_into(&canonical, &mut output).unwrap();
            assert_eq!(
                frame.len(),
                required,
                "profile={profile} sentinel={sentinel:#x}"
            );
            assert!(output[required..].iter().all(|byte| *byte == sentinel));
        }
    }
}
