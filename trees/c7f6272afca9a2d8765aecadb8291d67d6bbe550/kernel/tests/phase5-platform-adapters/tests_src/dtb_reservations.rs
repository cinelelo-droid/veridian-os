//! DTB memory reservation block tests.

use crate::platform::adapters::{
    AdapterError, AdapterInput, DTB_MAGIC, DtbObjectKind, FDT_BEGIN_NODE, FDT_END, FDT_END_NODE,
    parse_dtb_envelope,
};
use crate::platform::FirmwareSource;

fn be32(v: u32) -> [u8; 4] {
    v.to_be_bytes()
}
fn be64(v: u64) -> [u8; 8] {
    v.to_be_bytes()
}

fn structure_empty_root() -> Vec<u8> {
    let mut structure = Vec::new();
    structure.extend_from_slice(&be32(FDT_BEGIN_NODE));
    structure.push(0);
    structure.extend_from_slice(&[0, 0, 0]);
    structure.extend_from_slice(&be32(FDT_END_NODE));
    structure.extend_from_slice(&be32(FDT_END));
    structure
}

/// `reservations` is raw entry bytes excluding terminator (multiples of 16).
fn build_dtb(reservations: &[u8]) -> Vec<u8> {
    assert_eq!(reservations.len() % 16, 0);
    let structure = structure_empty_root();
    let reservation_offset = 40u32;
    let res_len = reservations.len() + 16; // + terminator
    let structure_offset = reservation_offset + res_len as u32;
    // align structure to 4 (res_len is multiple of 16 so ok)
    assert_eq!(structure_offset % 4, 0);
    let structure_size = structure.len() as u32;
    let strings_offset = structure_offset + structure_size;
    let strings_size = 0u32;
    let total_size = strings_offset + strings_size;

    let mut buf = Vec::new();
    buf.extend_from_slice(&be32(DTB_MAGIC));
    buf.extend_from_slice(&be32(total_size));
    buf.extend_from_slice(&be32(structure_offset));
    buf.extend_from_slice(&be32(strings_offset));
    buf.extend_from_slice(&be32(reservation_offset));
    buf.extend_from_slice(&be32(17));
    buf.extend_from_slice(&be32(16));
    buf.extend_from_slice(&be32(0));
    buf.extend_from_slice(&be32(strings_size));
    buf.extend_from_slice(&be32(structure_size));
    buf.extend_from_slice(reservations);
    buf.extend_from_slice(&be64(0));
    buf.extend_from_slice(&be64(0));
    buf.extend_from_slice(&structure);
    assert_eq!(buf.len() as u32, total_size);
    buf
}

fn entry(addr: u64, size: u64) -> [u8; 16] {
    let mut e = [0u8; 16];
    e[0..8].copy_from_slice(&be64(addr));
    e[8..16].copy_from_slice(&be64(size));
    e
}

#[test]
fn zero_entries() {
    let buf = build_dtb(&[]);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 1, &buf)).unwrap();
    assert_eq!(env.report().memory_reservations, 0);
    assert!(env.memory_reservations().next().is_none());
}

#[test]
fn one_entry() {
    let e = entry(0x1000, 0x100);
    let buf = build_dtb(&e);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 9, &buf)).unwrap();
    assert_eq!(env.report().memory_reservations, 1);
    let r = env.memory_reservations().next().unwrap().unwrap();
    assert_eq!(r.address(), 0x1000);
    assert_eq!(r.size(), 0x100);
    assert_eq!(r.object_id().kind(), DtbObjectKind::MemoryReservation);
    assert_eq!(r.object_id().blob_object(), 9);
    assert_eq!(r.object_id().byte_offset(), 40);
}

#[test]
fn multiple_entries() {
    let mut res = Vec::new();
    res.extend_from_slice(&entry(0x1000, 0x10));
    res.extend_from_slice(&entry(0x2000, 0x20));
    let buf = build_dtb(&res);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap();
    assert_eq!(env.report().memory_reservations, 2);
    let addrs: Vec<_> = env
        .memory_reservations()
        .map(|r| r.unwrap().address())
        .collect();
    assert_eq!(addrs, [0x1000, 0x2000]);
}

#[test]
fn address_above_4gib() {
    let e = entry(0x1_0000_0000, 0x1000);
    let buf = build_dtb(&e);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap();
    assert_eq!(
        env.memory_reservations().next().unwrap().unwrap().address(),
        0x1_0000_0000
    );
}

#[test]
fn missing_terminator() {
    // Manually build without terminator: put structure immediately after entries.
    let structure = structure_empty_root();
    let mut res = Vec::new();
    res.extend_from_slice(&entry(0x1000, 0x10));
    // no terminator
    let reservation_offset = 40u32;
    let structure_offset = reservation_offset + res.len() as u32;
    let structure_size = structure.len() as u32;
    let strings_offset = structure_offset + structure_size;
    let total_size = strings_offset;

    let mut buf = Vec::new();
    buf.extend_from_slice(&be32(DTB_MAGIC));
    buf.extend_from_slice(&be32(total_size));
    buf.extend_from_slice(&be32(structure_offset));
    buf.extend_from_slice(&be32(strings_offset));
    buf.extend_from_slice(&be32(reservation_offset));
    buf.extend_from_slice(&be32(17));
    buf.extend_from_slice(&be32(16));
    buf.extend_from_slice(&be32(0));
    buf.extend_from_slice(&be32(0));
    buf.extend_from_slice(&be32(structure_size));
    buf.extend_from_slice(&res);
    buf.extend_from_slice(&structure);

    let err =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap_err();
    assert_eq!(err, AdapterError::MissingDtbReservationTerminator);
}

