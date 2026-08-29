//! ACPI table catalogue discovery tests (RSDT/XSDT, mapping, capacity).

use crate::platform::adapters::{
    ACPI_DESCRIPTION_HEADER_LENGTH, AcpiAddressSpace, AcpiRootKind, AcpiSignature, AdapterError,
    AdapterInput, Result, discover_acpi_tables,
};
use crate::platform::FirmwareSource;

fn fix_table_checksum(buf: &mut [u8]) {
    if buf.len() < 36 {
        return;
    }
    buf[9] = 0;
    let mut sum: u8 = 0;
    for &b in buf.iter() {
        sum = sum.wrapping_add(b);
    }
    buf[9] = sum.wrapping_neg();
}

fn make_table(sig: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let length = 36 + body.len();
    let mut buf = vec![0u8; length];
    buf[0..4].copy_from_slice(sig);
    buf[4..8].copy_from_slice(&(length as u32).to_le_bytes());
    buf[8] = 1; // revision
    // checksum at 9
    buf[10..16].copy_from_slice(b"OEMID!");
    buf[16..24].copy_from_slice(b"OEMTABLE");
    buf[24..28].copy_from_slice(&1u32.to_le_bytes()); // oem_revision
    buf[28..32].copy_from_slice(b"CRTR");
    buf[32..36].copy_from_slice(&1u32.to_le_bytes()); // creator_revision
    buf[36..].copy_from_slice(body);
    fix_table_checksum(&mut buf);
    buf
}

fn fix_legacy_checksum(buf: &mut [u8]) {
    buf[8] = 0;
    let mut sum: u8 = 0;
    for &b in &buf[0..20] {
        sum = sum.wrapping_add(b);
    }
    buf[8] = sum.wrapping_neg();
}

fn fix_extended_checksum(buf: &mut [u8], length: usize) {
    fix_legacy_checksum(buf);
    buf[32] = 0;
    let mut sum: u8 = 0;
    for &b in &buf[0..length] {
        sum = sum.wrapping_add(b);
    }
    buf[32] = sum.wrapping_neg();
}

fn make_rsdp_v2(rsdt: u32, xsdt: u64) -> [u8; 36] {
    let mut buf = [0u8; 36];
    buf[0..8].copy_from_slice(b"RSD PTR ");
    buf[9..15].copy_from_slice(b"OEMID2");
    buf[15] = 2;
    buf[16..20].copy_from_slice(&rsdt.to_le_bytes());
    buf[20..24].copy_from_slice(&36u32.to_le_bytes());
    buf[24..32].copy_from_slice(&xsdt.to_le_bytes());
    fix_extended_checksum(&mut buf, 36);
    buf
}

fn make_rsdp_v0(rsdt: u32) -> [u8; 20] {
    let mut buf = [0u8; 20];
    buf[0..8].copy_from_slice(b"RSD PTR ");
    buf[9..15].copy_from_slice(b"OEMID1");
    buf[15] = 0;
    buf[16..20].copy_from_slice(&rsdt.to_le_bytes());
    fix_legacy_checksum(&mut buf);
    buf
}

struct TestRegion<'a> {
    base: u64,
    bytes: &'a [u8],
}

struct TestAddressSpace<'a, const N: usize> {
    regions: [Option<TestRegion<'a>>; N],
}

impl<'a, const N: usize> TestAddressSpace<'a, N> {
    fn new(regions: [Option<TestRegion<'a>>; N]) -> Self {
        Self { regions }
    }
}

impl<'a, const N: usize> AcpiAddressSpace for TestAddressSpace<'a, N> {
    fn map(&self, physical_address: u64, length: u64) -> Result<&[u8]> {
        let end = physical_address
            .checked_add(length)
            .ok_or(AdapterError::PhysicalAddressOverflow)?;
        for region in self.regions.iter().flatten() {
            let region_end = region
                .base
                .checked_add(region.bytes.len() as u64)
                .ok_or(AdapterError::PhysicalAddressOverflow)?;
            if physical_address >= region.base && end <= region_end {
                let start = (physical_address - region.base) as usize;
                let take = length as usize;
                return Ok(&region.bytes[start..start + take.min(region.bytes.len() - start)]);
            }
        }
        Err(AdapterError::UnmappedPhysicalRange {
            address: physical_address,
            length,
        })
    }
}

/// Truncating provider: returns fewer bytes than requested when available is short.
struct TruncatingSpace<'a> {
    base: u64,
    bytes: &'a [u8],
}

