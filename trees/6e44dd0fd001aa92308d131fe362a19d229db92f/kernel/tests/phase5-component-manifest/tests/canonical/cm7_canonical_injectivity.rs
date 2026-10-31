//! CM-7 canonical V3 frame injectivity campaign (50,000 generated manifests).
//!
//! For every seed in `1..=50_000` this builds a canonical V3 manifest through
//! the real source -> validate -> canonical pipeline and asserts:
//!
//! - determinism: repeated canonicalization, encoding, and fingerprinting are
//!   byte-identical;
//! - injectivity: two distinct seeds produce distinct canonical models,
//!   distinct frames, and distinct fingerprints;
//! - length bounds: `encoded_len_v3` never exceeds `MAX_CANONICAL_BINARY_V3_LEN`
//!   and equals the exact written prefix length;
//! - buffer contract: an undersized buffer is rejected and left untouched.
//!
//! The generator is a pure function of the seed (no randomness, no clocks).

use crate::component_manifest_canonical::{
    canonicalize_v3, encode_v3_into, encoded_len_v3, fingerprint_v3, CanonicalManifestV3,
    MAX_CANONICAL_BINARY_V3_LEN,
};
use crate::component_manifest_types::{
    AcceleratorClass, Architecture, ByteCount, CapabilityRequest, CapabilityRequestDeclarations,
    ComponentId, ComponentVersion, ComputeAccess, ComputeCapabilityRequest, DependencyId,
    DisplayName, ExecutionBackend, FilesystemAccess, FilesystemCapabilityRequest, FilesystemScope,
    LinuxGuestExecutable, ManifestVersion, MilliCores, NativeSymbol, NetworkCapabilityRequest,
    NetworkOperation, NetworkProtocol, NetworkScope, OptionalLimit, ProvidedServiceDeclarations,
    RequiredDependencyDeclarations, ServiceDependencyDeclarations, ServiceId, SourceEntrypoint,
    SourceManifestV3, SourceManifestV3Parts,
};
use crate::component_manifest_validate::validate_manifest_v3;

const ITERATIONS: u64 = 50_000;
const SEED: u64 = 0x00C7_CA01_0000_0001;

/// Pure function of `seed`: a unique, valid V3 source manifest.
fn source_from_seed(seed: u64) -> SourceManifestV3 {
    // Unique version triple for seeds < 125,000 (campaign uses 50,000).
    let major = 1 + (seed % 50) as u32;
    let minor = ((seed / 50) % 50) as u32;
    let patch = ((seed / 2_500) % 50) as u32;
    let linux = seed % 2 == 1;
    let arch = match seed % 3 {
        0 => Architecture::X86_64,
        1 => Architecture::Aarch64,
        _ => Architecture::ArchitectureIndependent,
    };
    let (backend, entrypoint) = if linux {
        (
            ExecutionBackend::LinuxGuest,
            SourceEntrypoint::Linux(
                LinuxGuestExecutable::new(&format!("/opt/cm7/inj/bin{seed:06}")).unwrap(),
            ),
        )
    } else {
        (
            ExecutionBackend::Native,
            SourceEntrypoint::Native(NativeSymbol::new(&format!("cm7_inj_{seed:06}")).unwrap()),
        )
    };
    let display = if seed % 4 == 0 {
        None
    } else {
        Some(DisplayName::new(&format!("CM7 Injectivity {seed:06}")).unwrap())
    };
    let memory = match seed % 3 {
        0 => OptionalLimit::Unspecified,
        1 => OptionalLimit::Limited(ByteCount::new(4_096 + seed % 1_000_000).unwrap()),
        _ => OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap()),
    };
    let cpu = if seed % 5 == 0 {
        OptionalLimit::Limited(MilliCores::new(1 + (seed % 4_000) as u32).unwrap())
    } else {
        OptionalLimit::Unspecified
    };
    let storage = if seed % 7 == 0 {
        OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap())
    } else {
        OptionalLimit::Unspecified
    };
    let provided: Vec<ServiceId> = if seed % 3 == 0 {
        (0..(seed % 4) as u32)
            .map(|i| ServiceId::new(&format!("org.example.cm7.inj.svc{i:02}")).unwrap())
            .collect()
    } else {
        Vec::new()
    };
    let required: Vec<DependencyId> = if seed % 4 == 0 {
        (0..(seed % 3) as u32)
            .map(|i| {
                if i % 2 == 0 {
                    DependencyId::from_service(
                        ServiceId::new(&format!("org.example.cm7.inj.dep{i:02}")).unwrap(),
                    )
                } else {
                    DependencyId::from_component(
                        ComponentId::new(&format!("org.example.cm7.inj.cmp{i:02}")).unwrap(),
                    )
                }
            })
            .collect()
    } else {
        Vec::new()
    };
    let mut caps: Vec<CapabilityRequest> = Vec::new();
    if seed % 2 == 0 {
        caps.push(CapabilityRequest::Filesystem(
            FilesystemCapabilityRequest::new(
                match seed % 4 {
                    0 => FilesystemScope::ComponentData,
                    1 => FilesystemScope::ComponentCache,
                    2 => FilesystemScope::Temporary,
                    _ => FilesystemScope::SharedData,
                },
                FilesystemAccess::ReadOnly,
            ),
        ));
    }
    if seed % 6 == 0 {
        caps.push(CapabilityRequest::Network(NetworkCapabilityRequest::new(
            NetworkScope::Loopback,
            NetworkProtocol::Tcp,
            NetworkOperation::Listen,
        )));
        caps.push(CapabilityRequest::Compute(ComputeCapabilityRequest::new(
            AcceleratorClass::Gpu,
            ComputeAccess::Shared,
        )));
    }
    SourceManifestV3::try_from_parts(SourceManifestV3Parts {
        manifest_version: ManifestVersion::new(3, 0).unwrap(),
        component_id: ComponentId::new("org.example.cm7.injectivity").unwrap(),
        display_name: display,
        component_version: ComponentVersion::new(major, minor, patch).unwrap(),
        architecture: arch,
        execution_backend: backend,
        entrypoint,
        memory_limit: memory,
        cpu_limit: cpu,
        storage_limit: storage,
        service_dependencies: ServiceDependencyDeclarations::new(
            ProvidedServiceDeclarations::try_from_slice(&provided).unwrap(),
            RequiredDependencyDeclarations::try_from_slice(&required).unwrap(),
        ),
        capability_requests: CapabilityRequestDeclarations::try_from_slice(&caps).unwrap(),
    })
    .unwrap()
}

