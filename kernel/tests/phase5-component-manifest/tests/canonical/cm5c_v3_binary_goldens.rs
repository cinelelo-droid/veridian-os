//! CM-5C V3 binary goldens produced by the independent Python reference.

use crate::component_manifest_canonical::{
    canonicalize_v3, encode_v3_into, encoded_len_v3, fingerprint_v3,
    CanonicalManifestFingerprintV3, MAX_CANONICAL_BINARY_V3_LEN,
};
use crate::component_manifest_parse::{parse_manifest_document_default, ParsedSourceManifest};
use crate::component_manifest_validate::validate_manifest_v3;

struct Golden {
    name: &'static str,
    source: &'static str,
    frame: &'static [u8],
    fingerprint: &'static str,
}

macro_rules! golden {
    ($name:literal) => {
        Golden {
            name: $name,
            source: include_str!(concat!(
                "../goldens/cm5c_v3_sources/",
                $name,
                ".toml"
            )),
            frame: include_bytes!(concat!(
                "../goldens/cm5c_v3_frames/",
                $name,
                ".bin"
            )),
            fingerprint: include_str!(concat!(
                "../goldens/cm5c_v3_fingerprints/",
                $name,
                ".hex"
            )),
        }
    };
}

const GOLDENS: [Golden; 40] = [
    golden!("01_minimal_native"),
    golden!("02_minimal_linux"),
    golden!("03_arch_aarch64"),
    golden!("04_arch_independent"),
    golden!("05_display_ascii"),
    golden!("06_display_utf8"),
    golden!("07_resources_absent"),
    golden!("08_memory_only"),
    golden!("09_cpu_only"),
    golden!("10_storage_only"),
    golden!("11_all_resources"),
    golden!("12_resources_max"),
    golden!("13_native_long_target"),
    golden!("14_linux_long_target"),
    golden!("15_component_id_near_max"),
    golden!("16_prerelease"),
    golden!("17_provided_one"),
    golden!("18_provided_max"),
    golden!("19_required_service"),
    golden!("20_required_component"),
    golden!("21_mixed_dependencies"),
    golden!("22_dependency_order"),
    golden!("23_filesystem_scopes"),
    golden!("24_network_qualifiers"),
    golden!("25_device_classes"),
    golden!("26_service_invoke"),
    golden!("27_service_both_operations"),
    golden!("28_compute_classes"),
    golden!("29_mixed_capabilities"),
    golden!("30_capability_source_permutation"),
    golden!("31_max_32_capabilities"),
    golden!("32_max_service_capabilities"),
    golden!("33_full_display_capabilities"),
    golden!("34_backend_architecture"),
    golden!("35_same_text_dependency_kinds"),
    golden!("36_max_base_dependencies"),
    golden!("37_near_max_one_capability"),
    golden!("38_display_only_baseline"),
    golden!("39_qualifier_combination"),
    golden!("40_maximum_frame"),
];

fn hex(bytes: &str) -> [u8; 32] {
    let bytes = bytes.trim().as_bytes();
    assert_eq!(bytes.len(), 64);
    let mut output = [0u8; 32];
    let mut index = 0usize;
    while index < output.len() {
        output[index] = (nibble(bytes[index * 2]) << 4) | nibble(bytes[index * 2 + 1]);
        index += 1;
    }
    output
}

fn nibble(value: u8) -> u8 {
    match value {
        b'0'..=b'9' => value - b'0',
        b'a'..=b'f' => value - b'a' + 10,
        _ => panic!("invalid lowercase hexadecimal digit"),
    }
}

fn validated(source: &str) -> crate::component_manifest_validate::ValidatedManifestV3 {
    let parsed = parse_manifest_document_default(source.as_bytes()).unwrap();
    let source = match parsed {
        ParsedSourceManifest::V3(source) => source,
        _ => panic!("golden source did not parse as V3"),
    };
    validate_manifest_v3(&source).unwrap()
}

#[test]
fn all_40_v3_binary_goldens_match_independent_fixtures() {
    let mut frames = Vec::new();
    let mut fingerprints = Vec::new();
    for golden in GOLDENS {
        let validated = validated(golden.source);
        let canonical = canonicalize_v3(&validated);
        assert_eq!(
            encoded_len_v3(&canonical) as usize,
            golden.frame.len(),
            "{}",
            golden.name
        );
        let mut output = vec![0xa5; MAX_CANONICAL_BINARY_V3_LEN as usize + 17];
        let frame = encode_v3_into(&canonical, &mut output).unwrap();
        assert_eq!(frame, golden.frame, "{}", golden.name);
        let frame_len = frame.len();
        let frame_copy = frame.to_vec();
        let _ = frame;
        assert!(output[frame_len..].iter().all(|byte| *byte == 0xa5));
        let expected = hex(golden.fingerprint);
        let actual = fingerprint_v3(&canonical);
        assert_eq!(
            actual,
            CanonicalManifestFingerprintV3::from_bytes(expected),
            "{}",
            golden.name
        );
        frames.push(frame_copy);
        fingerprints.push(expected);
    }
    assert_eq!(frames.len(), 40);
    assert_eq!(
        frames
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len(),
        40
    );
    assert_eq!(
        fingerprints
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len(),
        40
    );
}

#[test]
fn all_40_v3_binary_goldens_are_pairwise_distinct() {
    let mut frames = Vec::new();
    for golden in GOLDENS {
        frames.push(golden.frame);
    }
    let mut pairs = 0usize;
    for left in 0..frames.len() {
        for right in (left + 1)..frames.len() {
            pairs += 1;
            assert_ne!(frames[left], frames[right]);
        }
    }
    assert_eq!(pairs, 780);
}

#[test]
fn maximum_v3_golden_has_exact_normative_length() {
    let golden = GOLDENS
        .iter()
        .find(|case| case.name == "40_maximum_frame")
        .unwrap();
    assert_eq!(golden.frame.len(), 11_005);
    let validated = validated(golden.source);
    let canonical = canonicalize_v3(&validated);
    assert_eq!(encoded_len_v3(&canonical), MAX_CANONICAL_BINARY_V3_LEN);
}