impl<'a> AcpiAddressSpace for TruncatingSpace<'a> {
    fn map(&self, physical_address: u64, length: u64) -> Result<&[u8]> {
        if physical_address != self.base {
            return Err(AdapterError::UnmappedPhysicalRange {
                address: physical_address,
                length,
            });
        }
        // Intentionally return only available bytes (may be < length).
        let available = self.bytes.len() as u64;
        if available == 0 {
            return Err(AdapterError::UnmappedPhysicalRange {
                address: physical_address,
                length,
            });
        }
        let take = (length.min(available)) as usize;
        Ok(&self.bytes[..take])
    }
}

#[test]
fn rsdt_valid_u32_entries() {
    let t1 = make_table(b"FACP", &[0x11, 0x22]);
    let t2 = make_table(b"APIC", &[0x33]);
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    let rsdt = make_table(b"RSDT", &rsdt_body);

    let space = TestAddressSpace::<4>::new([
        Some(TestRegion {
            base: 0x1000,
            bytes: &rsdt,
        }),
        Some(TestRegion {
            base: 0x2000,
            bytes: &t1,
        }),
        Some(TestRegion {
            base: 0x3000,
            bytes: &t2,
        }),
        None,
    ]);
    let rsdp = make_rsdp_v0(0x1000);
    let cat = discover_acpi_tables::<_, 8>(
        AdapterInput::new(FirmwareSource::Acpi, 2, 99, &rsdp),
        &space,
    )
    .unwrap();

    assert_eq!(cat.root_kind(), AcpiRootKind::Rsdt);
    assert_eq!(cat.table_count(), 2);
    assert_eq!(cat.source_instance(), 2);
    assert_eq!(cat.catalogue_object(), 99);
    let sigs: Vec<_> = cat.iter_tables().map(|t| t.header().signature()).collect();
    assert_eq!(sigs[0], AcpiSignature::new(*b"FACP"));
    assert_eq!(sigs[1], AcpiSignature::new(*b"APIC"));
}

#[test]
fn xsdt_valid_u64_entries() {
    let t1 = make_table(b"FACP", &[]);
    let high = 0x1_0000_4000u64;
    let mut xsdt_body = Vec::new();
    xsdt_body.extend_from_slice(&high.to_le_bytes());
    let xsdt = make_table(b"XSDT", &xsdt_body);

    let space = TestAddressSpace::<2>::new([
        Some(TestRegion {
            base: 0x8000,
            bytes: &xsdt,
        }),
        Some(TestRegion {
            base: high,
            bytes: &t1,
        }),
    ]);
    let rsdp = make_rsdp_v2(0, 0x8000);
    let cat =
        discover_acpi_tables::<_, 4>(AdapterInput::new(FirmwareSource::Acpi, 0, 1, &rsdp), &space)
            .unwrap();
    assert_eq!(cat.root_kind(), AcpiRootKind::Xsdt);
    assert_eq!(cat.table_count(), 1);
    assert_eq!(cat.iter_tables().next().unwrap().physical_address(), high);
    assert_eq!(
        cat.iter_tables().next().unwrap().header().signature(),
        AcpiSignature::FADT
    );
}

#[test]
fn address_above_4gib() {
    let t1 = make_table(b"FACP", &[1, 2, 3, 4]);
    let addr = 0x1_0000_0000u64; // 4 GiB
    let mut xsdt_body = Vec::new();
    xsdt_body.extend_from_slice(&addr.to_le_bytes());
    let xsdt = make_table(b"XSDT", &xsdt_body);
    let space = TestAddressSpace::<2>::new([
        Some(TestRegion {
            base: 0x9000,
            bytes: &xsdt,
        }),
        Some(TestRegion {
            base: addr,
            bytes: &t1,
        }),
    ]);
    let rsdp = make_rsdp_v2(0, 0x9000);
    let cat =
        discover_acpi_tables::<_, 2>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap();
    assert_eq!(cat.iter_tables().next().unwrap().physical_address(), addr);
}

#[test]
fn wrong_root_signature() {
    let fake = make_table(b"FACP", &[]);
    let space = TestAddressSpace::<1>::new([Some(TestRegion {
        base: 0x1000,
        bytes: &fake,
    })]);
    let rsdp = make_rsdp_v0(0x1000);
    let err =
        discover_acpi_tables::<_, 4>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap_err();
    assert_eq!(
        err,
        AdapterError::UnexpectedAcpiRootSignature {
            expected: *b"RSDT",
            actual: *b"FACP",
        }
    );
}

