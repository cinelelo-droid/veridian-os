//! Phase 3 — DMAR (Intel VT-d) / IVRS (AMD-Vi) golden + negative parser tests.
//!
//! These run the PRODUCTION parsers (`kernel/src/acpi/{sdt,dmar,ivrs}.rs`,
//! included by `#[path]` in the harness); only `phys_slice` is shimmed to a
//! process-local byte pool. Every malformed/missing-table case must yield a
//! typed `AcpiError` (fail-closed) — never a panic.

use crate::acpi::dmar;
use crate::acpi::ivrs;
use crate::acpi::sdt::{Signature, SdtDescriptor};
use crate::acpi::{set_table, AcpiError, TEST_TABLE_PHYS};

/// `set_table` installs into the process-global `acpi::TABLE_POOL` and
/// `parse` reads it back through `phys_slice` — an install/parse pair in
/// one test must not interleave with another test's install. The pool is
/// exclusive to this file (no other module produces `SdtDescriptor`s),
/// so a file-local lock suffices; tests that share state with the wider
/// suite use `crate::test_sync::SHARED_STATE` instead.
static TABLE_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Build a complete ACPI SDT (36-byte header + body) with a valid checksum.
/// Standard header layout: 0-3 signature, 4-7 length (u32), 8 revision,
/// 9 checksum, 10-15 OEM ID, 16-23 OEM table ID, 24-27 OEM revision,
/// 28-31 creator ID, 32-35 creator revision.
fn sdt(sig: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let total = 36 + body.len();
    let mut bytes = Vec::with_capacity(total);
    bytes.extend_from_slice(sig);
    bytes.extend_from_slice(&(total as u32).to_le_bytes());
    bytes.push(1); // revision
    bytes.push(0); // checksum placeholder
    bytes.extend_from_slice(&[0u8; 26]); // OEM id/table id, OEM rev, creator id/rev
    bytes.extend_from_slice(body);
    let sum: u8 = bytes.iter().fold(0u8, |a, b| a.wrapping_add(*b));
    bytes[9] = sum.wrapping_neg();
    bytes
}

/// Golden DMAR: header + one include-all DRHD (with one PCI-endpoint scope) +
/// one RMRR (with one scope).
fn golden_dmar() -> Vec<u8> {
    let mut body = Vec::new();
    body.push(0x26); // host address width (raw; parser stores it verbatim)
    body.push(0x00); // table flags
    body.extend_from_slice(&[0u8; 10]); // reserved
    // DRHD: type 0, length 24, flags INCLUDE_ALL, segment 0, base FED90000,
    // one PCI-endpoint scope (bus 0, dev 1f, fn 0).
    body.extend_from_slice(&0u16.to_le_bytes());
    body.extend_from_slice(&24u16.to_le_bytes());
    body.push(0x01);
    body.push(0x00);
    body.extend_from_slice(&0u16.to_le_bytes());
    body.extend_from_slice(&0xFED9_0000u64.to_le_bytes());
    body.extend_from_slice(&[1u8, 8, 0, 0, 0, 0, 0x1f, 0]);
    // RMRR: type 1, length 32, segment 0, base 0x1000_0000, limit 0x1000_ffff,
    // one scope.
    body.extend_from_slice(&1u16.to_le_bytes());
    body.extend_from_slice(&32u16.to_le_bytes());
    body.extend_from_slice(&[0u8; 2]); // reserved
    body.extend_from_slice(&0u16.to_le_bytes());
    body.extend_from_slice(&0x1000_0000u64.to_le_bytes());
    body.extend_from_slice(&0x1000_FFFFu64.to_le_bytes());
    body.extend_from_slice(&[1u8, 8, 0, 0, 0, 0, 0x1f, 0]);
    sdt(b"DMAR", &body)
}

/// DMAR with only an unknown (ATSR, type 2) structure: must be tolerated.
fn dmar_with_atsr() -> Vec<u8> {
    let mut body = Vec::new();
    body.push(0x26);
    body.push(0x00);
    body.extend_from_slice(&[0u8; 10]);
    body.extend_from_slice(&2u16.to_le_bytes()); // ATSR
    body.extend_from_slice(&16u16.to_le_bytes());
    body.extend_from_slice(&[0u8; 12]);
    sdt(b"DMAR", &body)
}

