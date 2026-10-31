#![allow(missing_docs)]
//! CM-6C source equivalence: 2,000 bases x 8 exact source spellings = 16,000
//! canonical constructions. Spelling vs baseline must yield equal canonical
//! manifests, empty deltas, equal assessments, equal frames, equal
//! fingerprints, and same-content facts.

mod common;

use crate::component_manifest_canonical::{canonicalize_v3, CanonicalManifestV3};
use crate::component_manifest_parse::parse_manifest_document_default;
use crate::component_manifest_update_assessment::{
    encode_update_assessment_v1_into, encoded_len_update_assessment_v1,
    fingerprint_update_assessment_v1, update_assessment_v1,
};
use crate::component_manifest_validate::validate_manifest_v3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SourceVariant {
    LfBaseline,
    CrLfOnly,
    SpacesAndTabsOnly,
    CommentsAndBlankLinesOnly,
    RootFieldReorderOnly,
    DeclarationReverse,
    DeclarationRotation,
    DeclarationDeterministicShuffle,
}

const VARIANTS: [SourceVariant; 8] = [
    SourceVariant::LfBaseline,
    SourceVariant::CrLfOnly,
    SourceVariant::SpacesAndTabsOnly,
    SourceVariant::CommentsAndBlankLinesOnly,
    SourceVariant::RootFieldReorderOnly,
    SourceVariant::DeclarationReverse,
    SourceVariant::DeclarationRotation,
    SourceVariant::DeclarationDeterministicShuffle,
];

fn array_field(name: &str, values: &[String]) -> String {
    let mut out = format!("{name} = [\n");
    for value in values {
        out.push_str(&format!("    \"{value}\",\n"));
    }
    out.push_str("]\n");
    out
}

fn render(fields: &[String], entrypoint: &str) -> String {
    let mut document = "manifest_version = \"3.0\"\n".to_string();
    for field in fields {
        document.push_str(field);
    }
    document.push_str(entrypoint);
    document
}

fn spelling(seed: u32, variant: SourceVariant) -> String {
    let id = format!("org.example.cm6ceq.s{seed}");
    let service = format!("org.example.cm6ceq.service.s{seed}");
    let component = format!("org.example.cm6ceq.component.s{seed}");
    let version = format!("{}.{}.{}", 1 + seed % 7, seed % 11, seed % 13);
    let mut provided = (0..3)
        .map(|index| format!("org.example.cm6ceq.provided.s{seed}.p{index}"))
        .collect::<Vec<_>>();
    let mut required = vec![
        format!("service:{service}"),
        format!("component:{component}"),
    ];
    let scopes = [
        "component-data",
        "component-cache",
        "temporary",
        "shared-data",
    ];
    let network_scopes = ["loopback", "local-network", "internet"];
    let protocols = ["tcp", "udp"];
    let operations = ["connect", "listen"];
    let devices = [
        "display",
        "human-input",
        "audio-input",
        "audio-output",
        "camera",
        "removable-storage",
    ];
    let computes = ["gpu", "npu", "dsp"];
    let operation = if seed % 2 == 0 { "invoke" } else { "subscribe" };
    let mut capabilities = vec![
        format!(
            "filesystem:{}:read-only",
            scopes[(seed as usize) % scopes.len()]
        ),
        format!(
            "network:{}:{}:{}",
            network_scopes[(seed as usize) % network_scopes.len()],
            protocols[(seed as usize) % protocols.len()],
            operations[(seed as usize) % operations.len()]
        ),
        format!("device:{}:shared", devices[(seed as usize) % devices.len()]),
        format!(
            "compute:{}:shared",
            computes[(seed as usize) % computes.len()]
        ),
        format!("service:{service}:{operation}"),
    ];
    let linux = seed % 2 == 1;
    let architecture = if seed % 3 == 0 {
        "x86_64"
    } else if seed % 3 == 1 {
        "aarch64"
    } else {
        "architecture_independent"
    };
    let backend = if linux { "linux_guest" } else { "native" };
    let entrypoint = if linux {
        format!("[entrypoint]\nkind = \"linux_executable\"\ntarget = \"/bin/cm6ceq-s{seed}\"\n")
    } else {
        format!("[entrypoint]\nkind = \"native_symbol\"\ntarget = \"cm6ceq_s{seed}\"\n")
    };
    let mut fields = vec![
        format!("component_id = \"{id}\"\n"),
        format!("component_version = \"{version}\"\n"),
        format!("display_name = \"CM6C Equivalence {seed}\"\n"),
        format!("architecture = \"{architecture}\"\n"),
        format!("execution_backend = \"{backend}\"\n"),
        format!("memory_limit_bytes = {}\n", 4096 + seed),
        format!("cpu_limit_millicores = {}\n", 100 + seed % 900),
        format!("storage_limit_bytes = {}\n", 8192 + seed * 2),
        array_field("provided_services", &provided),
        array_field("required_dependencies", &required),
        array_field("capability_requests", &capabilities),
    ];
    match variant {
        SourceVariant::LfBaseline => render(&fields, &entrypoint),
        SourceVariant::CrLfOnly => render(&fields, &entrypoint).replace('\n', "\r\n"),
        SourceVariant::SpacesAndTabsOnly => {
            for field in &mut fields {
                *field = field.replace(" = ", "\t = \t").replace("    \"", "\t  \"");
            }
            render(&fields, &entrypoint)
        }
        SourceVariant::CommentsAndBlankLinesOnly => {
            let baseline = render(&fields, &entrypoint);
            baseline
                .replacen(
                    "component_version",
                    "# identity comment\n\ncomponent_version",
                    1,
                )
                .replacen("[entrypoint]", "# entrypoint comment\n\n[entrypoint]", 1)
        }
        SourceVariant::RootFieldReorderOnly => {
            let reordered = [2usize, 8, 1, 0, 10, 4, 6, 9, 3, 7, 5];
            let reordered_fields = reordered
                .iter()
                .map(|index| fields[*index].clone())
                .collect::<Vec<_>>();
            render(&reordered_fields, &entrypoint)
        }
        SourceVariant::DeclarationReverse => {
            provided.reverse();
            required.reverse();
            capabilities.reverse();
            fields[8] = array_field("provided_services", &provided);
            fields[9] = array_field("required_dependencies", &required);
            fields[10] = array_field("capability_requests", &capabilities);
            render(&fields, &entrypoint)
        }
        SourceVariant::DeclarationRotation => {
            provided.rotate_left(1);
            required.rotate_left(1);
            capabilities.rotate_left(2);
            fields[8] = array_field("provided_services", &provided);
            fields[9] = array_field("required_dependencies", &required);
            fields[10] = array_field("capability_requests", &capabilities);
            render(&fields, &entrypoint)
        }
        SourceVariant::DeclarationDeterministicShuffle => {
            provided = vec![
                provided[1].clone(),
                provided[2].clone(),
                provided[0].clone(),
            ];
            required = vec![required[1].clone(), required[0].clone()];
            capabilities = vec![
                capabilities[2].clone(),
                capabilities[4].clone(),
                capabilities[1].clone(),
                capabilities[3].clone(),
                capabilities[0].clone(),
            ];
            fields[8] = array_field("provided_services", &provided);
            fields[9] = array_field("required_dependencies", &required);
            fields[10] = array_field("capability_requests", &capabilities);
            render(&fields, &entrypoint)
        }
    }
}