#[test]
fn root_checksum_wrong() {
    let mut rsdt = make_table(b"RSDT", &[]);
    rsdt[9] = rsdt[9].wrapping_add(1);
    let space = TestAddressSpace::<1>::new([Some(TestRegion {
        base: 0x1000,
        bytes: &rsdt,
    })]);
    let rsdp = make_rsdp_v0(0x1000);
    let err =
        discover_acpi_tables::<_, 4>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap_err();
    assert_eq!(
        err,
        AdapterError::AcpiTableChecksumMismatch {
            address: 0x1000,
            signature: *b"RSDT",
        }
    );
}

#[test]
fn root_length_below_36() {
    // Build a 20-byte blob that looks like a header start but length < 36.
    let mut bad = vec![0u8; 36];
    bad[0..4].copy_from_slice(b"RSDT");
    bad[4..8].copy_from_slice(&20u32.to_le_bytes());
    fix_table_checksum(&mut bad);
    // Force length to 20 after checksum so mapping of full length still uses 20...
    // Actually map reads length from header. Header parse rejects length < 36.
    bad[4..8].copy_from_slice(&20u32.to_le_bytes());
    let space = TestAddressSpace::<1>::new([Some(TestRegion {
        base: 0x1000,
        bytes: &bad,
    })]);
    let rsdp = make_rsdp_v0(0x1000);
    let err =
        discover_acpi_tables::<_, 4>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap_err();
    assert_eq!(
        err,
        AdapterError::InvalidAcpiTableLength {
            address: 0x1000,
            length: 20,
        }
    );
}

#[test]
fn payload_not_divisible_by_width() {
    // RSDT body of 2 bytes — not divisible by 4.
    let rsdt = make_table(b"RSDT", &[0xAA, 0xBB]);
    let space = TestAddressSpace::<1>::new([Some(TestRegion {
        base: 0x1000,
        bytes: &rsdt,
    })]);
    let rsdp = make_rsdp_v0(0x1000);
    let err =
        discover_acpi_tables::<_, 4>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap_err();
    assert_eq!(
        err,
        AdapterError::InvalidAcpiRootPayloadLength {
            payload_length: 2,
            entry_width: 4,
        }
    );
}

#[test]
fn zero_table_address() {
    let mut body = Vec::new();
    body.extend_from_slice(&0u32.to_le_bytes());
    let rsdt = make_table(b"RSDT", &body);
    let space = TestAddressSpace::<1>::new([Some(TestRegion {
        base: 0x1000,
        bytes: &rsdt,
    })]);
    let rsdp = make_rsdp_v0(0x1000);
    let err =
        discover_acpi_tables::<_, 4>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap_err();
    assert_eq!(err, AdapterError::ZeroAcpiTableAddress);
}

#[test]
fn empty_rsdt_is_missing_fadt() {
    let rsdt = make_table(b"RSDT", &[]);
    let space = TestAddressSpace::<1>::new([Some(TestRegion {
        base: 0x1000,
        bytes: &rsdt,
    })]);
    let rsdp = make_rsdp_v0(0x1000);
    let err =
        discover_acpi_tables::<_, 4>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap_err();
    assert_eq!(err, AdapterError::MissingAcpiFadt);
}

#[test]
fn empty_xsdt_is_missing_fadt() {
    let xsdt = make_table(b"XSDT", &[]);
    let space = TestAddressSpace::<1>::new([Some(TestRegion {
        base: 0x8000,
        bytes: &xsdt,
    })]);
    let rsdp = make_rsdp_v2(0, 0x8000);
    let err =
        discover_acpi_tables::<_, 4>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap_err();
    assert_eq!(err, AdapterError::MissingAcpiFadt);
}

#[test]
fn rsdt_first_entry_must_be_fadt() {
    let t1 = make_table(b"SSDT", &[1]);
    let mut body = Vec::new();
    body.extend_from_slice(&0x2000u32.to_le_bytes());
    let rsdt = make_table(b"RSDT", &body);
    let space = TestAddressSpace::<2>::new([
        Some(TestRegion {
            base: 0x1000,
            bytes: &rsdt,
        }),
        Some(TestRegion {
            base: 0x2000,
            bytes: &t1,
        }),
    ]);
    let rsdp = make_rsdp_v0(0x1000);
    let err =
        discover_acpi_tables::<_, 4>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap_err();
    assert_eq!(err, AdapterError::AcpiFadtNotFirst { actual: *b"SSDT" });
}

