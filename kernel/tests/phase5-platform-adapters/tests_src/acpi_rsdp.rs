//! ACPI RSDP validation and root-selection tests.

use crate::platform::adapters::{
    ACPI_RSDP_V1_LENGTH, ACPI_RSDP_V2_MIN_LENGTH, AcpiRootKind, AdapterError, AdapterInput,
    parse_acpi_rsdp,
};
use crate::platform::FirmwareSource;

fn fix_legacy_checksum(buf: &mut [u8]) {
    assert!(buf.len() >= 20);
    buf[8] = 0;
    let mut sum: u8 = 0;
    for &b in &buf[0..20] {
        sum = sum.wrapping_add(b);
    }
    buf[8] = sum.wrapping_neg();
}

fn fix_extended_checksum(buf: &mut [u8], length: usize) {
    assert!(length >= 36 && buf.len() >= length);
    // Fix legacy first so bytes 0..20 sum to 0.
    fix_legacy_checksum(buf);
    buf[32] = 0; // extended checksum field
    let mut sum: u8 = 0;
    for &b in &buf[0..length] {
        sum = sum.wrapping_add(b);
    }
    buf[32] = sum.wrapping_neg();
}

fn make_rsdp_v0(rsdt: u32) -> [u8; 20] {
    let mut buf = [0u8; 20];
    buf[0..8].copy_from_slice(b"RSD PTR ");
    buf[9..15].copy_from_slice(b"OEMID1");
    buf[15] = 0; // revision
    buf[16..20].copy_from_slice(&rsdt.to_le_bytes());
    fix_legacy_checksum(&mut buf);
    buf
}

fn make_rsdp_v2(revision: u8, length: u32, rsdt: u32, xsdt: u64) -> Vec<u8> {
    let len = length as usize;
    let mut buf = vec![0u8; len];
    buf[0..8].copy_from_slice(b"RSD PTR ");
    buf[9..15].copy_from_slice(b"OEMID2");
    buf[15] = revision;
    buf[16..20].copy_from_slice(&rsdt.to_le_bytes());
    buf[20..24].copy_from_slice(&length.to_le_bytes());
    buf[24..32].copy_from_slice(&xsdt.to_le_bytes());
    // reserved at 33..36 remain zero when len >= 36
    fix_extended_checksum(&mut buf, len);
    buf
}

#[test]
fn revision_0_valid() {
    let bytes = make_rsdp_v0(0x1000);
    let input = AdapterInput::new(FirmwareSource::Acpi, 3, 0xABCD, &bytes);
    let rsdp = parse_acpi_rsdp(input).unwrap();
    assert_eq!(rsdp.revision(), 0);
    assert_eq!(rsdp.rsdt_address(), 0x1000);
    assert_eq!(rsdp.xsdt_address(), None);
    assert_eq!(rsdp.bytes().len(), ACPI_RSDP_V1_LENGTH as usize);
    assert_eq!(rsdp.oem_id(), *b"OEMID1");
}

#[test]
fn revision_2_valid() {
    let bytes = make_rsdp_v2(2, 36, 0x2000, 0x1_0000_3000);
    let input = AdapterInput::new(FirmwareSource::Acpi, 1, 42, &bytes);
    let rsdp = parse_acpi_rsdp(input).unwrap();
    assert_eq!(rsdp.revision(), 2);
    assert_eq!(rsdp.rsdt_address(), 0x2000);
    assert_eq!(rsdp.xsdt_address(), Some(0x1_0000_3000));
    assert_eq!(rsdp.bytes().len(), ACPI_RSDP_V2_MIN_LENGTH as usize);
}

#[test]
fn revision_3_backward_compatible() {
    let bytes = make_rsdp_v2(3, 36, 0x4000, 0x5000);
    let rsdp = parse_acpi_rsdp(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &bytes)).unwrap();
    assert_eq!(rsdp.revision(), 3);
    assert_eq!(rsdp.selected_root().unwrap(), (AcpiRootKind::Xsdt, 0x5000));
}

#[test]
fn revision_1_rejected() {
    let mut bytes = make_rsdp_v2(2, 36, 0x1000, 0);
    bytes[15] = 1;
    fix_extended_checksum(&mut bytes, 36);
    let err = parse_acpi_rsdp(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &bytes)).unwrap_err();
    assert_eq!(
        err,
        AdapterError::UnsupportedAcpiRsdpRevision { revision: 1 }
    );
}

#[test]
fn wrong_input_source() {
    let bytes = make_rsdp_v0(0x1000);
    let err =
        parse_acpi_rsdp(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &bytes)).unwrap_err();
    assert_eq!(
        err,
        AdapterError::UnexpectedInputSource {
            expected: FirmwareSource::Acpi,
            actual: FirmwareSource::DeviceTree,
        }
    );
}

#[test]
fn wrong_signature() {
    let mut bytes = make_rsdp_v0(0x1000);
    bytes[0] = b'X';
    fix_legacy_checksum(&mut bytes);
    let err = parse_acpi_rsdp(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &bytes)).unwrap_err();
    assert_eq!(err, AdapterError::InvalidAcpiRsdpSignature);
}

