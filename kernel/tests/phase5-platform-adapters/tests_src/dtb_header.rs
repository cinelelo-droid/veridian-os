//! DTB header and block-range validation tests.

use crate::platform::adapters::{
    AdapterError, AdapterInput, DTB_HEADER_LENGTH, DTB_MAGIC, DtbEvent, FDT_BEGIN_NODE, FDT_END,
    FDT_END_NODE, FDT_PROP, parse_dtb_envelope,
};
use crate::platform::FirmwareSource;

fn be32(v: u32) -> [u8; 4] {
    v.to_be_bytes()
}

fn be64(v: u64) -> [u8; 8] {
    v.to_be_bytes()
}

/// Build a minimal valid DTB: empty root, empty strings, single terminator reservation.
fn minimal_dtb() -> Vec<u8> {
    // Layout:
    // header @0 (40)
    // reservation @40: terminator (16) → end 56
    // structure @56: BEGIN_NODE, "", pad, END_NODE, END
    // strings @ after structure (aligned)
    let mut structure = Vec::new();
    structure.extend_from_slice(&be32(FDT_BEGIN_NODE));
    structure.push(0); // empty root name + NUL
    // pad to 4: position after token(4)+1 = 5, need 3 zero bytes
    structure.extend_from_slice(&[0, 0, 0]);
    structure.extend_from_slice(&be32(FDT_END_NODE));
    structure.extend_from_slice(&be32(FDT_END));

    let reservation_offset = 40u32;
    let structure_offset = 56u32; // 40 + 16
    let structure_size = structure.len() as u32;
    let strings_offset = structure_offset + structure_size;
    // align strings to 4 (already aligned if structure_size % 4 == 0)
    assert_eq!(strings_offset % 4, 0);
    let strings_size = 0u32;
    let total_size = strings_offset + strings_size;

    let mut buf = Vec::new();
    buf.extend_from_slice(&be32(DTB_MAGIC));
    buf.extend_from_slice(&be32(total_size));
    buf.extend_from_slice(&be32(structure_offset));
    buf.extend_from_slice(&be32(strings_offset));
    buf.extend_from_slice(&be32(reservation_offset));
    buf.extend_from_slice(&be32(17)); // version
    buf.extend_from_slice(&be32(16)); // last compatible
    buf.extend_from_slice(&be32(0)); // boot_cpuid
    buf.extend_from_slice(&be32(strings_size));
    buf.extend_from_slice(&be32(structure_size));
    assert_eq!(buf.len(), 40);

    // reservation terminator
    buf.extend_from_slice(&be64(0));
    buf.extend_from_slice(&be64(0));
    assert_eq!(buf.len(), 56);

    buf.extend_from_slice(&structure);
    assert_eq!(buf.len() as u32, total_size);
    buf
}

fn with_header_fields(mut patch: impl FnMut(&mut [u8])) -> Vec<u8> {
    let mut buf = minimal_dtb();
    patch(&mut buf);
    buf
}

#[test]
fn minimal_dtb_version_17() {
    let buf = minimal_dtb();
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 1, 0x42, &buf)).unwrap();
    assert_eq!(env.header().magic(), DTB_MAGIC);
    assert_eq!(env.header().version(), 17);
    assert_eq!(env.header().last_compatible_version(), 16);
    assert_eq!(env.source_instance(), 1);
    assert_eq!(env.blob_object(), 0x42);
    assert_eq!(env.report().nodes, 1);
    assert_eq!(env.report().max_depth, 1);
    assert_eq!(env.report().memory_reservations, 0);
}

#[test]
fn version_18_last_compatible_17() {
    let buf = with_header_fields(|b| {
        b[20..24].copy_from_slice(&be32(18));
        b[24..28].copy_from_slice(&be32(17));
    });
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap();
    assert_eq!(env.header().version(), 18);
    assert_eq!(env.header().last_compatible_version(), 17);
}