#[test]
fn xsdt_first_entry_must_be_fadt() {
    let t1 = make_table(b"APIC", &[]);
    let mut body = Vec::new();
    body.extend_from_slice(&0x2000u64.to_le_bytes());
    let xsdt = make_table(b"XSDT", &body);
    let space = TestAddressSpace::<2>::new([
        Some(TestRegion {
            base: 0x8000,
            bytes: &xsdt,
        }),
        Some(TestRegion {
            base: 0x2000,
            bytes: &t1,
        }),
    ]);
    let rsdp = make_rsdp_v2(0, 0x8000);
    let err =
        discover_acpi_tables::<_, 4>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap_err();
    assert_eq!(err, AdapterError::AcpiFadtNotFirst { actual: *b"APIC" });
}

#[test]
fn duplicate_child_address_is_preserved() {
    let fadt = make_table(b"FACP", &[]);
    let ssdt = make_table(b"SSDT", &[1]);
    let mut body = Vec::new();
    body.extend_from_slice(&0x2000u32.to_le_bytes()); // FADT
    body.extend_from_slice(&0x3000u32.to_le_bytes()); // SSDT
    body.extend_from_slice(&0x3000u32.to_le_bytes()); // same address again
    let rsdt = make_table(b"RSDT", &body);
    let space = TestAddressSpace::<3>::new([
        Some(TestRegion {
            base: 0x1000,
            bytes: &rsdt,
        }),
        Some(TestRegion {
            base: 0x2000,
            bytes: &fadt,
        }),
        Some(TestRegion {
            base: 0x3000,
            bytes: &ssdt,
        }),
    ]);
    let rsdp = make_rsdp_v0(0x1000);
    let cat =
        discover_acpi_tables::<_, 8>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap();
    assert_eq!(cat.table_count(), 3);
    let addrs: Vec<_> = cat.iter_tables().map(|t| t.physical_address()).collect();
    assert_eq!(addrs, [0x2000, 0x3000, 0x3000]);
    // bytes of the two SSDT entries borrow the same backing region
    let tables: Vec<_> = cat.iter_tables().collect();
    assert_eq!(tables[1].bytes().as_ptr(), ssdt.as_ptr());
    assert_eq!(tables[2].bytes().as_ptr(), ssdt.as_ptr());
    assert_eq!(tables[1].bytes(), tables[2].bytes());
}

#[test]
fn duplicate_child_address_has_distinct_object_ids() {
    let fadt = make_table(b"FACP", &[]);
    let ssdt = make_table(b"SSDT", &[1]);
    let mut body = Vec::new();
    body.extend_from_slice(&0x2000u32.to_le_bytes());
    body.extend_from_slice(&0x3000u32.to_le_bytes());
    body.extend_from_slice(&0x3000u32.to_le_bytes());
    let rsdt = make_table(b"RSDT", &body);
    let space = TestAddressSpace::<3>::new([
        Some(TestRegion {
            base: 0x1000,
            bytes: &rsdt,
        }),
        Some(TestRegion {
            base: 0x2000,
            bytes: &fadt,
        }),
        Some(TestRegion {
            base: 0x3000,
            bytes: &ssdt,
        }),
    ]);
    let rsdp = make_rsdp_v0(0x1000);
    let cat = discover_acpi_tables::<_, 8>(
        AdapterInput::new(FirmwareSource::Acpi, 0, 99, &rsdp),
        &space,
    )
    .unwrap();
    let ordinals: Vec<_> = cat.iter_tables().map(|t| t.object_id().ordinal()).collect();
    assert_eq!(ordinals, [2, 3, 4]);
    assert!(ordinals[1] != ordinals[2]);
    for t in cat.iter_tables() {
        assert_eq!(t.object_id().catalogue_object(), 99);
    }
}