/// Golden IVRS: header + one IVHD type 0x10 (two device entries) + one IVMD
/// range block.
fn golden_ivrs() -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&0x0000_0001u32.to_le_bytes()); // IVInfo
    body.extend_from_slice(&[0u8; 8]); // reserved
    // IVHD type 0x10: length 32, device 0, cap offset 0x40, base FED80000,
    // segment 0, info 1, feature 0x0f000000, two 4-byte device entries.
    body.push(0x10);
    body.push(0x00);
    body.extend_from_slice(&32u16.to_le_bytes());
    body.extend_from_slice(&0x0000u16.to_le_bytes());
    body.extend_from_slice(&0x0040u16.to_le_bytes());
    body.extend_from_slice(&0xFED8_0000u64.to_le_bytes());
    body.extend_from_slice(&0x0000u16.to_le_bytes());
    body.extend_from_slice(&0x0001u16.to_le_bytes());
    body.extend_from_slice(&0x0F00_0000u32.to_le_bytes());
    body.extend_from_slice(&[0x01, 0x00, 0x00, 0x00]); // type 1, device 0x0000
    body.extend_from_slice(&[0x02, 0x08, 0x00, 0x00]); // type 2, device 0x0008
    // IVMD range: type 0x21, length 32, device 0, aux 0, base 0x8000_0000,
    // length 0x0010_0000.
    body.push(0x21);
    body.push(0x00);
    body.extend_from_slice(&32u16.to_le_bytes());
    body.extend_from_slice(&0x0000u16.to_le_bytes());
    body.extend_from_slice(&0x0000u16.to_le_bytes());
    body.extend_from_slice(&[0u8; 8]); // reserved
    body.extend_from_slice(&0x8000_0000u64.to_le_bytes());
    body.extend_from_slice(&0x0010_0000u64.to_le_bytes());
    sdt(b"IVRS", &body)
}

/// IVRS with an IVHD type 0x40 (32-byte header incl. 8-byte EFR image) and one
/// device entry: proves the extended header is honored.
fn golden_ivrs_type40() -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&0x0000_0001u32.to_le_bytes());
    body.extend_from_slice(&[0u8; 8]);
    body.push(0x40);
    body.push(0x00);
    body.extend_from_slice(&36u16.to_le_bytes()); // 32 header + 4 entry
    body.extend_from_slice(&0x0000u16.to_le_bytes());
    body.extend_from_slice(&0x0040u16.to_le_bytes());
    body.extend_from_slice(&0xFED8_0000u64.to_le_bytes());
    body.extend_from_slice(&0x0000u16.to_le_bytes());
    body.extend_from_slice(&0x0001u16.to_le_bytes());
    body.extend_from_slice(&0x0F00_0000u32.to_le_bytes());
    body.extend_from_slice(&[0u8; 8]); // EFR image
    body.extend_from_slice(&[0x01, 0x05, 0x00, 0x00]); // device 0x0005
    sdt(b"IVRS", &body)
}

/// IVRS with only an unknown block type: must be tolerated.
fn ivrs_with_unknown_block() -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&0x0000_0001u32.to_le_bytes());
    body.extend_from_slice(&[0u8; 8]);
    body.push(0x7F); // unknown block type
    body.push(0x00);
    body.extend_from_slice(&4u16.to_le_bytes());
    sdt(b"IVRS", &body)
}

// ---------------------------------------------------------------------------
// Golden (well-formed) vectors
// ---------------------------------------------------------------------------

#[test]
fn golden_dmar_parses_units_and_scopes() {
    let _g = TABLE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let table =
        dmar::parse(set_table(&golden_dmar(), Signature::DMAR)).expect("golden DMAR must parse");
    assert_eq!(table.host_address_width, 0x26);
    assert_eq!(table.structures.len(), 2);
    assert_eq!(table.drhds.len(), 1);
    let drhd = &table.drhds[0];
    assert_eq!(drhd.segment, 0);
    assert_eq!(drhd.register_base, 0xFED9_0000);
    assert!(drhd.include_all);
    assert_eq!(drhd.scopes.len(), 1);
    assert_eq!(
        (drhd.scopes[0].bus, drhd.scopes[0].device, drhd.scopes[0].function),
        (0, 0x1f, 0)
    );
    assert_eq!(table.rmrrs.len(), 1);
    assert_eq!(table.rmrrs[0].base, 0x1000_0000);
    assert_eq!(table.rmrrs[0].limit, 0x1000_FFFF);
    assert_eq!(table.rmrrs[0].scopes.len(), 1);
}

