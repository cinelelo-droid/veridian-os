//! Independent V3 frame inspection and caller-buffer contracts.

use crate::component_manifest_canonical::{
    canonicalize_v3, encode_v3_into, encoded_len_v3, fingerprint_v3,
    CanonicalManifestFingerprintV3, COMPONENT_MANIFEST_FINGERPRINT_V3_DOMAIN,
    MAX_CANONICAL_BINARY_V3_LEN,
};
use crate::component_manifest_parse::{parse_manifest_document_default, ParsedSourceManifest};
use crate::component_manifest_validate::validate_manifest_v3;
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

macro_rules! frame_fixture {
    ($name:literal) => {
        include_bytes!(concat!(
            "../goldens/cm5c_v3_frames/",
            $name,
            ".bin"
        ))
    };
}

const FRAMES: [&[u8]; 40] = [
    frame_fixture!("01_minimal_native"),
    frame_fixture!("02_minimal_linux"),
    frame_fixture!("03_arch_aarch64"),
    frame_fixture!("04_arch_independent"),
    frame_fixture!("05_display_ascii"),
    frame_fixture!("06_display_utf8"),
    frame_fixture!("07_resources_absent"),
    frame_fixture!("08_memory_only"),
    frame_fixture!("09_cpu_only"),
    frame_fixture!("10_storage_only"),
    frame_fixture!("11_all_resources"),
    frame_fixture!("12_resources_max"),
    frame_fixture!("13_native_long_target"),
    frame_fixture!("14_linux_long_target"),
    frame_fixture!("15_component_id_near_max"),
    frame_fixture!("16_prerelease"),
    frame_fixture!("17_provided_one"),
    frame_fixture!("18_provided_max"),
    frame_fixture!("19_required_service"),
    frame_fixture!("20_required_component"),
    frame_fixture!("21_mixed_dependencies"),
    frame_fixture!("22_dependency_order"),
    frame_fixture!("23_filesystem_scopes"),
    frame_fixture!("24_network_qualifiers"),
    frame_fixture!("25_device_classes"),
    frame_fixture!("26_service_invoke"),
    frame_fixture!("27_service_both_operations"),
    frame_fixture!("28_compute_classes"),
    frame_fixture!("29_mixed_capabilities"),
    frame_fixture!("30_capability_source_permutation"),
    frame_fixture!("31_max_32_capabilities"),
    frame_fixture!("32_max_service_capabilities"),
    frame_fixture!("33_full_display_capabilities"),
    frame_fixture!("34_backend_architecture"),
    frame_fixture!("35_same_text_dependency_kinds"),
    frame_fixture!("36_max_base_dependencies"),
    frame_fixture!("37_near_max_one_capability"),
    frame_fixture!("38_display_only_baseline"),
    frame_fixture!("39_qualifier_combination"),
    frame_fixture!("40_maximum_frame"),
];

struct Cursor<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl<'a> Cursor<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, position: 0 }
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8], ()> {
        let end = self.position.checked_add(length).ok_or(())?;
        let value = self.bytes.get(self.position..end).ok_or(())?;
        self.position = end;
        Ok(value)
    }

    fn u8(&mut self) -> Result<u8, ()> {
        Ok(*self.take(1)?.first().ok_or(())?)
    }

    fn u16(&mut self) -> Result<u16, ()> {
        Ok(u16::from_le_bytes(
            self.take(2)?.try_into().map_err(|_| ())?,
        ))
    }

    fn id(&mut self) -> Result<(), ()> {
        let length = self.u16()? as usize;
        self.take(length).map(|_| ())
    }

    fn optional_limit(&mut self, width: usize) -> Result<(), ()> {
        match self.u8()? {
            0 => Ok(()),
            1 => self.take(width).map(|_| ()),
            _ => Err(()),
        }
    }

    fn capability(&mut self) -> Result<(), ()> {
        match self.u8()? {
            1 => {
                self.take(2)?;
                Ok(())
            }
            2 => {
                self.take(3)?;
                Ok(())
            }
            3 => {
                self.take(2)?;
                Ok(())
            }
            4 => {
                self.id()?;
                if matches!(self.u8()?, 1 | 2) {
                    Ok(())
                } else {
                    Err(())
                }
            }
            5 => {
                self.take(2)?;
                Ok(())
            }
            _ => Err(()),
        }
    }
}