#[test]
fn duplicate_signature_iterator_preserves_duplicates() {
    let fadt = make_table(b"FACP", &[]);
    let a = make_table(b"SSDT", &[1]);
    let b = make_table(b"SSDT", &[2]);
    let mut body = Vec::new();
    body.extend_from_slice(&0x2000u32.to_le_bytes());
    body.extend_from_slice(&0x3000u32.to_le_bytes());
    body.extend_from_slice(&0x4000u32.to_le_bytes());
    let rsdt = make_table(b"RSDT", &body);
    let space = TestAddressSpace::<4>::new([
        Some(TestRegion {
            base: 0x1000,
            bytes: &rsdt,
        }),
        Some(TestRegion {
            base: 0x2000,
            bytes: &fadt,
        }),
        Some(TestRegion {
            base: 0x3000,
            bytes: &a,
        }),
        Some(TestRegion {
            base: 0x4000,
            bytes: &b,
        }),
    ]);
    let rsdp = make_rsdp_v0(0x1000);
    let cat =
        discover_acpi_tables::<_, 8>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap();
    let ssdt: Vec<_> = cat
        .tables_with_signature(AcpiSignature::new(*b"SSDT"))
        .map(|t| t.physical_address())
        .collect();
    assert_eq!(ssdt, [0x3000, 0x4000]);
}

#[test]
fn duplicate_fadt_entry_is_preserved() {
    let fadt_a = make_table(b"FACP", &[0x11]);
    let fadt_b = make_table(b"FACP", &[0x22]);
    let mut body = Vec::new();
    body.extend_from_slice(&0x2000u32.to_le_bytes());
    body.extend_from_slice(&0x3000u32.to_le_bytes());
    let rsdt = make_table(b"RSDT", &body);
    let space = TestAddressSpace::<3>::new([
        Some(TestRegion {
            base: 0x1000,
            bytes: &rsdt,
        }),
        Some(TestRegion {
            base: 0x2000,
            bytes: &fadt_a,
        }),
        Some(TestRegion {
            base: 0x3000,
            bytes: &fadt_b,
        }),
    ]);
    let rsdp = make_rsdp_v0(0x1000);
    let cat =
        discover_acpi_tables::<_, 4>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap();
    assert_eq!(cat.table_count(), 2);
    let fadts: Vec<_> = cat
        .tables_with_signature(AcpiSignature::FADT)
        .map(|t| t.physical_address())
        .collect();
    assert_eq!(fadts, [0x2000, 0x3000]);
}

#[test]
fn root_self_reference_is_rejected() {
    let mut body = Vec::new();
    body.extend_from_slice(&0x1000u32.to_le_bytes());
    let rsdt = make_table(b"RSDT", &body);
    let space = TestAddressSpace::<1>::new([Some(TestRegion {
        base: 0x1000,
        bytes: &rsdt,
    })]);
    let rsdp = make_rsdp_v0(0x1000);
    let err =
        discover_acpi_tables::<_, 4>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap_err();
    assert_eq!(err, AdapterError::AcpiRootSelfReference { address: 0x1000 });
}

#[test]
fn table_unmapped() {
    // First entry is FADT address that is unmapped — fails before signature check.
    let mut body = Vec::new();
    body.extend_from_slice(&0x2000u32.to_le_bytes());
    let rsdt = make_table(b"RSDT", &body);
    let space = TestAddressSpace::<1>::new([Some(TestRegion {
        base: 0x1000,
        bytes: &rsdt,
    })]);
    let rsdp = make_rsdp_v0(0x1000);
    let err =
        discover_acpi_tables::<_, 4>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap_err();
    assert_eq!(
        err,
        AdapterError::UnmappedPhysicalRange {
            address: 0x2000,
            length: u64::from(ACPI_DESCRIPTION_HEADER_LENGTH),
        }
    );
}

#[test]
fn mapping_truncated() {
    let mut body = Vec::new();
    body.extend_from_slice(&0x2000u32.to_le_bytes());
    let rsdt = make_table(b"RSDT", &body);
    // Child table claims length 36 but provider only has 10 bytes.
    let short = vec![0u8; 10];
    // Use separate spaces: root maps via TestAddressSpace for header path...
    // Simpler: only map root fully; child uses truncating.
    // Combined provider:
    struct Combo<'a> {
        root_base: u64,
        root: &'a [u8],
        child_base: u64,
        child: &'a [u8],
    }
    impl<'a> AcpiAddressSpace for Combo<'a> {
        fn map(&self, physical_address: u64, length: u64) -> Result<&[u8]> {
            if physical_address == self.root_base {
                let end = physical_address + length;
                let region_end = self.root_base + self.root.len() as u64;
                if end <= region_end {
                    let s = (physical_address - self.root_base) as usize;
                    return Ok(&self.root[s..s + length as usize]);
                }
            }
            if physical_address == self.child_base {
                // always return short slice
                return Ok(self.child);
            }
            Err(AdapterError::UnmappedPhysicalRange {
                address: physical_address,
                length,
            })
        }
    }
    let space = Combo {
        root_base: 0x1000,
        root: &rsdt,
        child_base: 0x2000,
        child: &short,
    };
    let rsdp = make_rsdp_v0(0x1000);
    let err =
        discover_acpi_tables::<_, 4>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap_err();
    assert_eq!(
        err,
        AdapterError::TruncatedPhysicalRange {
            address: 0x2000,
            needed: u64::from(ACPI_DESCRIPTION_HEADER_LENGTH),
            available: 10,
        }
    );
}

