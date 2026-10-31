//! CM-4C-R1 high-volume campaigns with distinct semantic inputs.

use crate::component_manifest_canonical::{
    canonicalize_v2, encode_v2_into, encoded_len_v2, fingerprint_v2, CanonicalManifestV2,
    COMPONENT_MANIFEST_FINGERPRINT_V2_DOMAIN,
};
use crate::component_manifest_parse::{parse_manifest_document_default, ParsedSourceManifest};
use crate::component_manifest_types::{
    Architecture, ByteCount, ComponentId, ComponentVersion, DependencyId, DisplayName,
    ExecutionBackend, LinuxGuestExecutable, ManifestVersion, MilliCores, NativeSymbol,
    OptionalLimit, ProvidedServiceDeclarations, RequiredDependencyDeclarations,
    ServiceDependencyDeclarations, ServiceId, SourceEntrypoint, SourceManifestV2,
    SourceManifestV2Parts,
};
use crate::component_manifest_validate::{validate_manifest_v2, ValidatedManifestV2};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, PartialEq, Eq)]
struct Pipeline {
    source: SourceManifestV2,
    validated: ValidatedManifestV2,
    canonical: CanonicalManifestV2,
    frame: Vec<u8>,
    fingerprint: crate::component_manifest_canonical::CanonicalManifestFingerprintV2,
}

fn provided(values: &[ServiceId]) -> ProvidedServiceDeclarations {
    ProvidedServiceDeclarations::try_from_slice(values).unwrap()
}

fn required(values: &[DependencyId]) -> RequiredDependencyDeclarations {
    RequiredDependencyDeclarations::try_from_slice(values).unwrap()
}

fn version_text(value: ComponentVersion) -> String {
    let prerelease = if value.is_prerelease() {
        format!("-{}", value.prerelease_str())
    } else {
        String::new()
    };
    format!(
        "{}.{}.{}{}",
        value.major(),
        value.minor(),
        value.patch(),
        prerelease
    )
}

fn source_for_seed(seed: usize) -> SourceManifestV2 {
    let component_id = ComponentId::new(&format!("org.example.app{seed}")).unwrap();
    let prerelease = match seed % 4 {
        0 => Some("alpha.1"),
        1 => Some("beta"),
        _ => None,
    };
    let component_version = ComponentVersion::with_prerelease(
        (seed as u32 % 1_000_000_000) + 1,
        (seed as u32 * 3) % 1_000_000_000,
        (seed as u32 * 7) % 1_000_000_000,
        prerelease,
    )
    .unwrap();
    let architecture = match seed % 3 {
        0 => Architecture::X86_64,
        1 => Architecture::Aarch64,
        _ => Architecture::ArchitectureIndependent,
    };
    let execution_backend = if seed % 2 == 0 {
        ExecutionBackend::Native
    } else {
        ExecutionBackend::LinuxGuest
    };
    let entrypoint = match execution_backend {
        ExecutionBackend::Native => {
            SourceEntrypoint::Native(NativeSymbol::new(&format!("entry_{seed}")).unwrap())
        }
        ExecutionBackend::LinuxGuest => SourceEntrypoint::Linux(
            LinuxGuestExecutable::new(&format!("/opt/app/{seed}/run")).unwrap(),
        ),
    };

    let provided_count = if seed == 9_999 { 16 } else { seed % 17 };
    let mut provided_values = Vec::new();
    for index in 0..provided_count {
        provided_values
            .push(ServiceId::new(&format!("org.example.service.p{seed}x{index}")).unwrap());
    }
    let required_count = if seed == 9_999 { 32 } else { seed % 33 };
    let mut required_values = Vec::new();
    for index in 0..required_count {
        if (seed + index) % 2 == 0 {
            required_values.push(DependencyId::from_service(
                ServiceId::new(&format!("org.example.service.r{seed}x{index}")).unwrap(),
            ));
        } else {
            required_values.push(DependencyId::from_component(
                ComponentId::new(&format!("org.example.dep{seed}x{index}")).unwrap(),
            ));
        }
    }

    SourceManifestV2::try_from_parts(SourceManifestV2Parts {
        manifest_version: ManifestVersion::new(2, 0).unwrap(),
        component_id,
        display_name: (seed % 3 != 0)
            .then(|| DisplayName::new(&format!("Component {seed} Ω")).unwrap()),
        component_version,
        architecture,
        execution_backend,
        entrypoint,
        memory_limit: if seed % 3 == 0 {
            OptionalLimit::Unspecified
        } else {
            OptionalLimit::Limited(ByteCount::new((seed as u64 + 1) * 1024).unwrap())
        },
        cpu_limit: if seed % 4 == 0 {
            OptionalLimit::Unspecified
        } else {
            OptionalLimit::Limited(MilliCores::new((seed as u32 % 1_000_000) + 1).unwrap())
        },
        storage_limit: if seed % 5 == 0 {
            OptionalLimit::Unspecified
        } else {
            OptionalLimit::Limited(ByteCount::new((seed as u64 + 3) * 4096).unwrap())
        },
        service_dependencies: ServiceDependencyDeclarations::new(
            provided(&provided_values),
            required(&required_values),
        ),
    })
    .unwrap()
}

