//! Semantic source-object registry contracts (P2-R4 infrastructure).
//!
//! Proves dense deterministic ids, reverse lookup, capacity, and that origins
//! are never obtained by packing physical addresses or DTB offsets.

use core::iter::FusedIterator;

use crate::platform::adapters::{
    AcpiAddressSpace, AcpiObjectId, AdapterError, AdapterInput, DtbEvent, DtbObjectId, Result,
    SemanticSourceObjectId, SemanticSourceObjectMap, SemanticSourceObjectOrigin,
    discover_acpi_tables, parse_dtb_envelope,
};
use crate::platform::FirmwareSource;

// ---------------------------------------------------------------------------
// Synthetic ACPI helpers (catalogue-derived AcpiObjectId — no packing)
// ---------------------------------------------------------------------------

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
    buf[8] = 1;
    buf[10..16].copy_from_slice(b"OEMID!");
    buf[16..24].copy_from_slice(b"OEMTABLE");
    buf[24..28].copy_from_slice(&1u32.to_le_bytes());
    buf[28..32].copy_from_slice(b"CRTR");
    buf[32..36].copy_from_slice(&1u32.to_le_bytes());
    buf[36..].copy_from_slice(body);
    fix_table_checksum(&mut buf);
    buf
}

fn make_rsdp_v0(rsdt: u32) -> [u8; 20] {
    let mut buf = [0u8; 20];
    buf[0..8].copy_from_slice(b"RSD PTR ");
    buf[9..15].copy_from_slice(b"OEMID1");
    buf[15] = 0;
    buf[16..20].copy_from_slice(&rsdt.to_le_bytes());
    buf[8] = 0;
    let mut sum: u8 = 0;
    for &b in &buf[0..20] {
        sum = sum.wrapping_add(b);
    }
    buf[8] = sum.wrapping_neg();
    buf
}

struct Region<'a> {
    base: u64,
    bytes: &'a [u8],
}

struct Space<'a, const N: usize> {
    regions: [Region<'a>; N],
}

impl<'a, const N: usize> AcpiAddressSpace for Space<'a, N> {
    fn map(&self, physical_address: u64, length: u64) -> Result<&[u8]> {
        let end = physical_address
            .checked_add(length)
            .ok_or(AdapterError::PhysicalAddressOverflow)?;
        for region in &self.regions {
            let region_end = region
                .base
                .checked_add(region.bytes.len() as u64)
                .ok_or(AdapterError::PhysicalAddressOverflow)?;
            if physical_address >= region.base && end <= region_end {
                let start = (physical_address - region.base) as usize;
                return Ok(&region.bytes[start..start + length as usize]);
            }
        }
        Err(AdapterError::UnmappedPhysicalRange {
            address: physical_address,
            length,
        })
    }
}

/// Returns (MADT table id, SRAT table id) from a real catalogue — never packed.
fn catalogue_table_ids() -> (AcpiObjectId, AcpiObjectId) {
    let facp = make_table(b"FACP", &[0x01]);
    let apic = make_table(b"APIC", &[0x00; 8]);
    let srat = make_table(b"SRAT", &[0x00; 12]);
    let mut rsdt_body = Vec::new();
    rsdt_body.extend_from_slice(&0x2000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x3000u32.to_le_bytes());
    rsdt_body.extend_from_slice(&0x4000u32.to_le_bytes());
    let rsdt = make_table(b"RSDT", &rsdt_body);
    let rsdp = make_rsdp_v0(0x1000);
    let space = Space {
        regions: [
            Region {
                base: 0x1000,
                bytes: &rsdt,
            },
            Region {
                base: 0x2000,
                bytes: &facp,
            },
            Region {
                base: 0x3000,
                bytes: &apic,
            },
            Region {
                base: 0x4000,
                bytes: &srat,
            },
        ],
    };
    let input = AdapterInput::new(FirmwareSource::Acpi, 7, 0xABCD, &rsdp);
    let catalogue = discover_acpi_tables::<_, 8>(input, &space).expect("catalogue");
    let madt = catalogue
        .tables_with_signature(crate::platform::adapters::AcpiSignature::new(*b"APIC"))
        .next()
        .expect("MADT")
        .object_id();
    let srat = catalogue
        .tables_with_signature(crate::platform::adapters::AcpiSignature::new(*b"SRAT"))
        .next()
        .expect("SRAT")
        .object_id();
    (madt, srat)
}