#[test]
fn child_table_invalid_length() {
    let mut bad = make_table(b"FACP", &[]);
    bad[4..8].copy_from_slice(&10u32.to_le_bytes());
    let mut body = Vec::new();
    body.extend_from_slice(&0x2000u32.to_le_bytes());
    let rsdt = make_table(b"RSDT", &body);
    let space = TestAddressSpace::<2>::new([
        Some(TestRegion {
            base: 0x1000,
            bytes: &rsdt,
        }),
        Some(TestRegion {
            base: 0x2000,
            bytes: &bad,
        }),
    ]);
    let rsdp = make_rsdp_v0(0x1000);
    let err =
        discover_acpi_tables::<_, 4>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap_err();
    assert_eq!(
        err,
        AdapterError::InvalidAcpiTableLength {
            address: 0x2000,
            length: 10,
        }
    );
}

#[test]
fn child_checksum_invalid() {
    let mut t1 = make_table(b"FACP", &[1, 2]);
    t1[9] = t1[9].wrapping_add(1);
    let mut body = Vec::new();
    body.extend_from_slice(&0x2000u32.to_le_bytes());
    let rsdt = make_table(b"RSDT", &body);
    let space = TestAddressSpace::<2>::new([
        Some(TestRegion {
            base: 0x1000,
            bytes: &rsdt,
        }),
        Some(TestRegion {
            base: 0x2000,
            bytes: &t1,
        }),
    ]);
    let rsdp = make_rsdp_v0(0x1000);
    let err =
        discover_acpi_tables::<_, 4>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap_err();
    assert_eq!(
        err,
        AdapterError::AcpiTableChecksumMismatch {
            address: 0x2000,
            signature: *b"FACP",
        }
    );
}

#[test]
fn unknown_signature_accepted() {
    // First entry must be FADT; unknown signature is accepted as a later entry.
    let fadt = make_table(b"FACP", &[]);
    let t1 = make_table(b"ZZZZ", &[9]);
    let mut body = Vec::new();
    body.extend_from_slice(&0x2000u32.to_le_bytes());
    body.extend_from_slice(&0x3000u32.to_le_bytes());
    let rsdt = make_table(b"RSDT", &body);
    let space = TestAddressSpace::<3>::new([
        Some(TestRegion {
            base: 0x1000,
            bytes: &rsdt,
        }),
        Some(TestRegion {
            base: 0x2000,
            bytes: &fadt,
        }),
        Some(TestRegion {
            base: 0x3000,
            bytes: &t1,
        }),
    ]);
    let rsdp = make_rsdp_v0(0x1000);
    let cat =
        discover_acpi_tables::<_, 4>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap();
    assert_eq!(
        cat.iter_tables().nth(1).unwrap().header().signature(),
        AcpiSignature::new(*b"ZZZZ")
    );
}

#[test]
fn exact_capacity() {
    let t1 = make_table(b"FACP", &[]);
    let t2 = make_table(b"SSDT", &[1]);
    let mut body = Vec::new();
    body.extend_from_slice(&0x2000u32.to_le_bytes());
    body.extend_from_slice(&0x3000u32.to_le_bytes());
    let rsdt = make_table(b"RSDT", &body);
    let space = TestAddressSpace::<3>::new([
        Some(TestRegion {
            base: 0x1000,
            bytes: &rsdt,
        }),
        Some(TestRegion {
            base: 0x2000,
            bytes: &t1,
        }),
        Some(TestRegion {
            base: 0x3000,
            bytes: &t2,
        }),
    ]);
    let rsdp = make_rsdp_v0(0x1000);
    let cat =
        discover_acpi_tables::<_, 2>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap();
    assert_eq!(cat.table_count(), 2);
}