fn quoted_array<T: AsRef<str>>(values: &[T], multiline: bool, indent: &str) -> String {
    if values.is_empty() {
        return "[]".to_owned();
    }
    let single_line = values
        .iter()
        .map(|value| format!("\"{}\"", value.as_ref()))
        .collect::<Vec<_>>()
        .join(", ");
    // The strict parser's line ceiling is 512 bytes. Preserve the single-line
    // spelling class whenever it fits, and use the equivalent multiline form
    // for large semantic bases rather than creating an invalid source.
    if !multiline && single_line.len() + 32 <= 440 {
        return format!("[{single_line}]");
    }
    let mut result = String::from("[\n");
    for value in values {
        result.push_str(indent);
        result.push('"');
        result.push_str(value.as_ref());
        result.push_str("\",\n");
    }
    result.push(']');
    result
}

fn source_text(source: &SourceManifestV2, spelling: usize) -> String {
    let newline = if spelling == 1 || spelling == 9 {
        "\r\n"
    } else {
        "\n"
    };
    let padded = if spelling == 2 { "  " } else { "" };
    let separator = match spelling {
        3 => "\t=\t",
        2 => "  =  ",
        _ => " = ",
    };
    let mut fields = vec![
        format!("manifest_version{separator}\"2.0\""),
        format!(
            "component_id{separator}\"{}\"",
            source.component_id().as_str()
        ),
        format!(
            "component_version{separator}\"{}\"",
            version_text(source.component_version())
        ),
        format!(
            "architecture{separator}\"{}\"",
            source.architecture().as_str()
        ),
        format!(
            "execution_backend{separator}\"{}\"",
            source.execution_backend().as_str()
        ),
    ];
    if let Some(display) = source.display_name() {
        fields.push(format!("display_name{separator}\"{}\"", display.as_str()));
    }
    if let OptionalLimit::Limited(value) = source.memory_limit() {
        fields.push(format!("memory_limit_bytes{separator}{}", value.get()));
    }
    if let OptionalLimit::Limited(value) = source.cpu_limit() {
        fields.push(format!("cpu_limit_millicores{separator}{}", value.get()));
    }
    if let OptionalLimit::Limited(value) = source.storage_limit() {
        fields.push(format!("storage_limit_bytes{separator}{}", value.get()));
    }
    let provided_values = source
        .service_dependencies()
        .provided()
        .iter()
        .map(|value| value.as_str().to_owned())
        .collect::<Vec<_>>();
    let required_values = source
        .service_dependencies()
        .required()
        .iter()
        .map(|value| match value {
            DependencyId::Service(id) => format!("service:{}", id.as_str()),
            DependencyId::Component(id) => format!("component:{}", id.as_str()),
        })
        .collect::<Vec<_>>();
    if spelling % 2 == 0 || !provided_values.is_empty() {
        fields.push(format!(
            "provided_services{separator}{}",
            quoted_array(&provided_values, spelling == 8, "    ")
        ));
    }
    if spelling % 3 != 1 || !required_values.is_empty() {
        fields.push(format!(
            "required_dependencies{separator}{}",
            quoted_array(&required_values, spelling == 8, "    ")
        ));
    }

    // The version assignment remains first because the strict dispatcher uses
    // it as the document's first statement. All other root fields are real
    // permutations of the same semantic declaration.
    let mut root = vec![fields[0].clone()];
    let mut rest = fields[1..].to_vec();
    match spelling {
        4 => rest.rotate_left(1),
        5 => rest.reverse(),
        6 => {
            let midpoint = rest.len() / 2;
            rest.rotate_left(midpoint);
        }
        11 => rest.rotate_right(2),
        _ => {}
    }
    root.extend(rest);

    let mut output = String::new();
    for (index, field) in root.iter().enumerate() {
        if spelling == 9 && index == 2 {
            output.push_str("\n# blank/comment spelling variant");
            output.push_str(newline);
        }
        output.push_str(padded);
        output.push_str(field);
        if spelling == 10 && index % 2 == 0 {
            output.push_str(" # trailing declaration comment");
        }
        output.push_str(newline);
    }
    output.push_str("[entrypoint]");
    output.push_str(newline);
    let (kind, target) = match source.entrypoint() {
        SourceEntrypoint::Native(value) => ("native_symbol", value.as_str().to_owned()),
        SourceEntrypoint::Linux(value) => ("linux_executable", value.as_str().to_owned()),
    };
    if spelling % 2 == 0 {
        output.push_str(&format!("target{separator}\"{}\"", target));
        output.push_str(newline);
        output.push_str(&format!("kind{separator}\"{}\"", kind));
    } else {
        output.push_str(&format!("kind{separator}\"{}\"", kind));
        output.push_str(newline);
        output.push_str(&format!("target{separator}\"{}\"", target));
    }
    if spelling == 10 {
        output.push_str(" # trailing table comment");
    }
    if spelling != 7 {
        output.push_str(newline);
    }
    output
}