// ---------------------------------------------------------------------------
// Synthetic DTB helpers (envelope-derived DtbObjectId — no packing)
// ---------------------------------------------------------------------------

fn minimal_dtb_with_two_nodes() -> Vec<u8> {
    // Layout:
    // 0..40 header
    // 40..56 reservation terminator (zeros)
    // 56.. structure: root + child "cpus"
    // strings block empty at end
    //
    // structure:
    //   BEGIN_NODE "" END props
    //     BEGIN_NODE "cpus" END
    //   END_NODE
    //   END_NODE
    //   END
    let mut struct_bytes = Vec::new();
    // root BEGIN_NODE
    struct_bytes.extend_from_slice(&1u32.to_be_bytes());
    struct_bytes.push(0); // empty name
    while struct_bytes.len() % 4 != 0 {
        struct_bytes.push(0);
    }
    // child BEGIN_NODE "cpus"
    struct_bytes.extend_from_slice(&1u32.to_be_bytes());
    struct_bytes.extend_from_slice(b"cpus\0");
    while struct_bytes.len() % 4 != 0 {
        struct_bytes.push(0);
    }
    // end cpus
    struct_bytes.extend_from_slice(&2u32.to_be_bytes());
    // end root
    struct_bytes.extend_from_slice(&2u32.to_be_bytes());
    // FDT_END
    struct_bytes.extend_from_slice(&9u32.to_be_bytes());

    let off_mem_rsv: u32 = 40;
    let off_struct: u32 = 56;
    let off_strings: u32 = off_struct + struct_bytes.len() as u32;
    // align strings start
    let off_strings = (off_strings + 3) & !3;
    let total = off_strings; // empty strings

    let mut blob = vec![0u8; total as usize];
    blob[0..4].copy_from_slice(&0xD00D_FEEDu32.to_be_bytes());
    blob[4..8].copy_from_slice(&total.to_be_bytes());
    blob[8..12].copy_from_slice(&off_struct.to_be_bytes());
    blob[12..16].copy_from_slice(&off_strings.to_be_bytes());
    blob[16..20].copy_from_slice(&off_mem_rsv.to_be_bytes());
    blob[20..24].copy_from_slice(&17u32.to_be_bytes());
    blob[24..28].copy_from_slice(&16u32.to_be_bytes());
    blob[28..32].copy_from_slice(&0u32.to_be_bytes());
    blob[32..36].copy_from_slice(&0u32.to_be_bytes()); // size_dt_strings
    blob[36..40].copy_from_slice(&(struct_bytes.len() as u32).to_be_bytes());
    // reservations already zero
    blob[off_struct as usize..off_struct as usize + struct_bytes.len()]
        .copy_from_slice(&struct_bytes);
    blob
}

fn dtb_node_ids() -> (DtbObjectId, DtbObjectId) {
    let blob = minimal_dtb_with_two_nodes();
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 3, 0x55AA, &blob);
    let envelope = parse_dtb_envelope(input).expect("dtb");
    let mut nodes = Vec::new();
    for event in envelope.events() {
        let event = event.expect("event ok");
        if let DtbEvent::BeginNode(node) = event {
            nodes.push(node.object_id());
        }
    }
    assert!(nodes.len() >= 2, "expected root and cpus nodes");
    (nodes[0], nodes[1])
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn first_id_is_one() {
    let (madt, _) = catalogue_table_ids();
    let mut map = SemanticSourceObjectMap::<8>::try_new(FirmwareSource::Acpi, 1).unwrap();
    let id = map
        .intern(SemanticSourceObjectOrigin::AcpiTable(madt))
        .unwrap();
    assert_eq!(id.value(), 1);
    assert!(!id.is_invalid());
}

#[test]
fn ids_are_dense() {
    let (madt, srat) = catalogue_table_ids();
    let mut map = SemanticSourceObjectMap::<8>::try_new(FirmwareSource::Acpi, 0).unwrap();
    let a = map
        .intern(SemanticSourceObjectOrigin::AcpiTable(madt))
        .unwrap();
    let b = map
        .intern(SemanticSourceObjectOrigin::AcpiTable(srat))
        .unwrap();
    let c = map
        .intern(SemanticSourceObjectOrigin::AcpiSubtable {
            table: madt,
            byte_offset: 44,
            structure_type: 0,
        })
        .unwrap();
    assert_eq!(a.value(), 1);
    assert_eq!(b.value(), 2);
    assert_eq!(c.value(), 3);
    assert_eq!(map.len(), 3);
}