#[test]
fn truncated_before_20() {
    let full = make_rsdp_v0(0x1000);
    for len in 0..20 {
        let err = parse_acpi_rsdp(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &full[..len]))
            .unwrap_err();
        match err {
            AdapterError::TruncatedInput { needed, .. } => {
                assert_eq!(needed, u64::from(ACPI_RSDP_V1_LENGTH));
            }
            other => panic!("unexpected error for len {len}: {other:?}"),
        }
    }
}

#[test]
fn legacy_checksum_wrong() {
    let mut bytes = make_rsdp_v0(0x1000);
    bytes[8] = bytes[8].wrapping_add(1);
    let err = parse_acpi_rsdp(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &bytes)).unwrap_err();
    assert_eq!(err, AdapterError::AcpiLegacyChecksumMismatch);
}

#[test]
fn length_below_36() {
    let mut bytes = make_rsdp_v2(2, 36, 0x1000, 0);
    bytes[20..24].copy_from_slice(&35u32.to_le_bytes());
    // recompute would need length 35 buffer — corrupt length field only
    fix_legacy_checksum(&mut bytes);
    // extended checksum over wrong declared length is not reached if length < 36
    let err = parse_acpi_rsdp(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &bytes)).unwrap_err();
    assert_eq!(err, AdapterError::InvalidAcpiRsdpLength { length: 35 });
}

#[test]
fn length_exceeds_input() {
    let mut bytes = make_rsdp_v2(2, 36, 0x1000, 0);
    bytes[20..24].copy_from_slice(&64u32.to_le_bytes());
    fix_legacy_checksum(&mut bytes);
    let err = parse_acpi_rsdp(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &bytes)).unwrap_err();
    assert_eq!(err, AdapterError::InvalidAcpiRsdpLength { length: 64 });
}

#[test]
fn extended_checksum_wrong() {
    let mut bytes = make_rsdp_v2(2, 36, 0x1000, 0x2000);
    bytes[32] = bytes[32].wrapping_add(1);
    let err = parse_acpi_rsdp(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &bytes)).unwrap_err();
    assert_eq!(err, AdapterError::AcpiExtendedChecksumMismatch);
}

#[test]
fn xsdt_preferred() {
    let bytes = make_rsdp_v2(2, 36, 0xAAAA, 0xBBBB);
    let rsdp = parse_acpi_rsdp(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &bytes)).unwrap();
    assert_eq!(rsdp.selected_root().unwrap(), (AcpiRootKind::Xsdt, 0xBBBB));
}

#[test]
fn rsdt_fallback_when_xsdt_zero() {
    let bytes = make_rsdp_v2(2, 36, 0xCCCC, 0);
    let rsdp = parse_acpi_rsdp(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &bytes)).unwrap();
    assert_eq!(rsdp.selected_root().unwrap(), (AcpiRootKind::Rsdt, 0xCCCC));
}

#[test]
fn no_root_available() {
    let bytes = make_rsdp_v2(2, 36, 0, 0);
    let rsdp = parse_acpi_rsdp(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &bytes)).unwrap();
    assert_eq!(
        rsdp.selected_root().unwrap_err(),
        AdapterError::MissingAcpiRootTable
    );

    let v0 = make_rsdp_v0(0);
    let rsdp = parse_acpi_rsdp(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &v0)).unwrap();
    assert_eq!(
        rsdp.selected_root().unwrap_err(),
        AdapterError::MissingAcpiRootTable
    );
}

#[test]
fn trailing_bytes_after_declared_length_ignored() {
    let mut bytes = make_rsdp_v2(2, 36, 0x1000, 0x2000);
    bytes.extend_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]);
    let rsdp = parse_acpi_rsdp(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &bytes)).unwrap();
    assert_eq!(rsdp.bytes().len(), 36);
    assert_eq!(rsdp.bytes().as_ptr(), bytes.as_ptr());
}

#[test]
fn source_instance_and_catalogue_object_preserved() {
    let bytes = make_rsdp_v0(0x1000);
    let rsdp = parse_acpi_rsdp(AdapterInput::new(
        FirmwareSource::Acpi,
        7,
        0xCAFE_BABE,
        &bytes,
    ))
    .unwrap();
    assert_eq!(rsdp.source_instance(), 7);
    assert_eq!(rsdp.object_id().catalogue_object(), 0xCAFE_BABE);
    assert_eq!(rsdp.object_id().ordinal(), 0);
}

#[test]
fn rsdp_v2_truncation_matrix_no_panic() {
    let full = make_rsdp_v2(2, 36, 0x1000, 0x2000);
    for len in 0..full.len() {
        let result = parse_acpi_rsdp(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &full[..len]));
        assert!(result.is_err(), "prefix length {len} must fail validation");
    }
    // full length succeeds
    assert!(parse_acpi_rsdp(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &full)).is_ok());
}

#[test]
fn envelope_parsers_do_not_emit_platform_fragments_acpi() {
    // Architectural: parse_acpi_rsdp returns only AcpiRsdp, never a fragment.
    let bytes = make_rsdp_v0(0x1000);
    let rsdp = parse_acpi_rsdp(AdapterInput::new(FirmwareSource::Acpi, 0, 1, &bytes)).unwrap();
    let _ = (rsdp.revision(), rsdp.bytes(), rsdp.object_id());
}