#[test]
fn golden_dmar_unknown_structure_is_skipped() {
    let _g = TABLE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let table = dmar::parse(set_table(&dmar_with_atsr(), Signature::DMAR))
        .expect("ATSR-only DMAR must parse");
    assert_eq!(table.structures.len(), 1);
    assert_eq!(table.structures[0].kind, 2);
    assert_eq!(table.drhds.len(), 0);
    assert_eq!(table.rmrrs.len(), 0);
}

#[test]
fn golden_ivrs_parses_units_and_entries() {
    let _g = TABLE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let table =
        ivrs::parse(set_table(&golden_ivrs(), Signature::IVRS)).expect("golden IVRS must parse");
    assert_eq!(table.iv_info, 1);
    assert_eq!(table.blocks.len(), 2);
    assert_eq!(table.ivhds.len(), 1);
    let ivhd = &table.ivhds[0];
    assert_eq!(ivhd.block_type, 0x10);
    assert_eq!(ivhd.iommu_base, 0xFED8_0000);
    assert_eq!(ivhd.pci_segment_group, 0);
    assert_eq!(ivhd.device_entries.len(), 2);
    assert_eq!(ivhd.device_entries[0].device_id, 0);
    assert_eq!(ivhd.device_entries[1].device_id, 8);
    assert_eq!(table.ivmds.len(), 1);
    assert_eq!(table.ivmds[0].memory_base, 0x8000_0000);
    assert_eq!(table.ivmds[0].memory_length, 0x0010_0000);
}

#[test]
fn golden_ivrs_type40_extended_header() {
    let _g = TABLE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let table = ivrs::parse(set_table(&golden_ivrs_type40(), Signature::IVRS))
        .expect("type-0x40 IVRS must parse");
    assert_eq!(table.ivhds.len(), 1);
    let ivhd = &table.ivhds[0];
    assert_eq!(ivhd.block_type, 0x40);
    assert_eq!(ivhd.device_entries.len(), 1);
    assert_eq!(ivhd.device_entries[0].device_id, 5);
}

#[test]
fn golden_ivrs_unknown_block_is_skipped() {
    let _g = TABLE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let table = ivrs::parse(set_table(&ivrs_with_unknown_block(), Signature::IVRS))
        .expect("unknown-block IVRS must parse");
    assert_eq!(table.blocks.len(), 1);
    assert_eq!(table.ivhds.len(), 0);
    assert_eq!(table.ivmds.len(), 0);
}

#[test]
fn golden_sdt_read_descriptor_accepts_valid_table() {
    let _g = TABLE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let bytes = golden_dmar();
    let _ = set_table(&bytes, Signature::DMAR);
    let desc: SdtDescriptor = crate::acpi::sdt::read_descriptor(TEST_TABLE_PHYS)
        .expect("valid table must pass read_descriptor");
    assert_eq!(desc.signature, Signature::DMAR);
    assert_eq!(desc.length as usize, bytes.len());
    assert_eq!(desc.phys, TEST_TABLE_PHYS);
}

// ---------------------------------------------------------------------------
// Negative (malformed / fail-closed) vectors — DMAR
// ---------------------------------------------------------------------------

fn dmar_err(bytes: &[u8]) -> AcpiError {
    match dmar::parse(set_table(bytes, Signature::DMAR)) {
        Ok(_) => panic!("malformed DMAR must be rejected"),
        Err(err) => err,
    }
}

#[test]
fn negative_dmar_wrong_signature_rejected() {
    let _g = TABLE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let err = match dmar::parse(set_table(&golden_dmar(), Signature::XSDT)) {
        Ok(_) => panic!("wrong-signature DMAR must be rejected"),
        Err(err) => err,
    };
    assert_eq!(err, AcpiError::InvalidDmar);
}