#[test]
fn repeated_origin_reuses_id() {
    let (madt, _) = catalogue_table_ids();
    let mut map = SemanticSourceObjectMap::<4>::try_new(FirmwareSource::Acpi, 0).unwrap();
    let origin = SemanticSourceObjectOrigin::AcpiTable(madt);
    let first = map.intern(origin).unwrap();
    let second = map.intern(origin).unwrap();
    assert_eq!(first, second);
    assert_eq!(map.len(), 1);
}

#[test]
fn exact_capacity_succeeds() {
    let (madt, srat) = catalogue_table_ids();
    let mut map = SemanticSourceObjectMap::<2>::try_new(FirmwareSource::Acpi, 0).unwrap();
    map.intern(SemanticSourceObjectOrigin::AcpiTable(madt))
        .unwrap();
    map.intern(SemanticSourceObjectOrigin::AcpiTable(srat))
        .unwrap();
    assert_eq!(map.len(), 2);
}

#[test]
fn capacity_exceeded() {
    let (madt, srat) = catalogue_table_ids();
    let mut map = SemanticSourceObjectMap::<1>::try_new(FirmwareSource::Acpi, 0).unwrap();
    map.intern(SemanticSourceObjectOrigin::AcpiTable(madt))
        .unwrap();
    let err = map
        .intern(SemanticSourceObjectOrigin::AcpiTable(srat))
        .unwrap_err();
    assert_eq!(err, AdapterError::SemanticSourceObjectCapacityExceeded);
    // Original binding preserved (transactional capacity check).
    assert_eq!(map.len(), 1);
}

#[test]
fn lookup_by_id() {
    let (madt, _) = catalogue_table_ids();
    let mut map = SemanticSourceObjectMap::<4>::try_new(FirmwareSource::Acpi, 9).unwrap();
    let id = map
        .intern(SemanticSourceObjectOrigin::AcpiTable(madt))
        .unwrap();
    let binding = map.find_by_id(id).unwrap();
    assert_eq!(binding.id(), id);
    assert_eq!(
        binding.origin(),
        SemanticSourceObjectOrigin::AcpiTable(madt)
    );
}

#[test]
fn lookup_by_origin() {
    let (madt, _) = catalogue_table_ids();
    let mut map = SemanticSourceObjectMap::<4>::try_new(FirmwareSource::Acpi, 0).unwrap();
    let origin = SemanticSourceObjectOrigin::AcpiSubtable {
        table: madt,
        byte_offset: 52,
        structure_type: 9,
    };
    let id = map.intern(origin).unwrap();
    let binding = map.find_by_origin(origin).unwrap();
    assert_eq!(binding.id(), id);
    assert!(
        map.find_by_origin(SemanticSourceObjectOrigin::AcpiTable(madt))
            .is_none()
    );
}

#[test]
fn invalid_id_rejected() {
    let map = SemanticSourceObjectMap::<4>::try_new(FirmwareSource::Acpi, 0).unwrap();
    let err = map
        .find_by_id(SemanticSourceObjectId::invalid())
        .unwrap_err();
    assert_eq!(err, AdapterError::InvalidSemanticSourceObjectId);
}

#[test]
fn unknown_id_rejected() {
    let map = SemanticSourceObjectMap::<4>::try_new(FirmwareSource::Acpi, 0).unwrap();
    // Non-zero id that was never assigned.
    let fake = {
        // Obtain a non-invalid id value without a public constructor by interning
        // then asking for a different id.
        let mut m = SemanticSourceObjectMap::<4>::try_new(FirmwareSource::Acpi, 0).unwrap();
        let (madt, _) = catalogue_table_ids();
        let id = m
            .intern(SemanticSourceObjectOrigin::AcpiTable(madt))
            .unwrap();
        assert_eq!(id.value(), 1);
        id
    };
    // `fake` has value 1 but `map` is empty — unknown.
    let err = map.find_by_id(fake).unwrap_err();
    assert_eq!(err, AdapterError::UnknownSemanticSourceObject { id: 1 });
}