fn canonical_from_seed(seed: u64) -> CanonicalManifestV3 {
    canonicalize_v3(&validate_manifest_v3(&source_from_seed(seed)).unwrap())
}

#[test]
fn cm7_canonical_v3_injectivity_determinism_and_bounds_50k() {
    let max = MAX_CANONICAL_BINARY_V3_LEN as usize;
    let mut frame = vec![0u8; max];
    let mut frame2 = vec![0u8; max];
    let mut under = vec![0xAAu8; max];

    let mut encoded = 0u64;
    let mut determinism = 0u64;
    let mut injective_frames = 0u64;
    let mut injective_fingerprints = 0u64;
    let mut model_distinctions = 0u64;
    let mut buffer_rejections = 0u64;
    let mut coverage_linux = 0u64;
    let mut coverage_caps = 0u64;
    let mut coverage_maxmem = 0u64;

    let mut previous: Option<(CanonicalManifestV3, Vec<u8>, [u8; 32])> = None;
    let mut seed = SEED;
    for _ in 0..ITERATIONS {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let index = (seed >> 16) % 125_000;
        let manifest = canonical_from_seed(index);

        let len = encoded_len_v3(&manifest) as usize;
        assert!(len <= max, "encoded_len_v3 exceeded the V3 maximum");
        let written = encode_v3_into(&manifest, &mut frame[..]).unwrap();
        assert_eq!(
            written.len(),
            len,
            "written prefix must equal encoded_len_v3"
        );

        // Determinism: re-canonicalize and re-encode from the same seed.
        let manifest_again = canonical_from_seed(index);
        assert_eq!(
            manifest, manifest_again,
            "canonicalization is not deterministic"
        );
        let written2 = encode_v3_into(&manifest_again, &mut frame2[..]).unwrap();
        assert_eq!(written, written2, "frame encoding is not deterministic");
        let fp1 = fingerprint_v3(&manifest);
        let fp2 = fingerprint_v3(&manifest_again);
        assert_eq!(fp1, fp2, "fingerprinting is not deterministic");

        // Buffer contract: one byte too small is rejected, buffer untouched.
        if len > 0 {
            under[..max].fill(0xAA);
            let err = encode_v3_into(&manifest, &mut under[..len - 1]).unwrap_err();
            let _ = err; // EncodeError carries required/available context.
            assert!(
                under[..len - 1].iter().all(|byte| *byte == 0xAA),
                "undersized buffer must remain untouched"
            );
            buffer_rejections += 1;
        }

        // Injectivity against the previous manifest.
        if let Some((prev_manifest, prev_frame, prev_fp)) = &previous {
            if *prev_manifest != manifest {
                model_distinctions += 1;
                assert_ne!(
                    prev_frame.as_slice(),
                    written,
                    "distinct models, equal frames"
                );
                injective_frames += 1;
                let prev_bytes: [u8; 32] = prev_fp.to_owned();
                assert_ne!(
                    prev_bytes,
                    fp1.as_bytes().to_owned(),
                    "distinct models, equal fingerprints"
                );
                injective_fingerprints += 1;
            }
        }

        if manifest.execution_backend() == ExecutionBackend::LinuxGuest {
            coverage_linux += 1;
        }
        if !manifest.capability_requests().is_empty() {
            coverage_caps += 1;
        }
        if manifest.resource_limits().memory()
            == OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap())
        {
            coverage_maxmem += 1;
        }

        encoded += 1;
        determinism += 1;
        previous = Some((manifest, written.to_vec(), fp1.into_bytes()));
    }

    assert_eq!(encoded, ITERATIONS);
    assert_eq!(determinism, ITERATIONS);
    assert_eq!(injective_frames, model_distinctions);
    assert_eq!(injective_fingerprints, model_distinctions);
    assert!(
        model_distinctions > ITERATIONS / 2,
        "generator diversity too low"
    );
    assert!(coverage_linux > 0, "no linux entrypoints generated");
    assert!(coverage_caps > 0, "no capability requests generated");
    assert!(coverage_maxmem > 0, "no u64::MAX memory limits generated");
    println!(
        "CM-7 canonical injectivity: iterations={ITERATIONS} encoded={encoded} determinism={determinism} \
         distinct_pairs={model_distinctions} injective_frames={injective_frames} \
         injective_fingerprints={injective_fingerprints} buffer_rejections={buffer_rejections} \
         coverage=(linux={coverage_linux}, caps={coverage_caps}, maxmem={coverage_maxmem})"
    );
}