#[test]
fn negative_dmar_short_header_rejected() {
    let _g = TABLE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(dmar_err(&sdt(b"DMAR", &[0u8; 11])), AcpiError::InvalidDmar);
}

#[test]
fn negative_dmar_structure_length_below_minimum() {
    let _g = TABLE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // DRHD structure with length 2 (< 4-byte remap header).
    assert_eq!(dmar_err(&sdt(b"DMAR", &[0u8, 0, 2, 0])), AcpiError::InvalidDmar);
}

#[test]
fn negative_dmar_structure_overruns_table() {
    let _g = TABLE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // DRHD structure claims 8 bytes but the table ends after 4.
    assert_eq!(dmar_err(&sdt(b"DMAR", &[0u8, 0, 8, 0])), AcpiError::InvalidDmar);
}

#[test]
fn negative_dmar_drhd_too_short() {
    let _g = TABLE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // DRHD length 15 < 16-byte minimum.
    let mut body = vec![0u8, 0, 15, 0, 0, 0, 0, 0];
    body.extend_from_slice(&[0u8; 7]);
    assert_eq!(dmar_err(&sdt(b"DMAR", &body)), AcpiError::InvalidDmar);
}

#[test]
fn negative_dmar_rmrr_too_short() {
    let _g = TABLE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // RMRR length 20 < 24-byte minimum.
    let mut body = vec![1u8, 0, 20, 0, 0, 0, 0, 0];
    body.extend_from_slice(&[0u8; 12]);
    assert_eq!(dmar_err(&sdt(b"DMAR", &body)), AcpiError::InvalidDmar);
}

#[test]
fn negative_dmar_rmrr_base_above_limit() {
    let _g = TABLE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut body = Vec::new();
    body.extend_from_slice(&1u16.to_le_bytes());
    body.extend_from_slice(&24u16.to_le_bytes());
    body.extend_from_slice(&[0u8; 2]);
    body.extend_from_slice(&0u16.to_le_bytes());
    body.extend_from_slice(&0x2000_0000u64.to_le_bytes()); // base
    body.extend_from_slice(&0x1000_0000u64.to_le_bytes()); // limit < base
    assert_eq!(dmar_err(&sdt(b"DMAR", &body)), AcpiError::InvalidDmar);
}

#[test]
fn negative_dmar_device_scope_truncated() {
    let _g = TABLE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // DRHD with 4 trailing bytes: scope header cannot fit (min 8).
    let mut body = Vec::new();
    body.extend_from_slice(&0u16.to_le_bytes());
    body.extend_from_slice(&20u16.to_le_bytes());
    body.push(0x00);
    body.push(0x00);
    body.extend_from_slice(&0u16.to_le_bytes());
    body.extend_from_slice(&0xFED9_0000u64.to_le_bytes());
    body.extend_from_slice(&[0u8; 4]);
    assert_eq!(dmar_err(&sdt(b"DMAR", &body)), AcpiError::InvalidDmar);
}

#[test]
fn negative_dmar_device_scope_length_below_minimum() {
    let _g = TABLE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // Scope with length 4 < 8-byte minimum.
    let mut body = Vec::new();
    body.extend_from_slice(&0u16.to_le_bytes());
    body.extend_from_slice(&24u16.to_le_bytes());
    body.push(0x00);
    body.push(0x00);
    body.extend_from_slice(&0u16.to_le_bytes());
    body.extend_from_slice(&0xFED9_0000u64.to_le_bytes());
    body.extend_from_slice(&[1u8, 4, 0, 0, 0, 0, 0, 0]);
    assert_eq!(dmar_err(&sdt(b"DMAR", &body)), AcpiError::InvalidDmar);
}

#[test]
fn negative_dmar_reserved_drhd_flags_rejected() {
    let _g = TABLE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // DRHD flags bit 1 set (reserved): fail closed.
    let mut body = Vec::new();
    body.extend_from_slice(&0u16.to_le_bytes());
    body.extend_from_slice(&16u16.to_le_bytes());
    body.push(0x02);
    body.push(0x00);
    body.extend_from_slice(&0u16.to_le_bytes());
    body.extend_from_slice(&0xFED9_0000u64.to_le_bytes());
    assert_eq!(dmar_err(&sdt(b"DMAR", &body)), AcpiError::InvalidDmar);
}