#[test]
fn wrong_source() {
    let buf = minimal_dtb();
    let err = parse_dtb_envelope(AdapterInput::new(FirmwareSource::Acpi, 0, 0, &buf)).unwrap_err();
    assert_eq!(
        err,
        AdapterError::UnexpectedInputSource {
            expected: FirmwareSource::DeviceTree,
            actual: FirmwareSource::Acpi,
        }
    );
}

#[test]
fn wrong_magic() {
    let buf = with_header_fields(|b| {
        b[0..4].copy_from_slice(&be32(0xDEAD_BEEF));
    });
    let err =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap_err();
    assert_eq!(err, AdapterError::InvalidDtbMagic { found: 0xDEAD_BEEF });
}

#[test]
fn header_truncated() {
    let full = minimal_dtb();
    for len in 0..(DTB_HEADER_LENGTH as usize) {
        let err = parse_dtb_envelope(AdapterInput::new(
            FirmwareSource::DeviceTree,
            0,
            0,
            &full[..len],
        ))
        .unwrap_err();
        match err {
            AdapterError::TruncatedInput { needed, .. } => {
                assert_eq!(needed, u64::from(DTB_HEADER_LENGTH));
            }
            other => panic!("len {len}: {other:?}"),
        }
    }
}

#[test]
fn total_size_below_40() {
    let buf = with_header_fields(|b| {
        b[4..8].copy_from_slice(&be32(20));
    });
    let err =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap_err();
    assert_eq!(err, AdapterError::InvalidDtbTotalSize { total_size: 20 });
}

#[test]
fn total_size_exceeds_input() {
    let mut buf = minimal_dtb();
    let declared = (buf.len() as u32) + 8;
    buf[4..8].copy_from_slice(&be32(declared));
    let err =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap_err();
    assert_eq!(
        err,
        AdapterError::InvalidDtbTotalSize {
            total_size: declared
        }
    );
}

#[test]
fn version_below_17() {
    let buf = with_header_fields(|b| {
        b[20..24].copy_from_slice(&be32(16));
        b[24..28].copy_from_slice(&be32(16));
    });
    let err =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap_err();
    assert_eq!(
        err,
        AdapterError::UnsupportedDtbVersion {
            version: 16,
            last_compatible: 16
        }
    );
}

#[test]
fn last_compatible_above_17() {
    let buf = with_header_fields(|b| {
        b[20..24].copy_from_slice(&be32(18));
        b[24..28].copy_from_slice(&be32(18));
    });
    let err =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap_err();
    assert_eq!(
        err,
        AdapterError::UnsupportedDtbVersion {
            version: 18,
            last_compatible: 18
        }
    );
}

#[test]
fn last_compatible_above_version() {
    let buf = with_header_fields(|b| {
        b[20..24].copy_from_slice(&be32(17));
        b[24..28].copy_from_slice(&be32(16));
        // 16 <= 17 ok — use last_compatible 17 with version 16 rejected earlier
        // version 17 last 18:
        b[24..28].copy_from_slice(&be32(18));
    });
    // version still 17, last 18 > 17 and > 17
    let err =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap_err();
    assert_eq!(
        err,
        AdapterError::UnsupportedDtbVersion {
            version: 17,
            last_compatible: 18
        }
    );
}

#[test]
fn reservation_offset_misaligned() {
    // Rebuild with reservation at 44 (misaligned) is hard with minimal layout.
    // Patch offset field only — validation catches misalignment before block walk.
    let buf = with_header_fields(|b| {
        b[16..20].copy_from_slice(&be32(44)); // off_mem_rsvmap
    });
    let err =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap_err();
    assert_eq!(
        err,
        AdapterError::DtbBlockMisaligned {
            block: 1,
            offset: 44,
            alignment: 8
        }
    );
}

#[test]
fn structure_offset_misaligned() {
    let buf = with_header_fields(|b| {
        b[8..12].copy_from_slice(&be32(57)); // off_dt_struct
    });
    let err =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap_err();
    assert_eq!(
        err,
        AdapterError::DtbBlockMisaligned {
            block: 2,
            offset: 57,
            alignment: 4
        }
    );
}