fn pipeline(source: SourceManifestV2) -> Pipeline {
    let validated = validate_manifest_v2(&source).unwrap();
    let canonical = canonicalize_v2(&validated);
    let mut frame = vec![0u8; encoded_len_v2(&canonical) as usize];
    encode_v2_into(&canonical, &mut frame).unwrap();
    let fingerprint = fingerprint_v2(&canonical);
    Pipeline {
        source,
        validated,
        canonical,
        frame,
        fingerprint,
    }
}

fn parse_pipeline(text: &str) -> Pipeline {
    let parsed = parse_manifest_document_default(text.as_bytes()).unwrap();
    let source = match parsed {
        ParsedSourceManifest::V2(source) => source,
        ParsedSourceManifest::V1(_) | ParsedSourceManifest::V3(_) => {
            panic!("version dispatch did not return V2")
        }
    };
    pipeline(source)
}

#[test]
fn source_spelling_equivalence_2000_distinct_bases_times_12() {
    let mut class_counts = [0usize; 12];
    for seed in 0..2_000 {
        let structured = pipeline(source_for_seed(seed));
        for (spelling, count) in class_counts.iter_mut().enumerate() {
            *count += 1;
            let parsed = parse_pipeline(&source_text(&structured.source, spelling));
            assert_eq!(
                parsed.source, structured.source,
                "source seed={seed} spelling={spelling}"
            );
            assert_eq!(
                parsed.validated, structured.validated,
                "validated seed={seed} spelling={spelling}"
            );
            assert_eq!(
                parsed.canonical, structured.canonical,
                "canonical seed={seed} spelling={spelling}"
            );
            assert_eq!(
                parsed.frame, structured.frame,
                "frame seed={seed} spelling={spelling}"
            );
            assert_eq!(
                parsed.fingerprint, structured.fingerprint,
                "fingerprint seed={seed} spelling={spelling}"
            );
        }
    }
    assert!(class_counts.iter().all(|count| *count == 2_000));
    println!(
        "source_spelling_classes={class_counts:?} total={}",
        class_counts.iter().sum::<usize>()
    );
}

#[test]
fn structured_source_parity_10000_distinct_cases() {
    let mut classes = [0usize; 6];
    for seed in 0..10_000 {
        let structured = pipeline(source_for_seed(seed));
        classes[seed % classes.len()] += 1;
        let parsed = parse_pipeline(&source_text(&structured.source, (seed % 10) + 2));
        assert_eq!(parsed.source, structured.source, "source seed={seed}");
        assert_eq!(
            parsed.validated, structured.validated,
            "validated seed={seed}"
        );
        assert_eq!(
            parsed.canonical, structured.canonical,
            "canonical seed={seed}"
        );
        assert_eq!(parsed.frame, structured.frame, "frame seed={seed}");
        assert_eq!(
            parsed.fingerprint, structured.fingerprint,
            "fingerprint seed={seed}"
        );
    }
    assert!(classes.iter().all(|count| *count > 0));
    println!("structured_source_classes={classes:?}");
}

fn with_dependency_order(source: &SourceManifestV2, seed: usize, mode: usize) -> SourceManifestV2 {
    let mut provided_values = source
        .service_dependencies()
        .provided()
        .iter()
        .collect::<Vec<_>>();
    let mut required_values = source
        .service_dependencies()
        .required()
        .iter()
        .collect::<Vec<_>>();
    match mode {
        1 => {
            provided_values.reverse();
            required_values.reverse();
        }
        2 => {
            if !provided_values.is_empty() {
                let shift = seed % provided_values.len();
                provided_values.rotate_left(shift);
            }
            if !required_values.is_empty() {
                let shift = seed % required_values.len();
                required_values.rotate_left(shift);
            }
        }
        3 => {
            let p = if provided_values.is_empty() {
                0
            } else {
                seed % provided_values.len()
            };
            let r = if required_values.is_empty() {
                0
            } else {
                (seed * 3) % required_values.len()
            };
            if !provided_values.is_empty() {
                provided_values.swap(0, p);
            }
            if !required_values.is_empty() {
                required_values.swap(0, r);
            }
        }
        _ => {}
    }
    SourceManifestV2::try_from_parts(SourceManifestV2Parts {
        manifest_version: source.manifest_version(),
        component_id: source.component_id(),
        display_name: source.display_name(),
        component_version: source.component_version(),
        architecture: source.architecture(),
        execution_backend: source.execution_backend(),
        entrypoint: source.entrypoint(),
        memory_limit: source.memory_limit(),
        cpu_limit: source.cpu_limit(),
        storage_limit: source.storage_limit(),
        service_dependencies: ServiceDependencyDeclarations::new(
            provided(&provided_values),
            required(&required_values),
        ),
    })
    .unwrap()
}

