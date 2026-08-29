#![allow(missing_docs)]
mod common;

use crate::component_manifest_canonical::{canonicalize_v3, CanonicalManifestV3};
use crate::component_manifest_lifecycle_model::{
    component_revision_v1, revision_delta_v1, update_compatibility_facts_v1, ComponentRevisionV1,
};
use crate::component_manifest_parse::parse_manifest_document_default;
use crate::component_manifest_validate::validate_manifest_v3;
use std::collections::BTreeSet;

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

fn declaration_items(source: &str, name: &str) -> Vec<String> {
    let start = format!("{name} = [");
    let mut inside = false;
    let mut items = Vec::new();
    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed == start {
            inside = true;
            continue;
        }
        if inside && trimmed == "]" {
            break;
        }
        if inside {
            items.push(trimmed.trim_end_matches(',').trim_matches('"').to_string());
        }
    }
    items
}

fn root_field_order(source: &str) -> Vec<String> {
    let mut order = Vec::new();
    let mut inside_array = false;
    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed == "]" {
            inside_array = false;
            continue;
        }
        if inside_array || trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed == "[entrypoint]" {
            order.push(trimmed.to_string());
        } else if let Some((key, _)) = trimmed.split_once('=') {
            order.push(key.trim().to_string());
        }
        if trimmed.ends_with("= [") {
            inside_array = true;
        }
    }
    order
}