fn canonical_from_source(source: &str) -> CanonicalManifestV3 {
    let parsed = parse_manifest_document_default(source.as_bytes())
        .unwrap()
        .into_v3()
        .unwrap();
    canonicalize_v3(&validate_manifest_v3(&parsed).unwrap())
}

fn encode_frame(before: &CanonicalManifestV3, after: &CanonicalManifestV3) -> (Vec<u8>, [u8; 32]) {
    let assessment = update_assessment_v1(before, after).unwrap();
    let len = encoded_len_update_assessment_v1(&assessment);
    let mut buffer = vec![0u8; len as usize];
    let frame = encode_update_assessment_v1_into(&assessment, &mut buffer)
        .unwrap()
        .to_vec();
    let fp = *fingerprint_update_assessment_v1(&assessment).as_bytes();
    (frame, fp)
}

#[test]
fn source_equivalence_2000_bases_8_spellings() {
    let mut spellings = 0usize;
    let mut assessments = 0usize;
    let mut nonempty_deltas = 0usize;
    let mut frame_mismatches = 0usize;
    let mut fingerprint_mismatches = 0usize;
    let mut canonical_mismatches = 0usize;
    let mut panics = 0usize;

    for seed in 0..2_000u32 {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let sources = VARIANTS
                .iter()
                .map(|variant| spelling(seed, *variant))
                .collect::<Vec<_>>();
            let baseline = canonical_from_source(&sources[0]);
            let (base_frame, base_fp) = encode_frame(&baseline, &baseline);

            let mut local_nonempty = 0usize;
            let mut local_frame = 0usize;
            let mut local_fp = 0usize;
            let mut local_canon = 0usize;
            for (i, source) in sources.iter().enumerate() {
                let canonical = canonical_from_source(source);
                if canonical != baseline {
                    local_canon += 1;
                    continue;
                }
                let assessment = update_assessment_v1(&baseline, &canonical).unwrap();
                if !assessment.delta().is_empty() {
                    local_nonempty += 1;
                }
                if !assessment.facts().same_canonical_content() {
                    local_nonempty += 1;
                }
                if i != 0 {
                    let (frame, fp) = encode_frame(&baseline, &canonical);
                    if frame != base_frame {
                        local_frame += 1;
                    }
                    if fp != base_fp {
                        local_fp += 1;
                    }
                }
            }
            (local_nonempty, local_frame, local_fp, local_canon)
        }));
        match result {
            Ok((n, f, p, c)) => {
                spellings += 8;
                assessments += 7;
                nonempty_deltas += n;
                frame_mismatches += f;
                fingerprint_mismatches += p;
                canonical_mismatches += c;
            }
            Err(_) => panics += 1,
        }
    }

    println!("bases=2000");
    println!("spellings={spellings}");
    println!("assessments={assessments}");
    println!("nonempty_deltas={nonempty_deltas}");
    println!("frame_mismatches={frame_mismatches}");
    println!("fingerprint_mismatches={fingerprint_mismatches}");
    println!("canonical_mismatches={canonical_mismatches}");
    println!("panics={panics}");

    assert_eq!(spellings, 16_000);
    assert_eq!(assessments, 14_000);
    assert_eq!(nonempty_deltas, 0);
    assert_eq!(frame_mismatches, 0);
    assert_eq!(fingerprint_mismatches, 0);
    assert_eq!(canonical_mismatches, 0);
    assert_eq!(panics, 0);
}