#[test]
fn nonterminator_zero_size_reservation_is_preserved() {
    let e = entry(0x1000, 0);
    let buf = build_dtb(&e);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap();
    assert_eq!(env.report().memory_reservations, 1);
    let r = env.memory_reservations().next().unwrap().unwrap();
    assert_eq!(r.address(), 0x1000);
    assert_eq!(r.size(), 0);
}

#[test]
fn zero_size_reservation_does_not_terminate_list() {
    let mut res = Vec::new();
    res.extend_from_slice(&entry(0x1000, 0));
    res.extend_from_slice(&entry(0x2000, 0x20));
    let buf = build_dtb(&res);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap();
    assert_eq!(env.report().memory_reservations, 2);
    let items: Vec<_> = env
        .memory_reservations()
        .map(|r| {
            let r = r.unwrap();
            (r.address(), r.size())
        })
        .collect();
    assert_eq!(items, [(0x1000, 0), (0x2000, 0x20)]);
}

#[test]
fn zero_size_reservation_does_not_overlap_adjacent_region() {
    let mut res = Vec::new();
    res.extend_from_slice(&entry(0x1000, 0));
    res.extend_from_slice(&entry(0x1000, 0x100)); // same base, non-empty — empty never overlaps
    let buf = build_dtb(&res);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap();
    assert_eq!(env.report().memory_reservations, 2);
}

#[test]
fn zero_size_reservation_iterator_is_fused_normally() {
    let mut res = Vec::new();
    res.extend_from_slice(&entry(0x1000, 0));
    res.extend_from_slice(&entry(0x2000, 0x10));
    let buf = build_dtb(&res);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap();
    let mut it = env.memory_reservations();
    assert_eq!(it.next().unwrap().unwrap().size(), 0);
    assert_eq!(it.next().unwrap().unwrap().address(), 0x2000);
    assert!(it.next().is_none());
    assert!(it.next().is_none());
}

#[test]
fn address_plus_size_overflow() {
    let e = entry(u64::MAX - 8, 16);
    let buf = build_dtb(&e);
    let err =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap_err();
    assert_eq!(
        err,
        AdapterError::InvalidDtbReservation {
            address: u64::MAX - 8,
            size: 16
        }
    );
}

#[test]
fn overlap_rejected() {
    let mut res = Vec::new();
    res.extend_from_slice(&entry(0x1000, 0x100));
    res.extend_from_slice(&entry(0x1080, 0x100)); // overlaps
    let buf = build_dtb(&res);
    let err =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap_err();
    assert_eq!(
        err,
        AdapterError::OverlappingDtbReservations {
            first_address: 0x1000,
            second_address: 0x1080
        }
    );
}

#[test]
fn adjacency_allowed() {
    let mut res = Vec::new();
    res.extend_from_slice(&entry(0x1000, 0x100));
    res.extend_from_slice(&entry(0x1100, 0x100)); // adjacent
    let buf = build_dtb(&res);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap();
    assert_eq!(env.report().memory_reservations, 2);
}

#[test]
fn order_preserved() {
    let mut res = Vec::new();
    res.extend_from_slice(&entry(0x3000, 0x10));
    res.extend_from_slice(&entry(0x1000, 0x10));
    let buf = build_dtb(&res);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap();
    let addrs: Vec<_> = env
        .memory_reservations()
        .map(|r| r.unwrap().address())
        .collect();
    assert_eq!(addrs, [0x3000, 0x1000]);
}

#[test]
fn object_offsets() {
    let mut res = Vec::new();
    res.extend_from_slice(&entry(0x1000, 0x10));
    res.extend_from_slice(&entry(0x2000, 0x10));
    let buf = build_dtb(&res);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 3, &buf)).unwrap();
    let offs: Vec<_> = env
        .memory_reservations()
        .map(|r| r.unwrap().object_id().byte_offset())
        .collect();
    assert_eq!(offs, [40, 56]);
}

#[test]
fn clone_iterator() {
    let e = entry(0x1000, 0x10);
    let buf = build_dtb(&e);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap();
    let mut a = env.memory_reservations();
    let mut b = a.clone();
    assert_eq!(a.next().unwrap().unwrap().address(), 0x1000);
    assert_eq!(b.next().unwrap().unwrap().address(), 0x1000);
}

#[test]
fn fused_after_terminator() {
    let buf = build_dtb(&[]);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap();
    let mut it = env.memory_reservations();
    assert!(it.next().is_none());
    assert!(it.next().is_none());
}

#[test]
fn zero_copy_block() {
    let e = entry(0x1000, 0x10);
    let buf = build_dtb(&e);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap();
    let block = env.reservation_block();
    assert_eq!(block.as_ptr(), buf[40..].as_ptr());
    // block includes terminator
    assert_eq!(block.len(), 32);
}