#[test]
fn iterator_is_clone_and_fused() {
    let (madt, srat) = catalogue_table_ids();
    let mut map = SemanticSourceObjectMap::<4>::try_new(FirmwareSource::Acpi, 0).unwrap();
    map.intern(SemanticSourceObjectOrigin::AcpiTable(madt))
        .unwrap();
    map.intern(SemanticSourceObjectOrigin::AcpiTable(srat))
        .unwrap();

    let mut iter = map.iter();
    let mut clone = iter.clone();
    assert_eq!(iter.next().map(|b| b.id().value()), Some(1));
    assert_eq!(clone.next().map(|b| b.id().value()), Some(1));
    assert_eq!(iter.next().map(|b| b.id().value()), Some(2));
    assert_eq!(iter.next(), None);
    assert_eq!(iter.next(), None); // fused
    fn assert_fused<I: FusedIterator>(_: &I) {}
    assert_fused(&map.iter());
}

#[test]
fn origins_are_not_packed_from_addresses() {
    let (madt, srat) = catalogue_table_ids();
    // Physical addresses used during discovery must not appear as source-object ids.
    let mut map = SemanticSourceObjectMap::<4>::try_new(FirmwareSource::Acpi, 0).unwrap();
    let id_madt = map
        .intern(SemanticSourceObjectOrigin::AcpiTable(madt))
        .unwrap();
    let id_srat = map
        .intern(SemanticSourceObjectOrigin::AcpiTable(srat))
        .unwrap();
    // Dense 1,2 — never 0x3000 / 0x4000 physical bases.
    assert_eq!(id_madt.value(), 1);
    assert_eq!(id_srat.value(), 2);
    assert_ne!(id_madt.value(), 0x3000);
    assert_ne!(id_srat.value(), 0x4000);
    // Reverse lookup recovers the typed origin, not a packed integer.
    let recovered = map.find_by_id(id_madt).unwrap().origin();
    match recovered {
        SemanticSourceObjectOrigin::AcpiTable(obj) => {
            assert_eq!(obj, madt);
            // Object id fields remain the discovery identity, not the dense id.
            assert_eq!(obj.catalogue_object(), 0xABCD);
        }
        other => panic!("unexpected origin {other:?}"),
    }
}

#[test]
fn acpi_table_and_subtable_are_distinct() {
    let (madt, _) = catalogue_table_ids();
    let mut map = SemanticSourceObjectMap::<4>::try_new(FirmwareSource::Acpi, 0).unwrap();
    let table_id = map
        .intern(SemanticSourceObjectOrigin::AcpiTable(madt))
        .unwrap();
    let sub_id = map
        .intern(SemanticSourceObjectOrigin::AcpiSubtable {
            table: madt,
            byte_offset: 44,
            structure_type: 0,
        })
        .unwrap();
    assert_ne!(table_id, sub_id);
    assert_eq!(map.len(), 2);
}

#[test]
fn dt_nodes_with_distinct_offsets() {
    let (root, cpus) = dtb_node_ids();
    assert_ne!(root.byte_offset(), cpus.byte_offset());
    let mut map = SemanticSourceObjectMap::<4>::try_new(FirmwareSource::DeviceTree, 0).unwrap();
    let a = map
        .intern(SemanticSourceObjectOrigin::DtbNode(root))
        .unwrap();
    let b = map
        .intern(SemanticSourceObjectOrigin::DtbNode(cpus))
        .unwrap();
    assert_eq!(a.value(), 1);
    assert_eq!(b.value(), 2);
    // Dense ids are not the DTB byte offsets.
    assert_ne!(a.value(), root.byte_offset());
    assert_ne!(b.value(), cpus.byte_offset());
    match map.find_by_id(b).unwrap().origin() {
        SemanticSourceObjectOrigin::DtbNode(obj) => {
            assert_eq!(obj, cpus);
            assert_eq!(obj.blob_object(), 0x55AA);
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn empty_map_helpers() {
    let map = SemanticSourceObjectMap::<4>::try_new(FirmwareSource::Acpi, 42).unwrap();
    assert!(map.is_empty());
    assert_eq!(map.len(), 0);
    assert_eq!(map.source(), FirmwareSource::Acpi);
    assert_eq!(map.source_instance(), 42);
}