fn inspect(frame: &[u8]) -> Result<usize, ()> {
    let mut cursor = Cursor::new(frame);
    if cursor.take(4)? != b"VCMF" || cursor.u8()? != 3 || cursor.u8()? != 0 {
        return Err(());
    }
    if cursor.u16()? as usize != frame.len() {
        return Err(());
    }
    if cursor.u16()? != 3 || cursor.u16()? != 0 {
        return Err(());
    }
    cursor.id()?;
    cursor.take(12)?;
    let prerelease_len = cursor.u8()? as usize;
    cursor.take(prerelease_len)?;
    match cursor.u8()? {
        0 => {}
        1 => cursor.id()?,
        _ => return Err(()),
    }
    if !matches!(cursor.u8()?, 1..=3) || !matches!(cursor.u8()?, 1..=2) {
        return Err(());
    }
    cursor.optional_limit(8)?;
    cursor.optional_limit(4)?;
    cursor.optional_limit(8)?;
    if !matches!(cursor.u8()?, 1 | 2) {
        return Err(());
    }
    cursor.id()?;

    let provided = cursor.u8()? as usize;
    for _ in 0..provided {
        cursor.id()?;
    }
    let required = cursor.u8()? as usize;
    for _ in 0..required {
        if !matches!(cursor.u8()?, 1 | 2) {
            return Err(());
        }
        cursor.id()?;
    }
    let capability_offset = cursor.position;
    let capabilities = cursor.u8()? as usize;
    if capabilities > 32 {
        return Err(());
    }
    for _ in 0..capabilities {
        cursor.capability()?;
    }
    if cursor.position != frame.len() {
        return Err(());
    }
    Ok(capability_offset)
}

fn canonical_from_source(source: &str) -> crate::component_manifest_canonical::CanonicalManifestV3 {
    let parsed = parse_manifest_document_default(source.as_bytes()).unwrap();
    let source = match parsed {
        ParsedSourceManifest::V3(value) => value,
        _ => panic!("expected V3 source"),
    };
    canonicalize_v3(&validate_manifest_v3(&source).unwrap())
}

#[test]
fn independent_inspector_accepts_all_40_v3_frames() {
    assert_eq!(NAMES.len(), FRAMES.len());
    for (name, frame) in NAMES.iter().zip(FRAMES) {
        assert!(inspect(frame).is_ok(), "{name}");
    }
}

#[test]
fn independent_inspector_rejects_unknown_capability_tag() {
    let mut frame = frame_fixture!("29_mixed_capabilities").to_vec();
    let offset = inspect(&frame).unwrap();
    frame[offset + 1] = 0xff;
    assert!(inspect(&frame).is_err());
}

#[test]
fn caller_buffer_contract_covers_three_profiles_and_all_undersizes() {
    let sources = [
        include_str!("../goldens/cm5c_v3_sources/01_minimal_native.toml"),
        include_str!("../goldens/cm5c_v3_sources/29_mixed_capabilities.toml"),
        include_str!("../goldens/cm5c_v3_sources/40_maximum_frame.toml"),
    ];
    for source in sources {
        let canonical = canonical_from_source(source);
        let required = encoded_len_v3(&canonical) as usize;
        assert!(required <= MAX_CANONICAL_BINARY_V3_LEN as usize);
        for available in 0..required {
            let mut output = vec![0xa5; available];
            let before = output.clone();
            assert!(encode_v3_into(&canonical, &mut output).is_err());
            assert_eq!(output, before);
        }
        for fill in [0x00, 0xa5, 0xff] {
            let mut output = vec![fill; required + 17];
            let frame = encode_v3_into(&canonical, &mut output).unwrap();
            let frame_len = frame.len();
            assert_eq!(frame_len, required);
            let expected = frame.to_vec();
            assert_eq!(&output[..frame_len], expected.as_slice());
            assert!(output[frame_len..].iter().all(|byte| *byte == fill));
        }
    }
}

#[test]
fn streamed_v3_fingerprint_matches_direct_sha256_10000_times() {
    let source = include_str!("../goldens/cm5c_v3_sources/29_mixed_capabilities.toml");
    let canonical = canonical_from_source(source);
    let mut output = vec![0; encoded_len_v3(&canonical) as usize];
    let frame = encode_v3_into(&canonical, &mut output).unwrap().to_vec();
    for _ in 0..10_000 {
        let mut hasher = Sha256::new();
        hasher.update(COMPONENT_MANIFEST_FINGERPRINT_V3_DOMAIN);
        hasher.update(&frame);
        let mut expected = [0u8; 32];
        expected.copy_from_slice(&hasher.finalize());
        assert_eq!(
            fingerprint_v3(&canonical),
            CanonicalManifestFingerprintV3::from_bytes(expected)
        );
    }
}