/// Strings block offset is not required to be 4-byte aligned (DT Spec v0.4).
/// Builds a valid DTB for each residue class `strings_offset % 4 ∈ {1,2,3}`.
#[test]
fn unaligned_strings_offset_is_valid() {
    for rem in 1u32..=3 {
        let buf = build_dtb_with_unaligned_strings(rem);
        assert_ne!(
            u32::from_be_bytes(buf[12..16].try_into().unwrap()) % 4,
            0,
            "rem={rem}"
        );
        let env =
            parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap();
        assert_eq!(env.header().strings_offset() % 4, rem);
        let p = env
            .events()
            .find_map(|e| match e.unwrap() {
                DtbEvent::Property(p) => Some(p),
                _ => None,
            })
            .expect("property present");
        assert_eq!(p.name(), b"prop");
        assert_eq!(p.value(), &[0xAA, 0xBB, 0xCC, 0xDD]);
        // zero-copy: name borrows strings block; value borrows structure block
        let sto = env.header().strings_offset() as usize;
        assert_eq!(p.name().as_ptr(), buf[sto..].as_ptr());
        let sb = env.structure_block();
        assert!(p.value().as_ptr() >= sb.as_ptr());
        assert!(p.value().as_ptr() < sb.as_ptr().wrapping_add(sb.len()));
    }
}

/// `rem` is the desired `strings_offset % 4` (1, 2, or 3).
fn build_dtb_with_unaligned_strings(rem: u32) -> Vec<u8> {
    assert!((1..=3).contains(&rem));
    let mut structure = Vec::new();
    structure.extend_from_slice(&be32(FDT_BEGIN_NODE));
    structure.push(0);
    structure.extend_from_slice(&[0, 0, 0]);
    structure.extend_from_slice(&be32(FDT_PROP));
    structure.extend_from_slice(&be32(4)); // len
    structure.extend_from_slice(&be32(0)); // nameoff into strings
    structure.extend_from_slice(&[0xAA, 0xBB, 0xCC, 0xDD]);
    structure.extend_from_slice(&be32(FDT_END_NODE));
    structure.extend_from_slice(&be32(FDT_END));

    let strings = b"prop\0".as_slice();
    let reservation_offset = 40u32;
    let structure_offset = 56u32;
    let structure_size = structure.len() as u32;
    // structure ends at structure_offset + structure_size (aligned because tokens are 4-aligned)
    let structure_end = structure_offset + structure_size;
    // Place strings so offset % 4 == rem, with at least one byte gap if needed.
    let mut strings_offset = structure_end;
    while strings_offset % 4 != rem {
        strings_offset += 1;
    }
    let strings_size = strings.len() as u32;
    let total_size = strings_offset + strings_size;

    let mut buf = vec![0u8; total_size as usize];
    buf[0..4].copy_from_slice(&be32(DTB_MAGIC));
    buf[4..8].copy_from_slice(&be32(total_size));
    buf[8..12].copy_from_slice(&be32(structure_offset));
    buf[12..16].copy_from_slice(&be32(strings_offset));
    buf[16..20].copy_from_slice(&be32(reservation_offset));
    buf[20..24].copy_from_slice(&be32(17));
    buf[24..28].copy_from_slice(&be32(16));
    buf[28..32].copy_from_slice(&be32(0));
    buf[32..36].copy_from_slice(&be32(strings_size));
    buf[36..40].copy_from_slice(&be32(structure_size));
    // reservation terminator already zero-filled
    let so = structure_offset as usize;
    buf[so..so + structure.len()].copy_from_slice(&structure);
    let sto = strings_offset as usize;
    buf[sto..sto + strings.len()].copy_from_slice(strings);
    buf
}

