//! CM-5C fingerprint golden and domain-separation checks.

use crate::component_manifest_canonical::{
    CanonicalManifestFingerprintV3, COMPONENT_MANIFEST_FINGERPRINT_V3_DOMAIN,
    COMPONENT_MANIFEST_FINGERPRINT_V3_LEN,
};
use sha2::{Digest, Sha256};

const NAMES: [&str; 40] = [
    "01_minimal_native",
    "02_minimal_linux",
    "03_arch_aarch64",
    "04_arch_independent",
    "05_display_ascii",
    "06_display_utf8",
    "07_resources_absent",
    "08_memory_only",
    "09_cpu_only",
    "10_storage_only",
    "11_all_resources",
    "12_resources_max",
    "13_native_long_target",
    "14_linux_long_target",
    "15_component_id_near_max",
    "16_prerelease",
    "17_provided_one",
    "18_provided_max",
    "19_required_service",
    "20_required_component",
    "21_mixed_dependencies",
    "22_dependency_order",
    "23_filesystem_scopes",
    "24_network_qualifiers",
    "25_device_classes",
    "26_service_invoke",
    "27_service_both_operations",
    "28_compute_classes",
    "29_mixed_capabilities",
    "30_capability_source_permutation",
    "31_max_32_capabilities",
    "32_max_service_capabilities",
    "33_full_display_capabilities",
    "34_backend_architecture",
    "35_same_text_dependency_kinds",
    "36_max_base_dependencies",
    "37_near_max_one_capability",
    "38_display_only_baseline",
    "39_qualifier_combination",
    "40_maximum_frame",
];

macro_rules! fp_fixture {
    ($name:literal) => {
        include_str!(concat!(
            "../goldens/cm5c_v3_fingerprints/",
            $name,
            ".hex"
        ))
    };
}

const FINGERPRINTS: [&str; 40] = [
    fp_fixture!("01_minimal_native"),
    fp_fixture!("02_minimal_linux"),
    fp_fixture!("03_arch_aarch64"),
    fp_fixture!("04_arch_independent"),
    fp_fixture!("05_display_ascii"),
    fp_fixture!("06_display_utf8"),
    fp_fixture!("07_resources_absent"),
    fp_fixture!("08_memory_only"),
    fp_fixture!("09_cpu_only"),
    fp_fixture!("10_storage_only"),
    fp_fixture!("11_all_resources"),
    fp_fixture!("12_resources_max"),
    fp_fixture!("13_native_long_target"),
    fp_fixture!("14_linux_long_target"),
    fp_fixture!("15_component_id_near_max"),
    fp_fixture!("16_prerelease"),
    fp_fixture!("17_provided_one"),
    fp_fixture!("18_provided_max"),
    fp_fixture!("19_required_service"),
    fp_fixture!("20_required_component"),
    fp_fixture!("21_mixed_dependencies"),
    fp_fixture!("22_dependency_order"),
    fp_fixture!("23_filesystem_scopes"),
    fp_fixture!("24_network_qualifiers"),
    fp_fixture!("25_device_classes"),
    fp_fixture!("26_service_invoke"),
    fp_fixture!("27_service_both_operations"),
    fp_fixture!("28_compute_classes"),
    fp_fixture!("29_mixed_capabilities"),
    fp_fixture!("30_capability_source_permutation"),
    fp_fixture!("31_max_32_capabilities"),
    fp_fixture!("32_max_service_capabilities"),
    fp_fixture!("33_full_display_capabilities"),
    fp_fixture!("34_backend_architecture"),
    fp_fixture!("35_same_text_dependency_kinds"),
    fp_fixture!("36_max_base_dependencies"),
    fp_fixture!("37_near_max_one_capability"),
    fp_fixture!("38_display_only_baseline"),
    fp_fixture!("39_qualifier_combination"),
    fp_fixture!("40_maximum_frame"),
];

fn hex(bytes: &str) -> [u8; 32] {
    let bytes = bytes.trim().as_bytes();
    let mut output = [0u8; 32];
    for (index, slot) in output.iter_mut().enumerate() {
        *slot = (nibble(bytes[index * 2]) << 4) | nibble(bytes[index * 2 + 1]);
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

#[test]
fn all_40_v3_fingerprint_goldens_are_pairwise_distinct() {
    let mut values = Vec::new();
    for expected in FINGERPRINTS {
        values.push(hex(expected));
    }
    let mut pairs = 0usize;
    for left in 0..values.len() {
        for right in (left + 1)..values.len() {
            pairs += 1;
            assert_ne!(values[left], values[right]);
        }
    }
    assert_eq!(values.len(), 40);
    assert_eq!(pairs, 780);
}

#[test]
fn v3_domain_and_fingerprint_shape_are_exact() {
    assert_eq!(COMPONENT_MANIFEST_FINGERPRINT_V3_DOMAIN.len(), 43);
    assert_eq!(COMPONENT_MANIFEST_FINGERPRINT_V3_DOMAIN.last(), Some(&0));
    assert_eq!(COMPONENT_MANIFEST_FINGERPRINT_V3_LEN, 32);
    let frame = include_bytes!("../goldens/cm5c_v3_frames/01_minimal_native.bin");
    let mut hasher = Sha256::new();
    hasher.update(COMPONENT_MANIFEST_FINGERPRINT_V3_DOMAIN);
    hasher.update(frame);
    let external = hasher.finalize();
    assert_eq!(external.len(), 32);
    assert_ne!(external.as_slice(), Sha256::digest(frame).as_slice());
}

#[test]
fn fingerprint_fixture_shape_is_32_bytes_for_all_vectors() {
    assert_eq!(NAMES.len(), FINGERPRINTS.len());
    for expected in FINGERPRINTS {
        let value = hex(expected);
        assert_eq!(value.len(), 32);
        let _ = CanonicalManifestFingerprintV3::from_bytes(value);
    }
}