fn spelling(seed: u32, variant: SourceVariant) -> String {
    let id = format!("org.example.equivalence.s{seed}");
    let service = format!("org.example.equivalence.service.s{seed}");
    let component = format!("org.example.equivalence.component.s{seed}");
    let version = format!("{}.{}.{}", 1 + seed % 7, seed % 11, seed % 13);
    let mut provided = (0..3)
        .map(|index| format!("org.example.equivalence.provided.s{seed}.p{index}"))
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
        format!(
            "[entrypoint]\nkind = \"linux_executable\"\ntarget = \"/bin/equivalence-s{seed}\"\n"
        )
    } else {
        format!("[entrypoint]\nkind = \"native_symbol\"\ntarget = \"equivalence_s{seed}\"\n")
    };
    let mut fields = vec![
        format!("component_id = \"{id}\"\n"),
        format!("component_version = \"{version}\"\n"),
        format!("display_name = \"Equivalence {seed}\"\n"),
        format!("architecture = \"{architecture}\"\n"),
        format!("execution_backend = \"{backend}\"\n"),
        format!("memory_limit_bytes = {}\n", 4096 + seed),
        format!("cpu_limit_millicores = {}\n", 100 + seed % 900),
        format!("storage_limit_bytes = {}\n", 8192 + seed * 2),
        array_field("provided_services", &provided),
        array_field("required_dependencies", &required),
        array_field("capability_requests", &capabilities),
    ];
    let baseline_order = [0usize, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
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
            let baseline_fields = baseline_order
                .iter()
                .map(|index| fields[*index].clone())
                .collect::<Vec<_>>();
            assert_eq!(
                baseline_order.len(),
                baseline_fields.len(),
                "baseline root order must cover every field"
            );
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

fn facts_signature(
    facts: &crate::component_manifest_lifecycle_model::UpdateCompatibilityFactsV1,
) -> [u8; 6] {
    [
        facts.provided_services_added(),
        facts.provided_services_removed(),
        facts.required_dependencies_added(),
        facts.required_dependencies_removed(),
        facts.capability_requests_added(),
        facts.capability_requests_removed(),
    ]
}

#[test]
fn two_thousand_bases_and_eight_exact_source_transforms_are_fully_equivalent() {
    let mut constructions = 0usize;
    let mut delta_comparisons = 0usize;
    let mut canonical_mismatches = 0usize;
    let mut revision_mismatches = 0usize;
    let mut nonempty_deltas = 0usize;
    let mut facts_mismatches = 0usize;
    let mut unique_fingerprints = BTreeSet::new();
    let mut all_six_set_counters_zero = true;

    for seed in 0..2_000u32 {
        let sources = VARIANTS
            .iter()
            .map(|variant| spelling(seed, *variant))
            .collect::<Vec<_>>();
        let unique_sources = sources.iter().cloned().collect::<BTreeSet<_>>();
        assert_eq!(unique_sources.len(), 8, "seed {seed}");

        let baseline = &sources[0];
        assert!(!baseline.contains('\r'));
        assert!(!baseline.contains('\t'));
        assert_eq!(sources[1], baseline.replace('\n', "\r\n"));
        assert!(!sources[1].contains('\t'));
        assert!(!sources[2].contains('\r'));
        assert!(sources[2].contains("\t = \t"));
        assert!(sources[2].contains("\t  \""));
        assert!(!sources[3].contains('\r'));
        assert!(sources[3].contains("# identity comment"));
        assert!(sources[3].contains("\n\n"));
        assert_eq!(
            root_field_order(&sources[0]),
            root_field_order(&sources[3]),
            "comments changed root order"
        );
        assert_ne!(root_field_order(&sources[0]), root_field_order(&sources[4]));
        assert_eq!(
            declaration_items(&sources[0], "provided_services"),
            declaration_items(&sources[4], "provided_services")
        );
        assert_eq!(
            declaration_items(&sources[0], "required_dependencies"),
            declaration_items(&sources[4], "required_dependencies")
        );
        assert_eq!(
            declaration_items(&sources[0], "capability_requests"),
            declaration_items(&sources[4], "capability_requests")
        );

        let base_provided = declaration_items(baseline, "provided_services");
        let base_required = declaration_items(baseline, "required_dependencies");
        let base_capabilities = declaration_items(baseline, "capability_requests");
        assert_eq!(
            declaration_items(&sources[5], "provided_services"),
            base_provided.iter().rev().cloned().collect::<Vec<_>>()
        );
        assert_eq!(
            declaration_items(&sources[5], "required_dependencies"),
            base_required.iter().rev().cloned().collect::<Vec<_>>()
        );
        assert_eq!(
            declaration_items(&sources[5], "capability_requests"),
            base_capabilities.iter().rev().cloned().collect::<Vec<_>>()
        );
        let mut expected_required_rotation = base_required.clone();
        expected_required_rotation.rotate_left(1);
        assert_eq!(
            declaration_items(&sources[6], "required_dependencies"),
            expected_required_rotation
        );
        assert_ne!(
            declaration_items(&sources[7], "required_dependencies"),
            base_required
        );

        let first = canonical_from_source(baseline);
        let first_revision: ComponentRevisionV1 = component_revision_v1(&first);
        let first_fingerprint = *crate::component_manifest_canonical::fingerprint_v3(&first).as_bytes();
        unique_fingerprints.insert(first_fingerprint);
        for source in &sources {
            let canonical = canonical_from_source(source);
            if canonical != first {
                canonical_mismatches += 1;
            }
            if component_revision_v1(&canonical) != first_revision {
                revision_mismatches += 1;
            }
            assert_eq!(
                *crate::component_manifest_canonical::fingerprint_v3(&canonical).as_bytes(),
                first_fingerprint
            );
            constructions += 1;
            if source != baseline {
                let delta = revision_delta_v1(&first, &canonical).unwrap();
                if !delta.is_empty() || delta.changed_len() != 0 {
                    nonempty_deltas += 1;
                }
                delta_comparisons += 1;
                let facts = update_compatibility_facts_v1(&delta);
                if facts_signature(&facts) != [0, 0, 0, 0, 0, 0] {
                    facts_mismatches += 1;
                    all_six_set_counters_zero = false;
                }
                assert!(facts.same_canonical_content());
                assert!(facts.same_revision_identity());
                assert!(!facts.fingerprint_changed());
            }
        }
    }
    assert_eq!(constructions, 16_000);
    assert_eq!(delta_comparisons, 14_000);
    assert_eq!(canonical_mismatches, 0);
    assert_eq!(revision_mismatches, 0);
    assert_eq!(nonempty_deltas, 0);
    assert_eq!(facts_mismatches, 0);
    assert!(all_six_set_counters_zero);
    assert_eq!(unique_fingerprints.len(), 2_000);
    eprintln!(
        "CM6B_R2_SOURCE_EQUIVALENCE bases=2000 variants=8 unique_variant_kinds=8 unique_sources_per_base=8 constructions=16000 delta_comparisons=14000 canonical_mismatches=0 revision_mismatches=0 nonempty_deltas=0 facts_mismatches=0 all_six_set_counters_zero=true"
    );
}