#[test]
fn block_out_of_bounds() {
    // structure size pushes end past total
    let buf = with_header_fields(|b| {
        let total = u32::from_be_bytes([b[4], b[5], b[6], b[7]]);
        b[36..40].copy_from_slice(&be32(total)); // huge structure_size
    });
    let err =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap_err();
    match err {
        AdapterError::DtbBlockOrderInvalid | AdapterError::DtbBlockOutOfBounds { .. } => {}
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn block_ordering_wrong() {
    // strings before structure
    let buf = with_header_fields(|b| {
        let struct_off = u32::from_be_bytes([b[8], b[9], b[10], b[11]]);
        let strings_off = u32::from_be_bytes([b[12], b[13], b[14], b[15]]);
        b[8..12].copy_from_slice(&be32(strings_off));
        b[12..16].copy_from_slice(&be32(struct_off));
    });
    let err =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap_err();
    assert_eq!(err, AdapterError::DtbBlockOrderInvalid);
}

#[test]
fn free_space_gaps_valid() {
    // Rebuild with gap between reservation and structure.
    let mut structure = Vec::new();
    structure.extend_from_slice(&be32(FDT_BEGIN_NODE));
    structure.push(0);
    structure.extend_from_slice(&[0, 0, 0]);
    structure.extend_from_slice(&be32(FDT_END_NODE));
    structure.extend_from_slice(&be32(FDT_END));

    let reservation_offset = 40u32;
    let structure_offset = 80u32; // gap after terminator at 56
    let structure_size = structure.len() as u32;
    let strings_offset = structure_offset + structure_size + 8; // gap before strings
    // align
    let strings_offset = (strings_offset + 3) & !3;
    let strings_size = 0u32;
    let total_size = strings_offset + strings_size;

    let mut buf = vec![0u8; total_size as usize];
    buf[0..4].copy_from_slice(&be32(DTB_MAGIC));
    buf[4..8].copy_from_slice(&be32(total_size));
    buf[8..12].copy_from_slice(&be32(structure_offset));
    buf[12..16].copy_from_slice(&be32(strings_offset));
    buf[16..20].copy_from_slice(&be32(reservation_offset));
    buf[20..24].copy_from_slice(&be32(17));
    buf[24..28].copy_from_slice(&be32(16));
    buf[28..32].copy_from_slice(&be32(0));
    buf[32..36].copy_from_slice(&be32(strings_size));
    buf[36..40].copy_from_slice(&be32(structure_size));
    // terminator at 40
    // zeros already
    let so = structure_offset as usize;
    buf[so..so + structure.len()].copy_from_slice(&structure);

    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap();
    assert_eq!(env.report().nodes, 1);
}

#[test]
fn trailing_bytes_after_total_size_ignored() {
    let mut buf = minimal_dtb();
    buf.extend_from_slice(&[0xFF, 0xEE, 0xDD]);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap();
    assert_eq!(env.bytes().len(), env.header().total_size() as usize);
    assert_eq!(env.bytes().as_ptr(), buf.as_ptr());
}

#[test]
fn big_endian_fields_confirmed() {
    let buf = minimal_dtb();
    // Magic on wire is BE 0xD00DFEED
    assert_eq!(&buf[0..4], &[0xD0, 0x0D, 0xFE, 0xED]);
    let env =
        parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf)).unwrap();
    assert_eq!(env.header().magic(), 0xD00D_FEED);
    assert_eq!(env.header().version(), 17);
}

#[test]
fn dtb_parser_rejects_malformed_prefixes_without_panicking() {
    // Deterministic small buffers — not a substitute for future fuzzing.
    for len in 0..=128u32 {
        for pattern in 0u8..4 {
            let mut buf = vec![0u8; len as usize];
            for (i, b) in buf.iter_mut().enumerate() {
                *b = match pattern {
                    0 => 0,
                    1 => 0xFF,
                    2 => i as u8,
                    _ => {
                        if i % 2 == 0 {
                            0xAA
                        } else {
                            0x55
                        }
                    }
                };
            }
            let _ = parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &buf));
            // Ok only for explicitly valid trees — none of these patterns are.
            // (A pure-zero 40+ byte buffer has wrong magic / layout.)
        }
    }
    // Explicitly valid minimal still works.
    let good = minimal_dtb();
    assert!(parse_dtb_envelope(AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, &good)).is_ok());
}