// ---------------------------------------------------------------------------
// Negative (malformed / fail-closed) vectors — IVRS
// ---------------------------------------------------------------------------

fn ivrs_err(bytes: &[u8]) -> AcpiError {
    match ivrs::parse(set_table(bytes, Signature::IVRS)) {
        Ok(_) => panic!("malformed IVRS must be rejected"),
        Err(err) => err,
    }
}

#[test]
fn negative_ivrs_wrong_signature_rejected() {
    let _g = TABLE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let err = match ivrs::parse(set_table(&golden_ivrs(), Signature::HPET)) {
        Ok(_) => panic!("wrong-signature IVRS must be rejected"),
        Err(err) => err,
    };
    assert_eq!(err, AcpiError::InvalidIvrs);
}

#[test]
fn negative_ivrs_short_header_rejected() {
    let _g = TABLE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(ivrs_err(&sdt(b"IVRS", &[0u8; 11])), AcpiError::InvalidIvrs);
}

#[test]
fn negative_ivrs_block_length_below_minimum() {
    let _g = TABLE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // IVHD block with length 2 (< 4-byte block header).
    assert_eq!(ivrs_err(&sdt(b"IVRS", &[0x10, 0, 2, 0])), AcpiError::InvalidIvrs);
}

#[test]
fn negative_ivrs_block_overruns_table() {
    let _g = TABLE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // IVHD block claims 100 bytes but the table ends after 4.
    assert_eq!(ivrs_err(&sdt(b"IVRS", &[0x10, 0, 100, 0])), AcpiError::InvalidIvrs);
}

#[test]
fn negative_ivrs_ivhd_too_short() {
    let _g = TABLE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // IVHD type 0x10 with length 20 < 24-byte minimum.
    let mut body = vec![0x10u8, 0, 20, 0];
    body.extend_from_slice(&[0u8; 16]);
    assert_eq!(ivrs_err(&sdt(b"IVRS", &body)), AcpiError::InvalidIvrs);
}

#[test]
fn negative_ivrs_ivhd_type40_short_header() {
    let _g = TABLE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // IVHD type 0x40 with length 28 < 32-byte extended minimum.
    let mut body = vec![0x40u8, 0, 28, 0];
    body.extend_from_slice(&[0u8; 24]);
    assert_eq!(ivrs_err(&sdt(b"IVRS", &body)), AcpiError::InvalidIvrs);
}

#[test]
fn negative_ivrs_ivmd_too_short() {
    let _g = TABLE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // IVMD with length 28 < 32-byte minimum.
    let mut body = vec![0x21u8, 0, 28, 0];
    body.extend_from_slice(&[0u8; 24]);
    assert_eq!(ivrs_err(&sdt(b"IVRS", &body)), AcpiError::InvalidIvrs);
}

#[test]
fn negative_ivrs_device_entry_misaligned() {
    let _g = TABLE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // IVHD type 0x10 with 2 trailing bytes: device-entry stream is misaligned.
    let mut body = vec![0x10u8, 0, 26, 0];
    body.extend_from_slice(&[0u8; 22]);
    assert_eq!(ivrs_err(&sdt(b"IVRS", &body)), AcpiError::InvalidIvrs);
}

// ---------------------------------------------------------------------------
// sdt layer: checksum fail-closed (production read_descriptor)
// ---------------------------------------------------------------------------

#[test]
fn negative_sdt_bad_checksum_rejected() {
    let _g = TABLE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut bytes = golden_dmar();
    bytes[9] = bytes[9].wrapping_add(1); // corrupt the checksum (header offset 9)
    let _ = set_table(&bytes, Signature::DMAR);
    let err = crate::acpi::sdt::read_descriptor(TEST_TABLE_PHYS)
        .expect_err("bad checksum must be rejected");
    assert_eq!(err, AcpiError::InvalidChecksum);
}