#[test]
fn capacity_exceeded() {
    let t1 = make_table(b"FACP", &[]);
    let t2 = make_table(b"SSDT", &[1]);
    let mut body = Vec::new();
    body.extend_from_slice(&0x2000u32.to_le_bytes());
    body.extend_from_slice(&0x3000u32.to_le_bytes());
    let rsdt = make_table(b"RSDT", &body);
    let space = TestAddressSpace::<3>::new([
        Some(TestRegion {
            base: 0x1000,
            bytes: &rsdt,
        }),
        Some(TestRegion {
            base: 0x2000,
            bytes: &t1,
        }),
        Some(TestRegion {
            base: 0x3000,
            bytes: &t2,
        }),
    ]);
    let rsdp = make_rsdp_v0(0x1000);
    let err =
        discover_acpi_tables::<_, 1>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap_err();
    assert_eq!(err, AdapterError::AcpiTableCapacityExceeded);
}

#[test]
fn order_preserved() {
    let a = make_table(b"FACP", &[]);
    let b = make_table(b"BBBB", &[]);
    let c = make_table(b"CCCC", &[]);
    let mut body = Vec::new();
    body.extend_from_slice(&0x2000u32.to_le_bytes());
    body.extend_from_slice(&0x3000u32.to_le_bytes());
    body.extend_from_slice(&0x4000u32.to_le_bytes());
    let rsdt = make_table(b"RSDT", &body);
    let space = TestAddressSpace::<4>::new([
        Some(TestRegion {
            base: 0x1000,
            bytes: &rsdt,
        }),
        Some(TestRegion {
            base: 0x2000,
            bytes: &a,
        }),
        Some(TestRegion {
            base: 0x3000,
            bytes: &b,
        }),
        Some(TestRegion {
            base: 0x4000,
            bytes: &c,
        }),
    ]);
    let rsdp = make_rsdp_v0(0x1000);
    let cat =
        discover_acpi_tables::<_, 8>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap();
    let order: Vec<_> = cat
        .iter_tables()
        .map(|t| t.header().signature().bytes())
        .collect();
    assert_eq!(order, [*b"FACP", *b"BBBB", *b"CCCC"]);
}

#[test]
fn tables_with_signature_filter() {
    let a = make_table(b"FACP", &[]);
    let b = make_table(b"SSDT", &[1]);
    let c = make_table(b"SSDT", &[2]);
    let mut body = Vec::new();
    body.extend_from_slice(&0x2000u32.to_le_bytes());
    body.extend_from_slice(&0x3000u32.to_le_bytes());
    body.extend_from_slice(&0x4000u32.to_le_bytes());
    let rsdt = make_table(b"RSDT", &body);
    let space = TestAddressSpace::<4>::new([
        Some(TestRegion {
            base: 0x1000,
            bytes: &rsdt,
        }),
        Some(TestRegion {
            base: 0x2000,
            bytes: &a,
        }),
        Some(TestRegion {
            base: 0x3000,
            bytes: &b,
        }),
        Some(TestRegion {
            base: 0x4000,
            bytes: &c,
        }),
    ]);
    let rsdp = make_rsdp_v0(0x1000);
    let cat =
        discover_acpi_tables::<_, 8>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap();
    let ssdt: Vec<_> = cat
        .tables_with_signature(AcpiSignature::new(*b"SSDT"))
        .map(|t| t.physical_address())
        .collect();
    assert_eq!(ssdt, [0x3000, 0x4000]);
}

#[test]
fn object_ids_ordinals_deterministic() {
    let t1 = make_table(b"FACP", &[]);
    let mut body = Vec::new();
    body.extend_from_slice(&0x2000u32.to_le_bytes());
    let rsdt = make_table(b"RSDT", &body);
    let space = TestAddressSpace::<2>::new([
        Some(TestRegion {
            base: 0x1000,
            bytes: &rsdt,
        }),
        Some(TestRegion {
            base: 0x2000,
            bytes: &t1,
        }),
    ]);
    let rsdp = make_rsdp_v0(0x1000);
    let input = AdapterInput::new(FirmwareSource::Acpi, 5, 0x777, &rsdp);
    let cat = discover_acpi_tables::<_, 4>(input, &space).unwrap();
    assert_eq!(cat.rsdp().object_id().ordinal(), 0);
    assert_eq!(cat.rsdp().object_id().catalogue_object(), 0x777);
    assert_eq!(cat.root().object_id().ordinal(), 1);
    assert_eq!(cat.root().object_id().catalogue_object(), 0x777);
    let child = cat.iter_tables().next().unwrap();
    assert_eq!(child.object_id().ordinal(), 2);
    assert_eq!(child.object_id().catalogue_object(), 0x777);
}