#[test]
fn permutation_campaign_10000_distinct_sets_four_orders() {
    let mut classes = [0usize; 4];
    for seed in 0..10_000 {
        let source = source_for_seed(seed);
        let expected = pipeline(source.clone());
        for (mode, count) in classes.iter_mut().enumerate() {
            *count += 1;
            let observed = pipeline(with_dependency_order(&source, seed, mode));
            assert_eq!(
                observed.validated, expected.validated,
                "validated seed={seed} mode={mode}"
            );
            assert_eq!(
                observed.canonical, expected.canonical,
                "canonical seed={seed} mode={mode}"
            );
            assert_eq!(
                observed.frame, expected.frame,
                "binary seed={seed} mode={mode}"
            );
            assert_eq!(
                observed.fingerprint, expected.fingerprint,
                "fingerprint seed={seed} mode={mode}"
            );
        }
    }
    assert!(classes.iter().all(|count| *count == 10_000));
    println!(
        "permutation_classes={classes:?} total={}",
        classes.iter().sum::<usize>()
    );
}

#[test]
fn determinism_catch_unwind_25000_distinct_sources() {
    let mut classes = [0usize; 8];
    let mut panics = 0usize;
    let mut validation_nondeterminism = 0usize;
    let mut canonical_nondeterminism = 0usize;
    let mut length_nondeterminism = 0usize;
    let mut binary_nondeterminism = 0usize;
    let mut fingerprint_nondeterminism = 0usize;
    for seed in 0..25_000 {
        classes[seed % classes.len()] += 1;
        let observed = std::panic::catch_unwind(|| {
            let first = pipeline(source_for_seed(seed));
            let second = pipeline(source_for_seed(seed));
            (first, second)
        });
        match observed {
            Ok((first, second)) => {
                if first.validated != second.validated {
                    validation_nondeterminism += 1;
                }
                if first.canonical != second.canonical {
                    canonical_nondeterminism += 1;
                }
                if first.frame.len() != second.frame.len() {
                    length_nondeterminism += 1;
                }
                if first.frame != second.frame {
                    binary_nondeterminism += 1;
                }
                if first.fingerprint != second.fingerprint {
                    fingerprint_nondeterminism += 1;
                }
            }
            Err(_) => panics += 1,
        }
    }
    assert_eq!(panics, 0);
    assert_eq!(validation_nondeterminism, 0);
    assert_eq!(canonical_nondeterminism, 0);
    assert_eq!(length_nondeterminism, 0);
    assert_eq!(binary_nondeterminism, 0);
    assert_eq!(fingerprint_nondeterminism, 0);
    assert!(classes.iter().all(|count| *count > 0));
    println!("determinism_classes={classes:?} panics={panics} validation_nondeterminism={validation_nondeterminism} canonical_nondeterminism={canonical_nondeterminism} length_nondeterminism={length_nondeterminism} binary_nondeterminism={binary_nondeterminism} fingerprint_nondeterminism={fingerprint_nondeterminism}");
}

#[test]
fn streaming_reference_parity_10000_distinct_manifests() {
    let mut classes = [0usize; 8];
    for seed in 0..10_000 {
        classes[seed % classes.len()] += 1;
        let canonical = pipeline(source_for_seed(seed)).canonical;
        let required = encoded_len_v2(&canonical) as usize;
        let mut output = vec![0u8; required];
        let frame = encode_v2_into(&canonical, &mut output).unwrap();
        let mut hasher = Sha256::new();
        hasher.update(COMPONENT_MANIFEST_FINGERPRINT_V2_DOMAIN);
        hasher.update(frame);
        let expected = hasher.finalize();
        assert_eq!(
            fingerprint_v2(&canonical).as_bytes(),
            &expected[..],
            "seed={seed}"
        );
    }
    let maximum = pipeline(source_for_seed(9_999));
    assert_eq!(maximum.canonical.service_dependencies().provided_len(), 16);
    assert_eq!(maximum.canonical.service_dependencies().required_len(), 32);
    assert!(classes.iter().all(|count| *count > 0));
    println!("streaming_classes={classes:?} maximum_provided=16 maximum_required=32");
}