#[test]
fn bytes_zero_copy() {
    let t1 = make_table(b"FACP", &[0xAA, 0xBB]);
    let mut body = Vec::new();
    body.extend_from_slice(&0x2000u32.to_le_bytes());
    let rsdt = make_table(b"RSDT", &body);
    let space = TestAddressSpace::<2>::new([
        Some(TestRegion {
            base: 0x1000,
            bytes: &rsdt,
        }),
        Some(TestRegion {
            base: 0x2000,
            bytes: &t1,
        }),
    ]);
    let rsdp = make_rsdp_v0(0x1000);
    let cat =
        discover_acpi_tables::<_, 4>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap();
    assert_eq!(cat.root().bytes().as_ptr(), rsdt.as_ptr());
    assert_eq!(
        cat.iter_tables().next().unwrap().bytes().as_ptr(),
        t1.as_ptr()
    );
}

#[test]
fn bodies_zero_copy() {
    let body_content = [0xDE, 0xAD, 0xBE, 0xEF];
    let t1 = make_table(b"FACP", &body_content);
    let mut body = Vec::new();
    body.extend_from_slice(&0x2000u32.to_le_bytes());
    let rsdt = make_table(b"RSDT", &body);
    let space = TestAddressSpace::<2>::new([
        Some(TestRegion {
            base: 0x1000,
            bytes: &rsdt,
        }),
        Some(TestRegion {
            base: 0x2000,
            bytes: &t1,
        }),
    ]);
    let rsdp = make_rsdp_v0(0x1000);
    let cat =
        discover_acpi_tables::<_, 4>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap();
    let table = cat.iter_tables().next().unwrap();
    assert_eq!(table.body(), &body_content);
    assert_eq!(table.body().as_ptr(), t1[36..].as_ptr());
}

#[test]
fn physical_range_overflow() {
    struct OverflowSpace;
    impl AcpiAddressSpace for OverflowSpace {
        fn map(&self, _physical_address: u64, _length: u64) -> Result<&[u8]> {
            unreachable!("map_exact must reject overflow before map")
        }
    }
    // Root at address that overflows when mapping 36 header bytes.
    let rsdp = make_rsdp_v2(0, u64::MAX - 10);
    let space = OverflowSpace;
    let err =
        discover_acpi_tables::<_, 4>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap_err();
    assert_eq!(err, AdapterError::PhysicalAddressOverflow);
}

#[test]
fn description_table_truncation_matrix_no_panic() {
    let full = make_table(b"RSDT", &[]);
    for len in 0..full.len() {
        let space = TruncatingSpace {
            base: 0x1000,
            bytes: &full[..len],
        };
        let rsdp = make_rsdp_v0(0x1000);
        let result = discover_acpi_tables::<_, 4>(
            AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp),
            &space,
        );
        assert!(result.is_err(), "prefix {len} must fail");
    }
}

#[test]
fn interior_and_discontiguous_regions() {
    let t1 = make_table(b"FACP", &[1]);
    // Pad region so mapping can start at interior offset.
    let mut padded = vec![0u8; 16];
    padded.extend_from_slice(&t1);
    let mut body = Vec::new();
    body.extend_from_slice(&0x2010u32.to_le_bytes()); // interior of second region
    let rsdt = make_table(b"RSDT", &body);
    let space = TestAddressSpace::<2>::new([
        Some(TestRegion {
            base: 0x1000,
            bytes: &rsdt,
        }),
        Some(TestRegion {
            base: 0x2000,
            bytes: &padded,
        }),
    ]);
    let rsdp = make_rsdp_v0(0x1000);
    let cat =
        discover_acpi_tables::<_, 4>(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &rsdp), &space)
            .unwrap();
    assert_eq!(cat.table_count(), 1);
    assert_eq!(
        cat.iter_tables().next().unwrap().bytes().as_ptr(),
        padded[16..].as_ptr()
    );
}
